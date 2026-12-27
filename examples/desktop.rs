use std::error::Error;
use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread;
use std::time::{Duration, Instant};

use liver::{Pause, Renderer};
use winit::application::ApplicationHandler;
use winit::dpi::LogicalSize;
use winit::event::{ElementState, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{Key, NamedKey};
use winit::window::{Window, WindowId};

const FRAME_INTERVAL: Duration = Duration::from_nanos(1_000_000_000_u64.div_ceil(30));

struct Desktop {
    renderer: Renderer<'static>,
    window: Arc<Window>,
    pause: Pause,
    next_frame: Instant,
}

impl Desktop {
    fn new(event_loop: &ActiveEventLoop) -> Result<Self, Box<dyn Error>> {
        let window = Arc::new(
            event_loop.create_window(
                Window::default_attributes()
                    .with_title("LiveR · Space to pause · Esc to exit")
                    .with_inner_size(LogicalSize::new(960, 540)),
            )?,
        );
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone())?;
        let renderer = block_on(Renderer::new(&instance, surface))?;
        Ok(Self {
            renderer,
            window,
            pause: Pause {
                manual: false,
                fullscreen: false,
                listed_game: false,
                target_lost: false,
            },
            next_frame: Instant::now(),
        })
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
        let Some(desktop) = self
            .desktop
            .as_mut()
            .filter(|desktop| desktop.window.id() == id)
        else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::KeyboardInput { event, .. }
                if event.state == ElementState::Pressed && !event.repeat =>
            {
                match event.logical_key {
                    Key::Named(NamedKey::Space) => {
                        desktop.pause.manual = !desktop.pause.manual;
                        desktop.renderer.set_paused(desktop.pause.paused());
                    }
                    Key::Named(NamedKey::Escape) => event_loop.exit(),
                    _ => {}
                }
            }
            WindowEvent::RedrawRequested if !desktop.pause.paused() => {
                let now = Instant::now();
                if now >= desktop.next_frame {
                    desktop.next_frame = now + FRAME_INTERVAL;
                    let size = desktop.window.inner_size();
                    if let Err(error) = desktop.renderer.render([size.width, size.height]) {
                        self.error = Some(error.into());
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
        if desktop.pause.paused() || desktop.window.is_minimized() == Some(true) {
            return;
        }
        let size = desktop.window.inner_size();
        if size.width == 0 || size.height == 0 {
            return;
        }

        if Instant::now() >= desktop.next_frame {
            desktop.window.request_redraw();
        } else {
            event_loop.set_control_flow(ControlFlow::WaitUntil(desktop.next_frame));
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let mut app = App::default();
    EventLoop::new()?.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}

fn block_on<T>(future: impl Future<Output = T>) -> T {
    struct ThreadWake(thread::Thread);

    impl Wake for ThreadWake {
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
