use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use liver::{AppResult, Desktop, DesktopEvent, Pause, Player, Source};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::window::{Window, WindowId};

const CONTROL_SIZE: LogicalSize<u32> = LogicalSize::new(530, 72);

enum Event {
    Desktop,
    Sample,
}

fn source_from_args(mut args: impl Iterator<Item = std::ffi::OsString>) -> AppResult<Source> {
    let Some(path) = args.next() else {
        return Ok(Source::Scene);
    };
    if args.next().is_some() {
        return Err("usage: desktop [local.mp4 | local.gif]".into());
    }
    Source::from_path(path.into())
}

fn shortcut(key: &Key, physical: PhysicalKey) -> Option<KeyCode> {
    match key {
        Key::Named(NamedKey::Escape) => Some(KeyCode::Escape),
        Key::Named(NamedKey::Space) => Some(KeyCode::Space),
        Key::Character(c) if c.eq_ignore_ascii_case("p") => Some(KeyCode::KeyP),
        Key::Character(c) if c.eq_ignore_ascii_case("r") => Some(KeyCode::KeyR),
        Key::Unidentified(_) => match physical {
            PhysicalKey::Code(code) => Some(code),
            _ => None,
        },
        _ => None,
    }
}

fn retry_delay(failures: u32, bounded: bool) -> Option<Duration> {
    if bounded && failures >= 6 {
        return None;
    }
    Some(Duration::from_millis(250 << failures.min(4)))
}

fn preview_hidden_state(preview: bool, focused: bool, occluded: bool, minimized: bool) -> bool {
    preview && (!focused || occluded || minimized)
}

struct Session {
    player: Player,
    previous: Option<Source>,
    proxy: EventLoopProxy<Event>,
    desktop: Desktop,
    instance: wgpu::Instance,
    control: Arc<Window>,
    preview: bool,
    preview_occluded: bool,
    retry_at: Option<Instant>,
    failures: u32,
    start: Instant,
    trace: bool,
    first_frame: bool,
    media_failed: bool,
}

impl Session {
    fn new(
        event_loop: &ActiveEventLoop,
        proxy: EventLoopProxy<Event>,
        pending: Arc<AtomicBool>,
        source: &Source,
    ) -> AppResult<Self> {
        let player = Player::open(source)?;
        let attributes = Window::default_attributes()
            .with_title("LiveR")
            .with_active(false)
            .with_inner_size(CONTROL_SIZE)
            .with_resizable(false);
        #[cfg(target_os = "linux")]
        let attributes = {
            use winit::platform::wayland::WindowAttributesExtWayland;
            attributes.with_name("liver", "liver")
        };
        let control = Arc::new(event_loop.create_window(attributes)?);
        // The Win32 composition visual needs DX12. Probing Vulkan also loads both GPU drivers.
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: if cfg!(windows) {
                wgpu::Backends::DX12
            } else {
                wgpu::Backends::PRIMARY
            },
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let games = vec![
            "game.exe".into(),
            "com.example.game".into(),
            "liver-test-game".into(),
        ];
        let desktop_events = proxy.clone();
        let mut desktop = Desktop::new(control.clone(), games, move || {
            if !pending.swap(true, Ordering::Relaxed) {
                let _ = desktop_events.send_event(Event::Desktop);
            }
        });

        // A Wayland control window needs an initial buffer to be mapped.
        desktop.preview(&instance)?;
        desktop.render()?;
        desktop.detach();
        let mut session = Self {
            player,
            previous: None,
            proxy,
            desktop,
            instance,
            control,
            preview: false,
            preview_occluded: false,
            retry_at: None,
            failures: 0,
            start: Instant::now(),
            trace: std::env::var_os("LIVER_TRACE_FRAMES").is_some(),
            first_frame: true,
            media_failed: false,
        };
        session.bind_player();
        session.connect();
        Ok(session)
    }

    fn bind_player(&mut self) {
        self.media_failed = false;
        if let Some(decoder) = self.player.decoder() {
            eprintln!("LiveR: decoder={decoder}");
        }
        let proxy = self.proxy.clone();
        self.player.set_wake(move || {
            let _ = proxy.send_event(Event::Sample);
        });
    }

