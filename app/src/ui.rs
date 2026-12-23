//! Shared widgets and the application dialogs.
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
        let max_sz = [
            ctx.screen_rect().width() - 32.0,
            ctx.screen_rect().height() - 48.0,
        ];
        egui::Window::new(locale::text(ctx, "Recording Setup")).id(egui::Id::new("Recording Setup")).open(&mut open).collapsible(false).resizable(true)
            .constrain(true).max_size(max_sz)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).default_width(600.0).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
            let tab_id = ui.id().with("recording-slot");
            let mut secondary = ui.data(|d| d.get_temp::<bool>(tab_id)).unwrap_or(false);
            ui.horizontal(|ui| {
                ui.selectable_value(&mut secondary, false, tr(ui, "Recording 1"));
                ui.selectable_value(&mut secondary, true, tr(ui, "Recording 2"));
                if secondary {
                    changed |= setting_toggle(ui, &mut s.cfg.rec_second, "Enabled").changed();
                }
            });
            ui.data_mut(|d| d.insert_temp(tab_id, secondary));
            let codec = if secondary { &mut s.cfg.rec_second_codec } else { &mut s.cfg.rec_codec };
            changed |= recording_format_tabs(ui, codec);
            ui.separator();
            let output_names: Vec<_> = s.cfg.outputs.iter().enumerate()
                .map(|(n, route)| format!("Output {} · {}", n + 1, src_name(s, route.source))).collect();
            let name = safe_name(&s.cfg.rec_name);
            egui::Grid::new("rec-setup").num_columns(2).spacing([8.0, 8.0]).show(ui, |ui| {
                ui.label(tr(ui, "Filename:"));
                ui.horizontal(|ui| {
                    folder_line(ui, &s.cfg.rec_folder);
                    if ui.button(tr(ui, "Browse")).clicked() {
                        s.browse_for = 1;
                        s.browse_req = Some(media::PickKind::Folder);
                    }
                    if !s.cfg.rec_folder.is_empty() && ui.small_button(tr(ui, "Default")).clicked() {
                        s.cfg.rec_folder.clear();
                    }
                });
                ui.end_row();
                ui.label(tr(ui, "Name:"));
                changed |= ui.add(egui::TextEdit::singleline(&mut s.cfg.rec_name).desired_width(200.0)).changed();
                ui.end_row();
                ui.label("");
                let (source, codec, mbps, quality) = if secondary {
                    (&mut s.cfg.rec_second_source, &mut s.cfg.rec_second_codec, &mut s.cfg.rec_second_mbps, &mut s.cfg.rec_second_quality)
                } else {
                    (&mut s.cfg.rec_source, &mut s.cfg.rec_codec, &mut s.cfg.rec_mbps, &mut s.cfg.rec_quality)
                };
                let filename = if secondary { format!("{name} - 2") } else { name.clone() };
                ui.label(RichText::new(format!("{}.{}", media::recording_name(&filename), codec.extension())).size(11.0).color(TEXT_DIM));
                ui.end_row();
                ui.label(tr(ui, "Source:"));
                let before = *source;
                egui::ComboBox::from_id_salt("rec-source").width(240.0)
                    .selected_text(&output_names[*source]).show_ui(ui, |ui| {
                        for (index, name) in output_names.iter().enumerate() {
                            ui.selectable_value(source, index, name);
                        }
                    });
                changed |= *source != before;
                ui.end_row();
                ui.label(tr(ui, "Video codec"));
                changed |= recording_profile(ui, "rec-profile", codec);
                ui.end_row();
                let rate_control = codec.ffmpeg_profile().bitrate;
                // Constant quality exists for H.264 and HEVC files; other formats keep the bit rate.
                let quality_ok = matches!(*codec, media::RecordFormat::H264 | media::RecordFormat::Hevc
                    | media::RecordFormat::H264Mkv | media::RecordFormat::HevcMkv);
                ui.label(tr(ui, "Video rate"));
                ui.horizontal(|ui| {
                    let mut by_quality = *quality > 0 && quality_ok;
                    egui::ComboBox::from_id_salt(("rec-rate", secondary)).width(80.0)
                        .selected_text(tr(ui, if by_quality { "Quality" } else { "Bitrate" })).show_ui(ui, |ui| {
                            changed |= ui.selectable_value(&mut by_quality, false, tr(ui, "Bitrate")).changed();
                            changed |= ui.add_enabled(quality_ok, egui::SelectableLabel::new(by_quality, tr(ui, "Quality")))
                                .on_hover_text(tr(ui, "Constant quality: fewer bits on still scenes, more on busy ones")).clicked()
                                .then(|| by_quality = true).is_some();
                        });
                    if by_quality && *quality == 0 { *quality = 70; changed = true; }
                    if !by_quality && *quality != 0 { *quality = 0; changed = true; }
                    if by_quality {
                        changed |= ui.add(egui::Slider::new(quality, 1..=100)).changed();
                    } else {
                        changed |= ui.add_enabled(rate_control, egui::DragValue::new(mbps).range(1..=100).suffix(" Mbps")).changed();
                    }
                });
                ui.end_row();
                ui.label(tr(ui, "Audio track"));
                changed |= setting_toggle(ui, &mut s.cfg.record_audio[usize::from(secondary)],
                    format!("{} · {}", codec.audio_codec(), tr(ui, "Stereo"))).changed();
                ui.end_row();
                ui.label(tr(ui, "New File Every:"));
                ui.horizontal(|ui| {
                    changed |= new_file_every(ui, "rec-restart", &mut s.cfg.rec_split_min);
                    ui.label(tr(ui, "Minutes"));
                });
                ui.end_row();
            });
            let bitrate = s.cfg.rec_codec.ffmpeg_profile().bitrate
                && (!s.cfg.rec_second || s.cfg.rec_second_codec.ffmpeg_profile().bitrate);
            let total = s.cfg.rec_mbps + if s.cfg.rec_second { s.cfg.rec_second_mbps } else { 0 };
            let folder = if s.cfg.rec_folder.trim().is_empty() { media::storage_folder() }
                else { std::path::PathBuf::from(s.cfg.rec_folder.trim()) };
            crate::disk_speed::show(ui, folder, s.rec.is_some() || s.multicorder.is_some() || s.replay_arm,
                bitrate.then_some(total));
            setting_toggle(ui, &mut s.cfg.recording_confirm, "Ask before stopping (Display confirmation for Record, External, Stream and MultiCorder buttons)");
            ui.label(RichText::new(tr(ui, "Both slots share the folder and split interval.")).size(11.0).color(TEXT_DIM));
            ui.horizontal(|ui| {
                if ui.button("  OK  ").clicked() {
                    s.rec_setup = false;
                }
            });
        });
        if !open {
            s.rec_setup = false;
        }
        if !s.rec_setup {
            changed = true;
        }
    }

    if s.stream_setup {
        let mut open = true;
        let sources = src_choices(s, true);
        let screen = ctx.screen_rect();
        egui::Window::new(locale::text(ctx, "Streaming Settings"))
            .id(egui::Id::new("Streaming Settings"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .constrain(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(620.0)
            .max_size([screen.width() - 32.0, screen.height() - 48.0])
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                ui.horizontal(|ui| {
                    for slot in 0..stream::COUNT {
                        let d = &s.cfg.streams[slot];
                        let live = s.stream_active[slot];
                        let ready = d.enabled && !d.url.trim().is_empty();
                        let label = if live {
                            format!("● Stream {}", slot + 1)
                        } else if ready {
                            format!("✓ Stream {}", slot + 1)
                        } else if !d.enabled {
                            format!("○ Stream {}", slot + 1)
                        } else {
                            format!("Stream {}", slot + 1)
                        };
                        ui.selectable_value(&mut s.stream_slot, slot, label)
                            .on_hover_cursor(egui::CursorIcon::PointingHand);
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
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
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
                ui.separator();
                ui.add_enabled_ui(!*active, |ui| {
                    egui::Grid::new("stream-setup")
                        .num_columns(2)
                        .spacing([8.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(tr(ui, "Destination"));
                            let cur = (destination.provider as usize).min(STREAM_DESTS.len() - 1);
                            egui::ComboBox::from_id_salt("stream-dest")
                                .width(240.0)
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
                            ui.label("URL");
                            ui.add(
                                egui::TextEdit::singleline(&mut destination.url)
                                    .password(destination.provider == 4)
                                    .desired_width(320.0),
                            );
                            ui.end_row();
                            ui.label(tr(ui, "Stream Name or Key"));
                            ui.add_enabled(
                                !destination.is_srt() && destination.provider != 4,
                                egui::TextEdit::singleline(&mut destination.key)
                                    .password(true)
                                    .desired_width(320.0),
                            );
                            ui.end_row();
                            ui.label(tr(ui, "Resolution"));
                            let q =
                                usize::from(destination.quality).min(stream::QUALITIES.len() - 1);
                            let [rw, rh] = destination.target_resolution();
                            egui::ComboBox::from_id_salt("stream-q")
                                .width(240.0)
                                .selected_text(format!("{} · {rw}×{rh}", stream::QUALITIES[q].0))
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
                            ui.end_row();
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
                                        && ui.button(tr(ui, "Edit Vertical Layout…")).clicked()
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
                                            if ui.small_button(tr(ui, "Center")).clicked() {
                                                destination.crop_x = 0;
                                            }
                                        });
                                        ui.end_row();
                                    }
                                }
                            }
                            ui.label(tr(ui, "Video bitrate"));
                            ui.horizontal(|ui| {
                                let mut bitrate =
                                    destination.bitrate.unwrap_or(stream::QUALITIES[q].2);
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
                                ui.selectable_value(&mut destination.hevc, false, "H.264");
                                ui.selectable_value(&mut destination.hevc, true, "H.265 (HEVC)");
                            });
                            ui.end_row();
                            ui.label(tr(ui, "Source"));
                            let label = destination
                                .direct
                                .and_then(|id| sources.iter().find(|(source, _)| *source == id))
                                .map(|(_, name)| name.clone())
                                .unwrap_or_else(|| format!("Output {}", destination.source + 1));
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
                        })
                });
                if open_vertical_editor {
                    s.vertical_editor_open = true;
                }
                if *active {
                    let q = usize::from(destination.quality).min(stream::QUALITIES.len() - 1);
                    let cur_mbps = destination.bitrate.unwrap_or(stream::QUALITIES[q].2);
                    let draft_id = ui.make_persistent_id(("stream-live-bitrate", index));
                    let mut draft = ui
                        .data(|d| d.get_temp::<Option<u32>>(draft_id))
                        .unwrap_or(destination.bitrate);
                    let mut draft_mbps = draft.unwrap_or(stream::QUALITIES[q].2);
                    let pending = draft != destination.bitrate;
                    ui.horizontal(|ui| {
                        ui.label(tr(ui, "Live bitrate"));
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
                ui.label(
                    RichText::new("FFmpeg · RTMP/RTMPS · stereo AAC")
                        .size(11.0)
                        .color(TEXT_DIM),
                );
                ui.label(&s.stream_status[index]);
                stream_log(ui, &s.stream_logs[index]);
                ui.horizontal(|ui| {
                    if ui
                        .add_enabled(
                            *active || !destination.url.trim().is_empty(),
                            egui::Button::new(tr(ui, if *active { "Stop" } else { "Start" })),
                        )
                        .clicked()
                    {
                        *active = !*active;
                    }
                    if ui.button(tr(ui, "Save and Close")).clicked() {
                        s.stream_setup = false;
                    }
                });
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
        let t = ctx.input(|i| i.time);
        let max_sz = [
            ctx.screen_rect().width() - 32.0,
            ctx.screen_rect().height() - 48.0,
        ];
        egui::Window::new("MultiCorder").open(&mut open).collapsible(false).resizable(true)
            .constrain(true).max_size(max_sz)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).default_width(640.0).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
            let cams: Vec<(u32, String)> = s.inputs.iter().filter(|i| matches!(i.kind, Kind::Device { .. })).map(|i| (i.id, format!("{} {}", s.number_of(i.id), i.title))).collect();
            let running = s.multicorder.is_some();
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    changed |= recording_format_tabs(ui, &mut s.cfg.mc_codec);
                    egui::Grid::new("mc-setup").num_columns(2).spacing([8.0, 8.0]).show(ui, |ui| {
                        ui.label(tr(ui, "Video codec"));
                        changed |= recording_profile(ui, "mc-profile", &mut s.cfg.mc_codec);
                        ui.end_row();
                        ui.label(tr(ui, "Video bitrate"));
                        changed |= ui.add_enabled(s.cfg.mc_codec.ffmpeg_profile().bitrate,
                            egui::DragValue::new(&mut s.cfg.mc_mbps).range(1..=100).suffix(" Mbps")).changed();
                        ui.end_row();
                        ui.label(tr(ui, "Audio track"));
                        changed |= setting_toggle(ui, &mut s.cfg.record_audio[2],
                            format!("{} · {}", s.cfg.mc_codec.audio_codec(), tr(ui, "Stereo"))).changed();
                        ui.end_row();
                        ui.label(tr(ui, "Audio source"));
                        let selected = AUDIO_BUS_GROUPS.iter().find(|(_, mask)| *mask == s.cfg.mc_audio_bus)
                            .map_or("Source audio", |(name, _)| *name);
                        egui::ComboBox::from_id_salt("mc-audio-bus").selected_text(tr(ui, selected)).show_ui(ui, |ui| {
                            changed |= ui.selectable_value(&mut s.cfg.mc_audio_bus, 0, tr(ui, "Source audio")).changed();
                            for (name, mask) in AUDIO_BUS_GROUPS {
                                changed |= ui.selectable_value(&mut s.cfg.mc_audio_bus, mask, name).changed();
                            }
                        });
                        ui.end_row();
                        ui.label("NDI");
                        changed |= ui.add_enabled_ui(!running && ndi::record_tool().is_some(), |ui| {
                            let mut changed = setting_toggle(ui, &mut s.cfg.mc_ndi_direct, tr(ui, "Record original NDI video")).changed();
                            if s.cfg.mc_ndi_direct {
                                changed |= setting_toggle(ui, &mut s.cfg.mc_ndi_mkv, tr(ui, "Save NDI as MKV after recording")).changed();
                            }
                            changed
                        }).inner;
                        ui.end_row();
                        ui.label("OMT");
                        changed |= ui.add_enabled_ui(!running, |ui| {
                            setting_toggle(ui, &mut s.cfg.mc_omt_direct, tr(ui, "Record original OMT video"))
                        }).inner.on_hover_text("Writes VMX1 and source audio to MKV. Codec, audio bus and split do not apply.").changed();
                        ui.end_row();
                        ui.label(tr(ui, "New File Every:"));
                        ui.horizontal(|ui| {
                            changed |= new_file_every(ui, "mc-restart", &mut s.cfg.mc_split_min);
                            ui.label(tr(ui, "Minutes"));
                        });
                        ui.end_row();
                    });
                });
                if ui.add_sized([86.0, 78.0], egui::Button::new(tr(ui, if running { "Stop" } else { "Start" })).fill(BTN)).clicked() {
                    if running && s.cfg.recording_confirm {
                        s.confirm_stop = Some("MultiCorder");
                    } else {
                        s.multicorder = if running { None } else { Some(t) };
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().max_height(240.0).min_scrolled_height(146.0).show(ui, |ui| {
                egui::Grid::new("mc-sources").num_columns(2).min_col_width(240.0)
                    .striped(true).spacing([8.0, 8.0]).show(ui, |ui| {
                    ui.strong(tr(ui, "Input"));
                    ui.strong(tr(ui, "Folder"));
                    ui.end_row();
                    for (id, name) in cams {
                        let mut on = !s.mc_off.contains(&id);
                        if setting_toggle(ui, &mut on, name).changed() {
                            if on { s.mc_off.remove(&id); } else { s.mc_off.insert(id); }
                        }
                        folder_line(ui, &s.cfg.mc_folder);
                        ui.end_row();
                    }
                    for channel in 0..OUTPUT_COUNT {
                        let source = src_name(s, s.cfg.outputs[channel].source);
                        changed |= setting_toggle(ui, &mut s.cfg.mc_outputs[channel], format!("Output {} · {source}", channel + 1)).changed();
                        folder_line(ui, &s.cfg.mc_folder);
                        ui.end_row();
                    }
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr(ui, "Change Recording Folder")).clicked() {
                    s.browse_for = 2;
                    s.browse_req = Some(media::PickKind::Folder);
                }
                if ui.button(tr(ui, "Close")).clicked() {
                    s.mc_setup = false;
                }
            });
        });
        if !open {
            s.mc_setup = false;
        }
        if !s.mc_setup {
            changed = true;
        }
    }

    if s.playlist_setup {
        let mut open = true;
        let t = ctx.input(|i| i.time);
        let max_sz = [
            ctx.screen_rect().width() - 32.0,
            ctx.screen_rect().height() - 48.0,
        ];
        egui::Window::new(locale::text(ctx, "PlayList")).id(egui::Id::new("PlayList")).open(&mut open)
            .collapsible(false).resizable(true).constrain(true).max_size(max_sz)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).default_width(520.0).show(ctx, |ui| {
            ui.label("Ticked inputs go to Output in list order with a Cut; a video plays its own length, other inputs the Duration:");
            ui.add_space(4.0);
            let items: Vec<(u32, String)> = s.inputs.iter().map(|i| (i.id, format!("{} {}", s.number_of(i.id), i.title))).collect();
            egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                for (id, name) in items {
                    let mut on = !s.playlist_off.contains(&id);
                    if ui.checkbox(&mut on, name).changed() {
                        if on {
                            s.playlist_off.remove(&id);
                        } else {
                            s.playlist_off.insert(id);
                        }
                    }
                }
            });
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(tr(ui, "Duration:"));
                ui.add(egui::DragValue::new(&mut s.playlist_secs).range(1.0..=600.0).suffix(" s"));
                ui.checkbox(&mut s.cfg.playlist_loop, "Loop");
            });
            ui.horizontal(|ui| {
                let running = s.playlist.is_some();
                if ui.button(if running { "Stop" } else { "Start" }).clicked() {
                    s.playlist = if running { None } else { Some(t - s.playlist_secs as f64) };
                }
                if ui.button(tr(ui, "Close")).clicked() {
                    s.playlist_setup = false;
                }
            });
        });
        if !open {
            s.playlist_setup = false;
        }
        if !s.playlist_setup {
            changed = true;
        }
    }
    if changed && !(s.rec_setup || s.stream_setup || s.mc_setup || s.playlist_setup) {
        s.save_settings();
    }
    alert_toast(ctx, s);
}

