//! Settings → Display, Fullscreen and MultiView layout controls.

use super::*;

/// MultiView 1 / 2 (frmSettings cmdMultiView1/2, lblMultiViewLayout "MultiView Layout",
/// cmdMVInputs "Customise Layout"): layout, what each box shows, and a live picture of it.
pub(crate) fn multiview_settings(ui: &mut egui::Ui, s: &mut Switcher) {
    let tab_id = egui::Id::new("mv-tab");
    let mut mv = ui.data(|d| d.get_temp::<usize>(tab_id)).unwrap_or(0);
    ui.horizontal(|ui| {
        for k in 0..2 {
            let active = mv == k;
            let fill = if active {
                Color32::from_rgb(0x31, 0x5d, 0x99)
            } else {
                ui.visuals().widgets.inactive.weak_bg_fill
            };
            let fg = if active {
                Color32::WHITE
            } else {
                ui.visuals().text_color()
            };
            if ui
                .add(
                    egui::Button::new(
                        RichText::new(format!("MultiView {}", k + 1))
                            .size(12.0)
                            .strong()
                            .color(fg),
                    )
                    .fill(fill)
                    .min_size(Vec2::new(108.0, 24.0))
                    .corner_radius(3.0),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                mv = k;
            }
        }
    });
    ui.data_mut(|d| d.insert_temp(tab_id, mv));
    ui.horizontal(|ui| {
        ui.label(tr(ui, "MultiView Layout:"));
        let cur = s.cfg.mv_layout[mv] as usize;
        egui::ComboBox::from_id_salt(("mv-layout", mv))
            .selected_text(MV_LAYOUTS[cur.min(MV_LAYOUTS.len() - 1)])
            .show_ui(ui, |ui| {
                for (k, name) in MV_LAYOUTS.iter().enumerate() {
                    if ui.selectable_label(k == cur, *name).clicked() && k != cur {
                        s.cfg.mv_layout[mv] = k as u8;
                        // A new layout starts from its own default boxes.
                        s.cfg.mv_boxes[mv].clear();
                    }
                }
            });
        if ui
            .button("Reset boxes")
            .on_hover_text(
                "Back to the layout's default: Preview, Output and the inputs in list order",
            )
            .clicked()
        {
            s.cfg.mv_boxes[mv].clear();
        }
    });
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut s.cfg.mv_audio_program[mv], "Program audio meter");
        ui.checkbox(&mut s.cfg.mv_audio_inputs[mv], "Input audio meters");
    });
    ui.horizontal_top(|ui| {
        // Live picture of this MultiView.
        let (r, _) = ui.allocate_exact_size(Vec2::new(256.0, 144.0), Sense::hover());
        let t = ui.input(|i| i.time);
        draw_multiview(&ui.painter_at(r), r, s, t, mv);
        // Customise Layout: one choice per box.
        ui.vertical(|ui| {
            ui.label(RichText::new("Customise Layout").strong());
            let defaults = mv_layout_boxes(s.cfg.mv_layout[mv]);
            let mut choices = vec![(MV_AUTO, src_name(s, MV_AUTO))];
            choices.extend(src_choices(s, false));
            egui::ScrollArea::vertical()
                .id_salt(("mv-boxes", mv))
                .max_height(144.0)
                .show(ui, |ui| {
                    egui::Grid::new(("mv-grid", mv))
                        .num_columns(2)
                        .spacing([8.0, 3.0])
                        .show(ui, |ui| {
                            for (k, (_, def)) in defaults.iter().enumerate() {
                                let cur = s.cfg.mv_boxes[mv].get(k).copied().unwrap_or(*def);
                                ui.label(format!("Box {}", k + 1));
                                let mut v = cur;
                                egui::ComboBox::from_id_salt(("mv-box", mv, k))
                                    .width(190.0)
                                    .selected_text(src_name(s, cur))
                                    .show_ui(ui, |ui| {
                                        for (c, name) in &choices {
                                            ui.selectable_value(&mut v, *c, name.as_str());
                                        }
                                    });
                                if v != cur {
                                    let b = &mut s.cfg.mv_boxes[mv];
                                    while b.len() <= k {
                                        let d = defaults[b.len()].1;
                                        b.push(d);
                                    }
                                    b[k] = v;
                                }
                                ui.end_row();
                            }
                        });
                });
        });
    });
    ui.label(
        RichText::new("Show a MultiView by choosing it as the Source of Fullscreen or External.")
            .size(11.0)
            .color(TEXT_DIM),
    );
}

