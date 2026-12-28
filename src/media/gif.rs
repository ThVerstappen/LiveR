use std::fs::File;
use std::io::{BufReader, Seek};
use std::iter::Fuse;
use std::path::Path;
use std::time::Duration;

use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder, Frames, ImageDecoder, Limits};

use super::{Frame, validate_size};
use crate::AppResult;

pub(super) struct Gif {
    file: File,
    frames: Fuse<Frames<'static>>,
    current: image::Frame,
    first: bool,
    animated: bool,
}

impl Gif {
    pub(super) fn open(path: &Path) -> AppResult<Self> {
        let file = File::open(path)?;
        let (frames, current) = Self::start(&file)?;
        Ok(Self {
            file,
            frames,
            current,
            first: true,
            animated: false,
        })
    }

    fn start(file: &File) -> AppResult<(Fuse<Frames<'static>>, image::Frame)> {
        let mut decoder = GifDecoder::new(BufReader::new(file.try_clone()?))?;
        let (width, height) = decoder.dimensions();
        validate_size([width, height])?;

        // Each frame declares its own size. Bound the previous, partial and composited buffers.
        let mut limits = Limits::default();
        limits.max_image_width = Some(width);
        limits.max_image_height = Some(height);
        limits.max_alloc = Some(3 * decoder.total_bytes());
        decoder.set_limits(limits)?;

        let mut frames = decoder.into_frames();
        let first = frames.next().ok_or("GIF has no frames")??;
        Ok((frames.fuse(), first))
    }

    pub(super) fn next(&mut self) -> AppResult<Option<(Frame<'_>, Duration)>> {
        if self.first {
            self.first = false;
        } else if let Some(frame) = self.frames.next() {
            self.current = frame?;
            self.animated = true;
        } else if self.animated {
            self.file.rewind()?;
            (self.frames, self.current) = Self::start(&self.file)?;
            self.animated = false;
        } else {
            return Ok(None);
        }

        let delay = Duration::from(self.current.delay()).max(Duration::from_millis(10));
        Ok(Some((self.current(), delay)))
    }

    pub(super) fn current(&self) -> Frame<'_> {
        let buffer = self.current.buffer();
        Frame::Rgba {
            size: [buffer.width(), buffer.height()],
            data: buffer,
        }
    }

    pub(super) fn current_delay(&self) -> Duration {
        Duration::from(self.current.delay()).max(Duration::from_millis(10))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(name: &str) -> AppResult<Gif> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name);
        assert!(path.is_file(), "missing fixture {path:?}");
        Gif::open(&path)
    }

    #[test]
    fn composites_partial_frames_and_resets_at_loop() {
        let mut gif = open("transparent.gif").unwrap();
        for (ms, right) in [(40, [0; 4]), (120, [0, 0, 255, 255]), (40, [0; 4])] {
            let Some((Frame::Rgba { size, data }, delay)) = gif.next().unwrap() else {
                panic!("expected RGBA")
            };
            assert_eq!(size, [160, 90]);
            assert_eq!(delay, Duration::from_millis(ms));
            let pixel = |x: usize| &data[(45 * 160 + x) * 4..][..4];
            assert_eq!(pixel(40), [255, 0, 0, 255]);
            assert_eq!(pixel(120), right);
        }
    }

    #[test]
    fn static_gif_stops_after_one_frame_and_can_be_redrawn() {
        let mut gif = open("zero.gif").unwrap();
        let Some((Frame::Rgba { data, .. }, delay)) = gif.next().unwrap() else {
            panic!("expected RGBA")
        };
        assert!(delay >= Duration::from_millis(10));
        let original = data.to_vec();
        assert!(gif.next().unwrap().is_none());
        assert!(gif.next().unwrap().is_none());
        let Frame::Rgba { data, .. } = gif.current() else {
            panic!("expected RGBA")
        };
        assert_eq!(data, original);
    }

    #[test]
    fn rejects_invalid_canvas_and_frame_before_playback() {
        for name in ["truncated.gif", "wide.gif", "large.gif", "bad-frame.gif"] {
            assert!(open(name).is_err(), "accepted {name}");
        }
    }

    #[test]
    fn reports_a_broken_second_frame_only_when_due() {
        let mut gif = open("late-error.gif").unwrap();
        assert!(gif.next().unwrap().is_some());
        assert!(gif.next().is_err());
    }
}
