//! Playback starts paused. Timed images use the application clock, video uses the pipeline clock.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::AppResult;

mod gif;
mod video;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    Video(PathBuf),
    Gif(PathBuf),
    Scene,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrameCounters {
    pub decoded: u64,
    pub presented: u64,
    pub loops: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Matrix {
    Bt601,
    Bt709,
    Bt2020,
}

pub(crate) enum Frame<'a> {
    Scene(f32),
    Rgba {
        size: [u32; 2],
        data: &'a [u8],
    },
    Nv12 {
        size: [u32; 2],
        y: &'a [u8],
        uv: &'a [u8],
        strides: [u32; 2],
        matrix: Matrix,
        full_range: bool,
        pixel_aspect: [u32; 2],
        chroma_cosited: [bool; 2],
    },
}

fn validate_size([width, height]: [u32; 2]) -> AppResult<()> {
    if !(1..=1920).contains(&width) || !(1..=1920).contains(&height) || width * height > 2_073_600 {
        return Err(format!(
            "invalid media size {width}×{height}: maximum 1920 per side and 2073600 pixels"
        )
        .into());
    }
    Ok(())
}

impl Source {
    pub fn from_path(path: PathBuf) -> AppResult<Self> {
        check_local_file(&path)?;
        let mut header = [0; 12];
        File::open(&path)?.read_exact(&mut header)?;
        if matches!(&header[..6], b"GIF87a" | b"GIF89a") {
            return Ok(Self::Gif(path));
        }
        let brand = &header[8..];
        if &header[4..8] == b"ftyp"
            && (matches!(brand, b"isom" | b"mp41" | b"mp42" | b"avc1" | b"M4V ")
                || (brand.starts_with(b"iso") && brand[3].is_ascii_digit()))
        {
            return Ok(Self::Video(path));
        }
        Err("expected a local MP4/H.264 or GIF file".into())
    }
}

fn check_local_file(path: &Path) -> AppResult<()> {
    let name = path.to_string_lossy();
    if name.contains("://") || name.starts_with("//") || (!cfg!(windows) && name.starts_with(r"\\"))
    {
        return Err("network and device paths are unsupported".into());
    }
    #[cfg(windows)]
    {
        use std::path::{Component, Prefix};
        use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
        use windows_sys::Win32::System::WindowsProgramming::DRIVE_REMOTE;

        let absolute = std::path::absolute(path)?;
        let Some(Component::Prefix(prefix)) = absolute.components().next() else {
            return Err("expected a local drive".into());
        };
        let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else {
            return Err("network and device paths are unsupported".into());
        };
        let root = [u16::from(letter), b':' as u16, b'\\' as u16, 0];
        // SAFETY: root is a NUL-terminated drive root, valid for the duration of the call.
        if unsafe { GetDriveTypeW(root.as_ptr()) } == DRIVE_REMOTE {
            return Err("mapped network drives are unsupported".into());
        }
    }
    if !path.metadata()?.is_file() {
        return Err("expected a regular file".into());
    }
    Ok(())
}

enum Stream {
    Scene,
    Gif(gif::Gif),
    Video(Box<video::Video>),
    Stopped,
}

pub struct Player {
    stream: Stream,
    resumed_at: Option<Instant>,
    elapsed: Duration,
    due: Option<Duration>,
    counters: FrameCounters,
}

impl Player {
    /// Validate and prepare the first frame without starting the playback clock.
    pub fn open(source: &Source) -> AppResult<Self> {
        if let Source::Gif(path) | Source::Video(path) = source
            && Source::from_path(path.clone())? != *source
        {
            return Err("file content does not match the selected media type".into());
        }
        let stream = match source {
            Source::Scene => Stream::Scene,
            Source::Gif(path) => Stream::Gif(gif::Gif::open(path)?),
            Source::Video(path) => Stream::Video(Box::new(video::Video::open(path)?)),
        };
        Ok(Self {
            due: (!matches!(stream, Stream::Video(_))).then_some(Duration::ZERO),
            stream,
            resumed_at: None,
            elapsed: Duration::ZERO,
            counters: FrameCounters::default(),
        })
    }

    /// Wake the event loop when a clock-synchronized sample, error or end of stream arrives.
    pub fn set_wake(&mut self, wake: impl Fn() + Send + Sync + 'static) {
        if let Stream::Video(video) = &mut self.stream {
            video.set_wake(Arc::new(wake));
        }
    }