pub(crate) fn edit_tally_colour(ui: &mut egui::Ui, colour: &mut Color32) {
    let mut rgb = [colour.r(), colour.g(), colour.b()];
    if ui.color_edit_button_srgb(&mut rgb).changed() {
        *colour = Color32::from_rgb(rgb[0], rgb[1], rgb[2]);
    }
}

/// Display: project format, tally colours and theme.
pub(super) fn display_project(ui: &mut egui::Ui, s: &mut Switcher) {
    egui::Grid::new("set-display")
        .num_columns(2)
        .spacing([12.0, 6.0])
        .show(ui, |ui| {
            // Project format (frmSettings lblOutputFormat / lblOutputSize / lblSystem).
            ui.label(tr(ui, "Output Size:"));
            let (w, h) = s.cfg.out_dims();
            let cur_lbl = if h > w {
                format!("{w}x{h} (9:16)")
            } else {
                format!("{w}x{h}")
            };
            egui::ComboBox::from_id_salt("out-size")
                .selected_text(cur_lbl)
                .show_ui(ui, |ui| {
                    for (k, (w, h)) in OUTPUT_SIZES.iter().enumerate() {
                        let lbl = if h > w {
                            format!("{w}x{h} (9:16)")
                        } else {
                            format!("{w}x{h}")
                        };
                        ui.selectable_value(&mut s.cfg.out_size, k as u8, lbl);
                    }
                });
            ui.end_row();
            ui.label(tr(ui, "Master Frame Rate:"));
            ui.horizontal(|ui| {
                let cur = FRAME_RATES[(s.cfg.out_rate as usize).min(FRAME_RATES.len() - 1)].0;
                egui::ComboBox::from_id_salt("out-rate")
                    .selected_text(cur)
                    .show_ui(ui, |ui| {
                        for (k, (name, _)) in FRAME_RATES.iter().enumerate() {
                            ui.selectable_value(&mut s.cfg.out_rate, k as u8, *name);
                        }
                    });
                setting_toggle(ui, &mut s.cfg.interlaced, "Interlaced");
            });
            ui.end_row();
            ui.label(tr(ui, "Output Format:"));
            ui.label(
                RichText::new(s.cfg.format_label()).color(Color32::from_rgb(0x3c, 0xe0, 0x50)),
            )
            .on_hover_text(format!(
                "Recordings use {w}x{h} at {:.3} frames/s",
                s.cfg.frame_rate()
            ));
            ui.end_row();
            ui.label(tr(ui, "Input Size:"));
            let cur = format!("{}x{}", s.cfg.input_w as u32, s.cfg.input_h as u32);
            egui::ComboBox::from_id_salt("inputsize")
                .selected_text(cur)
                .show_ui(ui, |ui| {
                    for (w, h) in [
                        (160.0, 120.0),
                        (184.0, 138.0),
                        (208.0, 156.0),
                        (240.0, 180.0),
                        (280.0, 210.0),
                        (320.0, 240.0),
                    ] {
                        let sel = s.cfg.input_w == w && s.cfg.input_h == h;
                        if ui
                            .selectable_label(sel, format!("{}x{}", w as u32, h as u32))
                            .clicked()
                        {
                            s.cfg.input_w = w;
                            s.cfg.input_h = h;
                        }
                    }
                });
            ui.end_row();
            ui.label(tr(ui, "Preview Colour:"));
            ui.horizontal(|ui| {
                edit_tally_colour(ui, &mut s.cfg.preview_colour);
                if ui.small_button(tr(ui, "Reset")).clicked() {
                    s.cfg.preview_colour = PREVIEW;
                }
            });
            ui.end_row();
            ui.label(tr(ui, "Output Colour:"));
            ui.horizontal(|ui| {
                edit_tally_colour(ui, &mut s.cfg.output_colour);
                if ui.small_button(tr(ui, "Reset")).clicked() {
                    s.cfg.output_colour = OUTPUT;
                }
            });
            ui.end_row();
            ui.label(tr(ui, "Theme:"));
            let cur_theme_label = if s.cfg.theme == InterfaceTheme::Classic {
                tr(ui, "Classic (Legacy)")
            } else {
                s.cfg.theme_cfg.preset.label()
            };
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("modern-theme-preset")
                    .selected_text(cur_theme_label)
                    .show_ui(ui, |ui| {
                        for preset in crate::ui::theme::ThemePreset::ALL {
                            let selected = s.cfg.theme != InterfaceTheme::Classic
                                && s.cfg.theme_cfg.preset == preset;
                            if ui.selectable_label(selected, preset.label()).clicked() {
                                s.cfg.theme = InterfaceTheme::Modern;
                                s.cfg.theme_cfg.preset = preset;
                            }
                        }
                        ui.separator();
                        if ui
                            .selectable_label(
                                s.cfg.theme == InterfaceTheme::Classic,
                                tr(ui, "Classic (Legacy)"),
                            )
                            .clicked()
                        {
                            s.cfg.theme = InterfaceTheme::Classic;
                        }
                    });
                if ui.small_button(tr(ui, "Reset to Default")).clicked() {
                    s.cfg.theme = InterfaceTheme::Modern;
                    s.cfg.theme_cfg = crate::ui::theme::ThemeConfig::default();
                }
            });
            ui.end_row();
            ui.label(tr(ui, "Motion Level:"));
            let tokens = s.cfg.theme_cfg.preset.tokens();
            ui.horizontal(|ui| {
                for motion in crate::ui::theme::MotionLevel::ALL {
                    if crate::ui::widgets::pill_button(
                        ui,
                        &tokens,
                        motion.label(),
                        s.cfg.theme_cfg.motion == motion,
                    )
                    .clicked()
                    {
                        s.cfg.theme_cfg.motion = motion;
                    }
                }
            });
            ui.end_row();
        });
}

