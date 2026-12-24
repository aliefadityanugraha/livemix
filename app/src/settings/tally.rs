//! Settings → Tally Lights page (Web Tally, USB Transmitter, TSL UMD 3.1, Arduino pins).

use super::*;

pub(crate) fn show(ui: &mut egui::Ui, s: &mut Switcher) {
    let mut changed = false;
    let ports_id = egui::Id::new("tally-serial-ports");
    let mut ports: Vec<String> = ui.ctx().data_mut(|d| {
        d.get_temp_mut_or_insert_with(ports_id, crate::tally::list_serial_ports)
            .clone()
    });
    let tally_base = if let Some(remote) = &s.remote {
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
    let tally_url = format!("{tally_base}/tally");

    // --- Web Tally Lights ---
    ui.label(RichText::new(tr(ui, "Web Tally Lights")).strong().size(13.5));
    ui.label(
        RichText::new(tr(
            ui,
            "Browse to the page below on any WiFi connected device to turn it into an instant Tally Light",
        ))
        .size(11.5)
        .color(TEXT_DIM),
    );
    ui.horizontal(|ui| {
        let mut url_text = tally_url.clone();
        ui.add(
            egui::TextEdit::singleline(&mut url_text)
                .desired_width(340.0)
                .interactive(false),
        );
        if ui
            .button(tr(ui, "Copy"))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            ui.ctx().copy_text(tally_url.clone());
            s.notice("Tally URL copied");
        }
        if s.remote.is_some() {
            ui.hyperlink_to(tr(ui, "Open"), &tally_url);
        } else if ui
            .button(tr(ui, "Enable Web Controller"))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            let cfg = automation::WebConfig::from_settings(&s.cfg);
            match automation::Remote::start_with(&cfg) {
                Ok(remote) => {
                    let url = remote.url();
                    s.remote = Some(remote);
                    s.notice(&format!("Web controller running at {url}"));
                }
                Err(err) => s.alert(&format!("Web controller failed to start: {err}")),
            }
        }
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);

    // --- USB Tally Transmitter ---
    ui.label(
        RichText::new(tr(ui, "USB Tally Transmitter"))
            .strong()
            .size(13.5),
    );
    ui.label(
        RichText::new(tr(
            ui,
            "An ESP32 with LiveMix Tally firmware on a USB port of this PC sends the tally by radio to receiver lights, without a WiFi network. Receivers follow the tally number.",
        ))
        .size(11.5)
        .color(TEXT_DIM),
    );
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut s.cfg.tally_usb_enabled, tr(ui, "Enabled"))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .changed()
        {
            changed = true;
        }
        ui.add_space(8.0);
        ui.label(tr(ui, "Port:"));
        let cur_usb = if s.cfg.tally_usb_port.is_empty() {
            "None"
        } else {
            s.cfg.tally_usb_port.as_str()
        };
        egui::ComboBox::from_id_salt("tally-usb-port")
            .width(120.0)
            .selected_text(cur_usb)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_value(&mut s.cfg.tally_usb_port, String::new(), "None")
                    .changed()
                {
                    changed = true;
                }
                for p in &ports {
                    if ui
                        .selectable_value(&mut s.cfg.tally_usb_port, p.clone(), p)
                        .changed()
                    {
                        changed = true;
                    }
                }
            });
        if ui
            .button(tr(ui, "Refresh"))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            ports = crate::tally::list_serial_ports();
            ui.ctx()
                .data_mut(|d| d.insert_temp(ports_id, ports.clone()));
        }
        ui.add_space(8.0);
        ui.label(tr(ui, "Group:"));
        egui::ComboBox::from_id_salt("tally-usb-group")
            .width(52.0)
            .selected_text(s.cfg.tally_usb_group.to_string())
            .show_ui(ui, |ui| {
                for g in 1..=16u8 {
                    if ui
                        .selectable_value(&mut s.cfg.tally_usb_group, g, g.to_string())
                        .changed()
                    {
                        changed = true;
                    }
                }
            });
        ui.add_space(6.0);
        ui.label(tr(ui, "Channel:"));
        egui::ComboBox::from_id_salt("tally-usb-channel")
            .width(52.0)
            .selected_text(s.cfg.tally_usb_channel.to_string())
            .show_ui(ui, |ui| {
                for ch in 1..=16u8 {
                    if ui
                        .selectable_value(&mut s.cfg.tally_usb_channel, ch, ch.to_string())
                        .changed()
                    {
                        changed = true;
                    }
                }
            });
    });
    if s.cfg.tally_usb_enabled {
        ui.label(
            RichText::new("Note: serial radio transmission for ESP32 requires a serial backend build option; settings and COM port selection are saved.")
                .size(11.0)
                .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
        );
    }

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);

    // --- TSL UMD 3.1 (active UDP sender) ---
    ui.label(RichText::new(tr(ui, "TSL UMD 3.1")).strong().size(13.5));
    ui.label(
        RichText::new(tr(
            ui,
            "Sends tally and input names over the network (UDP) to tally boxes and multiviewers that read TSL 3.1. The address is the tally number: the input number, unless another is set on the input's Tally Lights page.",
        ))
        .size(11.5)
        .color(TEXT_DIM),
    );
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut s.cfg.tally_tsl_enabled, tr(ui, "Enabled"))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .changed()
        {
            changed = true;
        }
        ui.add_space(8.0);
        ui.label(tr(ui, "IP Address:"));
        if ui
            .add(
                egui::TextEdit::singleline(&mut s.cfg.tally_tsl_ip)
                    .desired_width(140.0)
                    .hint_text("192.168.1.50"),
            )
            .changed()
        {
            changed = true;
        }
        ui.add_space(8.0);
        ui.label(tr(ui, "Port:"));
        if ui
            .add(
                egui::DragValue::new(&mut s.cfg.tally_tsl_port)
                    .range(1..=65535)
                    .speed(1),
            )
            .changed()
        {
            changed = true;
        }
        if s.cfg.tally_tsl_enabled {
            let valid = !s.cfg.tally_tsl_ip.trim().is_empty()
                && format!("{}:{}", s.cfg.tally_tsl_ip.trim(), s.cfg.tally_tsl_port)
                    .parse::<std::net::SocketAddr>()
                    .is_ok();
            if valid {
                ui.label(
                    RichText::new("● Active (UDP)")
                        .size(11.0)
                        .color(Color32::from_rgb(0x16, 0xa3, 0x4a)),
                );
            } else {
                ui.label(
                    RichText::new("⚠ Invalid IP")
                        .size(11.0)
                        .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
                );
            }
        }
    });

    ui.add_space(10.0);
    ui.separator();
    ui.add_space(6.0);

    // --- Arduino Tally Lights ---
    ui.label(
        RichText::new(tr(ui, "Arduino Tally Lights"))
            .strong()
            .size(13.5),
    );
    ui.horizontal(|ui| {
        if ui
            .checkbox(&mut s.cfg.tally_arduino_enabled, tr(ui, "Enabled"))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .changed()
        {
            changed = true;
        }
        ui.add_space(8.0);
        ui.label(tr(ui, "Port:"));
        let cur_ard = if s.cfg.tally_arduino_port.is_empty() {
            "None"
        } else {
            s.cfg.tally_arduino_port.as_str()
        };
        egui::ComboBox::from_id_salt("tally-arduino-port")
            .width(140.0)
            .selected_text(cur_ard)
            .show_ui(ui, |ui| {
                if ui
                    .selectable_value(&mut s.cfg.tally_arduino_port, String::new(), "None")
                    .changed()
                {
                    changed = true;
                }
                for p in &ports {
                    if ui
                        .selectable_value(&mut s.cfg.tally_arduino_port, p.clone(), p)
                        .changed()
                    {
                        changed = true;
                    }
                }
            });
        if ui
            .button(tr(ui, "Refresh"))
            .on_hover_cursor(egui::CursorIcon::PointingHand)
            .clicked()
        {
            ports = crate::tally::list_serial_ports();
            ui.ctx().data_mut(|d| d.insert_temp(ports_id, ports));
        }
    });
    ui.label(
        RichText::new(tr(
            ui,
            "An Arduino with StandardFirmata (Arduino IDE > File > Examples > Firmata) or a ready-made USB tally box. A pin turns on while its input is in Preview or Active.",
        ))
        .size(11.0)
        .color(TEXT_DIM),
    );
    if s.cfg.tally_arduino_enabled {
        ui.label(
            RichText::new("Note: serial Firmata pin output requires a serial backend build option; port and pin mapping are saved.")
                .size(11.0)
                .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
        );
    }
    ui.add_space(4.0);
    if s.cfg.tally_arduino_pins.len() < crate::tally::ARDUINO_ROWS {
        s.cfg.tally_arduino_pins
            .resize(crate::tally::ARDUINO_ROWS, [0, 0]);
    }
    egui::Frame::new()
        .stroke(ui.visuals().widgets.noninteractive.bg_stroke)
        .corner_radius(3.0)
        .inner_margin(egui::Margin::symmetric(8, 6))
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("tally-arduino-table")
                .max_height(190.0)
                .show(ui, |ui| {
                    egui::Grid::new("tally-arduino-grid")
                        .num_columns(3)
                        .striped(true)
                        .spacing([28.0, 4.0])
                        .show(ui, |ui| {
                            ui.strong(tr(ui, "Tally Number"));
                            ui.strong(tr(ui, "Preview Pin"));
                            ui.strong(tr(ui, "Active Pin"));
                            ui.end_row();
                            for (idx, pins) in s.cfg.tally_arduino_pins.iter_mut().enumerate() {
                                ui.label((idx + 1).to_string());
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut pins[0])
                                            .range(0..=99)
                                            .speed(0.2),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut pins[1])
                                            .range(0..=99)
                                            .speed(0.2),
                                    )
                                    .changed()
                                {
                                    changed = true;
                                }
                                ui.end_row();
                            }
                        });
                });
        });
    if changed {
        s.save_settings();
    }
}
