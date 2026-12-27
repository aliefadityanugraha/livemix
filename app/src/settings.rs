//! The Settings window and its output, recording and device pages.
use super::*;

mod about;
mod display;
mod external;
mod recording;
mod tally;
mod web;

// ---------------------------------------------------------------- settings window

pub(crate) use display::multiview_settings;
use display::{display_fullscreen, display_project};
pub(crate) use external::{decklink_connector, decklink_mode_picker, external_output_settings};
pub(crate) use recording::{new_file_every, recording_groups, recording_profile, stream_route};

/// The original's Settings sections, in its order (language file frmSettings.tMenu.*).
pub(crate) const SETTINGS_PAGES: [&str; 16] = [
    "Display",
    "Outputs / NDI / OMT / SRT",
    "Options",
    "Performance",
    "Decoders",
    "Recording",
    "External Output",
    "Audio",
    "Audio Outputs",
    "Web Controller",
    "Tally Lights",
    "Shortcuts",
    "Activators",
    "Scripting",
    "Alerts",
    "About",
];
/// Sections built in this version (indexes into SETTINGS_PAGES). Streaming has no page of its
/// own: its button is on the Outputs page.
pub(crate) const SETTINGS_BUILT: [usize; 16] =
    [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

pub(crate) use crate::ui_kit::{
    footer_divider as dialog_footer_divider, number_badge, primary_btn as dialog_primary_btn,
    secondary_btn as dialog_secondary_btn, section_bar as settings_section_bar,
    state_pill as state_pill_button,
};

pub(crate) fn settings_navigation(
    ui: &mut egui::Ui,
    pages: &[&str],
    built: &[usize],
    groups: &[(&str, &[usize])],
    selected: &mut usize,
    max_height: f32,
) {
    let show_group_headers = groups.len() > 1 && groups.iter().any(|(g, _)| !g.is_empty());
    let active_bg = crate::ui_kit::NAV_ACTIVE_BG;
    let hover_bg = Color32::from_white_alpha(18);
    egui::ScrollArea::vertical()
        .id_salt("settings-nav-scroll")
        .auto_shrink([false, false])
        .max_height(max_height)
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing = Vec2::new(0.0, 1.0);
            for (gi, (group, entries)) in groups.iter().enumerate() {
                if show_group_headers && !group.is_empty() {
                    if gi > 0 {
                        ui.add_space(6.0);
                    }
                    ui.horizontal(|ui| {
                        ui.add_space(12.0);
                        ui.label(
                            RichText::new(tr(ui, group))
                                .size(10.5)
                                .strong()
                                .color(TEXT_DIM.gamma_multiply(0.8)),
                        );
                    });
                    ui.add_space(2.0);
                }
                for &index in *entries {
                    let is_selected = *selected == index;
                    let is_built = built.contains(&index);
                    let w = ui.available_width();
                    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 30.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if is_selected {
                        ui.painter().rect_filled(rect, 0.0, active_bg);
                    } else if resp.hovered() {
                        ui.painter().rect_filled(rect, 0.0, hover_bg);
                    }
                    let text_color = if is_selected {
                        Color32::WHITE
                    } else if is_built {
                        ui.visuals().text_color()
                    } else {
                        TEXT_DIM.gamma_multiply(0.65)
                    };
                    let mut text = RichText::new(tr(ui, pages[index]))
                        .size(12.5)
                        .color(text_color);
                    if is_selected {
                        text = text.strong();
                    }
                    if !is_built {
                        text = text.italics();
                    }
                    let galley = egui::WidgetText::from(text).into_galley(
                        ui,
                        Some(egui::TextWrapMode::Truncate),
                        (w - 22.0).max(40.0),
                        egui::TextStyle::Button,
                    );
                    let ty = rect.center().y - galley.size().y / 2.0;
                    ui.painter()
                        .galley(egui::pos2(rect.left() + 14.0, ty), galley, text_color);
                    if resp.clicked() {
                        *selected = index;
                    }
                }
            }
        });
}

/// Number of external output rows shown in the UI (4 outputs + 1 Virtual Cam = 5 total).
const VISIBLE_OUTPUTS: usize = 4;

