#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[cfg(any(windows, target_os = "macos"))]
mod bundle;
mod manager;
mod trace;
mod ui;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use egui_wgpu::WgpuSetupExisting;
use liver::desktop::block_on;
use liver::instance::Instance;
use liver::{App, AppResult, Command, Desktop, DesktopEvent, Pause, Settings, Source};
use manager::ManagerWindow;
use ui::Action;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowId};

enum Event {
    Show,
    Desktop,
    Sample,
    Repaint(Instant),
}

struct Session {
    app: App,
    desktop: Desktop,
    manager: Option<ManagerWindow>,
    gpu: WgpuSetupExisting,
    proxy: EventLoopProxy<Event>,
    refreshing: Arc<AtomicBool>,
    error: Option<String>,
    retry: Option<Instant>,
    failures: u32,
    trace: Option<trace::Trace>,
}

impl Session {
    fn new(events: &ActiveEventLoop, proxy: EventLoopProxy<Event>, path: &Path) -> AppResult<Self> {
        let mut app = App::open(path)?;
        let samples = proxy.clone();
        app.set_wake(move || {
            let _ = samples.send_event(Event::Sample);
        });
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: if cfg!(windows) {
                wgpu::Backends::DX12
            } else {
                wgpu::Backends::PRIMARY
            },
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let gpu = block_on(liver::render::graphics(&instance, None))?;
        // Shell notifications outlive the manager. In particular Wayland cannot hide a mapped
        // winit window, so closing the manager drops that window and all its textures.
        let control = events.create_window(
            Window::default_attributes()
                .with_title("LiveR · Desktop")
                .with_visible(false)
                .with_active(false),
        )?;
        let refreshing = Arc::new(AtomicBool::new(false));
        let pending = refreshing.clone();
        let notify = proxy.clone();
        let desktop = Desktop::new(Arc::new(control), app.settings().games.clone(), move || {
            if !pending.swap(true, Ordering::Relaxed) {
                let _ = notify.send_event(Event::Desktop);
            }
        });
        let manager = Some(ManagerWindow::open(events, proxy.clone(), &gpu)?);
        let error = app.warning().map(String::from);
        Ok(Self {
            app,
            desktop,
            manager,
            gpu,
            proxy,
            refreshing,
            error,
            retry: None,
            failures: 0,
            trace: trace::Trace::enabled(),
        })
    }

    fn show(&mut self, events: &ActiveEventLoop) -> AppResult<()> {
        self.app.dispatch(Command::ShowManager)?;
        if let Some(manager) = &self.manager {
            manager.window.set_minimized(false);
            manager.window.focus_window();
        } else {
            self.manager = Some(ManagerWindow::open(events, self.proxy.clone(), &self.gpu)?);
        }
        self.redraw();
        Ok(())
    }

    fn redraw(&self) {
        if let Some(manager) = &self.manager {
            manager.window.request_redraw();
        }
    }

    fn pause(&self) -> Pause {
        let mut pause = *self.desktop.pause();
        if self.app.preview().is_some() || self.app.playing().is_none() {
            pause.target_lost = false;
            if self.desktop.pause().target_lost {
                pause.listed_game = false;
                pause.fullscreen = false;
            }
        }
        pause.manual = self.app.manual_pause();
        pause
    }

    fn report(&mut self, error: impl std::fmt::Display) {
        self.error = Some(error.to_string());
        self.redraw();
    }

    fn lost(&mut self, reason: impl std::fmt::Display) {
        self.desktop.detach();
        if let Some(player) = self.app.player_mut() {
            let _ = player.set_paused(true);
        }
        self.failures = self.failures.saturating_add(1);
        let delay = Duration::from_millis(250 << (self.failures - 1).min(4));
        self.retry = (!cfg!(windows) || self.failures <= 6).then(|| Instant::now() + delay);
        self.report(format!("Không thể gắn hình nền. {reason}"));
    }

    fn refresh(&mut self) {
        if self.desktop.pause().target_lost {
            return;
        }
        let previous = *self.desktop.pause();
        match self.desktop.refresh() {
            Ok(DesktopEvent::TargetLost) => self.lost("Đã mất màn hình đích."),
            Err(error) => self.lost(error),
            Ok(_) if previous != *self.desktop.pause() => self.redraw(),
            _ => {}
        }
    }

    fn playback_error(&mut self, error: Box<dyn std::error::Error>) {
        let reason = format!("Không thể phát hình nền. {error}");
        match self.app.playback_failed(reason.clone()) {
            Ok(()) => self.report(reason),
            Err(error) => self.report(format!("{reason} {error}")),
        }
        if let Some(manager) = &mut self.manager {
            manager.clear_live();
        }
    }

