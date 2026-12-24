//! Shared toggle, button, icon and toast widgets.

use super::*;

pub(crate) fn setting_toggle(
    ui: &mut egui::Ui,
    value: &mut bool,
    label: impl Into<egui::WidgetText>,
) -> egui::Response {
    let label = label.into();
    let translation = tr(ui, label.text());
    let label = if translation == label.text() {
        label
    } else {
        translation.to_owned().into()
    };
    let mut response = ui
        .horizontal(|ui| {
            let (rect, response) =
                ui.allocate_exact_size(Vec2::new(32.0, 18.0), egui::Sense::click());
            let text = ui.add(egui::Label::new(label.clone()).sense(egui::Sense::click()));
            (rect, response.union(text))
        })
        .inner;
    if response.1.clicked() {
        *value = !*value;
        response.1.mark_changed();
    }
    response.1.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::WidgetType::Checkbox,
            ui.is_enabled(),
            *value,
            label.text(),
        )
    });
    let track = response.0;
    let style = ui.style().interact(&response.1);
    let color = if *value {
        ui.visuals().selection.bg_fill
    } else {
        style.bg_fill
    };
    ui.painter()
        .rect(track, 9.0, color, style.bg_stroke, egui::StrokeKind::Inside);
    let progress = ui.ctx().animate_bool(response.1.id, *value);
    let x = egui::lerp(track.left() + 9.0..=track.right() - 9.0, progress);
    ui.painter()
        .circle_filled(egui::pos2(x, track.center().y), 5.0, style.fg_stroke.color);
    response.1
}


pub(super) fn alert_toast(ctx: &egui::Context, s: &mut Switcher) {
    if !s.has_alert() {
        return;
    }
    let vis = ctx.style().visuals.clone();
    let accent = ACTIVE_RED;
    let msg = s.notice.clone();
    let mut dismiss = false;
    egui::Area::new(egui::Id::new("livemix-alert-toast"))
        .order(egui::Order::Foreground)
        .anchor(egui::Align2::RIGHT_TOP, Vec2::new(-14.0, 38.0))
        .show(ctx, |ui| {
            let max_w = (ctx.screen_rect().width() - 32.0).clamp(260.0, 420.0);
            egui::Frame::new()
                .fill(vis.window_fill)
                .stroke(Stroke::new(1.5_f32, accent))
                .corner_radius(vis.widgets.inactive.corner_radius)
                .shadow(vis.popup_shadow)
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.set_max_width(max_w);
                    ui.horizontal_top(|ui| {
                        ui.label(
                            RichText::new("⚠")
                                .strong()
                                .size(16.0)
                                .color(Color32::from_rgb(0xf8, 0x71, 0x71)),
                        );
                        ui.vertical(|ui| {
                            ui.set_max_width((max_w - 64.0).max(160.0));
                            ui.label(
                                RichText::new(tr(ui, "Action Needed"))
                                    .strong()
                                    .size(12.0)
                                    .color(Color32::from_rgb(0xf8, 0x71, 0x71)),
                            );
                            ui.add(
                                egui::Label::new(
                                    RichText::new(&msg).size(12.0).color(vis.text_color()),
                                )
                                .wrap(),
                            );
                        });
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("×")
                                        .strong()
                                        .size(14.0)
                                        .color(vis.weak_text_color()),
                                )
                                .fill(Color32::TRANSPARENT)
                                .stroke(Stroke::NONE)
                                .min_size(Vec2::splat(22.0)),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .on_hover_text(tr(ui, "Dismiss"))
                            .clicked()
                        {
                            dismiss = true;
                        }
                    });
                });
        });
    if dismiss {
        s.dismiss_notice();
    }
}

pub(crate) fn gear_btn(ui: &mut egui::Ui, open: bool, tip: &str) -> egui::Response {
    let tip = tr(ui, tip);
    let (r, resp) = ui.allocate_exact_size(Vec2::new(38.0, 30.0), Sense::click());
    let cr = ui.style().visuals.widgets.inactive.corner_radius;
    let p = ui.painter();
    let fill = if open {
        HOVER
    } else if resp.hovered() {
        BTN
    } else {
        BTN_DARK
    };
    p.rect_filled(r, cr, fill);
    if resp.hovered() {
        p.rect_stroke(
            r,
            cr,
            Stroke::new(1.0_f32, Color32::from_white_alpha(80)),
            egui::StrokeKind::Inside,
        );
    }
    gear_icon(p, r.center(), 8.0, Color32::WHITE, fill);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(tip)
}

/// A cog wheel: eight teeth round a ring with a hole.
pub(crate) fn gear_icon(p: &egui::Painter, c: egui::Pos2, radius: f32, col: Color32, bg: Color32) {
    for k in 0..8 {
        let a = k as f32 * std::f32::consts::TAU / 8.0;
        let dir = Vec2::new(a.cos(), a.sin());
        let side = Vec2::new(-dir.y, dir.x) * radius * 0.28;
        let (inner, outer) = (c + dir * radius * 0.6, c + dir * radius * 1.12);
        p.add(egui::Shape::convex_polygon(
            vec![
                inner - side,
                outer - side * 0.8,
                outer + side * 0.8,
                inner + side,
            ],
            col,
            Stroke::NONE,
        ));
    }
    p.circle_filled(c, radius * 0.82, col);
    p.circle_filled(c, radius * 0.36, bg);
}

pub(crate) fn big_btn(
    ui: &mut egui::Ui,
    text: &str,
    active: bool,
    active_col: Option<Color32>,
) -> egui::Response {
    let text = tr(ui, text);
    let fill = if active {
        active_col.unwrap_or(HOVER)
    } else {
        BTN_DARK
    };
    let cr = ui.style().visuals.widgets.inactive.corner_radius;
    let b = egui::Button::new(
        RichText::new(text)
            .strong()
            .size(13.0)
            .color(Color32::WHITE),
    )
    .fill(fill)
    .stroke(Stroke::NONE)
    .corner_radius(cr)
    .min_size(Vec2::new(116.0, 30.0));
    ui.add(b).on_hover_cursor(egui::CursorIcon::PointingHand)
}