/// Settings table for the same routes exposed by the External cog.
pub(crate) fn output_routes(ui: &mut egui::Ui, s: &mut Switcher) {
    let choices = src_choices(s, true);
    egui::Grid::new("output-routes")
        .spacing([8.0, 7.0])
        .show(ui, |ui| {
            ui.label("");
            ui.strong(tr(ui, "Output"));
            ui.strong(tr(ui, "Source"));
            ui.strong(tr(ui, "Active"));
            ui.strong(tr(ui, "NDI"));
            ui.strong(tr(ui, "OMT"));
            ui.strong(tr(ui, "SRT"));
            ui.strong(tr(ui, "Overlays"));
            ui.strong(tr(ui, "Window"));
            ui.end_row();
            for channel in 0..VISIBLE_OUTPUTS {
                number_badge(ui, channel + 1);
                ui.label(RichText::new(format!("Output {}", channel + 1)).strong());
                let source = s.cfg.outputs[channel].source;
                let title = src_name(s, source);
                egui::ComboBox::from_id_salt(("output-route", channel))
                    .width(150.0)
                    .selected_text(title)
                    .show_ui(ui, |ui| {
                        for (value, name) in &choices {
                            ui.selectable_value(&mut s.cfg.outputs[channel].source, *value, name);
                        }
                    });
                if ui
                    .checkbox(&mut s.cfg.external_enabled[channel], "")
                    .on_hover_text(format!(
                        "Include Output {} when clicking the External button",
                        channel + 1
                    ))
                    .changed()
                {
                    s.save_settings();
                }
                if state_pill_button(ui, s.cfg.ndi_outputs[channel], "On", "Off")
                    .on_hover_text(&s.ndi_status[channel])
                    .clicked()
                {
                    s.cfg.ndi_outputs[channel] = !s.cfg.ndi_outputs[channel];
                    s.ndi_status[channel].clear();
                }
                if state_pill_button(ui, s.cfg.omt_outputs[channel], "On", "Off")
                    .on_hover_text(&s.omt_status[channel])
                    .clicked()
                {
                    s.cfg.omt_outputs[channel] = !s.cfg.omt_outputs[channel];
                    s.omt_status[channel].clear();
                }
                if state_pill_button(ui, s.srt_active[channel], "On…", "Off")
                    .on_hover_text(&s.srt_status[channel])
                    .clicked()
                {
                    s.srt_setup = Some(channel);
                }
                if state_pill_button(ui, s.cfg.outputs[channel].overlays, "All On", "Off").clicked()
                {
                    s.cfg.outputs[channel].overlays = !s.cfg.outputs[channel].overlays;
                }
                if ui
                    .add(
                        egui::Button::new(if s.external[channel].open {
                            "Close"
                        } else {
                            "Open"
                        })
                        .min_size(Vec2::new(50.0, 24.0))
                        .corner_radius(2.0),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    s.toggle_external(channel);
                }
                ui.end_row();
            }
            // 5th slot: Virtual Camera (4 External outputs + 1 Virtual Cam = 5 total).
            number_badge(ui, 5);
            ui.label(RichText::new("Virtual Cam").strong());
            let vcam_src = src_name(s, s.cfg.outputs[0].source);
            ui.label(RichText::new(vcam_src).color(TEXT_DIM))
                .on_hover_text("Shares Output 1 source with LiveMix Virtual Camera");
            if cfg!(windows) {
                if ui
                    .checkbox(&mut s.cfg.vcam_enabled, "")
                    .on_hover_text(
                        "Include LiveMix Virtual Camera when clicking the External button",
                    )
                    .changed()
                {
                    s.save_settings();
                }
            } else {
                ui.label(RichText::new("—").color(TEXT_DIM));
            }
            ui.label(RichText::new("—").color(TEXT_DIM));
            ui.label(RichText::new("—").color(TEXT_DIM));
            ui.label(RichText::new("—").color(TEXT_DIM));
            ui.label(RichText::new("—").color(TEXT_DIM));
            if cfg!(windows) {
                let registered = crate::vcam::dll_registered();
                if state_pill_button(ui, s.vcam_active, "On", "Off")
                    .on_hover_text(if !s.vcam_status.is_empty() {
                        s.vcam_status.as_str()
                    } else if registered {
                        "LiveMix Virtual Camera (DLL Registered — also toggled by External button)"
                    } else {
                        "DLL not registered. Run as Admin: regsvr32 livemix_vcam.dll"
                    })
                    .clicked()
                {
                    s.vcam_active = !s.vcam_active;
                    if !s.vcam_active {
                        s.vcam_status.clear();
                    }
                }
            } else {
                ui.label(RichText::new("Use NDI").size(11.0).color(TEXT_DIM));
            }
            ui.end_row();
        });
    if cfg!(windows) && !s.vcam_status.is_empty() {
        ui.add_space(4.0);
        ui.label(
            RichText::new(format!("Virtual Cam: {}", s.vcam_status))
                .size(11.0)
                .color(TEXT_DIM),
        );
    } else if !cfg!(windows) {
        ui.add_space(4.0);
        ui.label(
            RichText::new(
                "On macOS, enable NDI Output above and select it in NDI Virtual Input (native CoreMediaIO requires an Apple Developer ID).",
            )
            .size(11.0)
            .color(TEXT_DIM),
        );
    }
}

pub(crate) fn omt_quality(ui: &mut egui::Ui, quality: &mut u8) -> bool {
    let values = [(0, "Default"), (1, "Low"), (50, "Medium"), (100, "High")];
    let before = *quality;
    let label = values
        .iter()
        .find(|(value, _)| *value == before)
        .map_or("Default", |(_, name)| *name);
    egui::ComboBox::from_id_salt("omt-quality")
        .selected_text(format!("OMT Quality · {label}"))
        .show_ui(ui, |ui| {
            for (value, name) in values {
                ui.selectable_value(quality, value, name);
            }
        });
    *quality != before
}

pub(crate) fn srt_connection_rows(ui: &mut egui::Ui, config: &mut srt::Connection) {
    ui.label(tr(ui, "Mode"));
    egui::ComboBox::from_id_salt("srt-mode")
        .selected_text(if config.listen { "Listener" } else { "Caller" })
        .show_ui(ui, |ui| {
            ui.selectable_value(&mut config.listen, false, "Caller");
            ui.selectable_value(&mut config.listen, true, "Listener");
        });
    ui.end_row();
    if !config.listen {
        ui.label("Hostname");
        ui.text_edit_singleline(&mut config.host);
        ui.end_row();
    }
    srt_listener_rows(ui, config, &[16, 24, 32]);
    ui.label(tr(ui, "Stream ID"));
    ui.add_enabled(
        !config.listen,
        egui::TextEdit::singleline(&mut config.stream_id),
    );
    ui.end_row();
}

