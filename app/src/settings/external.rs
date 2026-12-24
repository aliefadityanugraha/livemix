//! Settings → External Output, Virtual Camera and DeckLink route controls.

use super::*;

pub(crate) fn decklink_connector(ui: &mut egui::Ui, id: impl std::hash::Hash, port: &mut u32) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(decklink::connection_name(*port))
        .show_ui(ui, |ui| {
            for (label, value) in decklink::CONNECTIONS {
                ui.selectable_value(port, value, label);
            }
        });
}

pub(crate) fn decklink_mode_picker(
    ui: &mut egui::Ui,
    id: &str,
    device: usize,
    playback: bool,
    mode: &mut u32,
) {
    let generation = ui
        .data(|d| d.get_temp::<u64>(egui::Id::new("decklink-device-generation")))
        .unwrap_or(0);
    let modes_key = ui.id().with((id, device, generation));
    let modes = ui
        .data(|d| d.get_temp::<Vec<decklink::Mode>>(modes_key))
        .unwrap_or_else(|| {
            let modes = decklink::display_modes(device, playback);
            ui.data_mut(|d| d.insert_temp(modes_key, modes.clone()));
            modes
        });
    let auto = if playback {
        "Auto (project format)"
    } else {
        "Auto (detect signal)"
    };
    let selected = modes
        .iter()
        .find(|m| m.mode == *mode)
        .map(|m| m.label())
        .unwrap_or_else(|| {
            if *mode == 0 {
                auto.into()
            } else {
                "Unavailable mode".into()
            }
        });
    egui::ComboBox::from_id_salt(id)
        .selected_text(selected)
        .show_ui(ui, |ui| {
            ui.selectable_value(mode, 0, auto);
            for m in &modes {
                ui.selectable_value(mode, m.mode, m.label());
            }
        });
}

/// Broadcast formats for the External Renderer, picked in one step: label, OUTPUT_SIZES index,
/// FRAME_RATES index (DeckLink frame rate, so 1080i59.94 is 29.97 interlaced) and interlacing.
pub(crate) const EXTERNAL_PRESETS: [(&str, u8, u8, bool); 13] = [
    ("720p50", 5, 5, false),
    ("720p59.94", 5, 6, false),
    ("1080i50", 6, 2, true),
    ("1080i59.94", 6, 3, true),
    ("1080p23.98", 6, 0, false),
    ("1080p25", 6, 2, false),
    ("1080p29.97", 6, 3, false),
    ("1080p50", 6, 5, false),
    ("1080p59.94", 6, 6, false),
    ("2160p25", 8, 2, false),
    ("2160p29.97", 8, 3, false),
    ("2160p50", 8, 5, false),
    ("2160p59.94", 8, 6, false),
];

/// The preset a route's size, rate and interlacing match, if any.
pub(crate) fn external_preset(route: &crate::model::DeckLinkRoute) -> Option<&'static str> {
    EXTERNAL_PRESETS
        .iter()
        .find(|(_, size, rate, interlaced)| {
            route.format_size == Some(*size)
                && route.format_rate == Some(*rate)
                && route.format_interlaced == *interlaced
        })
        .map(|preset| preset.0)
}

