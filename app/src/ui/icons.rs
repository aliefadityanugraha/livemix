//! Crisp vector icons painted with `egui::Painter` (DPI-independent, zero missing glyphs,
//! zero emoji/font bloat) plus compact icon-label button helpers for bars & dialogs.
use eframe::egui::{self, pos2, vec2, Color32, Painter, Rect, RichText, Sense, Stroke, Vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Icon {
    Plus,
    FileNew,
    Folder,
    Save,
    History,
    Undo,
    Redo,
    Maximize,
    Caption,
    Clock,
    Title,
    Palette,
    Gear,
    Help,
    Record,
    External,
    Stream,
    MultiCam,
    Playlist,
    Layers,
    Sliders,
    Replay,
    Camera,
}

/// Paints a minimal 1-color vector icon centered inside `rect`.
pub(crate) fn paint(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height()) * 0.42;
    let st = Stroke::new(1.35_f32, color);
    match icon {
        Icon::Plus => {
            p.line_segment([pos2(c.x - s, c.y), pos2(c.x + s, c.y)], st);
            p.line_segment([pos2(c.x, c.y - s), pos2(c.x, c.y + s)], st);
        }
        Icon::FileNew => {
            let r = Rect::from_center_size(c, vec2(s * 1.45, s * 1.8));
            p.rect_stroke(r, 1.5, st, egui::StrokeKind::Inside);
            p.line_segment(
                [
                    pos2(r.right() - s * 0.45, r.top()),
                    pos2(r.right(), r.top() + s * 0.45),
                ],
                st,
            );
        }
        Icon::Folder => {
            let body = Rect::from_center_size(c + vec2(0.0, s * 0.12), vec2(s * 1.9, s * 1.35));
            p.rect_stroke(body, 1.5, st, egui::StrokeKind::Inside);
            p.line_segment(
                [
                    pos2(body.left() + 1.0, body.top() - s * 0.25),
                    pos2(body.left() + s * 0.85, body.top() - s * 0.25),
                ],
                st,
            );
        }
        Icon::Save => {
            let r = Rect::from_center_size(c, vec2(s * 1.7, s * 1.7));
            p.rect_stroke(r, 1.5, st, egui::StrokeKind::Inside);
            let slot =
                Rect::from_center_size(pos2(c.x, r.top() + s * 0.45), vec2(s * 0.9, s * 0.5));
            p.rect_stroke(
                slot,
                1.0,
                Stroke::new(1.0_f32, color),
                egui::StrokeKind::Inside,
            );
        }
        Icon::History => {
            p.circle_stroke(c, s * 0.85, st);
            p.line_segment([c, pos2(c.x, c.y - s * 0.5)], st);
            p.line_segment([c, pos2(c.x + s * 0.45, c.y + s * 0.2)], st);
        }
        Icon::Undo => {
            p.line_segment([pos2(c.x - s * 0.75, c.y), pos2(c.x + s * 0.65, c.y)], st);
            p.line_segment(
                [
                    pos2(c.x - s * 0.75, c.y),
                    pos2(c.x - s * 0.2, c.y - s * 0.55),
                ],
                st,
            );
            p.line_segment(
                [
                    pos2(c.x - s * 0.75, c.y),
                    pos2(c.x - s * 0.2, c.y + s * 0.55),
                ],
                st,
            );
        }
        Icon::Redo => {
            p.line_segment([pos2(c.x + s * 0.75, c.y), pos2(c.x - s * 0.65, c.y)], st);
            p.line_segment(
                [
                    pos2(c.x + s * 0.75, c.y),
                    pos2(c.x + s * 0.2, c.y - s * 0.55),
                ],
                st,
            );
            p.line_segment(
                [
                    pos2(c.x + s * 0.75, c.y),
                    pos2(c.x + s * 0.2, c.y + s * 0.55),
                ],
                st,
            );
        }
        Icon::Maximize => {
            let r = Rect::from_center_size(c, vec2(s * 1.7, s * 1.35));
            let d = s * 0.48;
            p.line_segment([r.left_top(), r.left_top() + vec2(d, 0.0)], st);
            p.line_segment([r.left_top(), r.left_top() + vec2(0.0, d)], st);
            p.line_segment([r.right_top(), r.right_top() + vec2(-d, 0.0)], st);
            p.line_segment([r.right_top(), r.right_top() + vec2(0.0, d)], st);
            p.line_segment([r.left_bottom(), r.left_bottom() + vec2(d, 0.0)], st);
            p.line_segment([r.left_bottom(), r.left_bottom() + vec2(0.0, -d)], st);
            p.line_segment([r.right_bottom(), r.right_bottom() + vec2(-d, 0.0)], st);
            p.line_segment([r.right_bottom(), r.right_bottom() + vec2(0.0, -d)], st);
        }
        Icon::Caption => {
            let r = Rect::from_center_size(c, vec2(s * 1.9, s * 1.4));
            p.rect_stroke(r, 2.0, st, egui::StrokeKind::Inside);
            p.line_segment(
                [
                    pos2(r.left() + s * 0.35, c.y - s * 0.18),
                    pos2(r.right() - s * 0.35, c.y - s * 0.18),
                ],
                st,
            );
            p.line_segment(
                [
                    pos2(r.left() + s * 0.35, c.y + s * 0.22),
                    pos2(r.center().x + s * 0.2, c.y + s * 0.22),
                ],
                st,
            );
        }
        Icon::Clock => {
            p.circle_stroke(c, s * 0.85, st);
            p.line_segment([c, pos2(c.x, c.y - s * 0.45)], st);
            p.line_segment([c, pos2(c.x + s * 0.4, c.y)], st);
        }
        Icon::Title => {
            p.line_segment(
                [
                    pos2(c.x - s * 0.7, c.y - s * 0.65),
                    pos2(c.x + s * 0.7, c.y - s * 0.65),
                ],
                st,
            );
            p.line_segment([pos2(c.x, c.y - s * 0.65), pos2(c.x, c.y + s * 0.75)], st);
        }
        Icon::Palette => {
            p.circle_stroke(c, s * 0.85, st);
            p.circle_filled(c + vec2(-s * 0.3, -s * 0.25), 1.4, color);
            p.circle_filled(c + vec2(s * 0.3, -s * 0.25), 1.4, color);
            p.circle_filled(c + vec2(0.0, s * 0.3), 1.4, color);
        }
        Icon::Gear => {
            let hole = s * 0.34;
            let body = s * 0.62;
            p.circle_stroke(c, (body + hole) * 0.5, Stroke::new(s * 0.30, color));
            for i in 0..8 {
                let ang = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dir = vec2(ang.cos(), ang.sin());
                p.line_segment(
                    [c + dir * (body * 0.9), c + dir * (s * 0.95)],
                    Stroke::new((s * 0.30).max(1.6), color),
                );
            }
        }
        Icon::Help => {
            p.circle_stroke(c, s * 0.85, st);
            p.text(
                c + vec2(0.0, 0.5),
                egui::Align2::CENTER_CENTER,
                "?",
                egui::FontId::proportional(s * 1.45),
                color,
            );
        }
        Icon::Record => {
            p.circle_stroke(c, s * 0.85, st);
            p.circle_filled(c, s * 0.45, color);
        }
        Icon::External => {
            let r = Rect::from_center_size(c + vec2(0.0, -s * 0.1), vec2(s * 1.8, s * 1.3));
            p.rect_stroke(r, 1.5, st, egui::StrokeKind::Inside);
            p.line_segment(
                [
                    pos2(c.x - s * 0.45, r.bottom() + s * 0.35),
                    pos2(c.x + s * 0.45, r.bottom() + s * 0.35),
                ],
                st,
            );
        }
        Icon::Stream => {
            p.circle_filled(c, s * 0.28, color);
            for r in [s * 0.58, s * 0.9] {
                let left_a = pos2(c.x - r * 0.7, c.y - r * 0.55);
                let left_b = pos2(c.x - r * 0.7, c.y + r * 0.55);
                let right_a = pos2(c.x + r * 0.7, c.y - r * 0.55);
                let right_b = pos2(c.x + r * 0.7, c.y + r * 0.55);
                p.line_segment([left_a, pos2(c.x - r * 0.95, c.y)], st);
                p.line_segment([pos2(c.x - r * 0.95, c.y), left_b], st);
                p.line_segment([right_a, pos2(c.x + r * 0.95, c.y)], st);
                p.line_segment([pos2(c.x + r * 0.95, c.y), right_b], st);
            }
        }
        Icon::MultiCam => {
            let gap = s * 0.25;
            let sz = s * 0.72;
            for dx in [-1.0_f32, 1.0_f32] {
                for dy in [-1.0_f32, 1.0_f32] {
                    let r = Rect::from_center_size(
                        c + vec2(dx * (sz * 0.5 + gap * 0.4), dy * (sz * 0.5 + gap * 0.4)),
                        vec2(sz, sz),
                    );
                    p.rect_stroke(
                        r,
                        1.0,
                        Stroke::new(1.1_f32, color),
                        egui::StrokeKind::Inside,
                    );
                }
            }
        }
        Icon::Playlist => {
            for dy in [-s * 0.5, 0.0, s * 0.5] {
                p.circle_filled(pos2(c.x - s * 0.65, c.y + dy), 1.3, color);
                p.line_segment(
                    [
                        pos2(c.x - s * 0.25, c.y + dy),
                        pos2(c.x + s * 0.8, c.y + dy),
                    ],
                    st,
                );
            }
        }
        Icon::Layers => {
            let y1 = c.y - s * 0.45;
            let y2 = c.y;
            let y3 = c.y + s * 0.45;
            p.line_segment([pos2(c.x - s * 0.8, y1), pos2(c.x + s * 0.8, y1)], st);
            p.line_segment([pos2(c.x - s * 0.8, y2), pos2(c.x + s * 0.8, y2)], st);
            p.line_segment([pos2(c.x - s * 0.8, y3), pos2(c.x + s * 0.8, y3)], st);
        }
        Icon::Sliders => {
            for (dx, ky) in [(-s * 0.55, -0.25), (0.0, 0.3), (s * 0.55, -0.1)] {
                p.line_segment(
                    [
                        pos2(c.x + dx, c.y - s * 0.75),
                        pos2(c.x + dx, c.y + s * 0.75),
                    ],
                    st,
                );
                p.circle_filled(pos2(c.x + dx, c.y + s * ky), 2.1, color);
            }
        }
        Icon::Replay => {
            p.circle_stroke(c, s * 0.75, st);
            p.line_segment(
                [
                    pos2(c.x - s * 0.75, c.y - s * 0.1),
                    pos2(c.x - s * 0.35, c.y - s * 0.55),
                ],
                st,
            );
            p.line_segment(
                [
                    pos2(c.x - s * 0.75, c.y - s * 0.1),
                    pos2(c.x - s * 0.25, c.y + s * 0.15),
                ],
                st,
            );
        }
        Icon::Camera => {
            let r = Rect::from_center_size(c + vec2(0.0, s * 0.1), vec2(s * 1.9, s * 1.35));
            p.rect_stroke(r, 1.5, st, egui::StrokeKind::Inside);
            p.circle_stroke(r.center(), s * 0.38, st);
            p.line_segment(
                [
                    pos2(c.x - s * 0.35, r.top() - s * 0.22),
                    pos2(c.x + s * 0.35, r.top() - s * 0.22),
                ],
                st,
            );
        }
    }
}