pub(crate) fn srt_listener_rows(ui: &mut egui::Ui, config: &mut srt::Connection, key_sizes: &[u8]) {
    ui.label("Port");
    ui.add(egui::DragValue::new(&mut config.port).range(1..=65535));
    ui.end_row();
    ui.label(tr(ui, "Latency"));
    ui.add(
        egui::DragValue::new(&mut config.latency_ms)
            .range(20..=8000)
            .suffix(" ms"),
    );
    ui.end_row();
    ui.label(tr(ui, "Passphrase"));
    ui.add(egui::TextEdit::singleline(&mut config.passphrase).password(true));
    ui.end_row();
    if !config.passphrase.is_empty() {
        ui.label(tr(ui, "Key length"));
        egui::ComboBox::from_id_salt("srt-key-bytes")
            .selected_text(format!("{} bit", u16::from(config.key_bytes) * 8))
            .show_ui(ui, |ui| {
                for &bytes in key_sizes {
                    ui.selectable_value(
                        &mut config.key_bytes,
                        bytes,
                        format!("{} bit", u16::from(bytes) * 8),
                    );
                }
            });
        ui.end_row();
    }
}

pub(crate) fn stream_log(ui: &mut egui::Ui, log: &str) {
    ui.collapsing(tr(ui, "Streaming log"), |ui| {
        if log.is_empty() {
            ui.label(tr(
                ui,
                "Start this stream to see encoder and audio diagnostics.",
            ));
        } else {
            if ui.button(tr(ui, "Copy log")).clicked() {
                ui.ctx().copy_text(log.to_owned());
            }
            egui::ScrollArea::vertical()
                .max_height(150.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    ui.monospace(log);
                });
        }
    });
}

pub(crate) fn srt_output_dialog(ctx: &egui::Context, s: &mut Switcher) {
    let Some(channel) = s.srt_setup else { return };
    let mut open = true;
    let mut close = false;
    let screen = ctx.screen_rect();
    egui::Window::new(format!("SRT Settings · Output {}", channel + 1))
        .id(egui::Id::new(("srt-settings-output", channel)))
        .open(&mut open)
        .collapsible(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .default_width(460.0)
        .max_size([
            (screen.width() - 32.0).max(360.0).min(560.0),
            (screen.height() - 48.0).max(240.0),
        ])
        .show(ctx, |ui| {
            let cfg = &mut s.cfg.srt_outputs[channel];
            let active = &mut s.srt_active[channel];
            ui.add_enabled_ui(!*active, |ui| {
                egui::Grid::new("srt-output")
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        srt_connection_rows(ui, &mut cfg.connection);
                        ui.label(tr(ui, "Video codec"));
                        egui::ComboBox::from_id_salt("srt-codec")
                            .selected_text(if cfg.hevc { "HEVC" } else { "H.264" })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut cfg.hevc, false, "H.264");
                                ui.selectable_value(&mut cfg.hevc, true, "HEVC");
                            });
                        ui.end_row();
                        ui.label(tr(ui, "Video bitrate"));
                        ui.add(
                            egui::DragValue::new(&mut cfg.video_kbps)
                                .range(100..=100_000)
                                .suffix(" kbps"),
                        );
                        ui.end_row();
                        ui.label("AAC bitrate");
                        ui.add(
                            egui::DragValue::new(&mut cfg.audio_kbps)
                                .range(32..=384)
                                .suffix(" kbps"),
                        );
                        ui.end_row();
                        ui.label(tr(ui, "Keyframe interval"));
                        ui.add(
                            egui::DragValue::new(&mut cfg.gop_seconds)
                                .range(1..=10)
                                .suffix(" s"),
                        );
                        ui.end_row();
                        ui.label(tr(ui, "Encoder"));
                        ui.checkbox(&mut cfg.hardware, stream::HARDWARE_ENCODER_LABEL);
                        ui.end_row();
                    });
            });
            ui.label(
                RichText::new("Progressive video with stereo AAC.")
                    .size(11.0)
                    .color(TEXT_DIM),
            );
            ui.label(&s.srt_status[channel]);
            stream_log(ui, &s.srt_logs[channel]);
            dialog_footer_divider(ui);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    close = dialog_primary_btn(ui, "Save and Close").clicked();
                    let toggle_label = if *active { "Stop SRT" } else { "Start SRT" };
                    if dialog_secondary_btn(ui, toggle_label).clicked() {
                        *active = !*active;
                        s.srt_status[channel].clear();
                    }
                });
            });
        });
    if !open || close {
        s.srt_setup = None;
        s.save_settings();
    }
}

pub(crate) fn external_menu(ui: &mut egui::Ui, s: &mut Switcher) {
    let button = egui::Button::new("")
        .fill(BTN_DARK)
        .min_size(Vec2::new(38.0, 30.0));
    let menu = egui::menu::menu_custom_button(ui, button, |ui| external_menu_items(ui, s));
    gear_icon(
        ui.painter(),
        menu.response.rect.center(),
        8.0,
        Color32::WHITE,
        BTN_DARK,
    );
    menu.response
        .on_hover_text("Configure Outputs, NDI, OMT and SRT")
        .context_menu(|ui| external_menu_items(ui, s));
}

