//! Vertical Layout Editor (9:16) dialog.

use super::*;

pub(super) fn vertical_layout_window(ctx: &egui::Context, s: &mut Switcher, changed: &mut bool) {
    let mut open = true;
    let sources: Vec<(u32, String)> = s
        .inputs
        .iter()
        .enumerate()
        .map(|(n, i)| (i.id, format!("{} {}", n + 1, i.title)))
        .collect();
    let t = ctx.input(|i| i.time);

    // Editor-local UI state stored in egui temp data so Switcher stays lean.
    #[derive(Clone, Copy)]
    struct VlUiState {
        selected: usize, // 0 = Main Video, 1 = Overlay 1, 2 = Overlay 2
        safe_zones: bool,
        grid: bool,
        snap_center: bool,
        lock_aspect: bool,
        platform: u8, // 0 = TikTok Live, 1 = IG Reels, 2 = YT Shorts
    }
    impl Default for VlUiState {
        fn default() -> Self {
            Self {
                selected: 0,
                safe_zones: true,
                grid: true,
                snap_center: true,
                lock_aspect: true,
                platform: 0,
            }
        }
    }
    let st_id = egui::Id::new("vl-editor-ui-state");
    let backup_id = egui::Id::new("vl-editor-backup");
    if ctx
        .data(|d| d.get_temp::<VerticalLayout>(backup_id))
        .is_none()
    {
        let initial = s.cfg.vertical_layout.clone();
        ctx.data_mut(|d| d.insert_temp(backup_id, initial));
    }
    let mut st = ctx.data_mut(|d| d.get_temp::<VlUiState>(st_id).unwrap_or_default());
    let mut applied = false;
    let mut cancelled = false;

    fn vl_has_source(input: Option<u32>, sources: &[(u32, String)]) -> bool {
        input.is_some_and(|id| sources.iter().any(|(sid, _)| *sid == id))
    }

    let vis = ctx.style().visuals.clone();
    let panel = vis.panel_fill;
    let card_bg = vis.extreme_bg_color.gamma_multiply(0.85);
    let border = vis.widgets.noninteractive.bg_stroke.color;
    let hover_bg = vis.widgets.hovered.bg_fill;
    let hover_border = vis.widgets.hovered.bg_stroke.color;
    let text_fg = vis.text_color();
    let text_dim = vis.weak_text_color();
    let accent = if s.cfg.theme == InterfaceTheme::Classic {
        HOVER
    } else {
        vis.selection.stroke.color
    };
    let accent_fill = vis.selection.bg_fill;
    let accent_soft = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 36);
    let accent_line = Color32::from_rgba_unmultiplied(accent.r(), accent.g(), accent.b(), 120);
    let btn_cr = vis.widgets.inactive.corner_radius;
    let green = Color32::from_rgb(0x10, 0xb9, 0x81);
    let amber = Color32::from_rgb(0xf5, 0x9e, 0x0b);
    let red = Color32::from_rgb(0xef, 0x44, 0x44);

    let screen = ctx.screen_rect().size();
    let win_w = (screen.x - 48.0).clamp(740.0, 980.0);
    let win_h = (screen.y - 48.0).clamp(480.0, 620.0);

    egui::Window::new(locale::text(ctx, "Vertical Layout Editor (9:16)"))
        .id(egui::Id::new("vertical-layout-editor"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size([win_w, win_h])
        .show(ctx, |ui| {
            let content_w = ui.available_width();
            // 1. TOP INFO & PRESET BAR (matches standard dialog chrome)
            egui::Frame::new()
                .fill(card_bg)
                .stroke(Stroke::new(1.0_f32, border))
                .corner_radius(btn_cr)
                .inner_margin(egui::Margin::symmetric(10, 6))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let (icon_r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                        ui.painter().rect_filled(icon_r, 4.0, accent_soft);
                        ui.painter().rect_stroke(icon_r, 4.0, Stroke::new(1.0_f32, accent), egui::StrokeKind::Inside);
                        ui.painter().rect_stroke(icon_r.shrink2(Vec2::new(6.0, 3.0)), 1.0, Stroke::new(1.2_f32, accent), egui::StrokeKind::Inside);
                        ui.label(RichText::new(tr(ui, "Output Canvas")).strong().size(11.5).color(text_fg));
                        let (cur_w, cur_h) = s.cfg.vertical_layout.dims();
                        egui::ComboBox::from_id_salt("vl-res-preset")
                            .width(104.0)
                            .selected_text(
                                RichText::new(format!("{cur_w} × {cur_h}"))
                                    .monospace()
                                    .size(11.0)
                                    .color(green),
                            )
                            .show_ui(ui, |ui| {
                                for (idx, (vw, vh)) in VERTICAL_SIZES.iter().enumerate() {
                                    if ui
                                        .selectable_value(
                                            &mut s.cfg.vertical_layout.res_preset,
                                            idx as u8,
                                            format!("{vw} × {vh}"),
                                        )
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .changed()
                                    {
                                        *changed = true;
                                    }
                                }
                            });
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let platforms = ["TikTok Live", "IG Reels", "YT Shorts"];
                            egui::ComboBox::from_id_salt("vl-platform-preset")
                                .width(112.0)
                                .selected_text(platforms[usize::from(st.platform).min(2)])
                                .show_ui(ui, |ui| {
                                    for (idx, name) in platforms.iter().enumerate() {
                                        ui.selectable_value(&mut st.platform, idx as u8, *name)
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    }
                                });
                            ui.label(RichText::new(tr(ui, "Preset:")).size(11.0).color(text_dim));
                        });
                    });
                });
            ui.add_space(6.0);

            // MAIN 3-COLUMN WORKSPACE
            let avail_h = ui.available_height().max(260.0);
            let gap = 8.0_f32;
            let left_w = 212.0_f32;
            let right_w = 248.0_f32;
            let center_w = (content_w - left_w - right_w - gap * 2.0).max(220.0);
            ui.allocate_ui_with_layout(Vec2::new(content_w, avail_h), egui::Layout::left_to_right(egui::Align::Min), |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                // 2. LEFT SIDEBAR (Layers / Sources)
                ui.allocate_ui_with_layout(Vec2::new(left_w, avail_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::Frame::new()
                    .fill(card_bg)
                    .stroke(Stroke::new(1.0_f32, border))
                    .corner_radius(btn_cr)
                    .inner_margin(egui::Margin::same(10))
                    .show(ui, |ui| {
                        ui.set_width((left_w - 22.0).max(160.0));
                        ui.set_min_height((avail_h - 22.0).max(200.0));
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr(ui, "LAYERS / SOURCES")).strong().size(11.0).color(text_dim));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add(egui::Button::new(RichText::new("+ Add").strong().size(11.0).color(Color32::WHITE))
                                    .fill(accent_fill)
                                    .stroke(Stroke::new(1.0_f32, accent_line))
                                    .corner_radius(btn_cr)
                                    .min_size(Vec2::new(48.0, 22.0)))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(tr(ui, "Select an overlay slot to configure"))
                                    .clicked()
                                {
                                    if !vl_has_source(s.cfg.vertical_layout.overlays[0].input, &sources) {
                                        st.selected = 1;
                                    } else {
                                        st.selected = 2;
                                    }
                                }
                            });
                        });
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);

                        let vl = &mut s.cfg.vertical_layout;
                        let main_sub = vl.main_input
                            .and_then(|id| sources.iter().find(|(sid, _)| *sid == id).map(|(_, n)| n.as_str()))
                            .unwrap_or("Follow Program");
                        let ov_sub = |idx: usize| -> String {
                            vl.overlays[idx].input
                                .and_then(|id| sources.iter().find(|(sid, _)| *sid == id).map(|(_, n)| n.clone()))
                                .unwrap_or_else(|| "Empty slot".into())
                        };

                        let cards = [
                            (1usize, "Overlay 1", ov_sub(0), green, vl_has_source(vl.overlays[0].input, &sources)),
                            (2usize, "Overlay 2", ov_sub(1), amber, vl_has_source(vl.overlays[1].input, &sources)),
                            (0usize, "Main Video", main_sub.to_string(), accent, true),
                        ];
                        for (idx, title, sub, dot_col, active_slot) in cards {
                            let is_sel = st.selected == idx;
                            let card_id = egui::Id::new(("vl-layer-card", idx));
                            let was_hovered = ui.ctx().data(|d| d.get_temp::<bool>(card_id.with("hov")).unwrap_or(false));
                            let card_fill = if is_sel {
                                accent_fill
                            } else if was_hovered {
                                hover_bg
                            } else {
                                panel
                            };
                            let card_stroke = if is_sel {
                                accent
                            } else if was_hovered {
                                hover_border
                            } else {
                                border
                            };
                            let mut select_clicked = false;
                            let frame_resp = egui::Frame::new()
                                .fill(card_fill)
                                .stroke(Stroke::new(1.0_f32, card_stroke))
                                .corner_radius(btn_cr)
                                .inner_margin(egui::Margin::symmetric(10, 8))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(8.0, 2.0);
                                        let label_w = if idx > 0 { (ui.available_width() - 44.0).max(76.0) } else { ui.available_width() };
                                        let label_resp = ui.allocate_ui_with_layout(
                                            Vec2::new(label_w, 30.0),
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                                                ui.painter().circle_filled(dr.center(), 4.0, if active_slot { dot_col } else { text_dim });
                                                ui.vertical(|ui| {
                                                    ui.spacing_mut().item_spacing.y = 1.0;
                                                    ui.add(egui::Label::new(
                                                        RichText::new(title).strong().size(12.0).color(if active_slot || is_sel { text_fg } else { text_dim })
                                                    ).truncate());
                                                    ui.add(egui::Label::new(
                                                        RichText::new(sub).size(10.0).color(text_dim)
                                                    ).truncate());
                                                });
                                            },
                                        ).response;
                                        let interact = ui.interact(label_resp.rect, card_id, Sense::click())
                                            .on_hover_cursor(egui::CursorIcon::PointingHand);
                                        if interact.clicked() {
                                            select_clicked = true;
                                        }
                                        if idx > 0 {
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                let ov = &mut vl.overlays[idx - 1];
                                                let has_src = active_slot;
                                                let vis = has_src && ov.opacity > 0.0;
                                                let btn_lbl = if !has_src { "–" } else if vis { "On" } else { "Off" };
                                                let btn_col = if vis { green } else { text_dim };
                                                let btn_fill = if vis {
                                                    Color32::from_rgba_unmultiplied(0x10, 0xb9, 0x81, 28)
                                                } else {
                                                    card_bg
                                                };
                                                let btn_stroke = Stroke::new(1.0_f32, if vis { Color32::from_rgba_unmultiplied(0x10, 0xb9, 0x81, 110) } else { border });
                                                let toggle_resp = ui.add_enabled(
                                                    has_src,
                                                    egui::Button::new(RichText::new(btn_lbl).strong().size(10.0).color(btn_col))
                                                        .fill(btn_fill)
                                                        .stroke(btn_stroke)
                                                        .corner_radius(btn_cr)
                                                        .min_size(Vec2::new(34.0, 22.0)),
                                                )
                                                .on_hover_text(tr(ui, if has_src { "Toggle visibility" } else { "Select a Source first" }));
                                                let toggle_resp = if has_src {
                                                    toggle_resp.on_hover_cursor(egui::CursorIcon::PointingHand)
                                                } else {
                                                    toggle_resp
                                                };
                                                if toggle_resp.clicked() {
                                                    ov.opacity = if ov.opacity > 0.0 { 0.0 } else { 1.0 };
                                                    *changed = true;
                                                }
                                            });
                                        }
                                    });
                                }).response;
                            let hovered = ui.rect_contains_pointer(frame_resp.rect);
                            ui.ctx().data_mut(|d| d.insert_temp(card_id.with("hov"), hovered));
                            if select_clicked {
                                st.selected = idx;
                            }
                            ui.add_space(6.0);
                        }
                        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(tr(ui, "Top layer renders in front")).size(10.0).color(text_dim));
                            });
                        });
                    });
                });

                ui.add_space(gap);

                // 3. CENTER CANVAS AREA
                ui.allocate_ui_with_layout(Vec2::new(center_w, avail_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::Frame::new()
                        .fill(card_bg)
                        .stroke(Stroke::new(1.0_f32, border))
                        .corner_radius(btn_cr)
                        .inner_margin(egui::Margin::ZERO)
                        .show(ui, |ui| {
                            ui.set_width((center_w - 2.0).max(200.0));
                            ui.set_min_height((avail_h - 2.0).max(200.0));
                            // Canvas Toolbar
                            egui::Frame::new()
                                .fill(panel)
                                .inner_margin(egui::Margin::symmetric(10, 6))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        let pill = |ui: &mut egui::Ui, label: &str, on: bool, col: Color32| -> bool {
                                            let fill = if on { Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 36) } else { card_bg };
                                            let stroke = Stroke::new(1.0_f32, if on { col } else { border });
                                            let txt = RichText::new(tr(ui, label)).size(11.0).color(if on { col } else { text_dim });
                                            ui.add(egui::Button::new(txt).fill(fill).stroke(stroke).corner_radius(btn_cr))
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                        };
                                        if pill(ui, "Safe Zones", st.safe_zones, red) { st.safe_zones = !st.safe_zones; }
                                        if pill(ui, "Grid", st.grid, accent) { st.grid = !st.grid; }
                                        if pill(ui, "Snap Center", st.snap_center, green) { st.snap_center = !st.snap_center; }
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            egui::Frame::new().fill(card_bg).stroke(Stroke::new(1.0_f32, border)).corner_radius(4.0).inner_margin(egui::Margin::symmetric(6, 2)).show(ui, |ui| {
                                                ui.label(RichText::new("Zoom: Fit").monospace().size(10.0).color(text_fg));
                                            });
                                        });
                                    });
                                });
                            ui.painter().hline(ui.max_rect().x_range(), ui.cursor().min.y, Stroke::new(1.0_f32, border));

                            // Interactive 9:16 Stage
                            let stage_avail = ui.available_size() - Vec2::splat(20.0);
                            let sh = stage_avail.y.clamp(220.0, 460.0).min(stage_avail.x * 16.0 / 9.0);
                            let sw = sh * 9.0 / 16.0;
                            let (outer, _) = ui.allocate_exact_size(ui.available_size(), Sense::hover());
                            let stage = egui::Rect::from_center_size(outer.center(), Vec2::new(sw, sh));

                            crate::desk::draw_vertical_canvas(&ui.painter_at(stage), stage, s, t);
                            let p = ui.painter();
                            p.rect_stroke(stage, 0.0, Stroke::new(1.5_f32, border), egui::StrokeKind::Inside);

                            // Rule-of-Thirds Grid
                            if st.grid {
                                let gc = Color32::from_white_alpha(38);
                                for k in [1.0 / 3.0, 2.0 / 3.0] {
                                    let gx = stage.left() + stage.width() * k;
                                    let gy = stage.top() + stage.height() * k;
                                    p.line_segment([egui::pos2(gx, stage.top()), egui::pos2(gx, stage.bottom())], Stroke::new(1.0_f32, gc));
                                    p.line_segment([egui::pos2(stage.left(), gy), egui::pos2(stage.right(), gy)], Stroke::new(1.0_f32, gc));
                                }
                                let c = stage.center();
                                p.line_segment([c - Vec2::new(8.0, 0.0), c + Vec2::new(8.0, 0.0)], Stroke::new(1.0_f32, Color32::from_white_alpha(90)));
                                p.line_segment([c - Vec2::new(0.0, 8.0), c + Vec2::new(0.0, 8.0)], Stroke::new(1.0_f32, Color32::from_white_alpha(90)));
                            }

                            // Platform Safe Zones (accurate ratios for TikTok Live, IG Reels, YT Shorts)
                            if st.safe_zones {
                                let (top_f, bot_f, right_w_f, right_top_f, plat_txt) = match st.platform {
                                    1 => (0.12_f32, 0.21_f32, 0.16_f32, 0.45_f32, "LIVE • IG Reels"),
                                    2 => (0.10_f32, 0.16_f32, 0.15_f32, 0.48_f32, "LIVE • YT Shorts"),
                                    _ => (0.10_f32, 0.19_f32, 0.18_f32, 0.40_f32, "LIVE • TikTok"),
                                };
                                let red_fill = Color32::from_rgba_unmultiplied(0xef, 0x44, 0x44, 30);
                                let red_line = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xef, 0x44, 0x44, 140));
                                let amber_fill = Color32::from_rgba_unmultiplied(0xf5, 0x9e, 0x0b, 28);
                                let amber_line = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(0xf5, 0x9e, 0x0b, 140));
                                let top_r = egui::Rect::from_min_max(stage.left_top(), egui::pos2(stage.right(), stage.top() + stage.height() * top_f));
                                let bot_r = egui::Rect::from_min_max(egui::pos2(stage.left(), stage.bottom() - stage.height() * bot_f), stage.right_bottom());
                                let right_r = egui::Rect::from_min_max(
                                    egui::pos2(stage.right() - stage.width() * right_w_f, stage.top() + stage.height() * right_top_f),
                                    egui::pos2(stage.right(), stage.bottom() - stage.height() * bot_f),
                                );
                                p.rect_filled(top_r, 0.0, red_fill);
                                p.line_segment([top_r.left_bottom(), top_r.right_bottom()], red_line);
                                p.text(top_r.left_top() + Vec2::new(6.0, 5.0), egui::Align2::LEFT_TOP, plat_txt, egui::FontId::proportional(9.0), Color32::from_white_alpha(200));
                                p.rect_filled(right_r, 0.0, amber_fill);
                                p.line_segment([right_r.left_top(), right_r.left_bottom()], amber_line);
                                p.rect_filled(bot_r, 0.0, red_fill);
                                p.line_segment([bot_r.left_top(), bot_r.right_top()], red_line);
                            }

                            // Direct horizontal crop panning on the canvas when Main Video is selected in Fill (Crop) mode
                            if st.selected == 0 && s.cfg.vertical_layout.fit_mode == 0 && s.cfg.vertical_layout.rotate != 1 && s.cfg.vertical_layout.rotate != 3 {
                                let pan_resp = ui.interact(stage, egui::Id::new("vl-canvas-main-pan"), Sense::drag());
                                let pan_dragged = pan_resp.dragged();
                                let pan_resp = pan_resp
                                    .on_hover_cursor(if pan_dragged { egui::CursorIcon::Grabbing } else { egui::CursorIcon::Grab })
                                    .on_hover_text(tr(ui, "Drag left or right to pan horizontal crop"));
                                if pan_resp.dragged() {
                                    let d = pan_resp.drag_delta();
                                    let delta_pct = -(d.x / stage.width().max(1.0)) * 120.0;
                                    let next = (f32::from(s.cfg.vertical_layout.crop_x) + delta_pct).round().clamp(-100.0, 100.0) as i8;
                                    if next != s.cfg.vertical_layout.crop_x {
                                        s.cfg.vertical_layout.crop_x = next;
                                        *changed = true;
                                    }
                                }
                            }

                            // Interactive Overlay Handles + Drag/Resize on Canvas
                            let mut snap_x = false;
                            let mut snap_y = false;
                            let (vl_w_u, vl_h_u) = s.cfg.vertical_layout.dims();
                            let vl_w = vl_w_u as f32;
                            let vl_h = vl_h_u as f32;
                            for idx in 0..2 {
                                let ov = &mut s.cfg.vertical_layout.overlays[idx];
                                if !vl_has_source(ov.input, &sources) || ov.opacity <= 0.0 {
                                    continue;
                                }
                                let r = egui::Rect::from_min_size(
                                    stage.min + Vec2::new(ov.x * stage.width(), ov.y * stage.height()),
                                    Vec2::new(ov.w * stage.width(), ov.h * stage.height()),
                                );
                                let is_sel = st.selected == idx + 1;
                                let drag_resp = ui.interact(r, egui::Id::new(("vl-canvas-ov", idx)), Sense::click_and_drag());
                                let hover_ov = drag_resp.hovered();
                                let dragged_ov = drag_resp.dragged();
                                let stroke_w = if is_sel { 2.0_f32 } else if hover_ov { 1.5_f32 } else { 1.0_f32 };
                                let stroke_c = if is_sel { accent } else if hover_ov { Color32::from_white_alpha(200) } else { Color32::from_white_alpha(110) };
                                p.rect_stroke(r, 0.0, Stroke::new(stroke_w, stroke_c), egui::StrokeKind::Inside);
                                let drag_resp = drag_resp.on_hover_cursor(if dragged_ov {
                                    egui::CursorIcon::Grabbing
                                } else {
                                    egui::CursorIcon::Grab
                                });
                                if drag_resp.clicked() || drag_resp.drag_started() {
                                    st.selected = idx + 1;
                                }
                                if drag_resp.dragged() {
                                    let d = drag_resp.drag_delta();
                                    ov.x = (ov.x + d.x / stage.width()).clamp(0.0, (1.0 - ov.w).max(0.0));
                                    ov.y = (ov.y + d.y / stage.height()).clamp(0.0, (1.0 - ov.h).max(0.0));
                                    if st.snap_center {
                                        if (ov.x + ov.w * 0.5 - 0.5).abs() < 0.025 {
                                            ov.x = (0.5 - ov.w * 0.5).clamp(0.0, 1.0);
                                            snap_x = true;
                                        }
                                        if (ov.y + ov.h * 0.5 - 0.5).abs() < 0.025 {
                                            ov.y = (0.5 - ov.h * 0.5).clamp(0.0, 1.0);
                                            snap_y = true;
                                        }
                                    }
                                    *changed = true;
                                }
                                if is_sel {
                                    let handle = egui::Rect::from_min_size(r.right_bottom() - Vec2::splat(10.0), Vec2::splat(10.0));
                                    let hit = handle.expand(2.0);
                                    p.rect_filled(handle, 1.5, accent);
                                    p.rect_stroke(handle, 1.5, Stroke::new(1.0_f32, Color32::WHITE), egui::StrokeKind::Inside);
                                    let r_resp = ui.interact(hit, egui::Id::new(("vl-canvas-resize", idx)), Sense::drag())
                                        .on_hover_cursor(egui::CursorIcon::ResizeNwSe)
                                        .on_hover_text(tr(ui, "Drag to resize (hold Shift to lock aspect ratio)"));
                                    if r_resp.dragged() {
                                        let d = r_resp.drag_delta();
                                        let lock = st.lock_aspect || ui.input(|i| i.modifiers.shift);
                                        if lock && ov.h > 0.001 {
                                            let aspect_px = (ov.w * vl_w) / (ov.h * vl_h);
                                            let mut new_w = (ov.w + d.x / stage.width()).clamp(0.08, 1.0 - ov.x);
                                            let mut new_h = (new_w * vl_w) / (aspect_px * vl_h);
                                            if ov.y + new_h > 1.0 {
                                                new_h = 1.0 - ov.y;
                                                new_w = (new_h * vl_h * aspect_px) / vl_w;
                                            }
                                            if new_h >= 0.05 && new_w >= 0.08 {
                                                ov.w = new_w.clamp(0.08, 1.0 - ov.x);
                                                ov.h = new_h.clamp(0.05, 1.0 - ov.y);
                                            }
                                        } else {
                                            ov.w = (ov.w + d.x / stage.width()).clamp(0.08, 1.0 - ov.x);
                                            ov.h = (ov.h + d.y / stage.height()).clamp(0.05, 1.0 - ov.y);
                                        }
                                        *changed = true;
                                    }
                                }
                            }
                            if snap_x {
                                p.line_segment([egui::pos2(stage.center().x, stage.top()), egui::pos2(stage.center().x, stage.bottom())], Stroke::new(1.5_f32, green));
                            }
                            if snap_y {
                                p.line_segment([egui::pos2(stage.left(), stage.center().y), egui::pos2(stage.right(), stage.center().y)], Stroke::new(1.5_f32, green));
                            }
                        });
                });

                ui.add_space(gap);

                // 4. RIGHT SIDEBAR (Inspector & Output)
                ui.allocate_ui_with_layout(Vec2::new(right_w, avail_h), egui::Layout::top_down(egui::Align::Min), |ui| {
                egui::Frame::new()
                    .fill(card_bg)
                    .stroke(Stroke::new(1.0_f32, border))
                    .corner_radius(btn_cr)
                    .inner_margin(egui::Margin::same(12))
                    .show(ui, |ui| {
                        ui.set_width((right_w - 26.0).max(190.0));
                        ui.set_min_height((avail_h - 26.0).max(200.0));
                        ui.spacing_mut().item_spacing = Vec2::new(6.0, 5.0);
                        let vl = &mut s.cfg.vertical_layout;
                        let sel_name = match st.selected {
                            1 => "Overlay 1",
                            2 => "Overlay 2",
                            _ => "Main Video",
                        };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(tr(ui, "TRANSFORM")).strong().size(11.0).color(text_dim));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                egui::Frame::new()
                                    .fill(accent_soft)
                                    .stroke(Stroke::new(1.0_f32, accent_line))
                                    .corner_radius(4.0)
                                    .inner_margin(egui::Margin::symmetric(6, 2))
                                    .show(ui, |ui| {
                                        ui.label(RichText::new(sel_name).monospace().size(10.0).color(accent));
                                    });
                            });
                        });
                        ui.add_space(4.0);
                        ui.separator();
                        ui.add_space(4.0);

                        if st.selected == 0 {
                            // Main Video Inspector
                            let main_label = vl.main_input
                                .and_then(|id| sources.iter().find(|(sid, _)| *sid == id).map(|(_, n)| n.clone()))
                                .unwrap_or_else(|| tr(ui, "Follow Program (Output)").into());
                            ui.label(RichText::new(tr(ui, "Source")).size(11.0).color(text_dim));
                            egui::ComboBox::from_id_salt("vl-main-src").width(ui.available_width()).selected_text(main_label).show_ui(ui, |ui| {
                                if ui.selectable_value(&mut vl.main_input, None, tr(ui, "Follow Program (Output)")).on_hover_cursor(egui::CursorIcon::PointingHand).changed() { *changed = true; }
                                ui.separator();
                                for (id, name) in &sources {
                                    if ui.selectable_value(&mut vl.main_input, Some(*id), name).on_hover_cursor(egui::CursorIcon::PointingHand).changed() { *changed = true; }
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(RichText::new(tr(ui, "Framing")).size(11.0).color(text_dim));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                for (val, label) in [(0u8, "Fill (Crop)"), (1u8, "Fit"), (2u8, "Top-Third")] {
                                    let sel = vl.fit_mode == val;
                                    let fill = if sel { accent_fill } else { panel };
                                    let stroke = Stroke::new(1.0_f32, if sel { accent } else { border });
                                    if ui.add(egui::Button::new(RichText::new(tr(ui, label)).size(11.0).color(if sel { text_fg } else { text_dim }))
                                        .fill(fill).stroke(stroke).corner_radius(btn_cr))
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        vl.fit_mode = val;
                                        *changed = true;
                                    }
                                }
                            });
                            ui.add_space(6.0);
                            ui.label(RichText::new(tr(ui, "Rotate")).size(11.0).color(text_dim));
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 4.0;
                                let bw = ((ui.available_width() - 12.0) / 4.0).max(40.0);
                                for (val, label) in [(0, "0°"), (1, "90°"), (2, "180°"), (3, "270°")] {
                                    let sel = vl.rotate == val;
                                    let fill = if sel { accent_fill } else { panel };
                                    let stroke = Stroke::new(1.0_f32, if sel { accent } else { border });
                                    if ui.add_sized([bw, 24.0], egui::Button::new(RichText::new(label).size(11.0).color(if sel { text_fg } else { text_dim }))
                                        .fill(fill).stroke(stroke).corner_radius(btn_cr))
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .clicked()
                                    {
                                        vl.rotate = val;
                                        *changed = true;
                                    }
                                }
                            });
                            if vl.fit_mode == 0 && vl.rotate != 1 && vl.rotate != 3 {
                                ui.add_space(6.0);
                                ui.label(RichText::new(tr(ui, "Crop Position")).size(11.0).color(text_dim));
                                ui.horizontal(|ui| {
                                    if ui.add(egui::Slider::new(&mut vl.crop_x, -100..=100).suffix("%")).changed() { *changed = true; }
                                    if ui.small_button(tr(ui, "Center")).on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { vl.crop_x = 0; *changed = true; }
                                });
                            }
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(tr(ui, "Background")).size(11.0).color(text_dim));
                                if ui.color_edit_button_srgb(&mut vl.bg_color).on_hover_cursor(egui::CursorIcon::PointingHand).changed() { *changed = true; }
                            });
                            if vl.main_input.is_none() {
                                ui.add_space(4.0);
                                if ui.checkbox(&mut vl.include_program_overlays, tr(ui, "Include Program Overlays"))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(tr(ui, "Keep active 16:9 Program overlays (titles, logos) inside the Follow Program video"))
                                    .changed()
                                {
                                    *changed = true;
                                }
                            }
                        } else {
                            // Overlay 1 / 2 Inspector
                            let (vl_w_u, vl_h_u) = vl.dims();
                            let ov = &mut vl.overlays[st.selected - 1];
                            let ov_label = ov.input
                                .and_then(|id| sources.iter().find(|(sid, _)| *sid == id).map(|(_, n)| n.clone()))
                                .unwrap_or_else(|| tr(ui, "None").into());
                            ui.label(RichText::new(tr(ui, "Source")).size(11.0).color(text_dim));
                            egui::ComboBox::from_id_salt(("vl-ov-src", st.selected)).width(ui.available_width()).selected_text(ov_label).show_ui(ui, |ui| {
                                if ui.selectable_value(&mut ov.input, None, tr(ui, "None")).on_hover_cursor(egui::CursorIcon::PointingHand).changed() { *changed = true; }
                                ui.separator();
                                for (id, name) in &sources {
                                    if ui.selectable_value(&mut ov.input, Some(*id), name).on_hover_cursor(egui::CursorIcon::PointingHand).changed() { *changed = true; }
                                }
                            });
                            ui.add_space(8.0);
                            let vl_w = vl_w_u as f32;
                            let vl_h = vl_h_u as f32;
                            let max_x = (vl_w_u as i32 - 40).max(100);
                            let max_y = (vl_h_u as i32 - 40).max(100);
                            let min_w = (vl_w_u / 20).max(32) as i32;
                            let min_h = (vl_h_u / 20).max(32) as i32;
                            egui::Grid::new("vl-px-grid").num_columns(2).spacing([8.0, 6.0]).show(ui, |ui| {
                                let mut x_px = (ov.x * vl_w).round() as i32;
                                let mut y_px = (ov.y * vl_h).round() as i32;
                                let mut w_px = (ov.w * vl_w).round() as i32;
                                let mut h_px = (ov.h * vl_h).round() as i32;
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("X (px)").size(10.0).color(text_dim));
                                    if ui.add(egui::DragValue::new(&mut x_px).range(0..=max_x).speed(4)).changed() {
                                        ov.x = (x_px as f32 / vl_w).clamp(0.0, 0.95);
                                        *changed = true;
                                    }
                                });
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Y (px)").size(10.0).color(text_dim));
                                    if ui.add(egui::DragValue::new(&mut y_px).range(0..=max_y).speed(4)).changed() {
                                        ov.y = (y_px as f32 / vl_h).clamp(0.0, 0.95);
                                        *changed = true;
                                    }
                                });
                                ui.end_row();
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Width (px)").size(10.0).color(text_dim));
                                    if ui.add(egui::DragValue::new(&mut w_px).range(min_w..=vl_w_u as i32).speed(4)).changed() {
                                        ov.w = (w_px as f32 / vl_w).clamp(0.05, 1.0);
                                        *changed = true;
                                    }
                                });
                                ui.vertical(|ui| {
                                    ui.label(RichText::new("Height (px)").size(10.0).color(text_dim));
                                    if ui.add(egui::DragValue::new(&mut h_px).range(min_h..=vl_h_u as i32).speed(4)).changed() {
                                        ov.h = (h_px as f32 / vl_h).clamp(0.05, 1.0);
                                        *changed = true;
                                    }
                                });
                                ui.end_row();
                            });
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                ui.label(RichText::new(tr(ui, "Opacity")).size(10.0).color(text_dim));
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    ui.label(RichText::new(format!("{:.0}%", ov.opacity * 100.0)).monospace().size(10.0).color(text_fg));
                                });
                            });
                            if ui.add(egui::Slider::new(&mut ov.opacity, 0.0..=1.0).show_value(false)).changed() { *changed = true; }
                            ui.checkbox(&mut st.lock_aspect, tr(ui, "Lock Aspect Ratio on resize"))
                                .on_hover_cursor(egui::CursorIcon::PointingHand);
                            ui.add_space(6.0);
                            ui.label(RichText::new(tr(ui, "QUICK FIT & ALIGN")).strong().size(10.0).color(text_dim));
                            ui.add_space(4.0);
                            let qfw = ((ui.available_width() - 6.0) / 2.0).max(80.0);
                            egui::Grid::new("vl-quick-fit").num_columns(2).spacing([6.0, 6.0]).show(ui, |ui| {
                                if ui.add_sized([qfw, 26.0], egui::Button::new(tr(ui, "Fill 9:16")).corner_radius(btn_cr))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
                                {
                                    ov.x = 0.0; ov.y = 0.0; ov.w = 1.0; ov.h = 1.0; *changed = true;
                                }
                                if ui.add_sized([qfw, 26.0], egui::Button::new(tr(ui, "Top Banner")).corner_radius(btn_cr))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
                                {
                                    ov.x = 0.05; ov.y = 0.04; ov.w = 0.90; ov.h = 0.14; *changed = true;
                                }
                                ui.end_row();
                                if ui.add_sized([qfw, 26.0], egui::Button::new(tr(ui, "Bottom Third")).corner_radius(btn_cr))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
                                {
                                    ov.x = 0.05; ov.y = 0.78; ov.w = 0.90; ov.h = 0.16; *changed = true;
                                }
                                if ui.add_sized([qfw, 26.0], egui::Button::new(tr(ui, "Center X")).corner_radius(btn_cr))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
                                {
                                    ov.x = (0.5 - ov.w * 0.5).clamp(0.0, 1.0); *changed = true;
                                }
                                ui.end_row();
                            });
                        }

                        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                            if ui.add_sized(
                                [ui.available_width(), 32.0],
                                egui::Button::new(RichText::new(tr(ui, "Apply & Save Layout")).strong().size(12.0).color(Color32::WHITE))
                                    .fill(accent_fill)
                                    .stroke(Stroke::new(1.0_f32, accent_line))
                                    .corner_radius(btn_cr),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                            {
                                *changed = true;
                                applied = true;
                                s.vertical_editor_open = false;
                            }
                            ui.add_space(4.0);
                            let half = ((ui.available_width() - 6.0) / 2.0).max(60.0);
                            ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.x = 6.0;
                                if ui.add_sized([half, 26.0], egui::Button::new(tr(ui, "Reset")).corner_radius(btn_cr))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(tr(ui, "Restore default 9:16 layout"))
                                    .clicked()
                                {
                                    s.cfg.vertical_layout = VerticalLayout::default();
                                    *changed = true;
                                }
                                if ui.add_sized([half, 26.0], egui::Button::new(tr(ui, "Cancel")).corner_radius(btn_cr))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(tr(ui, "Discard changes made in this session"))
                                    .clicked()
                                {
                                    cancelled = true;
                                }
                            });
                        });
                    });
                });
            });
        });

    ctx.data_mut(|d| d.insert_temp(st_id, st));
    if applied {
        ctx.data_mut(|d| d.remove::<VerticalLayout>(backup_id));
    } else if !open || cancelled {
        if let Some(backup) = ctx.data_mut(|d| {
            let saved = d.get_temp::<VerticalLayout>(backup_id);
            d.remove::<VerticalLayout>(backup_id);
            saved
        }) {
            s.cfg.vertical_layout = backup;
        }
        s.vertical_editor_open = false;
    }
}