/// Compact top-bar button with a crisp painted vector icon before the label.
pub(crate) fn bar_icon_btn(
    ui: &mut egui::Ui,
    icon: Icon,
    label: &str,
    active: bool,
) -> egui::Response {
    let text = crate::tr(ui, label);
    let enabled = ui.is_enabled();
    let font = egui::FontId::proportional(11.5);
    let fg = if !enabled {
        ui.visuals().weak_text_color()
    } else if active {
        Color32::WHITE
    } else {
        ui.visuals().text_color()
    };
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, fg);
    let icon_sz = 12.0;
    let gap = if text.is_empty() { 0.0 } else { 4.5 };
    let pad_x = 7.0;
    let total_w = pad_x * 2.0 + icon_sz + gap + galley.size().x;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, 22.0), Sense::click());
    let resp = if enabled {
        resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        resp
    };
    let cr = ui.visuals().widgets.inactive.corner_radius;
    let bg = if !enabled {
        ui.visuals().widgets.noninteractive.bg_fill
    } else if active {
        ui.visuals().selection.bg_fill
    } else if resp.hovered() {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        ui.visuals().widgets.inactive.bg_fill
    };
    let border = if !enabled {
        ui.visuals().widgets.noninteractive.bg_stroke
    } else if active {
        ui.visuals().selection.stroke
    } else if resp.hovered() {
        ui.visuals().widgets.hovered.bg_stroke
    } else {
        ui.visuals().widgets.inactive.bg_stroke
    };
    ui.painter()
        .rect(rect, cr, bg, border, egui::StrokeKind::Inside);
    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + pad_x + icon_sz * 0.5, rect.center().y),
        Vec2::splat(icon_sz),
    );
    paint(ui.painter(), icon_rect, icon, fg);
    if !text.is_empty() {
        ui.painter().galley(
            pos2(
                icon_rect.right() + gap,
                rect.center().y - galley.size().y * 0.5,
            ),
            galley,
            fg,
        );
    }
    resp
}

