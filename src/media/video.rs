use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use super::{Frame, Matrix, validate_size};
use crate::AppResult;
use gst::{ClockTime, PadProbeReturn, PadProbeType, State};
use gstreamer as gst;
use gstreamer_app::{AppSink, AppSinkCallbacks};
use gstreamer_video as video;
use h264_reader::avcc::AvcDecoderConfigurationRecord;
use h264_reader::nal::sps::{ChromaFormat, FrameMbsFlags, SeqParameterSet};
use h264_reader::nal::{Nal, NalHeader, RefNal, UnitType};
use video::prelude::*;
use video::{
    VideoChromaSite, VideoColorMatrix, VideoColorRange, VideoColorimetry, VideoFormat, VideoFrame,
    VideoInfo, VideoTransferFunction, video_frame::Readable,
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

#[cfg(windows)]
struct PlaybackTimer;

#[cfg(windows)]
impl Drop for PlaybackTimer {
    fn drop(&mut self) {
        // SAFETY: each guard pairs with one successful timeBeginPeriod(1).
        unsafe { windows_sys::Win32::Media::timeEndPeriod(1) };
    }
}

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
    mapped: Option<MappedFrame>,
    loops: u64,
    paused: bool,
    #[cfg(windows)]
    timer: Option<PlaybackTimer>,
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
        guard_parser(&input, events.clone(), |caps| {
            let track = validate_format(caps)?;
            if !matches!(track.get::<&str>("stream-format")?, "avc" | "avc3")
                || track.get::<&str>("alignment")? != "au"
            {
                return Err("Expected MP4 AVC access units".into());
            }
            let config = track.get::<gst::Buffer>("codec_data")?;
            let prefix = avc_config(&config.map_readable()?)?;
            // h264parse otherwise lets the MP4 track header override the SPS on stream changes.
            caps.make_mut().structure_mut(0).unwrap().remove_fields([
                "width",
                "height",
                "colorimetry",
            ]);
            Ok(Some(prefix))
        });
        let upstream = input.clone();
        guard_parser(&output, events.clone(), move |caps| {
            validate_h264(caps)?;
            if !caps.structure(0).unwrap().has_field("colorimetry")
                && let Some(track) = upstream.peer().and_then(|pad| pad.current_caps())
                && let Some(s) = track.structure(0)
                && let Ok(color) = s.get::<&str>("colorimetry")
            {
                caps.make_mut().set("colorimetry", color);
            }
            Ok(None)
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
            #[cfg(windows)]
            timer: None,
        };
        player.set_paused(true)?;
        let preroll = player
            .sink
            .try_pull_preroll(ClockTime::ZERO)
            .ok_or("No H.264 video frame")?;
        player.mapped = Some(map_sample(&preroll)?);
        player.current()?;
        Ok(player)
    }

    pub(super) fn current(&self) -> AppResult<Frame<'_>> {
        nv12(self.mapped.as_ref().ok_or("No H.264 video frame")?)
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
        #[cfg(windows)]
        {
            // A 15.6 ms clock tick can push a due 30 fps sample past the next vblank.
            // SAFETY: this process only requests higher timer precision while playing.
            self.timer = (!paused && unsafe { windows_sys::Win32::Media::timeBeginPeriod(1) } == 0)
                .then(|| PlaybackTimer);
        }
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

fn guard_parser(
    pad: &gst::Pad,
    events: Arc<Events>,
    check: impl Fn(&mut gst::Caps) -> AppResult<Option<u8>> + Send + Sync + 'static,
) {
    let valid = AtomicBool::new(false);
    // Only the demuxed side uses length-prefixed MP4 access units.
    let prefix = AtomicU8::new(0);
    let mask = PadProbeType::EVENT_DOWNSTREAM | PadProbeType::BUFFER | PadProbeType::BUFFER_LIST;
    pad.add_probe(mask, move |pad, info| {
        if let Some(event) = info.event_mut() {
            if let gst::EventView::Caps(change) = event.view() {
                let mut caps = change.caps_owned();
                match check(&mut caps) {
                    Ok(size) => prefix.store(size.unwrap_or(0), Ordering::Relaxed),
                    Err(error) => {
                        valid.store(false, Ordering::Relaxed);
                        if let Some(element) = pad.parent_element() {
                            events.reject(&element, error);
                        }
                        return PadProbeReturn::Drop;
                    }
                }
                if caps != *change.caps() {
                    *event = gst::event::Caps::builder(&caps)
                        .seqnum(event.seqnum())
                        .build();
                }
                valid.store(true, Ordering::Relaxed);
            }
        } else {
            let n = usize::from(prefix.load(Ordering::Relaxed));
            if n != 0
                && let Err(error) = check_packets(info, n)
            {
                valid.store(false, Ordering::Relaxed);
                if let Some(element) = pad.parent_element() {
                    events.reject(&element, error);
                }
            }
            if !valid.load(Ordering::Relaxed) {
                info.flow_res = Err(gst::FlowError::NotNegotiated);
                return PadProbeReturn::Handled;
            }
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

fn avc_config(data: &[u8]) -> AppResult<u8> {
    let config =
        AvcDecoderConfigurationRecord::try_from(data).map_err(|_| "Invalid AVC configuration")?;
    // h264-reader 0.10's parameter-set iterator reads the header even for an empty last entry.
    let mut arrays = &data[6..];
    parameter_sets(
        &mut arrays,
        config.num_of_sequence_parameter_sets(),
        UnitType::SeqParameterSet,
    )?;
    let pps = *arrays.split_off_first().ok_or("Missing PPS count")?;
    parameter_sets(&mut arrays, usize::from(pps), UnitType::PicParameterSet)?;
    if config.chroma_format().is_some() {
        let ext = arrays.split_off(..4).ok_or("Truncated AVC extension")?;
        parameter_sets(
            &mut arrays,
            usize::from(ext[3]),
            UnitType::SeqParameterSetExtension,
        )?;
    }
    if !arrays.is_empty() {
        return Err("Trailing AVC configuration data".into());
    }
    Ok(config.length_size_minus_one() + 1)
}

fn parameter_sets(data: &mut &[u8], count: usize, expected: UnitType) -> AppResult<()> {
    for _ in 0..count {
        let (kind, unit) = read_nal(data, 2)?;
        if kind != expected || unit.len() < 2 {
            return Err("Invalid AVC parameter set".into());
        }
        if kind == UnitType::SeqParameterSet {
            validate_sps(unit)?;
        }
    }
    Ok(())
}

fn check_packets(info: &gst::PadProbeInfo<'_>, prefix: usize) -> AppResult<()> {
    let check = |buffer: &gst::BufferRef| access_unit(&buffer.map_readable()?, prefix);
    if let Some(list) = info.buffer_list() {
        list.iter().try_for_each(check)?;
    } else if let Some(buffer) = info.buffer() {
        check(buffer)?;
    }
    Ok(())
}

fn access_unit(mut data: &[u8], prefix: usize) -> AppResult<()> {
    while !data.is_empty() {
        let (kind, unit) = read_nal(&mut data, prefix)?;
        match kind {
            UnitType::SeqParameterSet => validate_sps(unit)?,
            UnitType::SubsetSeqParameterSet => return Err("Unsupported H.264 extension".into()),
            _ => {}
        }
    }
    Ok(())
}

fn read_nal<'a>(data: &mut &'a [u8], prefix: usize) -> AppResult<(UnitType, &'a [u8])> {
    let length = data.split_off(..prefix).ok_or("Truncated AVC length")?;
    let n = length
        .iter()
        .fold(0usize, |n, &byte| (n << 8) | usize::from(byte));
    let unit = data.split_off(..n).ok_or("Truncated AVC unit")?;
    let header =
        NalHeader::new(*unit.first().ok_or("Empty AVC unit")?).map_err(|_| "Invalid AVC header")?;
    // An Annex B decoder would otherwise see an additional unit after conversion.
    if memchr::memmem::find(unit, &[0, 0, 1]).is_some() {
        return Err("Unescaped AVC start code".into());
    }
    Ok((header.nal_unit_type(), unit))
}

fn validate_sps(data: &[u8]) -> AppResult<()> {
    let nal = RefNal::new(data, &[], true);
    let sps = SeqParameterSet::from_bits(nal.rbsp_bits()).map_err(|_| "Invalid H.264 SPS")?;
    if !matches!(sps.frame_mbs_flags, FrameMbsFlags::Frames)
        || !matches!(u8::from(sps.profile_idc), 66 | 77 | 100)
        || sps.chroma_info.chroma_format != ChromaFormat::YUV420
        || sps.chroma_info.bit_depth_luma_minus8 != 0
        || sps.chroma_info.bit_depth_chroma_minus8 != 0
    {
        return Err("Expected progressive 8-bit 4:2:0 H.264".into());
    }
    let transfer = sps
        .vui_parameters
        .as_ref()
        .and_then(|vui| vui.video_signal_type.as_ref())
        .and_then(|signal| signal.colour_description.as_ref())
        .map(|color| color.transfer_characteristics);
    if matches!(transfer, Some(16 | 18)) {
        return Err("HDR video is unsupported".into());
    }
    let (w, h) = sps.pixel_dimensions().map_err(|_| "Invalid H.264 crop")?;
    validate_size([w, h])?;
    // Visible caps omit coded surfaces. Allow only the last macroblock's 0–15 pixels of padding.
    let coded = [
        sps.pic_width_in_mbs() * 16,
        sps.pic_height_in_map_units() * 16,
    ];
    if validate_size(coded.map(|size| size - 15)).is_err() {
        return Err(format!("Oversized coded H.264 dimensions {}×{}", coded[0], coded[1]).into());
    }
    Ok(())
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

struct MappedFrame {
    frame: VideoFrame<Readable>,
    visible: [u32; 2],
}

fn map_sample(sample: &gst::SampleRef) -> AppResult<MappedFrame> {
    let caps = sample.caps().ok_or("Missing video caps")?;
    validate_format(caps)?;
    let info = VideoInfo::from_caps(caps)?;
    if info.format() != VideoFormat::Nv12 || !info.is_valid() {
        return Err("Expected NV12 video".into());
    }
    let buffer = sample.buffer_owned().ok_or("Missing video data")?;
    let frame =
        VideoFrame::from_buffer_readable(buffer, &info).map_err(|_| "Could not map NV12 frame")?;
    // VideoMeta can describe a larger allocation than the visible area in the caps.
    Ok(MappedFrame {
        frame,
        visible: [info.width(), info.height()],
    })
}

fn nv12(mapped: &MappedFrame) -> AppResult<Frame<'_>> {
    let frame = &mapped.frame;
    let size = mapped.visible;
    let stride = frame.plane_stride();
    let strides = [u32::try_from(stride[0])?, u32::try_from(stride[1])?];
    if frame.width() < size[0]
        || frame.height() < size[1]
        || strides[0] < size[0]
        || strides[1] < size[0]
        || strides[1] % 2 != 0
        || frame.is_interlaced()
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
    let par = frame.info().par();
    if par.numer() <= 0 || par.denom() <= 0 {
        return Err("Invalid pixel aspect ratio".into());
    }
    let site = frame.info().chroma_site();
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
        pixel_aspect: [par.numer() as u32, par.denom() as u32],
        chroma_cosited: [
            site.contains(VideoChromaSite::H_COSITED),
            site.contains(VideoChromaSite::V_COSITED),
        ],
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
    fn checks_coded_dimensions_in_configuration_and_access_units() {
        // Locally encoded SPS values for 1080p, portrait and 3840x2160 cropped to 1080p.
        let landscape: &[u8] = &[
            0x01, 0x42, 0xc0, 0x28, 0xff, 0xe1, 0x00, 0x1c, 0x67, 0x42, 0xc0, 0x28, 0xda, 0x01,
            0xe0, 0x08, 0x9f, 0x97, 0x01, 0x6a, 0x02, 0x02, 0x02, 0x80, 0x00, 0x00, 0x03, 0x00,
            0x80, 0x00, 0x00, 0x1e, 0x07, 0x8c, 0x19, 0x50, 0x01, 0x00, 0x04, 0x68, 0xce, 0x0f,
            0xc8,
        ];
        let portrait: &[u8] = &[
            0x01, 0x42, 0xc0, 0x28, 0xff, 0xe1, 0x00, 0x1c, 0x67, 0x42, 0xc0, 0x28, 0xda, 0x01,
            0x10, 0x0f, 0x1e, 0x5f, 0x01, 0x6a, 0x02, 0x02, 0x02, 0x80, 0x00, 0x00, 0x03, 0x00,
            0x80, 0x00, 0x00, 0x1e, 0x07, 0x8c, 0x19, 0x50, 0x01, 0x00, 0x04, 0x68, 0xce, 0x0f,
            0xc8,
        ];
        let cropped: &[u8] = &[
            0x01, 0x42, 0xc0, 0x33, 0xff, 0xe1, 0x00, 0x21, 0x67, 0x42, 0xc0, 0x33, 0xda, 0x00,
            0xf0, 0x01, 0x0f, 0xe0, 0x0f, 0x06, 0x00, 0x87, 0x70, 0x16, 0xa0, 0x20, 0x20, 0x28,
            0x00, 0x00, 0x03, 0x00, 0x08, 0x00, 0x00, 0x03, 0x01, 0xe0, 0x78, 0xc1, 0x95, 0x01,
            0x00, 0x04, 0x68, 0xce, 0x0f, 0xc8,
        ];
        assert_eq!(avc_config(landscape).unwrap(), 4);
        assert_eq!(avc_config(portrait).unwrap(), 4);
        assert!(avc_config(cropped).is_err());
        assert!(avc_config(&cropped[..9]).is_err());
        // The second purported PPS is actually the 4K SPS.
        let mut misplaced = landscape.to_vec();
        misplaced[36] = 2;
        misplaced.extend_from_slice(&cropped[6..41]);
        assert!(avc_config(&misplaced).is_err());
        let mut au = vec![0, 2, 9, 16];
        au.extend_from_slice(&cropped[6..41]);
        assert!(access_unit(&au, 2).is_err());
        assert!(access_unit(&[0, 0, 0, 9, 0x67], 4).is_err());
        assert!(access_unit(&[0, 0], 2).is_err());
    }

    #[test]
    fn rejects_empty_truncated_and_mislabeled_parameter_sets() {
        let header = [1, 100, 0, 30, 0xff];
        for arrays in [
            &[0xe1, 0, 0, 0][..],
            &[0xe1, 0, 2, 0x68, 0x80, 0],
            &[0xe0, 1, 0, 0],
            &[0xe0, 1, 0, 1, 0x68],
            &[0xe0, 1, 0, 4, 0x68, 0x80],
            &[0xe0, 0, 0xfd, 0xf8, 0xf8, 1, 0, 0],
            &[0xe0, 0, 0xfd, 0xf8, 0xf8, 1, 0, 2, 0x67, 0x80],
        ] {
            assert!(
                avc_config(&[&header, arrays].concat()).is_err(),
                "{arrays:?}"
            );
        }
    }

    #[test]
    fn rejects_unescaped_annex_b_start_codes_in_avc_units() {
        assert!(access_unit(&[0, 6, 0x41, 0, 0, 3, 1, 0x80], 2).is_ok());
        assert!(access_unit(&[0, 6, 0x41, 0, 0, 1, 0x67, 0x80], 2).is_err());
        assert!(
            avc_config(&[1, 66, 0, 30, 0xff, 0xe0, 1, 0, 6, 0x68, 0, 0, 1, 0x67, 0x80]).is_err()
        );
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
        let mut bytes = vec![0u8; 64];
        bytes[2] = 42;
        bytes[40] = 128;
        let mut buffer = gst::Buffer::from_mut_slice(bytes);
        video::VideoMeta::add_full(
            buffer.get_mut().unwrap(),
            video::VideoFrameFlags::empty(),
            VideoFormat::Nv12,
            8,
            4,
            &[2, 40],
            &[8, 12],
        )
        .unwrap();
        let caps = gst::Caps::builder("video/x-raw")
            .field("format", "NV12")
            .field("width", 4)
            .field("height", 2)
            .field("pixel-aspect-ratio", gst::Fraction::new(4, 3))
            .field("chroma-site", "mpeg2")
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
            pixel_aspect,
            chroma_cosited,
        } = nv12(&mapped).unwrap()
        else {
            panic!("expected NV12");
        };
        assert_eq!(size, [4, 2]);
        assert_eq!(pixel_aspect, [4, 3]);
        assert_eq!(chroma_cosited, [true, false]);
        assert_eq!(strides, [8, 12]);
        assert_eq!((y[0], uv[0]), (42, 128));
        assert_eq!(matrix, Matrix::Bt709);
        assert!(full_range);
    }
}