    fn connect(&mut self) {
        self.set_paused(true);
        self.retry_at = None;
        let result = if self.preview {
            self.desktop.preview(&self.instance)
        } else {
            self.desktop.attach(&self.instance)
        };
        match result {
            Ok(()) => {
                if self.desktop.pause().paused() {
                    self.failures = 0;
                }
                self.first_frame = true;
                self.status();
            }
            Err(error) => self.lost(error),
        }
    }

    fn lost(&mut self, error: Box<dyn std::error::Error>) {
        self.set_paused(true);
        self.desktop.detach();
        let delay = retry_delay(self.failures, cfg!(windows) || self.preview);
        self.failures = self.failures.saturating_add(1);
        self.retry_at = delay.map(|delay| Instant::now() + delay);
        if self.failures == 1 || delay.is_none() {
            eprintln!("LiveR: {error}. Press R to retry or P for preview.");
        }
        self.status();
    }

    fn media_error(&mut self, error: Box<dyn std::error::Error>) {
        self.player.stop();
        if let Some(previous) = self.previous.take() {
            match self.player.replace(&previous) {
                Ok(_) => {
                    self.bind_player();
                    self.first_frame = true;
                    eprintln!("LiveR: restored previous source after: {error}");
                    self.control
                        .set_title(&format!("LiveR · Restored previous source · {error}"));
                    self.set_paused(self.desktop.pause().paused() || self.preview_hidden());
                    return;
                }
                Err(restore) => eprintln!("LiveR: cannot restore previous source: {restore}"),
            }
        }
        self.retry_at = None;
        self.desktop.detach();
        self.media_failed = true;
        eprintln!("LiveR: media stopped: {error}");
        self.control
            .set_title(&format!("LiveR · {error} · Esc quit"));
    }

    fn set_paused(&mut self, paused: bool) {
        if let Err(error) = self.player.set_paused(paused) {
            self.media_error(error);
        }
    }

    fn log(&self, state: &str) {
        let counts = self.player.counters();
        #[cfg(windows)]
        if self.trace
            && let Some(stats) = self.desktop.frame_statistics()
        {
            eprintln!(
                "{:.6}s {state} frames={} decoded={} loops={} dxgi={} refresh={} sync={} qpc={}",
                self.start.elapsed().as_secs_f64(),
                counts.presented,
                counts.decoded,
                counts.loops,
                stats.PresentCount,
                stats.PresentRefreshCount,
                stats.SyncRefreshCount,
                stats.SyncQPCTime,
            );
            return;
        }
        eprintln!(
            "{:.6}s {state} frames={} decoded={} loops={}",
            self.start.elapsed().as_secs_f64(),
            counts.presented,
            counts.decoded,
            counts.loops
        );
    }

    fn status(&mut self) {
        let pause = *self.desktop.pause();
        if self.trace {
            self.log("transition");
        }
        self.set_paused(pause.paused() || self.preview_hidden());
        if self.media_failed {
            return;
        }
        let state = match pause {
            Pause {
                target_lost: true, ..
            } if self.retry_at.is_none() => "Unavailable",
            Pause {
                target_lost: true, ..
            } => "Reconnecting",
            Pause { manual: true, .. } => "Paused",
            Pause {
                listed_game: true, ..
            } => "Game",
            Pause {
                fullscreen: true, ..
            } => "Fullscreen",
            _ if self.preview => "Preview",
            _ => "Playing",
        };
        let mode = if self.preview { "desktop" } else { "preview" };
        self.control.set_title(&format!(
            "LiveR · {state} · Space pause/resume · P {mode} · R retry · Esc quit"
        ));
        self.log(state);
        if !pause.paused() {
            self.first_frame = true;
        }
    }

    fn preview_hidden(&self) -> bool {
        preview_hidden_state(
            self.preview,
            self.control.has_focus(),
            self.preview_occluded,
            self.control.is_minimized() == Some(true),
        )
    }

    fn refresh(&mut self) {
        let before = *self.desktop.pause();
        if before.target_lost || self.preview {
            return;
        }
        match self.desktop.refresh() {
            Ok(DesktopEvent::TargetLost) => self.lost("desktop target lost".into()),
            Err(error) => self.lost(error),
            Ok(_) if self.desktop.pause() != &before => self.status(),
            _ => {}
        }
    }

