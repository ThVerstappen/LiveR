//! Native manager. All file access, media and settings changes stay in the application.
use egui::{
    Align, Color32, FontFamily, FontId, Frame, Id, Image, Key, Label, Layout, Modal, Painter, Pos2,
    Rect, Response, RichText, ScrollArea, Sense, Shape, Stroke, StrokeKind, TextEdit, TextureId,
    Ui, UiBuilder, WidgetInfo, WidgetType, pos2, vec2,
};
use liver::{Pause, Source};
use std::borrow::Cow;

const INK: Color32 = Color32::from_rgb(12, 17, 26);
const PANEL: Color32 = Color32::from_rgb(17, 24, 36);
const RAISED: Color32 = Color32::from_rgb(27, 38, 54);
const LINE: Color32 = Color32::from_rgb(42, 55, 72);
const TEXT: Color32 = Color32::from_rgb(239, 245, 252);
const MUTED: Color32 = Color32::from_rgb(161, 177, 198);
const MINT: Color32 = Color32::from_rgb(112, 232, 198);
const AMBER: Color32 = Color32::from_rgb(253, 200, 116);
const RED: Color32 = Color32::from_rgb(255, 157, 155);

#[derive(Default)]
pub struct Manager {
    games_open: bool,
    focus_games: bool,
    game: String,
    last_selection: Option<Source>,
}

pub struct View<'a> {
    pub items: &'a [Item<'a>],
    pub selected: &'a Source,
    pub active: Option<&'a Source>,
    pub preview: Option<&'a Source>,
    pub pending: Option<&'a Source>,
    pub live: Option<TextureId>,
    pub pause: Pause,
    pub games: &'a [String],
    pub error: Option<&'a str>,
}

pub struct Item<'a> {
    pub source: &'a Source,
    /// The renderer delivers both still and live textures already cropped to 16:9.
    pub thumb: Option<TextureId>,
    pub size: Option<[u32; 2]>,
    pub problem: Option<&'a str>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    Select(Source),
    PickFiles,
    Preview(Source),
    CancelPreview,
    Apply(Source),
    Remove(Source),
    Locate(Source),
    SetGames(Vec<String>),
    PickGame,
    SetManualPause(bool),
    Hide,
    Quit,
    DismissError,
}

impl Item<'_> {
    fn title(&self) -> Cow<'_, str> {
        match self.source {
            Source::Scene => "Dải cực quang".into(),
            Source::Video(path) | Source::Gif(path) => path
                .file_stem()
                .unwrap_or(path.as_os_str())
                .to_string_lossy(),
        }
    }

    fn format(&self) -> &'static str {
        match self.source {
            Source::Scene => "Cảnh có sẵn",
            Source::Video(_) => "MP4 · H.264",
            Source::Gif(_) => "GIF động",
        }
    }

    fn paint(&self, ui: &Ui, area: Rect, live: Option<TextureId>, radius: u8) {
        ui.painter()
            .rect_filled(area, radius, Color32::from_rgb(6, 10, 17));
        if let Some(texture) = live.or(self.thumb) {
            Image::new((texture, area.size()))
                .corner_radius(radius)
                .paint_at(ui, area);
        }
        ui.painter().rect_stroke(
            area,
            radius,
            (1.0, Color32::from_white_alpha(24)),
            StrokeKind::Inside,
        );
    }
}

impl Manager {
    pub fn show(&mut self, ui: &mut Ui, view: &View<'_>) -> Option<Action> {
        // egui treats a held activation key as another click, even after focus moves.
        if !self.games_open {
            ui.input_mut(|input| {
                input.events.retain(|event| {
                    !matches!(
                        event,
                        egui::Event::Key {
                            key: Key::Enter | Key::Space,
                            repeat: true,
                            ..
                        }
                    )
                });
            });
        }
        let bounds = ui.available_rect_before_wrap();
        let split = bounds.left() + (bounds.width() * 0.31).clamp(254.0, 358.0);
        let top = bounds.top() + 66.0;
        let bottom = bounds.bottom() - 56.0;
        let sidebar = Rect::from_min_max(pos2(bounds.left(), top), pos2(split, bottom));
        let mut detail = Rect::from_min_max(pos2(split, top), pos2(bounds.right(), bottom));
        let p = ui.painter();
        p.rect_filled(bounds, 0, INK);
        p.rect_filled(sidebar, 0, PANEL);
        p.vline(split, sidebar.y_range(), (1.0, LINE));
        for y in [top, bottom] {
            p.hline(bounds.x_range(), y, (1.0, LINE));
        }

        let mut action = self.library(ui, sidebar, view);
        if let Some(error) = view.error {
            let alert = rect(detail.left(), top, detail.width(), 46.0);
            ui.painter()
                .rect_filled(alert, 0, Color32::from_rgb(56, 31, 39));
            label(
                ui,
                alert
                    .shrink2(vec2(18.0, 0.0))
                    .with_max_x(alert.right() - 72.0),
                error,
                14.0,
                RED,
            );
            if button(
                ui,
                rect(alert.right() - 66.0, top + 7.0, 54.0, 32.0),
                Control::Dismiss,
            )
            .clicked()
            {
                action = Some(Action::DismissError);
            }
            detail.min.y = alert.bottom();
        }
        if let Some(item) = view.items.iter().find(|item| item.source == view.selected) {
            action = details(ui, detail, view, item).or(action);
        }
        let opening = !self.games_open;
        action = self.controls(ui, bounds, view).or(action);
        if self.games_open {
            return self.games(ui, view, opening);
        }
        if ui.input(|input| input.key_pressed(Key::Escape)) {
            return Some(if view.preview.is_some() || view.pending.is_some() {
                Action::CancelPreview
            } else {
                Action::Hide
            });
        }
        if ui.input(|input| !input.raw.hovered_files.is_empty()) {
            ui.painter()
                .rect_filled(bounds, 0, Color32::from_black_alpha(178));
            ui.painter()
                .rect_stroke(bounds.shrink(14.0), 14, (2.0, MINT), StrokeKind::Inside);
            ui.painter().text(
                bounds.center(),
                egui::Align2::CENTER_CENTER,
                "Thả tệp MP4 hoặc GIF để thêm vào thư viện",
                strong(ui, 22.0),
                TEXT,
            );
        }
        action
    }