fn alert_toast(ctx: &egui::Context, s: &mut Switcher) {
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

/// The New button's two windows: "save changes?" (frmCloseConfirm without closing: Save,
/// Discard changes, Cancel) and "New Preset" (frmNewPreset: Resolution and Frame Rate set to the
/// current format — frmNewPreset::d @0x259698 — then OK / Cancel).
pub(crate) fn new_preset_windows(
    ctx: &egui::Context,
    s: &mut Switcher,
    last_autosave: &mut LastAutosave,
) {
    match s.new_step {
        NewStep::Idle | NewStep::WaitingForSave => {}
        NewStep::SaveChanges => {
            let mut next = None;
            egui::Window::new("LiveMix")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    // sr::c passes the preset's name ("Untitled" when never saved) to the question.
                    ui.label(RichText::new(s.preset_name.clone()).strong());
                    ui.label(tr(ui, "Do you wish to save changes to the current preset?"));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("  Save  ").clicked() {
                            next = Some(1);
                        }
                        if ui.button("Discard changes").clicked() {
                            next = Some(2);
                        }
                        if ui.button(tr(ui, "Cancel")).clicked() {
                            next = Some(0);
                        }
                    });
                });
            match next {
                Some(1) => {
                    // Go on only when the preset was saved (sr::c → sr::zw).
                    s.new_step = if s.save_preset() {
                        NewStep::Format
                    } else if s.browse_req == Some(media::PickKind::PresetSave) {
                        NewStep::WaitingForSave
                    } else {
                        NewStep::Idle
                    };
                }
                Some(2) => s.new_step = NewStep::Format,
                Some(_) => s.new_step = NewStep::Idle,
                None => {}
            }
        }
        NewStep::Format => {
            let mut ok = false;
            let mut cancel = false;
            egui::Window::new(locale::text(ctx, "New Preset"))
                .id(egui::Id::new("New Preset"))
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.add_space(4.0);
                    ui.label(tr(
                        ui,
                        "Create a new blank preset with the following video format",
                    ));
                    ui.add_space(8.0);
                    let (size, rate, il) = s.new_format;
                    egui::Grid::new("new-preset")
                        .num_columns(2)
                        .spacing([12.0, 8.0])
                        .show(ui, |ui| {
                            ui.label(tr(ui, "Resolution"));
                            let (w, h) = OUTPUT_SIZES[(size as usize).min(OUTPUT_SIZES.len() - 1)];
                            egui::ComboBox::from_id_salt("np-res")
                                .width(160.0)
                                .selected_text(format!("{w} x {h}"))
                                .show_ui(ui, |ui| {
                                    // The original's New Preset sizes (ss::e @0x1c9128).
                                    for k in NEW_PRESET_SIZES {
                                        let (w, h) = OUTPUT_SIZES[k as usize];
                                        if ui
                                            .selectable_label(k == size, format!("{w} x {h}"))
                                            .clicked()
                                        {
                                            s.new_format.0 = k;
                                        }
                                    }
                                });
                            ui.end_row();
                            ui.label(tr(ui, "Frame Rate"));
                            let cur = NEW_PRESET_RATES
                                .iter()
                                .find(|r| r.1 == rate && r.2 == il)
                                .map(|r| r.0)
                                .unwrap_or("59.94i");
                            egui::ComboBox::from_id_salt("np-rate")
                                .width(160.0)
                                .selected_text(cur)
                                .show_ui(ui, |ui| {
                                    for (name, r, i) in NEW_PRESET_RATES {
                                        if ui.selectable_label(r == rate && i == il, name).clicked()
                                        {
                                            s.new_format.1 = r;
                                            s.new_format.2 = i;
                                        }
                                    }
                                });
                            ui.end_row();
                        });
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        if ui.button("   OK   ").clicked() {
                            ok = true;
                        }
                        if ui.button(tr(ui, "Cancel")).clicked() {
                            cancel = true;
                        }
                    });
                });
            if ok {
                let (size, rate, il) = s.new_format;
                s.new_step = NewStep::Idle;
                last_autosave.flush(s);
                s.new_preset_with(size, rate, il);
            } else if cancel {
                s.new_step = NewStep::Idle;
            }
        }
    }
}

