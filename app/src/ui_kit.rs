//! Shared Settings-style UI components for consistent dialogs, sidebars, footers and buttons.

use eframe::egui::{self, Color32, RichText, Sense, Vec2};

pub const SIDEBAR_BG: Color32 = Color32::from_rgb(0x14, 0x17, 0x1d);
pub const ACCENT_BLUE: Color32 = Color32::from_rgb(0x2d, 0x5c, 0xa8);
pub const NAV_ACTIVE_BG: Color32 = Color32::from_rgb(0x31, 0x5d, 0x99);
pub const SECTION_BLUE: Color32 = Color32::from_rgb(0x4c, 0x82, 0xe8);
pub const DANGER_RED: Color32 = Color32::from_rgb(0xdc, 0x26, 0x26);
pub const DIVIDER_COLOR: Color32 = Color32::from_rgba_premultiplied(28, 28, 28, 28);

/// Full-width 1 px horizontal hairline divider.
pub fn divider(ui: &mut egui::Ui) {
    let w = ui.available_width().max(120.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().rect_filled(r, 0.0, DIVIDER_COLOR);
}

/// Footer hairline divider with balanced top and bottom spacing.
pub fn footer_divider(ui: &mut egui::Ui) {
    ui.add_space(6.0);
    divider(ui);
    ui.add_space(8.0);
}

/// Standard primary dialog action button (OK / Save / Done / Close).
pub fn primary_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(crate::tr(ui, label))
                .size(12.0)
                .strong()
                .color(Color32::WHITE),
        )
        .fill(ACCENT_BLUE)
        .min_size(Vec2::new(82.0, 26.0))
        .corner_radius(3.0),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Standard secondary dialog action button (Cancel / No / Toggle).
pub fn secondary_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(crate::tr(ui, label)).size(12.0))
            .min_size(Vec2::new(82.0, 26.0))
            .corner_radius(3.0),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Standard destructive dialog action button (Close Anyway / Delete).
pub fn danger_btn(ui: &mut egui::Ui, label: &str) -> egui::Response {
    ui.add(
        egui::Button::new(
            RichText::new(crate::tr(ui, label))
                .size(12.0)
                .strong()
                .color(Color32::WHITE),
        )
        .fill(DANGER_RED)
        .min_size(Vec2::new(82.0, 26.0))
        .corner_radius(3.0),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Right-aligned footer action bar safely wrapped in `ui.horizontal` so it never expands vertically.
pub fn footer_bar(ui: &mut egui::Ui, min_width: f32, add_buttons: impl FnOnce(&mut egui::Ui)) {
    footer_divider(ui);
    let foot_w = ui.available_width().max(min_width);
    ui.horizontal(|ui| {
        ui.set_width(foot_w);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            add_buttons(ui);
        });
    });
    ui.add_space(2.0);
}

/// Clean blue accent section header bar.
pub fn section_bar(ui: &mut egui::Ui, label: &str) {
    let text = crate::tr(ui, label);
    let desired = Vec2::new(190.0_f32.min(ui.available_width().max(120.0)), 26.0);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
    ui.painter().rect_filled(rect, 2.0, SECTION_BLUE);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(12.5),
        Color32::WHITE,
    );
}

/// Compact dark square number badge (`1`, `2`, `3`, ...).
pub fn number_badge(ui: &mut egui::Ui, number: usize) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(24.0), Sense::hover());
    ui.painter()
        .rect_filled(rect, 2.0, Color32::from_rgb(0x0b, 0x0d, 0x10));
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        number.to_string(),
        egui::FontId::proportional(12.0),
        Color32::WHITE,
    );
}

/// Compact `On` / `Off` toggle pill button.
pub fn state_pill(
    ui: &mut egui::Ui,
    on: bool,
    label_on: &str,
    label_off: &str,
) -> egui::Response {
    let text = if on { label_on } else { label_off };
    let fill = if on {
        Color32::from_rgb(0x25, 0x63, 0xeb)
    } else {
        ui.visuals().widgets.inactive.weak_bg_fill
    };
    let text_color = if on {
        Color32::WHITE
    } else {
        ui.visuals().text_color()
    };
    ui.add(
        egui::Button::new(RichText::new(text).size(11.5).strong().color(text_color))
            .fill(fill)
            .min_size(Vec2::new(40.0, 24.0))
            .corner_radius(2.0),
    )
    .on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Draws the dark left navigation sidebar inside a `horizontal_top` studio dialog split.
pub fn sidebar_pane(
    ui: &mut egui::Ui,
    nav_width: f32,
    body_h: f32,
    add_nav: impl FnOnce(&mut egui::Ui, f32),
) {
    egui::Frame::new()
        .fill(SIDEBAR_BG)
        .corner_radius(3.0)
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(nav_width);
            ui.set_max_width(nav_width);
            ui.set_height(body_h);
            ui.vertical(|ui| {
                ui.add_space(4.0);
                add_nav(ui, (body_h - 6.0).max(120.0));
            });
        });
}

/// 1 px vertical hairline divider separating sidebar and content panes.
pub fn vertical_divider(ui: &mut egui::Ui, height: f32) {
    let (div_r, _) = ui.allocate_exact_size(Vec2::new(1.0, height), Sense::hover());
    ui.painter().rect_filled(div_r, 0.0, DIVIDER_COLOR);
}

/// Draws the padded right-hand vertical content pane inside a `horizontal_top` studio dialog split.
pub fn content_pane(
    ui: &mut egui::Ui,
    win_w: f32,
    nav_width: f32,
    body_h: f32,
    add_content: impl FnOnce(&mut egui::Ui, f32, f32),
) {
    let right_w = (win_w - nav_width - 1.0).max(320.0);
    let inner_scroll_w = (right_w - 32.0).max(220.0);
    let inner_scroll_h = (body_h - 24.0).max(160.0);
    egui::Frame::new()
        .inner_margin(egui::Margin::symmetric(16, 12))
        .show(ui, |ui| {
            ui.set_width(inner_scroll_w);
            ui.set_max_width(inner_scroll_w);
            ui.set_height(inner_scroll_h);
            ui.vertical(|ui| {
                ui.set_width(inner_scroll_w);
                ui.spacing_mut().item_spacing = Vec2::splat(7.0);
                add_content(ui, inner_scroll_w, inner_scroll_h);
            });
        });
}