pub(crate) fn external_output_settings(ui: &mut egui::Ui, s: &mut Switcher) {
    let key = ui.id().with("external-output-channel");
    let mut tab = ui
        .data(|d| d.get_temp::<usize>(key))
        .unwrap_or(0)
        .min(VISIBLE_OUTPUTS); // 0..4 = Output 1..4, 4 = Virtual Cam
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let width = ((ui.available_width() - 6.0 * 4.0) / 5.0).max(70.0);
        for index in 0..VISIBLE_OUTPUTS {
            let live = s.external[index].open || s.decklink_active[index];
            let en = s.cfg.external_enabled[index];
            let label = if live {
                RichText::new(format!("● Output {}", index + 1))
                    .color(Color32::from_rgb(0xef, 0x44, 0x44))
            } else if en {
                RichText::new(format!("● Output {}", index + 1))
                    .color(Color32::from_rgb(0x22, 0xc5, 0x5e))
            } else {
                RichText::new(format!("Output {}", index + 1))
            };
            if ui
                .add_sized(
                    [width, 32.0],
                    egui::Button::new(label).selected(index == tab),
                )
                .on_hover_cursor(egui::CursorIcon::PointingHand)
                .clicked()
            {
                tab = index;
            }
        }
        let vcam_label = if s.vcam_active {
            RichText::new("● Virtual Cam").color(Color32::from_rgb(0xef, 0x44, 0x44))
        } else if cfg!(windows) && s.cfg.vcam_enabled {
            RichText::new("● Virtual Cam").color(Color32::from_rgb(0x22, 0xc5, 0x5e))
        } else {
            RichText::new("Virtual Cam")
        };
        if ui
            .add_sized(
                [width, 32.0],
                egui::Button::new(vcam_label).selected(tab == VISIBLE_OUTPUTS),
            )
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            tab = VISIBLE_OUTPUTS;
        }
    });
    ui.data_mut(|d| d.insert_temp(key, tab));
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);

    // Tab 5: Virtual Camera
    if tab == VISIBLE_OUTPUTS {
        let src = src_name(s, s.cfg.outputs[0].source);
        let registered = cfg!(windows) && crate::vcam::dll_registered();
        if cfg!(windows) {
            egui::Grid::new("vcam-settings-grid")
                .num_columns(2)
                .spacing([16.0, 10.0])
                .show(ui, |ui| {
                    ui.label(tr(ui, "Status"));
                    ui.horizontal(|ui| {
                        if ui
                            .button(if s.vcam_active { "Stop" } else { "Start" })
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            s.vcam_active = !s.vcam_active;
                            if !s.vcam_active {
                                s.vcam_status.clear();
                            }
                        }
                        if s.vcam_active {
                            ui.label(
                                RichText::new("Live")
                                    .strong()
                                    .color(Color32::from_rgb(0x10, 0xb9, 0x81)),
                            );
                        } else {
                            ui.label(RichText::new("Stopped").color(TEXT_DIM));
                        }
                    });
                    ui.end_row();
                    ui.label(tr(ui, "Follow External"));
                    if setting_toggle(
                        ui,
                        &mut s.cfg.vcam_enabled,
                        "Start Virtual Camera when clicking the External button",
                    )
                    .changed()
                    {
                        s.save_settings();
                    }
                    ui.end_row();
                    ui.label(tr(ui, "Source"));
                    ui.label(format!("{src} (follows Output 1)"));
                    ui.end_row();
                    ui.label(tr(ui, "Driver"));
                    let has_dll = crate::vcam::dll_path().is_some();
                    ui.vertical(|ui| {
                        if registered {
                            ui.label(
                                RichText::new("DLL Registered · Ready for Zoom / Meet / Teams / OBS")
                                    .color(Color32::from_rgb(0x10, 0xb9, 0x81)),
                            );
                        } else if has_dll {
                            ui.label(
                                RichText::new("DLL found, not registered yet.")
                                    .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
                            );
                        } else {
                            ui.label(
                                RichText::new(
                                    "livemix_vcam.dll not found next to livemix.exe.",
                                )
                                .color(Color32::from_rgb(0xef, 0x44, 0x44)),
                            );
                        }
                        if has_dll {
                            ui.add_space(2.0);
                            ui.horizontal(|ui| {
                                if registered {
                                    if ui
                                        .button("Unregister Virtual Camera")
                                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                                        .on_hover_text(
                                            "Opens a Windows Admin prompt (UAC) to remove the DirectShow Virtual Camera filter",
                                        )
                                        .clicked()
                                    {
                                        match crate::vcam::unregister_dll() {
                                            Ok(()) => {
                                                s.vcam_status =
                                                    "UAC prompt opened to unregister Virtual Camera."
                                                        .into();
                                            }
                                            Err(err) => s.vcam_status = err,
                                        }
                                    }
                                } else if ui
                                    .button(
                                        RichText::new("Register Virtual Camera")
                                            .strong()
                                            .color(Color32::from_rgb(0x10, 0xb9, 0x81)),
                                    )
                                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                                    .on_hover_text(
                                        "Opens a Windows Admin prompt (UAC) to register livemix_vcam.dll",
                                    )
                                    .clicked()
                                {
                                    match crate::vcam::register_dll() {
                                        Ok(()) => {
                                            s.vcam_status =
                                                "UAC prompt opened — accept to finish registration."
                                                    .into();
                                        }
                                        Err(err) => s.vcam_status = err,
                                    }
                                }
                            });
                        }
                    });
                    ui.end_row();
                    if !s.vcam_status.is_empty() {
                        ui.label(tr(ui, "Details"));
                        ui.label(RichText::new(&s.vcam_status).color(TEXT_DIM));
                        ui.end_row();
                    }
                });
        } else {
            ui.label(
                "On macOS, enable NDI Output under Outputs / NDI / OMT / SRT and select it in NDI Virtual Input (native CoreMediaIO requires an Apple Developer ID).",
            );
        }
        return;
    }

    // Tabs 1–4: Output 1..4
    let channel = tab;
    let devices = decklink::devices_cached();
    let choices = src_choices(s, true);
    let source_name = src_name(s, s.cfg.outputs[channel].source);
    let (width, height) = s.cfg.out_dims();
    let fps = s.cfg.frame_rate();
    let window_open = s.external[channel].open;
    let renderer_active = s.decklink_active[channel];
    let mut toggle_window = false;
    let mut toggle_renderer = false;
    let before = s.cfg.decklink_outputs[channel].device;
    let name = before.map_or_else(
        || "None".into(),
        |index| {
            devices
                .iter()
                .find(|d| d.index == index)
                .map(|d| d.name.clone())
                .unwrap_or_else(|| format!("Device {} unavailable", index + 1))
        },
    );

    ui.push_id(channel, |ui| {
        egui::Grid::new("external-basic-form")
            .num_columns(2)
            .spacing([16.0, 10.0])
            .show(ui, |ui| {
                ui.label(tr(ui, "Follow External"));
                if setting_toggle(
                    ui,
                    &mut s.cfg.external_enabled[channel],
                    format!("Include Output {} when clicking the External button", channel + 1),
                )
                .changed()
                {
                    s.save_settings();
                }
                ui.end_row();
                ui.label(tr(ui, "Source"));
                egui::ComboBox::from_id_salt("external-source")
                    .selected_text(source_name)
                    .show_ui(ui, |ui| {
                        for (value, label) in choices {
                            ui.selectable_value(&mut s.cfg.outputs[channel].source, value, label);
                        }
                    });
                ui.end_row();
                ui.label(tr(ui, "Local Window"));
                ui.horizontal(|ui| {
                    toggle_window = ui
                        .button(if window_open { "Close" } else { "Open" })
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked();
                    egui::ComboBox::from_id_salt("ext-size")
                        .selected_text(EXT_SIZES[s.cfg.ext_size.min(2) as usize].0)
                        .show_ui(ui, |ui| {
                            for (index, (label, _)) in EXT_SIZES.iter().enumerate() {
                                ui.selectable_value(&mut s.cfg.ext_size, index as u8, *label);
                            }
                        });
                    ui.checkbox(&mut s.cfg.outputs[channel].overlays, tr(ui, "Overlays"));
                });
                ui.end_row();
                ui.label(tr(ui, "Project Format"));
                ui.label(
                    RichText::new(format!("{width} × {height} · {fps:.2} fps")).color(TEXT_DIM),
                );
                ui.end_row();
            });

        ui.add_space(10.0);
        let has_decklink = before.is_some();
        let header_text = if has_decklink {
            format!("DeckLink Hardware Output ({name})")
        } else {
            "DeckLink Hardware Output (Optional / SDI)".into()
        };
        let route = &mut s.cfg.decklink_outputs[channel];
        egui::CollapsingHeader::new(header_text)
            .id_salt(("ext-decklink-adv", channel))
            .default_open(has_decklink)
            .show(ui, |ui| {
                egui::Grid::new("external-decklink-form")
                    .num_columns(2)
                    .spacing([16.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Device");
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("decklink-output-device")
                                .width(190.0)
                                .selected_text(&name)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut route.device, None, tr(ui, "None"));
                                    for device in devices.iter().filter(|device| device.playback) {
                                        ui.selectable_value(
                                            &mut route.device,
                                            Some(device.index),
                                            &device.name,
                                        );
                                    }
                                });
                            toggle_renderer = ui
                                .add_enabled(
                                    route.device.is_some(),
                                    egui::Button::new(if renderer_active { "Stop" } else { "Start" }),
                                )
                                .clicked();
                        });
                        ui.end_row();
                        ui.label("Format preset");
                        ui.add_enabled_ui(route.mode == 0, |ui| {
                            let current = if route.format_size.is_none()
                                && route.format_rate.is_none()
                            {
                                "Project format"
                            } else {
                                external_preset(route).unwrap_or("Custom")
                            };
                            egui::ComboBox::from_id_salt("renderer-preset")
                                .selected_text(current)
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(
                                            current == "Project format",
                                            "Project format",
                                        )
                                        .clicked()
                                    {
                                        route.format_size = None;
                                        route.format_rate = None;
                                        route.format_interlaced = false;
                                    }
                                    for (label, size, rate, interlaced) in EXTERNAL_PRESETS {
                                        if ui.selectable_label(current == label, label).clicked() {
                                            route.format_size = Some(size);
                                            route.format_rate = Some(rate);
                                            route.format_interlaced = interlaced;
                                        }
                                    }
                                });
                        });
                        ui.end_row();
                        ui.label("Output Size");
                        ui.add_enabled_ui(route.mode == 0, |ui| {
                            let label = route
                                .format_size
                                .and_then(|i| OUTPUT_SIZES.get(i as usize))
                                .map_or_else(
                                    || format!("{width} × {height} · project"),
                                    |(w, h)| format!("{w} × {h}"),
                                );
                            egui::ComboBox::from_id_salt("renderer-size")
                                .selected_text(label)
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut route.format_size, None, "Project size");
                                    for (i, (w, h)) in OUTPUT_SIZES.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut route.format_size,
                                            Some(i as u8),
                                            format!("{w} × {h}"),
                                        );
                                    }
                                });
                        });
                        ui.end_row();
                        ui.label("Frame Rate");
                        ui.add_enabled_ui(route.mode == 0, |ui| {
                            egui::ComboBox::from_id_salt("renderer-rate")
                                .selected_text(
                                    route
                                        .format_rate
                                        .and_then(|i| FRAME_RATES.get(i as usize))
                                        .map_or("Project rate", |(label, _)| *label),
                                )
                                .show_ui(ui, |ui| {
                                    ui.selectable_value(&mut route.format_rate, None, "Project rate");
                                    for (i, (label, _)) in FRAME_RATES.iter().enumerate() {
                                        ui.selectable_value(
                                            &mut route.format_rate,
                                            Some(i as u8),
                                            *label,
                                        );
                                    }
                                });
                            if route.format_rate.is_some() {
                                ui.checkbox(&mut route.format_interlaced, "Interlaced");
                            }
                        });
                        ui.end_row();
                        ui.label("Mode");
                        ui.add_enabled_ui(route.device.is_some(), |ui| {
                            if let Some(device) = route.device {
                                decklink_mode_picker(
                                    ui,
                                    "decklink-output-mode",
                                    device,
                                    true,
                                    &mut route.mode,
                                );
                            } else {
                                ui.label(RichText::new("Select a device").color(TEXT_DIM));
                            }
                        });
                        ui.end_row();
                        ui.label("Port");
                        if cfg!(windows) {
                            ui.add_enabled_ui(route.device.is_some(), |ui| {
                                decklink_connector(ui, "decklink-output-port", &mut route.port)
                            });
                        } else {
                            ui.label("Desktop Video Setup");
                        }
                        ui.end_row();
                        ui.label("Audio Channels");
                        ui.add_enabled_ui(!route.key_fill, |ui| {
                            setting_toggle(
                                ui,
                                &mut route.multichannel_audio,
                                "16 channels (Master, A–G)",
                            );
                        });
                        ui.end_row();
                        ui.label("Stereo audio bus");
                        ui.add_enabled_ui(!route.key_fill && !route.multichannel_audio, |ui| {
                            egui::ComboBox::from_id_salt("external-audio-bus")
                                .selected_text(
                                    AUDIO_BUS_NAMES[usize::from(route.audio_bus.min(7))],
                                )
                                .show_ui(ui, |ui| {
                                    for (index, name) in AUDIO_BUS_NAMES.into_iter().enumerate() {
                                        ui.selectable_value(&mut route.audio_bus, index as u8, name);
                                    }
                                });
                        });
                        ui.end_row();
                        ui.label("Audio Delay");
                        ui.add_enabled(
                            !route.key_fill,
                            egui::DragValue::new(&mut route.audio_delay_ms)
                                .range(0..=1000)
                                .suffix(" ms"),
                        );
                        ui.end_row();
                        ui.label("Alpha Channel");
                        setting_toggle(ui, &mut route.key_fill, "Key + Fill (Graphics Only)")
                            .on_hover_text(
                                "Send active Program overlays over transparent video. Requires DeckLink external keying.",
                            );
                        ui.end_row();
                        ui.label("Pixel format");
                        ui.add_enabled_ui(!route.key_fill, |ui| {
                            setting_toggle(ui, &mut route.ten_bit, "10-bit YUV (v210)");
                        });
                        ui.end_row();
                    });
                if route.device.is_none() && !devices.iter().any(|device| device.playback) {
                    ui.label(
                        RichText::new(tr(ui, "No DeckLink playback device detected."))
                            .size(11.0)
                            .color(TEXT_DIM),
                    );
                }
            });
    });

    let route = &mut s.cfg.decklink_outputs[channel];
    let device_changed = before != route.device;
    if device_changed {
        route.mode = 0;
        route.port = 0;
        s.decklink_active[channel] = false;
        s.decklink_status[channel].clear();
    }
    if toggle_window {
        s.toggle_external(channel);
    }
    if toggle_renderer && !device_changed {
        s.toggle_external_route(channel);
    }
    if s.cfg.decklink_outputs[channel].device.is_some() && !s.decklink_status[channel].is_empty() {
        ui.label(&s.decklink_status[channel]);
    }
}