    fn library(&mut self, ui: &mut Ui, panel: Rect, view: &View<'_>) -> Option<Action> {
        let area = panel.shrink2(vec2(16.0, 20.0));
        let x = area.left();
        let y = area.top();
        label(
            ui,
            rect(x + 3.0, y, area.width() - 107.0, 35.0),
            "Thư viện",
            20.0,
            TEXT,
        );
        let mut action = button(
            ui,
            rect(area.right() - 105.0, y, 105.0, 35.0),
            Control::AddFile,
        )
        .clicked()
        .then_some(Action::PickFiles);

        let changed = self.last_selection.as_ref() != Some(view.selected);
        if changed {
            self.last_selection = Some(view.selected.clone());
        }
        let list = rect(x, y + 52.0, area.width(), area.height() - 130.0);
        let mut column = ui.new_child(UiBuilder::new().max_rect(list));
        ScrollArea::vertical()
            .id_salt("library")
            .auto_shrink([false, false])
            .show(&mut column, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                for (index, item) in view.items.iter().enumerate() {
                    let selected = item.source == view.selected;
                    let (_, row) = ui.allocate_space(vec2(ui.available_width(), 70.0));
                    let response = ui.interact(row, ui.make_persistent_id(index), Sense::click());
                    response.widget_info(|| {
                        WidgetInfo::selected(
                            WidgetType::SelectableLabel,
                            true,
                            selected,
                            item.title(),
                        )
                    });
                    if response.gained_focus() || (selected && changed) {
                        response.scroll_to_me(None);
                    }
                    if response.clicked() {
                        action = Some(Action::Select(item.source.clone()));
                    }
                    if !ui.is_rect_visible(row) {
                        continue;
                    }
                    if selected {
                        ui.painter().rect(
                            row,
                            10,
                            Color32::from_rgb(21, 49, 53),
                            (1.0, Color32::from_rgb(47, 113, 100)),
                            StrokeKind::Inside,
                        );
                    } else if response.hovered() {
                        ui.painter().rect_filled(row, 10, RAISED);
                    }
                    focus(ui, &response);
                    let thumb = rect(row.left() + 10.0, row.center().y - 22.5, 80.0, 45.0);
                    item.paint(ui, thumb, None, 6);
                    let x = thumb.right() + 11.0;
                    let width = row.right() - x - 8.0;
                    let (caption, color) = if item.problem.is_some() {
                        ("Lỗi tệp", RED)
                    } else if view.pending == Some(item.source) {
                        ("Đang áp dụng", AMBER)
                    } else if view.active == Some(item.source) {
                        ("Đang dùng", MINT)
                    } else {
                        (item.format(), MUTED)
                    };
                    label(
                        ui,
                        rect(x, row.top() + 11.0, width, 24.0),
                        item.title(),
                        15.0,
                        TEXT,
                    );
                    label(
                        ui,
                        rect(x, row.top() + 35.0, width, 22.0),
                        caption,
                        13.0,
                        color,
                    );
                    if let Source::Video(path) | Source::Gif(path) = item.source {
                        response.on_hover_text(path.to_string_lossy());
                    }
                }
            });
        let drop = rect(x, area.bottom() - 65.0, area.width(), 65.0);
        ui.painter()
            .rect_stroke(drop, 9, (1.0, LINE), StrokeKind::Inside);
        paint_icon(
            ui.painter(),
            drop.left_center() + vec2(24.0, 0.0),
            Icon::Upload,
            MUTED,
        );
        let line = rect(x + 45.0, drop.top() + 11.0, drop.width() - 49.0, 21.0);
        label(ui, line, "Thả MP4 hoặc GIF vào đây", 14.0, TEXT);
        label(
            ui,
            line.translate(vec2(0.0, 22.0)),
            "Chỉ lưu đường dẫn gốc",
            13.0,
            MUTED,
        );
        action
    }

    fn controls(&mut self, ui: &mut Ui, bounds: Rect, view: &View<'_>) -> Option<Action> {
        let mut action = None;
        let left = bounds.left() + 22.0;
        let right = bounds.right() - 22.0;
        let y = bounds.top() + 33.0;
        let p = ui.painter();
        let mark = pos2(left + 14.0, y);
        for (dy, color) in [(5.0, Color32::from_rgb(51, 137, 198)), (-2.0, MINT)] {
            let points = [
                (-14.0, 4.0),
                (-6.0, -8.0),
                (5.0, -2.0),
                (14.0, -11.0),
                (14.0, -4.0),
                (6.0, 5.0),
                (-5.0, -1.0),
                (-14.0, 11.0),
            ];
            let points = points.map(|(x, y)| mark + vec2(x, y + dy));
            for indices in [[0, 1, 6, 7], [1, 2, 5, 6], [2, 3, 4, 5]] {
                p.add(Shape::convex_polygon(
                    indices.map(|i| points[i]).to_vec(),
                    color,
                    Stroke::NONE,
                ));
            }
        }
        p.text(
            pos2(left + 39.0, y),
            egui::Align2::LEFT_CENTER,
            "LiveR",
            strong(ui, 24.0),
            TEXT,
        );
        p.vline(left + 121.0, y - 14.0..=y + 14.0, (1.0, LINE));

        let pause = view.pause;
        let (status, color) = if pause.paused() {
            ("Đã tạm dừng", AMBER)
        } else if view.pending.is_some() {
            ("Đang áp dụng", AMBER)
        } else if view.preview.is_some() {
            ("Đang xem trước", MINT)
        } else if view.active.is_some() {
            ("Đang phát", MINT)
        } else {
            ("Hình nền hệ thống", MUTED)
        };
        let x = left + 156.0;
        let width = right - 266.0 - x;
        let status_y = if pause.paused() { y - 10.0 } else { y };
        p.circle_filled(pos2(x - 13.0, status_y + 1.0), 3.5, color);
        label(
            ui,
            rect(x, status_y - 11.0, width, 22.0),
            status,
            15.0,
            color,
        );
        if pause.paused() {
            let reasons = [
                (pause.manual, "Thủ công"),
                (pause.fullscreen, "Toàn màn hình"),
                (pause.listed_game, "Trò chơi"),
                (pause.target_lost, "Mất màn hình"),
            ]
            .into_iter()
            .filter_map(|(on, reason)| on.then_some(reason))
            .collect::<Vec<_>>();
            label(
                ui,
                rect(x, y, width, 23.0),
                reasons.join(" · "),
                13.0,
                MUTED,
            );
        }
        let pause_button = button(
            ui,
            rect(right - 246.0, y - 18.0, 123.0, 36.0),
            Control::Pause(pause.manual),
        );
        if pause_button.clicked() {
            action = Some(Action::SetManualPause(!pause.manual));
        }
        if pause.manual && (pause.fullscreen || pause.listed_game || pause.target_lost) {
            pause_button.on_hover_text(
                "Chỉ bỏ tạm dừng thủ công. Hình nền sẽ chạy khi hết các lý do còn lại.",
            );
        }
        let games = button(
            ui,
            rect(right - 113.0, y - 18.0, 113.0, 36.0),
            Control::Games,
        );
        if std::mem::take(&mut self.focus_games) {
            games.request_focus();
            ui.ctx().request_repaint();
        }
        if games.clicked() {
            self.games_open = true;
        }

        let y = bounds.bottom() - 28.0;
        if button(ui, rect(left - 10.0, y - 17.0, 119.0, 34.0), Control::Hide).clicked() {
            action = Some(Action::Hide);
        }
        label(
            ui,
            rect(left + 124.0, y - 12.0, right - left - 255.0, 24.0),
            "Mở lại LiveR để hiện cửa sổ quản lý.",
            13.0,
            MUTED,
        );
        if button(
            ui,
            rect(right - 114.0, y - 17.0, 124.0, 34.0),
            Control::Quit,
        )
        .on_hover_text("Dừng LiveR và trở về hình nền hệ thống.")
        .clicked()
        {
            action = Some(Action::Quit);
        }
        action
    }

    fn games(&mut self, ui: &Ui, view: &View<'_>, opening: bool) -> Option<Action> {
        let mut action = None;
        let modal = Modal::new(Id::new("games"))
            .frame(Frame::new().fill(PANEL).inner_margin(24).corner_radius(14).stroke((1.0, LINE)))
            .backdrop_color(Color32::from_black_alpha(166))
            .show(ui.ctx(), |ui| {
                ui.set_width(449.0);
                ui.spacing_mut().item_spacing = vec2(8.0, 11.0);
                ui.visuals_mut().override_text_color = Some(TEXT);
                ui.visuals_mut().extreme_bg_color = INK;
                ui.visuals_mut().selection.stroke = Stroke::new(1.0_f32, MINT);
                ui.label(RichText::new("Tạm dừng khi chơi game").font(strong(ui, 22.0)));
                ui.label(RichText::new("Hình nền tự dừng khi bạn chuyển sang một trò chơi trong danh sách, kể cả khi chơi trong cửa sổ.").size(14.0).color(MUTED));
                let hint = if cfg!(windows) { "Tên hoặc đường dẫn tệp .exe" }
                    else if cfg!(target_os = "macos") { "Bundle ID của trò chơi" }
                    else { "App ID hoặc lớp cửa sổ XWayland" };
                let description = ui.label(RichText::new(hint).size(14.0));
                ui.horizontal(|ui| {
                    let edit = ui.add_sized([ui.available_width() - 93.0, 36.0],
                        TextEdit::singleline(&mut self.game).font(FontId::proportional(14.0))
                            .margin(8.0)).labelled_by(description.id);
                    if opening {
                        edit.request_focus();
                    }
                    let enter = edit.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
                    let (add, _) = ui.allocate_exact_size(vec2(85.0, 36.0), Sense::hover());
                    if (button(ui, add, Control::AddGame(!self.game.trim().is_empty())).clicked() || enter)
                        && !self.game.trim().is_empty() {
                        let mut games = view.games.to_vec();
                        let game = self.game.trim();
                        if !games.iter().any(|other| other == game || (cfg!(windows) && other.eq_ignore_ascii_case(game))) {
                            games.push(game.to_owned());
                            action = Some(Action::SetGames(games));
                        }
                        self.game.clear();
                        edit.request_focus();
                    }
                });
                if cfg!(windows) {
                    let (pick, _) = ui.allocate_exact_size(vec2(154.0, 33.0), Sense::hover());
                    if button(ui, pick, Control::PickGame).clicked() {
                        action = Some(Action::PickGame);
                    }
                }
                ui.separator();
                if view.games.is_empty() {
                    ui.label(RichText::new("Chưa thêm trò chơi nào.").size(14.0).color(MUTED));
                } else {
                    ScrollArea::vertical().max_height(132.0).show(ui, |ui| {
                        for (i, game) in view.games.iter().enumerate() {
                            ui.push_id(i, |ui| {
                                let (row, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
                                label(ui, row.with_max_x(row.right() - 70.0), game, 14.0, TEXT);
                                let remove = rect(row.right() - 61.0, row.top(), 61.0, row.height());
                                if button(ui, remove, Control::RemoveGame(game)).clicked() {
                                    let mut games = view.games.to_vec();
                                    games.remove(i);
                                    action = Some(Action::SetGames(games));
                                }
                            });
                        }
                    });
                }
                if let Some(error) = view.error {
                    ui.add(Label::new(RichText::new(error).color(RED)).truncate());
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let (close, _) = ui.allocate_exact_size(vec2(85.0, 35.0), Sense::hover());
                    if button(ui, close, Control::Close).clicked() {
                        ui.close();
                    }
                });
            });
        if modal.should_close() {
            self.games_open = false;
            // egui keeps the modal layer until the next pass.
            self.focus_games = true;
            ui.ctx().request_repaint();
            self.game.clear();
        }
        action
    }
}

