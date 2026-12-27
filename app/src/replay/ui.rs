//! Replay controller windows and the compact Replay strip.
use crate::*;

pub(crate) const REPLAY_STRIP_WIDTH: f32 = 58.0;

pub(crate) fn replay_strip(ui: &mut egui::Ui, s: &mut Switcher, t: f64) {
    ui.spacing_mut().item_spacing = Vec2::new(2.0, 4.0);
    ui.spacing_mut().button_padding = Vec2::new(4.0, 1.0);
    ui.set_width(REPLAY_STRIP_WIDTH);
    let writable = !s.replay_session.is_empty() && !s.replay_read_only;
    let rec_btn = egui::Button::new(RichText::new("REC").strong().color(Color32::WHITE))
        .fill(if s.replay_arm { ACTIVE_RED } else { BTN_DARK })
        .min_size(Vec2::new(48.0, 20.0));
    let rec_resp = ui
        .add_enabled(writable, rec_btn)
        .on_hover_text(tr(ui, "Record Replay"));
    if (if writable {
        rec_resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        rec_resp
    })
    .clicked()
    {
        let command = if s.replay_arm {
            "ReplayStopRecording"
        } else {
            "ReplayStartRecording"
        };
        if let Err(error) = s.perform_action(command, t) {
            s.notice(&error);
        }
    }
    for seconds in [5, 10] {
        let button = egui::Button::new(format!("−{seconds}s")).min_size(Vec2::new(48.0, 20.0));
        let resp = ui
            .add_enabled(s.replay_arm, button)
            .on_hover_text(tr(ui, "Mark last seconds"));
        if (if s.replay_arm {
            resp.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            resp
        })
        .clicked()
        {
            s.replay_command = Some(replay::Action::MarkLast(seconds * 1000));
        }
    }
    let play = egui::Button::new("▶").min_size(Vec2::new(48.0, 20.0));
    let has_events = !s.replay_events.is_empty();
    let play_resp = ui
        .add_enabled(has_events, play)
        .on_hover_text(tr(ui, "Play last event to Program"));
    if (if has_events {
        play_resp.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        play_resp
    })
    .clicked()
    {
        s.replay_channel = 0;
        if let Err(error) = s.perform_action("ReplayPlayLast", t) {
            s.notice(&error);
        }
    }
    ui.add(
        egui::DragValue::new(&mut s.replay_speed[0])
            .range(0..=100)
            .suffix("%"),
    )
    .on_hover_text(tr(ui, "Replay A speed"));
    if ui
        .button(tr(ui, "Setup"))
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .clicked()
    {
        s.replay_setup_open = true;
    }
}

pub(crate) fn draw_replay_camera(
    painter: &egui::Painter,
    rect: egui::Rect,
    s: &Switcher,
    t: f64,
    source: u32,
) {
    painter.rect_filled(rect, 0.0, Color32::BLACK);
    draw_src(painter, rect, s, t, source, false);
}

fn setup_card(ui: &mut egui::Ui, add_contents: impl FnOnce(&mut egui::Ui)) {
    let border = ui.visuals().widgets.noninteractive.bg_stroke.color;
    egui::Frame::new()
        .fill(ui.visuals().extreme_bg_color.gamma_multiply(0.85))
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add_contents(ui);
        });
    ui.add_space(8.0);
}

fn step_heading(ui: &mut egui::Ui, step: &str, title: &str, badge: Option<(&str, Color32)>) {
    ui.horizontal(|ui| {
        let accent = Color32::from_rgb(0x3b, 0x82, 0xf6);
        egui::Frame::new()
            .fill(Color32::from_rgba_unmultiplied(0x3b, 0x82, 0xf6, 40))
            .corner_radius(4.0)
            .inner_margin(egui::Margin::symmetric(6, 1))
            .show(ui, |ui| {
                ui.label(RichText::new(step).strong().size(11.0).color(accent));
            });
        ui.label(
            RichText::new(title)
                .strong()
                .size(12.5)
                .color(Color32::WHITE),
        );
        if let Some((text, col)) = badge {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(
                        col.r(),
                        col.g(),
                        col.b(),
                        34,
                    ))
                    .stroke(Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(col.r(), col.g(), col.b(), 110),
                    ))
                    .corner_radius(4.0)
                    .inner_margin(egui::Margin::symmetric(6, 1))
                    .show(ui, |ui| {
                        ui.label(RichText::new(text).strong().size(10.0).color(col));
                    });
            });
        }
    });
    ui.add_space(6.0);
}

