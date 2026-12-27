use std::error::Error;
use std::sync::Arc;
use std::time::{Duration, Instant};

use liver::desktop::{Desktop as DesktopTarget, DesktopEvent};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const FRAME_INTERVAL: Duration = Duration::from_nanos(1_000_000_000_u64.div_ceil(30));
const RETRY_INTERVAL: Duration = Duration::from_secs(1);

struct Desktop {
    target: DesktopTarget,
    instance: wgpu::Instance,
    control: Arc<Window>,
    window: Arc<Window>,
    next_frame: Instant,
    next_attach: Instant,
}

impl Desktop {
    fn new(event_loop: &ActiveEventLoop) -> Result<Self, Box<dyn Error>> {
        let control = Arc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_title("LiveR · Space to pause · Esc to exit")
                    .with_inner_size(LogicalSize::new(960, 540)),
            )?,
        );
        let window = Arc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_visible(false)
                    .with_decorations(false)
                    .with_inner_size(LogicalSize::new(960, 540)),
            )?,
        );
        let instance = wgpu::Instance::default();
        let mut target = DesktopTarget::new(Arc::clone(&window), None);
        target.set_games(vec!["game.exe".into(), "com.example.game".into()]);
        target.attach(&instance)?;
        target.refresh()?;
        Ok(Self {
            target,
            instance,
            control,
            window,
            next_frame: Instant::now(),
            next_attach: Instant::now(),
        })
    }

    fn refresh(&mut self) {
        let now = Instant::now();
        let event = self.target.refresh().ok();
        let lost = event == Some(DesktopEvent::TargetLost)
            || (event.is_none() && self.target.pause().target_lost);
        if lost && now >= self.next_attach {
            self.next_attach = Instant::now() + RETRY_INTERVAL;
            let _ = self.target.attach(&self.instance);
        }
    }
}

#[derive(Default)]
struct App {
    desktop: Option<Desktop>,
    error: Option<Box<dyn Error>>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.desktop.is_none() {
            match Desktop::new(event_loop) {
                Ok(desktop) => self.desktop = Some(desktop),
                Err(error) => {
                    self.error = Some(error);
                    event_loop.exit();
                }
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let Some(desktop) = self.desktop.as_mut() else {
            return;
        };
        if id != desktop.control.id() && id != desktop.window.id() {
            return;
        }

        match event {
            WindowEvent::CloseRequested => {
                desktop.target.detach();
                event_loop.exit();
            }
            WindowEvent::KeyboardInput { event, .. }
                if id == desktop.control.id()
                    && event.state == ElementState::Pressed
                    && !event.repeat =>
            {
                match event.logical_key {
                    Key::Named(NamedKey::Space) => {
                        let paused = !desktop.target.pause().manual;
                        desktop.target.set_manual_pause(paused);
                    }
                    Key::Named(NamedKey::Escape) => {
                        desktop.target.detach();
                        event_loop.exit();
                    }
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested if id == desktop.window.id() => {
                desktop.refresh();
                let now = Instant::now();
                if !desktop.target.pause().paused() && now >= desktop.next_frame {
                    desktop.next_frame = now + FRAME_INTERVAL;
                    if let Err(error) = desktop.target.render() {
                        self.error = Some(error);
                        event_loop.exit();
                    }
                }
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Wait);
        let Some(desktop) = &self.desktop else { return };
        if desktop.target.pause().paused() && !desktop.target.pause().target_lost {
            return;
        }
        let next = if desktop.target.pause().target_lost {
            desktop.next_attach
        } else {
            desktop.next_frame
        };
        if Instant::now() >= next {
            desktop.window.request_redraw();
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(next));
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut app = App::default();
    EventLoop::new()?.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}