/// The fields of a video call and the links to give out. `new_room` offers a button for a fresh
/// room, which only makes sense before the call is added.
pub(crate) fn video_call_fields(
    ui: &mut egui::Ui,
    call: &mut video_call::Call,
    new_room: bool,
    input: Option<u32>,
) -> bool {
    let mut changed = false;
    ui.label(RichText::new("Guests join through VDO.Ninja, a free WebRTC service. Share the guest link; their picture and sound appear in this input. The call goes through the internet and the service's servers.")
        .size(11.0).color(TEXT_DIM));
    egui::Grid::new("video-call-fields")
        .num_columns(2)
        .spacing([8.0, 4.0])
        .show(ui, |ui| {
            ui.label("Room");
            ui.horizontal(|ui| {
                changed |= ui
                    .add(egui::TextEdit::singleline(&mut call.room).desired_width(200.0))
                    .lost_focus();
                if new_room && ui.button("New room").clicked() {
                    call.new_room();
                }
            });
            ui.end_row();
            ui.label("Password");
            changed |= ui
                .add(
                    egui::TextEdit::singleline(&mut call.password)
                        .desired_width(200.0)
                        .hint_text("Optional: letters and digits"),
                )
                .lost_focus();
            ui.end_row();
            ui.label("Show");
            ui.horizontal(|ui| {
                let mut all = call.guest.is_empty();
                if ui.selectable_label(all, "All guests").clicked() {
                    all = true;
                    call.guest.clear();
                    changed = true;
                }
                if ui.selectable_label(!all, "One guest").clicked() && call.guest.is_empty() {
                    call.guest = "guest1".into();
                    changed = true;
                }
                if !call.guest.is_empty() {
                    changed |= ui
                        .add(
                            egui::TextEdit::singleline(&mut call.guest)
                                .desired_width(110.0)
                                .hint_text("Stream ID"),
                        )
                        .lost_focus();
                }
            });
            ui.end_row();
            ui.label("Server");
            changed |= ui
                .add(egui::TextEdit::singleline(&mut call.domain).desired_width(200.0))
                .lost_focus();
            ui.end_row();
        });
    match call.validate() {
        Err(error) => {
            ui.label(
                RichText::new(error)
                    .size(11.0)
                    .color(Color32::from_rgb(0xff, 0x80, 0x60)),
            );
        }
        Ok(()) => {
            for (label, link) in [
                ("Guest link", call.guest_link()),
                ("Director link", call.director_link()),
            ] {
                ui.horizontal(|ui| {
                    ui.label(label);
                    ui.label(RichText::new(&link).size(11.0).color(TEXT_DIM));
                    if ui.small_button("Copy").clicked() {
                        ui.ctx().copy_text(link.clone());
                    }
                });
            }
            ui.label(RichText::new("Open the director link in a browser to see who is in the room and to control them.").size(10.0).color(TEXT_DIM));
        }
    }
    if ui.checkbox(&mut call.control, "Control guests from LiveMix").on_hover_text(
        "Adds a private API key to the Director link. LiveMix then lists the guests and can mute or disconnect them through the director page, which must stay open in a browser.").changed()
    {
        call.ensure_key();
    }
    if let (true, Some(input)) = (call.control, input) {
        match video_call::state(input) {
            None => {
                ui.label(RichText::new("Starting…").size(11.0).color(TEXT_DIM));
            }
            Some(state) => {
                if !state.status.is_empty() {
                    ui.label(
                        RichText::new(&state.status)
                            .size(11.0)
                            .color(if state.connected {
                                TEXT_DIM
                            } else {
                                Color32::from_rgb(0xff, 0xc0, 0x60)
                            }),
                    );
                } else if state.guests.is_empty() {
                    ui.label(
                        RichText::new("No guests in the room yet.")
                            .size(11.0)
                            .color(TEXT_DIM),
                    );
                }
                for guest in &state.guests {
                    ui.horizontal(|ui| {
                        let name = if guest.label.is_empty() {
                            guest.id.clone()
                        } else {
                            format!("{} ({})", guest.label, guest.id)
                        };
                        ui.label(format!("{} · {name}", guest.slot));
                        let shown = call.guest == guest.id;
                        if ui
                            .selectable_label(shown, if shown { "Showing" } else { "Show only" })
                            .on_hover_text(if shown {
                                "Click to show every guest again"
                            } else {
                                "Show only this guest in the input"
                            })
                            .clicked()
                        {
                            call.guest = if shown {
                                String::new()
                            } else {
                                guest.id.clone()
                            };
                            changed = true;
                        }
                        if ui
                            .button("Mic")
                            .on_hover_text("Switches this guest's microphone on or off in the room")
                            .clicked()
                        {
                            video_call::send(
                                input,
                                video_call::Command::ToggleMic(guest.slot.clone()),
                            );
                        }
                        if ui.button("Hang up").clicked() {
                            video_call::send(
                                input,
                                video_call::Command::Hangup(guest.slot.clone()),
                            );
                        }
                    });
                }
            }
        }
    }
    changed
}