pub(crate) fn external_menu_items(ui: &mut egui::Ui, s: &mut Switcher) {
    let choices = src_choices(s, true);
    if cfg!(windows) {
        if ui
            .checkbox(&mut s.cfg.vcam_enabled, "Virtual Camera (follow External)")
            .changed()
        {
            s.save_settings();
        }
        let label = if s.vcam_active {
            "Stop Virtual Camera now"
        } else {
            "Start Virtual Camera now"
        };
        if ui.button(label).clicked() {
            s.vcam_active = !s.vcam_active;
            if !s.vcam_active {
                s.vcam_status.clear();
            }
            ui.close_menu();
        }
        ui.separator();
    }
    for channel in 0..VISIBLE_OUTPUTS {
        let name = src_name(s, s.cfg.outputs[channel].source);
        ui.menu_button(format!("Output {} · {name}", channel + 1), |ui| {
            if ui
                .button(if s.external[channel].open {
                    "Close local window"
                } else {
                    "Open local window"
                })
                .clicked()
            {
                s.toggle_external(channel);
                ui.close_menu();
            }
            if s.cfg.decklink_outputs[channel].device.is_some() {
                if ui
                    .button(if s.decklink_active[channel] {
                        "Stop DeckLink output"
                    } else {
                        "Start DeckLink output"
                    })
                    .clicked()
                {
                    s.toggle_external_route(channel);
                    ui.close_menu();
                }
                if !s.decklink_status[channel].is_empty() {
                    ui.label(&s.decklink_status[channel]);
                }
            }
            if ui
                .checkbox(&mut s.cfg.outputs[channel].overlays, "Overlays")
                .changed()
            {
                s.save_settings();
            }
            if ui
                .checkbox(&mut s.cfg.ndi_outputs[channel], "NDI")
                .changed()
            {
                s.ndi_status[channel].clear();
                s.save_settings();
            }
            if !s.ndi_status[channel].is_empty() {
                ui.label(&s.ndi_status[channel]);
            }
            if ui
                .checkbox(&mut s.cfg.omt_outputs[channel], "OMT")
                .changed()
            {
                s.omt_status[channel].clear();
                s.save_settings();
            }
            if !s.omt_status[channel].is_empty() {
                ui.label(&s.omt_status[channel]);
            }
            if omt_quality(ui, &mut s.cfg.omt_quality[channel]) {
                s.save_settings();
            }
            if ui
                .button(if s.srt_active[channel] {
                    "SRT On…"
                } else {
                    "SRT Off…"
                })
                .clicked()
            {
                s.srt_setup = Some(channel);
                ui.close_menu();
            }
            ui.menu_button("Source", |ui| {
                egui::ScrollArea::vertical()
                    .max_height(260.0)
                    .show(ui, |ui| {
                        for (value, name) in &choices {
                            if ui
                                .selectable_value(&mut s.cfg.outputs[channel].source, *value, name)
                                .clicked()
                            {
                                s.save_settings();
                                ui.close_menu();
                            }
                        }
                    });
            });
        });
    }
    ui.separator();
    for (page, label) in [
        (1, "Outputs / NDI / OMT / SRT…"),
        (6, "External Output Settings…"),
    ] {
        if ui.button(label).clicked() {
            s.settings_open = true;
            s.cfg.page = page;
            ui.close_menu();
        }
    }
}

