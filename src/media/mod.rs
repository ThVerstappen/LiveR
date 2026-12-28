//! Playback starts paused. Timed images use the application clock, video uses the pipeline clock.

use std::fs::File;
use std::io::Read;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::AppResult;

mod gif;
mod local;
mod video;

pub(crate) use local::local_name;

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
        Self::inspect(path).map(|(source, _)| source)
    }

    pub(crate) fn with_still<T>(&self, draw: impl FnOnce(Frame<'_>) -> T) -> AppResult<T> {
        let stream = Stream::open(self)?;
        Ok(draw(stream.still()?))
    }

    fn inspect(path: PathBuf) -> AppResult<(Self, PathBuf)> {
        let local = local::resolve(&path)?;
        let mut header = [0; 12];
        File::open(&local)?.read_exact(&mut header)?;
        if matches!(&header[..6], b"GIF87a" | b"GIF89a") {
            return Ok((Self::Gif(path), local));
        }
        let brand = &header[8..];
        if &header[4..8] == b"ftyp"
            && (matches!(brand, b"isom" | b"mp41" | b"mp42" | b"avc1" | b"M4V ")
                || (brand.starts_with(b"iso") && brand[3].is_ascii_digit()))
        {
            return Ok((Self::Video(path), local));
        }
        Err("expected a local MP4/H.264 or GIF file".into())
    }
}

enum Stream {
    Scene,
    Gif(gif::Gif),
    Video(Box<video::Video>),
    Stopped,
}

pub struct Player {
    source: Source,
    stream: Stream,
    resumed_at: Option<Instant>,
    elapsed: Duration,
    due: Option<Duration>,
    retry_gif: Option<Duration>,
    counters: FrameCounters,
}

impl Stream {
    fn open(source: &Source) -> AppResult<Self> {
        Ok(match source {
            Source::Scene => Stream::Scene,
            Source::Gif(path) | Source::Video(path) => {
                let (detected, local) = Source::inspect(path.clone())?;
                match (source, detected) {
                    (Source::Gif(_), Source::Gif(_)) => Stream::Gif(gif::Gif::open(&local)?),
                    (Source::Video(_), Source::Video(_)) => {
                        Stream::Video(Box::new(video::Video::open(&local)?))
                    }
                    _ => return Err("file content does not match the selected media type".into()),
                }
            }
        })
    }

    fn still(&self) -> AppResult<Frame<'_>> {
        match self {
            Self::Scene => Ok(Frame::Scene(0.0)),
            Self::Gif(gif) => Ok(gif.current()),
            Self::Video(video) => video.current(),
            Self::Stopped => Err("Bộ phát đã dừng".into()),
        }
    }
}

impl Player {
    pub fn source(&self) -> &Source {
        &self.source
    }

