//! Live Data dialog: built-in Event Countdown Timer, quick Scoreboard,
//! and JSON/CSV/local HTTP Data Sources bound to Title / GT Title inputs.
use crate::*;

pub(crate) fn livedata_window(ctx: &egui::Context, s: &mut Switcher) {
    if !s.livedata.dialog_open {
        return;
    }

    let screen = ctx.screen_rect();
    let win_w = (screen.width() - 48.0).clamp(560.0, 740.0);
    let body_h = (screen.height() - 170.0).clamp(320.0, 440.0);
    let mut open = true;
    let mut close_clicked = false;
    let now = std::time::Instant::now();

    let title_targets: Vec<(u32, String)> = s
        .inputs
        .iter()
        .enumerate()
        .filter(|(_, i)| matches!(i.kind, Kind::Title { .. } | Kind::GtTitle { .. }))
        .map(|(n, i)| (i.id, format!("{} · {}", n + 1, i.title)))
        .collect();

    egui::Window::new(locale::text(ctx, "Live Data & Timer"))
        .id(egui::Id::new("Live Data & Timer"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size([win_w, body_h + 98.0])
        .show(ctx, |ui| {
            let inner_w = (win_w - 28.0).max(500.0);
            ui.set_width(inner_w);

            // Top tab bar
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (idx, icon, label) in [
                    (0u8, crate::ui::icons::Icon::Clock, "Event Timer"),
                    (1u8, crate::ui::icons::Icon::Layers, "Scoreboard"),
                    (
                        2u8,
                        crate::ui::icons::Icon::Folder,
                        "Data Sources (JSON / CSV)",
                    ),
                ] {
                    let active = s.livedata.tab == idx;
                    let fg = if active { Color32::WHITE } else { TEXT_DIM };
                    let fill = if active {
                        Color32::from_rgb(0x25, 0x63, 0xeb)
                    } else {
                        Color32::from_rgb(0x1f, 0x26, 0x32)
                    };
                    let galley = ui.painter().layout_no_wrap(
                        tr(ui, label).to_owned(),
                        egui::FontId::proportional(12.0),
                        fg,
                    );
                    let w = (galley.size().x + 42.0).max(118.0);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    ui.painter().rect_filled(r, 5.0, fill);
                    let icon_r = egui::Rect::from_center_size(
                        egui::pos2(r.left() + 14.0, r.center().y),
                        Vec2::splat(12.5),
                    );
                    crate::ui::icons::paint(ui.painter(), icon_r, icon, fg);
                    ui.painter().galley(
                        egui::pos2(icon_r.right() + 6.0, r.center().y - galley.size().y * 0.5),
                        galley,
                        fg,
                    );
                    if resp.clicked() {
                        s.livedata.tab = idx;
                    }
                }
            });
            ui.add_space(10.0);

            egui::ScrollArea::vertical()
                .id_salt(("livedata-tab", s.livedata.tab))
                .auto_shrink([false, false])
                .max_height(body_h)
                .show(ui, |ui| {
                    ui.set_width((inner_w - 8.0).max(460.0));
                    match s.livedata.tab {
                        0 => draw_timer_tab(ui, s, &title_targets, now),
                        1 => draw_scoreboard_tab(ui, s, &title_targets),
                        _ => draw_sources_tab(ui, s, &title_targets, now),
                    }
                });

            ui.add_space(8.0);
            crate::ui_kit::footer_divider(ui);
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr(
                        ui,
                        "Tip: Web Controller also supports Timer & Scoreboard actions via /api/",
                    ))
                    .size(11.0)
                    .color(TEXT_DIM),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::ui_kit::primary_btn(ui, tr(ui, "Done")).clicked() {
                        close_clicked = true;
                    }
                });
            });
        });

    if !open || close_clicked {
        s.livedata.dialog_open = false;
    }
}

fn title_fields_for(s: &Switcher, input_id: Option<u32>) -> Vec<(String, String)> {
    let Some(id) = input_id else {
        return Vec::new();
    };
    let Some(inp) = s.inputs.iter().find(|i| i.id == id) else {
        return Vec::new();
    };
    match &inp.kind {
        Kind::Title { text, sub } => vec![
            ("Title".to_owned(), text.clone()),
            ("Subtitle".to_owned(), sub.clone()),
        ],
        Kind::GtTitle {
            document: Some(doc),
            texts,
            ..
        } => doc
            .fields
            .iter()
            .map(|(k, def)| (k.clone(), texts.get(k).unwrap_or(def).clone()))
            .collect(),
        _ => Vec::new(),
    }
}

