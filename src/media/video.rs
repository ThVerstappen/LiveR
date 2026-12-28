use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use super::{Frame, Matrix, validate_size};
use crate::AppResult;
use gst::{ClockTime, PadProbeReturn, PadProbeType, State};
use gstreamer as gst;
use gstreamer_app::{AppSink, AppSinkCallbacks};
use gstreamer_video as video;
use video::prelude::*;
use video::{
    VideoColorMatrix, VideoColorRange, VideoColorimetry, VideoFormat, VideoFrame, VideoInfo,
    VideoTransferFunction, video_frame::Readable,
};

const DECODERS: &[&str] = &[
    #[cfg(windows)]
    "d3d11h264dec",
    #[cfg(target_os = "macos")]
    "vtdec_hw",
    #[cfg(target_os = "linux")]
    "vah264dec",
    "openh264dec",
    "avdec_h264",
];

type Wake = Arc<dyn Fn() + Send + Sync>;

#[derive(Default)]
struct Events {
    error: OnceLock<String>,
    eos: AtomicBool,
    wake: Mutex<Option<Wake>>,
    decoded: AtomicU64,
}

impl Events {
    fn reject(&self, element: &gst::Element, reason: impl ToString) {
        // Posting an error can release state() before the bus handler sees the message.
        let reason = self.error.get_or_init(|| reason.to_string());
        gst::element_error!(element, gst::StreamError::Format, ("{reason}"));
    }

    fn notify(&self) {
        let wake = self.wake.lock().unwrap().clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    fn check(&self) -> AppResult<()> {
        if let Some(error) = self.error.get() {
            return Err(error.clone().into());
        }
        Ok(())
    }
}

pub(super) struct Video {
    pipeline: gst::Pipeline,
    sink: AppSink,
    events: Arc<Events>,
    decoder: &'static str,
    mapped: Option<VideoFrame<Readable>>,
    loops: u64,
    paused: bool,
}

impl Video {
    pub(super) fn open(path: &Path) -> AppResult<Self> {
        gst::init()?;
        let mut errors = Vec::new();
        for &name in DECODERS {
            if gst::ElementFactory::find(name).is_some() {
                match Self::with_decoder(path, name) {
                    Ok(player) => return Ok(player),
                    Err(error) => errors.push(format!("{name}: {error}")),
                }
            }
        }
        if errors.is_empty() {
            return Err("No supported H.264 decoder installed".into());
        }
        Err(errors.join("; ").into())
    }