pub(crate) fn settings_page(
    ui: &mut egui::Ui,
    s: &mut Switcher,
    graphics_adapter: &str,
    encoder: &str,
    program_path: &str,
    controls: &mut controls::Controls,
) {
    let page = s.cfg.page.min(SETTINGS_PAGES.len() - 1);
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(tr(ui, SETTINGS_PAGES[page]))
                .strong()
                .size(16.0)
                .color(Color32::WHITE),
        );
    });
    ui.add_space(2.0);
    ui.separator();
    ui.add_space(6.0);
    match page {
        0 => {
            // Display
            if ui.available_width() >= 600.0 {
                ui.columns(2, |columns| {
                    display_project(&mut columns[0], s);
                    display_fullscreen(&mut columns[1], s);
                });
            } else {
                display_project(ui, s);
                ui.add_space(6.0);
                display_fullscreen(ui, s);
            }
            ui.separator();
            multiview_settings(ui, s);
        }
        2 => {
            ui.horizontal(|ui| {
                ui.label(tr(ui, "Interface language"));
                let mut language = s.cfg.language;
                egui::ComboBox::from_id_salt("interface-language")
                    .selected_text(language.label())
                    .show_ui(ui, |ui| {
                        for choice in locale::Language::all() {
                            ui.selectable_value(&mut language, choice, choice.label());
                        }
                    });
                if language != s.cfg.language {
                    s.cfg.language = language;
                    locale::set(ui.ctx(), language);
                    s.save_settings();
                }
            });
            ui.separator();
            // Options
            egui::Grid::new("set-options")
                .num_columns(2)
                .spacing([12.0, 6.0])
                .show(ui, |ui| {
                    ui.label(tr(ui, "QuickPlay Transition:"));
                    egui::ComboBox::from_id_salt("qp")
                        .selected_text(s.quickplay_effect.name())
                        .show_ui(ui, |ui| {
                            for e in ALL_EFFECTS {
                                ui.selectable_value(&mut s.quickplay_effect, e, e.name());
                            }
                        });
                    ui.end_row();
                    ui.label(tr(ui, "Duration:"));
                    ui.add(
                        egui::DragValue::new(&mut s.quickplay_ms)
                            .range(1..=9999)
                            .speed(10.0)
                            .suffix(" Milliseconds"),
                    );
                    ui.end_row();
                    ui.label(tr(ui, "Fade To Black Duration:"));
                    ui.add(
                        egui::DragValue::new(&mut s.ftb_ms)
                            .range(1..=9999)
                            .speed(10.0)
                            .suffix(" Milliseconds"),
                    );
                    ui.end_row();
                    ui.label(tr(ui, "PlayList time per Input:"));
                    ui.add(
                        egui::DragValue::new(&mut s.playlist_secs)
                            .range(1.0..=600.0)
                            .suffix(" s"),
                    );
                    ui.end_row();
                });
            ui.add_space(4.0);
            setting_toggle(
                ui,
                &mut s.pause_preview,
                "Automatically Pause Preview Input after Transition",
            );
            setting_toggle(
                ui,
                &mut s.play_active,
                "Automatically Play Output Input with Transition",
            );
            setting_toggle(
                ui,
                &mut s.restart_active,
                "Automatically Restart Output Input with Transition",
            );
            setting_toggle(
                ui,
                &mut s.cfg.preview_click,
                "Activate QuickPlay by clicking Preview Window",
            );
            setting_toggle(
                ui,
                &mut s.cfg.recording_confirm,
                "Display confirmation for Record, External, Stream and MultiCorder buttons",
            );
            setting_toggle(
                ui,
                &mut s.cfg.input_close_confirm,
                "Display confirmation for Input Close button",
            );
            ui.separator();
            setting_toggle(ui, &mut s.cfg.start_maximised, "Start Maximised");
            setting_toggle(ui, &mut s.cfg.start_fullscreen, "Start Fullscreen 1");
            setting_toggle(ui, &mut s.cfg.start_fullscreen2, "Start Fullscreen 2");
            setting_toggle(ui, &mut s.cfg.start_external, "Start External Output");
        }
        3 => {
            // Performance (names from frmSettings: lblPreviewSkip, chkLockBackBuffer,
            // chkDisableInputEffects; hardware encoder = recording key "HardwareAcceleration").
            egui::Grid::new("set-perf")
                .num_columns(2)
                .spacing([8.0, 8.0])
                .show(ui, |ui| {
                    ui.label(tr(ui, "Preview Skip:"));
                    ui.horizontal(|ui| {
                        egui::ComboBox::from_id_salt("perf-skip")
                            .selected_text(if s.cfg.preview_skip <= 1 {
                                "None".to_string()
                            } else {
                                format!("Every {} frames", s.cfg.preview_skip)
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut s.cfg.preview_skip, 1, tr(ui, "None"));
                                for n in [2u8, 3, 4] {
                                    ui.selectable_value(
                                        &mut s.cfg.preview_skip,
                                        n,
                                        format!("Every {n} frames"),
                                    );
                                }
                            });
                        ui.label(
                            RichText::new("input boxes redraw less often")
                                .size(11.0)
                                .color(TEXT_DIM),
                        );
                    });
                    ui.end_row();
                    ui.label(tr(ui, "Camera Auto mode up to:"));
                    egui::ComboBox::from_id_salt("perf-cam")
                        .selected_text(format!("{}p", s.cfg.auto_cam_max_h))
                        .show_ui(ui, |ui| {
                            for h in [480u32, 720, 1080, 2160] {
                                ui.selectable_value(&mut s.cfg.auto_cam_max_h, h, format!("{h}p"));
                            }
                        });
                    ui.end_row();
                });
            ui.add_space(4.0);
            setting_toggle(
                ui,
                &mut s.cfg.network_thumbnails,
                "Show NDI/OMT thumbnails when browsing sources",
            );
            if cfg!(windows) {
                setting_toggle(ui, &mut s.cfg.low_latency_capture, "Low Latency Capture")
                    .on_hover_text(
                        "Request the Media Foundation low-latency mode for local camera inputs.",
                    );
            }
            setting_toggle(
                ui,
                &mut s.cfg.lock_refresh,
                "Synchronize interface with display refresh",
            )
            .on_hover_text("The video clock always follows the Master Frame Rate.");
            setting_toggle(
                ui,
                &mut s.cfg.no_input_effects,
                "Disable Effects on Input Previews (input boxes skip position, crop and layers)",
            );
            setting_toggle(
                ui,
                &mut s.cfg.hw_encoder,
                "Use Hardware Encoder for recordings (when available for the selected codec)",
            );
            ui.separator();
            ui.label(format!("Graphics adapter: {graphics_adapter}"));
            #[cfg(windows)]
            {
                let adapters = ui.data_mut(|data| {
                    data.get_temp_mut_or_insert_with(
                        egui::Id::new("video-adapters"),
                        media::video_adapter_names,
                    )
                    .clone()
                });
                let active = ui.data_mut(|data| {
                    data.get_temp_mut_or_insert_with(
                        egui::Id::new("video-adapter-active"),
                        media::active_video_adapter,
                    )
                    .clone()
                });
                match active {
                    Some(name) => {
                        let memory = media::video_adapter_memory()
                            .into_iter()
                            .find(|(adapter, _)| *adapter == name)
                            .map(|(_, bytes)| bytes);
                        let size = memory
                            .map(|bytes| format!(", {:.1} GB", bytes as f64 / (1u64 << 30) as f64))
                            .unwrap_or_default();
                        ui.label(format!(
                            "D3D11 adapter (decoding and recording): {name}{size}"
                        ));
                        if memory.is_some_and(|bytes| bytes < media::MIN_COMFORTABLE_VRAM) {
                            ui.label(RichText::new("This adapter has less than 3 GB of dedicated video memory. Choose a dedicated GPU if there is one.")
                                .size(11.0).color(egui::Color32::from_rgb(0xff, 0xbe, 0x3c)));
                        }
                        if !media::renderer_matches_adapter(graphics_adapter, &name) {
                            ui.label(RichText::new("OpenGL and D3D11 use different adapters: Program frames are copied through system memory. Set LiveMix to High performance in Windows Graphics settings and choose the same adapter here, then restart.")
                                .size(11.0).color(egui::Color32::from_rgb(0xff, 0xbe, 0x3c)));
                        }
                    }
                    None => {
                        ui.label("D3D11 adapter: unavailable");
                    }
                }
                let label = match s.cfg.video_adapter.as_str() {
                    "" => "Automatic",
                    "@high" => "High performance",
                    name => name,
                };
                egui::ComboBox::from_id_salt("video-adapter")
                    .selected_text(label)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut s.cfg.video_adapter, String::new(), "Automatic");
                        ui.selectable_value(
                            &mut s.cfg.video_adapter,
                            "@high".into(),
                            "High performance",
                        );
                        for name in adapters {
                            ui.selectable_value(&mut s.cfg.video_adapter, name.clone(), name);
                        }
                    });
                ui.label("Restart LiveMix to apply the D3D11 adapter to file decoding and hardware recording. Set the OpenGL adapter in Windows Graphics settings.");
            }
            ui.label(format!("Program capture: {program_path}"));
            ui.label(format!("Program encoder: {encoder}"));
            ui.add_space(4.0);
            ui.label(RichText::new("Lower camera modes (Input Settings > General) and a lower Output Size also save work.").size(11.0).color(TEXT_DIM));
        }
        4 => {
            ui.strong(tr(ui, "File decoding"));
            setting_toggle(
                ui,
                &mut s.cfg.ffmpeg_hardware,
                "Use GPU decoding for high-resolution FFmpeg files",
            );
            if cfg!(windows) {
                setting_toggle(
                    ui,
                    &mut s.cfg.ffmpeg_all_files,
                    "Use FFmpeg for all video files",
                );
                ui.add_enabled_ui(!s.cfg.ffmpeg_all_files, |ui| {
                    ui.label(tr(ui, "Use FFmpeg for these extensions"));
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut s.cfg.ffmpeg_extensions)
                            .hint_text("*.mov, *.qt, *.mxf, *.mp4").desired_width(230.0));
                        if ui.button(tr(ui, "Common formats")).clicked() {
                            s.cfg.ffmpeg_extensions = "*.mov,*.qt,*.mxf,*.mp4".into();
                        }
                    });
                    if !s.cfg.directshow.enabled {
                        ui.label(tr(ui, "Other video files try Windows Media Foundation first, then FFmpeg if playback cannot start."));
                    }
                });
            } else {
                ui.label(tr(ui, "Video files use FFmpeg on macOS."));
            }
            ui.separator();
            ui.label(tr(ui, "FFmpeg deinterlacing"));
            let methods = ["Off", "BWDIF", "YADIF"];
            egui::ComboBox::from_id_salt("decoder-deinterlace")
                .selected_text(tr(
                    ui,
                    methods[usize::from(s.cfg.decoder_deinterlace.min(2))],
                ))
                .show_ui(ui, |ui| {
                    for (index, method) in methods.into_iter().enumerate() {
                        ui.selectable_value(
                            &mut s.cfg.decoder_deinterlace,
                            index as u8,
                            tr(ui, method),
                        );
                    }
                });
            ui.label(RichText::new(tr(ui, "Applies to interlaced video files, playlists and SRT inputs (SRT inputs read it when they connect). Only pictures the decoder flags as interlaced are changed. FFmpeg and FFprobe are required.")).color(TEXT_DIM));
            #[cfg(windows)]
            directshow_settings(ui, &mut s.cfg.directshow);
        }
        5 => {
            ui.label(tr(ui, "Default recording folder:"));
            ui.label(RichText::new(media::storage_folder().display().to_string()).color(TEXT_DIM));
            if ui.button(tr(ui, "Recording Setup…")).clicked() {
                s.rec_setup = true;
            }
            if ui.button(tr(ui, "MultiCorder Setup…")).clicked() {
                s.mc_setup = true;
            }
        }
        1 => {
            // Fullscreen 1-2 rows matching the studio Settings layout.
            let choices = src_choices(s, true);
            egui::Grid::new("fullscreen-routes")
                .spacing([8.0, 7.0])
                .show(ui, |ui| {
                    ui.label("");
                    ui.strong(tr(ui, "Fullscreen"));
                    ui.strong(tr(ui, "Source"));
                    ui.strong(tr(ui, "Overlays"));
                    ui.strong(tr(ui, "Description"));
                    ui.end_row();
                    for k in 0..2 {
                        number_badge(ui, k + 1);
                        ui.label(RichText::new(format!("Fullscreen {}", k + 1)).strong());
                        let cur = s.cfg.fs_source[k];
                        egui::ComboBox::from_id_salt(("fs-route-src", k))
                            .width(150.0)
                            .selected_text(src_name(s, cur))
                            .show_ui(ui, |ui| {
                                for (val, name) in &choices {
                                    ui.selectable_value(&mut s.cfg.fs_source[k], *val, name);
                                }
                            });
                        if state_pill_button(ui, s.cfg.fs_overlays[k], "All On", "Off").clicked() {
                            s.cfg.fs_overlays[k] = !s.cfg.fs_overlays[k];
                        }
                        let disp = s.cfg.fs_display[k];
                        ui.label(
                            RichText::new(format!("Display {}", disp + 1))
                                .size(11.5)
                                .color(TEXT_DIM),
                        );
                        ui.end_row();
                    }
                });
            ui.add_space(10.0);
            output_routes(ui, s);
            if crate::ndi::runtime_location().is_none() {
                ui.add_space(6.0);
                egui::Frame::new()
                    .fill(Color32::from_rgba_unmultiplied(245, 158, 11, 22))
                    .stroke(egui::Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(245, 158, 11, 95),
                    ))
                    .corner_radius(6.0_f32)
                    .inner_margin(egui::Margin::symmetric(10, 7))
                    .show(ui, |ui| {
                        ui.set_max_width(ui.available_width());
                        ui.add(
                            egui::Label::new(
                                RichText::new(tr(
                                    ui,
                                    "NDI Runtime not found. To use NDI Output, download and install the free NDI Tools / Runtime, then restart LiveMix.",
                                ))
                                .size(11.5)
                                .color(Color32::from_rgb(252, 211, 77)),
                            )
                            .wrap(),
                        );
                        ui.add_space(2.0);
                        ui.hyperlink_to(
                            RichText::new(tr(
                                ui,
                                "Download NDI Tools / Runtime (ndi.video/tools)",
                            ))
                            .size(11.5),
                            crate::ndi::NDI_DOWNLOAD_URL,
                        );
                    });
            }
            ui.add_space(10.0);
            settings_section_bar(ui, "Additional Outputs");
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui
                    .add(
                        egui::Button::new(tr(ui, "Streaming settings…"))
                            .min_size(Vec2::new(140.0, 26.0))
                            .corner_radius(2.0),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .on_hover_text(tr(
                        ui,
                        "RTMP, RTMPS and SRT destinations: server, key, resolution, bitrate and codec",
                    ))
                    .clicked()
                {
                    s.stream_setup = true;
                }
                ui.label(
                    RichText::new("NDI, OMT and SRT use the selected video route.")
                        .size(11.0)
                        .color(TEXT_DIM),
                );
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                setting_toggle(ui, &mut s.cfg.ext_on_top, "On Top");
                ui.add_space(12.0);
                setting_toggle(ui, &mut s.cfg.ext_hide_cursor, "Hide Cursor");
            });
        }
        6 => {
            external_output_settings(ui, s);
        }
        7 => {
            // Audio
            setting_toggle(ui, &mut s.ftb_audio, "Fade To Black includes Audio");
            setting_toggle(
                ui,
                &mut s.cfg.master_meter,
                "Show Master Audio Meter in Main Window",
            );
            setting_toggle(
                ui,
                &mut s.cfg.input_meter,
                "Show Audio Meter next to Inputs",
            );
            setting_toggle(
                ui,
                &mut s.cfg.default_auto_mix,
                "Automatically mix new inputs",
            );
            ui.horizontal(|ui| {
                ui.label(tr(ui, "Default Bus for New Inputs"));
                for (index, label) in ["Master", "A", "B"].into_iter().enumerate() {
                    ui.selectable_value(&mut s.cfg.default_audio_bus, index, label);
                }
            });
            ui.horizontal(|ui| {
                ui.label(tr(ui, "Default Input Audio Delay"));
                ui.add(
                    egui::DragValue::new(&mut s.cfg.default_audio_delay_ms)
                        .range(0..=1000)
                        .suffix(" ms"),
                );
            });
        }
        8 => {
            ui.label(tr(ui, "Headphones"));
            let label = if s.cfg.headphones_device.is_empty() {
                "System default"
            } else {
                &s.cfg.headphones_device
            };
            egui::ComboBox::from_id_salt("headphones-device")
                .selected_text(label)
                .show_ui(ui, |ui| {
                    ui.selectable_value(
                        &mut s.cfg.headphones_device,
                        String::new(),
                        "System default",
                    );
                    for name in audio::output_devices() {
                        ui.selectable_value(&mut s.cfg.headphones_device, name.clone(), name);
                    }
                });
            ui.label(tr(
                ui,
                "The selection applies the next time headphone monitoring starts.",
            ));
            ui.separator();
            let devices = audio::output_devices();
            for (index, bus) in AUDIO_BUS_NAMES.iter().enumerate() {
                ui.horizontal(|ui| {
                    ui.label(*bus);
                    let selected = &mut s.cfg.bus_devices[index];
                    let label = selected.as_deref().map_or("Off", |name| {
                        if name.is_empty() {
                            "System default"
                        } else {
                            name
                        }
                    });
                    egui::ComboBox::from_id_salt(("bus-device", index))
                        .selected_text(label)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(selected, None, "Off");
                            ui.selectable_value(selected, Some(String::new()), "System default");
                            for name in &devices {
                                ui.selectable_value(selected, Some(name.clone()), name);
                            }
                        });
                });
            }
        }
        11 => controls.shortcuts(ui, s),
        12 => controls.activators(ui, s),
        14 => {
            // Alerts
            ui.label(RichText::new("No Recording Alert").strong());
            setting_toggle(
                ui,
                &mut s.cfg.recording_alert,
                "Display alert on UI when NOT Recording",
            );
            ui.add_space(4.0);
            ui.label(RichText::new("Fade To Black Alert").strong());
            setting_toggle(
                ui,
                &mut s.cfg.ftb_alert,
                "Display alert on UI when Fade To Black (FTB) enabled",
            );
        }
        9 => web::show(ui, s),
        10 => tally::show(ui, s),
        13 => {
            ui.label("Commands: Preview 2, Cut, Fade 500, Wait 1000. One command per line.");
            ui.label(RichText::new("For decisions, start with the line // rhai and write Rhai: if program() == 2 { overlay(1); } else { cut(); }. Calls: cut() fade(ms) preview(n) overlay(n) sleep(ms) command(\"Name\", args…) log(text); reads: program() preview() recording() streaming() inputs() input_name(n).")
                .size(11.0).color(TEXT_DIM));
            ui.add(
                egui::TextEdit::multiline(&mut s.script)
                    .code_editor()
                    .desired_rows(9),
            );
            ui.horizontal(|ui| {
                if ui.button("Run").clicked() {
                    if let Err(error) = s.automation.start(&s.script) {
                        s.notice(&error);
                    }
                }
                if ui
                    .add_enabled(s.automation.active(), egui::Button::new("Stop script"))
                    .clicked()
                {
                    s.automation.stop();
                }
            });
        }
        15 => about::show(ui, s),
        _ => {
            ui.label(RichText::new("This section is unavailable in this build.").color(TEXT_DIM));
        }
    }
}