/// Bottom-bar action button with a crisp painted vector icon before the label.
pub(crate) fn big_icon_btn(
    ui: &mut egui::Ui,
    icon: Icon,
    text: &str,
    active: bool,
    active_col: Option<Color32>,
) -> egui::Response {
    let label = crate::tr(ui, text);
    let font = egui::FontId::proportional(12.5);
    let fg = Color32::WHITE;
    let galley = ui.painter().layout_no_wrap(label.to_owned(), font, fg);
    let icon_sz = 13.5;
    let gap = 5.5;
    let pad_x = 10.0;
    let total_w = (pad_x * 2.0 + icon_sz + gap + galley.size().x).max(96.0);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, 30.0), Sense::click());
    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
    let fill = if active {
        active_col.unwrap_or(crate::HOVER)
    } else if resp.hovered() {
        ui.visuals().widgets.hovered.bg_fill
    } else {
        crate::BTN_DARK
    };
    let cr = ui.visuals().widgets.inactive.corner_radius;
    ui.painter().rect_filled(rect, cr, fill);
    if resp.hovered() {
        ui.painter().rect_stroke(
            rect,
            cr,
            Stroke::new(1.0_f32, Color32::from_white_alpha(90)),
            egui::StrokeKind::Inside,
        );
    }
    let content_w = icon_sz + gap + galley.size().x;
    let start_x = rect.center().x - content_w * 0.5;
    let icon_rect = Rect::from_center_size(
        pos2(start_x + icon_sz * 0.5, rect.center().y),
        Vec2::splat(icon_sz),
    );
    paint(ui.painter(), icon_rect, icon, fg);
    ui.painter().galley(
        pos2(
            icon_rect.right() + gap,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        fg,
    );
    resp
}

/// Renders a compact label with a vector icon on the left (for menu titles, headers, tabs).
#[allow(dead_code)]
pub(crate) fn icon_label(ui: &mut egui::Ui, icon: Icon, text: &str, color: Color32) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        let (r, _) = ui.allocate_exact_size(Vec2::splat(13.0), Sense::hover());
        paint(ui.painter(), r, icon, color);
        ui.label(RichText::new(text).strong().color(color));
    });
}