fn pick_best_timer_field(fields: &[(String, String)]) -> Option<String> {
    fields
        .iter()
        .find(|(k, _)| {
            let low = k.to_ascii_lowercase();
            low.contains("time")
                || low.contains("clock")
                || low.contains("count")
                || low.contains("timer")
        })
        .or_else(|| fields.first())
        .map(|(k, _)| k.clone())
}

fn target_picker(
    ui: &mut egui::Ui,
    salt: &str,
    selected: &mut Option<u32>,
    targets: &[(u32, String)],
) {
    let cur = selected
        .and_then(|id| targets.iter().find(|(tid, _)| *tid == id))
        .map(|(_, name)| name.as_str())
        .unwrap_or("None (display only)");
    egui::ComboBox::from_id_salt(salt)
        .width(240.0)
        .selected_text(cur)
        .show_ui(ui, |ui| {
            ui.selectable_value(selected, None, tr(ui, "None (display only)"));
            for (id, name) in targets {
                ui.selectable_value(selected, Some(*id), name);
            }
        });
}

fn draw_timer_tab(
    ui: &mut egui::Ui,
    s: &mut Switcher,
    targets: &[(u32, String)],
    now: std::time::Instant,
) {
    let prev_target = s.livedata.timer.target_input_id;
    let formatted = s.livedata.timer.formatted();
    let is_running = s.livedata.timer.running;
    let is_done = s.livedata.timer.finished();
    let mut push_now = false;
    let accent = if is_done {
        ACTIVE_RED
    } else if is_running {
        Color32::from_rgb(0x10, 0xb9, 0x81)
    } else {
        Color32::from_rgb(0x60, 0xa5, 0xfa)
    };

    egui::Frame::new()
        .fill(Color32::from_rgb(0x10, 0x15, 0x1e))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x32, 0x42)))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(16, 18))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.label(
                    RichText::new(if is_done {
                        "TIME UP"
                    } else if is_running {
                        "RUNNING"
                    } else {
                        "READY"
                    })
                    .strong()
                    .size(11.0)
                    .color(accent),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(formatted)
                        .strong()
                        .size(56.0)
                        .color(Color32::WHITE),
                );
                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    if is_running {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new(tr(ui, "Pause"))
                                        .strong()
                                        .color(Color32::WHITE),
                                )
                                .fill(Color32::from_rgb(0xd9, 0x77, 0x06))
                                .min_size(Vec2::new(96.0, 32.0)),
                            )
                            .clicked()
                        {
                            s.livedata.timer.pause();
                        }
                    } else if ui
                        .add(
                            egui::Button::new(
                                RichText::new(tr(ui, "Start"))
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(Color32::from_rgb(0x10, 0xb9, 0x81))
                            .min_size(Vec2::new(96.0, 32.0)),
                        )
                        .clicked()
                    {
                        s.livedata.timer.start(now);
                        push_now = true;
                    }
                    if crate::ui_kit::secondary_btn(ui, tr(ui, "Reset")).clicked() {
                        s.livedata.timer.reset();
                        push_now = true;
                    }
                    if crate::ui_kit::secondary_btn(ui, "−30s").clicked() {
                        s.livedata.timer.adjust(-30.0);
                        push_now = true;
                    }
                    if crate::ui_kit::secondary_btn(ui, "+30s").clicked() {
                        s.livedata.timer.adjust(30.0);
                        push_now = true;
                    }
                });
            });
        });

    ui.add_space(12.0);
    ui.label(RichText::new(tr(ui, "Quick Presets")).strong().size(12.0));
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
        for (lbl, secs) in [
            ("1 min", 60.0),
            ("5 min", 300.0),
            ("10 min", 600.0),
            ("15 min", 900.0),
            ("30 min", 1800.0),
            ("1 hour", 3600.0),
        ] {
            if crate::ui_kit::secondary_btn(ui, lbl).clicked() {
                s.livedata.timer.set_duration(secs);
                push_now = true;
            }
        }
    });

    ui.add_space(12.0);
    let mut timer_fields = title_fields_for(s, s.livedata.timer.target_input_id);
    if targets.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(tr(
                    ui,
                    "Belum ada input Title. Tambahkan dulu lewat Add Input → Title untuk mengikat timer ke layar.",
                ))
                .size(11.0)
                .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
            )
            .wrap(),
        );
        ui.add_space(6.0);
    }
    egui::Grid::new("timer-cfg")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr(ui, "Mode"));
            ui.checkbox(
                &mut s.livedata.timer.count_up,
                tr(ui, "Count Up (Stopwatch)"),
            );
            ui.end_row();
            ui.label(tr(ui, "Duration (sec)"));
            let mut dur = s.livedata.timer.duration_secs.round() as u32;
            if ui
                .add(egui::DragValue::new(&mut dur).range(0..=86400).suffix(" s"))
                .changed()
            {
                s.livedata.timer.set_duration(f64::from(dur));
                push_now = true;
            }
            ui.end_row();
            ui.label(tr(ui, "Bind to Title"));
            target_picker(
                ui,
                "timer-target",
                &mut s.livedata.timer.target_input_id,
                targets,
            );
            ui.end_row();
            if s.livedata.timer.target_input_id != prev_target {
                timer_fields = title_fields_for(s, s.livedata.timer.target_input_id);
                if let Some(best) = pick_best_timer_field(&timer_fields) {
                    s.livedata.timer.target_field = best;
                    push_now = true;
                }
            }
            ui.label(tr(ui, "Title Field Name"));
            if !timer_fields.is_empty() {
                let cur_val = timer_fields
                    .iter()
                    .find(|(k, _)| k.eq_ignore_ascii_case(s.livedata.timer.target_field.trim()))
                    .map(|(k, v)| format!("{k}  ({v})"))
                    .unwrap_or_else(|| s.livedata.timer.target_field.clone());
                egui::ComboBox::from_id_salt("timer-field-picker")
                    .width(240.0)
                    .selected_text(cur_val)
                    .show_ui(ui, |ui| {
                        for (k, v) in &timer_fields {
                            let lbl = if v.trim().is_empty() {
                                k.clone()
                            } else {
                                format!("{k}  ({v})")
                            };
                            if ui
                                .selectable_value(
                                    &mut s.livedata.timer.target_field,
                                    k.clone(),
                                    lbl,
                                )
                                .clicked()
                            {
                                push_now = true;
                            }
                        }
                    });
            } else {
                ui.add_enabled(
                    s.livedata.timer.target_input_id.is_some(),
                    egui::TextEdit::singleline(&mut s.livedata.timer.target_field)
                        .desired_width(240.0)
                        .hint_text("Pilih Title dulu di atas…"),
                );
            }
            ui.end_row();
        });
    if let Some(target_id) = s.livedata.timer.target_input_id {
        if let Some((_, target_name)) = targets.iter().find(|(id, _)| *id == target_id) {
            let field_name = s.livedata.timer.target_field.trim();
            if !field_name.is_empty() {
                ui.add_space(6.0);
                ui.add(
                    egui::Label::new(
                        RichText::new(format!(
                            "Aktif: Timer akan otomatis mengisi field '{field_name}' pada '{target_name}'"
                        ))
                        .size(11.0)
                        .color(Color32::from_rgb(0x4e, 0xcb, 0xb0)),
                    )
                    .wrap(),
                );
            }
        }
    }
    if push_now {
        if let Some(id) = s.livedata.timer.target_input_id {
            let field = s.livedata.timer.target_field.trim().to_owned();
            let val = s.livedata.timer.formatted();
            if !field.is_empty() {
                s.apply_title_fields(id, &[(field, val)]);
            }
        }
    }
}

