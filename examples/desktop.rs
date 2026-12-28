use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use liver::{AppResult, Desktop, DesktopEvent, Pause};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};
use winit::window::{Window, WindowId};

const FRAME_INTERVAL: Duration = Duration::from_nanos(1_000_000_000_u64.div_ceil(30));
const CONTROL_SIZE: LogicalSize<u32> = LogicalSize::new(530, 72);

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

struct Session {
    desktop: Desktop,
    instance: wgpu::Instance,
    control: Arc<Window>,
    preview: bool,
    retry_at: Option<Instant>,
    failures: u32,
    next_frame: Instant,
    start: Instant,
    frames: u64,
    first_frame: bool,
}

impl Session {
    fn new(
        event_loop: &ActiveEventLoop,
        proxy: EventLoopProxy<()>,
        pending: Arc<AtomicBool>,
    ) -> AppResult<Self> {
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
        let instance = wgpu::Instance::default();
        let games = vec![
            "game.exe".into(),
            "com.example.game".into(),
            "liver-test-game".into(),
        ];
        let mut desktop = Desktop::new(control.clone(), games, move || {
            if !pending.swap(true, Ordering::Relaxed) {
                let _ = proxy.send_event(());
            }
        });

        // A Wayland control window needs an initial buffer to be mapped.
        desktop.preview(&instance)?;
        desktop.render()?;
        desktop.detach();
        let mut session = Self {
            desktop,
            instance,
            control,
            preview: false,
            retry_at: None,
            failures: 0,
            next_frame: Instant::now(),
            start: Instant::now(),
            frames: 0,
            first_frame: true,
        };
        session.connect();
        Ok(session)
    }

    fn connect(&mut self) {
        self.retry_at = None;
        let result = if self.preview {
            self.desktop.preview(&self.instance)
        } else {
            self.desktop.attach(&self.instance)
        };
        match result {
            Ok(()) => {
                self.next_frame = Instant::now();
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
        self.desktop.detach();
        let delay = retry_delay(self.failures, cfg!(windows) || self.preview);
        self.failures = self.failures.saturating_add(1);
        self.retry_at = delay.map(|delay| Instant::now() + delay);
        if self.failures == 1 || delay.is_none() {
            eprintln!("LiveR: {error}. Press R to retry or P for preview.");
        }
        self.status();
    }

    fn status(&mut self) {
        let pause = *self.desktop.pause();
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
        eprintln!(
            "{:.3}s {state} frames={}",
            self.start.elapsed().as_secs_f64(),
            self.frames
        );
        if !pause.paused() {
            self.first_frame = true;
        }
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
        let paused = self.desktop.pause().paused();
        let hidden = self.preview && self.control.is_minimized() == Some(true);
        if !paused && !hidden && Instant::now() >= self.next_frame {
            self.next_frame = Instant::now() + FRAME_INTERVAL;
            match self.desktop.render() {
                Ok(true) => {
                    self.frames += 1;
                    self.failures = 0;
                    if self.first_frame {
                        eprintln!(
                            "{:.3}s presented frames={}",
                            self.start.elapsed().as_secs_f64(),
                            self.frames
                        );
                        self.first_frame = false;
                    }
                }
                Ok(false) => {}
                Err(error) => self.lost(error),
            }
        }
        let frame = (!self.desktop.pause().paused() && !hidden).then_some(self.next_frame);
        let deadline = [self.retry_at, frame, self.desktop.next_check()]
            .into_iter()
            .flatten()
            .min();
        event_loop.set_control_flow(deadline.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }
}

struct App {
    proxy: EventLoopProxy<()>,
    pending: Arc<AtomicBool>,
    session: Option<Session>,
    error: Option<Box<dyn std::error::Error>>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.session.is_none() {
            match Session::new(event_loop, self.proxy.clone(), self.pending.clone()) {
                Ok(session) => self.session = Some(session),
                Err(error) => {
                    self.error = Some(error);
                    event_loop.exit();
                }
            }
        }
    }

    fn user_event(&mut self, event_loop: &ActiveEventLoop, (): ()) {
        self.pending.store(false, Ordering::Relaxed);
        if let Some(session) = &mut self.session {
            session.refresh();
            session.tick(event_loop);
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(session) = self.session.as_mut().filter(|s| s.control.id() == id) else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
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
            session.desktop.detach();
            eprintln!(
                "{:.3}s detached frames={}",
                session.start.elapsed().as_secs_f64(),
                session.frames
            );
        }
    }
}

fn main() -> AppResult<()> {
    let event_loop = EventLoop::new()?;
    let mut app = App {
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
}
