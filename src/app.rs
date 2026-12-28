//! One player and one committed wallpaper. A preview never owns the desktop surface.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::settings::RecoveredSettings;
use crate::{AppResult, Player, Settings, Source};

#[derive(Debug)]
pub enum Command {
    Preview(Source),
    CancelPreview,
    Apply,
    SetManualPause(bool),
    SetGames(Vec<String>),
    ShowManager,
    HideManager,
    Quit,
}

#[derive(PartialEq)]
enum Mode {
    Wallpaper,
    Preview,
    Applying { relink: bool },
}

pub struct App {
    path: PathBuf,
    settings: Settings,
    selected: Source,
    player: Option<Player>,
    mode: Mode,
    fallback: Option<Source>,
    problem: Option<(Source, String)>,
    warning: Option<String>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    manual: bool,
    visible: bool,
    quit: bool,
}

impl App {
    pub fn open(path: &Path) -> AppResult<Self> {
        let (settings, warning) = match Settings::load(path) {
            Ok(settings) => (settings, None),
            Err(error) if error.is::<RecoveredSettings>() => {
                (Settings::default(), Some(error.to_string()))
            }
            Err(error) => return Err(error),
        };
        let mut app = Self {
            path: path.to_owned(),
            selected: settings.active.clone().unwrap_or(Source::Scene),
            settings,
            player: None,
            mode: Mode::Wallpaper,
            fallback: None,
            problem: None,
            warning,
            wake: None,
            manual: false,
            visible: true,
            quit: false,
        };
        if let Err(error) = app.restore() {
            app.warning = Some(error.to_string());
        }
        Ok(app)
    }

    pub fn settings(&self) -> &Settings {
        &self.settings
    }

    pub fn selected(&self) -> &Source {
        &self.selected
    }

    pub fn playing(&self) -> Option<&Source> {
        self.player.as_ref().map(Player::source)
    }

    pub fn player_mut(&mut self) -> Option<&mut Player> {
        self.player.as_mut()
    }

    pub fn preview(&self) -> Option<&Source> {
        self.playing().filter(|_| self.mode == Mode::Preview)
    }

    pub fn pending(&self) -> Option<&Source> {
        self.playing()
            .filter(|_| matches!(self.mode, Mode::Applying { .. }))
    }

    pub fn problem(&self, source: &Source) -> Option<&str> {
        self.problem
            .as_ref()
            .filter(|(item, _)| item == source)
            .map(|(_, reason)| reason.as_str())
    }

    pub fn warning(&self) -> Option<&str> {
        self.warning.as_deref()
    }

    pub fn manual_pause(&self) -> bool {
        self.manual
    }

    pub fn manager_visible(&self) -> bool {
        self.visible
    }

    pub fn quitting(&self) -> bool {
        self.quit
    }

    pub fn set_wake(&mut self, wake: impl Fn() + Send + Sync + 'static) {
        self.wake = Some(Arc::new(wake));
        self.bind_player();
    }

    fn bind_player(&mut self) {
        if let (Some(player), Some(wake)) = (&mut self.player, self.wake.clone()) {
            player.set_wake(move || wake());
        }
    }

    fn save(&mut self, next: Settings) -> AppResult<()> {
        next.save(&self.path)
            .map_err(|e| format!("Không thể lưu cài đặt ({e})"))?;
        self.settings = next;
        Ok(())
    }

    fn start(&mut self, source: &Source) -> AppResult<()> {
        // Drop the old decoder before preparing the next one. The surface holds its last frame.
        self.player = None;
        match Player::open(source) {
            Ok(player) => {
                self.player = Some(player);
                self.bind_player();
                if self.problem(source).is_some() {
                    self.problem = None;
                }
                Ok(())
            }
            Err(error) => {
                let reason = format!("Không mở được hình nền ({error})");
                self.problem = Some((source.clone(), reason.clone()));
                Err(reason.into())
            }
        }
    }

    fn restore(&mut self) -> AppResult<()> {
        self.mode = Mode::Wallpaper;
        if let Some(active) = self.settings.active.clone() {
            self.start(&active)?;
        } else {
            self.player = None;
        }
        Ok(())
    }

