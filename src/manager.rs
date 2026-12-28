use std::num::NonZeroU32;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use egui::{FontData, FontDefinitions, FontFamily, TextureId, ViewportId};
use egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupExisting, winit::Painter};
use liver::desktop::block_on;
use liver::render::PreviewRenderer;
use liver::{App, AppResult, Pause, Player, Source};
use winit::dpi::LogicalSize;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoopProxy};
use winit::window::Window;

use crate::Event;
use crate::ui::{Action, Item, Manager, View};

struct Poster {
    source: Source,
    image: Option<TextureId>,
    size: Option<[u32; 2]>,
    problem: Option<String>,
}

pub struct ManagerWindow {
    pub window: Arc<Window>,
    pub repaint: Option<Instant>,
    input: egui_winit::State,
    painter: Painter,
    view: Manager,
    preview: PreviewRenderer,
    posters: Vec<Poster>,
    live: Option<wgpu::Texture>,
    live_id: Option<TextureId>,
    occluded: bool,
}

impl ManagerWindow {
    pub fn open(
        events: &ActiveEventLoop,
        proxy: EventLoopProxy<Event>,
        gpu: &WgpuSetupExisting,
    ) -> AppResult<Self> {
        let attrs = Window::default_attributes()
            .with_title("LiveR")
            .with_inner_size(LogicalSize::new(960.0, 640.0))
            .with_min_inner_size(LogicalSize::new(760.0, 540.0));
        #[cfg(target_os = "linux")]
        let attrs = {
            use winit::platform::wayland::WindowAttributesExtWayland;
            attrs.with_name("liver", "liver")
        };
        let window = Arc::new(events.create_window(attrs)?);
        let ctx = egui::Context::default();
        system_fonts(&ctx);
        ctx.set_request_repaint_callback(move |request| {
            if let Some(at) = Instant::now().checked_add(request.delay) {
                let _ = proxy.send_event(Event::Repaint(at));
            }
        });
        let config = WgpuConfiguration {
            wgpu_setup: WgpuSetup::Existing(gpu.clone()),
            ..Default::default()
        };
        let mut painter = block_on(Painter::new(ctx.clone(), config, false, Default::default()));
        block_on(painter.set_window(ViewportId::ROOT, Some(window.clone())))?;
        let input = egui_winit::State::new(
            ctx,
            ViewportId::ROOT,
            window.as_ref(),
            Some(window.scale_factor() as f32),
            window.theme(),
            painter.max_texture_side(),
        );
        window.request_redraw();
        Ok(Self {
            window,
            input,
            painter,
            view: Manager::default(),
            preview: PreviewRenderer::new(gpu),
            posters: Vec::new(),
            live: None,
            live_id: None,
            repaint: None,
            occluded: false,
        })
    }