fn draw_scoreboard_tab(ui: &mut egui::Ui, s: &mut Switcher, targets: &[(u32, String)]) {
    let half_w = (ui.available_width() - 12.0) * 0.5;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;

        // Home Card
        egui::Frame::new()
            .fill(Color32::from_rgb(0x14, 0x1a, 0x24))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x35, 0x4a)))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::symmetric(12, 12))
            .show(ui, |ui| {
                ui.set_width((half_w - 24.0).max(160.0));
                ui.vertical_centered(|ui| {
                    ui.text_edit_singleline(&mut s.livedata.scoreboard.home_name);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(s.livedata.scoreboard.home_score.to_string())
                            .strong()
                            .size(48.0)
                            .color(Color32::from_rgb(0x60, 0xa5, 0xfa)),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if crate::ui_kit::secondary_btn(ui, "−1").clicked() {
                            s.livedata.scoreboard.home_score =
                                (s.livedata.scoreboard.home_score - 1).max(0);
                        }
                        if crate::ui_kit::primary_btn(ui, "+1").clicked() {
                            s.livedata.scoreboard.home_score += 1;
                        }
                        if crate::ui_kit::secondary_btn(ui, "+2").clicked() {
                            s.livedata.scoreboard.home_score += 2;
                        }
                        if crate::ui_kit::secondary_btn(ui, "+3").clicked() {
                            s.livedata.scoreboard.home_score += 3;
                        }
                    });
                });
            });

        // Away Card
        egui::Frame::new()
            .fill(Color32::from_rgb(0x14, 0x1a, 0x24))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x4a, 0x2c, 0x2c)))
            .corner_radius(8.0)
            .inner_margin(egui::Margin::symmetric(12, 12))
            .show(ui, |ui| {
                ui.set_width((half_w - 24.0).max(160.0));
                ui.vertical_centered(|ui| {
                    ui.text_edit_singleline(&mut s.livedata.scoreboard.away_name);
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(s.livedata.scoreboard.away_score.to_string())
                            .strong()
                            .size(48.0)
                            .color(Color32::from_rgb(0xf8, 0x71, 0x71)),
                    );
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if crate::ui_kit::secondary_btn(ui, "−1").clicked() {
                            s.livedata.scoreboard.away_score =
                                (s.livedata.scoreboard.away_score - 1).max(0);
                        }
                        if crate::ui_kit::primary_btn(ui, "+1").clicked() {
                            s.livedata.scoreboard.away_score += 1;
                        }
                        if crate::ui_kit::secondary_btn(ui, "+2").clicked() {
                            s.livedata.scoreboard.away_score += 2;
                        }
                        if crate::ui_kit::secondary_btn(ui, "+3").clicked() {
                            s.livedata.scoreboard.away_score += 3;
                        }
                    });
                });
            });
    });

    ui.add_space(12.0);
    let sb_fields = title_fields_for(s, s.livedata.scoreboard.target_input_id);
    if targets.is_empty() {
        ui.add(
            egui::Label::new(
                RichText::new(tr(
                    ui,
                    "Belum ada input Title. Tambahkan dulu lewat Add Input → Title untuk mengikat scoreboard ke layar.",
                ))
                .size(11.0)
                .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
            )
            .wrap(),
        );
        ui.add_space(6.0);
    }
    egui::Grid::new("scoreboard-cfg")
        .num_columns(2)
        .spacing([12.0, 8.0])
        .show(ui, |ui| {
            ui.label(tr(ui, "Period / Round"));
            ui.add_sized(
                [160.0, 24.0],
                egui::TextEdit::singleline(&mut s.livedata.scoreboard.period),
            );
            ui.end_row();
            ui.label(tr(ui, "Bind to Title"));
            target_picker(
                ui,
                "score-target",
                &mut s.livedata.scoreboard.target_input_id,
                targets,
            );
            ui.end_row();
        });
    ui.add_space(6.0);
    if !sb_fields.is_empty() {
        let names = sb_fields
            .iter()
            .map(|(k, _)| k.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        ui.add(
            egui::Label::new(
                RichText::new(format!("Field di Title ini: {names}"))
                    .size(11.0)
                    .color(Color32::from_rgb(0x4e, 0xcb, 0xb0)),
            )
            .wrap(),
        );
    }
    ui.add(
        egui::Label::new(
            RichText::new(tr(
                ui,
                "Key yang diisi otomatis Scoreboard: Title / score, home_name, away_name, home_score, away_score, period",
            ))
            .size(11.0)
            .color(TEXT_DIM),
        )
        .wrap(),
    );
    ui.add_space(8.0);
    if crate::ui_kit::secondary_btn(ui, tr(ui, "Reset Scores")).clicked() {
        s.livedata.scoreboard.reset_scores();
    }
}

