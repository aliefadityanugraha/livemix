//! Settings → Web Controller page (with QR code card, auth, video and TCP API controls).

use super::*;

pub(crate) fn show(ui: &mut egui::Ui, s: &mut Switcher) {
    let mut running = s.remote.is_some();
    let mut saved = false;
    let mut restart = false;
    let preview_url = if let Some(remote) = &s.remote {
        remote.url()
    } else if s.cfg.web_lan {
        if let Some(ip) = automation::local_lan_ip() {
            format!("http://{ip}:{}", s.cfg.web_port)
        } else {
            format!("http://127.0.0.1:{}", s.cfg.web_port)
        }
    } else {
        format!("http://127.0.0.1:{}", s.cfg.web_port)
    };

    ui.horizontal_top(|ui| {
        // Left column: all Web Controller settings matching the studio layout.
        ui.vertical(|ui| {
            ui.set_min_width(470.0);
            ui.set_max_width(540.0);

            // Row 1: Enabled · Port · Running/Stopped status
            ui.horizontal(|ui| {
                ui.add_space(96.0);
                let mut enabled = running;
                if ui
                    .checkbox(&mut enabled, tr(ui, "Enabled"))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .changed()
                {
                    if enabled {
                        let cfg = automation::WebConfig::from_settings(&s.cfg);
                        match automation::Remote::start_with(&cfg) {
                            Ok(remote) => {
                                let url = remote.url();
                                s.remote = Some(remote);
                                running = true;
                                s.notice(&format!("Web controller running at {url}"));
                            }
                            Err(error) => {
                                s.alert(&format!("Web controller failed to start: {error}"));
                            }
                        }
                    } else {
                        s.remote = None;
                        running = false;
                    }
                }
                ui.add_space(12.0);
                ui.label(tr(ui, "Port:"));
                if ui
                    .add(
                        egui::DragValue::new(&mut s.cfg.web_port)
                            .range(1024..=65535)
                            .speed(1),
                    )
                    .changed()
                {
                    saved = true;
                }
                ui.add_space(14.0);
                if running {
                    ui.label(
                        RichText::new(tr(ui, "Running"))
                            .strong()
                            .color(Color32::from_rgb(0x16, 0xa3, 0x4a)),
                    );
                } else {
                    ui.label(RichText::new(tr(ui, "Stopped")).color(TEXT_DIM));
                }
            });

            // Row 2: Allow LAN access
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(96.0);
                if ui
                    .checkbox(
                        &mut s.cfg.web_lan,
                        tr(ui, "Izinkan akses dari perangkat lain di jaringan"),
                    )
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .changed()
                {
                    saved = true;
                    restart = true;
                }
            });

            // Row 3: Web Site Address box + hint
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [92.0, 22.0],
                    egui::Label::new(tr(ui, "Web Site Address:")),
                );
                let frame = egui::Frame::new()
                    .fill(ui.visuals().extreme_bg_color)
                    .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                    .corner_radius(3.0)
                    .inner_margin(egui::Margin::symmetric(8, 5));
                frame.show(ui, |ui| {
                    ui.set_min_width(290.0);
                    ui.hyperlink_to(
                        RichText::new(&preview_url)
                            .strong()
                            .size(16.0)
                            .color(Color32::from_rgb(0x3b, 0x82, 0xf6)),
                        &preview_url,
                    );
                });
                if ui
                    .small_button(tr(ui, "Copy"))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    ui.ctx().copy_text(preview_url.clone());
                    s.notice("Web Controller URL copied");
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(100.0);
                ui.label(
                    RichText::new(tr(
                        ui,
                        "Untuk mengendalikan LiveMix, pindai kodenya atau ketik alamat ini di browser HP, tablet, atau komputer lain di jaringan yang sama.",
                    ))
                    .size(11.0)
                    .color(TEXT_DIM),
                );
            });

            // Row 4: Video Source + Video Quality
            ui.add_space(10.0);
            const VIDEO_SOURCES: [&str; 4] = [
                "Preview and Output",
                "Output",
                "Preview",
                "None",
            ];
            const VIDEO_QUALITIES: [&str; 3] = [
                "Low (5 fps)",
                "Medium (12 fps)",
                "High (24 fps)",
            ];
            ui.horizontal(|ui| {
                ui.add_sized([92.0, 22.0], egui::Label::new(tr(ui, "Video Source:")));
                let cur_src = VIDEO_SOURCES
                    .get(s.cfg.web_video_source as usize)
                    .copied()
                    .unwrap_or(VIDEO_SOURCES[0]);
                egui::ComboBox::from_id_salt("web-video-source")
                    .width(155.0)
                    .selected_text(cur_src)
                    .show_ui(ui, |ui| {
                        for (idx, label) in VIDEO_SOURCES.iter().enumerate() {
                            if ui
                                .selectable_value(&mut s.cfg.web_video_source, idx as u8, *label)
                                .changed()
                            {
                                saved = true;
                                restart = true;
                            }
                        }
                    });
                ui.add_space(12.0);
                ui.label(tr(ui, "Video Quality:"));
                let cur_q = VIDEO_QUALITIES
                    .get(s.cfg.web_video_quality as usize)
                    .copied()
                    .unwrap_or(VIDEO_QUALITIES[1]);
                egui::ComboBox::from_id_salt("web-video-quality")
                    .width(120.0)
                    .selected_text(cur_q)
                    .show_ui(ui, |ui| {
                        for (idx, label) in VIDEO_QUALITIES.iter().enumerate() {
                            if ui
                                .selectable_value(&mut s.cfg.web_video_quality, idx as u8, *label)
                                .changed()
                            {
                                saved = true;
                                restart = true;
                            }
                        }
                    });
            });

            // Row 5: Username
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_sized([92.0, 22.0], egui::Label::new(tr(ui, "Username:")));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut s.cfg.web_username)
                        .desired_width(300.0)
                        .hint_text("admin"),
                );
                if resp.changed() {
                    saved = true;
                }
                if resp.lost_focus() {
                    restart = true;
                }
            });

            // Row 6: Password + hint
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.add_sized([92.0, 22.0], egui::Label::new(tr(ui, "Password:")));
                let resp = ui.add(
                    egui::TextEdit::singleline(&mut s.cfg.web_password)
                        .password(true)
                        .desired_width(300.0)
                        .hint_text(tr(ui, "Optional (leave empty for no password)")),
                );
                if resp.changed() {
                    saved = true;
                }
                if resp.lost_focus() {
                    restart = true;
                }
            });
            if s.cfg.web_password.is_empty() {
                ui.horizontal(|ui| {
                    ui.add_space(100.0);
                    ui.label(
                        RichText::new(tr(
                            ui,
                            "Tanpa password, siapa pun di jaringan ini bisa mengendalikan LiveMix.",
                        ))
                        .size(11.0)
                        .color(if s.cfg.web_lan {
                            Color32::from_rgb(0xf5, 0x9e, 0x0b)
                        } else {
                            TEXT_DIM
                        }),
                    );
                });
            }

            // Row 7: Allow access without login box
            ui.add_space(10.0);
            let has_pw = !s.cfg.web_password.is_empty();
            ui.horizontal(|ui| {
                ui.add_space(96.0);
                ui.vertical(|ui| {
                    ui.label(tr(ui, "Allow access to following pages without login:"));
                    ui.add_space(3.0);
                    egui::Frame::new()
                        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
                        .corner_radius(3.0)
                        .inner_margin(egui::Margin::symmetric(10, 6))
                        .show(ui, |ui| {
                            ui.set_min_width(282.0);
                            ui.add_enabled_ui(has_pw, |ui| {
                                if ui
                                    .checkbox(
                                        &mut s.cfg.web_allow_controller,
                                        tr(ui, "Controller"),
                                    )
                                    .changed()
                                {
                                    saved = true;
                                    restart = true;
                                }
                                if ui
                                    .checkbox(&mut s.cfg.web_allow_tally, tr(ui, "Tally"))
                                    .changed()
                                {
                                    saved = true;
                                    restart = true;
                                }
                                if ui
                                    .checkbox(&mut s.cfg.web_allow_api, tr(ui, "API"))
                                    .changed()
                                {
                                    saved = true;
                                    restart = true;
                                }
                            });
                        });
                    ui.add_space(6.0);
                    ui.add_enabled_ui(has_pw, |ui| {
                        if ui
                            .checkbox(
                                &mut s.cfg.web_allow_localhost,
                                tr(ui, "Allow software on this computer access without login."),
                            )
                            .changed()
                        {
                            saved = true;
                            restart = true;
                        }
                    });
                    if ui
                        .checkbox(
                            &mut s.cfg.web_lan_only,
                            tr(ui, "Restrict access to LAN only"),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .changed()
                    {
                        saved = true;
                        restart = true;
                    }
                });
            });

            // Row 8: TCP API
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                ui.add_sized(
                    [92.0, 22.0],
                    egui::Label::new(RichText::new(tr(ui, "TCP API:")).strong()),
                );
                if ui
                    .checkbox(&mut s.cfg.web_tcp_enabled, tr(ui, "Enabled"))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .changed()
                {
                    saved = true;
                    restart = true;
                }
                ui.add_space(10.0);
                ui.label(tr(ui, "Port:"));
                let tcp_resp = ui.add(
                    egui::DragValue::new(&mut s.cfg.web_tcp_port)
                        .range(1024..=65535)
                        .speed(1),
                );
                if tcp_resp.changed() {
                    saved = true;
                }
                if tcp_resp.lost_focus() {
                    restart = true;
                }
                if let Some(tcp_status) = s.remote.as_ref().and_then(|r| r.tcp_status()) {
                    match tcp_status {
                        Ok(port) => {
                            ui.label(
                                RichText::new(format!("● :{port}"))
                                    .size(11.0)
                                    .color(Color32::from_rgb(0x16, 0xa3, 0x4a)),
                            );
                        }
                        Err(err) => {
                            ui.label(
                                RichText::new(format!("⚠ {err}"))
                                    .size(11.0)
                                    .color(Color32::from_rgb(0xef, 0x44, 0x44)),
                            );
                        }
                    }
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(100.0);
                ui.label(
                    RichText::new(tr(
                        ui,
                        "Bisa dipakai Bitfocus Companion (Stream Deck) dan aplikasi tally yang memakai TCP API ini.",
                    ))
                    .size(11.0)
                    .color(TEXT_DIM),
                );
            });

            // Row 9: HTTP API example
            ui.add_space(10.0);
            let api_example = format!("{preview_url}/api/?Function=Cut");
            ui.horizontal(|ui| {
                ui.add_sized(
                    [92.0, 22.0],
                    egui::Label::new(RichText::new(tr(ui, "API:")).strong()),
                );
                ui.monospace(&api_example);
                if ui
                    .small_button(tr(ui, "Copy"))
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
                {
                    ui.ctx().copy_text(api_example);
                    s.notice("API URL copied");
                }
            });
            ui.horizontal(|ui| {
                ui.add_space(100.0);
                ui.label(
                    RichText::new(tr(
                        ui,
                        "Fungsi dengan parameter Function, Input, dan Value untuk modul Generic HTTP Bitfocus Companion, Stream Deck, dan script.",
                    ))
                    .size(11.0)
                    .color(TEXT_DIM),
                );
            });
        });

        ui.add_space(18.0);

        // Right column: QR Code card for opening on phone/tablet.
        let qr_frame = egui::Frame::new()
            .fill(ui.visuals().panel_fill)
            .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
            .corner_radius(6.0)
            .inner_margin(egui::Margin::same(14));
        qr_frame.show(ui, |ui| {
            ui.set_width(184.0);
            ui.vertical_centered(|ui| {
                let cache_id = egui::Id::new("web-controller-qr-cache");
                let cached: Option<(String, egui::TextureHandle)> =
                    ui.ctx().data(|d| d.get_temp(cache_id));
                let texture = match cached {
                    Some((ref u, ref tex)) if u == &preview_url => tex.clone(),
                    _ => {
                        let img = if let Ok(code) = qrcode::QrCode::new(preview_url.as_bytes()) {
                            let w = code.width();
                            let quiet = 2usize;
                            let total = w + quiet * 2;
                            let mut pixels = vec![Color32::WHITE; total * total];
                            for y in 0..w {
                                for x in 0..w {
                                    if code[(x, y)] == qrcode::Color::Dark {
                                        pixels[(y + quiet) * total + (x + quiet)] = Color32::BLACK;
                                    }
                                }
                            }
                            egui::ColorImage {
                                size: [total, total],
                                pixels,
                            }
                        } else {
                            egui::ColorImage::new([8, 8], Color32::WHITE)
                        };
                        let tex = ui.ctx().load_texture(
                            "web-controller-qr",
                            img,
                            egui::TextureOptions::NEAREST,
                        );
                        ui.ctx().data_mut(|d| {
                            d.insert_temp(cache_id, (preview_url.clone(), tex.clone()))
                        });
                        tex
                    }
                };
                ui.add(egui::Image::new(&texture).fit_to_exact_size(Vec2::splat(160.0)));
                ui.add_space(10.0);
                ui.label(
                    RichText::new(tr(ui, "Pindai untuk membuka di HP Anda"))
                        .strong()
                        .size(12.5),
                );
                ui.add_space(4.0);
                ui.label(
                    RichText::new(tr(
                        ui,
                        "HP harus berada di jaringan yang sama dengan komputer ini.",
                    ))
                    .size(11.0)
                    .color(TEXT_DIM),
                );
            });
        });
    });

    if saved {
        s.save_settings();
    }
    if running
        && (restart
            || (saved
                && s.remote.as_ref().is_some_and(|r| {
                    r.config().port != s.cfg.web_port || r.config().tcp_port != s.cfg.web_tcp_port
                })))
    {
        let cfg = automation::WebConfig::from_settings(&s.cfg);
        s.remote = None;
        match automation::Remote::start_with(&cfg) {
            Ok(remote) => s.remote = Some(remote),
            Err(error) => {
                s.alert(&format!("Web controller restart failed: {error}"));
            }
        }
    }
}