    fn tick(&mut self, event_loop: &ActiveEventLoop) {
        let now = Instant::now();
        if self.retry_at.is_some_and(|at| at <= now) {
            self.connect();
        }
        if self.desktop.next_check().is_some_and(|at| at <= now) {
            self.refresh();
        }
        let paused = self.desktop.pause().paused() || self.preview_hidden();
        self.set_paused(paused);
        if !paused {
            match self.desktop.render_player(&mut self.player) {
                Ok(true) => {
                    self.failures = 0;
                    if self.trace || self.first_frame {
                        self.log("presented");
                        self.first_frame = false;
                    }
                }
                Ok(false) => {}
                Err(error) if self.desktop.pause().target_lost => self.lost(error),
                Err(error) => self.media_error(error),
            }
        }
        let frame = self.player.next_deadline();
        let deadline = [self.retry_at, frame, self.desktop.next_check()]
            .into_iter()
            .flatten()
            .min();
        event_loop.set_control_flow(deadline.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

struct App {
    source: Source,
    proxy: EventLoopProxy<Event>,
    pending: Arc<AtomicBool>,
    session: Option<Session>,
    error: Option<Box<dyn std::error::Error>>,
}

impl ApplicationHandler<Event> for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.session.is_none() {
            match Session::new(
                event_loop,
                self.proxy.clone(),
                self.pending.clone(),
                &self.source,
            ) {
                Ok(session) => self.session = Some(session),
                Err(error) => {
                    self.error = Some(error);
                    event_loop.exit();
                }
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: Event) {
        if let Some(session) = &mut self.session {
            if matches!(event, Event::Desktop) {
                self.pending.store(false, Ordering::Relaxed);
                #[cfg(windows)]
                if session.desktop.take_shell_change()
                    && session.desktop.pause().target_lost
                    && !session.preview
                {
                    session.failures = 0;
                    session.retry_at = Some(Instant::now());
                }
                session.refresh();
            }
            session.tick(event_loop);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(session) = self.session.as_mut().filter(|s| s.control.id() == id) else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Occluded(occluded) => {
                session.preview_occluded = occluded;
                session.tick(event_loop);
            }
            WindowEvent::Focused(_) => {
                session.tick(event_loop);
            }
            WindowEvent::DroppedFile(path) => {
                session.set_paused(true);
                match Source::from_path(path).and_then(|source| session.player.replace(&source)) {
                    Ok(previous) => {
                        if !session.media_failed && previous.is_some() {
                            session.previous = previous;
                        }
                        session.bind_player();
                        if session.desktop.pause().target_lost {
                            session.connect();
                        } else {
                            session.status();
                        }
                    }
                    Err(error) => {
                        session.status();
                        eprintln!("LiveR: source unchanged: {error}");
                        session.control.set_title(&format!("LiveR · {error}"));
                    }
                }
                session.tick(event_loop);
            }
            WindowEvent::KeyboardInput {
                event,
                is_synthetic: false,
                ..
            } if event.state == ElementState::Pressed && !event.repeat => {
                match shortcut(&event.logical_key, event.physical_key) {
                    Some(KeyCode::Escape) => event_loop.exit(),
                    Some(KeyCode::Space) => {
                        if session.desktop.pause().manual {
                            session.refresh();
                        }
                        session
                            .desktop
                            .set_manual_pause(!session.desktop.pause().manual);
                        session.status();
                    }
                    Some(KeyCode::KeyP) => {
                        session.preview = !session.preview;
                        let size = if session.preview {
                            LogicalSize::new(960, 540)
                        } else {
                            CONTROL_SIZE
                        };
                        let _ = session.control.request_inner_size(size);
                        session.failures = 0;
                        session.connect();
                    }
                    Some(KeyCode::KeyR) => {
                        session.failures = 0;
                        session.connect();
                    }
                    _ => {}
                }
                session.tick(event_loop);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(session) = &mut self.session {
            session.tick(event_loop);
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(mut session) = self.session.take() {
            session.player.stop();
            session.desktop.detach();
            session.log("detached");
        }
    }
}

fn main() -> AppResult<()> {
    let source = source_from_args(std::env::args_os().skip(1))?;
    let event_loop = EventLoop::<Event>::with_user_event().build()?;
    let mut app = App {
        source,
        proxy: event_loop.create_proxy(),
        pending: Arc::new(AtomicBool::new(false)),
        session: None,
        error: None,
    };
    event_loop.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejected_replacement_keeps_the_previous_player() {
        let mut player = Player::open(&Source::Scene).unwrap();
        player.set_paused(false).unwrap();
        let before = player.next_deadline().unwrap();
        for file in ["invalid.mp4", "wide.gif", "truncated.gif"] {
            let path = std::path::Path::new("tests/fixtures").join(file);
            assert!(
                Source::from_path(path)
                    .and_then(|source| player.replace(&source))
                    .is_err()
            );
            assert_eq!(player.next_deadline(), Some(before));
        }
        player
            .replace(&Source::Gif("tests/fixtures/transparent.gif".into()))
            .unwrap();
        assert!(player.next_deadline().is_none(), "new player starts paused");
    }

    #[test]
    fn command_line_accepts_one_local_source_or_the_default_scene() {
        assert_eq!(source_from_args(std::iter::empty()).unwrap(), Source::Scene);
        let gif = "tests/fixtures/transparent.gif";
        let video = "tests/fixtures/short.mp4";
        assert_eq!(
            source_from_args([gif.into()].into_iter()).unwrap(),
            Source::Gif(gif.into())
        );
        assert_eq!(
            source_from_args([video.into()].into_iter()).unwrap(),
            Source::Video(video.into())
        );
        assert!(source_from_args([gif.into(), video.into()].into_iter()).is_err());
    }

    #[cfg(all(windows, target_env = "msvc"))]
    #[test]
    fn executable_declares_support_for_layered_child_windows() {
        use std::ptr::null_mut;
        use windows_sys::Win32::System::LibraryLoader::{
            FindResourceW, LoadResource, LockResource, SizeofResource,
        };
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CREATEPROCESS_MANIFEST_RESOURCE_ID, RT_MANIFEST,
        };

        // Check the linked resource, since a launch from a terminal can mask a missing manifest.
        unsafe {
            let resource = FindResourceW(
                null_mut(),
                CREATEPROCESS_MANIFEST_RESOURCE_ID as _,
                RT_MANIFEST,
            );
            assert!(!resource.is_null(), "missing application manifest");
            let size = SizeofResource(null_mut(), resource) as usize;
            let data = LockResource(LoadResource(null_mut(), resource)).cast::<u8>();
            assert!(!data.is_null() && size > 0);
            let xml = std::str::from_utf8(std::slice::from_raw_parts(data, size)).unwrap();
            assert!(xml.contains("8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a"));
        }
    }

    #[test]
    fn virtual_keyboard_symbols_take_priority_over_scancodes() {
        let key = PhysicalKey::Code(KeyCode::Escape);
        assert_eq!(
            shortcut(&Key::Named(NamedKey::Space), key),
            Some(KeyCode::Space)
        );
        assert_eq!(
            shortcut(&Key::Character("P".into()), key),
            Some(KeyCode::KeyP)
        );
    }

    #[test]
    fn retries_back_off_and_stop_on_windows() {
        assert_eq!(retry_delay(0, true), Some(Duration::from_millis(250)));
        assert_eq!(retry_delay(1, true), Some(Duration::from_millis(500)));
        assert_eq!(retry_delay(2, true), Some(Duration::from_secs(1)));
        assert_eq!(retry_delay(5, true), Some(Duration::from_secs(4)));
        assert_eq!(retry_delay(6, true), None);
        assert_eq!(retry_delay(u32::MAX, false), Some(Duration::from_secs(4)));
    }

    #[test]
    fn preview_focus_only_pauses_preview() {
        assert!(preview_hidden_state(true, false, false, false));
        assert!(preview_hidden_state(true, true, true, false));
        assert!(!preview_hidden_state(true, true, false, false));
        assert!(!preview_hidden_state(false, false, true, true));

        let mut pause = Pause::default();
        pause.manual = true;
        assert!(pause.paused() || preview_hidden_state(true, true, false, false));
    }
}
