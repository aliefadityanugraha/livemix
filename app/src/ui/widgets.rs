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

/// Elevated container frame styled from `ThemeTokens`.
#[allow(dead_code)]
pub(crate) fn panel_frame(tokens: &super::theme::ThemeTokens) -> egui::Frame {
    egui::Frame::new()
        .fill(tokens.panel_bg)
        .stroke(Stroke::new(1.0_f32, tokens.border_subtle))
        .corner_radius(tokens.corner_panel)
        .shadow(tokens.shadow_panel)
        .inner_margin(egui::Margin::symmetric(10, 8))
}

/// Card frame with animated `PVW` / `PGM` semantic tally border (no layout-reflow jitter).
#[allow(dead_code)]
pub(crate) fn tally_card_frame(
    ui: &egui::Ui,
    id: egui::Id,
    tokens: &super::theme::ThemeTokens,
    is_pvw: bool,
    is_pgm: bool,
    hovered: bool,
) -> egui::Frame {
    let pgm_t = ui.ctx().animate_bool(id.with("pgm"), is_pgm);
    let pvw_t = ui.ctx().animate_bool(id.with("pvw"), is_pvw);
    let border = if pgm_t > 0.01 {
        lerp_color(tokens.border_subtle, tokens.tally_pgm, pgm_t)
    } else if pvw_t > 0.01 {
        lerp_color(tokens.border_subtle, tokens.tally_pvw, pvw_t)
    } else if hovered {
        tokens.border_focus
    } else {
        tokens.border_subtle
    };
    let fill = if hovered {
        tokens.card_hover
    } else {
        tokens.card_bg
    };
    egui::Frame::new()
        .fill(fill)
        .stroke(Stroke::new(
            if is_pgm || is_pvw { 1.6_f32 } else { 1.0_f32 },
            border,
        ))
        .corner_radius(tokens.corner_card)
        .inner_margin(egui::Margin::same(6))
}

/// Compact pill button with subtle active/hover colors from `ThemeTokens`.
pub(crate) fn pill_button(
    ui: &mut egui::Ui,
    tokens: &super::theme::ThemeTokens,
    label: &str,
    active: bool,
) -> egui::Response {
    let fill = if active {
        tokens.accent
    } else {
        tokens.card_bg
    };
    let fg = if active {
        Color32::from_rgb(0x0b, 0x11, 0x17)
    } else {
        tokens.text
    };
    ui.add(
        egui::Button::new(RichText::new(tr(ui, label)).strong().size(11.5).color(fg))
            .fill(fill)
            .stroke(Stroke::new(
                1.0_f32,
                if active {
                    tokens.accent
                } else {
                    tokens.border_subtle
                },
            ))
            .corner_radius(tokens.corner_pill)
            .min_size(Vec2::new(64.0, 24.0)),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Live status dot that softly pulses only when `pulsing == true` and `motion != LowPower`.
#[allow(dead_code)]
pub(crate) fn status_dot(
    ui: &mut egui::Ui,
    color: Color32,
    pulsing: bool,
    motion: super::theme::MotionLevel,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(10.0), egui::Sense::hover());
    let alpha = if pulsing && motion.allows_pulse() {
        ui.ctx().request_repaint_after_secs(0.08);
        let phase = ui.input(|i| i.time) as f32 * 4.5;
        0.55 + 0.45 * (phase.sin() * 0.5 + 0.5)
    } else {
        1.0
    };
    let c = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (alpha * 255.0) as u8);
    if pulsing && motion.allows_pulse() {
        ui.painter().circle_filled(
            rect.center(),
            5.0,
            Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), (alpha * 70.0) as u8),
        );
    }
    ui.painter().circle_filled(rect.center(), 3.6, c);
}

/// Crisp segmented peak/clip bar helper for Audio Mixer views.
#[allow(dead_code)]
pub(crate) fn audio_meter_bar(
    painter: &egui::Painter,
    rect: egui::Rect,
    level: f32,
    tokens: &super::theme::ThemeTokens,
) {
    painter.rect_filled(rect, 2.0, tokens.extreme_bg);
    let clamped = level.clamp(0.0, 1.0);
    if clamped <= 0.002 {
        return;
    }
    let fill_w = rect.width() * clamped;
    let color = if clamped >= 0.92 {
        tokens.meter_clip
    } else if clamped >= 0.72 {
        tokens.meter_warn
    } else {
        tokens.meter_ok
    };
    painter.rect_filled(
        egui::Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height())),
        2.0,
        color,
    );
}

#[allow(dead_code)]
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        (a.a() as f32 + (b.a() as f32 - a.a() as f32) * t) as u8,
    )
}