    fn with_decoder(path: &Path, name: &'static str) -> AppResult<Self> {
        let pipeline = gst::Pipeline::new();
        let src = gst::ElementFactory::make("filesrc")
            .property("location", path.to_str().ok_or("Invalid video path")?)
            .build()?;
        let demux = gst::ElementFactory::make("qtdemux").build()?;
        let parser = gst::ElementFactory::make("h264parse").build()?;
        let decoder = gst::ElementFactory::make(name).build()?;
        let convert = gst::ElementFactory::make("videoconvert").build()?;
        let caps = gst::Caps::builder("video/x-raw")
            .field("format", "NV12")
            .build();
        let sink = AppSink::builder()
            .caps(&caps)
            .sync(true)
            .max_buffers(2)
            .drop(true)
            .enable_last_sample(false)
            .wait_on_eos(false)
            .build();
        pipeline.add_many([&src, &demux, &parser, &decoder, &convert, sink.upcast_ref()])?;
        src.link(&demux)?;
        gst::Element::link_many([&parser, &decoder, &convert, sink.upcast_ref()])?;

        let input = parser
            .static_pad("sink")
            .ok_or("Missing H.264 parser input")?;
        let output = parser
            .static_pad("src")
            .ok_or("Missing H.264 parser output")?;
        let events = Arc::new(Events::default());
        guard_caps(&input, events.clone(), |caps| {
            validate_format(caps)?;
            // h264parse otherwise lets the MP4 track header override the SPS on stream changes.
            caps.make_mut().structure_mut(0).unwrap().remove_fields([
                "width",
                "height",
                "colorimetry",
            ]);
            Ok(())
        });
        let upstream = input.clone();
        guard_caps(&output, events.clone(), move |caps| {
            validate_h264(caps)?;
            if !caps.structure(0).unwrap().has_field("colorimetry")
                && let Some(track) = upstream.peer().and_then(|pad| pad.current_caps())
                && let Some(s) = track.structure(0)
                && let Ok(color) = s.get::<&str>("colorimetry")
            {
                caps.make_mut().set("colorimetry", color);
            }
            Ok(())
        });
        let selected = input.clone();
        let tracks = events.clone();
        demux.connect_no_more_pads(move |demux| {
            if !selected.is_linked() {
                tracks.reject(demux, "No compatible H.264 video track");
            }
        });
        demux.connect_pad_added(move |_, pad| {
            if !input.is_linked()
                && let Some(caps) = pad.current_caps()
                && caps
                    .structure(0)
                    .is_some_and(|s| s.has_name("video/x-h264"))
            {
                let _ = pad.link(&input);
            }
        });

        let counter = events.clone();
        decoder
            .static_pad("src")
            .ok_or("Missing decoder output")?
            .add_probe(
                PadProbeType::BUFFER | PadProbeType::BUFFER_LIST,
                move |_, info| {
                    let n = info.buffer_list().map_or(1, |buffers| buffers.len() as u64);
                    counter.decoded.fetch_add(n, Ordering::Relaxed);
                    PadProbeReturn::Ok
                },
            );
        let samples = events.clone();
        sink.set_callbacks(
            AppSinkCallbacks::builder()
                .new_sample(move |_| {
                    samples.notify();
                    Ok(gst::FlowSuccess::Ok)
                })
                .build(),
        );
        let messages = events.clone();
        pipeline
            .bus()
            .ok_or("Missing pipeline bus")?
            .set_sync_handler(move |_, message| {
                match message.view() {
                    gst::MessageView::Error(error) => {
                        let _ = messages.error.set(error.error().to_string());
                        messages.notify();
                    }
                    gst::MessageView::Eos(_) => {
                        messages.eos.store(true, Ordering::Release);
                        messages.notify();
                    }
                    _ => {}
                }
                gst::BusSyncReply::Drop
            });

        let mut player = Self {
            pipeline,
            sink,
            events,
            decoder: name,
            mapped: None,
            loops: 0,
            paused: false,
        };
        player.set_paused(true)?;
        let preroll = player
            .sink
            .try_pull_preroll(ClockTime::ZERO)
            .ok_or("No H.264 video frame")?;
        nv12(&map_sample(&preroll)?)?;
        Ok(player)
    }

    pub(super) fn set_paused(&mut self, paused: bool) -> AppResult<()> {
        let target = if paused {
            State::Paused
        } else {
            State::Playing
        };
        let request = self.pipeline.set_state(target);
        let (result, state, pending) = self.pipeline.state(ClockTime::from_seconds(5));
        self.events.check()?;
        request?;
        result?;
        if state != target || pending != State::VoidPending {
            return Err(format!("Timed out waiting for {target:?}").into());
        }
        self.paused = paused;
        Ok(())
    }

    pub(super) fn set_wake(&mut self, wake: Wake) {
        *self.events.wake.lock().unwrap() = Some(wake);
        // A late subscriber may have missed the final sample and EOS.
        if !self.paused {
            self.events.notify();
        }
    }

    pub(super) fn poll(&mut self) -> AppResult<Option<Frame<'_>>> {
        self.events.check()?;
        if self.paused {
            return Ok(None);
        }
        let eos = self.events.eos.swap(false, Ordering::AcqRel);
        // A slow renderer only needs the newest of the two clock-synchronised samples.
        let first = self.sink.try_pull_sample(ClockTime::ZERO);
        let sample = self.sink.try_pull_sample(ClockTime::ZERO).or(first);
        if eos {
            self.pipeline.seek_simple(
                gst::SeekFlags::FLUSH | gst::SeekFlags::KEY_UNIT,
                ClockTime::ZERO,
            )?;
            self.loops += 1;
        }
        let Some(sample) = sample else {
            return Ok(None);
        };
        let frame = self.mapped.insert(map_sample(&sample)?);
        Ok(Some(nv12(frame)?))
    }

    pub(super) fn decoded(&self) -> u64 {
        self.events.decoded.load(Ordering::Relaxed)
    }

    pub(super) fn loops(&self) -> u64 {
        self.loops
    }

    pub(super) fn decoder(&self) -> &str {
        self.decoder
    }
}

impl Drop for Video {
    fn drop(&mut self) {
        let _ = self.pipeline.set_state(State::Null);
    }
}

