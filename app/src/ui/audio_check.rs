//! Live Audio Pre-Check widget for Add Input → Audio Input:
//! real-time stereo VU meter (L/R), peak hold, dBFS readout, clip warning,
//! signal status, and channel check toggle — runs cleanly on a background thread.
use crate::*;
use std::sync::atomic::Ordering;

#[derive(Clone)]
struct PrecheckState {
    link: String,
    shared: Arc<crate::media::Shared>,
    levels: [f32; 2],
    peaks: [f32; 2],
    clipped: bool,
    last_signal_at: f64,
    mode: u8, // 0 = Stereo, 1 = Left Only, 2 = Right Only
}

fn db_of(amp: f32) -> f32 {
    if amp <= 1e-5 {
        -60.0
    } else {
        (20.0 * amp.log10()).clamp(-60.0, 0.0)
    }
}

fn meter_frac(amp: f32) -> f32 {
    ((db_of(amp) + 60.0) / 60.0).clamp(0.0, 1.0)
}

fn fmt_db(amp: f32) -> String {
    if amp <= 1e-4 {
        "-inf".into()
    } else {
        format!("{:.1}", db_of(amp))
    }
}

pub(crate) fn stop_precheck(ctx: &egui::Context) {
    let id = egui::Id::new("audio-precheck-state");
    if let Some(st) = ctx.data_mut(|d| d.get_temp::<PrecheckState>(id)) {
        st.shared.stop.store(true, Ordering::Relaxed);
        ctx.data_mut(|d| d.remove::<PrecheckState>(id));
    }
}