    fn switch(&mut self, source: Source, mode: Mode) -> AppResult<()> {
        if let Err(error) = self.start(&source) {
            self.restore()?;
            return Err(error);
        }
        self.selected = source;
        self.mode = mode;
        Ok(())
    }

    pub fn dispatch(&mut self, command: Command) -> AppResult<()> {
        match command {
            Command::Preview(source) => self.switch(source, Mode::Preview)?,
            Command::CancelPreview if self.mode != Mode::Wallpaper => self.restore()?,
            Command::CancelPreview => {}
            Command::Apply => {
                self.switch(self.selected.clone(), Mode::Applying { relink: false })?
            }
            Command::SetManualPause(paused) => self.manual = paused,
            Command::SetGames(games) => {
                self.save(Settings {
                    games,
                    ..self.settings.clone()
                })?;
            }
            Command::ShowManager => self.visible = true,
            Command::HideManager => {
                self.visible = false;
                if self.mode == Mode::Preview {
                    self.restore()?;
                }
            }
            Command::Quit => {
                self.quit = true;
                self.visible = false;
                self.player = None;
            }
        }
        Ok(())
    }

    /// Called only for a successful desktop presentation, never for an egui preview.
    pub fn desktop_presented(&mut self) -> AppResult<()> {
        let Mode::Applying { relink } = self.mode else {
            return Ok(());
        };
        let mut next = self.settings.clone();
        let old = next.active.replace(self.selected.clone());
        if relink {
            next.library.retain(|item| Some(item) != old.as_ref());
        }
        if self.selected != Source::Scene && !next.library.contains(&self.selected) {
            next.library.push(self.selected.clone());
        }
        if let Err(error) = self.save(next) {
            self.restore()?;
            return Err(error);
        }
        self.fallback =
            old.filter(|item| !relink && item != &self.selected && self.problem(item).is_none());
        self.mode = Mode::Wallpaper;
        Ok(())
    }

    /// A late decoder error can arrive after the first frame of a replacement was shown.
    pub fn playback_failed(&mut self, reason: String) -> AppResult<()> {
        if let Some(player) = self.player.take() {
            self.problem = Some((player.source().clone(), reason));
        }
        if self.mode != Mode::Wallpaper {
            self.restore()?;
        } else if let Some(old) = self.fallback.take() {
            self.start(&old)?;
            self.selected = old;
            self.mode = Mode::Applying { relink: false };
        }
        Ok(())
    }

    pub fn select(&mut self, source: Source) -> AppResult<()> {
        if self.selected != source {
            self.dispatch(Command::CancelPreview)?;
            self.selected = source;
        }
        Ok(())
    }

    /// Register a local file after the manager has decoded its still image.
    pub fn add(&mut self, source: Source) -> AppResult<()> {
        if source != Source::Scene && !self.settings.library.contains(&source) {
            let mut next = self.settings.clone();
            next.library.push(source.clone());
            self.save(next)?;
        }
        self.select(source)
    }

    pub fn relink(&mut self, old: &Source, new: Source) -> AppResult<()> {
        if !self.settings.library.contains(old) || new == Source::Scene {
            return Err("Không tìm thấy mục cần chọn lại".into());
        }
        if self.settings.active.as_ref() == Some(old) {
            return self.switch(new, Mode::Applying { relink: true });
        }
        self.dispatch(Command::CancelPreview)?;
        let mut next = self.settings.clone();
        next.library.retain(|item| item != old);
        if !next.library.contains(&new) {
            next.library.push(new.clone());
        }
        self.save(next)?;
        self.selected = new;
        if self.fallback.as_ref() == Some(old) {
            self.fallback = None;
        }
        Ok(())
    }

    pub fn remove(&mut self, source: &Source) -> AppResult<()> {
        if !self.settings.library.contains(source) {
            return Err("Mục này không có trong thư viện tệp".into());
        }
        self.dispatch(Command::CancelPreview)?;
        let mut next = self.settings.clone();
        next.library.retain(|item| item != source);
        let active = next.active.as_ref() == Some(source);
        if active {
            next.active = None;
        }
        self.save(next)?;
        if active {
            self.player = None;
        }
        if active || self.fallback.as_ref() == Some(source) {
            self.fallback = None;
        }
        if self.selected == *source {
            self.selected = self.settings.active.clone().unwrap_or(Source::Scene);
        }
        Ok(())
    }
}