fn guard_caps(
    pad: &gst::Pad,
    events: Arc<Events>,
    check: impl Fn(&mut gst::Caps) -> AppResult<()> + Send + Sync + 'static,
) {
    let valid = AtomicBool::new(false);
    let mask = PadProbeType::EVENT_DOWNSTREAM | PadProbeType::BUFFER | PadProbeType::BUFFER_LIST;
    pad.add_probe(mask, move |pad, info| {
        if let Some(event) = info.event_mut() {
            if let gst::EventView::Caps(change) = event.view() {
                let mut caps = change.caps_owned();
                if let Err(error) = check(&mut caps) {
                    valid.store(false, Ordering::Relaxed);
                    if let Some(element) = pad.parent_element() {
                        events.reject(&element, error);
                    }
                    return PadProbeReturn::Drop;
                }
                if caps != *change.caps() {
                    *event = gst::event::Caps::builder(&caps)
                        .seqnum(event.seqnum())
                        .build();
                }
                valid.store(true, Ordering::Relaxed);
            }
        } else if !valid.load(Ordering::Relaxed) {
            info.flow_res = Err(gst::FlowError::NotNegotiated);
            return PadProbeReturn::Handled;
        }
        PadProbeReturn::Ok
    });
}

fn validate_format(caps: &gst::CapsRef) -> AppResult<&gst::StructureRef> {
    let s = caps
        .structure(0)
        .filter(|_| caps.is_fixed())
        .ok_or("Invalid video caps")?;
    validate_size([
        s.get::<i32>("width")?.try_into()?,
        s.get::<i32>("height")?.try_into()?,
    ])?;
    if s.get_optional::<&str>("interlace-mode")?
        .is_some_and(|mode| mode != "progressive")
    {
        return Err("Interlaced video is unsupported".into());
    }
    let color = s
        .get_optional::<&str>("colorimetry")?
        .map(str::parse::<VideoColorimetry>)
        .transpose()?;
    if s.has_field("mastering-display-info")
        || s.has_field("content-light-level")
        || matches!(
            color.map(|c| c.transfer()),
            Some(VideoTransferFunction::Smpte2084 | VideoTransferFunction::AribStdB67)
        )
    {
        return Err("HDR video is unsupported".into());
    }
    Ok(s)
}

fn validate_h264(caps: &gst::CapsRef) -> AppResult<()> {
    let s = validate_format(caps)?;
    if !s.has_name("video/x-h264")
        || !matches!(
            s.get::<&str>("profile")?,
            "constrained-baseline"
                | "baseline"
                | "main"
                | "high"
                | "progressive-high"
                | "constrained-high"
        )
        || s.get::<&str>("coded-picture-structure")? != "frame"
        || s.get::<&str>("chroma-format")? != "4:2:0"
        || s.get::<u32>("bit-depth-luma")? != 8
        || s.get::<u32>("bit-depth-chroma")? != 8
    {
        return Err("Expected progressive 8-bit 4:2:0 H.264".into());
    }
    Ok(())
}

fn map_sample(sample: &gst::SampleRef) -> AppResult<VideoFrame<Readable>> {
    let caps = sample.caps().ok_or("Missing video caps")?;
    validate_format(caps)?;
    let info = VideoInfo::from_caps(caps)?;
    if info.format() != VideoFormat::Nv12 || !info.is_valid() {
        return Err("Expected NV12 video".into());
    }
    let buffer = sample.buffer_owned().ok_or("Missing video data")?;
    VideoFrame::from_buffer_readable(buffer, &info).map_err(|_| "Could not map NV12 frame".into())
}

