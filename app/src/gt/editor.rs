//! Visual GT Title Editor (creates and edits `formatVersion: 1` JSON title templates).

use super::json::{
    compile_json_title, default_lower_third, format_hex_rgba, load_builtin_raw,
    load_json_title_raw, parse_hex_rgba, save_json_title, user_titles_dir, JsonAnim, JsonBrush,
    JsonField, JsonNode, JsonPoint, JsonStop, JsonStoryboard, JsonText, JsonTitle,
};
use super::Document;
use crate::model::{Input, Kind, Switcher};
use crate::ui_kit;
use eframe::egui::{self, Color32, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

const EDITOR_ID: &str = "livemix-gt-title-editor-state";

#[derive(Clone, Copy, PartialEq, Eq)]
enum PreviewMode {
    Static,
    Intro,
    Outro,
}

#[derive(Clone)]
pub(crate) struct TitleEditorState {
    pub(crate) open: bool,
    pub(crate) file_name: String,
    pub(crate) title: JsonTitle,
    pub(crate) selected: Option<usize>,
    pub(crate) target_input_id: Option<u32>,
    pub(crate) show_grid: bool,
    pub(crate) show_safe: bool,
    pub(crate) status: String,
    undo: Vec<JsonTitle>,
    redo: Vec<JsonTitle>,
    preview_mode: PreviewMode,
    preview_started: f64,
    cached_doc: Option<Arc<Document>>,
    dirty_doc: bool,
}

impl Default for TitleEditorState {
    fn default() -> Self {
        Self {
            open: false,
            file_name: "custom-lower-third.json".into(),
            title: default_lower_third(),
            selected: Some(2),
            target_input_id: None,
            show_grid: true,
            show_safe: true,
            status: String::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            preview_mode: PreviewMode::Static,
            preview_started: 0.0,
            cached_doc: None,
            dirty_doc: true,
        }
    }
}

impl TitleEditorState {
    fn push_undo(&mut self) {
        if self.undo.len() >= 40 {
            self.undo.remove(0);
        }
        self.undo.push(self.title.clone());
        self.redo.clear();
        self.dirty_doc = true;
    }

    fn undo(&mut self) {
        if let Some(prev) = self.undo.pop() {
            self.redo.push(self.title.clone());
            self.title = prev;
            if let Some(sel) = self.selected {
                if sel >= self.title.nodes.len() {
                    self.selected = self.title.nodes.len().checked_sub(1);
                }
            }
            self.dirty_doc = true;
        }
    }

    fn redo(&mut self) {
        if let Some(next) = self.redo.pop() {
            self.undo.push(self.title.clone());
            self.title = next;
            self.dirty_doc = true;
        }
    }

    fn current_path(&self) -> PathBuf {
        let mut name = self.file_name.trim().to_owned();
        if name.is_empty() {
            name = "custom-title.json".into();
        }
        if !name.to_ascii_lowercase().ends_with(".json") {
            name.push_str(".json");
        }
        user_titles_dir().join(name)
    }

    fn ensure_doc(&mut self) -> Option<Arc<Document>> {
        if self.dirty_doc || self.cached_doc.is_none() {
            match compile_json_title(&self.title) {
                Ok(doc) => {
                    self.cached_doc = Some(Arc::new(doc));
                    self.dirty_doc = false;
                }
                Err(err) => {
                    self.status = err;
                }
            }
        }
        self.cached_doc.clone()
    }
}

pub(crate) fn is_open(ctx: &egui::Context) -> bool {
    ctx.data(|d| {
        d.get_temp::<TitleEditorState>(egui::Id::new(EDITOR_ID))
            .is_some_and(|st| st.open)
    })
}

pub(crate) fn toggle(ctx: &egui::Context) {
    let id = egui::Id::new(EDITOR_ID);
    if let Some(mut st) = ctx.data(|d| d.get_temp::<TitleEditorState>(id)) {
        st.open = !st.open;
        ctx.data_mut(|d| d.insert_temp(id, st));
    } else {
        open_new(ctx);
    }
}

pub(crate) fn open_new(ctx: &egui::Context) {
    let st = TitleEditorState {
        open: true,
        ..Default::default()
    };
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(EDITOR_ID), st));
}