pub(crate) fn draw_audio_precheck(ui: &mut egui::Ui, link: Option<&str>) {
    let id = egui::Id::new("audio-precheck-state");
    let Some(link) = link.filter(|l| !l.is_empty()) else {
        stop_precheck(ui.ctx());
        return;
    };

    let now = ui.input(|i| i.time);
    let mut state = ui.ctx().data_mut(|d| d.get_temp::<PrecheckState>(id));

    let need_restart = state.as_ref().is_none_or(|st| st.link != link);
    if need_restart {
        if let Some(old) = state.take() {
            old.shared.stop.store(true, Ordering::Relaxed);
        }
        let shared = Arc::new(crate::media::Shared::default());
        shared.set_status("Opening device…");
        let sh_bg = shared.clone();
        let dev_id = link.strip_prefix("audio:").unwrap_or(link).to_owned();
        std::thread::spawn(move || {
            crate::audio::capture_device(sh_bg, &dev_id);
        });
        state = Some(PrecheckState {
            link: link.to_owned(),
            shared,
            levels: [0.0; 2],
            peaks: [0.0; 2],
            clipped: false,
            last_signal_at: 0.0,
            mode: 0,
        });
    }

    let st = state.as_mut().unwrap();

    // Drain latest captured stereo samples and compute live peaks.
    let peaks_opt = st
        .shared
        .audio
        .lock()
        .ok()
        .and_then(|mut buf| buf.drain_peaks());
    if let Some(mut raw) = peaks_opt {
        match st.mode {
            1 => raw[1] = raw[0],
            2 => raw[0] = raw[1],
            _ => {}
        }
        for c in 0..2 {
            // Fast attack, smooth decay for readable VU meter motion.
            st.levels[c] = raw[c].max(st.levels[c] * 0.82);
            if raw[c] > st.peaks[c] {
                st.peaks[c] = raw[c];
            } else {
                st.peaks[c] *= 0.992;
            }
            if raw[c] >= 0.94 {
                st.clipped = true;
            }
        }
        if raw[0].max(raw[1]) > 0.002 {
            st.last_signal_at = now;
        }
    } else {
        st.levels[0] *= 0.90;
        st.levels[1] *= 0.90;
    }

    // Keep repainting smoothly while pre-check is visible.
    ui.ctx().request_repaint_after_secs(0.033);

    let status_text = st
        .shared
        .status
        .lock()
        .map(|s| s.clone())
        .unwrap_or_default();
    let has_error = !status_text.is_empty()
        && !status_text.starts_with("Opening")
        && !status_text.starts_with("Live")
        && !status_text.starts_with("Capturing");
    let max_lvl = st.levels[0].max(st.levels[1]);
    let signal_active = st.last_signal_at > 0.0 && (now - st.last_signal_at) < 1.5;

    let (dot_col, state_label, hint_text) = if has_error {
        (ACTIVE_RED, "Device Error", status_text.as_str())
    } else if st.clipped {
        (
            ACTIVE_RED,
            "CLIPPING",
            "Signal peaked near 0 dBFS — lower hardware gain!",
        )
    } else if max_lvl >= 0.50 {
        (
            Color32::from_rgb(0xf5, 0x9e, 0x0b),
            "Hot Signal",
            "Approaching 0 dBFS — leave headroom around -12 dB",
        )
    } else if signal_active && max_lvl >= 0.02 {
        (
            Color32::from_rgb(0x10, 0xb9, 0x81),
            "Signal OK",
            "Good broadcast level (-20 to -6 dBFS)",
        )
    } else if signal_active {
        (
            Color32::from_rgb(0xf5, 0x9e, 0x0b),
            "Low Signal",
            "Audio is very quiet — check mic gain or distance",
        )
    } else {
        (
            Color32::from_rgb(0x64, 0x74, 0x8b),
            "No Signal",
            "Speak into the mic or play audio to test this device",
        )
    };

    ui.add_space(6.0);
    egui::Frame::new()
        .fill(Color32::from_rgb(0x12, 0x16, 0x1f))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x28, 0x30, 0x3d)))
        .corner_radius(6.0)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());

            // Header: title + live signal badge + Reset Peak
            ui.horizontal(|ui| {
                let (dr, _) = ui.allocate_exact_size(Vec2::splat(10.0), Sense::hover());
                ui.painter().circle_filled(dr.center(), 4.5, dot_col);
                ui.label(
                    RichText::new(tr(ui, "Live Audio Check"))
                        .strong()
                        .size(12.0)
                        .color(Color32::WHITE),
                );
                ui.label(
                    RichText::new(tr(ui, state_label))
                        .strong()
                        .size(11.0)
                        .color(dot_col),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if crate::ui_kit::secondary_btn(ui, tr(ui, "Reset Peak")).clicked() {
                        st.peaks = [0.0; 2];
                        st.clipped = false;
                    }
                });
            });
            ui.add_space(6.0);

            // Stereo horizontal VU meter bars (L / R)
            let bar_w = (ui.available_width() - 78.0).max(120.0);
            let bar_h = 12.0_f32;
            for (ch, ch_lbl) in [(0usize, "L"), (1usize, "R")] {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        [16.0, bar_h],
                        egui::Label::new(RichText::new(ch_lbl).strong().size(11.0).color(TEXT_DIM)),
                    );
                    let (r, _) = ui.allocate_exact_size(Vec2::new(bar_w, bar_h), Sense::hover());
                    let p = ui.painter();
                    p.rect_filled(r, 2.0, Color32::from_rgb(0x09, 0x0c, 0x11));

                    let segs = 36usize;
                    let gap = 1.5_f32;
                    let seg_w = ((r.width() - gap * (segs as f32 - 1.0)) / segs as f32).max(1.0);
                    let active_frac = meter_frac(st.levels[ch]);
                    let peak_frac = meter_frac(st.peaks[ch]);
                    for i in 0..segs {
                        let f = (i as f32 + 1.0) / segs as f32;
                        let sx = r.left() + i as f32 * (seg_w + gap);
                        let sr = egui::Rect::from_min_size(
                            egui::pos2(sx, r.top() + 1.5),
                            Vec2::new(seg_w, r.height() - 3.0),
                        );
                        let base_col = if f >= 0.90 {
                            Color32::from_rgb(0xef, 0x44, 0x44)
                        } else if f >= 0.70 {
                            Color32::from_rgb(0xf5, 0x9e, 0x0b)
                        } else {
                            Color32::from_rgb(0x10, 0xb9, 0x81)
                        };
                        let col = if f <= active_frac {
                            base_col
                        } else {
                            Color32::from_rgba_unmultiplied(
                                base_col.r(),
                                base_col.g(),
                                base_col.b(),
                                32,
                            )
                        };
                        p.rect_filled(sr, 1.0, col);
                    }
                    // Peak hold marker line
                    if peak_frac > 0.02 {
                        let px = r.left() + peak_frac * r.width();
                        p.line_segment(
                            [egui::pos2(px, r.top()), egui::pos2(px, r.bottom())],
                            Stroke::new(2.0_f32, Color32::WHITE),
                        );
                    }
                    ui.add_sized(
                        [52.0, bar_h],
                        egui::Label::new(
                            RichText::new(format!("{} dB", fmt_db(st.levels[ch])))
                                .size(10.5)
                                .color(if st.levels[ch] >= 0.94 {
                                    ACTIVE_RED
                                } else {
                                    TEXT_DIM
                                }),
                        ),
                    );
                });
                ui.add_space(3.0);
            }

            // dBFS tick scale
            ui.horizontal(|ui| {
                ui.add_space(22.0);
                let (sr, _) = ui.allocate_exact_size(Vec2::new(bar_w, 12.0), Sense::hover());
                let p = ui.painter();
                for db in [-60.0f32, -36.0, -24.0, -18.0, -12.0, -6.0, 0.0] {
                    let frac = (db + 60.0) / 60.0;
                    let x = sr.left() + frac * sr.width();
                    p.text(
                        egui::pos2(x, sr.center().y),
                        egui::Align2::CENTER_CENTER,
                        format!("{db:.0}"),
                        egui::FontId::proportional(9.0),
                        Color32::from_rgb(0x64, 0x74, 0x8b),
                    );
                }
            });

            ui.add_space(6.0);
            ui.separator();
            ui.add_space(6.0);

            // Channel check selector + level hint
            ui.horizontal(|ui| {
                ui.label(RichText::new(tr(ui, "Check")).size(11.0).color(TEXT_DIM));
                for (m, lbl) in [(0u8, "Stereo"), (1u8, "L Only"), (2u8, "R Only")] {
                    if ui.selectable_label(st.mode == m, tr(ui, lbl)).clicked() {
                        st.mode = m;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(tr(ui, hint_text)).size(10.5).color(
                        if st.clipped || has_error {
                            ACTIVE_RED
                        } else {
                            TEXT_DIM
                        },
                    ));
                });
            });
        });

    ui.ctx().data_mut(|d| {
        if let Some(s) = state {
            d.insert_temp(id, s);
        }
    });
}