fn details(ui: &mut Ui, panel: Rect, view: &View<'_>, item: &Item<'_>) -> Option<Action> {
    let inset = (panel.width() * 0.043).clamp(20.0, 36.0);
    let area = panel.shrink2(vec2(inset, (panel.height() * 0.045).clamp(16.0, 36.0)));
    let image_width = area
        .width()
        .min((area.height() - 126.0).max(0.0) * 16.0 / 9.0);
    let image_size = vec2(image_width, image_width * 9.0 / 16.0);
    let frame = Rect::from_center_size(area.center() + vec2(0.0, 3.0), image_size);
    let width = image_width.max(435.0).min(area.width());
    let x = area.center().x - width * 0.5;
    let y = frame.top() - 68.0;
    let title = label(ui, rect(x, y, width, 33.0), item.title(), 25.0, TEXT);
    if let Source::Video(path) | Source::Gif(path) = item.source {
        title.on_hover_text(path.to_string_lossy());
    }
    let format = item.format();
    let info = match item.size {
        Some([w, h]) => format!("{format}    ·    {w} × {h} px"),
        None if matches!(item.source, Source::Scene) => {
            format!("{format}    ·    Theo kích thước màn hình")
        }
        None => format.to_owned(),
    };
    label(ui, rect(x, y + 34.0, width, 22.0), info, 14.0, MUTED);

    let preview = view.preview == Some(item.source);
    let pending = view.pending == Some(item.source);
    let live = if preview { view.live } else { None };
    item.paint(ui, frame, live, 12);
    if let Some(problem) = item.problem {
        ui.painter()
            .rect_filled(frame, 12, Color32::from_black_alpha(148));
        let content = frame.shrink2(vec2(22.0, 12.0));
        let mut message = egui::text::LayoutJob::simple(
            problem.into(),
            FontId::proportional(15.0),
            RED,
            content.width(),
        );
        message.wrap.max_rows = 5;
        ui.place(content, Label::new(message).wrap());
    } else if live.is_none() && item.thumb.is_none() {
        ui.painter().text(
            frame.center(),
            egui::Align2::CENTER_CENTER,
            "Chưa có ảnh đại diện",
            FontId::proportional(14.0),
            MUTED,
        );
    }

    let mut action = None;
    let y = frame.bottom() + 18.0;
    let right = x + width;
    let primary = rect(right - 127.0, y, 127.0, 42.0);
    if item.problem.is_some() && !matches!(item.source, Source::Scene) {
        if button(ui, primary, Control::Locate).clicked() {
            action = Some(Action::Locate(item.source.clone()));
        }
    } else {
        let secondary = rect(primary.left() - 149.0, y, 139.0, 42.0);
        if button(ui, secondary, Control::Preview { preview, pending }).clicked() {
            action = Some(if preview || pending {
                Action::CancelPreview
            } else {
                Action::Preview(item.source.clone())
            });
        }
        if pending || (view.active == Some(item.source) && !preview) {
            let (caption, color) = if pending {
                ("Đang áp dụng", AMBER)
            } else {
                ("Đang dùng", MINT)
            };
            let symbol = primary.left_center() + vec2(12.0, 0.0);
            if pending {
                ui.painter().circle_filled(symbol, 3.5, color);
            } else {
                paint_icon(ui.painter(), symbol, Icon::Check, color);
            }
            label(
                ui,
                primary.with_min_x(primary.left() + 28.0),
                caption,
                14.0,
                color,
            );
        } else if button(ui, primary, Control::Apply).clicked() {
            action = Some(Action::Apply(item.source.clone()));
        }
    }
    if !matches!(item.source, Source::Scene)
        && button(ui, rect(x - 7.0, y, 150.0, 42.0), Control::Remove)
            .on_hover_text("Chỉ bỏ mục khỏi LiveR. Tệp gốc vẫn được giữ nguyên.")
            .clicked()
    {
        action = Some(Action::Remove(item.source.clone()));
    }
    action
}

fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}

fn strong(ui: &Ui, size: f32) -> FontId {
    let face = FontFamily::Name("semibold".into());
    if ui.fonts(|fonts| fonts.definitions().families.contains_key(&face)) {
        FontId::new(size, face)
    } else {
        FontId::proportional(size)
    }
}

fn label(ui: &mut Ui, area: Rect, text: impl Into<String>, size: f32, color: Color32) -> Response {
    let font = if size >= 15.0 {
        strong(ui, size)
    } else {
        FontId::proportional(size)
    };
    ui.new_child(
        UiBuilder::new()
            .max_rect(area)
            .layout(Layout::left_to_right(Align::Center)),
    )
    .add(
        Label::new(RichText::new(text).font(font).color(color))
            .selectable(false)
            .truncate(),
    )
}

enum Tone {
    Primary,
    Secondary,
    Quiet,
    Danger,
}

fn focus(ui: &Ui, response: &Response) {
    if response.has_focus() {
        ui.painter()
            .rect_stroke(response.rect, 9, (2.0, MINT), StrokeKind::Inside);
    }
}

enum Control<'a> {
    AddFile,
    Dismiss,
    Pause(bool),
    Games,
    Hide,
    Quit,
    AddGame(bool),
    PickGame,
    RemoveGame(&'a str),
    Close,
    Locate,
    Preview { preview: bool, pending: bool },
    Apply,
    Remove,
}

