//! Vertical Layout Editor (9:16) dialog — clean, flat 3-pane studio layout.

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
    let border = ui_kit::DIVIDER_COLOR;
    let text_fg = vis.text_color();
    let text_dim = vis.weak_text_color();
    let accent = ui_kit::ACCENT_BLUE;
    let active_bg = ui_kit::NAV_ACTIVE_BG;
    let green = Color32::from_rgb(0x10, 0xb9, 0x81);
    let amber = Color32::from_rgb(0xf5, 0x9e, 0x0b);
    let red = Color32::from_rgb(0xef, 0x44, 0x44);

    let screen = ctx.screen_rect().size();
    let win_w = (screen.x - 64.0).clamp(760.0, 880.0);
    let body_h = (screen.y - 180.0).clamp(400.0, 490.0);

    egui::Window::new(locale::text(ctx, "Vertical Layout Editor (9:16)"))
        .id(egui::Id::new("vertical-layout-editor-v2"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(win_w)
        .show(ctx, |ui| {
            ui.set_width(win_w);
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 0.0;

                // 1. Clean flat top toolbar: Canvas + Preset | Safe Zones / Grid / Snap
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(
                        RichText::new(tr(ui, "Canvas"))
                            .size(11.5)
                            .color(text_dim),
                    );
                    let (cur_w, cur_h) = s.cfg.vertical_layout.dims();
                    egui::ComboBox::from_id_salt("vl-res-preset")
                        .width(106.0)
                        .selected_text(RichText::new(format!("{cur_w} × {cur_h}")).size(11.5))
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
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(tr(ui, "Preset"))
                            .size(11.5)
                            .color(text_dim),
                    );
                    let platforms = ["TikTok Live", "IG Reels", "YT Shorts"];
                    egui::ComboBox::from_id_salt("vl-platform-preset")
                        .width(108.0)
                        .selected_text(platforms[usize::from(st.platform).min(2)])
                        .show_ui(ui, |ui| {
                            for (idx, name) in platforms.iter().enumerate() {
                                ui.selectable_value(&mut st.platform, idx as u8, *name)
                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                            }
                        });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let toggle_pill =
                            |ui: &mut egui::Ui, label: &str, on: bool, col: Color32| -> bool {
                                let fill = if on {
                                    Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 44)
                                } else {
                                    Color32::from_rgb(0x1f, 0x24, 0x2c)
                                };
                                let stroke = Stroke::new(
                                    1.0_f32,
                                    if on {
                                        col
                                    } else {
                                        Color32::from_rgb(0x3a, 0x40, 0x4a)
                                    },
                                );
                                ui.add(
                                    egui::Button::new(
                                        RichText::new(tr(ui, label))
                                            .size(11.0)
                                            .color(if on { Color32::WHITE } else { text_dim }),
                                    )
                                    .fill(fill)
                                    .stroke(stroke)
                                    .corner_radius(3.0)
                                    .min_size(Vec2::new(0.0, 22.0)),
                                )
                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                .clicked()
                            };
                        if toggle_pill(ui, "Snap", st.snap_center, green) {
                            st.snap_center = !st.snap_center;
                        }
                        if toggle_pill(ui, "Grid", st.grid, accent) {
                            st.grid = !st.grid;
                        }
                        if toggle_pill(ui, "Safe Zones", st.safe_zones, red) {
                            st.safe_zones = !st.safe_zones;
                        }
                    });
                });

                ui.add_space(8.0);
                ui_kit::divider(ui);

                // 2. Main 3-pane flat studio workspace (no triple-nested boxes!)
                let left_w = 200.0_f32;
                let right_w = 256.0_f32;
                let center_w = (win_w - left_w - right_w - 2.0).max(260.0);

                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;

                    // LEFT PANE: Layers list
                    egui::Frame::new()
                        .fill(ui_kit::SIDEBAR_BG)
                        .inner_margin(egui::Margin::ZERO)
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(left_w);
                                ui.set_min_height(body_h);
                                ui.spacing_mut().item_spacing.y = 0.0;

                                // Header row
                                egui::Frame::new()
                                    .inner_margin(egui::Margin::symmetric(12, 10))
                                    .show(ui, |ui| {
                                        ui.set_width(left_w - 24.0);
                                        ui.horizontal(|ui| {
                                            ui.label(
                                                RichText::new(tr(ui, "LAYERS"))
                                                    .strong()
                                                    .size(11.0)
                                                    .color(text_dim),
                                            );
                                            ui.with_layout(
                                                egui::Layout::right_to_left(egui::Align::Center),
                                                |ui| {
                                                    if ui
                                                        .add(
                                                            egui::Button::new(
                                                                RichText::new("+")
                                                                    .strong()
                                                                    .size(12.0)
                                                                    .color(Color32::WHITE),
                                                            )
                                                            .fill(accent)
                                                            .min_size(Vec2::new(22.0, 20.0))
                                                            .corner_radius(3.0),
                                                        )
                                                        .on_hover_cursor(
                                                            egui::CursorIcon::PointingHand,
                                                        )
                                                        .on_hover_text(tr(
                                                            ui,
                                                            "Select an overlay slot to configure",
                                                        ))
                                                        .clicked()
                                                    {
                                                        if !vl_has_source(
                                                            s.cfg.vertical_layout.overlays[0].input,
                                                            &sources,
                                                        ) {
                                                            st.selected = 1;
                                                        } else {
                                                            st.selected = 2;
                                                        }
                                                    }
                                                },
                                            );
                                        });
                                    });

                                let vl = &mut s.cfg.vertical_layout;
                                let main_sub = vl
                                    .main_input
                                    .and_then(|id| {
                                        sources
                                            .iter()
                                            .find(|(sid, _)| *sid == id)
                                            .map(|(_, n)| n.as_str())
                                    })
                                    .unwrap_or("Follow Program");
                                let ov_sub = |idx: usize| -> String {
                                    vl.overlays[idx]
                                        .input
                                        .and_then(|id| {
                                            sources
                                                .iter()
                                                .find(|(sid, _)| *sid == id)
                                                .map(|(_, n)| n.clone())
                                        })
                                        .unwrap_or_else(|| "Empty slot".into())
                                };

                                let rows = [
                                    (
                                        1usize,
                                        "Overlay 1",
                                        ov_sub(0),
                                        green,
                                        vl_has_source(vl.overlays[0].input, &sources),
                                    ),
                                    (
                                        2usize,
                                        "Overlay 2",
                                        ov_sub(1),
                                        amber,
                                        vl_has_source(vl.overlays[1].input, &sources),
                                    ),
                                    (0usize, "Main Video", main_sub.to_string(), accent, true),
                                ];

                                for (idx, title, sub, dot_col, active_slot) in rows {
                                    let is_sel = st.selected == idx;
                                    let row_id = egui::Id::new(("vl-layer-row-v2", idx));
                                    let row_h = 46.0;
                                    let (row_r, _) = ui.allocate_exact_size(
                                        Vec2::new(left_w, row_h),
                                        Sense::hover(),
                                    );
                                    let click_w = if idx > 0 {
                                        left_w - 46.0
                                    } else {
                                        left_w
                                    };
                                    let click_r = egui::Rect::from_min_size(
                                        row_r.min,
                                        Vec2::new(click_w, row_h),
                                    );
                                    let row_resp = ui
                                        .interact(click_r, row_id, Sense::click())
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                                    let p = ui.painter();
                                    if is_sel {
                                        p.rect_filled(row_r, 0.0, active_bg);
                                    } else if row_resp.hovered() {
                                        p.rect_filled(
                                            row_r,
                                            0.0,
                                            Color32::from_rgb(0x1f, 0x24, 0x30),
                                        );
                                    }
                                    p.circle_filled(
                                        egui::pos2(row_r.left() + 14.0, row_r.center().y),
                                        4.0,
                                        if active_slot { dot_col } else { text_dim },
                                    );
                                    p.text(
                                        egui::pos2(row_r.left() + 26.0, row_r.center().y - 7.0),
                                        egui::Align2::LEFT_CENTER,
                                        tr(ui, title),
                                        egui::FontId::proportional(12.0),
                                        if is_sel || active_slot {
                                            Color32::WHITE
                                        } else {
                                            text_dim
                                        },
                                    );
                                    p.text(
                                        egui::pos2(row_r.left() + 26.0, row_r.center().y + 8.0),
                                        egui::Align2::LEFT_CENTER,
                                        if sub.len() > 20 {
                                            format!("{}…", &sub[..19])
                                        } else {
                                            sub
                                        },
                                        egui::FontId::proportional(10.0),
                                        if is_sel {
                                            Color32::from_gray(225)
                                        } else {
                                            text_dim
                                        },
                                    );
                                    if row_resp.clicked() {
                                        st.selected = idx;
                                    }
                                    if idx > 0 {
                                        let ov = &mut vl.overlays[idx - 1];
                                        let vis_on = active_slot && ov.opacity > 0.0;
                                        let pill_r = egui::Rect::from_center_size(
                                            egui::pos2(row_r.right() - 24.0, row_r.center().y),
                                            Vec2::new(32.0, 20.0),
                                        );
                                        let pill_lbl = if !active_slot {
                                            "–"
                                        } else if vis_on {
                                            "On"
                                        } else {
                                            "Off"
                                        };
                                        let pill_fill = if vis_on {
                                            Color32::from_rgba_unmultiplied(0x10, 0xb9, 0x81, 52)
                                        } else {
                                            Color32::from_rgb(0x25, 0x2a, 0x33)
                                        };
                                        p.rect_filled(pill_r, 3.0, pill_fill);
                                        p.text(
                                            pill_r.center(),
                                            egui::Align2::CENTER_CENTER,
                                            pill_lbl,
                                            egui::FontId::proportional(10.0),
                                            if vis_on { green } else { text_dim },
                                        );
                                        if active_slot {
                                            let tr_resp = ui
                                                .interact(
                                                    pill_r,
                                                    row_id.with("vis"),
                                                    Sense::click(),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .on_hover_text(tr(ui, "Toggle visibility"));
                                            if tr_resp.clicked() {
                                                ov.opacity = if ov.opacity > 0.0 {
                                                    0.0
                                                } else {
                                                    1.0
                                                };
                                                *changed = true;
                                            }
                                        }
                                    }
                                }

                                let used_h = 38.0 + 46.0 * 3.0;
                                ui.add_space((body_h - used_h - 26.0).max(8.0));
                                egui::Frame::new()
                                    .inner_margin(egui::Margin::symmetric(12, 6))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(tr(ui, "Top layer renders in front"))
                                                .size(10.0)
                                                .color(text_dim),
                                        );
                                    });
                            });
                        });

                    ui_kit::vertical_divider(ui, body_h);

                    // CENTER PANE: Clean dark studio stage for the 9:16 preview
                    egui::Frame::new()
                        .fill(Color32::from_rgb(0x0b, 0x0d, 0x11))
                        .inner_margin(egui::Margin::ZERO)
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                let stage_pad = 18.0;
                                let sh = (body_h - stage_pad * 2.0)
                                    .clamp(220.0, 440.0)
                                    .min((center_w - stage_pad * 2.0) * 16.0 / 9.0);
                                let sw = sh * 9.0 / 16.0;
                                let (outer, _) = ui.allocate_exact_size(
                                    Vec2::new(center_w, body_h),
                                    Sense::hover(),
                                );
                                let stage = egui::Rect::from_center_size(
                                    outer.center(),
                                    Vec2::new(sw, sh),
                                );

                                crate::desk::draw_vertical_canvas(
                                    &ui.painter_at(stage),
                                    stage,
                                    s,
                                    t,
                                );
                                let p = ui.painter();
                                p.rect_stroke(
                                    stage,
                                    0.0,
                                    Stroke::new(1.0_f32, Color32::from_rgb(0x3a, 0x40, 0x4a)),
                                    egui::StrokeKind::Inside,
                                );

                                // Rule-of-Thirds Grid
                                if st.grid {
                                    let gc = Color32::from_white_alpha(38);
                                    for k in [1.0 / 3.0, 2.0 / 3.0] {
                                        let gx = stage.left() + stage.width() * k;
                                        let gy = stage.top() + stage.height() * k;
                                        p.line_segment(
                                            [
                                                egui::pos2(gx, stage.top()),
                                                egui::pos2(gx, stage.bottom()),
                                            ],
                                            Stroke::new(1.0_f32, gc),
                                        );
                                        p.line_segment(
                                            [
                                                egui::pos2(stage.left(), gy),
                                                egui::pos2(stage.right(), gy),
                                            ],
                                            Stroke::new(1.0_f32, gc),
                                        );
                                    }
                                    let c = stage.center();
                                    p.line_segment(
                                        [c - Vec2::new(8.0, 0.0), c + Vec2::new(8.0, 0.0)],
                                        Stroke::new(1.0_f32, Color32::from_white_alpha(95)),
                                    );
                                    p.line_segment(
                                        [c - Vec2::new(0.0, 8.0), c + Vec2::new(0.0, 8.0)],
                                        Stroke::new(1.0_f32, Color32::from_white_alpha(95)),
                                    );
                                }

                                // Platform Safe Zones
                                if st.safe_zones {
                                    let (top_f, bot_f, right_w_f, right_top_f, plat_txt) =
                                        match st.platform {
                                            1 => (0.12_f32, 0.21_f32, 0.16_f32, 0.45_f32, "IG Reels"),
                                            2 => (0.10_f32, 0.16_f32, 0.15_f32, 0.48_f32, "YT Shorts"),
                                            _ => (0.10_f32, 0.19_f32, 0.18_f32, 0.40_f32, "TikTok Live"),
                                        };
                                    let red_fill =
                                        Color32::from_rgba_unmultiplied(0xef, 0x44, 0x44, 28);
                                    let red_line = Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(0xef, 0x44, 0x44, 145),
                                    );
                                    let amber_fill =
                                        Color32::from_rgba_unmultiplied(0xf5, 0x9e, 0x0b, 26);
                                    let amber_line = Stroke::new(
                                        1.0_f32,
                                        Color32::from_rgba_unmultiplied(0xf5, 0x9e, 0x0b, 145),
                                    );
                                    let top_r = egui::Rect::from_min_max(
                                        stage.left_top(),
                                        egui::pos2(
                                            stage.right(),
                                            stage.top() + stage.height() * top_f,
                                        ),
                                    );
                                    let bot_r = egui::Rect::from_min_max(
                                        egui::pos2(
                                            stage.left(),
                                            stage.bottom() - stage.height() * bot_f,
                                        ),
                                        stage.right_bottom(),
                                    );
                                    let right_r = egui::Rect::from_min_max(
                                        egui::pos2(
                                            stage.right() - stage.width() * right_w_f,
                                            stage.top() + stage.height() * right_top_f,
                                        ),
                                        egui::pos2(
                                            stage.right(),
                                            stage.bottom() - stage.height() * bot_f,
                                        ),
                                    );
                                    p.rect_filled(top_r, 0.0, red_fill);
                                    p.line_segment(
                                        [top_r.left_bottom(), top_r.right_bottom()],
                                        red_line,
                                    );
                                    p.text(
                                        top_r.left_top() + Vec2::new(6.0, 5.0),
                                        egui::Align2::LEFT_TOP,
                                        plat_txt,
                                        egui::FontId::proportional(9.5),
                                        Color32::from_white_alpha(205),
                                    );
                                    p.rect_filled(right_r, 0.0, amber_fill);
                                    p.line_segment(
                                        [right_r.left_top(), right_r.left_bottom()],
                                        amber_line,
                                    );
                                    p.rect_filled(bot_r, 0.0, red_fill);
                                    p.line_segment(
                                        [bot_r.left_top(), bot_r.right_top()],
                                        red_line,
                                    );

                                    // Live Caption 9:16 safe-zone guide line
                                    let cap_bot_f =
                                        (s.caption.cfg.safe_9x16.bottom_pct / 100.0).clamp(0.05, 0.45);
                                    let cap_y = stage.bottom() - stage.height() * cap_bot_f;
                                    let cap_col = Color32::from_rgba_unmultiplied(0x10, 0xb9, 0x81, 180);
                                    p.line_segment(
                                        [
                                            egui::pos2(stage.left() + 8.0, cap_y),
                                            egui::pos2(stage.right() - 8.0, cap_y),
                                        ],
                                        Stroke::new(1.2_f32, cap_col),
                                    );
                                    p.text(
                                        egui::pos2(stage.left() + 10.0, cap_y - 12.0),
                                        egui::Align2::LEFT_TOP,
                                        "Caption Safe Zone",
                                        egui::FontId::proportional(9.0),
                                        cap_col,
                                    );
                                }
                                // Horizontal crop pan in Fill mode
                                if st.selected == 0
                                    && s.cfg.vertical_layout.fit_mode == 0
                                    && s.cfg.vertical_layout.rotate != 1
                                    && s.cfg.vertical_layout.rotate != 3
                                {
                                    let pan_resp = ui.interact(
                                        stage,
                                        egui::Id::new("vl-canvas-main-pan"),
                                        Sense::drag(),
                                    );
                                    let pan_dragged = pan_resp.dragged();
                                    let pan_resp = pan_resp
                                        .on_hover_cursor(if pan_dragged {
                                            egui::CursorIcon::Grabbing
                                        } else {
                                            egui::CursorIcon::Grab
                                        })
                                        .on_hover_text(tr(
                                            ui,
                                            "Drag left or right to pan horizontal crop",
                                        ));
                                    if pan_resp.dragged() {
                                        let d = pan_resp.drag_delta();
                                        let delta_pct = -(d.x / stage.width().max(1.0)) * 120.0;
                                        let next = (f32::from(s.cfg.vertical_layout.crop_x)
                                            + delta_pct)
                                            .round()
                                            .clamp(-100.0, 100.0)
                                            as i8;
                                        if next != s.cfg.vertical_layout.crop_x {
                                            s.cfg.vertical_layout.crop_x = next;
                                            *changed = true;
                                        }
                                    }
                                }

                                // Interactive Overlay drag & resize handles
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
                                        stage.min
                                            + Vec2::new(
                                                ov.x * stage.width(),
                                                ov.y * stage.height(),
                                            ),
                                        Vec2::new(ov.w * stage.width(), ov.h * stage.height()),
                                    );
                                    let is_sel = st.selected == idx + 1;
                                    let drag_resp = ui.interact(
                                        r,
                                        egui::Id::new(("vl-canvas-ov", idx)),
                                        Sense::click_and_drag(),
                                    );
                                    let hover_ov = drag_resp.hovered();
                                    let dragged_ov = drag_resp.dragged();
                                    let stroke_w = if is_sel {
                                        2.0_f32
                                    } else if hover_ov {
                                        1.5_f32
                                    } else {
                                        1.0_f32
                                    };
                                    let stroke_c = if is_sel {
                                        accent
                                    } else if hover_ov {
                                        Color32::from_white_alpha(200)
                                    } else {
                                        Color32::from_white_alpha(110)
                                    };
                                    p.rect_stroke(
                                        r,
                                        0.0,
                                        Stroke::new(stroke_w, stroke_c),
                                        egui::StrokeKind::Inside,
                                    );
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
                                        ov.x = (ov.x + d.x / stage.width())
                                            .clamp(0.0, (1.0 - ov.w).max(0.0));
                                        ov.y = (ov.y + d.y / stage.height())
                                            .clamp(0.0, (1.0 - ov.h).max(0.0));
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
                                        let handle = egui::Rect::from_min_size(
                                            r.right_bottom() - Vec2::splat(10.0),
                                            Vec2::splat(10.0),
                                        );
                                        let hit = handle.expand(2.0);
                                        p.rect_filled(handle, 1.5, accent);
                                        p.rect_stroke(
                                            handle,
                                            1.5,
                                            Stroke::new(1.0_f32, Color32::WHITE),
                                            egui::StrokeKind::Inside,
                                        );
                                        let r_resp = ui
                                            .interact(
                                                hit,
                                                egui::Id::new(("vl-canvas-resize", idx)),
                                                Sense::drag(),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::ResizeNwSe)
                                            .on_hover_text(tr(
                                                ui,
                                                "Drag to resize (hold Shift to lock aspect ratio)",
                                            ));
                                        if r_resp.dragged() {
                                            let d = r_resp.drag_delta();
                                            let lock = st.lock_aspect
                                                || ui.input(|i| i.modifiers.shift);
                                            if lock && ov.h > 0.001 {
                                                let aspect_px = (ov.w * vl_w) / (ov.h * vl_h);
                                                let mut new_w = (ov.w + d.x / stage.width())
                                                    .clamp(0.08, 1.0 - ov.x);
                                                let mut new_h =
                                                    (new_w * vl_w) / (aspect_px * vl_h);
                                                if ov.y + new_h > 1.0 {
                                                    new_h = 1.0 - ov.y;
                                                    new_w =
                                                        (new_h * vl_h * aspect_px) / vl_w;
                                                }
                                                if new_h >= 0.05 && new_w >= 0.08 {
                                                    ov.w = new_w.clamp(0.08, 1.0 - ov.x);
                                                    ov.h = new_h.clamp(0.05, 1.0 - ov.y);
                                                }
                                            } else {
                                                ov.w = (ov.w + d.x / stage.width())
                                                    .clamp(0.08, 1.0 - ov.x);
                                                ov.h = (ov.h + d.y / stage.height())
                                                    .clamp(0.05, 1.0 - ov.y);
                                            }
                                            *changed = true;
                                        }
                                    }
                                }
                                if snap_x {
                                    p.line_segment(
                                        [
                                            egui::pos2(stage.center().x, stage.top()),
                                            egui::pos2(stage.center().x, stage.bottom()),
                                        ],
                                        Stroke::new(1.5_f32, green),
                                    );
                                }
                                if snap_y {
                                    p.line_segment(
                                        [
                                            egui::pos2(stage.left(), stage.center().y),
                                            egui::pos2(stage.right(), stage.center().y),
                                        ],
                                        Stroke::new(1.5_f32, green),
                                    );
                                }
                                p.text(
                                    egui::pos2(outer.right() - 10.0, outer.bottom() - 8.0),
                                    egui::Align2::RIGHT_BOTTOM,
                                    "9:16 · Fit",
                                    egui::FontId::proportional(10.0),
                                    Color32::from_gray(130),
                                );
                            });
                        });

                    ui_kit::vertical_divider(ui, body_h);

                    // RIGHT PANE: Clean Properties Inspector
                    egui::Frame::new()
                        .inner_margin(egui::Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                ui.set_width(right_w - 28.0);
                                ui.set_min_height(body_h - 24.0);
                                ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);

                                let vl = &mut s.cfg.vertical_layout;
                                let sel_name = match st.selected {
                                    1 => "Overlay 1",
                                    2 => "Overlay 2",
                                    _ => "Main Video",
                                };
                                ui.label(
                                    RichText::new(tr(ui, sel_name))
                                        .strong()
                                        .size(13.0)
                                        .color(text_fg),
                                );
                                let (d_r, _) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), 1.0),
                                    Sense::hover(),
                                );
                                ui.painter().rect_filled(d_r, 0.0, border);
                                ui.add_space(4.0);

                                if st.selected == 0 {
                                    // Main Video Inspector
                                    let main_label = vl
                                        .main_input
                                        .and_then(|id| {
                                            sources
                                                .iter()
                                                .find(|(sid, _)| *sid == id)
                                                .map(|(_, n)| n.clone())
                                        })
                                        .unwrap_or_else(|| {
                                            tr(ui, "Follow Program (Output)").into()
                                        });
                                    ui.label(
                                        RichText::new(tr(ui, "Source"))
                                            .size(11.0)
                                            .color(text_dim),
                                    );
                                    egui::ComboBox::from_id_salt("vl-main-src")
                                        .width(ui.available_width())
                                        .selected_text(main_label)
                                        .show_ui(ui, |ui| {
                                            if ui
                                                .selectable_value(
                                                    &mut vl.main_input,
                                                    None,
                                                    tr(ui, "Follow Program (Output)"),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .changed()
                                            {
                                                *changed = true;
                                            }
                                            ui.separator();
                                            for (id, name) in &sources {
                                                if ui
                                                    .selectable_value(
                                                        &mut vl.main_input,
                                                        Some(*id),
                                                        name,
                                                    )
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                    .changed()
                                                {
                                                    *changed = true;
                                                }
                                            }
                                        });

                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(tr(ui, "Framing"))
                                            .size(11.0)
                                            .color(text_dim),
                                    );
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        let bw = ((ui.available_width() - 8.0) / 3.0).max(52.0);
                                        for (val, label) in
                                            [(0u8, "Fill"), (1u8, "Fit"), (2u8, "Top")]
                                        {
                                            let sel = vl.fit_mode == val;
                                            let fill = if sel {
                                                accent
                                            } else {
                                                Color32::from_rgb(0x23, 0x28, 0x31)
                                            };
                                            if ui
                                                .add_sized(
                                                    [bw, 26.0],
                                                    egui::Button::new(
                                                        RichText::new(tr(ui, label))
                                                            .size(11.5)
                                                            .color(if sel {
                                                                Color32::WHITE
                                                            } else {
                                                                text_dim
                                                            }),
                                                    )
                                                    .fill(fill)
                                                    .corner_radius(3.0),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                vl.fit_mode = val;
                                                *changed = true;
                                            }
                                        }
                                    });

                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(tr(ui, "Rotate"))
                                            .size(11.0)
                                            .color(text_dim),
                                    );
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        let bw = ((ui.available_width() - 12.0) / 4.0).max(40.0);
                                        for (val, label) in
                                            [(0, "0°"), (1, "90°"), (2, "180°"), (3, "270°")]
                                        {
                                            let sel = vl.rotate == val;
                                            let fill = if sel {
                                                accent
                                            } else {
                                                Color32::from_rgb(0x23, 0x28, 0x31)
                                            };
                                            if ui
                                                .add_sized(
                                                    [bw, 26.0],
                                                    egui::Button::new(
                                                        RichText::new(label).size(11.5).color(
                                                            if sel {
                                                                Color32::WHITE
                                                            } else {
                                                                text_dim
                                                            },
                                                        ),
                                                    )
                                                    .fill(fill)
                                                    .corner_radius(3.0),
                                                )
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
                                        ui.label(
                                            RichText::new(tr(ui, "Crop Position"))
                                                .size(11.0)
                                                .color(text_dim),
                                        );
                                        ui.horizontal(|ui| {
                                            if ui
                                                .add(
                                                    egui::Slider::new(&mut vl.crop_x, -100..=100)
                                                        .suffix("%"),
                                                )
                                                .changed()
                                            {
                                                *changed = true;
                                            }
                                            if ui
                                                .small_button(tr(ui, "Center"))
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                vl.crop_x = 0;
                                                *changed = true;
                                            }
                                        });
                                    }

                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(tr(ui, "Background"))
                                                .size(11.5)
                                                .color(text_dim),
                                        );
                                        ui.add_space(4.0);
                                        if ui
                                            .color_edit_button_srgb(&mut vl.bg_color)
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .changed()
                                        {
                                            *changed = true;
                                        }
                                    });

                                    if vl.main_input.is_none() {
                                        ui.add_space(4.0);
                                        if ui
                                            .checkbox(
                                                &mut vl.include_program_overlays,
                                                tr(ui, "Include Program Overlays"),
                                            )
                                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                                            .on_hover_text(tr(
                                                ui,
                                                "Keep active 16:9 Program overlays (titles, logos) inside the Follow Program video",
                                            ))
                                            .changed()
                                        {
                                            *changed = true;
                                        }
                                    }
                                } else {
                                    // Overlay 1 / 2 Inspector
                                    let (vl_w_u, vl_h_u) = vl.dims();
                                    let ov = &mut vl.overlays[st.selected - 1];
                                    let ov_label = ov
                                        .input
                                        .and_then(|id| {
                                            sources
                                                .iter()
                                                .find(|(sid, _)| *sid == id)
                                                .map(|(_, n)| n.clone())
                                        })
                                        .unwrap_or_else(|| tr(ui, "None").into());
                                    ui.label(
                                        RichText::new(tr(ui, "Source"))
                                            .size(11.0)
                                            .color(text_dim),
                                    );
                                    egui::ComboBox::from_id_salt(("vl-ov-src", st.selected))
                                        .width(ui.available_width())
                                        .selected_text(ov_label)
                                        .show_ui(ui, |ui| {
                                            if ui
                                                .selectable_value(
                                                    &mut ov.input,
                                                    None,
                                                    tr(ui, "None"),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .changed()
                                            {
                                                *changed = true;
                                            }
                                            ui.separator();
                                            for (id, name) in &sources {
                                                if ui
                                                    .selectable_value(
                                                        &mut ov.input,
                                                        Some(*id),
                                                        name,
                                                    )
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                    .changed()
                                                {
                                                    *changed = true;
                                                }
                                            }
                                        });

                                    ui.add_space(6.0);
                                    let vl_w = vl_w_u as f32;
                                    let vl_h = vl_h_u as f32;
                                    let max_x = (vl_w_u as i32 - 40).max(100);
                                    let max_y = (vl_h_u as i32 - 40).max(100);
                                    let min_w = (vl_w_u / 20).max(32) as i32;
                                    let min_h = (vl_h_u / 20).max(32) as i32;
                                    egui::Grid::new("vl-px-grid-v2")
                                        .num_columns(2)
                                        .spacing([10.0, 6.0])
                                        .show(ui, |ui| {
                                            let mut x_px = (ov.x * vl_w).round() as i32;
                                            let mut y_px = (ov.y * vl_h).round() as i32;
                                            let mut w_px = (ov.w * vl_w).round() as i32;
                                            let mut h_px = (ov.h * vl_h).round() as i32;
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new("X (px)")
                                                        .size(10.0)
                                                        .color(text_dim),
                                                );
                                                if ui
                                                    .add_sized(
                                                        [96.0, 22.0],
                                                        egui::DragValue::new(&mut x_px)
                                                            .range(0..=max_x)
                                                            .speed(4),
                                                    )
                                                    .changed()
                                                {
                                                    ov.x = (x_px as f32 / vl_w).clamp(0.0, 0.95);
                                                    *changed = true;
                                                }
                                            });
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new("Y (px)")
                                                        .size(10.0)
                                                        .color(text_dim),
                                                );
                                                if ui
                                                    .add_sized(
                                                        [96.0, 22.0],
                                                        egui::DragValue::new(&mut y_px)
                                                            .range(0..=max_y)
                                                            .speed(4),
                                                    )
                                                    .changed()
                                                {
                                                    ov.y = (y_px as f32 / vl_h).clamp(0.0, 0.95);
                                                    *changed = true;
                                                }
                                            });
                                            ui.end_row();
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new("Width (px)")
                                                        .size(10.0)
                                                        .color(text_dim),
                                                );
                                                if ui
                                                    .add_sized(
                                                        [96.0, 22.0],
                                                        egui::DragValue::new(&mut w_px)
                                                            .range(min_w..=vl_w_u as i32)
                                                            .speed(4),
                                                    )
                                                    .changed()
                                                {
                                                    ov.w = (w_px as f32 / vl_w).clamp(0.05, 1.0);
                                                    *changed = true;
                                                }
                                            });
                                            ui.vertical(|ui| {
                                                ui.label(
                                                    RichText::new("Height (px)")
                                                        .size(10.0)
                                                        .color(text_dim),
                                                );
                                                if ui
                                                    .add_sized(
                                                        [96.0, 22.0],
                                                        egui::DragValue::new(&mut h_px)
                                                            .range(min_h..=vl_h_u as i32)
                                                            .speed(4),
                                                    )
                                                    .changed()
                                                {
                                                    ov.h = (h_px as f32 / vl_h).clamp(0.05, 1.0);
                                                    *changed = true;
                                                }
                                            });
                                            ui.end_row();
                                        });

                                    ui.add_space(6.0);
                                    ui.horizontal(|ui| {
                                        ui.label(
                                            RichText::new(tr(ui, "Opacity"))
                                                .size(11.0)
                                                .color(text_dim),
                                        );
                                        ui.with_layout(
                                            egui::Layout::right_to_left(egui::Align::Center),
                                            |ui| {
                                                ui.label(
                                                    RichText::new(format!(
                                                        "{:.0}%",
                                                        ov.opacity * 100.0
                                                    ))
                                                    .monospace()
                                                    .size(10.5)
                                                    .color(text_fg),
                                                );
                                            },
                                        );
                                    });
                                    if ui
                                        .add(
                                            egui::Slider::new(&mut ov.opacity, 0.0..=1.0)
                                                .show_value(false),
                                        )
                                        .changed()
                                    {
                                        *changed = true;
                                    }
                                    ui.checkbox(&mut st.lock_aspect, tr(ui, "Lock aspect ratio"))
                                        .on_hover_cursor(egui::CursorIcon::PointingHand);

                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(tr(ui, "Rotate"))
                                            .size(11.0)
                                            .color(text_dim),
                                    );
                                    let rw = ((ui.available_width() - 12.0) / 4.0).max(40.0);
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 4.0;
                                        for (step, lbl) in
                                            [(0u8, "0°"), (1u8, "90°"), (2u8, "180°"), (3u8, "270°")]
                                        {
                                            let on = (ov.rotate % 4) == step;
                                            let btn = egui::Button::new(
                                                RichText::new(lbl)
                                                    .size(11.0)
                                                    .color(if on { Color32::WHITE } else { text_fg }),
                                            )
                                            .fill(if on {
                                                accent
                                            } else {
                                                ui.visuals().widgets.inactive.weak_bg_fill
                                            })
                                            .corner_radius(3.0);
                                            if ui
                                                .add_sized([rw, 24.0], btn)
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                ov.rotate = step;
                                                *changed = true;
                                            }
                                        }
                                    });

                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(tr(ui, "Quick Align"))
                                            .size(11.0)
                                            .color(text_dim),
                                    );
                                    let qfw = ((ui.available_width() - 6.0) / 2.0).max(80.0);
                                    egui::Grid::new("vl-quick-fit-v2")
                                        .num_columns(2)
                                        .spacing([6.0, 6.0])
                                        .show(ui, |ui| {
                                            for (label, vals) in [
                                                ("Fill 9:16", Some((0.0, 0.0, 1.0, 1.0))),
                                                ("Top Banner", Some((0.05, 0.04, 0.90, 0.14))),
                                            ] {
                                                if ui
                                                    .add_sized(
                                                        [qfw, 26.0],
                                                        egui::Button::new(tr(ui, label))
                                                            .corner_radius(3.0),
                                                    )
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                    .clicked()
                                                {
                                                    if let Some((x, y, w, h)) = vals {
                                                        ov.x = x;
                                                        ov.y = y;
                                                        ov.w = w;
                                                        ov.h = h;
                                                        *changed = true;
                                                    }
                                                }
                                            }
                                            ui.end_row();
                                            if ui
                                                .add_sized(
                                                    [qfw, 26.0],
                                                    egui::Button::new(tr(ui, "Bottom Third"))
                                                        .corner_radius(3.0),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                ov.x = 0.05;
                                                ov.y = 0.78;
                                                ov.w = 0.90;
                                                ov.h = 0.16;
                                                *changed = true;
                                            }
                                            if ui
                                                .add_sized(
                                                    [qfw, 26.0],
                                                    egui::Button::new(tr(ui, "Center X"))
                                                        .corner_radius(3.0),
                                                )
                                                .on_hover_cursor(egui::CursorIcon::PointingHand)
                                                .clicked()
                                            {
                                                ov.x = (0.5 - ov.w * 0.5).clamp(0.0, 1.0);
                                                *changed = true;
                                            }
                                            ui.end_row();
                                        });
                                }
                            });
                        });
                });

                // 3. Full-width studio footer bar
                ui_kit::footer_divider(ui);
                ui.horizontal(|ui| {
                    ui.set_width(win_w);
                    if ui_kit::secondary_btn(ui, "Reset")
                        .on_hover_text(tr(ui, "Restore default 9:16 layout"))
                        .clicked()
                    {
                        s.cfg.vertical_layout = VerticalLayout::default();
                        *changed = true;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if ui_kit::secondary_btn(ui, "Cancel")
                            .on_hover_text(tr(ui, "Discard changes made in this session"))
                            .clicked()
                        {
                            cancelled = true;
                        }
                        if ui_kit::primary_btn(ui, "Apply & Save").clicked() {
                            *changed = true;
                            applied = true;
                            s.vertical_editor_open = false;
                        }
                    });
                });
                ui.add_space(2.0);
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