pub(crate) fn dialogs(
    ctx: &egui::Context,
    s: &mut Switcher,
    graphics_adapter: &str,
    encoder: &str,
    program_path: &str,
    mixer: &mut MixerControls,
    controls: &mut controls::Controls,
    last_autosave: &mut LastAutosave,
) {
    let t = ctx.input(|input| input.time);
    replay_windows(ctx, s, t);
    cammatch::window(ctx, s);
    if let Some(report) = &s.import_report {
        let mut open = true;
        let mut close = false;
        egui::Window::new(locale::text(ctx, "Project Import Report"))
            .id(egui::Id::new("Project Import Report"))
            .open(&mut open)
            .default_width(560.0)
            .show(ctx, |ui| {
                ui.label(report.path.display().to_string());
                ui.label(format!(
                    "{} input slots · {} unsupported types · {} missing asset references",
                    report.inputs,
                    report.unsupported.len(),
                    report.missing.len()
                ));
                egui::ScrollArea::vertical()
                    .max_height(360.0)
                    .show(ui, |ui| {
                        if !report.unsupported.is_empty() {
                            ui.heading("Unsupported inputs replaced by blanks");
                            for input in &report.unsupported {
                                ui.label(input);
                            }
                        }
                        if !report.missing.is_empty() {
                            ui.heading("Missing assets");
                            for (input, asset) in &report.missing {
                                ui.label(RichText::new(input).strong());
                                ui.label(asset);
                            }
                        }
                    });
                close = ui.button(tr(ui, "Done")).clicked();
            });
        if !open || close {
            s.import_report = None;
        }
    }
    srt_output_dialog(ctx, s);
    new_preset_windows(ctx, s, last_autosave);
    setup_windows(ctx, s);
    // RecordingConfirm (config default True): "Stop Recording?" Yes / No (ConfirmRecording @0x250d10).
    if let Some(kind) = s.confirm_stop {
        egui::Window::new(locale::text(ctx, "Confirm"))
            .id(egui::Id::new("Confirm"))
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.label(
                    RichText::new(format!("Stop {kind}?"))
                        .size(15.0)
                        .color(Color32::WHITE),
                );
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if ui
                        .add_sized([80.0, 26.0], egui::Button::new(tr(ui, "Yes")))
                        .clicked()
                    {
                        if kind == "Recording" {
                            s.rec = None;
                        } else {
                            s.multicorder = None;
                        }
                        s.confirm_stop = None;
                    }
                    if ui
                        .add_sized([80.0, 26.0], egui::Button::new(tr(ui, "No")))
                        .clicked()
                    {
                        s.confirm_stop = None;
                    }
                });
            });
    }
    if s.add_dialog.open {
        let mut open = true;
        let mut done = false;
        egui::Window::new(locale::text(ctx, "Input Select")).id(egui::Id::new("Input Select")).open(&mut open).collapsible(false).resizable(true)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO).default_width(650.0).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = Vec2::splat(8.0);
            let body_height = (ctx.screen_rect().height() - 145.0).clamp(240.0, 510.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    // The original's input list (frmInput.tMenu), then this app's extras.
                    ui.set_width(170.0);
                    egui::ScrollArea::vertical().id_salt("input-select-types").max_height(body_height).show(ui, |ui| {
                        for (n, k) in ADD_KINDS.into_iter().enumerate() {
                            if n == ORIGINAL_ADD_KINDS {
                                ui.separator();
                                ui.label(RichText::new(tr(ui, "Extras")).size(10.0).color(TEXT_DIM));
                            }
                            let label = if k.available() {
                                RichText::new(tr(ui, k.label()))
                            } else {
                                RichText::new(tr(ui, k.label())).color(TEXT_DIM.gamma_multiply(0.7)).italics()
                            };
                            let active = s.add_dialog.kind == k;
                            if ui.add_sized([156.0, 19.0], egui::Button::new(label)
                                .fill(if active { OUTPUT } else { BTN_DARK })).clicked()
                            {
                                s.add_dialog.device = 0;
                                s.add_dialog.kind = k;
                                if k == AddKind::Desktop { s.add_dialog.ndi_scan = true; }
                                s.dialog_error.clear();
                            }
                        }
                    });
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.set_width(440.0);
                    ui.set_min_height(body_height);
                    ui.label(RichText::new(tr(ui, s.add_dialog.kind.label())).strong());
                    ui.label(RichText::new(s.add_dialog.kind.help()).color(TEXT_DIM).size(11.0));
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        ui.label(tr(ui, "Name"));
                        ui.text_edit_singleline(&mut s.add_dialog.name);
                    });
                    match s.add_dialog.kind {
                        AddKind::Title => {
                            ui.horizontal(|ui| {
                                ui.label("GT Title");
                                ui.text_edit_singleline(&mut s.add_dialog.path);
                                if ui.button("Browse…").clicked() {
                                    s.browse_req = Some(media::PickKind::Title);
                                }
                            });
                        }
                        AddKind::Colour => {
                            // The original's Colour tab: Colour / Transparent / Colour Bars.
                            ui.horizontal(|ui| {
                                ui.radio_value(&mut s.add_dialog.colour_mode, 0, "Colour");
                                ui.radio_value(&mut s.add_dialog.colour_mode, 1, "Transparent");
                                ui.radio_value(&mut s.add_dialog.colour_mode, 2, "Colour Bars");
                            });
                            if s.add_dialog.colour_mode == 0 {
                                ui.horizontal(|ui| {
                                    ui.label(tr(ui, "Colour"));
                                    ui.color_edit_button_srgba(&mut s.add_dialog.colour);
                                });
                            }
                        }
                        AddKind::List => {
                            ui.horizontal(|ui| {
                                if ui.button("Add…").clicked() {
                                    s.browse_req = Some(media::PickKind::VideoMany);
                                }
                                if ui.button("Shuffle").clicked() {
                                    // simple shuffle (the original's "Shuffle" button)
                                    let n = s.add_dialog.list.len();
                                    let mut seed = (ui.input(|i| i.time) * 1000.0) as u64 | 1;
                                    for i in (1..n).rev() {
                                        seed ^= seed << 13;
                                        seed ^= seed >> 7;
                                        seed ^= seed << 17;
                                        s.add_dialog.list.swap(i, (seed % (i as u64 + 1)) as usize);
                                    }
                                }
                                if ui.button("Clear").clicked() {
                                    s.add_dialog.list.clear();
                                }
                            });
                            let mut remove = None;
                            egui::ScrollArea::vertical().max_height(140.0).show(ui, |ui| {
                                for (k, p) in s.add_dialog.list.iter().enumerate() {
                                    ui.horizontal(|ui| {
                                        if ui.small_button("Remove").clicked() {
                                            remove = Some(k);
                                        }
                                        let name = std::path::Path::new(p).file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
                                        ui.label(RichText::new(format!("{}. {}", k + 1, name)).size(11.0));
                                    });
                                }
                            });
                            if let Some(k) = remove {
                                s.add_dialog.list.remove(k);
                            }
                            if s.add_dialog.list.is_empty() {
                                ui.label(RichText::new("No videos yet — press Add…").size(11.0).color(TEXT_DIM));
                            }
                        }
                        AddKind::ImageSequence | AddKind::Photos => {
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Folder"));
                                ui.add(egui::TextEdit::singleline(&mut s.add_dialog.folder).desired_width(190.0));
                                if ui.button("Browse…").clicked() {
                                    s.browse_req = Some(media::PickKind::Folder);
                                }
                            });
                        }
                        AddKind::Desktop => {
                            let d = &mut s.add_dialog;
                            let selected_label = match d.ndi_source.as_deref() {
                                None => {
                                    if let Some(&[_, _, w, h]) = d.desktop_monitors.first() {
                                        format!("Monitor 1 ({w}×{h}, Primary)")
                                    } else {
                                        "Monitor 1 (Primary)".into()
                                    }
                                }
                                Some(link) if link.starts_with(crate::media_common::DESKTOP_MONITOR_PREFIX) => {
                                    let idx = crate::media_common::parse_desktop_monitor(link).unwrap_or(0);
                                    if let Some(&[_, _, w, h]) = d.desktop_monitors.get(idx) {
                                        if idx == 0 {
                                            format!("Monitor 1 ({w}×{h}, Primary)")
                                        } else {
                                            format!("Monitor {} ({w}×{h})", idx + 1)
                                        }
                                    } else {
                                        crate::media_common::desktop_target_label(link)
                                    }
                                }
                                Some(link) if link.starts_with(crate::media_common::DESKTOP_WINDOW_PREFIX) => {
                                    format!("Window · {}", crate::media_common::desktop_target_label(link))
                                }
                                Some(link) if link.len() > 4 => link[4..].to_owned(),
                                Some(link) => link.to_owned(),
                            };
                            ui.horizontal(|ui| {
                                egui::ComboBox::from_id_salt("ndi-source").width(300.0)
                                    .selected_text(selected_label)
                                    .show_ui(ui, |ui| {
                                        ui.label(RichText::new(tr(ui, "Screens")).strong().size(11.0).color(TEXT_DIM));
                                        if d.desktop_monitors.is_empty() {
                                            ui.selectable_value(&mut d.ndi_source, None, "Monitor 1 (Primary)");
                                        } else {
                                            for (idx, &[_, _, w, h]) in d.desktop_monitors.iter().enumerate() {
                                                let target = crate::media_common::desktop_monitor_target(idx);
                                                let label = if idx == 0 {
                                                    format!("Monitor 1 ({w}×{h}, Primary)")
                                                } else {
                                                    format!("Monitor {} ({w}×{h})", idx + 1)
                                                };
                                                let val = if idx == 0 { None } else { Some(target) };
                                                ui.selectable_value(&mut d.ndi_source, val, label);
                                            }
                                        }
                                        if !d.desktop_windows.is_empty() {
                                            ui.separator();
                                            ui.label(RichText::new(tr(ui, "Windows")).strong().size(11.0).color(TEXT_DIM));
                                            for win in &d.desktop_windows {
                                                let target = crate::media_common::desktop_window_target(win);
                                                let label = if win.title.chars().count() > 56 {
                                                    format!("{}…", win.title.chars().take(55).collect::<String>())
                                                } else {
                                                    win.title.clone()
                                                };
                                                ui.selectable_value(&mut d.ndi_source, Some(target), label);
                                            }
                                        }
                                        if !d.ndi_sources.is_empty() || !d.omt_sources.is_empty() {
                                            ui.separator();
                                            ui.label(RichText::new("NDI / OMT").strong().size(11.0).color(TEXT_DIM));
                                            for source in &d.ndi_sources {
                                                ui.selectable_value(&mut d.ndi_source, Some(format!("ndi:{source}")), format!("NDI · {source}"));
                                            }
                                            for source in &d.omt_sources {
                                                ui.selectable_value(&mut d.ndi_source, Some(format!("omt:{source}")), format!("OMT · {source}"));
                                            }
                                        }
                                    });
                                if ui.button(tr(ui, "Refresh")).clicked() { d.ndi_scan = true; }
                            });
                            let mon_count = d.desktop_monitors.len();
                            let win_count = d.desktop_windows.len();
                            ui.label(RichText::new(format!("{mon_count} screen(s) · {win_count} window(s)")).size(11.0).color(TEXT_DIM));
                            ui.label(RichText::new(&d.ndi_status).size(11.0).color(TEXT_DIM));
                            ui.label(RichText::new(&d.omt_status).size(11.0).color(TEXT_DIM));
                            if s.cfg.network_thumbnails {
                                network_thumbnail_grid(ui, d);
                            }
                        }
                        AddKind::SonySrt => {
                            ui.label("Set the camera to SRT Caller. Enter this computer’s LAN IP as the destination and use the same UDP port.");
                            s.add_dialog.sony_srt.listen = true;
                            egui::Grid::new("sony-srt-input").spacing([12.0, 6.0]).show(ui, |ui| {
                                srt_listener_rows(ui, &mut s.add_dialog.sony_srt, &[16, 32]);
                            });
                        }
                        AddKind::StreamSrt => {
                            egui::Grid::new("srt-input-connection").spacing([12.0, 6.0]).show(ui, |ui| {
                                srt_connection_rows(ui, &mut s.add_dialog.srt);
                            });
                        }
                        AddKind::TestVideo => {
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Length (s)"));
                                ui.add(egui::DragValue::new(&mut s.add_dialog.length).range(1.0..=3600.0));
                            });
                        }
                        AddKind::VideoDelay => {
                            // frmInput tVideoDelay: Source, buffer Seconds, Resolution.
                            let choices: Vec<(u32, usize, String)> = s.inputs.iter().enumerate()
                                .map(|(n, i)| (i.id, n + 1, i.title.clone())).collect();
                            let d = &mut s.add_dialog;
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Source"));
                                let current = d.delay_source.and_then(|id| choices.iter().find(|c| c.0 == id))
                                    .map(|c| format!("{} {}", c.1, c.2)).unwrap_or_else(|| "Choose an input".into());
                                egui::ComboBox::from_id_salt("delay-source").width(240.0).selected_text(current)
                                    .show_ui(ui, |ui| {
                                        for (id, number, title) in &choices {
                                            ui.selectable_value(&mut d.delay_source, Some(*id),
                                                format!("{number} {title}"));
                                        }
                                    });
                            });
                            if choices.is_empty() {
                                ui.label(RichText::new("Add the input the delay should copy first.").size(11.0)
                                    .color(Color32::from_rgb(0xff, 0xc8, 0x60)));
                            }
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Seconds"));
                                ui.add(egui::Slider::new(&mut d.delay_seconds, 1.0..=120.0).suffix(" s"));
                            });
                            let [w, h] = DELAY_RESOLUTIONS[d.delay_resolution.min(DELAY_RESOLUTIONS.len() - 1)];
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Resolution"));
                                egui::ComboBox::from_id_salt("delay-resolution").width(140.0)
                                    .selected_text(format!("{w}x{h}")).show_ui(ui, |ui| {
                                        for (index, [w, h]) in DELAY_RESOLUTIONS.into_iter().enumerate() {
                                            ui.selectable_value(&mut d.delay_resolution, index, format!("{w}x{h}"));
                                        }
                                    });
                            });
                            ui.label(RichText::new("The source picture is stored in memory at the chosen resolution, so longer delays and higher resolutions use more RAM.")
                                .size(11.0).color(TEXT_DIM));
                            if let Some(source) = d.delay_source {
                                ui.label(RichText::new(format!("Buffer: {:.1} s at {w}x{h} (about {:.0} MB).",
                                    d.delay_seconds, f64::from(w * h * 4) * f64::from(d.delay_seconds) / 1_048_576.0))
                                    .size(11.0).color(TEXT_DIM));
                                let _ = source;
                            }
                        }
                        AddKind::Teleprompter => {
                            ui.horizontal(|ui| {
                                ui.label("Script");
                                if ui.button("Load text file…").clicked() {
                                    s.browse_req = Some(media::PickKind::Script(None));
                                }
                            });
                            ui.add(egui::TextEdit::multiline(&mut s.add_dialog.script).desired_rows(8)
                                .desired_width(f32::INFINITY).hint_text("Paste the script here (it can be edited later in Input Settings)"));
                            ui.label(RichText::new("The text scrolls while the input plays. Speed, size and mirroring are in Input Settings → Teleprompter.")
                                .size(11.0).color(TEXT_DIM));
                        }
                        AddKind::Telestrator => {
                            if s.remote.is_some() {
                                ui.label(RichText::new(format!("Web Controller: enabled at http://{}/telestrator/",
                                    automation::WEB_ADDRESS)).size(11.0).color(Color32::from_rgb(0x7c, 0xe0, 0x8a)));
                            } else {
                                ui.label(RichText::new("Please enable Telestrator under Settings - Web Controller first")
                                    .size(11.0).color(Color32::from_rgb(0xff, 0x9a, 0x9a)));
                            }
                            ui.label(" Click OK to add a Telestrator input.");
                            ui.label(RichText::new("The Telestrator is a transparent drawing layer. Add it as an Overlay over Program; draw from the Web Controller page or from Input Settings.")
                                .size(11.0).color(TEXT_DIM));
                        }
                        AddKind::Camera | AddKind::HyperDeck | AddKind::AudioInput => {
                            if s.add_dialog.kind == AddKind::HyperDeck {
                                ui.label("HyperDeck IP address");
                                ui.add(egui::TextEdit::singleline(&mut s.add_dialog.path).char_limit(45));
                            }
                            let list = s.dialog_devices();
                            if s.add_dialog.kind == AddKind::Camera && list.iter().any(|device| device.blackmagic) {
                                let ok = media::blackmagic_driver_installed();
                                ui.label(
                                    RichText::new(if ok { "Blackmagic Desktop Video driver: installed" } else { "Blackmagic Desktop Video driver: not found (needed for DeckLink / Intensity / UltraStudio)" })
                                        .size(11.0)
                                        .color(if ok { Color32::from_rgb(0x7c, 0xe0, 0x8a) } else { Color32::from_rgb(0xff, 0xc8, 0x60) }),
                                );
                                if cfg!(target_os = "macos") {
                                    ui.label("DeckLink requires a DeckLink-enabled FFmpeg build (LIVEMIX_DECKLINK_FFMPEG).");
                                }
                            }
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "Device"));
                                let previous = s.add_dialog.device;
                                let sel = list.get(s.add_dialog.device).map(|d| d.name.clone()).unwrap_or_else(|| "— none found —".into());
                                egui::ComboBox::from_id_salt("device").width(220.0).selected_text(sel).show_ui(ui, |ui| {
                                    for (k, d) in list.iter().enumerate() {
                                        let dup = (s.add_dialog.kind == AddKind::Camera)
                                            .then(|| {
                                                s.inputs.iter().position(|inp| {
                                                    matches!(&inp.kind, Kind::Device { link, .. } if link == &d.link)
                                                })
                                            })
                                            .flatten();
                                        let base = if decklink::device_index(&d.link).is_some() {
                                            format!("{}  (DeckLink)", d.name)
                                        } else {
                                            d.name.clone()
                                        };
                                        let label = if let Some(idx) = dup {
                                            RichText::new(format!("{base}  [In use · Input {}]", idx + 1))
                                                .color(TEXT_DIM)
                                        } else {
                                            RichText::new(base)
                                        };
                                        ui.selectable_value(&mut s.add_dialog.device, k, label);
                                    }
                                });
                                if previous != s.add_dialog.device {
                                    s.add_dialog.decklink_mode = 0;
                                    s.add_dialog.decklink_port = 0;
                                }
                                if ui.button(tr(ui, "Refresh")).clicked() {
                                    s.refresh_devices = true;
                                }
                            });
                            if s.add_dialog.kind == AddKind::Camera {
                                if let Some(dev) = list.get(s.add_dialog.device) {
                                    if let Some((idx, existing)) = s.inputs.iter().enumerate().find(|(_, inp)| {
                                        matches!(&inp.kind, Kind::Device { link, .. } if link == &dev.link)
                                    }) {
                                        ui.label(
                                            RichText::new(format!(
                                                "⚠ Already added as Input {} ({}). Reuse that input in Layers, MultiView, or Virtual Layout.",
                                                idx + 1,
                                                existing.title
                                            ))
                                            .size(11.0)
                                            .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
                                        );
                                    }
                                }
                            }
                            if let Some(device) = list.get(s.add_dialog.device).and_then(|d| decklink::device_index(&d.link)) {
                                ui.horizontal(|ui| {
                                    ui.label(tr(ui, "Connector"));
                                    decklink_connector(ui, "add-decklink-connector", &mut s.add_dialog.decklink_port);
                                });
                                ui.horizontal(|ui| {
                                    ui.label(tr(ui, "Video format"));
                                    decklink_mode_picker(ui, "add-decklink-mode", device, false, &mut s.add_dialog.decklink_mode);
                                });
                            }
                            if matches!(s.add_dialog.kind, AddKind::Camera | AddKind::HyperDeck) {
                                let link = list.get(s.add_dialog.device).map(|d| d.link.clone())
                                    .filter(|link| decklink::device_index(link).is_none());
                                camera_mode_section(ui, &mut s.add_dialog, link);
                            }
                            if s.add_dialog.devices_loaded {
                                ui.label(RichText::new(format!("{} device(s) found on this computer", list.len())).size(11.0).color(TEXT_DIM));
                            }
                        }
                        AddKind::WebBrowser => {
                            ui.label(tr(ui, "Page URL"));
                            ui.add(egui::TextEdit::singleline(&mut s.add_dialog.path).hint_text("https://").desired_width(320.0));
                        }
                        AddKind::VideoCall => { video_call_fields(ui, &mut s.add_dialog.call, true, None); }
                        AddKind::VideoFile | AddKind::ImageFile | AddKind::AudioFile | AddKind::PowerPoint => {
                            ui.horizontal(|ui| {
                                ui.label(tr(ui, "File"));
                                ui.add(egui::TextEdit::singleline(&mut s.add_dialog.path).desired_width(190.0));
                                if ui.button("Browse…").clicked() {
                                    s.browse_req = Some(match s.add_dialog.kind {
                                        AddKind::VideoFile => media::PickKind::Video,
                                        AddKind::AudioFile => media::PickKind::Audio,
                                        AddKind::PowerPoint => media::PickKind::Presentation,
                                        _ => media::PickKind::Image,
                                    });
                                }
                            });
                        }
                        _ => {}
                    }
                    if let Some(index) = s.add_dialog.kind.history_group() {
                        if !s.cfg.recent_media[index].is_empty() {
                            egui::ComboBox::from_id_salt(("recent-media", index)).width(270.0)
                                .selected_text("Recent media").show_ui(ui, |ui| {
                                    for path in &s.cfg.recent_media[index] {
                                        let name = std::path::Path::new(path).file_name().unwrap_or_default().to_string_lossy();
                                        if ui.selectable_label(false, name).on_hover_text(path).clicked() {
                                            if index == 2 { s.add_dialog.folder = path.clone(); }
                                            else { s.add_dialog.path = path.clone(); }
                                        }
                                    }
                                });
                        }
                    }
                    if !s.dialog_error.is_empty() {
                        ui.label(RichText::new(&s.dialog_error).size(11.0).color(Color32::from_rgb(0xff, 0x9a, 0x9a)));
                    }
                });
            });
            ui.separator();
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr(ui, "Cancel")).clicked() {
                    s.add_dialog.open = false;
                    s.dialog_error.clear();
                }
                if ui.add_enabled(s.add_dialog.kind.available(), egui::Button::new("  OK  ")).clicked() {
                    done = true;
                }
            });
        });
        if done {
            match s.add_from_dialog() {
                Ok(()) => {
                    if s.add_dialog.kind == AddKind::Replay {
                        s.replay_open = true;
                    }
                    if let Some(index) = s.add_dialog.kind.history_group() {
                        let path = if index == 2 {
                            &s.add_dialog.folder
                        } else {
                            &s.add_dialog.path
                        };
                        let path = path.trim();
                        if !path.is_empty() {
                            let history = &mut s.cfg.recent_media[index];
                            history.retain(|entry| entry != path);
                            history.insert(0, path.to_owned());
                            history.truncate(16);
                            s.save_settings();
                        }
                    }
                    s.add_dialog.open = false;
                    s.dialog_error.clear();
                    s.add_dialog.path.clear();
                }
                Err(e) => s.dialog_error = e,
            }
        }
        if !open {
            s.add_dialog.open = false;
            s.dialog_error.clear();
        }
    }

    // Input Settings: the original's sections (frmInputSettings.tMenu.*). Opened by the input's
    // Set button, its right-click menu, or a double-click on its title or picture.
    if let Some(id) = s.settings_input {
        let mut open = true;
        let mut close = false;
        // Other inputs, for the Layers section (number, id, title).
        let others: Vec<(usize, u32, String)> = s
            .inputs
            .iter()
            .enumerate()
            .filter(|(_, i)| i.id != id)
            .map(|(n, i)| (n + 1, i.id, i.title.clone()))
            .collect();
        let number = s.number_of(id);
        let mut page = s.cfg.input_page.min(INPUT_PAGES.len() - 1);
        // Snapshot of the input list for the Layers preview (draw_source resolves the layers).
        let all: Vec<Input> = s.inputs.clone();
        let t = ctx.input(|i| i.time);
        let page_height = (ctx.screen_rect().height() - 150.0).clamp(160.0, 620.0);
        let clip = s.position_clipboard;
        let output = s.output;
        let project = {
            let (w, h) = s.cfg.out_dims();
            ([w, h], s.cfg.frame_rate())
        };
        let web = s.remote.is_some();
        let mut copy_pos = None;
        let mut browse_lut = false;
        let mut browse_script = false;
        if let Some(inp) = s.input_mut(id) {
            egui::Window::new(format!("{} — {} {}", locale::text(ctx, "Input Settings"), number, inp.title))
                .id(egui::Id::new("input-settings"))
                .open(&mut open)
                .collapsible(false)
                .resizable(true)
                .default_size([760.0, page_height + 58.0])
                .min_width(540.0)
                .min_height(235.0)
                .max_height((ctx.screen_rect().height() - 30.0).max(340.0))
                .default_pos(ctx.screen_rect().center() - Vec2::new(380.0, (page_height + 58.0) / 2.0))
                .show(ctx, |ui| {
                    ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), page_height + 24.0),
                        egui::Layout::left_to_right(egui::Align::Min), |ui| {
                        ui.vertical(|ui| {
                            ui.set_width(150.0);
                            settings_navigation(ui, &INPUT_PAGES, &INPUT_PAGES_BUILT, &[
                                ("Source", &[0, 12, 13]), ("Picture", &[1, 2, 3, 5, 6, 7]),
                                ("Sound", &[4]), ("Automation", &[8, 9, 10, 11]),
                            ], &mut page, page_height);
                        });
                        ui.separator();
                        ui.vertical(|ui| {
                            let width = ui.available_width().clamp(340.0, 900.0);
                            ui.set_width(width);
                            ui.label(RichText::new(tr(ui, INPUT_PAGES[page])).strong().size(15.0).color(Color32::WHITE));
                            ui.add_space(6.0);
                            let height = page_height;
                            egui::ScrollArea::vertical().id_salt(("input-properties", id, page))
                                .auto_shrink([false, false]).max_height(height).show(ui, |ui| match page {
                                0 => input_general(ui, inp, &others, &mut page, project),
                                1 => input_colour_adjust(ui, inp),
                                2 => input_colour_key(ui, inp),
                                3 => input_colour_correction(ui, inp, &mut browse_lut),
                                4 => {
                                    if inp.kind.has_audio() && ui.button("Audio Settings…").clicked() {
                                        mixer.settings = Some(MixerSettings::Input(inp.id));
                                    }
                                    input_audio_general(ui, inp);
                                }
                                5 => input_effects(ui, inp, &mut page),
                                6 => {
                                    position_editor(ui, "pos", &mut inp.place);
                                    ui.horizontal(|ui| {
                                        if ui.button("Copy").on_hover_text("Copy this position").clicked() {
                                            copy_pos = Some(inp.place);
                                        }
                                        if ui.add_enabled(clip.is_some(), egui::Button::new("Paste")).clicked() {
                                            if let Some(p) = clip {
                                                inp.place = p;
                                            }
                                        }
                                        if ui.button("Reset All").clicked() {
                                            inp.place = Position::default();
                                        }
                                    });
                                }
                                7 => layers_editor(ui, inp, &others, &all, t),
                                8 => {
                                    ui.label(tr(ui, "Run when this input goes to Program"));
                                    ui.add(egui::TextEdit::multiline(&mut inp.on_program).code_editor().desired_rows(6));
                                    ui.label("Commands: Preview 2, Cut, Fade 500, Wait 1000.");
                                }
                                9 => input_tally(ui, inp, number),
                                10 => input_ptz(ui, inp),
                                11 => input_advanced(ui, inp, number),
                                12 => input_telestrator(ui, inp, &all, t, output, web),
                                13 => input_teleprompter(ui, inp, &all, &mut browse_script),
                                _ => {
                                    ui.label(RichText::new("This section of the original is not available in this version yet.").color(TEXT_DIM));
                                }
                            });
                        });
                    });
                    ui.separator();
                    ui.allocate_ui_with_layout(Vec2::new(ui.available_width(), 24.0),
                        egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(tr(ui, "Close")).clicked() {
                            close = true;
                        }
                    });
                });
        } else {
            open = false;
        }
        s.cfg.input_page = page;
        if browse_lut {
            s.browse_req = Some(media::PickKind::Lut(id));
        }
        if browse_script {
            s.browse_req = Some(media::PickKind::Script(Some(id)));
        }
        if let Some(p) = copy_pos {
            s.position_clipboard = Some(p);
        }
        if !open || close {
            s.settings_input = None;
        }
    }

    if s.settings_open {
        let mut open = true;
        let mut close = false;
        // Keep the window inside the display: the page area shrinks first.
        let screen = ctx.screen_rect();
        let page_height = (screen.height() - 150.0).clamp(160.0, 620.0);
        let page_width = (screen.width() - 250.0).clamp(340.0, 700.0);
        egui::Window::new(locale::text(ctx, "Settings"))
            .id(egui::Id::new("Settings"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size([page_width + 210.0, page_height + 58.0])
            .default_pos(
                screen.center()
                    - Vec2::new((page_width + 210.0) / 2.0, (page_height + 110.0) / 2.0),
            )
            .min_width(520.0)
            .max_height((screen.height() - 40.0).max(300.0))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(8.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(ui.available_width(), page_height),
                    egui::Layout::left_to_right(egui::Align::Min),
                    |ui| {
                        // The original's sections (frmSettings.tMenu.*).
                        ui.vertical(|ui| {
                            ui.set_width(150.0);
                            settings_navigation(
                                ui,
                                &SETTINGS_PAGES,
                                &SETTINGS_BUILT,
                                &[
                                    ("Project", &[0, 2, 3, 4]),
                                    ("Outputs", &[1, 6, 5]),
                                    ("Audio", &[7, 8]),
                                    ("Control", &[11, 13, 9, 10, 12]),
                                    ("Application", &[14, 15]),
                                ],
                                &mut s.cfg.page,
                                page_height,
                            );
                        });
                        ui.separator();
                        ui.vertical(|ui| {
                            ui.set_width(page_width);
                            egui::ScrollArea::vertical()
                                .id_salt("settings-page")
                                .auto_shrink([false, false])
                                .max_height(page_height)
                                .show(ui, |ui| {
                                    settings_page(
                                        ui,
                                        s,
                                        graphics_adapter,
                                        encoder,
                                        program_path,
                                        controls,
                                    );
                                });
                        });
                    },
                );
                ui.separator();
                ui.horizontal(|ui| {
                    if ui.button(tr(ui, "Import")).clicked() {
                        s.browse_req = Some(media::PickKind::SettingsOpen);
                    }
                    if ui.button(tr(ui, "Export")).clicked() {
                        s.browse_req = Some(media::PickKind::SettingsSave);
                    }
                    ui.menu_button(tr(ui, "Default"), |ui| {
                        ui.label(tr(ui, "Restore the original LiveMix settings?"));
                        if ui.button(tr(ui, "Restore defaults")).clicked() {
                            let result = s.reset_settings();
                            s.notice(&result.map_or_else(
                                |error| error,
                                |_| "Default settings restored".into(),
                            ));
                            ui.close_menu();
                        }
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("  OK  ").clicked() {
                            close = true;
                        }
                    });
                });
            });
        if !open || close {
            s.settings_open = false;
            s.save_settings();
        }
    }

    if s.overlay_dialog {
        let mut open = true;
        let max_sz = [
            ctx.screen_rect().width() - 32.0,
            ctx.screen_rect().height() - 48.0,
        ];
        egui::Window::new(locale::text(ctx, "Overlay Settings"))
            .id(egui::Id::new("Overlay Settings"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .constrain(true)
            .max_size(max_sz)
            .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
            .default_width(560.0)
            .show(ctx, |ui| {
                egui::Grid::new("ov")
                    .num_columns(4)
                    .spacing([10.0, 6.0])
                    .show(ui, |ui| {
                        ui.label(RichText::new("Number").strong());
                        ui.label(RichText::new("Effect").strong());
                        ui.label(RichText::new("Effect Duration").strong());
                        ui.label(RichText::new("Assigned Input").strong());
                        ui.end_row();
                        for c in 0..OVERLAY_CHANNELS {
                            ui.label(format!("{}", c + 1));
                            egui::ComboBox::from_id_salt(("ovfx", c))
                                .selected_text(s.overlays[c].effect.name())
                                .show_ui(ui, |ui| {
                                    for e in OVERLAY_EFFECTS {
                                        ui.selectable_value(&mut s.overlays[c].effect, e, e.name());
                                    }
                                });
                            ui.add(
                                egui::DragValue::new(&mut s.overlays[c].ms)
                                    .range(1..=9999)
                                    .speed(10.0)
                                    .suffix(" ms"),
                            );
                            let name = s.overlays[c]
                                .assigned
                                .and_then(|source| s.input(source.input))
                                .map_or("—", |i| i.title.as_str());
                            ui.label(name);
                            ui.end_row();
                        }
                    });
            });
        if !open {
            s.overlay_dialog = false;
        }
    }
}

// ---------------------------------------------------------------- widgets

/// The original's gear ("cog") setup button that sits left of Record, External, Stream,
/// MultiCorder and PlayList (frmmain cmdRecSetup, cmdExternal, cmdStreamingSetup,
/// cmdMultiCorderSetup, cmdPlayListSetup).
/// Add Input, Camera: the capture options the selected camera reports (Resolution, Frame Rate,
/// Video Format). They are read from the device on a worker thread when it is selected.
fn camera_mode_section(ui: &mut egui::Ui, d: &mut AddDialog, link: Option<String>) {
    if let Some((read_for, modes)) = d.cam_modes_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
        d.cam_modes_rx = None;
        if read_for == d.cam_modes_link {
            d.cam_modes = modes;
        }
    }
    let Some(link) = link else {
        d.cam_modes_link.clear();
        d.cam_modes.clear();
        d.cam_mode = None;
        d.cam_modes_rx = None;
        return;
    };
    if d.cam_modes_link != link {
        d.cam_modes_link.clone_from(&link);
        d.cam_modes.clear();
        d.cam_mode = None;
        // Capture cards expose their audio as a separate input that usually carries the card's
        // name; pick it when one matches, else leave audio off.
        let camera_name = d
            .devices
            .iter()
            .find(|x| x.link == link)
            .map(|x| x.name.to_lowercase())
            .unwrap_or_default();
        d.cam_audio = d
            .devices
            .iter()
            .filter(|x| x.link.starts_with("audio:"))
            .find(|x| {
                let audio = x.name.to_lowercase();
                !camera_name.is_empty()
                    && (audio.contains(&camera_name) || camera_name.contains(&audio))
            })
            .map(|x| x.link["audio:".len()..].to_owned());
        let (tx, rx) = std::sync::mpsc::channel();
        d.cam_modes_rx = Some(rx);
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            let modes = media::camera_modes(&link);
            let _ = tx.send((link, modes));
            ctx.request_repaint();
        });
    }
    let reading = d.cam_modes_rx.is_some();
    egui::Grid::new("add-camera-modes")
        .num_columns(2)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            let text = if reading {
                "Reading the camera's formats…"
            } else {
                "The camera did not report its formats (Auto)."
            };
            sources::camera_mode_fields(ui, u32::MAX, &d.cam_modes, None, &mut d.cam_mode, text);
            let audio: Vec<media::DeviceInfo> = d
                .devices
                .iter()
                .filter(|x| x.link.starts_with("audio:"))
                .map(|x| media::DeviceInfo {
                    name: x.name.clone(),
                    link: x.link.clone(),
                    blackmagic: false,
                })
                .collect();
            sources::camera_audio_row(ui, u32::MAX, &audio, &mut d.cam_audio);
        });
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

fn vertical_layout_window(ctx: &egui::Context, s: &mut Switcher, changed: &mut bool) {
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