pub(crate) fn replay_windows(ctx: &egui::Context, s: &mut Switcher, t: f64) {
    if s.replay_setup_open {
        let choices: Vec<_> = std::iter::once((MV_AUTO, "Off".into()))
            .chain(std::iter::once((SRC_OUTPUT, "Program".into())))
            .chain(
                s.inputs
                    .iter()
                    .filter(|input| !matches!(input.kind, Kind::Replay { .. }))
                    .map(|input| (input.id + 1, input.title.clone())),
            )
            .collect();
        let active_cams = s
            .replay_angles
            .iter()
            .filter(|&&source| source != MV_AUTO)
            .count();
        let has_session = !s.replay_session.is_empty();
        let green = Color32::from_rgb(0x10, 0xb9, 0x81);
        let amber = Color32::from_rgb(0xf5, 0x9e, 0x0b);
        let blue = Color32::from_rgb(0x3b, 0x82, 0xf6);

        let mut close_clicked = false;
        let screen = ctx.screen_rect();
        let win_w = (screen.width() - 48.0).clamp(480.0, 620.0);
        let scroll_h = (screen.height() - 180.0).clamp(240.0, 440.0);
        egui::Window::new(locale::text(ctx, "Instant Replay Setup"))
            .id(egui::Id::new("Instant Replay Setup"))
            .open(&mut s.replay_setup_open)
            .collapsible(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .fixed_size([win_w, (scroll_h + 100.0).min(screen.height() - 60.0)])
            .constrain(true)
            .show(ctx, |ui| {
                let inner_w = (win_w - 28.0).max(420.0);
                ui.set_width(inner_w);
                // Friendly top status banner explaining the 3-step setup at a glance.
                let (state_text, state_col, hint_text) = if s.replay_arm {
                    ("RECORDING", ACTIVE_RED, "Replay is recording. Stop recording before changing session or cameras.")
                } else if has_session {
                    ("SESSION READY", green, "Session is ready. Open the Replay Controller or press REC to start.")
                } else {
                    ("NOT STARTED", amber, "Quick start: 1) Choose a folder  2) Pick cameras  3) Click New Session.")
                };
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(state_col.r(), state_col.g(), state_col.b(), 26))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(state_col.r(), state_col.g(), state_col.b(), 95)))
                    .corner_radius(6.0)
                    .inner_margin(egui::Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(state_text).strong().size(11.0).color(state_col));
                            ui.label(RichText::new("·").color(TEXT_DIM));
                            ui.label(RichText::new(tr(ui, hint_text)).size(11.0).color(TEXT));
                        });
                    });
                ui.add_space(8.0);

                egui::ScrollArea::vertical().max_height(scroll_h).show(ui, |ui| {
                    ui.set_width((inner_w - 10.0).max(400.0));
                    ui.add_enabled_ui(!s.replay_arm, |ui| {
                        // STEP 1: SESSION & FOLDER
                        setup_card(ui, |ui| {
                            let badge = if has_session { Some(("Active", green)) } else { Some(("Required", amber)) };
                            step_heading(ui, "1", tr(ui, "Session & Storage Folder"), badge);
                            let setup = &mut s.replay_setup;
                            ui.horizontal(|ui| {
                                let edit_w = (ui.available_width() - 90.0).max(180.0);
                                ui.add(egui::TextEdit::singleline(&mut setup.folder)
                                    .desired_width(edit_w)
                                    .hint_text(tr(ui, "Choose an empty folder for replay clips…")));
                                if ui.add_sized([82.0, 24.0], egui::Button::new(tr(ui, "Browse…")))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .clicked()
                                {
                                    s.browse_for = 3;
                                    s.browse_req = Some(media::PickKind::Folder);
                                }
                            });
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                if ui.add(egui::Button::new(RichText::new(tr(ui, "New Session")).strong().color(Color32::WHITE))
                                    .fill(blue)
                                    .min_size(Vec2::new(112.0, 26.0)))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(tr(ui, "Create a fresh Replay session in the selected folder"))
                                    .clicked()
                                {
                                    s.replay_load = Some(true);
                                }
                                if ui.add(egui::Button::new(tr(ui, "Open Session"))
                                    .min_size(Vec2::new(112.0, 26.0)))
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(tr(ui, "Load an existing Replay session from the folder"))
                                    .clicked()
                                {
                                    s.replay_load = Some(false);
                                }
                                if has_session {
                                    ui.label(RichText::new(tr(ui, "Recording uses the open session")).size(11.0).color(TEXT_DIM));
                                }
                            });
                        });

                        // STEP 2: CAMERAS
                        let cam_badge_text = format!("{active_cams} active");
                        let cam_badge_col = if active_cams > 0 { green } else { amber };
                        setup_card(ui, |ui| {
                            step_heading(ui, "2", tr(ui, "Cameras to Record"), Some((&cam_badge_text, cam_badge_col)));
                            ui.label(RichText::new(tr(ui, "Choose which inputs or Program output are captured as replay angles.")).size(11.0).color(TEXT_DIM));
                            ui.add_space(4.0);
                            egui::Grid::new("replay-cameras").num_columns(4).spacing([12.0, 6.0]).show(ui, |ui| {
                                for (index, source) in s.replay_angles.iter_mut().enumerate() {
                                    let active = *source != MV_AUTO;
                                    ui.label(RichText::new(format!("Camera {}", index + 1))
                                        .size(11.5)
                                        .color(if active { Color32::WHITE } else { TEXT_DIM }));
                                    let label = choices.iter().find(|(id, _)| id == source).map_or("Unavailable", |(_, label)| label.as_str());
                                    egui::ComboBox::from_id_salt(("replay-angle-source", index)).width(150.0)
                                        .selected_text(label).show_ui(ui, |ui| {
                                            for (value, label) in &choices {
                                                ui.selectable_value(source, *value, label)
                                                    .on_hover_cursor(egui::CursorIcon::PointingHand);
                                            }
                                        });
                                    if index % 2 == 1 { ui.end_row(); }
                                }
                            });
                        });

                        // STEP 3: QUALITY & PLAYBACK
                        let setup = &mut s.replay_setup;
                        let mb = active_cams as u64 * u64::from(setup.mbps) * setup.buffer_seconds / 8;
                        let est_text = format!("~{mb} MB buffer");
                        setup_card(ui, |ui| {
                            step_heading(ui, "3", tr(ui, "Quality & Playback"), Some((&est_text, blue)));
                            egui::Grid::new("replay-quality-grid").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                                ui.label(RichText::new(tr(ui, "Resolution")).size(11.0).color(TEXT_DIM));
                                let size_label = setup.size.map_or("Project size".into(), |[w, h]| format!("{w}×{h}"));
                                egui::ComboBox::from_id_salt("replay-size").width(120.0).selected_text(size_label).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut setup.size, None, "Project size");
                                    for [w, h] in [[1280, 720], [1920, 1080], [3840, 2160]] {
                                        ui.selectable_value(&mut setup.size, Some([w, h]), format!("{w}×{h}"));
                                    }
                                });
                                ui.label(RichText::new(tr(ui, "Frame rate")).size(11.0).color(TEXT_DIM));
                                let rate = setup.fps.map_or("Project FPS".into(), |fps| format!("{fps} fps"));
                                egui::ComboBox::from_id_salt("replay-fps").width(120.0).selected_text(rate).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut setup.fps, None, "Project FPS");
                                    for fps in [25.0, 29.97, 30.0, 50.0, 59.94, 60.0] {
                                        ui.selectable_value(&mut setup.fps, Some(fps), format!("{fps} fps"));
                                    }
                                });
                                ui.end_row();
                                ui.label(RichText::new(tr(ui, "Codec")).size(11.0).color(TEXT_DIM));
                                egui::ComboBox::from_id_salt("replay-codec").width(120.0)
                                    .selected_text(media::RecordFormat::parse(&setup.codec).codec())
                                    .show_ui(ui, |ui| {
                                        for format in [media::RecordFormat::H264, media::RecordFormat::Hevc] {
                                            ui.selectable_value(&mut setup.codec, format.key().to_owned(), format.codec());
                                        }
                                    });
                                ui.label(RichText::new(tr(ui, "Bitrate")).size(11.0).color(TEXT_DIM));
                                ui.add(egui::DragValue::new(&mut setup.mbps).range(1..=100).suffix(" Mbps"));
                                ui.end_row();
                            });
                            ui.add_space(6.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(tr(ui, "Audio")).size(11.0).color(TEXT_DIM));
                                let label = match setup.audio { 0 => "Follow camera".into(), 1 => "Master".into(), n => format!("Camera {}", n - 1) };
                                egui::ComboBox::from_id_salt("replay-audio-source").width(120.0).selected_text(label).show_ui(ui, |ui| {
                                    ui.selectable_value(&mut setup.audio, 0, "Follow camera");
                                    ui.selectable_value(&mut setup.audio, 1, "Master");
                                    for angle in 0..8 {
                                        if s.replay_angles[angle] != MV_AUTO {
                                            ui.selectable_value(&mut setup.audio, angle as u8 + 2, format!("Camera {}", angle + 1));
                                        }
                                    }
                                });
                                ui.add_space(8.0);
                                ui.label(RichText::new(tr(ui, "Transition")).size(11.0).color(TEXT_DIM));
                                ui.add(egui::DragValue::new(&mut setup.transition_ms).range(0..=5000).suffix(" ms"));
                                ui.add_space(8.0);
                                ui.checkbox(&mut setup.match_speed, tr(ui, "Match Replay Speed"));
                            });
                            ui.add_space(4.0);
                            ui.horizontal_wrapped(|ui| {
                                ui.label(RichText::new(tr(ui, "Recording Buffer")).size(11.0).color(TEXT_DIM));
                                ui.add(egui::DragValue::new(&mut setup.buffer_seconds).range(10..=3600).suffix(" s"));
                                ui.add_space(8.0);
                                ui.checkbox(&mut setup.delete_old, tr(ui, "Delete old unmarked video"));
                            });
                        });

                        // ADVANCED OPTIONS (collapsed by default so beginners stay focused)
                        egui::CollapsingHeader::new(RichText::new(tr(ui, "Advanced Options (Encoder, Storage & Camera Sync)")).strong().size(11.5))
                            .default_open(false)
                            .show(ui, |ui| {
                                ui.add_space(4.0);
                                let setup = &mut s.replay_setup;
                                ui.checkbox(&mut setup.hardware_encoding, tr(ui, "Use hardware encoder for Replay"));
                                ui.checkbox(&mut setup.fragmented_mp4, "Play MP4 while recording (FFmpeg)")
                                    .on_hover_text("Records fragmented MP4. Enable before starting the session.");
                                ui.checkbox(&mut setup.direct_capture, tr(ui, "Record cameras from capture"))
                                    .on_hover_text(tr(ui, "Camera angles with no position, layers, colour, key or other picture setting are encoded from the capture thread. Every other angle is still rendered."));
                                ui.checkbox(&mut setup.resume_on_speed, "Resume playback when speed rises above 0%");
                                ui.checkbox(&mut setup.compressed_omt, tr(ui, "Record original OMT video"))
                                    .on_hover_text("Uses source format and embedded audio with Follow camera. Records to MKV.");
                                ui.add_space(4.0);
                                egui::CollapsingHeader::new(tr(ui, "Configure Storage")).show(ui, |ui| {
                                    ui.label(RichText::new(tr(ui, "Leave blank to use the session folder. Changes apply to new recordings.")).size(11.0).color(TEXT_DIM));
                                    for (angle, folder) in setup.camera_folders.iter_mut().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.label(format!("Camera {}", angle + 1));
                                            ui.add(egui::TextEdit::singleline(folder).desired_width(260.0));
                                            if ui.button("Browse…").on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                                                s.browse_for = 4 + angle as u8;
                                                s.browse_req = Some(media::PickKind::Folder);
                                            }
                                        });
                                    }
                                });
                                egui::CollapsingHeader::new(tr(ui, "Camera Sync")).show(ui, |ui| {
                                    ui.label(RichText::new(tr(ui, "Delay a camera whose picture arrives ahead of the others. Applies to playback and export.")).size(11.0).color(TEXT_DIM));
                                    egui::Grid::new("replay-angle-offsets").num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                                        let limit = crate::replay::MAX_ANGLE_OFFSET_MS;
                                        for (angle, offset) in setup.angle_offsets_ms.iter_mut().enumerate() {
                                            ui.label(format!("Camera {}", angle + 1));
                                            ui.add(egui::DragValue::new(offset).range(-limit..=limit).speed(1.0).suffix(" ms"));
                                            if angle % 2 == 1 { ui.end_row(); }
                                        }
                                    });
                                });
                            });
                    });

                    ui.add_space(8.0);
                    setup_card(ui, |ui| {
                        ui.label(RichText::new(tr(ui, "Preview Options")).strong().size(11.5).color(Color32::WHITE));
                        ui.add_space(2.0);
                        let setup = &mut s.replay_setup;
                        setting_toggle(ui, &mut setup.show_live_sources, "Show live sources in Replay A and B in Live mode");
                        setting_toggle(ui, &mut setup.play_to_program, "Play selected event to Program");
                    });
                });

                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    if !s.replay_status.is_empty() {
                        ui.add(egui::Label::new(RichText::new(&s.replay_status).size(11.0).color(TEXT_DIM)).truncate());
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.add(egui::Button::new(tr(ui, "Done")).min_size(Vec2::new(82.0, 26.0)))
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            close_clicked = true;
                        }
                    });
                });
            });
        if close_clicked {
            s.replay_setup_open = false;
        }
    }

    super::controller::replay_controller(ctx, s, t);
}