    fn tick(&mut self, events: &ActiveEventLoop) {
        let now = Instant::now();
        if let Some(manager) = &mut self.manager
            && manager.repaint.is_some_and(|at| at <= now)
        {
            manager.repaint = None;
            manager.window.request_redraw();
        }
        if self.desktop.next_check().is_some_and(|at| at <= now) {
            self.refresh();
        }
        let preview = self.app.preview().is_some();
        if self.app.playing().is_none() {
            self.desktop.detach();
            self.retry = None;
        } else if !preview
            && self.desktop.pause().target_lost
            && (self.failures == 0 || self.retry.is_some_and(|at| at <= now))
        {
            self.retry = None;
            match self.desktop.attach_shared(&self.gpu) {
                Ok(()) => {
                    if self.failures > 0 {
                        self.error = None;
                    }
                    self.redraw();
                }
                Err(error) => self.lost(error),
            }
        }
        let paused = self.pause().paused()
            || (preview
                && self
                    .manager
                    .as_ref()
                    .is_none_or(ManagerWindow::preview_hidden));
        if let Some(player) = self.app.player_mut() {
            if let Err(error) = player.set_paused(paused) {
                self.playback_error(error);
            } else if !paused && preview {
                if let Some(manager) = &mut self.manager
                    && let Err(error) = manager.frame(player)
                {
                    self.playback_error(error);
                }
            } else if !paused {
                match self.desktop.render_player(player) {
                    Ok(true) => {
                        self.failures = 0;
                        if self.app.pending().is_some() {
                            if let Err(error) = self.app.desktop_presented() {
                                self.report(error);
                            }
                            self.redraw();
                        }
                    }
                    Ok(false) => {}
                    Err(error) if self.desktop.pause().target_lost => self.lost(error),
                    Err(error) => self.playback_error(error),
                }
            }
        }
        if self.app.playing().is_none() {
            self.desktop.detach();
        }
        if !preview && self.trace.is_some() {
            let pause = self.pause();
            if let (Some(trace), Some(player)) = (&mut self.trace, self.app.player_mut()) {
                trace.record(&self.desktop, player, pause);
            }
        }
        let next = [
            self.manager.as_ref().and_then(|manager| manager.repaint),
            self.desktop.next_check(),
            self.app.player_mut().and_then(|p| p.next_deadline()),
            if preview { None } else { self.retry },
        ]
        .into_iter()
        .flatten()
        .min();
        events.set_control_flow(next.map_or(ControlFlow::Wait, ControlFlow::WaitUntil));
    }

    fn import(&mut self, paths: Vec<PathBuf>, replace: Option<&Source>) -> AppResult<()> {
        let Some(manager) = &mut self.manager else {
            return Ok(());
        };
        let mut problems = Vec::new();
        for path in paths {
            if let Err(error) = manager.import(&path, &mut self.app, replace) {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                problems.push(format!("Không thể thêm {name}. {error}"));
            }
        }
        if !problems.is_empty() {
            return Err(problems.join("\n").into());
        }
        Ok(())
    }

    fn action(&mut self, action: Action) -> AppResult<()> {
        let Some(manager) = &mut self.manager else {
            return Ok(());
        };
        let dialog = || rfd::FileDialog::new().set_parent(&*manager.window);
        let media = || dialog().add_filter("Hình nền MP4 và GIF", &["mp4", "gif"]);
        match action {
            Action::Select(source) => self.app.select(source)?,
            Action::PickFiles => {
                if let Some(paths) = media().set_title("Thêm tệp vào thư viện").pick_files()
                {
                    self.import(paths, None)?;
                }
            }
            Action::Locate(old) => {
                if let Some(path) = media().set_title("Chọn lại tệp hình nền").pick_file()
                {
                    self.import(vec![path], Some(&old))?;
                }
            }
            Action::Remove(source) => self.app.remove(&source)?,
            Action::Preview(source) => self.app.dispatch(Command::Preview(source))?,
            Action::CancelPreview => self.app.dispatch(Command::CancelPreview)?,
            Action::Apply(source) => {
                self.app.select(source)?;
                self.app.dispatch(Command::Apply)?;
            }
            Action::SetManualPause(paused) => {
                self.refresh();
                self.app.dispatch(Command::SetManualPause(paused))?;
                self.desktop.set_manual_pause(paused);
            }
            Action::SetGames(games) => self.app.dispatch(Command::SetGames(games))?,
            Action::PickGame => {
                if let Some(path) = dialog()
                    .set_title("Chọn trò chơi")
                    .add_filter("Chương trình", &["exe"])
                    .pick_file()
                {
                    let name = path.to_str().ok_or("Đường dẫn chương trình không hợp lệ")?;
                    let mut games = self.app.settings().games.clone();
                    if !games.iter().any(|game| game.eq_ignore_ascii_case(name)) {
                        games.push(name.to_owned());
                        self.app.dispatch(Command::SetGames(games))?;
                    }
                }
            }
            Action::Hide => self.app.dispatch(Command::HideManager)?,
            Action::Quit => self.app.dispatch(Command::Quit)?,
            Action::DismissError => self.error = None,
        }
        Ok(())
    }