// ---------------------------------------------------------------- dialogs

/// Streaming destinations offered in Streaming Settings (frmStreaming "Destination"); each fills
/// in its usual RTMP address.
pub(crate) const STREAM_DESTS: [(&str, &str); 5] = [
    ("Custom RTMP Server", ""),
    ("YouTube RTMPS", "rtmps://a.rtmps.youtube.com/live2"),
    ("Facebook", "rtmps://live-api-s.facebook.com:443/rtmp/"),
    ("Twitch", "rtmp://live.twitch.tv/app"),
    ("Custom SRT Server", "srt://"),
];
#[cfg(windows)]
pub(crate) fn directshow_settings(ui: &mut egui::Ui, config: &mut settings_xml::DirectShow) {
    ui.separator();
    ui.strong("DirectShow");
    setting_toggle(
        ui,
        &mut config.enabled,
        "Use DirectShow for files outside the FFmpeg list",
    );
    ui.label("Reopen the input after changing these settings. Audio continues through FFmpeg.");
    let filters = ui.ctx().data_mut(|data| {
        data.get_temp_mut_or_insert_with(
            egui::Id::new("directshow-filters"),
            directshow::filter_names,
        )
        .clone()
    });
    let property_job = ui.id().with("directshow-properties");
    let job: std::sync::Arc<std::sync::Mutex<Option<Result<(), String>>>> = ui.data_mut(|data| {
        data.get_temp_mut_or_insert_with(property_job, || {
            std::sync::Arc::new(std::sync::Mutex::new(None::<Result<(), String>>))
        })
        .clone()
    });
    let busy = ui
        .data(|data| data.get_temp::<bool>(property_job.with("busy")))
        .unwrap_or(false);
    let result = job.lock().unwrap().take();
    if let Some(result) = result {
        ui.data_mut(|data| {
            data.insert_temp(property_job.with("busy"), false);
            data.insert_temp(property_job.with("error"), result.err().unwrap_or_default());
        });
    }
    if busy {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(200));
    }
    egui::Grid::new("directshow-decoders")
        .num_columns(3)
        .spacing([16.0, 8.0])
        .show(ui, |ui| {
            for (label, value) in [
                ("MPEG-2 Video", &mut config.mpeg_video),
                ("H.264 Video", &mut config.h264_video),
            ] {
                ui.label(label);
                let selected = if value.is_empty() {
                    "Auto"
                } else {
                    value.as_str()
                };
                egui::ComboBox::from_id_salt(label)
                    .selected_text(selected)
                    .show_ui(ui, |ui| {
                        ui.selectable_value(value, String::new(), "Auto");
                        for name in &filters {
                            if !config
                                .blocked
                                .iter()
                                .any(|blocked| name.eq_ignore_ascii_case(blocked))
                            {
                                ui.selectable_value(value, name.clone(), name);
                            }
                        }
                    });
                if ui
                    .add_enabled(!busy && !value.is_empty(), egui::Button::new("Properties"))
                    .clicked()
                {
                    let name = value.clone();
                    let job = job.clone();
                    ui.data_mut(|data| data.insert_temp(property_job.with("busy"), true));
                    std::thread::spawn(move || {
                        *job.lock().unwrap() = Some(directshow::filter_properties(name))
                    });
                }
                ui.end_row();
            }
        });
    if let Some(error) = ui
        .data(|data| data.get_temp::<String>(property_job.with("error")))
        .filter(|error| !error.is_empty())
    {
        ui.label(error);
    }
    ui.collapsing("Blocked Filter List", |ui| {
        let mut names = filters;
        names.extend(config.blocked.iter().cloned());
        names.sort_unstable();
        names.dedup();
        egui::ScrollArea::vertical()
            .id_salt("directshow-filter-list")
            .max_height(200.0)
            .show(ui, |ui| {
                for name in names {
                    let mut blocked = config
                        .blocked
                        .iter()
                        .any(|value| value.eq_ignore_ascii_case(&name));
                    if setting_toggle(ui, &mut blocked, &name).changed() {
                        if blocked {
                            config.blocked.push(name);
                        } else {
                            config
                                .blocked
                                .retain(|value| !value.eq_ignore_ascii_case(&name));
                        }
                    }
                }
            });
    });
}
