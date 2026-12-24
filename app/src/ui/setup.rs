//! Setup dialogs: Recording Setup, Streaming Settings, MultiCorder and PlayList.

use super::*;

/// Setup windows opened by the gear buttons: Recording Setup, Streaming Settings, MultiCorder
/// and PlayList.
pub(crate) fn setup_windows(ctx: &egui::Context, s: &mut Switcher) {
    let folder_line = |ui: &mut egui::Ui, folder: &str| {
        let full = if folder.trim().is_empty() {
            media::storage_folder().display().to_string()
        } else {
            folder.to_string()
        };
        // Long paths keep their end (the folder name) so the button beside them stays visible.
        let chars: Vec<char> = full.chars().collect();
        let shown = if chars.len() > 34 {
            format!("…{}", chars[chars.len() - 33..].iter().collect::<String>())
        } else {
            full.clone()
        };
        ui.label(RichText::new(shown).color(TEXT_DIM))
            .on_hover_text(full);
    };
    let mut changed = false;

    if s.rec_setup {
        let mut open = true;
        let mut ok_clicked = false;
        let mut cancel_clicked = false;
        let max_sz = [
            ctx.screen_rect().width() - 32.0,
            ctx.screen_rect().height() - 48.0,
        ];
        let win_w = (ctx.screen_rect().width() - 48.0).clamp(580.0, 740.0);
        let nav_width = 164.0_f32;
        let body_h = 372.0_f32;

        egui::Window::new(locale::text(ctx, "Recording Setup"))
            .id(egui::Id::new("Recording Setup-v2"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .constrain(true)
            .max_size(max_sz)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(win_w);
                ui.set_max_width(win_w);
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                let tab_id = ui.id().with("recording-slot");
                let mut secondary = ui.data(|d| d.get_temp::<bool>(tab_id)).unwrap_or(false);
                let output_names: Vec<_> = s
                    .cfg
                    .outputs
                    .iter()
                    .enumerate()
                    .map(|(n, route)| format!("Output {} · {}", n + 1, src_name(s, route.source)))
                    .collect();

                // Top header strip: [ 1 ] [ 2 ] tabs + Output selector + Enabled (slot 2)
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for (is_sec, label) in [(false, "1"), (true, "2")] {
                        let active = secondary == is_sec;
                        let fill = if active {
                            crate::ui_kit::NAV_ACTIVE_BG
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
                                egui::Button::new(RichText::new(label).strong().color(fg))
                                    .fill(fill)
                                    .min_size(Vec2::new(56.0, 28.0))
                                    .corner_radius(2.0),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            secondary = is_sec;
                        }
                    }
                    ui.add_space(16.0);
                    let src_ref = if secondary {
                        &mut s.cfg.rec_second_source
                    } else {
                        &mut s.cfg.rec_source
                    };
                    let before_src = *src_ref;
                    egui::ComboBox::from_id_salt("rec-source-top")
                        .width(210.0)
                        .selected_text(&output_names[*src_ref])
                        .show_ui(ui, |ui| {
                            for (index, name) in output_names.iter().enumerate() {
                                ui.selectable_value(src_ref, index, name);
                            }
                        });
                    changed |= *src_ref != before_src;
                    if secondary {
                        ui.add_space(8.0);
                        changed |=
                            setting_toggle(ui, &mut s.cfg.rec_second, "Enabled").changed();
                    }
                });
                ui.data_mut(|d| d.insert_temp(tab_id, secondary));

                ui.add_space(8.0);
                crate::ui_kit::divider(ui);

                // Two-pane body: left dark format sidebar | vertical hairline | right settings pane
                let groups = crate::settings::recording_groups();
                let mut cur_group_idx = {
                    let codec = if secondary {
                        s.cfg.rec_second_codec
                    } else {
                        s.cfg.rec_codec
                    };
                    groups
                        .iter()
                        .position(|(_, list)| list.contains(&codec))
                        .unwrap_or(0)
                };
                let (proj_w, proj_h) = s.cfg.out_dims();
                let proj_fps = s.cfg.frame_rate();

                ui.horizontal_top(|ui| {
                    crate::ui_kit::sidebar_pane(ui, nav_width, body_h, |ui, _nav_h| {
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                        for (idx, (label, formats)) in groups.iter().enumerate() {
                            let is_sel = cur_group_idx == idx;
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(nav_width, 32.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if is_sel {
                                ui.painter()
                                    .rect_filled(rect, 0.0, crate::ui_kit::NAV_ACTIVE_BG);
                            } else if resp.hovered() {
                                ui.painter()
                                    .rect_filled(rect, 0.0, Color32::from_white_alpha(18));
                            }
                            let fg = if is_sel {
                                Color32::WHITE
                            } else {
                                ui.visuals().text_color()
                            };
                            ui.painter().text(
                                egui::pos2(rect.left() + 14.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                *label,
                                egui::FontId::proportional(12.5),
                                fg,
                            );
                            if resp.clicked() && !is_sel {
                                cur_group_idx = idx;
                                let codec = if secondary {
                                    &mut s.cfg.rec_second_codec
                                } else {
                                    &mut s.cfg.rec_codec
                                };
                                if let Some(first) = formats.first() {
                                    *codec = *first;
                                    changed = true;
                                }
                            }
                        }
                    });
                    crate::ui_kit::vertical_divider(ui, body_h);
                    crate::ui_kit::content_pane(
                        ui,
                        win_w,
                        nav_width,
                        body_h,
                        |ui, max_w, max_h| {
                            egui::ScrollArea::vertical()
                                .id_salt(("rec-setup-scroll", secondary))
                                .auto_shrink([false, false])
                                .max_width(max_w)
                                .max_height(max_h)
                                .show(ui, |ui| {
                                    let field_w = (max_w - 130.0).max(200.0);
                                    let name = safe_name(&s.cfg.rec_name);
                                    let (codec, mbps, quality) = if secondary {
                                        (
                                            &mut s.cfg.rec_second_codec,
                                            &mut s.cfg.rec_second_mbps,
                                            &mut s.cfg.rec_second_quality,
                                        )
                                    } else {
                                        (
                                            &mut s.cfg.rec_codec,
                                            &mut s.cfg.rec_mbps,
                                            &mut s.cfg.rec_quality,
                                        )
                                    };
                                    let full_dir = if s.cfg.rec_folder.trim().is_empty() {
                                        media::storage_folder().display().to_string()
                                    } else {
                                        s.cfg.rec_folder.clone()
                                    };
                                    let filename = if secondary {
                                        format!("{name} - 2")
                                    } else {
                                        name.clone()
                                    };

                                    egui::Grid::new("rec-setup-v2")
                                        .num_columns(2)
                                        .spacing([12.0, 9.0])
                                        .show(ui, |ui| {
                                            ui.label(tr(ui, "Filename:"));
                                            ui.vertical(|ui| {
                                                let mut path_preview = format!(
                                                    "{full_dir}\\{}.{}",
                                                    media::recording_name(&filename),
                                                    codec.extension()
                                                );
                                                ui.add(
                                                    egui::TextEdit::singleline(&mut path_preview)
                                                        .desired_width(field_w)
                                                        .interactive(false),
                                                );
                                                ui.horizontal(|ui| {
                                                    ui.with_layout(
                                                        egui::Layout::right_to_left(
                                                            egui::Align::Center,
                                                        ),
                                                        |ui| {
                                                            if ui
                                                                .add(
                                                                    egui::Button::new(tr(
                                                                        ui, "Browse",
                                                                    ))
                                                                    .min_size(Vec2::new(
                                                                        96.0, 24.0,
                                                                    ))
                                                                    .corner_radius(3.0),
                                                                )
                                                                .on_hover_cursor(
                                                                    egui::CursorIcon::PointingHand,
                                                                )
                                                                .clicked()
                                                            {
                                                                s.browse_for = 1;
                                                                s.browse_req =
                                                                    Some(media::PickKind::Folder);
                                                            }
                                                            if !s.cfg.rec_folder.is_empty()
                                                                && ui
                                                                    .small_button(tr(ui, "Default"))
                                                                    .clicked()
                                                            {
                                                                s.cfg.rec_folder.clear();
                                                            }
                                                        },
                                                    );
                                                });
                                            });
                                            ui.end_row();

                                            ui.label(tr(ui, "Name:"));
                                            changed |= ui
                                                .add(
                                                    egui::TextEdit::singleline(&mut s.cfg.rec_name)
                                                        .desired_width(field_w),
                                                )
                                                .changed();
                                            ui.end_row();

                                            ui.label(tr(ui, "Size:"));
                                            ui.label(format!("{proj_w}x{proj_h} (Output)"));
                                            ui.end_row();

                                            ui.label(tr(ui, "Frame Rate:"));
                                            ui.label(format!("{proj_fps:.2}p"));
                                            ui.end_row();

                                            let rate_control = codec.ffmpeg_profile().bitrate;
                                            let quality_ok = matches!(
                                                *codec,
                                                media::RecordFormat::H264
                                                    | media::RecordFormat::Hevc
                                                    | media::RecordFormat::H264Mkv
                                                    | media::RecordFormat::HevcMkv
                                            );
                                            ui.label(tr(ui, "Bit Rate:"));
                                            ui.horizontal(|ui| {
                                                let mut by_quality = *quality > 0 && quality_ok;
                                                egui::ComboBox::from_id_salt(("rec-rate", secondary))
                                                    .width(84.0)
                                                    .selected_text(tr(
                                                        ui,
                                                        if by_quality {
                                                            "Quality"
                                                        } else {
                                                            "Bitrate"
                                                        },
                                                    ))
                                                    .show_ui(ui, |ui| {
                                                        changed |= ui
                                                            .selectable_value(
                                                                &mut by_quality,
                                                                false,
                                                                tr(ui, "Bitrate"),
                                                            )
                                                            .changed();
                                                        changed |= ui
                                                            .add_enabled(
                                                                quality_ok,
                                                                egui::SelectableLabel::new(
                                                                    by_quality,
                                                                    tr(ui, "Quality"),
                                                                ),
                                                            )
                                                            .on_hover_text(tr(
                                                                ui,
                                                                "Constant quality: fewer bits on still scenes, more on busy ones",
                                                            ))
                                                            .clicked()
                                                            .then(|| by_quality = true)
                                                            .is_some();
                                                    });
                                                if by_quality && *quality == 0 {
                                                    *quality = 70;
                                                    changed = true;
                                                }
                                                if !by_quality && *quality != 0 {
                                                    *quality = 0;
                                                    changed = true;
                                                }
                                                if by_quality {
                                                    changed |= ui
                                                        .add(egui::Slider::new(quality, 1..=100))
                                                        .changed();
                                                } else {
                                                    changed |= ui
                                                        .add_enabled(
                                                            rate_control,
                                                            egui::DragValue::new(mbps)
                                                                .range(1..=100)
                                                                .suffix(" Mbps"),
                                                        )
                                                        .changed();
                                                }
                                            });
                                            ui.end_row();

                                            ui.label(tr(ui, "Profile:"));
                                            ui.horizontal(|ui| {
                                                changed |=
                                                    recording_profile(ui, "rec-profile", codec);
                                                ui.add_space(6.0);
                                                changed |= ui
                                                    .checkbox(
                                                        &mut s.cfg.hw_encoder,
                                                        tr(ui, "Use Hardware Encoder"),
                                                    )
                                                    .on_hover_cursor(
                                                        egui::CursorIcon::PointingHand,
                                                    )
                                                    .changed();
                                            });
                                            ui.end_row();

                                            ui.label(tr(ui, "Audio:"));
                                            changed |= setting_toggle(
                                                ui,
                                                &mut s.cfg.record_audio[usize::from(secondary)],
                                                format!(
                                                    "{} · {}",
                                                    codec.audio_codec(),
                                                    tr(ui, "Stereo")
                                                ),
                                            )
                                            .changed();
                                            ui.end_row();

                                            ui.label(tr(ui, "New File Every:"));
                                            ui.horizontal(|ui| {
                                                changed |= new_file_every(
                                                    ui,
                                                    "rec-restart",
                                                    &mut s.cfg.rec_split_min,
                                                );
                                                ui.label(tr(ui, "Minutes"));
                                            });
                                            ui.end_row();
                                        });

                                    ui.add_space(8.0);
                                    let bitrate = s.cfg.rec_codec.ffmpeg_profile().bitrate
                                        && (!s.cfg.rec_second
                                            || s.cfg.rec_second_codec.ffmpeg_profile().bitrate);
                                    let total = s.cfg.rec_mbps
                                        + if s.cfg.rec_second {
                                            s.cfg.rec_second_mbps
                                        } else {
                                            0
                                        };
                                    let folder = if s.cfg.rec_folder.trim().is_empty() {
                                        media::storage_folder()
                                    } else {
                                        std::path::PathBuf::from(s.cfg.rec_folder.trim())
                                    };
                                    crate::disk_speed::show(
                                        ui,
                                        folder,
                                        s.rec.is_some()
                                            || s.multicorder.is_some()
                                            || s.replay_arm,
                                        bitrate.then_some(total),
                                    );
                                    setting_toggle(
                                        ui,
                                        &mut s.cfg.recording_confirm,
                                        "Ask before stopping (Record, External, Stream, MultiCorder)",
                                    );
                                });
                        },
                    );
                });

                // Shared Settings-style footer bar
                crate::ui_kit::footer_bar(ui, win_w, |ui| {
                    if crate::ui_kit::secondary_btn(ui, "Cancel").clicked() {
                        cancel_clicked = true;
                    }
                    if crate::ui_kit::primary_btn(ui, "OK").clicked() {
                        ok_clicked = true;
                    }
                });
            });

        if !open || ok_clicked || cancel_clicked {
            s.rec_setup = false;
        }
        if ok_clicked || (!s.rec_setup && !cancel_clicked) {
            changed = true;
        }
    }

    if s.stream_setup {
        let mut open = true;
        let sources = src_choices(s, true);
        let screen = ctx.screen_rect();
        let win_w = (screen.width() - 48.0).clamp(560.0, 680.0);
        let adv_id = egui::Id::new("stream-setup-advanced-open");
        let log_id = egui::Id::new("stream-setup-status-open");
        let show_key_id = egui::Id::new("stream-setup-show-key");
        let mut adv_open: bool = ctx.data(|d| d.get_temp(adv_id)).unwrap_or(false);
        let mut log_open: bool = ctx.data(|d| d.get_temp(log_id)).unwrap_or(false);
        let mut show_key: bool = ctx.data(|d| d.get_temp(show_key_id)).unwrap_or(false);

        egui::Window::new(locale::text(ctx, "Streaming Settings"))
            .id(egui::Id::new("Streaming Settings-v2"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .constrain(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .max_size([screen.width() - 32.0, screen.height() - 48.0])
            .show(ctx, |ui| {
                ui.set_width(win_w);
                ui.set_max_width(win_w);
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);
                let label_w = 132.0_f32;
                let field_w = (win_w - label_w - 28.0).max(240.0);

                // Top stream slot tabs: [ 1 ] [ 2 ] [ 3 ] ... + active indicator
                ui.horizontal(|ui| {
                    ui.add_space(label_w + 8.0);
                    ui.spacing_mut().item_spacing.x = 6.0;
                    for slot in 0..stream::COUNT {
                        let d = &s.cfg.streams[slot];
                        let live = s.stream_active[slot];
                        let ready = d.enabled && !d.url.trim().is_empty();
                        let is_sel = s.stream_slot == slot;
                        let fill = if is_sel {
                            crate::ui_kit::NAV_ACTIVE_BG
                        } else {
                            ui.visuals().widgets.inactive.weak_bg_fill
                        };
                        let fg = if is_sel {
                            Color32::WHITE
                        } else {
                            ui.visuals().text_color()
                        };
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(50.0, 30.0), Sense::click());
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let bg = if resp.hovered() && !is_sel {
                            Color32::from_white_alpha(26)
                        } else {
                            fill
                        };
                        ui.painter().rect_filled(rect, 2.0, bg);
                        let dot_col = if live {
                            Some(Color32::from_rgb(0xef, 0x44, 0x44))
                        } else if ready {
                            Some(Color32::from_rgb(0x22, 0xc5, 0x5e))
                        } else if !d.enabled {
                            Some(Color32::from_rgb(0x6b, 0x72, 0x80))
                        } else {
                            None
                        };
                        if let Some(dc) = dot_col {
                            let c = egui::pos2(rect.left() + 14.0, rect.center().y);
                            ui.painter().circle_filled(c, 3.5, dc);
                            ui.painter().text(
                                egui::pos2(rect.center().x + 5.0, rect.center().y),
                                egui::Align2::CENTER_CENTER,
                                format!("{}", slot + 1),
                                egui::FontId::proportional(13.0),
                                fg,
                            );
                        } else {
                            ui.painter().text(
                                rect.center(),
                                egui::Align2::CENTER_CENTER,
                                format!("{}", slot + 1),
                                egui::FontId::proportional(13.0),
                                fg,
                            );
                        }
                        if resp.clicked() {
                            s.stream_slot = slot;
                        }
                    }
                });

                let index = s.stream_slot;
                let active = &mut s.stream_active[index];
                let destination = &mut s.cfg.streams[index];
                let mut open_vertical_editor = false;

                if !stream::ffmpeg_available() {
                    let install_cmd = if cfg!(windows) {
                        "winget install Gyan.FFmpeg"
                    } else {
                        "brew install ffmpeg"
                    };
                    egui::Frame::new()
                        .fill(Color32::from_rgba_unmultiplied(0xf5, 0x9e, 0x0b, 28))
                        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0xf5, 0x9e, 0x0b)))
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(egui::Margin::same(8))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(
                                    "FFmpeg not found — required for RTMP / SRT streaming.",
                                )
                                .strong()
                                .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
                            );
                            ui.horizontal(|ui| {
                                ui.code(install_cmd);
                                if ui
                                    .small_button(tr(ui, "Copy"))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    ctx.copy_text(install_cmd.to_owned());
                                }
                                if ui
                                    .small_button(tr(ui, "Re-check"))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    ctx.request_repaint();
                                }
                            });
                        });
                }

                // Active stream toggle (kept clearly visible)
                ui.horizontal(|ui| {
                    ui.add_space(label_w + 8.0);
                    ui.add_enabled_ui(!*active, |ui| {
                        changed |= setting_toggle(
                            ui,
                            &mut destination.enabled,
                            "Enable this stream when clicking Stream",
                        )
                        .changed();
                    });
                    if !destination.enabled {
                        ui.label(
                            RichText::new(tr(ui, "(Saved, skipped when going live)"))
                                .size(11.0)
                                .color(TEXT_DIM),
                        );
                    }
                });

                // Main Destination / URL / Stream Key fields
                let q = usize::from(destination.quality).min(stream::QUALITIES.len() - 1);
                let [rw, rh] = destination.target_resolution();
                ui.add_enabled_ui(!*active, |ui| {
                    egui::Grid::new("stream-setup-main")
                        .num_columns(2)
                        .spacing([12.0, 9.0])
                        .show(ui, |ui| {
                            ui.add_sized(
                                [label_w, 22.0],
                                egui::Label::new(RichText::new(tr(ui, "Destination")).strong()),
                            );
                            let cur = (destination.provider as usize).min(STREAM_DESTS.len() - 1);
                            egui::ComboBox::from_id_salt("stream-dest")
                                .width(field_w)
                                .selected_text(STREAM_DESTS[cur].0)
                                .show_ui(ui, |ui| {
                                    for (k, (name, url)) in STREAM_DESTS.iter().enumerate() {
                                        if ui.selectable_label(k == cur, *name).clicked() {
                                            destination.provider = k as u8;
                                            if !url.is_empty() {
                                                destination.url = url.to_string();
                                            }
                                        }
                                    }
                                });
                            ui.end_row();

                            ui.add_sized(
                                [label_w, 22.0],
                                egui::Label::new(RichText::new("URL").strong()),
                            );
                            ui.add(
                                egui::TextEdit::singleline(&mut destination.url)
                                    .password(destination.provider == 4)
                                    .desired_width(field_w),
                            );
                            ui.end_row();

                            ui.add_sized(
                                [label_w, 22.0],
                                egui::Label::new(
                                    RichText::new(tr(ui, "Stream Name or Key")).strong(),
                                ),
                            );
                            ui.horizontal(|ui| {
                                ui.add_enabled(
                                    !destination.is_srt() && destination.provider != 4,
                                    egui::TextEdit::singleline(&mut destination.key)
                                        .password(!show_key)
                                        .desired_width((field_w - 54.0).max(160.0)),
                                );
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new(if show_key { "Hide" } else { "Show" })
                                                .size(11.0),
                                        )
                                        .min_size(Vec2::new(46.0, 22.0))
                                        .corner_radius(3.0),
                                    )
                                    .on_hover_text(tr(ui, "Show / hide stream key"))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    show_key = !show_key;
                                }
                            });
                            ui.end_row();
                        });
                });

                // Right-aligned Advanced button with vector triangle indicator (no missing glyphs)
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let adv_label = if adv_open {
                            "Hide Advanced"
                        } else {
                            "Advanced"
                        };
                        let adv_fill = if adv_open {
                            crate::ui_kit::NAV_ACTIVE_BG
                        } else {
                            ui.visuals().widgets.inactive.weak_bg_fill
                        };
                        let (rect, resp) =
                            ui.allocate_exact_size(Vec2::new(136.0, 28.0), Sense::click());
                        let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                        let bg = if resp.hovered() && !adv_open {
                            Color32::from_white_alpha(26)
                        } else {
                            adv_fill
                        };
                        ui.painter().rect_filled(rect, 3.0, bg);
                        ui.painter().text(
                            egui::pos2(rect.center().x - 6.0, rect.center().y),
                            egui::Align2::CENTER_CENTER,
                            adv_label,
                            egui::FontId::proportional(12.5),
                            Color32::WHITE,
                        );
                        let ac = egui::pos2(rect.right() - 16.0, rect.center().y);
                        let pts = if adv_open {
                            vec![
                                egui::pos2(ac.x - 4.0, ac.y + 2.0),
                                egui::pos2(ac.x + 4.0, ac.y + 2.0),
                                egui::pos2(ac.x, ac.y - 2.5),
                            ]
                        } else {
                            vec![
                                egui::pos2(ac.x - 4.0, ac.y - 2.0),
                                egui::pos2(ac.x + 4.0, ac.y - 2.0),
                                egui::pos2(ac.x, ac.y + 2.5),
                            ]
                        };
                        ui.painter().add(egui::Shape::convex_polygon(
                            pts,
                            Color32::WHITE,
                            Stroke::NONE,
                        ));
                        if resp.clicked() {
                            adv_open = !adv_open;
                        }
                    });
                });

                // Collapsible Advanced settings panel (all existing options preserved!)
                if adv_open {
                    egui::Frame::new()
                        .fill(Color32::from_rgb(0x14, 0x17, 0x1d))
                        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                        .corner_radius(4.0)
                        .inner_margin(egui::Margin::symmetric(12, 10))
                        .show(ui, |ui| {
                            ui.add_enabled_ui(!*active, |ui| {
                                egui::Grid::new("stream-setup-adv")
                                    .num_columns(2)
                                    .spacing([12.0, 8.0])
                                    .show(ui, |ui| {
                                        ui.label(tr(ui, "Orientation"));
                                        ui.horizontal(|ui| {
                                            ui.selectable_value(
                                                &mut destination.vertical,
                                                false,
                                                tr(ui, "Landscape (16:9)"),
                                            );
                                            ui.selectable_value(
                                                &mut destination.vertical,
                                                true,
                                                tr(ui, "Portrait (9:16)"),
                                            );
                                        });
                                        ui.end_row();
                                        if destination.vertical {
                                            ui.label(tr(ui, "Vertical Mode"));
                                            ui.horizontal(|ui| {
                                                ui.selectable_value(
                                                    &mut destination.custom_vertical,
                                                    false,
                                                    tr(ui, "Auto Crop/Fit"),
                                                );
                                                ui.selectable_value(
                                                    &mut destination.custom_vertical,
                                                    true,
                                                    tr(ui, "Custom Vertical Layout"),
                                                );
                                                if destination.custom_vertical
                                                    && ui
                                                        .button(tr(ui, "Edit Vertical Layout…"))
                                                        .clicked()
                                                {
                                                    open_vertical_editor = true;
                                                }
                                            });
                                            ui.end_row();
                                            if !destination.custom_vertical {
                                                ui.label(tr(ui, "Framing"));
                                                ui.horizontal(|ui| {
                                                    ui.selectable_value(
                                                        &mut destination.vertical_fit,
                                                        0,
                                                        tr(ui, "Fill (Crop 9:16)"),
                                                    );
                                                    ui.selectable_value(
                                                        &mut destination.vertical_fit,
                                                        1,
                                                        tr(ui, "Fit (Letterbox)"),
                                                    );
                                                });
                                                ui.end_row();
                                                if destination.vertical_fit == 0 {
                                                    ui.label(tr(ui, "Crop Position"));
                                                    ui.horizontal(|ui| {
                                                        ui.add(
                                                            egui::Slider::new(
                                                                &mut destination.crop_x,
                                                                -100..=100,
                                                            )
                                                            .suffix("%"),
                                                        );
                                                        if ui
                                                            .small_button(tr(ui, "Center"))
                                                            .clicked()
                                                        {
                                                            destination.crop_x = 0;
                                                        }
                                                    });
                                                    ui.end_row();
                                                }
                                            }
                                        }
                                        ui.label(tr(ui, "Video bitrate"));
                                        ui.horizontal(|ui| {
                                            let mut bitrate = destination
                                                .bitrate
                                                .unwrap_or(stream::QUALITIES[q].2);
                                            if ui
                                                .add(
                                                    egui::DragValue::new(&mut bitrate)
                                                        .range(1..=100)
                                                        .suffix(" Mbps"),
                                                )
                                                .changed()
                                            {
                                                destination.bitrate = Some(bitrate);
                                            }
                                            if ui.small_button(tr(ui, "Preset")).clicked() {
                                                destination.bitrate = None;
                                            }
                                        });
                                        ui.end_row();
                                        ui.label(tr(ui, "Video codec"));
                                        ui.horizontal(|ui| {
                                            ui.selectable_value(
                                                &mut destination.hevc,
                                                false,
                                                "H.264",
                                            );
                                            ui.selectable_value(
                                                &mut destination.hevc,
                                                true,
                                                "H.265 (HEVC)",
                                            );
                                        });
                                        ui.end_row();
                                        ui.label(tr(ui, "Source"));
                                        let label = destination
                                            .direct
                                            .and_then(|id| {
                                                sources.iter().find(|(source, _)| *source == id)
                                            })
                                            .map(|(_, name)| name.clone())
                                            .unwrap_or_else(|| {
                                                format!("Output {}", destination.source + 1)
                                            });
                                        egui::ComboBox::from_id_salt("stream-source")
                                            .selected_text(label)
                                            .show_ui(ui, |ui| {
                                                for channel in 0..OUTPUT_COUNT {
                                                    if ui
                                                        .selectable_label(
                                                            destination.direct.is_none()
                                                                && destination.source == channel,
                                                            format!("Output {}", channel + 1),
                                                        )
                                                        .clicked()
                                                    {
                                                        destination.direct = None;
                                                        destination.source = channel;
                                                    }
                                                }
                                                ui.separator();
                                                for (source, name) in &sources {
                                                    ui.selectable_value(
                                                        &mut destination.direct,
                                                        Some(*source),
                                                        name,
                                                    );
                                                }
                                            });
                                        ui.end_row();
                                        ui.label(tr(ui, "Audio source"));
                                        egui::ComboBox::from_id_salt("stream-audio-source")
                                            .selected_text(tr(
                                                ui,
                                                if destination.source_audio {
                                                    "Selected video source"
                                                } else {
                                                    "Master mix"
                                                },
                                            ))
                                            .show_ui(ui, |ui| {
                                                ui.selectable_value(
                                                    &mut destination.source_audio,
                                                    false,
                                                    tr(ui, "Master mix"),
                                                );
                                                ui.selectable_value(
                                                    &mut destination.source_audio,
                                                    true,
                                                    tr(ui, "Selected video source"),
                                                );
                                            });
                                        ui.end_row();
                                        ui.label(tr(ui, "Encoder"));
                                        setting_toggle(
                                            ui,
                                            &mut destination.hardware,
                                            stream::HARDWARE_ENCODER_LABEL,
                                        );
                                        ui.end_row();
                                    });
                            });
                        });
                }

                if open_vertical_editor {
                    s.vertical_editor_open = true;
                }

                // Quality row + gear shortcut to toggle Advanced
                ui.add_space(4.0);
                ui.add_enabled_ui(!*active, |ui| {
                    ui.horizontal(|ui| {
                        ui.add_sized(
                            [label_w, 22.0],
                            egui::Label::new(RichText::new(tr(ui, "Quality")).strong()),
                        );
                        let codec_lbl = if destination.hevc { "H.265" } else { "H.264" };
                        let br = destination.bitrate.unwrap_or(stream::QUALITIES[q].2);
                        egui::ComboBox::from_id_salt("stream-q")
                            .width((field_w - 40.0).max(200.0))
                            .selected_text(format!(
                                "{codec_lbl} {} ({rw}×{rh}) · {br} Mbps · AAC 128 kbps",
                                stream::QUALITIES[q].0
                            ))
                            .show_ui(ui, |ui| {
                                for (k, (label, [w, h], mbps)) in
                                    stream::QUALITIES.iter().enumerate()
                                {
                                    let (dw, dh) =
                                        if destination.vertical { (h, w) } else { (w, h) };
                                    ui.selectable_value(
                                        &mut destination.quality,
                                        k as u8,
                                        format!("{label} · {dw}×{dh} · {mbps} Mbps"),
                                    );
                                }
                            });
                        if ui
                            .add(
                                egui::Button::new("⚙")
                                    .min_size(Vec2::new(30.0, 24.0))
                                    .corner_radius(3.0),
                            )
                            .on_hover_text(tr(ui, "Advanced stream settings"))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            adv_open = !adv_open;
                        }
                    });
                });

                // Live bitrate editor while streaming is active
                if *active {
                    let cur_mbps = destination.bitrate.unwrap_or(stream::QUALITIES[q].2);
                    let draft_id = ui.make_persistent_id(("stream-live-bitrate", index));
                    let mut draft = ui
                        .data(|d| d.get_temp::<Option<u32>>(draft_id))
                        .unwrap_or(destination.bitrate);
                    let mut draft_mbps = draft.unwrap_or(stream::QUALITIES[q].2);
                    let pending = draft != destination.bitrate;
                    ui.horizontal(|ui| {
                        ui.add_sized([label_w, 22.0], egui::Label::new(tr(ui, "Live bitrate")));
                        if ui
                            .add(
                                egui::DragValue::new(&mut draft_mbps)
                                    .range(1..=100)
                                    .suffix(" Mbps"),
                            )
                            .changed()
                        {
                            draft = Some(draft_mbps);
                        }
                        if ui.small_button(tr(ui, "Preset")).clicked() {
                            draft = None;
                        }
                        if ui
                            .add_enabled(pending, egui::Button::new(tr(ui, "Apply & Restart")))
                            .on_hover_text(
                                "Restarts the FFmpeg encoder (~1 s reconnect) with the new bitrate",
                            )
                            .clicked()
                        {
                            destination.bitrate = draft;
                            changed = true;
                            ui.data_mut(|d| d.remove::<Option<u32>>(draft_id));
                        } else {
                            ui.data_mut(|d| d.insert_temp(draft_id, draft));
                        }
                        if !pending {
                            ui.label(
                                RichText::new(format!("(Active: {cur_mbps} Mbps)"))
                                    .size(11.0)
                                    .color(TEXT_DIM),
                            );
                        }
                    });
                } else {
                    let draft_id = ui.make_persistent_id(("stream-live-bitrate", index));
                    ui.data_mut(|d| d.remove::<Option<u32>>(draft_id));
                }

                // Status row
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [label_w, 22.0],
                        egui::Label::new(RichText::new(tr(ui, "Status")).strong()),
                    );
                    let st = &s.stream_status[index];
                    let display_st = if st.trim().is_empty() {
                        "Idle"
                    } else {
                        st.as_str()
                    };
                    let st_col = if *active {
                        Color32::from_rgb(0x16, 0xa3, 0x4a)
                    } else {
                        TEXT_DIM
                    };
                    ui.label(RichText::new(display_st).color(st_col));
                });

                if log_open {
                    stream_log(ui, &s.stream_logs[index]);
                }

                // Bottom action footer matching screenshot: Start All | Start N | View Status ... Save and Close
                crate::ui_kit::footer_divider(ui);
                let any_live = s.stream_active.iter().any(|x| *x);
                let any_ready = s
                    .cfg
                    .streams
                    .iter()
                    .any(|d| d.enabled && !d.url.trim().is_empty());
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if ui
                        .add_enabled(
                            any_live || any_ready,
                            egui::Button::new(if any_live {
                                tr(ui, "Stop All")
                            } else {
                                tr(ui, "Start All")
                            })
                            .min_size(Vec2::new(104.0, 28.0))
                            .corner_radius(3.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        if any_live {
                            s.stream_active.fill(false);
                        } else {
                            for (act, dst) in s.stream_active.iter_mut().zip(&s.cfg.streams) {
                                if dst.enabled && !dst.url.trim().is_empty() {
                                    *act = true;
                                }
                            }
                        }
                    }
                    let cur_live = s.stream_active[index];
                    let cur_ready = !s.cfg.streams[index].url.trim().is_empty();
                    let slot_btn_lbl = if cur_live {
                        format!("Stop {}", index + 1)
                    } else {
                        format!("Start {}", index + 1)
                    };
                    if ui
                        .add_enabled(
                            cur_live || cur_ready,
                            egui::Button::new(slot_btn_lbl)
                                .min_size(Vec2::new(98.0, 28.0))
                                .corner_radius(3.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        s.stream_active[index] = !cur_live;
                    }
                    if ui
                        .add(
                            egui::Button::new(if log_open {
                                tr(ui, "Hide Status")
                            } else {
                                tr(ui, "View Status")
                            })
                            .min_size(Vec2::new(104.0, 28.0))
                            .corner_radius(3.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        log_open = !log_open;
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(tr(ui, "Save and Close"))
                                        .size(12.0)
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(crate::ui_kit::ACCENT_BLUE)
                                .min_size(Vec2::new(124.0, 28.0))
                                .corner_radius(3.0),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            s.stream_setup = false;
                        }
                    });
                });
            });

        ctx.data_mut(|d| {
            d.insert_temp(adv_id, adv_open);
            d.insert_temp(log_id, log_open);
            d.insert_temp(show_key_id, show_key);
        });
        if !open {
            s.stream_setup = false;
        }
        if !s.stream_setup {
            changed = true;
        }
    }

    if s.vertical_editor_open {
        vertical_layout_window(ctx, s, &mut changed);
    }

    if s.mc_setup {
        let mut open = true;
        let mut ok_clicked = false;
        let mut cancel_clicked = false;
        let t = ctx.input(|i| i.time);
        let max_sz = [
            ctx.screen_rect().width() - 32.0,
            ctx.screen_rect().height() - 48.0,
        ];
        let win_w = (ctx.screen_rect().width() - 48.0).clamp(600.0, 760.0);
        let nav_width = 164.0_f32;
        let body_h = 400.0_f32;

        egui::Window::new("MultiCorder")
            .id(egui::Id::new("MultiCorder-v2"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .constrain(true)
            .max_size(max_sz)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(win_w);
                ui.set_max_width(win_w);
                ui.spacing_mut().item_spacing = Vec2::ZERO;

                let cams: Vec<(u32, String)> = s
                    .inputs
                    .iter()
                    .filter(|i| matches!(i.kind, Kind::Device { .. }))
                    .map(|i| (i.id, format!("{} {}", s.number_of(i.id), i.title)))
                    .collect();
                let running = s.multicorder.is_some();

                // Top bar: Recording Folder path + Browse + Start/Stop status
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    ui.label(RichText::new(tr(ui, "Folder:")).strong());
                    let full_dir = if s.cfg.mc_folder.trim().is_empty() {
                        media::storage_folder().display().to_string()
                    } else {
                        s.cfg.mc_folder.clone()
                    };
                    let mut preview = full_dir;
                    ui.add(
                        egui::TextEdit::singleline(&mut preview)
                            .desired_width((win_w - 290.0).max(180.0))
                            .interactive(false),
                    );
                    if ui
                        .add(
                            egui::Button::new(tr(ui, "Browse"))
                                .min_size(Vec2::new(78.0, 26.0))
                                .corner_radius(3.0),
                        )
                        .on_hover_text(tr(ui, "Change Recording Folder"))
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        s.browse_for = 2;
                        s.browse_req = Some(media::PickKind::Folder);
                    }
                    if !s.cfg.mc_folder.is_empty()
                        && ui
                            .small_button(tr(ui, "Default"))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                    {
                        s.cfg.mc_folder.clear();
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let btn_clicked = if running {
                            crate::ui_kit::danger_btn(ui, "Stop").clicked()
                        } else {
                            crate::ui_kit::primary_btn(ui, "Start").clicked()
                        };
                        if btn_clicked {
                            if running && s.cfg.recording_confirm {
                                s.confirm_stop = Some("MultiCorder");
                            } else {
                                s.multicorder = if running { None } else { Some(t) };
                            }
                        }
                    });
                });

                ui.add_space(8.0);
                crate::ui_kit::divider(ui);

                // Two-pane body matching Recording Setup: dark format sidebar | vertical hairline | settings + sources
                let groups = crate::settings::recording_groups();
                let mut cur_group_idx = groups
                    .iter()
                    .position(|(_, list)| list.contains(&s.cfg.mc_codec))
                    .unwrap_or(0);

                ui.horizontal_top(|ui| {
                    crate::ui_kit::sidebar_pane(ui, nav_width, body_h, |ui, _nav_h| {
                        ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
                        for (idx, (label, formats)) in groups.iter().enumerate() {
                            let is_sel = cur_group_idx == idx;
                            let (rect, resp) =
                                ui.allocate_exact_size(Vec2::new(nav_width, 32.0), Sense::click());
                            let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                            if is_sel {
                                ui.painter()
                                    .rect_filled(rect, 0.0, crate::ui_kit::NAV_ACTIVE_BG);
                            } else if resp.hovered() {
                                ui.painter()
                                    .rect_filled(rect, 0.0, Color32::from_white_alpha(18));
                            }
                            let fg = if is_sel {
                                Color32::WHITE
                            } else {
                                ui.visuals().text_color()
                            };
                            ui.painter().text(
                                egui::pos2(rect.left() + 14.0, rect.center().y),
                                egui::Align2::LEFT_CENTER,
                                *label,
                                egui::FontId::proportional(12.5),
                                fg,
                            );
                            if resp.clicked() && !is_sel {
                                cur_group_idx = idx;
                                if let Some(first) = formats.first() {
                                    s.cfg.mc_codec = *first;
                                    changed = true;
                                }
                            }
                        }
                    });
                    crate::ui_kit::vertical_divider(ui, body_h);
                    crate::ui_kit::content_pane(
                        ui,
                        win_w,
                        nav_width,
                        body_h,
                        |ui, max_w, max_h| {
                            egui::ScrollArea::vertical()
                                .id_salt("mc-setup-scroll")
                                .auto_shrink([false, false])
                                .max_width(max_w)
                                .max_height(max_h)
                                .show(ui, |ui| {
                                    ui.set_max_width((max_w - 14.0).max(240.0));
                                    egui::Grid::new("mc-setup-v2")
                                        .num_columns(2)
                                        .spacing([12.0, 9.0])
                                        .show(ui, |ui| {
                                            ui.label(tr(ui, "Bit Rate:"));
                                            changed |= ui
                                                .add_enabled(
                                                    s.cfg.mc_codec.ffmpeg_profile().bitrate,
                                                    egui::DragValue::new(&mut s.cfg.mc_mbps)
                                                        .range(1..=100)
                                                        .suffix(" Mbps"),
                                                )
                                                .changed();
                                            ui.end_row();

                                            ui.label(tr(ui, "Profile:"));
                                            ui.horizontal(|ui| {
                                                changed |= recording_profile(
                                                    ui,
                                                    "mc-profile",
                                                    &mut s.cfg.mc_codec,
                                                );
                                                ui.add_space(6.0);
                                                changed |= ui
                                                    .checkbox(
                                                        &mut s.cfg.hw_encoder,
                                                        tr(ui, "Use Hardware Encoder"),
                                                    )
                                                    .on_hover_cursor(
                                                        egui::CursorIcon::PointingHand,
                                                    )
                                                    .changed();
                                            });
                                            ui.end_row();

                                            ui.label(tr(ui, "Audio:"));
                                            changed |= setting_toggle(
                                                ui,
                                                &mut s.cfg.record_audio[2],
                                                format!(
                                                    "{} · {}",
                                                    s.cfg.mc_codec.audio_codec(),
                                                    tr(ui, "Stereo")
                                                ),
                                            )
                                            .changed();
                                            ui.end_row();

                                            ui.label(tr(ui, "Audio source:"));
                                            let selected = AUDIO_BUS_GROUPS
                                                .iter()
                                                .find(|(_, mask)| *mask == s.cfg.mc_audio_bus)
                                                .map_or("Source audio", |(name, _)| *name);
                                            egui::ComboBox::from_id_salt("mc-audio-bus")
                                                .selected_text(tr(ui, selected))
                                                .show_ui(ui, |ui| {
                                                    changed |= ui
                                                        .selectable_value(
                                                            &mut s.cfg.mc_audio_bus,
                                                            0,
                                                            tr(ui, "Source audio"),
                                                        )
                                                        .changed();
                                                    for (name, mask) in AUDIO_BUS_GROUPS {
                                                        changed |= ui
                                                            .selectable_value(
                                                                &mut s.cfg.mc_audio_bus,
                                                                mask,
                                                                name,
                                                            )
                                                            .changed();
                                                    }
                                                });
                                            ui.end_row();

                                            ui.label("NDI:");
                                            changed |= ui
                                                .add_enabled_ui(
                                                    !running && ndi::record_tool().is_some(),
                                                    |ui| {
                                                        let mut c = setting_toggle(
                                                            ui,
                                                            &mut s.cfg.mc_ndi_direct,
                                                            tr(ui, "Record original NDI video"),
                                                        )
                                                        .changed();
                                                        if s.cfg.mc_ndi_direct {
                                                            c |= setting_toggle(
                                                                ui,
                                                                &mut s.cfg.mc_ndi_mkv,
                                                                tr(
                                                                    ui,
                                                                    "Save NDI as MKV after recording",
                                                                ),
                                                            )
                                                            .changed();
                                                        }
                                                        c
                                                    },
                                                )
                                                .inner;
                                            ui.end_row();

                                            ui.label("OMT:");
                                            changed |= ui
                                                .add_enabled_ui(!running, |ui| {
                                                    setting_toggle(
                                                        ui,
                                                        &mut s.cfg.mc_omt_direct,
                                                        tr(ui, "Record original OMT video"),
                                                    )
                                                })
                                                .inner
                                                .on_hover_text(
                                                    "Writes VMX1 and source audio to MKV. Codec, audio bus and split do not apply.",
                                                )
                                                .changed();
                                            ui.end_row();

                                            ui.label(tr(ui, "New File Every:"));
                                            ui.horizontal(|ui| {
                                                changed |= new_file_every(
                                                    ui,
                                                    "mc-restart",
                                                    &mut s.cfg.mc_split_min,
                                                );
                                                ui.label(tr(ui, "Minutes"));
                                            });
                                            ui.end_row();
                                        });

                                    ui.add_space(10.0);
                                    crate::ui_kit::divider(ui);
                                    ui.add_space(6.0);
                                    ui.strong(tr(ui, "Inputs & Outputs to Record"));
                                    ui.add_space(4.0);
                                    egui::Grid::new("mc-sources-v2")
                                        .num_columns(2)
                                        .min_col_width(220.0)
                                        .striped(true)
                                        .spacing([10.0, 6.0])
                                        .show(ui, |ui| {
                                            ui.strong(tr(ui, "Input"));
                                            ui.strong(tr(ui, "Folder"));
                                            ui.end_row();
                                            for (id, name) in cams {
                                                let mut on = !s.mc_off.contains(&id);
                                                if setting_toggle(ui, &mut on, name).changed() {
                                                    if on {
                                                        s.mc_off.remove(&id);
                                                    } else {
                                                        s.mc_off.insert(id);
                                                    }
                                                }
                                                folder_line(ui, &s.cfg.mc_folder);
                                                ui.end_row();
                                            }
                                            for channel in 0..OUTPUT_COUNT {
                                                let source =
                                                    src_name(s, s.cfg.outputs[channel].source);
                                                changed |= setting_toggle(
                                                    ui,
                                                    &mut s.cfg.mc_outputs[channel],
                                                    format!("Output {} · {source}", channel + 1),
                                                )
                                                .changed();
                                                folder_line(ui, &s.cfg.mc_folder);
                                                ui.end_row();
                                            }
                                        });
                                });
                        },
                    );
                });

                // Shared Settings-style footer bar
                crate::ui_kit::footer_bar(ui, win_w, |ui| {
                    if crate::ui_kit::secondary_btn(ui, "Cancel").clicked() {
                        cancel_clicked = true;
                    }
                    if crate::ui_kit::primary_btn(ui, "OK").clicked() {
                        ok_clicked = true;
                    }
                });
            });

        if !open || ok_clicked || cancel_clicked {
            s.mc_setup = false;
        }
        if ok_clicked || (!s.mc_setup && !cancel_clicked) {
            changed = true;
        }
    }

    if s.playlist_setup {
        let mut open = true;
        let mut ok_clicked = false;
        let mut cancel_clicked = false;
        let t = ctx.input(|i| i.time);
        let max_sz = [
            ctx.screen_rect().width() - 32.0,
            ctx.screen_rect().height() - 48.0,
        ];
        let win_w = (ctx.screen_rect().width() - 48.0).clamp(520.0, 620.0);

        // UI state for playlist selector, selection, and auto-duration flag.
        let sel_id = egui::Id::new("playlist-selected-id");
        let list_id = egui::Id::new("playlist-names");
        let active_list_id = egui::Id::new("playlist-active-idx");
        let rename_open_id = egui::Id::new("playlist-rename-open");
        let rename_buf_id = egui::Id::new("playlist-rename-buf");
        let auto_dur_id = egui::Id::new("playlist-auto-dur");

        let mut names: Vec<String> = ctx.data_mut(|d| {
            d.get_temp_mut_or_insert_with(list_id, || vec!["Playlist 1".to_owned()])
                .clone()
        });
        if names.is_empty() {
            names.push("Playlist 1".to_owned());
        }
        let mut active_idx: usize = ctx
            .data(|d| d.get_temp(active_list_id))
            .unwrap_or(0)
            .min(names.len() - 1);
        let mut selected_id: Option<u32> = ctx.data(|d| d.get_temp(sel_id)).flatten();
        let mut rename_open: bool = ctx.data(|d| d.get_temp(rename_open_id)).unwrap_or(false);
        let mut rename_buf: String = ctx.data(|d| d.get_temp(rename_buf_id)).unwrap_or_default();
        let mut auto_dur: bool = ctx.data(|d| d.get_temp(auto_dur_id)).unwrap_or(false);

        egui::Window::new(locale::text(ctx, "PlayList"))
            .id(egui::Id::new("PlayList-v2"))
            .open(&mut open)
            .collapsible(false)
            .resizable(false)
            .constrain(true)
            .max_size(max_sz)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(win_w);
                ui.set_max_width(win_w);
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

                // Top row: Playlist dropdown · New · Rename · Delete
                ui.horizontal(|ui| {
                    ui.label(tr(ui, "Playlist:"));
                    egui::ComboBox::from_id_salt("playlist-selector")
                        .width(200.0)
                        .selected_text(&names[active_idx])
                        .show_ui(ui, |ui| {
                            for (i, n) in names.iter().enumerate() {
                                ui.selectable_value(&mut active_idx, i, n);
                            }
                        });
                    if ui
                        .add(
                            egui::Button::new(tr(ui, "New"))
                                .min_size(Vec2::new(64.0, 24.0))
                                .corner_radius(3.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        let next_num = names.len() + 1;
                        names.push(format!("Playlist {next_num}"));
                        active_idx = names.len() - 1;
                    }
                    if ui
                        .add(
                            egui::Button::new(tr(ui, "Rename"))
                                .min_size(Vec2::new(72.0, 24.0))
                                .corner_radius(3.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        rename_open = !rename_open;
                        rename_buf = names[active_idx].clone();
                    }
                    if ui
                        .add_enabled(
                            names.len() > 1,
                            egui::Button::new(tr(ui, "Delete"))
                                .min_size(Vec2::new(68.0, 24.0))
                                .corner_radius(3.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        names.remove(active_idx);
                        active_idx = active_idx.min(names.len().saturating_sub(1));
                        rename_open = false;
                    }
                });

                if rename_open {
                    ui.horizontal(|ui| {
                        ui.label(tr(ui, "Name:"));
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut rename_buf).desired_width(220.0),
                        );
                        if ui.button(tr(ui, "Save")).clicked()
                            || (resp.lost_focus()
                                && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                        {
                            let trimmed = rename_buf.trim();
                            if !trimmed.is_empty() {
                                names[active_idx] = trimmed.to_owned();
                            }
                            rename_open = false;
                        }
                        if ui.button(tr(ui, "Cancel")).clicked() {
                            rename_open = false;
                        }
                    });
                }

                // Build active entries (inputs not excluded via s.playlist_off) and available inputs.
                let entries: Vec<(u32, usize, String, bool)> = s
                    .inputs
                    .iter()
                    .filter(|inp| !s.playlist_off.contains(&inp.id))
                    .map(|inp| (inp.id, s.number_of(inp.id), inp.title.clone(), inp.kind.playable()))
                    .collect();
                let available: Vec<(u32, usize, String)> = s
                    .inputs
                    .iter()
                    .filter(|inp| s.playlist_off.contains(&inp.id))
                    .map(|inp| (inp.id, s.number_of(inp.id), inp.title.clone()))
                    .collect();
                if selected_id.is_some_and(|sid| !entries.iter().any(|(id, ..)| *id == sid)) {
                    selected_id = entries.first().map(|(id, ..)| *id);
                } else if selected_id.is_none() {
                    selected_id = entries.first().map(|(id, ..)| *id);
                }
                let sel_pos = selected_id.and_then(|sid| entries.iter().position(|(id, ..)| *id == sid));

                // Center split: bordered table | Add / Remove / Up / Down buttons.
                let table_w = (win_w - 112.0).max(320.0);
                let table_h = 216.0_f32;
                ui.horizontal_top(|ui| {
                    egui::Frame::new()
                        .fill(ui.visuals().extreme_bg_color)
                        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                        .corner_radius(2.0)
                        .inner_margin(egui::Margin::same(1))
                        .show(ui, |ui| {
                            ui.set_width(table_w);
                            ui.set_height(table_h);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                // Table header
                                let (hdr, _) = ui.allocate_exact_size(
                                    Vec2::new(table_w, 24.0),
                                    Sense::hover(),
                                );
                                ui.painter()
                                    .rect_filled(hdr, 0.0, Color32::from_rgb(0x18, 0x1c, 0x24));
                                let col_num_x = hdr.left() + 8.0;
                                let col_in_x = hdr.left() + 48.0;
                                let col_dur_x = hdr.right() - 108.0;
                                let p = ui.painter();
                                let line_stroke =
                                    Stroke::new(1.0_f32, Color32::from_white_alpha(22));
                                p.text(
                                    egui::pos2(col_num_x, hdr.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    "#",
                                    egui::FontId::proportional(11.5),
                                    Color32::WHITE,
                                );
                                p.text(
                                    egui::pos2(col_in_x, hdr.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    tr(ui, "Input"),
                                    egui::FontId::proportional(11.5),
                                    Color32::WHITE,
                                );
                                p.text(
                                    egui::pos2(col_dur_x, hdr.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    tr(ui, "Duration"),
                                    egui::FontId::proportional(11.5),
                                    Color32::WHITE,
                                );
                                p.line_segment(
                                    [hdr.left_bottom(), hdr.right_bottom()],
                                    line_stroke,
                                );

                                egui::ScrollArea::vertical()
                                    .id_salt("playlist-table-scroll")
                                    .auto_shrink([false, false])
                                    .max_width(table_w)
                                    .max_height(table_h - 24.0)
                                    .show(ui, |ui| {
                                        let row_h = 22.0_f32;
                                        let visible_rows = entries.len().max(8);
                                        for row_idx in 0..visible_rows {
                                            let (rr, resp) = ui.allocate_exact_size(
                                                Vec2::new(table_w, row_h),
                                                Sense::click(),
                                            );
                                            if let Some((id, num, ref title, playable)) =
                                                entries.get(row_idx)
                                            {
                                                let is_sel = selected_id == Some(*id);
                                                let is_on_air = s.output == Some(*id);
                                                if is_sel {
                                                    ui.painter().rect_filled(
                                                        rr,
                                                        0.0,
                                                        Color32::from_rgb(0x28, 0x4d, 0x82),
                                                    );
                                                } else if is_on_air {
                                                    ui.painter().rect_filled(
                                                        rr,
                                                        0.0,
                                                        Color32::from_rgba_unmultiplied(
                                                            0x16, 0xa3, 0x4a, 45,
                                                        ),
                                                    );
                                                } else if resp.hovered() {
                                                    ui.painter().rect_filled(
                                                        rr,
                                                        0.0,
                                                        Color32::from_white_alpha(12),
                                                    );
                                                }
                                                let dur_txt = if auto_dur && *playable {
                                                    "Auto".to_owned()
                                                } else {
                                                    format!("{:.0} s", s.playlist_secs)
                                                };
                                                let p = ui.painter();
                                                p.text(
                                                    egui::pos2(rr.left() + 8.0, rr.center().y),
                                                    egui::Align2::LEFT_CENTER,
                                                    format!("{}", row_idx + 1),
                                                    egui::FontId::proportional(11.5),
                                                    TEXT_DIM,
                                                );
                                                p.text(
                                                    egui::pos2(rr.left() + 48.0, rr.center().y),
                                                    egui::Align2::LEFT_CENTER,
                                                    format!("{num} · {title}"),
                                                    egui::FontId::proportional(11.5),
                                                    Color32::WHITE,
                                                );
                                                p.text(
                                                    egui::pos2(rr.right() - 108.0, rr.center().y),
                                                    egui::Align2::LEFT_CENTER,
                                                    dur_txt,
                                                    egui::FontId::proportional(11.5),
                                                    TEXT_DIM,
                                                );
                                                if resp
                                                    .on_hover_cursor(
                                                        egui::CursorIcon::PointingHand,
                                                    )
                                                    .clicked()
                                                {
                                                    selected_id = Some(*id);
                                                }
                                            }
                                            let p = ui.painter();
                                            p.line_segment(
                                                [rr.left_bottom(), rr.right_bottom()],
                                                line_stroke,
                                            );
                                            p.line_segment(
                                                [
                                                    egui::pos2(rr.left() + 40.0, rr.top()),
                                                    egui::pos2(rr.left() + 40.0, rr.bottom()),
                                                ],
                                                line_stroke,
                                            );
                                            p.line_segment(
                                                [
                                                    egui::pos2(rr.right() - 116.0, rr.top()),
                                                    egui::pos2(rr.right() - 116.0, rr.bottom()),
                                                ],
                                                line_stroke,
                                            );
                                        }
                                    });
                            });
                        });

                    // Right action buttons: Add / Remove / Up / Down
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 6.0;
                        let bw = 96.0_f32;
                        ui.add_enabled_ui(!available.is_empty(), |ui| {
                            ui.menu_button(
                                RichText::new(format!("  {}  ", tr(ui, "Add"))).size(12.0),
                                |ui| {
                                    for (id, num, title) in &available {
                                        if ui.button(format!("{num} · {title}")).clicked() {
                                            s.playlist_off.remove(id);
                                            selected_id = Some(*id);
                                            ui.close_menu();
                                        }
                                    }
                                },
                            );
                        });
                        if ui
                            .add_enabled(
                                selected_id.is_some(),
                                egui::Button::new(tr(ui, "Remove"))
                                    .min_size(Vec2::new(bw, 26.0))
                                    .corner_radius(3.0),
                            )
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            if let Some(sid) = selected_id {
                                s.playlist_off.insert(sid);
                                selected_id = None;
                            }
                        }
                        let can_up = sel_pos.is_some_and(|p| p > 0);
                        if ui
                            .add_enabled(
                                can_up,
                                egui::Button::new("^")
                                    .min_size(Vec2::new(bw, 26.0))
                                    .corner_radius(3.0),
                            )
                            .on_hover_text(tr(ui, "Move up"))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            if let Some(pos) = sel_pos {
                                let a = entries[pos].0;
                                let b = entries[pos - 1].0;
                                if let (Some(ia), Some(ib)) = (
                                    s.inputs.iter().position(|i| i.id == a),
                                    s.inputs.iter().position(|i| i.id == b),
                                ) {
                                    s.inputs.swap(ia, ib);
                                }
                            }
                        }
                        let can_down =
                            sel_pos.is_some_and(|p| p + 1 < entries.len());
                        if ui
                            .add_enabled(
                                can_down,
                                egui::Button::new("v")
                                    .min_size(Vec2::new(bw, 26.0))
                                    .corner_radius(3.0),
                            )
                            .on_hover_text(tr(ui, "Move down"))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            if let Some(pos) = sel_pos {
                                let a = entries[pos].0;
                                let b = entries[pos + 1].0;
                                if let (Some(ia), Some(ib)) = (
                                    s.inputs.iter().position(|i| i.id == a),
                                    s.inputs.iter().position(|i| i.id == b),
                                ) {
                                    s.inputs.swap(ia, ib);
                                }
                            }
                        }
                    });
                });

                // Duration row
                ui.add_space(2.0);
                ui.horizontal(|ui| {
                    ui.add_sized([72.0, 22.0], egui::Label::new(tr(ui, "Duration:")));
                    ui.add_enabled_ui(!auto_dur, |ui| {
                        ui.add(
                            egui::DragValue::new(&mut s.playlist_secs)
                                .range(1.0..=600.0)
                                .speed(1.0),
                        );
                    });
                    ui.label(tr(ui, "seconds"));
                    ui.add_space(14.0);
                    ui.checkbox(&mut auto_dur, tr(ui, "Auto (until it ends)"))
                        .on_hover_cursor(egui::CursorIcon::PointingHand);
                });

                // Transition row
                ui.horizontal(|ui| {
                    ui.add_sized([72.0, 22.0], egui::Label::new(tr(ui, "Transition:")));
                    egui::ComboBox::from_id_salt("playlist-transition-fx")
                        .width(145.0)
                        .selected_text(s.quickplay_effect.name())
                        .show_ui(ui, |ui| {
                            for eff in ALL_EFFECTS {
                                ui.selectable_value(&mut s.quickplay_effect, eff, eff.name());
                            }
                        });
                    ui.add(
                        egui::DragValue::new(&mut s.quickplay_ms)
                            .range(1..=9999)
                            .speed(10.0),
                    );
                    ui.label("ms");
                });

                // Loop checkbox
                ui.horizontal(|ui| {
                    ui.add_space(76.0);
                    ui.checkbox(
                        &mut s.cfg.playlist_loop,
                        tr(ui, "Loop: start again from the first entry after the last"),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                });

                // Playback controls: Start/Stop · Previous · Next
                ui.horizontal(|ui| {
                    ui.add_space(76.0);
                    let running = s.playlist.is_some();
                    if ui
                        .add(
                            egui::Button::new(if running {
                                tr(ui, "Stop")
                            } else {
                                tr(ui, "Start")
                            })
                            .min_size(Vec2::new(88.0, 26.0))
                            .corner_radius(3.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        s.playlist = if running {
                            None
                        } else if !entries.is_empty() {
                            Some(t - s.playlist_secs as f64)
                        } else {
                            None
                        };
                    }
                    if ui
                        .add_enabled(
                            !entries.is_empty(),
                            egui::Button::new(tr(ui, "Previous"))
                                .min_size(Vec2::new(88.0, 26.0))
                                .corner_radius(3.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        if !entries.is_empty() {
                            let cur_i = s
                                .output
                                .and_then(|oid| entries.iter().position(|(id, ..)| *id == oid))
                                .unwrap_or(0);
                            let prev_i = if cur_i == 0 {
                                entries.len() - 1
                            } else {
                                cur_i - 1
                            };
                            let target_id = entries[prev_i].0;
                            let num = s.number_of(target_id);
                            selected_id = Some(target_id);
                            let _ = s.perform_action(&format!("ActiveInput {num}"), t);
                        }
                    }
                    if ui
                        .add_enabled(
                            !entries.is_empty(),
                            egui::Button::new(tr(ui, "Next"))
                                .min_size(Vec2::new(88.0, 26.0))
                                .corner_radius(3.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        if !entries.is_empty() {
                            let cur_i = s
                                .output
                                .and_then(|oid| entries.iter().position(|(id, ..)| *id == oid))
                                .unwrap_or(entries.len() - 1);
                            let next_i = (cur_i + 1) % entries.len();
                            let target_id = entries[next_i].0;
                            let num = s.number_of(target_id);
                            selected_id = Some(target_id);
                            let _ = s.perform_action(&format!("ActiveInput {num}"), t);
                        }
                    }
                });

                // Hint text
                ui.label(
                    RichText::new(tr(
                        ui,
                        "Each input goes to Output with the transition above and stays for its Duration. Auto plays a video, audio or List input until it ends. Taking another input to Output stops the playlist.",
                    ))
                    .size(11.0)
                    .color(TEXT_DIM),
                );

                // Shared Settings-style footer bar
                crate::ui_kit::footer_bar(ui, win_w, |ui| {
                    if crate::ui_kit::secondary_btn(ui, "Cancel").clicked() {
                        cancel_clicked = true;
                    }
                    if crate::ui_kit::primary_btn(ui, "OK").clicked() {
                        ok_clicked = true;
                    }
                });
            });

        ctx.data_mut(|d| {
            d.insert_temp(list_id, names);
            d.insert_temp(active_list_id, active_idx);
            d.insert_temp(sel_id, selected_id);
            d.insert_temp(rename_open_id, rename_open);
            d.insert_temp(rename_buf_id, rename_buf);
            d.insert_temp(auto_dur_id, auto_dur);
        });

        if !open || ok_clicked || cancel_clicked {
            s.playlist_setup = false;
        }
        if ok_clicked || (!s.playlist_setup && !cancel_clicked) {
            changed = true;
        }
    }
    if changed && !(s.rec_setup || s.stream_setup || s.mc_setup || s.playlist_setup) {
        s.save_settings();
    }
    alert_toast(ctx, s);
}