    fn handle(&mut self, events: &ActiveEventLoop, action: Action) {
        if matches!(
            action,
            Action::Preview(_) | Action::Apply(_) | Action::Locate(_) | Action::CancelPreview
        ) {
            self.failures = 0;
            self.retry = None;
        }
        self.error = None;
        if let Err(error) = self.action(action) {
            self.report(error);
        }
        if let Err(error) = self.desktop.set_games(&self.app.settings().games) {
            self.lost(error);
        }
        if self.app.quitting() {
            self.desktop.detach();
            events.exit();
        } else if !self.app.manager_visible() {
            self.manager = None;
        } else if self.app.preview().is_none()
            && let Some(manager) = &mut self.manager
        {
            manager.clear_live();
        }
        self.redraw();
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        let pause = self.pause();
        let Some(manager) = self.manager.as_mut().filter(|m| m.window.id() == id) else {
            return;
        };
        match event {
            WindowEvent::CloseRequested => self.handle(events, Action::Hide),
            WindowEvent::RedrawRequested => {
                if let Some(action) = manager.draw(&self.app, pause, self.error.as_deref()) {
                    self.handle(events, action);
                }
            }
            WindowEvent::DroppedFile(ref path) => {
                manager.event(&event);
                self.error = None;
                if let Err(error) = self.import(vec![path.clone()], None) {
                    self.report(error);
                }
                self.redraw();
            }
            _ => manager.event(&event),
        }
    }
}

struct Runtime {
    session: Option<Session>,
    path: PathBuf,
    proxy: EventLoopProxy<Event>,
    error: Option<Box<dyn std::error::Error>>,
}

impl ApplicationHandler<Event> for Runtime {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.session.is_none() {
            match Session::new(events, self.proxy.clone(), &self.path) {
                Ok(session) => self.session = Some(session),
                Err(error) => {
                    self.error = Some(error);
                    events.exit();
                }
            }
        }
    }

    fn user_event(&mut self, events: &ActiveEventLoop, event: Event) {
        let Some(session) = &mut self.session else {
            return;
        };
        match event {
            Event::Show => {
                if let Err(error) = session.show(events) {
                    self.error = Some(error);
                    events.exit();
                }
            }
            Event::Desktop => {
                session.refreshing.store(false, Ordering::Relaxed);
                #[cfg(windows)]
                if session.desktop.take_shell_change()
                    && session.desktop.pause().target_lost
                    && session.failures > 0
                {
                    session.error = None;
                    session.failures = 0;
                    session.retry = None;
                }
                session.refresh();
            }
            Event::Sample => {}
            Event::Repaint(at) => {
                if let Some(manager) = &mut session.manager {
                    manager.repaint = Some(manager.repaint.map_or(at, |old| old.min(at)));
                }
            }
        }
    }

    fn window_event(&mut self, events: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(session) = &mut self.session {
            session.window_event(events, id, event);
        }
    }

    fn about_to_wait(&mut self, events: &ActiveEventLoop) {
        if let Some(session) = &mut self.session {
            session.tick(events);
        }
    }

    fn exiting(&mut self, _: &ActiveEventLoop) {
        if let Some(mut session) = self.session.take() {
            let _ = session.app.dispatch(Command::Quit);
            session.desktop.detach();
        }
    }
}

fn run() -> AppResult<()> {
    #[cfg(any(windows, target_os = "macos"))]
    bundle::configure()?;
    let path = Settings::path()?;
    let events = EventLoop::<Event>::with_user_event().build()?;
    let proxy = events.create_proxy();
    let show = proxy.clone();
    let Some(_instance) = Instance::acquire(path.parent().unwrap(), move || {
        let _ = show.send_event(Event::Show);
    })?
    else {
        return Ok(());
    };
    let mut runtime = Runtime {
        session: None,
        path,
        proxy,
        error: None,
    };
    events.run_app(&mut runtime)?;
    runtime.error.map_or(Ok(()), Err)
}

fn main() -> std::process::ExitCode {
    if let Err(error) = run() {
        eprintln!("LiveR: {error}");
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Không thể mở LiveR")
            .set_description(error.to_string())
            .show();
        return std::process::ExitCode::FAILURE;
    }
    std::process::ExitCode::SUCCESS
}
