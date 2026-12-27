//! Settings → About page (product info, features, runtime diagnostics and license notices).

use super::*;

const LABEL_COL_W: f32 = 152.0;

fn about_card(
    ui: &mut egui::Ui,
    tokens: &crate::ui::theme::ThemeTokens,
    add: impl FnOnce(&mut egui::Ui),
) {
    let w = ui.available_width();
    egui::Frame::new()
        .fill(tokens.card_bg)
        .stroke(egui::Stroke::new(1.0_f32, tokens.border_subtle))
        .corner_radius(tokens.corner_card)
        .inner_margin(egui::Margin::same(12))
        .show(ui, |ui| {
            ui.set_width((w - 26.0).max(160.0));
            add(ui);
        });
}

fn info_row(ui: &mut egui::Ui, label: &str, value: &str, value_color: Color32) {
    let total_w = ui.available_width();
    let label_w = LABEL_COL_W.min(total_w * 0.42);
    let val_w = (total_w - label_w - 8.0).max(80.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        ui.allocate_ui_with_layout(
            Vec2::new(label_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add(
                    egui::Label::new(RichText::new(tr(ui, label)).size(11.5).color(TEXT_DIM))
                        .wrap(),
                );
            },
        );
        ui.allocate_ui_with_layout(
            Vec2::new(val_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.add(egui::Label::new(RichText::new(value).size(11.5).color(value_color)).wrap());
            },
        );
    });
}

fn feature_bullet(ui: &mut egui::Ui, title: &str, desc: &str) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new("·").strong().size(12.0).color(TEXT_DIM));
        let mut job = egui::text::LayoutJob::default();
        let font_id = egui::FontId::proportional(11.5);
        job.append(
            &format!("{title}: "),
            0.0,
            egui::TextFormat {
                font_id: font_id.clone(),
                color: ui.visuals().text_color(),
                ..Default::default()
            },
        );
        job.append(
            desc,
            0.0,
            egui::TextFormat {
                font_id,
                color: TEXT_DIM,
                ..Default::default()
            },
        );
        ui.add(egui::Label::new(job).wrap());
    });
}