fn nv12(frame: &VideoFrame<Readable>) -> AppResult<Frame<'_>> {
    let size = [frame.width(), frame.height()];
    let stride = frame.plane_stride();
    let strides = [u32::try_from(stride[0])?, u32::try_from(stride[1])?];
    if strides[0] < size[0] || strides[1] < size[0] || strides[1] % 2 != 0 || frame.is_interlaced()
    {
        return Err("Invalid NV12 frame layout".into());
    }
    for (plane, stride) in strides.iter().enumerate() {
        let len = stride
            .checked_mul(frame.plane_height(plane as u32))
            .ok_or("Invalid NV12 stride")?;
        if frame.plane_offset()[plane].saturating_add(len as usize) > frame.buffer().size() {
            return Err("Truncated NV12 plane".into());
        }
    }
    let color = frame.info().colorimetry();
    let matrix = match color.matrix() {
        VideoColorMatrix::Bt601 => Matrix::Bt601,
        VideoColorMatrix::Bt709 => Matrix::Bt709,
        VideoColorMatrix::Bt2020 => Matrix::Bt2020,
        _ => return Err("Unsupported NV12 color matrix".into()),
    };
    Ok(Frame::Nv12 {
        size,
        y: frame.plane_data(0)?,
        uv: frame.plane_data(1)?,
        strides,
        matrix,
        full_range: color.range() == VideoColorRange::Range0_255,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    #[test]
    fn wakes_for_due_frames_and_loops() {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/short.mp4");
        let mut video = Video::open(&path).unwrap();
        assert!(video.poll().unwrap().is_none());
        let (tx, rx) = std::sync::mpsc::channel();
        video.set_wake(Arc::new(move || {
            let _ = tx.send(());
        }));
        let start = Instant::now();
        video.set_paused(false).unwrap();
        loop {
            rx.recv_timeout(Duration::from_secs(3)).unwrap();
            assert!(start.elapsed() < Duration::from_secs(5), "no loop");
            let Some(Frame::Nv12 {
                size,
                matrix,
                full_range,
                ..
            }) = video.poll().unwrap()
            else {
                continue;
            };
            assert_eq!(size, [320, 180]);
            assert_eq!(matrix, Matrix::Bt709);
            assert!(!full_range);
            if video.loops() > 0 && video.decoded() > 30 {
                break;
            }
        }
        assert!(start.elapsed() >= Duration::from_millis(900));
    }

    #[test]
    fn rejects_unsupported_stream_changes() {
        gst::init().unwrap();
        let good = gst::Caps::builder("video/x-h264")
            .field("width", 1080)
            .field("height", 1920)
            .field("profile", "high")
            .field("coded-picture-structure", "frame")
            .field("chroma-format", "4:2:0")
            .field("bit-depth-luma", 8u32)
            .field("bit-depth-chroma", 8u32)
            .field("colorimetry", "bt709")
            .build();
        validate_h264(&good).unwrap();

        for (field, value) in [
            ("profile", "high-10"),
            ("coded-picture-structure", "field"),
            ("interlace-mode", "mixed"),
            ("chroma-format", "4:2:2"),
            ("colorimetry", "bt2100-pq"),
            ("colorimetry", "bt2100-hlg"),
            ("colorimetry", "invalid"),
            ("content-light-level", "1000:300"),
        ] {
            let mut changed = good.clone();
            changed.make_mut().set(field, value);
            assert!(validate_h264(&changed).is_err(), "{changed}");
        }
        for (w, h) in [(1921, 100), (1600, 1600), (-10, 20), (0, 10)] {
            let mut changed = good.clone();
            changed.make_mut().set("width", w);
            changed.make_mut().set("height", h);
            assert!(validate_h264(&changed).is_err(), "{changed}");
        }
        for field in ["bit-depth-luma", "bit-depth-chroma"] {
            let mut changed = good.clone();
            changed.make_mut().set(field, 10u32);
            assert!(validate_h264(&changed).is_err(), "{changed}");
        }
        assert!(validate_h264(&gst::Caps::new_empty_simple("video/x-h264")).is_err());
    }

    #[test]
    fn reads_plane_offsets_padding_and_full_range() {
        gst::init().unwrap();
        let mut bytes = vec![0u8; 32];
        bytes[2] = 42;
        bytes[20] = 128;
        let mut buffer = gst::Buffer::from_mut_slice(bytes);
        video::VideoMeta::add_full(
            buffer.get_mut().unwrap(),
            video::VideoFrameFlags::empty(),
            VideoFormat::Nv12,
            4,
            2,
            &[2, 20],
            &[8, 12],
        )
        .unwrap();
        let caps = gst::Caps::builder("video/x-raw")
            .field("format", "NV12")
            .field("width", 4)
            .field("height", 2)
            .field("colorimetry", "1:3:5:1")
            .build();
        let sample = gst::Sample::builder().buffer(&buffer).caps(&caps).build();
        let mapped = map_sample(&sample).unwrap();
        let Frame::Nv12 {
            size,
            y,
            uv,
            strides,
            matrix,
            full_range,
        } = nv12(&mapped).unwrap()
        else {
            panic!("expected NV12");
        };
        assert_eq!(size, [4, 2]);
        assert_eq!(strides, [8, 12]);
        assert_eq!((y[0], uv[0]), (42, 128));
        assert_eq!(matrix, Matrix::Bt709);
        assert!(full_range);
    }
}