fn draw_sources_tab(
    ui: &mut egui::Ui,
    s: &mut Switcher,
    targets: &[(u32, String)],
    now: std::time::Instant,
) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr(ui, "Live JSON / CSV / Local HTTP Data Sources"))
                .strong()
                .size(12.5),
        );
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if crate::ui_kit::primary_btn(ui, tr(ui, "+ Add Source")).clicked() {
                let n = s.livedata.sources.len() + 1;
                s.livedata
                    .sources
                    .push(crate::livedata::DataSource::new(format!("Source {n}")));
            }
        });
    });
    ui.add_space(8.0);

    if s.livedata.sources.is_empty() {
        egui::Frame::new()
            .fill(Color32::from_rgb(0x14, 0x18, 0x20))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x30, 0x3d)))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::symmetric(16, 20))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.vertical_centered(|ui| {
                    ui.label(
                        RichText::new(tr(
                            ui,
                            "No data sources configured. Click '+ Add Source' to bind a JSON/CSV file or HTTP URL to a GT Title.",
                        ))
                        .size(11.5)
                        .color(TEXT_DIM),
                    );
                });
            });
        return;
    }

    let source_fields: Vec<Vec<(String, String)>> = s
        .livedata
        .sources
        .iter()
        .map(|src| title_fields_for(s, src.target_input_id))
        .collect();
    let mut remove_idx = None;
    let mut refresh_idx = None;
    for idx in 0..s.livedata.sources.len() {
        let src = &mut s.livedata.sources[idx];
        let bound_fields = &source_fields[idx];
        egui::Frame::new()
            .fill(Color32::from_rgb(0x14, 0x18, 0x20))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x30, 0x3d)))
            .corner_radius(6.0)
            .inner_margin(egui::Margin::symmetric(10, 8))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.checkbox(&mut src.enabled, "");
                    ui.add_sized([120.0, 22.0], egui::TextEdit::singleline(&mut src.name));
                    ui.label(RichText::new(&src.status).size(11.0).color(TEXT_DIM));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("×").on_hover_text(tr(ui, "Remove")).clicked() {
                            remove_idx = Some(idx);
                        }
                        if crate::ui_kit::secondary_btn(ui, tr(ui, "Refresh")).clicked() {
                            refresh_idx = Some(idx);
                        }
                    });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr(ui, "File / URL")).size(11.5));
                    ui.add_sized(
                        [(ui.available_width() - 80.0).max(160.0), 22.0],
                        egui::TextEdit::singleline(&mut src.location)
                            .hint_text("C:\\data\\score.json or http://127.0.0.1:8000/data.json"),
                    );
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new(tr(ui, "Interval")).size(11.5));
                    ui.add(
                        egui::DragValue::new(&mut src.interval_secs)
                            .range(1..=300)
                            .suffix(" s"),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new(tr(ui, "Title")).size(11.5));
                    target_picker(
                        ui,
                        &format!("ds-target-{idx}"),
                        &mut src.target_input_id,
                        targets,
                    );
                });
                if !bound_fields.is_empty() {
                    let names = bound_fields
                        .iter()
                        .map(|(k, _)| k.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let sample_pairs = bound_fields
                        .iter()
                        .take(2)
                        .enumerate()
                        .map(|(i, (k, v))| {
                            let sample_val = if v.trim().is_empty() {
                                if i == 0 {
                                    "Judul Baru"
                                } else {
                                    "05:00"
                                }
                            } else {
                                v.trim()
                            };
                            format!(
                                "{}: {}",
                                serde_json::to_string(k).unwrap_or_default(),
                                serde_json::to_string(sample_val).unwrap_or_default()
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(", ");
                    ui.add_space(4.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Field tersedia di Title: {names}"))
                                .size(10.5)
                                .color(Color32::from_rgb(0x4e, 0xcb, 0xb0)),
                        )
                        .wrap(),
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new(format!("Contoh JSON: {{{sample_pairs}}}"))
                                .size(10.0)
                                .color(TEXT_DIM),
                        )
                        .wrap(),
                    );
                }
                if !src.values.is_empty() {
                    ui.add_space(4.0);
                    let preview: String = src
                        .values
                        .iter()
                        .take(6)
                        .map(|(k, v)| format!("{k}={v}"))
                        .collect::<Vec<_>>()
                        .join("  ·  ");
                    ui.add(
                        egui::Label::new(RichText::new(preview).size(10.5).color(TEXT_DIM)).wrap(),
                    );
                }
            });
        ui.add_space(6.0);
    }

    if let Some(idx) = refresh_idx {
        s.livedata.poll_source(idx, now);
    }
    if let Some(idx) = remove_idx {
        s.livedata.sources.remove(idx);
    }
}
