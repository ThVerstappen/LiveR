//! Desktop integration shared by the platform backends.

use std::error::Error;
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake as TaskWake, Waker};
use std::thread;
use std::time::{Duration, Instant};

use winit::window::Window;

use crate::media::Frame;
use crate::{Pause, Player, Renderer};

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
type Wake = Arc<dyn Fn() + Send + Sync>;

/// Window and target must use the same coordinates (physical on Windows, logical on Sway).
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
        target.width > 0.0
            && target.height > 0.0
            && self.width >= target.width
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
        Self::Foreground {
            covers_target: false,
            app_id: None,
        }
    }

    pub fn foreground(target: Rect, frame: Option<Rect>, app_id: Option<String>) -> Self {
        Self::Foreground {
            covers_target: frame.is_some_and(|rect| rect.covers(target)),
            app_id,
        }
    }

    pub fn apply(&self, pause: &mut Pause, games: &[String]) {
        match self {
            Self::TargetReady => pause.target_lost = false,
            Self::TargetLost => pause.target_lost = true,
            Self::Foreground {
                covers_target,
                app_id,
            } => {
                pause.fullscreen = *covers_target;
                pause.listed_game = app_id.as_deref().is_some_and(|id| {
                    !id.is_empty() && games.iter().any(|game| game_id_matches(id, game))
                });
            }
        }
    }
}

#[cfg(windows)]
fn game_id_matches(id: &str, game: &str) -> bool {
    id.eq_ignore_ascii_case(game)
        || std::path::Path::new(id)
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.eq_ignore_ascii_case(game))
}

#[cfg(not(windows))]
fn game_id_matches(id: &str, game: &str) -> bool {
    id == game
}

// Rust drops fields in order. The surface must be released before its native handles.
struct Attached {
    renderer: Renderer<'static>,
    native: Option<Native>,
    shown: bool,
}

/// A single wallpaper or an explicitly requested preview on the control window.
pub struct Desktop {
    attached: Option<Attached>,
    #[cfg(windows)]
    shell: Option<windows::ShellWatch>,
    control: Arc<Window>,
    wake: Wake,
    target: Option<String>,
    games: Vec<String>,
    pause: Pause,
    elapsed: Duration,
}

impl Desktop {
    pub fn new(
        control: Arc<Window>,
        games: Vec<String>,
        wake: impl Fn() + Send + Sync + 'static,
    ) -> Self {
        Self {
            attached: None,
            #[cfg(windows)]
            shell: None,
            control,
            wake: Arc::new(wake),
            target: None,
            games,
            pause: Pause {
                target_lost: true,
                ..Pause::default()
            },
            elapsed: Duration::ZERO,
        }
    }

    pub fn pause(&self) -> &Pause {
        &self.pause
    }

    /// A new Explorer or display configuration starts a fresh, bounded retry sequence.
    #[cfg(windows)]
    pub fn take_shell_change(&self) -> bool {
        self.shell
            .as_ref()
            .is_some_and(windows::ShellWatch::take_change)
    }

    pub fn set_manual_pause(&mut self, paused: bool) {
        self.pause.manual = paused;
        self.sync_clock();
    }

    pub fn set_games(&mut self, games: &[String]) -> AppResult<()> {
        if self.games != games {
            self.games = games.to_vec();
            self.refresh()?;
        }
        Ok(())
    }

    /// A notification can precede the foreground change or omit a borderless resize.
    pub fn next_check(&self) -> Option<Instant> {
        if cfg!(windows) || (!self.pause.manual && !self.pause.listed_game) {
            return self.attached.as_ref()?.native.as_ref()?.next_check;
        }
        None
    }

    fn sync_clock(&mut self) {
        if let Some(attached) = &mut self.attached {
            attached.renderer.set_paused(self.pause.paused());
        }
    }

    pub fn attach(&mut self, instance: &wgpu::Instance) -> AppResult<()> {
        self.attach_with(instance, None)
    }

    pub fn attach_shared(&mut self, gpu: &egui_wgpu::WgpuSetupExisting) -> AppResult<()> {
        self.attach_with(&gpu.instance, Some(gpu))
    }