    pub fn set_paused(&mut self, paused: bool) -> AppResult<()> {
        if paused == self.resumed_at.is_none() || matches!(self.stream, Stream::Stopped) {
            return Ok(());
        }
        if let Stream::Video(video) = &mut self.stream {
            video.set_paused(paused)?;
        }
        if let Some(start) = self.resumed_at.take() {
            self.elapsed += start.elapsed();
        } else {
            self.resumed_at = Some(Instant::now());
        }
        Ok(())
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        Some(self.resumed_at? + self.due?.saturating_sub(self.elapsed))
    }

    pub fn decoder(&self) -> Option<&str> {
        match &self.stream {
            Stream::Video(video) => Some(video.decoder()),
            _ => None,
        }
    }

    pub fn counters(&self) -> FrameCounters {
        if let Stream::Video(video) = &self.stream {
            return FrameCounters {
                decoded: video.decoded(),
                loops: video.loops(),
                ..self.counters
            };
        }
        self.counters
    }

    pub fn stop(&mut self) {
        self.counters = self.counters();
        self.stream = Stream::Stopped;
        self.resumed_at = None;
        self.due = None;
    }

    pub(crate) fn presented(&mut self) {
        self.counters.presented += 1;
    }

    pub(crate) fn frame(&mut self, now: Instant) -> AppResult<Option<Frame<'_>>> {
        let Some(start) = self.resumed_at else {
            return Ok(None);
        };
        let elapsed = self.elapsed + now.saturating_duration_since(start);
        match &mut self.stream {
            Stream::Video(video) => video.poll(),
            _ if self.due.is_none_or(|due| elapsed < due) => Ok(None),
            Stream::Scene => {
                self.due = Some(elapsed + Duration::from_nanos(1_000_000_000_u64.div_ceil(30)));
                Ok(Some(Frame::Scene(elapsed.as_secs_f32())))
            }
            Stream::Gif(gif) => {
                let Some((frame, delay)) = gif.next()? else {
                    self.due = None;
                    return Ok(None);
                };
                self.counters.decoded += 1;
                let next = self.due.unwrap() + delay;
                self.due = Some(if next <= elapsed {
                    elapsed + delay
                } else {
                    next
                });
                Ok(Some(frame))
            }
            Stream::Stopped => Ok(None),
        }
    }

    pub(crate) fn current_gif(&self) -> Option<Frame<'_>> {
        match &self.stream {
            Stream::Gif(gif) if self.counters.decoded != 0 => Some(gif.current()),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gif_waits_for_each_deadline_and_freezes_on_pause() {
        let mut player =
            Player::open(&Source::Gif("tests/fixtures/transparent.gif".into())).unwrap();
        assert!(player.next_deadline().is_none());
        player.set_paused(false).unwrap();
        let start = player.next_deadline().unwrap();
        assert!(matches!(
            player.frame(start).unwrap(),
            Some(Frame::Rgba { .. })
        ));
        assert!(
            player
                .frame(start + Duration::from_millis(39))
                .unwrap()
                .is_none()
        );
        assert_eq!(
            player.next_deadline(),
            Some(start + Duration::from_millis(40))
        );
        assert!(
            player
                .frame(start + Duration::from_millis(40))
                .unwrap()
                .is_some()
        );
        assert_eq!(
            player.next_deadline(),
            Some(start + Duration::from_millis(160))
        );
        player.set_paused(true).unwrap();
        assert!(
            player
                .frame(start + Duration::from_secs(10))
                .unwrap()
                .is_none()
        );
        assert_eq!(player.counters().decoded, 2);
    }

    #[test]
    fn scene_is_idle_until_started_and_after_stop() {
        let mut player = Player::open(&Source::Scene).unwrap();
        assert!(player.frame(Instant::now()).unwrap().is_none());
        player.set_paused(false).unwrap();
        let start = player.next_deadline().unwrap();
        assert!(matches!(
            player.frame(start).unwrap(),
            Some(Frame::Scene(0.0))
        ));
        assert!(
            player
                .frame(start + Duration::from_millis(33))
                .unwrap()
                .is_none()
        );
        assert!(
            player
                .frame(start + Duration::from_millis(34))
                .unwrap()
                .is_some()
        );
        player.stop();
        assert!(player.next_deadline().is_none());
        assert!(
            player
                .frame(start + Duration::from_secs(1))
                .unwrap()
                .is_none()
        );
    }

    #[test]
    fn dimensions_allow_portrait_and_reject_oversized_frames() {
        for size in [[1920, 1080], [1080, 1920], [1440, 1440]] {
            validate_size(size).unwrap();
        }
        for size in [[0, 0], [1, 1921], [1600, 1600], [u32::MAX, u32::MAX]] {
            assert!(validate_size(size).is_err(), "accepted {size:?}");
        }
    }
}