#[cfg(test)]
mod external_preset_tests {
    use super::{external_preset, EXTERNAL_PRESETS};
    use crate::model::{DeckLinkRoute, FRAME_RATES, OUTPUT_SIZES};

    #[test]
    fn presets_name_broadcast_formats_and_are_recognised() {
        for (label, size, rate, interlaced) in EXTERNAL_PRESETS {
            let (w, h) = OUTPUT_SIZES[usize::from(size)];
            let fps = FRAME_RATES[usize::from(rate)].1;
            // Interlaced labels give the field rate; DeckLink modes use the frame rate.
            let named = if interlaced { fps * 2.0 } else { fps };
            assert!(label.starts_with(&h.to_string()), "{label} is {w}x{h}");
            assert!(
                label.contains(if interlaced { 'i' } else { 'p' }),
                "{label}"
            );
            assert!(
                (label[label.find(['i', 'p']).unwrap() + 1..]
                    .parse::<f32>()
                    .unwrap()
                    - named)
                    .abs()
                    < 0.02,
                "{label} at {fps}"
            );
            let route = DeckLinkRoute {
                format_size: Some(size),
                format_rate: Some(rate),
                format_interlaced: interlaced,
                ..Default::default()
            };
            assert_eq!(external_preset(&route), Some(label));
        }
        assert_eq!(external_preset(&DeckLinkRoute::default()), None);
    }
}