    pub fn event(&mut self, event: &WindowEvent) {
        match event {
            WindowEvent::Resized(size) => {
                if let (Some(w), Some(h)) =
                    (NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                {
                    self.painter.on_window_resized(ViewportId::ROOT, w, h);
                }
            }
            WindowEvent::Occluded(hidden) => self.occluded = *hidden,
            _ => {}
        }
        if self.input.on_window_event(&self.window, event).repaint {
            self.window.request_redraw();
        }
    }

    pub fn preview_hidden(&self) -> bool {
        self.occluded || self.window.is_minimized() == Some(true) || !self.window.has_focus()
    }

    fn register(&self, texture: &wgpu::Texture) -> TextureId {
        let state = self.painter.render_state().expect("attached egui surface");
        state.renderer.write().register_native_texture(
            &state.device,
            &texture.create_view(&Default::default()),
            wgpu::FilterMode::Linear,
        )
    }

    fn free(&self, id: TextureId) {
        if let Some(state) = self.painter.render_state() {
            state.renderer.write().free_texture(&id);
        }
    }

    pub fn clear_live(&mut self) {
        if let Some(id) = self.live_id.take() {
            self.free(id);
        }
        self.live = None;
    }

    pub fn frame(&mut self, player: &mut Player) -> AppResult<()> {
        if self.preview.live_frame(player, &mut self.live)? {
            if self.live_id.is_none() {
                self.live_id = self.live.as_ref().map(|image| self.register(image));
            }
            self.window.request_redraw();
        }
        Ok(())
    }

    fn poster(&mut self, source: &Source) -> AppResult<Poster> {
        let (texture, size) = self.preview.thumbnail(source)?;
        Ok(Poster {
            source: source.clone(),
            image: Some(self.register(&texture)),
            size,
            problem: None,
        })
    }

    pub fn import(
        &mut self,
        path: &Path,
        app: &mut App,
        replace: Option<&Source>,
    ) -> AppResult<()> {
        let source = Source::from_path(std::path::absolute(path)?)?;
        let poster = self.poster(&source)?;
        let result = match replace {
            Some(old) => app.relink(old, source.clone()),
            None => app.add(source.clone()),
        };
        if let Err(error) = result {
            self.free(poster.image.unwrap());
            return Err(error);
        }
        if let Some(old) = self.posters.iter_mut().find(|p| p.source == source) {
            if let Some(id) = std::mem::replace(old, poster).image {
                self.free(id);
            }
        } else {
            self.posters.push(poster);
        }
        Ok(())
    }

    fn sync_posters(&mut self, app: &App) {
        let library = &app.settings().library;
        let mut i = 0;
        while i < self.posters.len() {
            let source = &self.posters[i].source;
            if *source == Source::Scene || source == app.selected() || library.contains(source) {
                i += 1;
            } else if let Some(id) = self.posters.remove(i).image {
                self.free(id);
            }
        }
        // One still at a time so the initial view can paint before a large library is ready.
        if let Some(source) = [app.selected(), &Source::Scene]
            .into_iter()
            .chain(library)
            .find(|source| self.posters.iter().all(|p| &p.source != *source))
        {
            let poster = self.poster(source).unwrap_or_else(|error| Poster {
                source: source.clone(),
                image: None,
                size: None,
                problem: Some(error.to_string()),
            });
            self.posters.push(poster);
            self.window.request_redraw();
        }
    }

    pub fn draw(&mut self, app: &App, pause: Pause, error: Option<&str>) -> Option<Action> {
        self.sync_posters(app);
        let settings = app.settings();
        let extra = app
            .pending()
            .filter(|s| **s != Source::Scene && !settings.library.contains(s));
        let items: Vec<_> = std::iter::once(&Source::Scene)
            .chain(&settings.library)
            .chain(extra)
            .map(|source| {
                let img = self.posters.iter().find(|p| p.source == *source);
                Item {
                    source,
                    thumb: img.and_then(|p| p.image),
                    size: img.and_then(|p| p.size),
                    problem: app
                        .problem(source)
                        .or_else(|| img.and_then(|p| p.problem.as_deref())),
                }
            })
            .collect();
        let view = View {
            items: &items,
            selected: app.selected(),
            active: settings
                .active
                .as_ref()
                .filter(|s| app.problem(s).is_none()),
            preview: app.preview(),
            pending: app.pending(),
            live: self.live_id,
            pause,
            games: &settings.games,
            error,
        };
        let raw = self.input.take_egui_input(&self.window);
        let ctx = self.input.egui_ctx().clone();
        let mut action = None;
        let output = ctx.run_ui(raw, |ui| {
            action = self.view.show(ui, &view).or(action.take());
        });
        self.input
            .handle_platform_output(&self.window, output.platform_output);
        let jobs = ctx.tessellate(output.shapes, output.pixels_per_point);
        self.window.pre_present_notify();
        self.painter.paint_and_update_textures(
            ViewportId::ROOT,
            output.pixels_per_point,
            [0.0, 0.0, 0.0, 1.0],
            &jobs,
            &output.textures_delta,
            vec![],
        );
        action
    }
}

fn system_fonts(ctx: &egui::Context) {
    #[cfg(windows)]
    let paths = {
        let fonts = std::env::var_os("WINDIR")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "C:/Windows".into())
            .join("Fonts");
        [fonts.join("segoeui.ttf"), fonts.join("seguisb.ttf")]
    };
    #[cfg(target_os = "macos")]
    let paths = ["Arial.ttf", "Arial Bold.ttf"]
        .map(|name| Path::new("/System/Library/Fonts/Supplemental").join(name));
    #[cfg(target_os = "linux")]
    let paths = ["DejaVuSans.ttf", "DejaVuSans-Bold.ttf"]
        .map(|name| Path::new("/usr/share/fonts/truetype/dejavu").join(name));
    let mut fonts = FontDefinitions::default();
    for (name, path) in ["system", "semibold"].into_iter().zip(paths) {
        if let Ok(data) = std::fs::read(path) {
            fonts
                .font_data
                .insert(name.into(), Arc::new(FontData::from_owned(data)));
            let family = if name == "system" {
                FontFamily::Proportional
            } else {
                FontFamily::Name(name.into())
            };
            let mut fallbacks = fonts.families[&FontFamily::Proportional].clone();
            fallbacks.insert(0, name.into());
            fonts.families.insert(family, fallbacks);
        }
    }
    ctx.set_fonts(fonts);
}