fn button(ui: &Ui, area: Rect, control: Control<'_>) -> Response {
    // A toggle keeps keyboard focus when its caption changes.
    let id = ui.make_persistent_id(std::mem::discriminant(&control));
    let enabled = !matches!(control, Control::AddGame(false));
    let (name, icon, tone) = match control {
        Control::AddFile => ("Thêm tệp", Icon::Add, Tone::Secondary),
        Control::Dismiss => ("Đóng", Icon::None, Tone::Quiet),
        Control::Pause(true) => ("Tiếp tục", Icon::Play, Tone::Secondary),
        Control::Pause(false) => ("Tạm dừng", Icon::Pause, Tone::Secondary),
        Control::Games => ("Trò chơi", Icon::Games, Tone::Secondary),
        Control::Hide => ("Ẩn cửa sổ", Icon::Hide, Tone::Quiet),
        Control::Quit => ("Thoát LiveR", Icon::Exit, Tone::Danger),
        Control::AddGame(_) => ("Thêm", Icon::Add, Tone::Primary),
        Control::PickGame => ("Chọn tệp .exe…", Icon::None, Tone::Secondary),
        Control::RemoveGame(_) => ("Bỏ", Icon::Minus, Tone::Danger),
        Control::Close => ("Đóng", Icon::None, Tone::Secondary),
        Control::Locate => ("Chọn lại tệp", Icon::None, Tone::Primary),
        Control::Preview { pending: true, .. } => ("Hủy áp dụng", Icon::None, Tone::Secondary),
        Control::Preview { preview: true, .. } => ("Hủy xem trước", Icon::None, Tone::Secondary),
        Control::Preview { .. } => ("Xem trước", Icon::Play, Tone::Secondary),
        Control::Apply => ("Áp dụng", Icon::Check, Tone::Primary),
        Control::Remove => ("Bỏ khỏi thư viện", Icon::Minus, Tone::Danger),
    };
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let response = ui.interact(area, id, sense);
    response.widget_info(|| match control {
        Control::RemoveGame(game) => {
            WidgetInfo::labeled(WidgetType::Button, enabled, format!("{name} {game}"))
        }
        _ => WidgetInfo::labeled(WidgetType::Button, enabled, name),
    });
    if response.clicked() && matches!(control, Control::RemoveGame(_) | Control::Remove) {
        response.surrender_focus();
    }
    let hover = response.hovered();
    let active = response.is_pointer_button_down_on();
    let (fill, border, color) = match tone {
        _ if !enabled => (RAISED, Stroke::NONE, MUTED),
        Tone::Primary => (
            if active {
                Color32::from_rgb(78, 205, 168)
            } else if hover {
                Color32::from_rgb(146, 247, 214)
            } else {
                MINT
            },
            Stroke::NONE,
            INK,
        ),
        Tone::Secondary => (
            if active {
                INK
            } else if hover {
                LINE
            } else {
                RAISED
            },
            Stroke::new(
                1.0_f32,
                if hover {
                    MUTED
                } else {
                    Color32::from_rgb(52, 68, 87)
                },
            ),
            TEXT,
        ),
        Tone::Danger if hover => (Color32::from_rgb(56, 31, 39), Stroke::NONE, RED),
        _ if hover => (RAISED, Stroke::NONE, TEXT),
        _ => (Color32::TRANSPARENT, Stroke::NONE, MUTED),
    };
    let p = ui.painter();
    p.rect(area, 8, fill, border, StrokeKind::Inside);
    let text = p.layout_no_wrap(name.into(), strong(ui, 14.0), color);
    let gap = if matches!(icon, Icon::None) {
        0.0
    } else {
        24.0
    };
    let start = area.center() - vec2((text.size().x + gap) * 0.5, 0.0);
    paint_icon(p, start + vec2(8.0, 0.0), icon, color);
    p.galley(start + vec2(gap, -text.size().y * 0.5), text, color);
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if response.has_focus() {
        p.rect_stroke(area.expand(2.5), 10, (1.5, MINT), StrokeKind::Outside);
    }
    if enabled {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}

enum Icon {
    None,
    Add,
    Minus,
    Play,
    Pause,
    Check,
    Hide,
    Exit,
    Upload,
    Games,
}

fn paint_icon(p: &Painter, c: Pos2, icon: Icon, color: Color32) {
    let stroke = Stroke::new(1.6_f32, color);
    let point = |(x, y)| c + vec2(x, y);
    let line = |a, b| {
        p.line_segment([point(a), point(b)], stroke);
    };
    match icon {
        Icon::None => {}
        Icon::Add | Icon::Minus | Icon::Hide => {
            line((-5.5, 0.0), (5.5, 0.0));
            if matches!(icon, Icon::Add) {
                line((0.0, -5.5), (0.0, 5.5));
            }
        }
        Icon::Play => {
            p.add(Shape::convex_polygon(
                [(-4.0, -6.0), (6.0, 0.0), (-4.0, 6.0)].map(point).to_vec(),
                color,
                Stroke::NONE,
            ));
        }
        Icon::Pause => {
            for x in [-3.0, 3.0] {
                p.rect_filled(
                    Rect::from_center_size(point((x, 0.0)), vec2(3.0, 12.0)),
                    1,
                    color,
                );
            }
        }
        Icon::Check => {
            p.line(
                [(-6.0, 0.0), (-2.0, 4.0), (6.0, -4.0)].map(point).to_vec(),
                Stroke::new(2.0_f32, color),
            );
        }
        Icon::Exit => {
            let arc = (0..=24)
                .map(|i| {
                    let a = -0.88 + 4.9 * i as f32 / 24.0;
                    point((6.3 * a.cos(), 6.3 * a.sin() + 1.0))
                })
                .collect();
            p.line(arc, stroke);
            line((0.0, -7.0), (0.0, 0.0));
        }
        Icon::Upload => {
            p.line(
                [(-8.0, 2.0), (-8.0, 7.0), (8.0, 7.0), (8.0, 2.0)]
                    .map(point)
                    .to_vec(),
                stroke,
            );
            p.line(
                [(-4.0, -3.0), (0.0, -7.0), (4.0, -3.0)].map(point).to_vec(),
                stroke,
            );
            line((0.0, -7.0), (0.0, 2.0));
        }
        Icon::Games => {
            p.add(Shape::closed_line(
                [
                    (-8.0, 4.0),
                    (-6.5, -3.0),
                    (-5.0, -5.0),
                    (5.0, -5.0),
                    (6.5, -3.0),
                    (8.0, 4.0),
                    (6.0, 5.0),
                    (3.0, 2.5),
                    (-3.0, 2.5),
                    (-6.0, 5.0),
                ]
                .map(point)
                .to_vec(),
                stroke,
            ));
            line((-5.0, -1.0), (-2.0, -1.0));
            line((-3.5, -2.5), (-3.5, 0.5));
            p.circle_filled(point((3.0, -0.2)), 1.0, color);
            p.circle_filled(point((4.7, -2.2)), 1.0, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::{Context, Event, Key, Modifiers, Pos2, RawInput, Rect, vec2};

    fn view<'a>(items: &'a [Item<'a>]) -> View<'a> {
        View {
            items,
            selected: items[0].source,
            active: None,
            preview: None,
            pending: None,
            live: None,
            pause: Pause::default(),
            games: &[],
            error: None,
        }
    }

    fn frame(
        ctx: &Context,
        manager: &mut Manager,
        view: &View<'_>,
        events: Vec<Event>,
    ) -> Option<Action> {
        run(ctx, manager, view, events).0
    }

    fn run(
        ctx: &Context,
        manager: &mut Manager,
        view: &View<'_>,
        events: Vec<Event>,
    ) -> (Option<Action>, egui::PlatformOutput) {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(760.0, 540.0))),
            events,
            ..Default::default()
        };
        let mut result = None;
        let output = ctx.run_ui(input, |ui| {
            result = manager.show(ui, view).or(result.take());
        });
        (result, output.platform_output)
    }

    fn held(key: Key, repeat: bool) -> Vec<Event> {
        vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: Modifiers::NONE,
        }]
    }

    fn key(ctx: &Context, manager: &mut Manager, view: &View<'_>, key: Key) -> Option<Action> {
        frame(
            ctx,
            manager,
            view,
            [true, false]
                .map(|pressed| Event::Key {
                    key,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                })
                .into(),
        )
    }

    #[test]
    fn tab_and_enter_select_preview_and_apply_separately() {
        let ctx = Context::default();
        let mut manager = Manager::default();
        let items = [Item {
            source: &Source::Scene,
            thumb: None,
            size: None,
            problem: None,
        }];
        let mut model = view(&items);
        for action in [
            Action::PickFiles,
            Action::Select(Source::Scene),
            Action::Preview(Source::Scene),
            Action::Apply(Source::Scene),
        ] {
            assert_eq!(key(&ctx, &mut manager, &model, Key::Tab), None);
            assert!(ctx.memory(|memory| memory.focused().is_some()));
            let preview = matches!(action, Action::Preview(_));
            assert_eq!(key(&ctx, &mut manager, &model, Key::Enter), Some(action));
            if preview {
                model.preview = Some(&Source::Scene);
            }
        }
        assert_eq!(
            key(&ctx, &mut manager, &model, Key::Escape),
            Some(Action::CancelPreview)
        );
        model.preview = None;
        model.pending = Some(&Source::Scene);
        assert_eq!(
            key(&ctx, &mut manager, &model, Key::Escape),
            Some(Action::CancelPreview)
        );
        model.pending = None;
        assert_eq!(
            key(&ctx, &mut manager, &model, Key::Escape),
            Some(Action::Hide)
        );
    }

    #[test]
    fn games_dialog_takes_text_focus_and_keeps_escape_local() {
        let ctx = Context::default();
        let mut manager = Manager::default();
        let items = [Item {
            source: &Source::Scene,
            thumb: None,
            size: None,
            problem: None,
        }];
        let mut model = view(&items);
        model.pause.listed_game = true;
        for _ in 0..5 {
            key(&ctx, &mut manager, &model, Key::Tab);
        }
        assert_eq!(
            key(&ctx, &mut manager, &model, Key::Enter),
            Some(Action::SetManualPause(true))
        );
        model.pause.manual = true;
        key(&ctx, &mut manager, &model, Key::Tab);
        let trigger = ctx.memory(|mem| mem.focused().unwrap());
        assert_eq!(key(&ctx, &mut manager, &model, Key::Enter), None);
        assert!(manager.games_open);
        frame(
            &ctx,
            &mut manager,
            &model,
            vec![Event::Text("  Đấu trường.exe  ".into())],
        );
        assert_eq!(
            key(&ctx, &mut manager, &model, Key::Enter),
            Some(Action::SetGames(vec!["Đấu trường.exe".into()]))
        );
        assert_eq!(key(&ctx, &mut manager, &model, Key::Escape), None);
        assert!(!manager.games_open);
        frame(&ctx, &mut manager, &model, vec![]);
        assert_eq!(ctx.memory(|mem| mem.focused()), Some(trigger));
        key(&ctx, &mut manager, &model, Key::Tab);
        assert_eq!(
            key(&ctx, &mut manager, &model, Key::Enter),
            Some(Action::Hide)
        );
    }

    #[test]
    fn holding_close_does_not_reopen_the_games_dialog() {
        for activation in [Key::Enter, Key::Space] {
            let ctx = Context::default();
            let mut manager = Manager::default();
            let items = [Item {
                source: &Source::Scene,
                thumb: None,
                size: None,
                problem: None,
            }];
            let model = view(&items);
            for _ in 0..6 {
                key(&ctx, &mut manager, &model, Key::Tab);
            }
            let trigger = ctx.memory(|mem| mem.focused().unwrap());
            key(&ctx, &mut manager, &model, Key::Enter);
            assert!(manager.games_open);
            if cfg!(windows) {
                key(&ctx, &mut manager, &model, Key::Tab);
            }
            key(&ctx, &mut manager, &model, Key::Tab);
            frame(&ctx, &mut manager, &model, held(activation, false));
            assert!(!manager.games_open);
            frame(&ctx, &mut manager, &model, vec![]);
            assert_eq!(ctx.memory(|mem| mem.focused()), Some(trigger));
            frame(&ctx, &mut manager, &model, held(activation, true));
            assert!(
                !manager.games_open,
                "repeat of {activation:?} reopened games"
            );
            frame(
                &ctx,
                &mut manager,
                &model,
                vec![Event::Key {
                    key: activation,
                    physical_key: None,
                    pressed: false,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                }],
            );
            key(&ctx, &mut manager, &model, activation);
            assert!(manager.games_open);
        }
    }

    #[test]
    fn game_removal_announces_the_target_and_cannot_repeat_into_the_next_row() {
        let ctx = Context::default();
        let mut manager = Manager::default();
        let items = [Item {
            source: &Source::Scene,
            thumb: None,
            size: None,
            problem: None,
        }];
        let games = ["Đấu trường.exe".to_owned(), "Hành tinh.exe".to_owned()];
        let mut model = view(&items);
        model.games = &games;
        for _ in 0..6 {
            key(&ctx, &mut manager, &model, Key::Tab);
        }
        key(&ctx, &mut manager, &model, Key::Enter);
        if cfg!(windows) {
            key(&ctx, &mut manager, &model, Key::Tab);
        }
        key(&ctx, &mut manager, &model, Key::Tab);
        let (action, output) = run(&ctx, &mut manager, &model, held(Key::Space, false));
        assert_eq!(action, Some(Action::SetGames(games[1..].to_vec())));
        model.games = &games[1..];
        let repeat = frame(&ctx, &mut manager, &model, held(Key::Space, true));
        let label = output.events.iter().find_map(|event| {
            if let egui::output::OutputEvent::Clicked(info) = event {
                info.label.as_deref()
            } else {
                None
            }
        });
        assert_eq!((label, repeat), (Some("Bỏ Đấu trường.exe"), None));
    }

    #[test]
    fn unavailable_file_offers_repair_and_removal() {
        let ctx = Context::default();
        let mut manager = Manager::default();
        let source = Source::Gif("Đã chuyển.gif".into());
        let items = [Item {
            source: &source,
            thumb: None,
            size: None,
            problem: Some("Không tìm thấy tệp"),
        }];
        let model = view(&items);
        for _ in 0..3 {
            key(&ctx, &mut manager, &model, Key::Tab);
        }
        assert_eq!(
            key(&ctx, &mut manager, &model, Key::Enter),
            Some(Action::Locate(source.clone()))
        );
        key(&ctx, &mut manager, &model, Key::Tab);
        assert_eq!(
            frame(&ctx, &mut manager, &model, held(Key::Enter, false)),
            Some(Action::Remove(source.clone()))
        );
        let next = Source::Gif("Tệp khác.gif".into());
        let replacement = [Item {
            source: &next,
            thumb: None,
            size: None,
            problem: None,
        }];
        assert_eq!(
            frame(
                &ctx,
                &mut manager,
                &view(&replacement),
                held(Key::Enter, true)
            ),
            None
        );
    }
}