pub(crate) fn open_from_source(ctx: &egui::Context, source_path: &str, target_input: Option<u32>) {
    let loaded = if source_path.starts_with("builtin:") {
        load_builtin_raw(source_path)
    } else if source_path.to_ascii_lowercase().ends_with(".json") {
        load_json_title_raw(std::path::Path::new(source_path))
    } else {
        Ok(default_lower_third())
    };
    let (title, status) = match loaded {
        Ok(t) => (t, String::new()),
        Err(err) => (default_lower_third(), err),
    };
    let file_name = if source_path.starts_with("builtin:") {
        format!("{}-custom.json", source_path.trim_start_matches("builtin:"))
    } else {
        std::path::Path::new(source_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .filter(|s| !s.is_empty())
            .map_or_else(|| "custom-title.json".into(), |s| format!("{s}.json"))
    };
    let selected = title.nodes.len().checked_sub(1);
    let st = TitleEditorState {
        open: true,
        file_name,
        title,
        selected,
        target_input_id: target_input,
        status,
        ..Default::default()
    };
    ctx.data_mut(|d| d.insert_temp(egui::Id::new(EDITOR_ID), st));
}

// --- Painted vector icons (work reliably on every OS with zero missing glyphs) ---

fn icon_btn(
    ui: &mut egui::Ui,
    size: Vec2,
    tip: &str,
    active: bool,
    enabled: bool,
    draw_icon: impl FnOnce(&egui::Painter, Rect, Color32),
) -> egui::Response {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(size, sense);
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    let fill = if active {
        ui_kit::ACCENT_BLUE
    } else if enabled && resp.hovered() {
        Color32::from_rgb(0x32, 0x39, 0x46)
    } else {
        Color32::from_rgb(0x23, 0x28, 0x31)
    };
    let fg = if !enabled {
        Color32::from_gray(105)
    } else if active || resp.hovered() {
        Color32::WHITE
    } else {
        Color32::from_gray(215)
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    draw_icon(ui.painter(), rect, fg);
    resp.on_hover_text(tip)
}

fn draw_eye_icon(p: &egui::Painter, rect: Rect, color: Color32, visible: bool) {
    let c = rect.center();
    let st = Stroke::new(1.25_f32, color);
    p.circle_stroke(c, 5.5, st);
    if visible {
        p.circle_filled(c, 2.2, color);
    } else {
        p.line_segment([c + Vec2::new(-5.0, -5.0), c + Vec2::new(5.0, 5.0)], st);
    }
}

fn draw_trash_icon(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let st = Stroke::new(1.2_f32, color);
    p.line_segment(
        [
            Pos2::new(c.x - 5.0, c.y - 3.5),
            Pos2::new(c.x + 5.0, c.y - 3.5),
        ],
        st,
    );
    p.line_segment(
        [
            Pos2::new(c.x - 2.0, c.y - 5.0),
            Pos2::new(c.x + 2.0, c.y - 5.0),
        ],
        st,
    );
    let body = Rect::from_min_max(
        Pos2::new(c.x - 3.8, c.y - 2.5),
        Pos2::new(c.x + 3.8, c.y + 4.8),
    );
    p.rect_stroke(body, 0.5, st, egui::StrokeKind::Inside);
}

fn draw_dup_icon(p: &egui::Painter, rect: Rect, color: Color32) {
    let c = rect.center();
    let st = Stroke::new(1.15_f32, color);
    let back = Rect::from_center_size(c + Vec2::new(-2.0, -2.0), Vec2::splat(7.5));
    let front = Rect::from_center_size(c + Vec2::new(2.0, 2.0), Vec2::splat(7.5));
    p.rect_stroke(back, 1.0, st, egui::StrokeKind::Inside);
    p.rect_filled(front, 1.0, Color32::from_rgb(0x23, 0x28, 0x31));
    p.rect_stroke(front, 1.0, st, egui::StrokeKind::Inside);
}

fn draw_arrow_icon(p: &egui::Painter, rect: Rect, color: Color32, up: bool) {
    let c = rect.center();
    let dy = if up { -3.0 } else { 3.0 };
    let pts = vec![
        Pos2::new(c.x - 4.5, c.y - dy * 0.6),
        Pos2::new(c.x + 4.5, c.y - dy * 0.6),
        Pos2::new(c.x, c.y + dy * 1.1),
    ];
    p.add(egui::Shape::convex_polygon(pts, color, Stroke::NONE));
}

fn draw_align_icon(p: &egui::Painter, rect: Rect, color: Color32, mode: &str) {
    let c = rect.center();
    let st = Stroke::new(1.4_f32, color);
    let widths = [11.0_f32, 7.0, 9.5];
    for (i, w) in widths.iter().enumerate() {
        let y = c.y - 3.5 + i as f32 * 3.5;
        let x0 = match mode {
            "center" => c.x - w * 0.5,
            "right" => c.x + 5.5 - w,
            _ => c.x - 5.5,
        };
        p.line_segment([Pos2::new(x0, y), Pos2::new(x0 + w, y)], st);
    }
}

fn section_heading(ui: &mut egui::Ui, label: &str) {
    ui.add_space(6.0);
    ui_kit::divider(ui);
    ui.add_space(6.0);
    ui.label(
        RichText::new(label)
            .strong()
            .size(10.5)
            .color(Color32::from_gray(170)),
    );
    ui.add_space(2.0);
}

pub(crate) fn title_editor_window(ctx: &egui::Context, s: &mut Switcher) {
    let id = egui::Id::new(EDITOR_ID);
    let Some(mut st) = ctx.data(|d| d.get_temp::<TitleEditorState>(id)) else {
        return;
    };
    if !st.open {
        return;
    }

    let now = ctx.input(|i| i.time);
    let mut open = st.open;
    let screen = ctx.screen_rect();
    let win_w = (screen.width() - 48.0).clamp(900.0, 1140.0);
    let body_h = (screen.height() - 188.0).clamp(420.0, 540.0);

    // Keyboard shortcuts inside editor
    if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Z))
        && !ctx.wants_keyboard_input()
    {
        if ctx.input(|i| i.modifiers.shift) {
            st.redo();
        } else {
            st.undo();
        }
    }
    if ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::Y))
        && !ctx.wants_keyboard_input()
    {
        st.redo();
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Delete)) && !ctx.wants_keyboard_input() {
        if let Some(sel) = st.selected {
            st.push_undo();
            st.title.nodes.remove(sel);
            st.selected = st.title.nodes.len().checked_sub(1);
        }
    }

    let mut add_to_switcher = false;
    let mut save_clicked = false;

    egui::Window::new("Title Editor")
        .id(egui::Id::new("livemix-title-editor-win-v2"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .max_size([win_w + 24.0, (screen.height() - 32.0).max(380.0)])
        .show(ctx, |ui| {
            ui.set_width(win_w);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;

                // --- 1. Top Toolbar (generous padding & grouped actions) ---
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(10, 8))
                    .show(ui, |ui| {
                        ui.set_width(win_w - 20.0);
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;

                            if ui
                                .add(
                                    egui::Button::new(RichText::new("New").size(12.0))
                                        .min_size(Vec2::new(54.0, 28.0))
                                        .corner_radius(3.0),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Create a blank starter lower third")
                                .clicked()
                            {
                                st.push_undo();
                                st.title = default_lower_third();
                                st.file_name = "custom-lower-third.json".into();
                                st.selected = Some(2);
                                st.target_input_id = None;
                                st.status = "Created starter lower third.".into();
                            }

                            ui.add(
                                egui::TextEdit::singleline(&mut st.file_name)
                                    .desired_width(210.0)
                                    .hint_text("title-name.json"),
                            );

                            if ui
                                .add(
                                    egui::Button::new(RichText::new("Save").size(12.0))
                                        .min_size(Vec2::new(62.0, 28.0))
                                        .corner_radius(3.0),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Save template to your titles folder")
                                .clicked()
                            {
                                save_clicked = true;
                            }

                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("Add to Switcher")
                                            .size(12.0)
                                            .strong()
                                            .color(Color32::WHITE),
                                    )
                                    .fill(ui_kit::ACCENT_BLUE)
                                    .min_size(Vec2::new(118.0, 28.0))
                                    .corner_radius(3.0),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            {
                                add_to_switcher = true;
                            }

                            ui.add_space(10.0);
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("+ Rect").size(12.0))
                                        .fill(Color32::from_rgb(0x1f, 0x29, 0x37))
                                        .min_size(Vec2::new(68.0, 28.0))
                                        .corner_radius(3.0),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Add a rectangle / shape layer")
                                .clicked()
                            {
                                st.push_undo();
                                let n = st.title.nodes.len() + 1;
                                st.title.nodes.push(JsonNode {
                                    name: format!("Rect{n}"),
                                    kind: "rectangle".into(),
                                    x: 160.0,
                                    y: 740.0,
                                    width: 420.0,
                                    height: 90.0,
                                    corner_radius: 8.0,
                                    rotation: 0.0,
                                    opacity: 0.95,
                                    visible: true,
                                    fill: Some(JsonBrush::solid(Color32::from_rgb(
                                        0x1f, 0x29, 0x37,
                                    ))),
                                    stroke: None,
                                    stroke_width: 0.0,
                                    field: None,
                                    text: None,
                                });
                                st.selected = Some(st.title.nodes.len() - 1);
                            }
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("+ Text").size(12.0))
                                        .fill(Color32::from_rgb(0x1f, 0x29, 0x37))
                                        .min_size(Vec2::new(68.0, 28.0))
                                        .corner_radius(3.0),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .on_hover_text("Add an editable text layer")
                                .clicked()
                            {
                                st.push_undo();
                                let n = st.title.nodes.len() + 1;
                                st.title.nodes.push(JsonNode {
                                    name: format!("Text{n}"),
                                    kind: "text".into(),
                                    x: 180.0,
                                    y: 760.0,
                                    width: 380.0,
                                    height: 50.0,
                                    corner_radius: 0.0,
                                    rotation: 0.0,
                                    opacity: 1.0,
                                    visible: true,
                                    fill: Some(JsonBrush::solid(Color32::WHITE)),
                                    stroke: None,
                                    stroke_width: 0.0,
                                    field: Some(JsonField {
                                        label: format!("Text{n}"),
                                    }),
                                    text: Some(JsonText {
                                        string: "New Text".into(),
                                        font_family: "Inter".into(),
                                        font_size: 36.0,
                                        weight: 600,
                                        italic: false,
                                        uppercase: false,
                                        wrap: false,
                                        line_spacing: 0.0,
                                        alignment: "left".into(),
                                        vertical_alignment: "center".into(),
                                        fit: "shrink".into(),
                                    }),
                                });
                                st.selected = Some(st.title.nodes.len() - 1);
                            }

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    ui.spacing_mut().item_spacing.x = 6.0;
                                    let safe_col = Color32::from_rgb(0xf5, 0x9e, 0x0b);
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Safe").size(11.5).color(
                                                    if st.show_safe {
                                                        Color32::WHITE
                                                    } else {
                                                        Color32::from_gray(175)
                                                    },
                                                ),
                                            )
                                            .fill(if st.show_safe {
                                                Color32::from_rgba_unmultiplied(
                                                    safe_col.r(),
                                                    safe_col.g(),
                                                    safe_col.b(),
                                                    55,
                                                )
                                            } else {
                                                Color32::from_rgb(0x23, 0x28, 0x31)
                                            })
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                if st.show_safe {
                                                    safe_col
                                                } else {
                                                    Color32::from_rgb(0x3a, 0x40, 0x4a)
                                                },
                                            ))
                                            .min_size(Vec2::new(50.0, 26.0))
                                            .corner_radius(3.0),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text("Toggle broadcast safe area guide")
                                        .clicked()
                                    {
                                        st.show_safe = !st.show_safe;
                                    }
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("Grid").size(11.5).color(
                                                    if st.show_grid {
                                                        Color32::WHITE
                                                    } else {
                                                        Color32::from_gray(175)
                                                    },
                                                ),
                                            )
                                            .fill(if st.show_grid {
                                                Color32::from_rgba_unmultiplied(
                                                    0x2d, 0x5c, 0xa8, 90,
                                                )
                                            } else {
                                                Color32::from_rgb(0x23, 0x28, 0x31)
                                            })
                                            .stroke(Stroke::new(
                                                1.0_f32,
                                                if st.show_grid {
                                                    ui_kit::ACCENT_BLUE
                                                } else {
                                                    Color32::from_rgb(0x3a, 0x40, 0x4a)
                                                },
                                            ))
                                            .min_size(Vec2::new(48.0, 26.0))
                                            .corner_radius(3.0),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text("Toggle rule-of-thirds grid")
                                        .clicked()
                                    {
                                        st.show_grid = !st.show_grid;
                                    }
                                    ui.add_space(4.0);
                                    if ui
                                        .add_enabled(
                                            !st.redo.is_empty(),
                                            egui::Button::new(RichText::new("Redo").size(11.5))
                                                .min_size(Vec2::new(48.0, 26.0)),
                                        )
                                        .on_hover_text("Redo (Ctrl+Y)")
                                        .clicked()
                                    {
                                        st.redo();
                                    }
                                    if ui
                                        .add_enabled(
                                            !st.undo.is_empty(),
                                            egui::Button::new(RichText::new("Undo").size(11.5))
                                                .min_size(Vec2::new(48.0, 26.0)),
                                        )
                                        .on_hover_text("Undo (Ctrl+Z)")
                                        .clicked()
                                    {
                                        st.undo();
                                    }
                                },
                            );
                        });
                    });

                ui_kit::divider(ui);

                // --- 2. 3-Pane Studio Body ---
                let left_w = 224.0_f32;
                let right_w = 286.0_f32;
                let center_w = (win_w - left_w - right_w - 2.0).max(340.0);

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    // 1. LEFT PANE: Layers with painted vector icons
                    egui::Frame::new()
                        .fill(ui_kit::SIDEBAR_BG)
                        .inner_margin(egui::Margin::same(12))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(left_w - 24.0);
                                ui.set_min_height(body_h - 24.0);
                                ui.spacing_mut().item_spacing.y = 6.0;

                                ui.horizontal(|ui| {
                                    ui.label(
                                        RichText::new("LAYERS")
                                            .strong()
                                            .size(11.5)
                                            .color(Color32::from_gray(195)),
                                    );
                                    ui.with_layout(
                                        egui::Layout::right_to_left(egui::Align::Center),
                                        |ui| {
                                            ui.spacing_mut().item_spacing.x = 4.0;
                                            let has_sel = st.selected.is_some();
                                            let count = st.title.nodes.len();
                                            if icon_btn(
                                                ui,
                                                Vec2::splat(22.0),
                                                "Delete selected layer",
                                                false,
                                                has_sel,
                                                draw_trash_icon,
                                            )
                                            .clicked()
                                            {
                                                if let Some(sel) = st.selected {
                                                    st.push_undo();
                                                    st.title.nodes.remove(sel);
                                                    st.selected =
                                                        st.title.nodes.len().checked_sub(1);
                                                }
                                            }
                                            if icon_btn(
                                                ui,
                                                Vec2::splat(22.0),
                                                "Duplicate selected layer",
                                                false,
                                                has_sel,
                                                draw_dup_icon,
                                            )
                                            .clicked()
                                            {
                                                if let Some(sel) = st.selected {
                                                    st.push_undo();
                                                    let mut dup = st.title.nodes[sel].clone();
                                                    dup.name = format!("{}_copy", dup.name);
                                                    dup.x += 20.0;
                                                    dup.y += 20.0;
                                                    st.title.nodes.insert(sel + 1, dup);
                                                    st.selected = Some(sel + 1);
                                                }
                                            }
                                            let can_down = st.selected.is_some_and(|i| i > 0);
                                            if icon_btn(
                                                ui,
                                                Vec2::splat(22.0),
                                                "Send backward",
                                                false,
                                                can_down,
                                                |p, r, c| draw_arrow_icon(p, r, c, false),
                                            )
                                            .clicked()
                                            {
                                                if let Some(sel) = st.selected {
                                                    st.push_undo();
                                                    st.title.nodes.swap(sel, sel - 1);
                                                    st.selected = Some(sel - 1);
                                                }
                                            }
                                            let can_up = st.selected.is_some_and(|i| i + 1 < count);
                                            if icon_btn(
                                                ui,
                                                Vec2::splat(22.0),
                                                "Bring forward",
                                                false,
                                                can_up,
                                                |p, r, c| draw_arrow_icon(p, r, c, true),
                                            )
                                            .clicked()
                                            {
                                                if let Some(sel) = st.selected {
                                                    st.push_undo();
                                                    st.title.nodes.swap(sel, sel + 1);
                                                    st.selected = Some(sel + 1);
                                                }
                                            }
                                        },
                                    );
                                });
                                ui_kit::divider(ui);

                                let count = st.title.nodes.len();
                                egui::ScrollArea::vertical()
                                    .id_salt("title-editor-layers")
                                    .max_height(body_h - 68.0)
                                    .show(ui, |ui| {
                                        ui.spacing_mut().item_spacing.y = 5.0;
                                        for idx in (0..count).rev() {
                                            let active = st.selected == Some(idx);
                                            let is_text = st.title.nodes[idx]
                                                .kind
                                                .eq_ignore_ascii_case("text");
                                            let name = st.title.nodes[idx].name.clone();
                                            let vis = st.title.nodes[idx].visible;
                                            let row_w = ui.available_width();
                                            let (row_r, _) = ui.allocate_exact_size(
                                                Vec2::new(row_w, 34.0),
                                                Sense::hover(),
                                            );
                                            let click_r = Rect::from_min_max(
                                                row_r.min,
                                                Pos2::new(row_r.right() - 32.0, row_r.bottom()),
                                            );
                                            let row_resp = ui
                                                .interact(
                                                    click_r,
                                                    egui::Id::new(("te-layer-row", idx)),
                                                    Sense::click(),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            let p = ui.painter();
                                            let bg = if active {
                                                ui_kit::NAV_ACTIVE_BG
                                            } else if row_resp.hovered() {
                                                Color32::from_rgb(0x23, 0x29, 0x36)
                                            } else {
                                                Color32::from_rgb(0x1b, 0x20, 0x29)
                                            };
                                            p.rect_filled(row_r, 4.0, bg);

                                            // Type badge icon (T for Text, painted rounded square for Rect)
                                            let badge_r = Rect::from_center_size(
                                                Pos2::new(row_r.left() + 16.0, row_r.center().y),
                                                Vec2::splat(20.0),
                                            );
                                            if is_text {
                                                p.rect_filled(
                                                    badge_r,
                                                    3.0,
                                                    Color32::from_rgba_unmultiplied(
                                                        0x3b, 0x82, 0xf6, 55,
                                                    ),
                                                );
                                                p.text(
                                                    badge_r.center(),
                                                    egui::Align2::CENTER_CENTER,
                                                    "T",
                                                    egui::FontId::proportional(11.5),
                                                    Color32::from_rgb(0x93, 0xc5, 0xfd),
                                                );
                                            } else {
                                                p.rect_filled(
                                                    badge_r,
                                                    3.0,
                                                    Color32::from_rgba_unmultiplied(
                                                        0x10, 0xb9, 0x81, 50,
                                                    ),
                                                );
                                                p.rect_stroke(
                                                    badge_r.shrink(5.0),
                                                    1.0,
                                                    Stroke::new(
                                                        1.4_f32,
                                                        Color32::from_rgb(0x6e, 0xe7, 0xb7),
                                                    ),
                                                    egui::StrokeKind::Inside,
                                                );
                                            }

                                            // Layer name
                                            let fg = if active {
                                                Color32::WHITE
                                            } else if vis {
                                                Color32::from_gray(225)
                                            } else {
                                                Color32::from_gray(135)
                                            };
                                            let label_text = if name.chars().count() > 16 {
                                                format!(
                                                    "{}…",
                                                    name.chars().take(15).collect::<String>()
                                                )
                                            } else {
                                                name
                                            };
                                            p.text(
                                                Pos2::new(row_r.left() + 33.0, row_r.center().y),
                                                egui::Align2::LEFT_CENTER,
                                                label_text,
                                                egui::FontId::proportional(12.0),
                                                fg,
                                            );
                                            if row_resp.clicked() {
                                                st.selected = Some(idx);
                                            }

                                            // Visibility eye toggle
                                            let eye_r = Rect::from_center_size(
                                                Pos2::new(row_r.right() - 16.0, row_r.center().y),
                                                Vec2::splat(22.0),
                                            );
                                            let eye_resp = ui
                                                .interact(
                                                    eye_r,
                                                    egui::Id::new(("te-layer-eye", idx)),
                                                    Sense::click(),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .on_hover_text(if vis {
                                                    "Hide layer"
                                                } else {
                                                    "Show layer"
                                                });
                                            draw_eye_icon(
                                                p,
                                                eye_r,
                                                if vis {
                                                    Color32::from_gray(225)
                                                } else {
                                                    Color32::from_gray(115)
                                                },
                                                vis,
                                            );
                                            if eye_resp.clicked() {
                                                st.title.nodes[idx].visible = !vis;
                                                st.dirty_doc = true;
                                            }
                                        }
                                    });
                            });
                        });

                    ui_kit::vertical_divider(ui, body_h);

                    // 2. CENTER PANE: Perfectly centered 16:9 Canvas
                    egui::Frame::new()
                        .fill(Color32::from_rgb(0x0b, 0x0d, 0x11))
                        .inner_margin(egui::Margin::ZERO)
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(center_w);
                                ui.set_min_height(body_h);
                                let stage_h_avail = (body_h - 46.0).max(200.0);
                                let (outer, _) = ui.allocate_exact_size(
                                    Vec2::new(center_w, stage_h_avail),
                                    Sense::hover(),
                                );
                                let pad = 24.0;
                                let max_w = (center_w - pad * 2.0).max(160.0);
                                let max_h = (stage_h_avail - pad * 2.0).max(90.0);
                                let doc_w = st.title.width.max(1.0);
                                let doc_h = st.title.height.max(1.0);
                                let scale = (max_w / doc_w).min(max_h / doc_h);
                                let canvas = Rect::from_center_size(
                                    outer.center(),
                                    Vec2::new(doc_w * scale, doc_h * scale),
                                );

                                // Checkerboard transparency backdrop
                                let p = ui.painter_at(canvas);
                                let cell = 12.0;
                                let cols = (canvas.width() / cell).ceil() as usize;
                                let rows = (canvas.height() / cell).ceil() as usize;
                                for ry in 0..rows {
                                    for rx in 0..cols {
                                        let col = if (rx + ry) % 2 == 0 {
                                            Color32::from_rgb(0x28, 0x2c, 0x34)
                                        } else {
                                            Color32::from_rgb(0x1f, 0x23, 0x2a)
                                        };
                                        let r = Rect::from_min_size(
                                            canvas.min
                                                + Vec2::new(rx as f32 * cell, ry as f32 * cell),
                                            Vec2::splat(cell),
                                        );
                                        p.rect_filled(r, 0.0, col);
                                    }
                                }

                                // Live rendered title via gt::Document::draw_with
                                let doc_opt = st.ensure_doc();
                                if let Some(doc) = doc_opt {
                                    let elapsed = (now - st.preview_started).max(0.0) as f32;
                                    let cue = match st.preview_mode {
                                        PreviewMode::Static => super::Cue::Rest,
                                        PreviewMode::Intro => super::Cue::In(elapsed),
                                        PreviewMode::Outro => super::Cue::Out(elapsed),
                                    };
                                    let texts = BTreeMap::new();
                                    doc.draw_with(
                                        &p,
                                        canvas,
                                        1.0,
                                        &texts,
                                        cue,
                                        &[],
                                        &std::collections::HashMap::new(),
                                        now,
                                    );
                                    if matches!(
                                        st.preview_mode,
                                        PreviewMode::Intro | PreviewMode::Outro
                                    ) {
                                        ctx.request_repaint();
                                    }
                                }

                                // Grid & Broadcast Safe Area overlays
                                let po = ui.painter();
                                if st.show_grid {
                                    let gc = Color32::from_white_alpha(28);
                                    for k in [1.0 / 3.0, 2.0 / 3.0] {
                                        let gx = canvas.left() + canvas.width() * k;
                                        let gy = canvas.top() + canvas.height() * k;
                                        po.line_segment(
                                            [
                                                Pos2::new(gx, canvas.top()),
                                                Pos2::new(gx, canvas.bottom()),
                                            ],
                                            Stroke::new(1.0_f32, gc),
                                        );
                                        po.line_segment(
                                            [
                                                Pos2::new(canvas.left(), gy),
                                                Pos2::new(canvas.right(), gy),
                                            ],
                                            Stroke::new(1.0_f32, gc),
                                        );
                                    }
                                }
                                if st.show_safe {
                                    let safe = Rect::from_center_size(
                                        canvas.center(),
                                        canvas.size() * 0.9,
                                    );
                                    po.rect_stroke(
                                        safe,
                                        0.0,
                                        Stroke::new(
                                            1.0_f32,
                                            Color32::from_rgba_unmultiplied(0xf5, 0x9e, 0x0b, 125),
                                        ),
                                        egui::StrokeKind::Inside,
                                    );
                                }
                                po.rect_stroke(
                                    canvas,
                                    0.0,
                                    Stroke::new(1.0_f32, Color32::from_rgb(0x45, 0x4d, 0x5c)),
                                    egui::StrokeKind::Inside,
                                );

                                // Interactive selection, drag, and corner resize handles
                                let mut clicked_idx = None;
                                let mut dragged_dirty = false;
                                let mut snap_x = false;
                                let mut snap_y = false;
                                for (idx, node) in st.title.nodes.iter_mut().enumerate() {
                                    if !node.visible {
                                        continue;
                                    }
                                    let nr = Rect::from_min_size(
                                        canvas.min + Vec2::new(node.x * scale, node.y * scale),
                                        Vec2::new(
                                            node.width.max(10.0) * scale,
                                            node.height.max(10.0) * scale,
                                        ),
                                    );
                                    let is_sel = st.selected == Some(idx);
                                    let hit = ui.interact(
                                        nr,
                                        egui::Id::new(("te-node", idx)),
                                        Sense::click_and_drag(),
                                    );
                                    if hit.clicked() || hit.drag_started() {
                                        clicked_idx = Some(idx);
                                    }
                                    if is_sel {
                                        po.rect_stroke(
                                            nr,
                                            0.0,
                                            Stroke::new(1.5_f32, ui_kit::ACCENT_BLUE),
                                            egui::StrokeKind::Inside,
                                        );
                                        if hit.dragged() {
                                            let d = hit.drag_delta();
                                            node.x = (node.x + d.x / scale).round();
                                            node.y = (node.y + d.y / scale).round();
                                            if (node.x + node.width * 0.5 - doc_w * 0.5).abs()
                                                < 12.0
                                            {
                                                node.x = ((doc_w - node.width) * 0.5).round();
                                                snap_x = true;
                                            }
                                            if (node.y + node.height * 0.5 - doc_h * 0.5).abs()
                                                < 12.0
                                            {
                                                node.y = ((doc_h - node.height) * 0.5).round();
                                                snap_y = true;
                                            }
                                            dragged_dirty = true;
                                        }
                                        let h = Rect::from_min_size(
                                            nr.right_bottom() - Vec2::splat(9.0),
                                            Vec2::splat(9.0),
                                        );
                                        po.rect_filled(h, 1.0, ui_kit::ACCENT_BLUE);
                                        po.rect_stroke(
                                            h,
                                            1.0,
                                            Stroke::new(1.0_f32, Color32::WHITE),
                                            egui::StrokeKind::Inside,
                                        );
                                        let rr = ui
                                            .interact(
                                                h.expand(3.0),
                                                egui::Id::new(("te-resize", idx)),
                                                Sense::drag(),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::ResizeNwSe);
                                        if rr.dragged() {
                                            let d = rr.drag_delta();
                                            node.width =
                                                (node.width + d.x / scale).max(16.0).round();
                                            node.height =
                                                (node.height + d.y / scale).max(12.0).round();
                                            dragged_dirty = true;
                                        }
                                    }
                                }
                                if let Some(idx) = clicked_idx {
                                    st.selected = Some(idx);
                                }
                                if dragged_dirty {
                                    st.dirty_doc = true;
                                }
                                if snap_x {
                                    po.line_segment(
                                        [
                                            Pos2::new(canvas.center().x, canvas.top()),
                                            Pos2::new(canvas.center().x, canvas.bottom()),
                                        ],
                                        Stroke::new(1.2_f32, Color32::from_rgb(0x10, 0xb9, 0x81)),
                                    );
                                }
                                if snap_y {
                                    po.line_segment(
                                        [
                                            Pos2::new(canvas.left(), canvas.center().y),
                                            Pos2::new(canvas.right(), canvas.center().y),
                                        ],
                                        Stroke::new(1.2_f32, Color32::from_rgb(0x10, 0xb9, 0x81)),
                                    );
                                }

                                // Centered Preview Animation Transport Bar
                                egui::Frame::new()
                                    .fill(Color32::from_rgb(0x13, 0x16, 0x1c))
                                    .inner_margin(egui::Margin::symmetric(16, 9))
                                    .show(ui, |ui| {
                                        ui.set_width(center_w - 32.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            for (mode, label) in [
                                                (PreviewMode::Intro, "Play Intro"),
                                                (PreviewMode::Static, "Static"),
                                                (PreviewMode::Outro, "Play Outro"),
                                            ] {
                                                let sel = st.preview_mode == mode;
                                                if ui
                                                    .add(
                                                        egui::Button::new(
                                                            RichText::new(label).size(11.5).color(
                                                                if sel {
                                                                    Color32::WHITE
                                                                } else {
                                                                    Color32::from_gray(190)
                                                                },
                                                            ),
                                                        )
                                                        .fill(if sel {
                                                            ui_kit::ACCENT_BLUE
                                                        } else {
                                                            Color32::from_rgb(0x23, 0x28, 0x31)
                                                        })
                                                        .min_size(Vec2::new(78.0, 26.0))
                                                        .corner_radius(3.0),
                                                    )
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                    .clicked()
                                                {
                                                    st.preview_mode = mode;
                                                    st.preview_started = now;
                                                }
                                            }
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    ui.label(
                                                        RichText::new(format!(
                                                            "{:.0} × {:.0}",
                                                            st.title.width, st.title.height
                                                        ))
                                                        .size(11.0)
                                                        .color(Color32::from_gray(150)),
                                                    );
                                                },
                                            );
                                        });
                                    });
                            });
                        });

                    ui_kit::vertical_divider(ui, body_h);

                    // 3. RIGHT PANE: Spacious Properties Inspector
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(right_w - 28.0);
                                ui.set_min_height(body_h - 24.0);
                                egui::ScrollArea::vertical()
                                    .id_salt("title-editor-inspector")
                                    .max_height(body_h - 24.0)
                                    .show(ui, |ui| {
                                        let Some(sel) = st.selected else {
                                            ui.label(
                                                RichText::new(
                                                    "Select a layer to edit its properties.",
                                                )
                                                .color(Color32::from_gray(155)),
                                            );
                                            return;
                                        };
                                        if sel >= st.title.nodes.len() {
                                            return;
                                        }
                                        let mut dirty = false;
                                        let node_name = st.title.nodes[sel].name.clone();
                                        let node = &mut st.title.nodes[sel];

                                        ui.label(
                                            RichText::new("TRANSFORM")
                                                .strong()
                                                .size(10.5)
                                                .color(Color32::from_gray(170)),
                                        );
                                        ui.add_space(4.0);

                                        egui::Grid::new("te-geom-v2")
                                            .num_columns(2)
                                            .spacing([12.0, 8.0])
                                            .show(ui, |ui| {
                                                ui.label("Name");
                                                dirty |= ui
                                                    .add(
                                                        egui::TextEdit::singleline(&mut node.name)
                                                            .desired_width(166.0),
                                                    )
                                                    .changed();
                                                ui.end_row();
                                                ui.label("X / Y");
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    dirty |= ui
                                                        .add_sized(
                                                            [72.0, 22.0],
                                                            egui::DragValue::new(&mut node.x)
                                                                .speed(2.0),
                                                        )
                                                        .changed();
                                                    dirty |= ui
                                                        .add_sized(
                                                            [72.0, 22.0],
                                                            egui::DragValue::new(&mut node.y)
                                                                .speed(2.0),
                                                        )
                                                        .changed();
                                                });
                                                ui.end_row();
                                                ui.label("W / H");
                                                ui.horizontal(|ui| {
                                                    ui.spacing_mut().item_spacing.x = 6.0;
                                                    dirty |= ui
                                                        .add_sized(
                                                            [72.0, 22.0],
                                                            egui::DragValue::new(&mut node.width)
                                                                .range(8.0..=3840.0)
                                                                .speed(2.0),
                                                        )
                                                        .changed();
                                                    dirty |= ui
                                                        .add_sized(
                                                            [72.0, 22.0],
                                                            egui::DragValue::new(&mut node.height)
                                                                .range(8.0..=2160.0)
                                                                .speed(2.0),
                                                        )
                                                        .changed();
                                                });
                                                ui.end_row();
                                                ui.label("Rotate");
                                                dirty |= ui
                                                    .add_sized(
                                                        [72.0, 22.0],
                                                        egui::DragValue::new(&mut node.rotation)
                                                            .range(-360.0..=360.0)
                                                            .suffix("°"),
                                                    )
                                                    .changed();
                                                ui.end_row();
                                                ui.label("Opacity");
                                                dirty |= ui
                                                    .add(egui::Slider::new(
                                                        &mut node.opacity,
                                                        0.0..=1.0,
                                                    ))
                                                    .changed();
                                                ui.end_row();
                                            });
                                        ui.add_space(4.0);
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 6.0;
                                            let doc_w = st.title.width.max(1.0);
                                            let doc_h = st.title.height.max(1.0);
                                            if ui
                                                .small_button("Center H")
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .on_hover_text("Center horizontally on canvas")
                                                .clicked()
                                            {
                                                node.x = ((doc_w - node.width) * 0.5).round();
                                                dirty = true;
                                            }
                                            if ui
                                                .small_button("Center V")
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .on_hover_text("Center vertically on canvas")
                                                .clicked()
                                            {
                                                node.y = ((doc_h - node.height) * 0.5).round();
                                                dirty = true;
                                            }
                                        });

                                        section_heading(ui, "APPEARANCE");
                                        let mut is_grad = node
                                            .fill
                                            .as_ref()
                                            .is_some_and(|b| b.kind.eq_ignore_ascii_case("linear"));
                                        if ui
                                            .checkbox(&mut is_grad, "Linear gradient fill")
                                            .changed()
                                        {
                                            let c0 = node
                                                .fill
                                                .as_ref()
                                                .map(|b| parse_hex_rgba(&b.color))
                                                .unwrap_or(Color32::from_rgb(0x2d, 0x6c, 0xdf));
                                            node.fill = Some(if is_grad {
                                                JsonBrush {
                                                    kind: "linear".into(),
                                                    color: format_hex_rgba(c0),
                                                    start: Some(JsonPoint { x: 0.0, y: 0.0 }),
                                                    end: Some(JsonPoint { x: 1.0, y: 0.0 }),
                                                    stops: vec![
                                                        JsonStop {
                                                            position: 0.0,
                                                            color: format_hex_rgba(c0),
                                                        },
                                                        JsonStop {
                                                            position: 1.0,
                                                            color: "#111827".into(),
                                                        },
                                                    ],
                                                }
                                            } else {
                                                JsonBrush::solid(c0)
                                            });
                                            dirty = true;
                                        }
                                        ui.add_space(4.0);
                                        if is_grad {
                                            if let Some(fill) = &mut node.fill {
                                                if fill.stops.len() >= 2 {
                                                    let mut c1 =
                                                        parse_hex_rgba(&fill.stops[0].color)
                                                            .to_srgba_unmultiplied();
                                                    let mut c2 =
                                                        parse_hex_rgba(&fill.stops[1].color)
                                                            .to_srgba_unmultiplied();
                                                    ui.horizontal(|ui| {
                                                        ui.spacing_mut().item_spacing.x = 10.0;
                                                        ui.label("Colors");
                                                        if ui
                                                            .color_edit_button_srgba_unmultiplied(
                                                                &mut c1,
                                                            )
                                                            .changed()
                                                        {
                                                            fill.stops[0].color = format_hex_rgba(
                                                                Color32::from_rgba_unmultiplied(
                                                                    c1[0], c1[1], c1[2], c1[3],
                                                                ),
                                                            );
                                                            dirty = true;
                                                        }
                                                        if ui
                                                            .color_edit_button_srgba_unmultiplied(
                                                                &mut c2,
                                                            )
                                                            .changed()
                                                        {
                                                            fill.stops[1].color = format_hex_rgba(
                                                                Color32::from_rgba_unmultiplied(
                                                                    c2[0], c2[1], c2[2], c2[3],
                                                                ),
                                                            );
                                                            dirty = true;
                                                        }
                                                    });
                                                }
                                            }
                                        } else {
                                            let mut rgba = node
                                                .fill
                                                .as_ref()
                                                .map(|b| parse_hex_rgba(&b.color))
                                                .unwrap_or(Color32::WHITE)
                                                .to_srgba_unmultiplied();
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 10.0;
                                                ui.label("Color");
                                                if ui
                                                    .color_edit_button_srgba_unmultiplied(&mut rgba)
                                                    .changed()
                                                {
                                                    node.fill = Some(JsonBrush::solid(
                                                        Color32::from_rgba_unmultiplied(
                                                            rgba[0], rgba[1], rgba[2], rgba[3],
                                                        ),
                                                    ));
                                                    dirty = true;
                                                }
                                            });
                                        }

                                        if node.kind.eq_ignore_ascii_case("text") {
                                            section_heading(ui, "TYPOGRAPHY");
                                            let txt = node.text.get_or_insert_with(|| JsonText {
                                                string: "Text".into(),
                                                font_family: "Inter".into(),
                                                font_size: 36.0,
                                                weight: 400,
                                                italic: false,
                                                uppercase: false,
                                                wrap: false,
                                                line_spacing: 0.0,
                                                alignment: "left".into(),
                                                vertical_alignment: "center".into(),
                                                fit: "shrink".into(),
                                            });
                                            dirty |= ui
                                                .add(
                                                    egui::TextEdit::multiline(&mut txt.string)
                                                        .desired_rows(2)
                                                        .desired_width(f32::INFINITY),
                                                )
                                                .changed();
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                ui.label("Size");
                                                dirty |= ui
                                                    .add_sized(
                                                        [54.0, 22.0],
                                                        egui::DragValue::new(&mut txt.font_size)
                                                            .range(8.0..=240.0),
                                                    )
                                                    .changed();
                                                ui.add_space(6.0);
                                                ui.label("Weight");
                                                dirty |= ui
                                                    .add_sized(
                                                        [54.0, 22.0],
                                                        egui::DragValue::new(&mut txt.weight)
                                                            .range(100..=900)
                                                            .speed(100.0),
                                                    )
                                                    .changed();
                                            });
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 6.0;
                                                ui.label("Align");
                                                for mode in ["left", "center", "right"] {
                                                    let sel =
                                                        txt.alignment.eq_ignore_ascii_case(mode);
                                                    if icon_btn(
                                                        ui,
                                                        Vec2::new(34.0, 24.0),
                                                        mode,
                                                        sel,
                                                        true,
                                                        |p, r, c| draw_align_icon(p, r, c, mode),
                                                    )
                                                    .clicked()
                                                    {
                                                        txt.alignment = mode.into();
                                                        dirty = true;
                                                    }
                                                }
                                            });
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 14.0;
                                                dirty |= ui
                                                    .checkbox(&mut txt.uppercase, "Uppercase")
                                                    .changed();
                                                dirty |=
                                                    ui.checkbox(&mut txt.wrap, "Wrap").changed();
                                            });
                                            ui.add_space(4.0);
                                            let mut editable = node.field.is_some();
                                            if ui
                                                .checkbox(
                                                    &mut editable,
                                                    "Editable field in LiveMix",
                                                )
                                                .changed()
                                            {
                                                node.field = editable.then(|| JsonField {
                                                    label: node.name.clone(),
                                                });
                                                dirty = true;
                                            }
                                        } else {
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 10.0;
                                                ui.label("Corner Radius");
                                                dirty |= ui
                                                    .add_sized(
                                                        [64.0, 22.0],
                                                        egui::DragValue::new(
                                                            &mut node.corner_radius,
                                                        )
                                                        .range(0.0..=200.0)
                                                        .suffix(" px"),
                                                    )
                                                    .changed();
                                            });
                                        }

                                        section_heading(ui, "INTRO ANIMATION");
                                        let intro_sb =
                                            st.title.storyboards.iter().position(|sb| {
                                                sb.kind.eq_ignore_ascii_case("intro")
                                            });
                                        let sb_idx = intro_sb.unwrap_or_else(|| {
                                            st.title.storyboards.push(JsonStoryboard {
                                                kind: "intro".into(),
                                                animations: Vec::new(),
                                            });
                                            st.title.storyboards.len() - 1
                                        });
                                        let anim_pos = st.title.storyboards[sb_idx]
                                            .animations
                                            .iter()
                                            .position(|a| a.target == node_name);
                                        let mut effect = anim_pos
                                            .map(|i| {
                                                st.title.storyboards[sb_idx].animations[i]
                                                    .effect
                                                    .clone()
                                            })
                                            .unwrap_or_else(|| "none".into());
                                        egui::ComboBox::from_id_salt("te-intro-fx-v2")
                                            .width(180.0)
                                            .selected_text(&effect)
                                            .show_ui(ui, |ui| {
                                                for fx in ["none", "fade", "slide", "wipe", "zoom"]
                                                {
                                                    if ui
                                                        .selectable_value(
                                                            &mut effect,
                                                            fx.into(),
                                                            fx,
                                                        )
                                                        .changed()
                                                    {
                                                        dirty = true;
                                                    }
                                                }
                                            });
                                        if effect == "none" {
                                            if let Some(i) = anim_pos {
                                                st.title.storyboards[sb_idx].animations.remove(i);
                                                dirty = true;
                                            }
                                        } else {
                                            let anim = if let Some(i) = anim_pos {
                                                &mut st.title.storyboards[sb_idx].animations[i]
                                            } else {
                                                st.title.storyboards[sb_idx].animations.push(
                                                    JsonAnim {
                                                        target: node_name.clone(),
                                                        effect: effect.clone(),
                                                        direction: "left".into(),
                                                        delay: 0.0,
                                                        duration: 0.4,
                                                        easing: "easeOut".into(),
                                                        from_center: false,
                                                        reverse: false,
                                                    },
                                                );
                                                st.title.storyboards[sb_idx]
                                                    .animations
                                                    .last_mut()
                                                    .unwrap()
                                            };
                                            anim.effect = effect;
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                ui.label("Duration");
                                                dirty |= ui
                                                    .add_sized(
                                                        [54.0, 22.0],
                                                        egui::DragValue::new(&mut anim.duration)
                                                            .range(0.05..=5.0)
                                                            .speed(0.05)
                                                            .suffix("s"),
                                                    )
                                                    .changed();
                                                ui.add_space(6.0);
                                                ui.label("Delay");
                                                dirty |= ui
                                                    .add_sized(
                                                        [54.0, 22.0],
                                                        egui::DragValue::new(&mut anim.delay)
                                                            .range(0.0..=5.0)
                                                            .speed(0.05)
                                                            .suffix("s"),
                                                    )
                                                    .changed();
                                            });
                                        }

                                        section_heading(ui, "OUTRO ANIMATION");
                                        let outro_sb =
                                            st.title.storyboards.iter().position(|sb| {
                                                sb.kind.eq_ignore_ascii_case("outro")
                                            });
                                        let out_sb_idx = outro_sb.unwrap_or_else(|| {
                                            st.title.storyboards.push(JsonStoryboard {
                                                kind: "outro".into(),
                                                animations: Vec::new(),
                                            });
                                            st.title.storyboards.len() - 1
                                        });
                                        let out_anim_pos = st.title.storyboards[out_sb_idx]
                                            .animations
                                            .iter()
                                            .position(|a| a.target == node_name);
                                        let mut out_effect = out_anim_pos
                                            .map(|i| {
                                                st.title.storyboards[out_sb_idx].animations[i]
                                                    .effect
                                                    .clone()
                                            })
                                            .unwrap_or_else(|| "none".into());
                                        egui::ComboBox::from_id_salt("te-outro-fx-v2")
                                            .width(180.0)
                                            .selected_text(&out_effect)
                                            .show_ui(ui, |ui| {
                                                for fx in ["none", "fade", "slide", "wipe", "zoom"]
                                                {
                                                    if ui
                                                        .selectable_value(
                                                            &mut out_effect,
                                                            fx.into(),
                                                            fx,
                                                        )
                                                        .changed()
                                                    {
                                                        dirty = true;
                                                    }
                                                }
                                            });
                                        if out_effect == "none" {
                                            if let Some(i) = out_anim_pos {
                                                st.title.storyboards[out_sb_idx]
                                                    .animations
                                                    .remove(i);
                                                dirty = true;
                                            }
                                        } else {
                                            let anim = if let Some(i) = out_anim_pos {
                                                &mut st.title.storyboards[out_sb_idx].animations[i]
                                            } else {
                                                st.title.storyboards[out_sb_idx].animations.push(
                                                    JsonAnim {
                                                        target: node_name,
                                                        effect: out_effect.clone(),
                                                        direction: "left".into(),
                                                        delay: 0.0,
                                                        duration: 0.35,
                                                        easing: "easeIn".into(),
                                                        from_center: false,
                                                        reverse: false,
                                                    },
                                                );
                                                st.title.storyboards[out_sb_idx]
                                                    .animations
                                                    .last_mut()
                                                    .unwrap()
                                            };
                                            anim.effect = out_effect;
                                            ui.add_space(6.0);
                                            ui.horizontal(|ui| {
                                                ui.spacing_mut().item_spacing.x = 8.0;
                                                ui.label("Duration");
                                                dirty |= ui
                                                    .add_sized(
                                                        [54.0, 22.0],
                                                        egui::DragValue::new(&mut anim.duration)
                                                            .range(0.05..=5.0)
                                                            .speed(0.05)
                                                            .suffix("s"),
                                                    )
                                                    .changed();
                                                ui.add_space(6.0);
                                                ui.label("Delay");
                                                dirty |= ui
                                                    .add_sized(
                                                        [54.0, 22.0],
                                                        egui::DragValue::new(&mut anim.delay)
                                                            .range(0.0..=5.0)
                                                            .speed(0.05)
                                                            .suffix("s"),
                                                    )
                                                    .changed();
                                            });
                                        }

                                        if dirty {
                                            st.dirty_doc = true;
                                        }
                                    });
                            });
                        });
                });

                // --- 3. Footer Status Bar ---
                ui_kit::divider(ui);
                egui::Frame::new()
                    .inner_margin(egui::Margin::symmetric(12, 7))
                    .show(ui, |ui| {
                        ui.set_width(win_w - 24.0);
                        ui.horizontal(|ui| {
                            let msg = if st.status.is_empty() {
                                format!("Folder: {}", user_titles_dir().display())
                            } else {
                                st.status.clone()
                            };
                            ui.label(RichText::new(msg).size(11.0).color(Color32::from_gray(165)));
                        });
                    });
            });
        });

    if save_clicked || add_to_switcher {
        let path = st.current_path();
        match save_json_title(&st.title, &path) {
            Ok(()) => {
                let path_str = path.to_string_lossy().into_owned();
                st.status = format!("Saved: {}", path.display());
                if add_to_switcher {
                    if let Ok(doc) = compile_json_title(&st.title) {
                        let doc_arc = Arc::new(doc);
                        let fields = doc_arc.fields.clone();
                        let display_name = path
                            .file_stem()
                            .and_then(|s| s.to_str())
                            .unwrap_or("Title")
                            .to_owned();
                        if let Some(target_id) = st.target_input_id {
                            if let Some(inp) = s.input_mut(target_id) {
                                inp.title = display_name;
                                inp.kind = Kind::GtTitle {
                                    path: path_str,
                                    texts: fields,
                                    document: Some(doc_arc),
                                };
                                inp.status.clear();
                                s.notice("Title updated in Switcher");
                            }
                        } else {
                            let new_input = Input::new(
                                0,
                                &display_name,
                                Kind::GtTitle {
                                    path: path_str,
                                    texts: fields,
                                    document: Some(doc_arc),
                                },
                            );
                            let nid = s.add(new_input);
                            st.target_input_id = Some(nid);
                            s.notice("Title added to Switcher");
                        }
                    }
                } else {
                    s.notice(&format!("Title saved: {}", path.display()));
                }
            }
            Err(err) => {
                st.status = err;
            }
        }
    }

    st.open = open;
    ctx.data_mut(|d| d.insert_temp(id, st));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_lower_third_saves_and_reloads() {
        let title = default_lower_third();
        let path =
            std::env::temp_dir().join(format!("livemix-title-editor-{}.json", std::process::id()));
        save_json_title(&title, &path).unwrap();
        let reloaded = load_json_title_raw(&path).unwrap();
        let doc = compile_json_title(&reloaded).unwrap();
        assert_eq!(reloaded.nodes.len(), title.nodes.len());
        assert!(doc.fields.contains_key("Title"));
        assert!(doc.fields.contains_key("Subtitle"));
        let _ = std::fs::remove_file(&path);
    }
}