/// Display: source and monitor of the two Fullscreen outputs.
pub(super) fn display_fullscreen(ui: &mut egui::Ui, s: &mut Switcher) {
    let fullscreen_tab = ui.id().with("fullscreen-tab");
    let mut slot = ui
        .data(|data| data.get_temp::<usize>(fullscreen_tab))
        .unwrap_or(0);
    ui.horizontal(|ui| {
        for index in 0..2 {
            ui.selectable_value(&mut slot, index, format!("Fullscreen {}", index + 1));
        }
    });
    ui.data_mut(|data| data.insert_temp(fullscreen_tab, slot));
    let mons = screens();
    let choices = src_choices(s, true);
    ui.push_id(("fullscreen-settings", slot), |ui| {
            egui::Grid::new("set-fs").num_columns(2).spacing([12.0, 6.0]).show(ui, |ui| {
                ui.label(tr(ui, "Source"));
                let label = src_name(s, s.cfg.fs_source[slot]);
                egui::ComboBox::from_id_salt("source").width(235.0).selected_text(label).show_ui(ui, |ui| {
                    for (value, name) in &choices {
                        ui.selectable_value(&mut s.cfg.fs_source[slot], *value, name);
                    }
                });
                ui.end_row();
                ui.label(tr(ui, "Monitor"));
                let current = fullscreen_display(s.cfg.fs_display[slot], mons.len());
                let label = |k: usize| format!("Screen {} · {}×{}{}", k + 1, mons[k][2], mons[k][3],
                    if k == 0 { " (main)" } else { "" });
                egui::ComboBox::from_id_salt("monitor").width(235.0).selected_text(label(current)).show_ui(ui, |ui| {
                    for index in 0..mons.len() {
                        if ui.selectable_label(index == current, label(index)).clicked() {
                            let other = 1 - slot;
                            if s.fullscreen[slot] && s.fullscreen[other]
                                && fullscreen_display(s.cfg.fs_display[other], mons.len()) == index
                            {
                                s.notice("This monitor is already used by the other Fullscreen output");
                            } else {
                                s.cfg.fs_display[slot] = index;
                            }
                        }
                    }
                });
                ui.end_row();
            });
            ui.horizontal(|ui| {
                setting_toggle(ui, &mut s.cfg.fs_overlays[slot], "Overlays");
                let action = if s.fullscreen[slot] { "Turn off" } else { "Turn on" };
                if ui.button(action).clicked() { toggle_fullscreen(s, slot); }
            });
    });
    ui.separator();
    setting_toggle(ui, &mut s.cfg.input_numbers, "Show Input Numbers");
    setting_toggle(ui, &mut s.cfg.production_clock, "Show Production Clocks");
    crate::production_clock::settings(ui, &mut s.cfg.production_clocks);
    ui.separator();
    ui.label(RichText::new("Transition Display:").strong());
    ui.horizontal_wrapped(|ui| {
        setting_toggle(ui, &mut s.cfg.show_quickplay, "QuickPlay");
        setting_toggle(ui, &mut s.cfg.show_trans24, "Transitions 2-4");
        setting_toggle(ui, &mut s.cfg.show_ftb, "FTB");
        setting_toggle(ui, &mut s.cfg.show_tbar, "T-Bar");
        setting_toggle(ui, &mut s.cfg.show_overlays, "Overlay");
    });
}