    /// Validate and prepare the first frame without starting the playback clock.
    pub fn open(source: &Source) -> AppResult<Self> {
        let stream = Stream::open(source)?;
        Ok(Self {
            source: source.clone(),
            due: (!matches!(stream, Stream::Video(_))).then_some(Duration::ZERO),
            retry_gif: None,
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
            if matches!(self.stream, Stream::Scene) {
                // A newly attached surface needs a sample even when the prior
                // scene deadline elapsed while the target was unavailable.
                self.due = Some(self.elapsed);
            }
        }
        Ok(())
    }

    pub fn next_deadline(&self) -> Option<Instant> {
        Some(self.resumed_at? + self.retry_gif.or(self.due)?.saturating_sub(self.elapsed))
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
        self.retry_gif = None;
    }

    /// Return a recovery source only if the outgoing player actually presented a frame.
    pub fn replace(&mut self, source: &Source) -> AppResult<Option<Source>> {
        let replacement = Self::open(source)?;
        let old = std::mem::replace(self, replacement);
        Ok((old.counters.presented > 0).then_some(old.source))
    }

    pub(crate) fn submitted(&mut self, presented: bool, now: Instant) {
        if presented {
            self.counters.presented += 1;
            if self.retry_gif.take().is_some()
                && let (Some(start), Stream::Gif(gif)) = (self.resumed_at, &self.stream)
            {
                let elapsed = self.elapsed + now.saturating_duration_since(start);
                self.due = Some(elapsed + gif.current_delay());
            }
        } else if matches!(self.stream, Stream::Gif(_))
            && let Some(start) = self.resumed_at
        {
            // A timeout must not consume the only frame of a static GIF.
            self.retry_gif = Some(
                self.elapsed + now.saturating_duration_since(start) + Duration::from_millis(33),
            );
        }
    }

    pub(crate) fn frame(&mut self, now: Instant) -> AppResult<Option<Frame<'_>>> {
        let Some(start) = self.resumed_at else {
            return Ok(None);
        };
        let elapsed = self.elapsed + now.saturating_duration_since(start);
        let retry = self.retry_gif;
        match &mut self.stream {
            Stream::Video(video) => video.poll(),
            _ if self.retry_gif.is_none() && self.due.is_none_or(|due| elapsed < due) => Ok(None),
            Stream::Scene => {
                self.due = Some(elapsed + Duration::from_nanos(1_000_000_000_u64.div_ceil(30)));
                Ok(Some(Frame::Scene(elapsed.as_secs_f32())))
            }
            Stream::Gif(gif) => {
                if let Some(retry) = retry {
                    if elapsed < retry {
                        return Ok(None);
                    }
                    self.retry_gif = None;
                    return Ok(Some(gif.current()));
                }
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
            Stream::Gif(gif)
                if self.resumed_at.is_some()
                    && self.retry_gif.is_none()
                    && self.counters.decoded != 0 =>
            {
                Some(gif.current())
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn still_images_use_the_validated_first_frame_without_playback() {
        let gif = Stream::open(&Source::Gif("tests/fixtures/transparent.gif".into())).unwrap();
        assert!(matches!(
            gif.still().unwrap(),
            Frame::Rgba {
                size: [160, 90],
                ..
            }
        ));
        let video = Stream::open(&Source::Video("tests/fixtures/short.mp4".into())).unwrap();
        assert!(matches!(
            video.still().unwrap(),
            Frame::Nv12 {
                size: [320, 180],
                ..
            }
        ));
        assert!(matches!(
            Stream::open(&Source::Scene).unwrap().still().unwrap(),
            Frame::Scene(_)
        ));
        assert!(Stream::open(&Source::Gif("tests/fixtures/large.gif".into())).is_err());
    }

    #[test]
    fn failed_gif_submission_retries_the_same_frame_without_decoding() {
        let mut player = Player::open(&Source::Gif("tests/fixtures/zero.gif".into())).unwrap();
        player.set_paused(false).unwrap();
        let start = player.next_deadline().unwrap();
        assert!(player.frame(start).unwrap().is_some());
        player.submitted(false, start);
        assert!(
            player.current_gif().is_none(),
            "an unrelated wake bypassed the retry deadline"
        );
        let retry = player.next_deadline().unwrap();
        assert!(retry > start && retry < start + Duration::from_secs(1));
        assert!(player.frame(retry).unwrap().is_some());
        player.submitted(true, retry);
        assert!(
            player
                .frame(retry + Duration::from_secs(1))
                .unwrap()
                .is_none()
        );
        assert!(player.next_deadline().is_none());
        assert_eq!(player.counters().decoded, 1);
        assert_eq!(player.counters().presented, 1);
    }

    #[test]
    fn paused_gif_has_no_current_frame_for_reattach_redraw() {
        let mut player = Player::open(&Source::Gif("tests/fixtures/zero.gif".into())).unwrap();
        player.set_paused(false).unwrap();
        let start = player.next_deadline().unwrap();
        assert!(player.frame(start).unwrap().is_some());
        assert!(player.current_gif().is_some());
        player.set_paused(true).unwrap();
        assert!(player.current_gif().is_none());
    }

    #[test]
    fn animated_gif_retry_resets_the_frame_deadline() {
        let mut player =
            Player::open(&Source::Gif("tests/fixtures/transparent.gif".into())).unwrap();
        player.set_paused(false).unwrap();
        let first = player.next_deadline().unwrap();
        assert!(player.frame(first).unwrap().is_some());
        player.submitted(false, first);
        let retry = player.next_deadline().unwrap();
        assert!(player.frame(retry).unwrap().is_some());
        player.submitted(false, retry);
        let retry = player.next_deadline().unwrap();
        assert!(player.frame(retry).unwrap().is_some());
        player.submitted(true, retry);
        assert!(player.next_deadline().is_some());
    }

    #[test]
    fn scene_resume_draws_immediately_without_resetting_elapsed_time() {
        let mut player = Player::open(&Source::Scene).unwrap();
        player.set_paused(false).unwrap();
        let start = player.next_deadline().unwrap();
        assert!(player.frame(start).unwrap().is_some());
        player.set_paused(true).unwrap();
        assert_eq!(player.next_deadline(), None);
        assert!(player.frame(Instant::now()).unwrap().is_none());
        let elapsed = player.elapsed;
        player.set_paused(false).unwrap();
        let resumed = player.resumed_at.unwrap();
        assert_eq!(player.next_deadline(), Some(resumed));
        assert!(
            matches!(player.frame(resumed).unwrap(), Some(Frame::Scene(t)) if t == elapsed.as_secs_f32())
        );
        player.set_paused(false).unwrap();
        assert!(player.frame(resumed).unwrap().is_none());
        assert!(player.next_deadline().unwrap() > resumed);
    }

    #[test]
    fn a_late_decode_error_can_restore_the_last_source() {
        let mut player = Player::open(&Source::Scene).unwrap();
        player.set_paused(false).unwrap();
        let now = player.next_deadline().unwrap();
        assert!(player.frame(now).unwrap().is_some());
        player.submitted(true, now);
        player.set_paused(true).unwrap();
        let broken = Source::Gif("tests/fixtures/late-error.gif".into());
        let last = player.replace(&broken).unwrap().unwrap();
        assert_eq!(last, Source::Scene);
        assert_eq!(
            player.replace(&broken).unwrap(),
            None,
            "unpresented candidate replaced the fallback"
        );
        player.set_paused(false).unwrap();
        let now = player.next_deadline().unwrap();
        assert!(player.frame(now).unwrap().is_some());
        assert!(player.frame(now + Duration::from_millis(50)).is_err());
        player.stop();
        player.replace(&last).unwrap();
        assert!(player.next_deadline().is_none());
        player.set_paused(false).unwrap();
        assert!(matches!(
            player.frame(Instant::now()).unwrap(),
            Some(Frame::Scene(_))
        ));
    }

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