pub(crate) fn show(ui: &mut egui::Ui, s: &Switcher) {
    let tokens = s.cfg.theme_cfg.preset.tokens();

    // 1. Application Header Card
    about_card(ui, &tokens, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(RichText::new("LiveMix").strong().size(18.0));
            egui::Frame::new()
                .fill(tokens.accent_soft)
                .stroke(egui::Stroke::new(
                    1.0_f32,
                    tokens.accent.gamma_multiply(0.5),
                ))
                .corner_radius(tokens.corner_pill)
                .inner_margin(egui::Margin::symmetric(7, 2))
                .show(ui, |ui| {
                    ui.label(
                        RichText::new(format!("v{}", env!("CARGO_PKG_VERSION")))
                            .size(11.0)
                            .strong()
                            .color(tokens.accent),
                    );
                });
            ui.label(
                RichText::new("by aliefadityanugraha")
                    .size(11.5)
                    .color(TEXT_DIM),
            );
        });
        ui.add_space(4.0);
        ui.add(egui::Label::new(tr(ui, env!("CARGO_PKG_DESCRIPTION"))).wrap());
        ui.add_space(4.0);
        ui.add(
            egui::Label::new(
                RichText::new(format!(
                    "Platform: {} ({}) · Rust + egui/eframe",
                    std::env::consts::OS,
                    std::env::consts::ARCH
                ))
                .size(11.5)
                .color(TEXT_DIM),
            )
            .wrap(),
        );
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.hyperlink_to("GitHub Repository", env!("CARGO_PKG_REPOSITORY"));
            ui.label(RichText::new("·").color(TEXT_DIM));
            ui.hyperlink_to("Website & Docs", env!("CARGO_PKG_HOMEPAGE"));
            ui.label(RichText::new("·").color(TEXT_DIM));
            ui.hyperlink_to(
                "Releases",
                "https://github.com/aliefadityanugraha/livemix/releases",
            );
            ui.label(RichText::new("·").color(TEXT_DIM));
            ui.hyperlink_to(
                "Report Issue",
                "https://github.com/aliefadityanugraha/livemix/issues",
            );
        });
    });

    ui.add_space(8.0);

    // 2. Key Capabilities Card
    about_card(ui, &tokens, |ui| {
        ui.label(RichText::new(tr(ui, "Key Features")).strong().size(13.0));
        ui.add_space(4.0);
        feature_bullet(
            ui,
            "Dual-Output Production",
            "Simultaneous 16:9 Program & 9:16 Vertical Layout Editor with safe zones, overlays, and rotation.",
        );
        feature_bullet(
            ui,
            "Live Caption & Subtitles",
            "Background Chrome/Edge Web Speech, offline local Whisper AI, Deepgram Cloud, animated presets, and SRT/VTT export.",
        );
        feature_bullet(
            ui,
            "Graphics & Live Data",
            "GT Title Editor, real-time Event Timer, Scoreboard, and JSON/CSV Live Data bindings.",
        );
        feature_bullet(
            ui,
            "Broadcast Audio & Replay",
            "Multi-bus Audio Mixer (Master + Bus A-G), ITU-R BS.1770 loudness, CLAP audio plugins, and multi-angle Instant Replay.",
        );
        feature_bullet(
            ui,
            "I/O & Control",
            "RTMP, SRT, NDI, OMT, Blackmagic DeckLink, Virtual Camera, Web Controller, Tally Lights, and portable .zip Project Bundles.",
        );
    });

    ui.add_space(8.0);

    // 3. System & Runtime Diagnostics Card
    about_card(ui, &tokens, |ui| {
        ui.label(
            RichText::new(tr(ui, "System & Runtime"))
                .strong()
                .size(13.0),
        );
        ui.add_space(5.0);
        ui.spacing_mut().item_spacing.y = 4.0;

        let text_col = ui.visuals().text_color();
        let backend = if cfg!(windows) {
            "Media Foundation"
        } else if cfg!(target_os = "macos") {
            "AVFoundation"
        } else if cfg!(target_os = "linux") {
            "V4L2 / FFmpeg"
        } else {
            "Native"
        };
        let bmd = if media::blackmagic_driver_installed() {
            "available"
        } else {
            "not found"
        };
        let ndi_path = crate::ndi::runtime_location();
        let ndi_text = ndi_path.as_deref().unwrap_or("not found");
        let browser_text = s
            .caption
            .detected_browser
            .unwrap_or("not found (install Chrome or Edge)");
        let data_folder = crate::media::storage_folder().display().to_string();

        info_row(ui, "Project Format", &s.cfg.format_label(), text_col);
        info_row(ui, "Active Inputs", &s.inputs.len().to_string(), text_col);
        info_row(
            ui,
            "Theme & Motion",
            &format!(
                "{} ({})",
                s.cfg.theme_cfg.preset.label(),
                s.cfg.theme_cfg.motion.label()
            ),
            text_col,
        );
        info_row(
            ui,
            "Video Backend",
            &format!("{backend} · Blackmagic driver {bmd}"),
            text_col,
        );
        info_row(ui, "FFmpeg", &crate::stream::ffmpeg_location(), text_col);
        info_row(
            ui,
            "NDI Runtime",
            ndi_text,
            if ndi_path.is_some() {
                text_col
            } else {
                TEXT_DIM
            },
        );
        if ndi_path.is_none() {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.add(
                    egui::Label::new(
                        RichText::new(tr(
                            ui,
                            "To use NDI, install NDI Tools / Runtime and restart LiveMix:",
                        ))
                        .size(11.0)
                        .color(TEXT_DIM),
                    )
                    .wrap(),
                );
                ui.hyperlink_to(
                    RichText::new("ndi.video/tools").size(11.0),
                    crate::ndi::NDI_DOWNLOAD_URL,
                );
            });
        }
        info_row(
            ui,
            "Live Caption (Local AI)",
            &s.caption.local_status.summary(),
            text_col,
        );
        info_row(
            ui,
            "Speech Browser",
            browser_text,
            if s.caption.detected_browser.is_some() {
                text_col
            } else {
                TEXT_DIM
            },
        );
        info_row(ui, "Data Folder", &data_folder, TEXT_DIM);
    });

    ui.add_space(8.0);

    // 4. Licenses & Attributions Card
    about_card(ui, &tokens, |ui| {
        ui.label(
            RichText::new(tr(ui, "Licenses & Attributions"))
                .strong()
                .size(13.0),
        );
        ui.add_space(3.0);
        ui.add(
            egui::Label::new(
                RichText::new(
                    "Built with Rust, egui/eframe, FFmpeg, whisper.cpp, cpal, and Poppins font (SIL OFL 1.1).",
                )
                .size(11.5)
                .color(TEXT_DIM),
            )
            .wrap(),
        );
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(5.0);
        ui.label(RichText::new("NDI® License & Attribution").strong());
        ui.label(
            RichText::new("NDI® is a registered trademark of Vizrt NDI AB.")
                .size(11.5)
                .color(TEXT_DIM),
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.hyperlink_to("ndi.video", "https://ndi.video/");
            ui.label(RichText::new("·").color(TEXT_DIM));
            ui.hyperlink_to("Download NDI Tools", crate::ndi::NDI_DOWNLOAD_URL);
            ui.label(RichText::new("·").color(TEXT_DIM));
            ui.hyperlink_to("NDI Legal / License", "https://ndi.video/legal/");
            ui.label(RichText::new("·").color(TEXT_DIM));
            ui.hyperlink_to("NDI SDK Download", "https://ndi.video/download-ndi-sdk/");
        });
        ui.add_space(4.0);
        egui::CollapsingHeader::new(tr(ui, "View NDI Runtime Notice (NDI-LICENSE.txt)"))
            .default_open(false)
            .show(ui, |ui| {
                let mut notice = include_str!("../../../docs/NDI-LICENSE.txt");
                ui.add(
                    egui::TextEdit::multiline(&mut notice)
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(10)
                        .desired_width(f32::INFINITY)
                        .interactive(true),
                );
            });
        ui.add_space(2.0);
        egui::CollapsingHeader::new(tr(ui, "View Third-Party MIT Notices (THIRD-PARTY-MIT.txt)"))
            .default_open(false)
            .show(ui, |ui| {
                let mut notice = include_str!("../../../docs/THIRD-PARTY-MIT.txt");
                ui.add(
                    egui::TextEdit::multiline(&mut notice)
                        .font(egui::TextStyle::Monospace)
                        .desired_rows(10)
                        .desired_width(f32::INFINITY)
                        .interactive(true),
                );
            });
    });
}