    fn attach_with(
        &mut self,
        instance: &wgpu::Instance,
        gpu: Option<&egui_wgpu::WgpuSetupExisting>,
    ) -> AppResult<()> {
        self.detach();
        #[cfg(windows)]
        let mut native = {
            if self.shell.is_none() {
                self.shell = Some(windows::ShellWatch::new(&*self.control, self.wake.clone())?);
            }
            Native::attach(self.target.as_deref())?
        };
        #[cfg(not(windows))]
        let mut native = Native::attach(&*self.control, self.wake.clone(), self.target.as_deref())?;
        self.target = Some(native.target().to_owned());
        #[cfg(windows)]
        let surface = native.surface(instance)?;
        #[cfg(not(windows))]
        let (raw_display_handle, raw_window_handle) = native.handles()?;
        // SAFETY: Native owns both handles through renderer initialization and
        // is dropped after the surface on every success or error path.
        #[cfg(not(windows))]
        let surface = unsafe {
            instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                raw_display_handle: Some(raw_display_handle),
                raw_window_handle,
            })?
        };
        let renderer = match gpu {
            Some(gpu) => Renderer::shared(surface, gpu)?,
            None => block_on(Renderer::new(instance, surface))?,
        };
        let event = native.refresh()?;
        if event == DesktopEvent::TargetLost || native.size().contains(&0) {
            return Err("desktop target lost during attachment".into());
        }
        self.start(renderer, Some(native), event);
        Ok(())
    }

    pub fn preview(&mut self, instance: &wgpu::Instance) -> AppResult<()> {
        self.detach();
        let surface = instance.create_surface(self.control.clone())?;
        let renderer = block_on(Renderer::new(instance, surface))?;
        self.start(renderer, None, DesktopEvent::idle());
        Ok(())
    }

    fn start(
        &mut self,
        mut renderer: Renderer<'static>,
        native: Option<Native>,
        event: DesktopEvent,
    ) {
        event.apply(&mut self.pause, &self.games);
        DesktopEvent::TargetReady.apply(&mut self.pause, &self.games);
        renderer.restore(self.elapsed, self.pause.paused());
        self.attached = Some(Attached {
            renderer,
            native,
            shown: false,
        });
    }

    pub fn detach(&mut self) {
        DesktopEvent::TargetLost.apply(&mut self.pause, &self.games);
        if let Some(mut attached) = self.attached.take() {
            self.elapsed = attached.renderer.freeze();
        }
    }

    /// Refreshes foreground state independently of the frame timer.
    pub fn refresh(&mut self) -> AppResult<DesktopEvent> {
        let Some(attached) = &mut self.attached else {
            return Ok(DesktopEvent::TargetLost);
        };
        let Some(native) = &mut attached.native else {
            return Ok(DesktopEvent::idle());
        };
        match native.refresh() {
            Ok(event @ DesktopEvent::Foreground { .. }) => {
                event.apply(&mut self.pause, &self.games);
                self.sync_clock();
                Ok(event)
            }
            Ok(DesktopEvent::TargetReady) => Ok(DesktopEvent::TargetReady),
            lost => {
                self.detach();
                lost
            }
        }
    }

    pub fn render(&mut self) -> AppResult<bool> {
        self.render_frame(None)
    }

    /// Last frame reported by the Windows compositor, which can lag behind GPU submissions.
    #[cfg(windows)]
    pub fn frame_statistics(
        &self,
    ) -> Option<::windows::Win32::Graphics::Dxgi::DXGI_FRAME_STATISTICS> {
        let surface = &self.attached.as_ref()?.renderer.surface;
        let mut stats = Default::default();
        // SAFETY: the surface stays borrowed and the query neither mutates nor retains the chain.
        unsafe {
            let chain = surface.as_hal::<wgpu::hal::api::Dx12>()?.swap_chain()?;
            chain.GetFrameStatistics(&mut stats).ok()?;
        }
        Some(stats)
    }

    /// Only pull media when the target can actually present it.
    pub fn render_player(&mut self, player: &mut Player) -> AppResult<bool> {
        if self.pause.paused() || self.attached.is_none() {
            return Ok(false);
        }
        let now = Instant::now();
        let redraw = self.attached.as_ref().is_some_and(|a| !a.shown)
            && player.next_deadline().is_none_or(|due| due > now);
        let frame = if redraw && let Some(current) = player.current_gif() {
            current
        } else if let Some(frame) = player.frame(now)? {
            frame
        } else {
            return Ok(false);
        };
        let presented = self.render_frame(Some(&frame))?;
        player.submitted(presented, Instant::now());
        Ok(presented)
    }

    fn render_frame(&mut self, input: Option<&Frame<'_>>) -> AppResult<bool> {
        if self.pause.paused() {
            return Ok(false);
        }
        let Some(attached) = &mut self.attached else {
            return Ok(false);
        };
        let size = attached
            .native
            .as_ref()
            .map_or_else(|| self.control.inner_size().into(), Native::size);
        let result = match input {
            Some(frame) => attached.renderer.render_frame(size, frame),
            None => attached.renderer.render(size),
        };
        let presented = match result {
            Ok(presented) => presented,
            Err(error) => {
                self.detach();
                return Err(error);
            }
        };
        if presented && !attached.shown {
            if let Some(native) = &mut attached.native
                && let Err(error) = native.show()
            {
                self.detach();
                return Err(error);
            }
            attached.shown = true;
        }
        Ok(presented)
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        self.detach();
    }
}

pub fn block_on<T>(future: impl Future<Output = T>) -> T {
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
