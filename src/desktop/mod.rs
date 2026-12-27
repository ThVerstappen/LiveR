//! Desktop integration shared by the platform backends.

use std::error::Error;
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake as TaskWake, Waker};
use std::thread;

use crate::{Pause, Renderer};

#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "linux")]
mod sway;
#[cfg(windows)]
mod windows;

#[cfg(target_os = "macos")]
use macos::Native;
#[cfg(target_os = "linux")]
use sway::Native;
#[cfg(windows)]
use windows::Native;

pub type AppResult<T> = Result<T, Box<dyn Error>>;
pub type Wake = Arc<dyn Fn() + Send + Sync>;

/// A rectangle in the desktop's physical coordinate space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Rect {
    pub const fn new(x: f64, y: f64, width: f64, height: f64) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }

    pub fn covers(self, target: Self) -> bool {
        self.width >= target.width
            && self.height >= target.height
            && self.x <= target.x
            && self.y <= target.y
            && self.x + self.width >= target.x + target.width
            && self.y + self.height >= target.y + target.height
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DesktopEvent {
    TargetReady,
    TargetLost,
    Foreground {
        covers_target: bool,
        app_id: Option<String>,
    },
}

impl DesktopEvent {
    pub const fn idle() -> Self {
        Self::TargetReady
    }

    pub fn pauses_for(&self, listed_games: &[String]) -> bool {
        match self {
            Self::Foreground {
                covers_target,
                app_id,
            } => {
                *covers_target
                    || app_id.as_deref().is_some_and(|id| {
                        listed_games
                            .iter()
                            .any(|game| game.eq_ignore_ascii_case(id))
                    })
            }
            Self::TargetReady | Self::TargetLost => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ForegroundWindow {
    pub frame: Rect,
    pub app_id: Option<String>,
    pub is_desktop: bool,
    pub is_liver: bool,
    pub fullscreen: bool,
}

/// Converts one foreground snapshot to the policy event consumed by the app.
pub fn foreground_matrix(
    target: Rect,
    foreground: Option<ForegroundWindow>,
    _listed_games: &[String],
) -> DesktopEvent {
    let Some(window) = foreground else {
        return DesktopEvent::TargetReady;
    };
    if window.is_desktop || window.is_liver {
        return DesktopEvent::TargetReady;
    }
    DesktopEvent::Foreground {
        covers_target: window.fullscreen || window.frame.covers(target),
        app_id: window.app_id,
    }
}

/// Owns the control window, platform target and renderer as one lifecycle.
/// Detach always drops the renderer before the native target.
pub struct Desktop {
    control: Arc<winit::window::Window>,
    target: Option<String>,
    native: Option<Native>,
    renderer: Option<Renderer<'static>>,
    pause: Pause,
    listed_games: Vec<String>,
}

impl Desktop {
    pub fn new(control: Arc<winit::window::Window>, target: Option<String>) -> Self {
        Self {
            control,
            target,
            native: None,
            renderer: None,
            pause: Pause {
                manual: false,
                fullscreen: false,
                listed_game: false,
                target_lost: false,
            },
            listed_games: Vec::new(),
        }
    }

    pub fn set_games(&mut self, games: Vec<String>) {
        self.listed_games = games;
    }

    pub fn set_manual_pause(&mut self, paused: bool) {
        self.pause.manual = paused;
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_paused(self.pause.paused());
        }
    }

    pub fn attach(&mut self, instance: &wgpu::Instance) -> AppResult<()> {
        self.detach();
        let control = Arc::clone(&self.control);
        let wake: Wake = Arc::new(move || control.request_redraw());
        let native = Native::attach(&*self.control, wake, self.target.as_deref())?;
        let (raw_display_handle, raw_window_handle) = native.handles()?;
        let surface: wgpu::Surface<'static> = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle,
                raw_window_handle,
            })?
        };
        let renderer = block_on(Renderer::new(instance, surface))?;
        self.native = Some(native);
        self.renderer = Some(renderer);
        self.pause.target_lost = false;
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_paused(self.pause.paused());
        }
        self.refresh()?;
        if !self.pause.paused() {
            if let Err(error) = self.render() {
                self.detach();
                return Err(error);
            }
            if let Err(error) = self
                .native
                .as_mut()
                .expect("native target assigned above")
                .show()
            {
                self.detach();
                return Err(error);
            }
        }
        Ok(())
    }

    pub fn detach(&mut self) {
        self.renderer.take();
        self.native.take();
        self.pause.target_lost = true;
    }

    pub fn refresh(&mut self) -> AppResult<DesktopEvent> {
        let event = self
            .native
            .as_mut()
            .ok_or_else(|| "desktop target is not attached".to_string())?
            .refresh()?;
        match &event {
            DesktopEvent::TargetReady => {
                self.pause.fullscreen = false;
                self.pause.listed_game = false;
                self.pause.target_lost = false;
            }
            DesktopEvent::TargetLost => self.pause.target_lost = true,
            DesktopEvent::Foreground {
                covers_target,
                app_id,
            } => {
                self.pause.fullscreen = *covers_target;
                self.pause.listed_game = app_id.as_deref().is_some_and(|id| {
                    self.listed_games
                        .iter()
                        .any(|game| game.eq_ignore_ascii_case(id))
                });
                self.pause.target_lost = false;
            }
        }
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.set_paused(self.pause.paused());
        }
        Ok(event)
    }

    pub fn render(&mut self) -> AppResult<()> {
        if self.pause.paused() {
            return Ok(());
        }
        let Some(native) = self.native.as_ref() else {
            return Ok(());
        };
        if let Some(renderer) = self.renderer.as_mut() {
            renderer.render(native.size())?;
        }
        Ok(())
    }

    pub fn pause(&self) -> &Pause {
        &self.pause
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.detach();
    }
}

fn block_on<T>(future: impl Future<Output = T>) -> T {
    struct ThreadWake(thread::Thread);

    impl TaskWake for ThreadWake {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }

    let mut future = pin!(future);
    let waker = Waker::from(Arc::new(ThreadWake(thread::current())));
    let mut context = Context::from_waker(&waker);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => thread::park(),
        }
    }
}
