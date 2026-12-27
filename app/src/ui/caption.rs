//! Live Caption studio dialog (inspired by modern broadcast caption studios)
//! + animated 16:9 / 9:16 overlay renderer with per-word `Sticker Box` highlight.
use crate::caption::{
    CaptionAnimation, CaptionProfile, CaptionState, CaptionStylePreset, CaptionTarget,
};
use crate::*;

const TEAL: Color32 = Color32::from_rgb(0x4e, 0xcb, 0xb0);
const TEAL_DARK: Color32 = Color32::from_rgb(0x13, 0x26, 0x24);
const PINK: Color32 = Color32::from_rgb(0xf4, 0x3f, 0x5e);

fn ease_out_cubic(t: f32) -> f32 {
    let u = 1.0 - t.clamp(0.0, 1.0);
    1.0 - u * u * u
}

fn card_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(Color32::from_rgb(0x13, 0x18, 0x1f))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(0x25, 0x2e, 0x3a)))
        .corner_radius(8.0)
        .inner_margin(egui::Margin::symmetric(12, 10))
}

/// Keeps the current chunk/page of up to `max_words` words so captions grow left-to-right,
/// and when a line reaches `max_words`, the next word clears the row and restarts from the left.
fn trim_to_page_words(text: &str, max_words: usize, max_chars: usize) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return String::new();
    }
    let n = max_words.max(1);
    let page_start = ((words.len() - 1) / n) * n;
    let mut out = String::new();
    for &w in &words[page_start..] {
        let add = if out.is_empty() {
            w.chars().count()
        } else {
            w.chars().count() + 1
        };
        if !out.is_empty() && out.chars().count() + add > max_chars {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(w);
    }
    out
}

/// Draws the active caption overlay inside `rect` obeying the configured style, animation,
/// rolling word limit, and safe zone.
pub(crate) fn draw_caption_overlay(
    painter: &egui::Painter,
    rect: egui::Rect,
    caption: &CaptionState,
    portrait: bool,
) {
    if portrait && !caption.cfg.target.allows_portrait() {
        return;
    }
    if !portrait && !caption.cfg.target.allows_landscape() {
        return;
    }
    let Some((full_text, is_final)) = caption.active_display_text() else {
        return;
    };
    draw_caption_sample(
        painter,
        rect,
        full_text,
        is_final,
        &caption.cfg,
        caption.active_started_at.elapsed().as_secs_f32(),
        caption.last_word_at.elapsed().as_secs_f32(),
        if portrait {
            caption.cfg.safe_9x16
        } else {
            caption.cfg.safe_16x9
        },
        portrait,
    );
}

#[allow(clippy::too_many_arguments)]
fn draw_caption_sample(
    painter: &egui::Painter,
    rect: egui::Rect,
    raw_text: &str,
    is_final: bool,
    cfg: &crate::caption::CaptionConfig,
    elapsed: f32,
    word_elapsed: f32,
    sz: crate::caption::SafeZone,
    portrait: bool,
) {
    let max_chars = if portrait { 42 } else { 78 };
    let mut full_text = trim_to_page_words(raw_text, usize::from(cfg.max_words), max_chars);
    if cfg.uppercase {
        full_text = full_text.to_uppercase();
    }
    if full_text.is_empty() {
        return;
    }

    let anim_params = |anim: CaptionAnimation, t: f32| -> (f32, f32, f32) {
        match anim {
            CaptionAnimation::None | CaptionAnimation::Typewriter => (1.0_f32, 0.0_f32, 1.0_f32),
            CaptionAnimation::FadeIn => {
                let p = (t / 0.24).clamp(0.0, 1.0);
                if p < 1.0 {
                    painter.ctx().request_repaint_after_secs(0.016);
                }
                (ease_out_cubic(p), 0.0, 1.0)
            }
            CaptionAnimation::SlideUp => {
                let p = (t / 0.26).clamp(0.0, 1.0);
                if p < 1.0 {
                    painter.ctx().request_repaint_after_secs(0.016);
                }
                let e = ease_out_cubic(p);
                (e, (1.0 - e) * 14.0, 1.0)
            }
            CaptionAnimation::PopScale => {
                let p = (t / 0.24).clamp(0.0, 1.0);
                if p < 1.0 {
                    painter.ctx().request_repaint_after_secs(0.016);
                }
                let e = ease_out_cubic(p);
                (e, (1.0 - e) * 8.0, 0.88 + 0.12 * e)
            }
        }
    };

    let (alpha_k, offset_y, scale_k) = anim_params(cfg.animation, elapsed);
    let reveal_text = match cfg.animation {
        CaptionAnimation::Typewriter => {
            let total_chars = full_text.chars().count().max(1);
            let cps = (total_chars as f32 / 0.65).max(22.0);
            let shown = ((elapsed * cps).ceil() as usize).clamp(1, total_chars);
            if shown < total_chars {
                painter.ctx().request_repaint_after_secs(0.025);
            }
            full_text.chars().take(shown).collect()
        }
        _ => full_text.clone(),
    };

    let left = rect.left() + rect.width() * (sz.left_pct.clamp(0.0, 40.0) / 100.0);
    let right = rect.right() - rect.width() * (sz.right_pct.clamp(0.0, 40.0) / 100.0);
    let bottom = rect.bottom() - rect.height() * (sz.bottom_pct.clamp(0.0, 45.0) / 100.0);
    let max_w = (right - left).max(40.0);

    let base_scale = if portrait {
        (rect.width() / 240.0).min(rect.height() / 420.0)
    } else {
        (rect.height() / 540.0).min(rect.width() / 960.0)
    };
    let font_px = (cfg.font_size * base_scale * scale_k).clamp(8.5, 42.0);
    let font = egui::FontId::proportional(font_px);
    let alpha_mul = if is_final { alpha_k } else { alpha_k * 0.88 };
    let bg_a = (cfg.bg_opacity.clamp(0.0, 1.0) * alpha_mul * 255.0) as u8;

    // Special per-word Sticker Box / TikTok Pulse renderer!
    if cfg.style_preset == CaptionStylePreset::StickerBox {
        let words: Vec<&str> = reveal_text.split_whitespace().collect();
        if words.is_empty() {
            return;
        }
        let gap = (6.0 * base_scale).clamp(3.0, 10.0);
        let px = (8.0 * base_scale).clamp(4.0, 14.0);
        let py = (4.0 * base_scale).clamp(2.5, 8.0);
        let (w_alpha, w_offset_y, w_scale) = anim_params(cfg.animation, word_elapsed);
        let mut lines: Vec<(Vec<(Arc<egui::Galley>, f32, f32, bool, Color32)>, f32, f32)> =
            Vec::new();
        let mut cur_line: Vec<(Arc<egui::Galley>, f32, f32, bool, Color32)> = Vec::new();
        let mut cur_w = 0.0_f32;
        let mut cur_h = 0.0_f32;
        for (i, &word) in words.iter().enumerate() {
            let is_newest = i + 1 == words.len();
            let is_active = cfg.highlight_active && is_newest;
            let word_a = if is_newest { w_alpha } else { 1.0_f32 };
            let word_s = if is_newest { w_scale } else { 1.0_f32 };
            let wf = egui::FontId::proportional(
                (if is_active { font_px * 1.06 } else { font_px }) * word_s,
            );
            let tc = if is_active {
                Color32::from_rgba_unmultiplied(
                    0x0b,
                    0x11,
                    0x17,
                    (alpha_mul * word_a * 255.0) as u8,
                )
            } else {
                Color32::from_rgba_unmultiplied(
                    0xff,
                    0xff,
                    0xff,
                    (alpha_mul * word_a * 255.0) as u8,
                )
            };
            let g = painter.layout_no_wrap(word.to_owned(), wf, tc);
            let bw = g.size().x + px * 2.0;
            let bh = g.size().y + py * 2.0;
            let add_w = bw + if cur_line.is_empty() { 0.0 } else { gap };
            if !cur_line.is_empty() && cur_w + add_w > max_w {
                lines.push((std::mem::take(&mut cur_line), cur_w, cur_h));
                cur_w = bw;
                cur_h = bh;
            } else {
                cur_w += add_w;
                cur_h = cur_h.max(bh);
            }
            cur_line.push((g, bw, bh, is_active, tc));
        }
        if !cur_line.is_empty() {
            lines.push((cur_line, cur_w, cur_h));
        }
        let line_gap = (5.0 * base_scale).clamp(2.5, 8.0);
        let total_h: f32 = lines.iter().map(|(_, _, h)| *h).sum::<f32>()
            + line_gap * lines.len().saturating_sub(1) as f32;
        let mut cy_top = bottom - total_h;
        let last_line_idx = lines.len().saturating_sub(1);
        for (li, (line, lw, lh)) in lines.into_iter().enumerate() {
            let start_x = match cfg.align {
                0 => left,
                2 => (right - lw).max(left),
                _ => left + (max_w - lw) * 0.5,
            };
            let mut cx = start_x;
            let cy = cy_top + lh * 0.5;
            let line_len = line.len();
            for (wi, (g, bw, bh, is_active, tc)) in line.into_iter().enumerate() {
                let is_newest = li == last_line_idx && wi + 1 == line_len;
                let wy = if is_newest { w_offset_y } else { 0.0_f32 };
                let wa = if is_newest { w_alpha } else { 1.0_f32 };
                let br = egui::Rect::from_center_size(
                    egui::pos2(cx + bw * 0.5, cy + wy),
                    Vec2::new(bw, bh),
                );
                if is_active {
                    // Soft TikTok Pulse pink shadow behind active word
                    painter.rect_filled(
                        br.translate(Vec2::new(2.0, 2.0)),
                        6.0,
                        Color32::from_rgba_unmultiplied(
                            PINK.r(),
                            PINK.g(),
                            PINK.b(),
                            (210.0 * alpha_mul * wa) as u8,
                        ),
                    );
                    painter.rect_filled(
                        br,
                        6.0,
                        Color32::from_rgba_unmultiplied(
                            TEAL.r(),
                            TEAL.g(),
                            TEAL.b(),
                            (245.0 * alpha_mul * wa) as u8,
                        ),
                    );
                } else {
                    painter.rect_filled(
                        br,
                        6.0,
                        Color32::from_rgba_unmultiplied(
                            0x0f,
                            0x15,
                            0x1e,
                            ((bg_a.max(175) as f32) * wa) as u8,
                        ),
                    );
                    if cfg.stroke_enabled {
                        painter.rect_stroke(
                            br,
                            6.0,
                            Stroke::new(
                                1.0_f32,
                                Color32::from_rgba_unmultiplied(
                                    PINK.r(),
                                    PINK.g(),
                                    PINK.b(),
                                    (130.0 * alpha_mul * wa) as u8,
                                ),
                            ),
                            egui::StrokeKind::Inside,
                        );
                    }
                }
                painter.galley(br.center() - g.size() * 0.5, g, tc);
                cx += bw + gap;
            }
            cy_top += lh + line_gap;
        }
        return;
    }

    // Standard single-box styles
    let text_col = match cfg.style_preset {
        CaptionStylePreset::VibrantPop => {
            Color32::from_rgba_unmultiplied(0x11, 0x18, 0x27, (alpha_mul * 255.0) as u8)
        }
        _ => Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, (alpha_mul * 255.0) as u8),
    };
    let pad_x = (12.0 * base_scale).clamp(6.0, 18.0);
    let pad_y = (6.0 * base_scale).clamp(3.0, 10.0);
    let galley = painter.layout(reveal_text, font, text_col, (max_w - pad_x * 2.0).max(24.0));
    let accent_w = if matches!(cfg.style_preset, CaptionStylePreset::BroadcastLower) {
        (4.0 * base_scale).clamp(2.5, 6.0)
    } else {
        0.0
    };
    let box_w = (galley.size().x + pad_x * 2.0 + accent_w).min(max_w);
    let box_h = galley.size().y + pad_y * 2.0;
    let bx = match cfg.align {
        0 => left,
        2 => (right - box_w).max(left),
        _ => rect.center().x - box_w * 0.5,
    };
    let box_rect = egui::Rect::from_min_size(
        egui::pos2(bx, bottom - box_h + offset_y),
        Vec2::new(box_w, box_h),
    );

    let text_x = match cfg.align {
        0 => box_rect.left() + accent_w + pad_x,
        2 => box_rect.right() - pad_x - galley.size().x,
        _ => box_rect.center().x - galley.size().x * 0.5 + accent_w * 0.5,
    };

    match cfg.style_preset {
        CaptionStylePreset::MinimalGlass => {
            painter.rect_filled(
                box_rect,
                8.0,
                Color32::from_rgba_unmultiplied(0x0c, 0x11, 0x1a, bg_a),
            );
            if cfg.stroke_enabled {
                painter.rect_stroke(
                    box_rect,
                    8.0,
                    Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(0xff, 0xff, 0xff, (45.0 * alpha_mul) as u8),
                    ),
                    egui::StrokeKind::Inside,
                );
            }
        }
        CaptionStylePreset::BroadcastLower => {
            painter.rect_filled(
                box_rect,
                4.0,
                Color32::from_rgba_unmultiplied(0x0d, 0x15, 0x24, bg_a.max(165)),
            );
            let bar = egui::Rect::from_min_size(box_rect.min, Vec2::new(accent_w, box_h));
            painter.rect_filled(
                bar,
                2.0,
                Color32::from_rgba_unmultiplied(0x3b, 0x82, 0xf6, (alpha_mul * 255.0) as u8),
            );
        }
        CaptionStylePreset::VibrantPop => {
            let r = (box_h * 0.28).clamp(8.0, 18.0);
            painter.rect_filled(
                box_rect,
                r,
                Color32::from_rgba_unmultiplied(0xfa, 0xcc, 0x15, (alpha_mul * 245.0) as u8),
            );
        }
        CaptionStylePreset::GradientGlow => {
            let mut mesh = egui::epaint::Mesh::default();
            let c_l = Color32::from_rgba_unmultiplied(0x1e, 0x3a, 0x8a, bg_a.max(175));
            let c_r = Color32::from_rgba_unmultiplied(0x4c, 0x1d, 0x95, bg_a.max(175));
            mesh.colored_vertex(box_rect.left_top(), c_l);
            mesh.colored_vertex(box_rect.right_top(), c_r);
            mesh.colored_vertex(box_rect.right_bottom(), c_r);
            mesh.colored_vertex(box_rect.left_bottom(), c_l);
            mesh.add_triangle(0, 1, 2);
            mesh.add_triangle(0, 2, 3);
            painter.add(egui::Shape::mesh(mesh));
            if cfg.stroke_enabled {
                painter.rect_stroke(
                    box_rect,
                    2.0,
                    Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(
                            0x38,
                            0xbd,
                            0xf8,
                            (140.0 * alpha_mul) as u8,
                        ),
                    ),
                    egui::StrokeKind::Inside,
                );
            }
        }
        CaptionStylePreset::CinemaSub => {
            let shadow = painter.layout(
                galley.text().to_owned(),
                egui::FontId::proportional(font_px),
                Color32::from_rgba_unmultiplied(0, 0, 0, (215.0 * alpha_mul) as u8),
                (max_w - pad_x * 2.0).max(24.0),
            );
            painter.galley(
                egui::pos2(text_x + 1.5, box_rect.top() + pad_y + 1.5),
                shadow,
                Color32::from_black_alpha((215.0 * alpha_mul) as u8),
            );
        }
        CaptionStylePreset::BreakingAlert => {
            painter.rect_filled(
                box_rect,
                4.0,
                Color32::from_rgba_unmultiplied(0xc8, 0x1e, 0x1e, (alpha_mul * 240.0) as u8),
            );
            if cfg.stroke_enabled {
                painter.rect_stroke(
                    box_rect,
                    4.0,
                    Stroke::new(
                        1.0_f32,
                        Color32::from_rgba_unmultiplied(
                            0xfc,
                            0xa5,
                            0xa5,
                            (140.0 * alpha_mul) as u8,
                        ),
                    ),
                    egui::StrokeKind::Inside,
                );
            }
        }
        CaptionStylePreset::StickerBox => {}
    }

    painter.galley(egui::pos2(text_x, box_rect.top() + pad_y), galley, text_col);
}

pub(crate) fn caption_window(ctx: &egui::Context, s: &mut Switcher) {
    if !s.caption.dialog_open {
        return;
    }

    let screen = ctx.screen_rect();
    let win_w = (screen.width() - 48.0).clamp(640.0, 820.0);
    let body_h = (screen.height() - 170.0).clamp(390.0, 540.0);
    let mut open = true;
    let mut close_clicked = false;

    egui::Window::new(locale::text(ctx, "Live Caption"))
        .id(egui::Id::new("Live Caption-v2"))
        .open(&mut open)
        .collapsible(false)
        .resizable(false)
        .constrain(true)
        .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
        .fixed_size([win_w, body_h + 116.0])
        .max_size([win_w, (screen.height() - 40.0).max(320.0)])
        .show(ctx, |ui| {
            let inner_w = (win_w - 28.0).max(580.0);
            ui.set_min_width(inner_w);
            ui.set_max_width(inner_w);
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 8.0);

            // Top status banner
            let (st_label, st_col) = if !s.caption.cfg.enabled {
                ("OFF", Color32::from_rgb(0x94, 0xa3, 0xb8))
            } else if s.caption.paused {
                ("PAUSED", Color32::from_rgb(0xf5, 0x9e, 0x0b))
            } else {
                ("LIVE", TEAL)
            };
            egui::Frame::new()
                .fill(Color32::from_rgba_unmultiplied(
                    st_col.r(),
                    st_col.g(),
                    st_col.b(),
                    22,
                ))
                .stroke(Stroke::new(
                    1.0_f32,
                    Color32::from_rgba_unmultiplied(st_col.r(), st_col.g(), st_col.b(), 95),
                ))
                .corner_radius(7.0)
                .inner_margin(egui::Margin::symmetric(12, 8))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        let avail_w = ui.available_width();
                        let (dr, _) = ui.allocate_exact_size(Vec2::splat(9.0), Sense::hover());
                        ui.painter().circle_filled(dr.center(), 4.5, st_col);
                        ui.label(RichText::new(st_label).strong().size(11.5).color(st_col));
                        ui.label(RichText::new("·").color(TEXT_DIM));
                        let msg_w = (avail_w - 210.0).max(120.0);
                        ui.allocate_ui_with_layout(
                            Vec2::new(msg_w, 16.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(&s.caption.status).size(11.0).color(TEXT),
                                    )
                                    .truncate(),
                                )
                                .on_hover_text(&s.caption.status);
                            },
                        );
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let badge = if s.caption.bus.speech_active {
                                ("Voice Active", TEAL)
                            } else {
                                ("VAD Idle", TEXT_DIM)
                            };
                            ui.label(RichText::new(tr(ui, badge.0)).size(11.0).color(badge.1));
                        });
                    });
                });

            // Tabs
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                for (idx, icon, lbl) in [
                    (0u8, crate::ui::icons::Icon::Sliders, "Mesin & Input"),
                    (1u8, crate::ui::icons::Icon::Palette, "Style & Preview"),
                    (2u8, crate::ui::icons::Icon::Caption, "Transcript & Export"),
                ] {
                    let active = s.caption.tab == idx;
                    let fg = if active {
                        Color32::from_rgb(0x0b, 0x11, 0x17)
                    } else {
                        TEXT_DIM
                    };
                    let fill = if active {
                        TEAL
                    } else {
                        Color32::from_rgb(0x1b, 0x22, 0x2d)
                    };
                    let galley = ui.painter().layout_no_wrap(
                        tr(ui, lbl).to_owned(),
                        egui::FontId::proportional(11.5),
                        fg,
                    );
                    let w = (galley.size().x + 40.0).max(128.0);
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 27.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    ui.painter().rect_filled(r, 6.0, fill);
                    let icon_r = egui::Rect::from_center_size(
                        egui::pos2(r.left() + 14.0, r.center().y),
                        Vec2::splat(12.0),
                    );
                    crate::ui::icons::paint(ui.painter(), icon_r, icon, fg);
                    ui.painter().galley(
                        egui::pos2(icon_r.right() + 6.0, r.center().y - galley.size().y * 0.5),
                        galley,
                        fg,
                    );
                    if resp.clicked() {
                        s.caption.tab = idx;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let mut enabled = s.caption.cfg.enabled;
                    if ui
                        .checkbox(&mut enabled, RichText::new(tr(ui, "Overlay ON")).strong())
                        .changed()
                    {
                        s.caption.set_enabled(enabled);
                        s.save_settings();
                    }
                });
            });

            egui::ScrollArea::vertical()
                .id_salt(("caption-tab-scroll", s.caption.tab))
                .auto_shrink([false, false])
                .max_height(body_h)
                .show(ui, |ui| {
                    let scroll_w = inner_w.max(540.0);
                    ui.set_min_width(scroll_w);
                    ui.set_max_width(scroll_w);
                    ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);
                    match s.caption.tab {
                        0 => draw_controls_tab(ui, s),
                        1 => draw_style_tab(ui, s),
                        _ => draw_log_tab(ui, s),
                    }
                });

            crate::ui_kit::footer_divider(ui);
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(tr(
                        ui,
                        "Kontrol langsung di desktop atau mirror lewat Web Controller (/api/)",
                    ))
                    .size(10.5)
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
        s.save_settings();
        s.caption.dialog_open = false;
    }
}

fn draw_controls_tab(ui: &mut egui::Ui, s: &mut Switcher) {
    if !s.caption.cfg.enabled {
        ui.add(
            egui::Label::new(
                RichText::new(tr(
                    ui,
                    "Live Caption masih OFF — aktifkan 'Overlay ON' di kanan atas agar mulai mendengarkan.",
                ))
                .size(11.0)
                .color(Color32::from_rgb(0xf5, 0x9e, 0x0b)),
            )
            .wrap(),
        );
    }
    let web_port = if s.cfg.web_port == 0 {
        8088
    } else {
        s.cfg.web_port
    };
    let ws_url = format!("http://localhost:{web_port}/caption/");

    // 2 Big Engine Cards (matching reference screenshots 1 & 2)
    let is_local = s.caption.cfg.profile == CaptionProfile::LocalOnly;
    let is_cloud = s.caption.cfg.profile == CaptionProfile::CloudFirst;
    let is_browser = !is_local && !is_cloud;
    let row_w = ui.available_width();
    let frame_pad_x = 26.0_f32; // inner_margin(12*2) + stroke(1*2)
    let card_inner_full = (row_w - frame_pad_x).max(200.0);
    let half_w = ((row_w - 10.0) * 0.5).floor().max(200.0);
    let half_w2 = (row_w - 10.0 - half_w).max(200.0);

    // Compact Live Caption Preview directly on Mesin & Input tab
    card_frame().show(ui, |ui| {
        ui.set_min_width(card_inner_full);
        ui.set_max_width(card_inner_full);
        ui.horizontal(|ui| {
            let has_text = s.caption.active_display_text().is_some();
            ui.label(
                RichText::new("Pratinjau Live")
                    .strong()
                    .size(11.5)
                    .color(TEAL),
            );
            ui.label(RichText::new("·").color(TEXT_DIM));
            ui.label(
                RichText::new(if has_text {
                    "Menampilkan teks aktif"
                } else {
                    "Menunggu suara…"
                })
                .size(10.5)
                .color(if has_text { TEAL } else { TEXT_DIM }),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 6.0;
                if ui.small_button("Clear").clicked() {
                    s.caption.clear_active();
                }
                if ui.small_button("Test Line").clicked() {
                    s.caption.set_enabled(true);
                    s.caption.send_test_line();
                    s.save_settings();
                }
            });
        });
        ui.add_space(4.0);
        let (pr, _) = ui.allocate_exact_size(Vec2::new(card_inner_full, 72.0), Sense::hover());
        let p = ui.painter_at(pr);
        let mut mesh = egui::epaint::Mesh::default();
        mesh.colored_vertex(pr.left_top(), Color32::from_rgb(0x11, 0x18, 0x27));
        mesh.colored_vertex(pr.right_top(), Color32::from_rgb(0x1e, 0x29, 0x3b));
        mesh.colored_vertex(pr.right_bottom(), Color32::from_rgb(0x0f, 0x17, 0x2a));
        mesh.colored_vertex(pr.left_bottom(), Color32::from_rgb(0x11, 0x18, 0x27));
        mesh.add_triangle(0, 1, 2);
        mesh.add_triangle(0, 2, 3);
        p.add(egui::Shape::mesh(mesh));
        if let Some((txt, is_final)) = s.caption.active_display_text() {
            draw_caption_sample(
                &p,
                pr,
                txt,
                is_final,
                &s.caption.cfg,
                s.caption.active_started_at.elapsed().as_secs_f32(),
                s.caption.last_word_at.elapsed().as_secs_f32(),
                crate::caption::SafeZone {
                    top_pct: 4.0,
                    bottom_pct: 14.0,
                    left_pct: 4.0,
                    right_pct: 4.0,
                },
                false,
            );
        } else {
            p.text(
                pr.center(),
                egui::Align2::CENTER_CENTER,
                "Menunggu suara masuk atau klik Test Line…",
                egui::FontId::proportional(11.0),
                TEXT_DIM,
            );
        }
        p.rect_stroke(
            pr,
            6.0,
            Stroke::new(1.0_f32, Color32::from_rgb(0x2d, 0x3a, 0x4b)),
            egui::StrokeKind::Inside,
        );
    });

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let engine_card =
            |ui: &mut egui::Ui, w: f32, active: bool, title: &str, sub: &str, meta: &str| -> bool {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(w, 72.0), Sense::click());
                let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                let p = ui.painter();
                p.rect_filled(
                    r,
                    8.0,
                    if active {
                        TEAL_DARK
                    } else {
                        Color32::from_rgb(0x13, 0x18, 0x1f)
                    },
                );
                p.rect_stroke(
                    r,
                    8.0,
                    Stroke::new(
                        if active { 1.8_f32 } else { 1.0_f32 },
                        if active {
                            TEAL
                        } else if resp.hovered() {
                            Color32::from_rgb(0x47, 0x55, 0x69)
                        } else {
                            Color32::from_rgb(0x25, 0x2e, 0x3a)
                        },
                    ),
                    egui::StrokeKind::Inside,
                );
                p.text(
                    r.left_top() + Vec2::new(14.0, 18.0),
                    egui::Align2::LEFT_CENTER,
                    title,
                    egui::FontId::proportional(13.0),
                    Color32::WHITE,
                );
                if active {
                    p.text(
                        r.right_top() + Vec2::new(-14.0, 18.0),
                        egui::Align2::RIGHT_CENTER,
                        "Aktif",
                        egui::FontId::proportional(10.5),
                        TEAL,
                    );
                }
                p.text(
                    r.left_top() + Vec2::new(14.0, 38.0),
                    egui::Align2::LEFT_CENTER,
                    sub,
                    egui::FontId::proportional(11.0),
                    TEXT_DIM,
                );
                p.text(
                    r.left_top() + Vec2::new(14.0, 56.0),
                    egui::Align2::LEFT_CENTER,
                    meta,
                    egui::FontId::proportional(10.0),
                    Color32::from_rgb(0x64, 0x74, 0x8b),
                );
                resp.clicked()
            };

        if engine_card(
            ui,
            half_w,
            is_browser,
            "1. Browser (Paling Enteng)",
            "Chrome / Edge · Real-time id-ID",
            "0% CPU/GPU · 0 MB · Rekomendasi PC Kentang",
        ) {
            s.caption.set_profile(CaptionProfile::MockTest);
            s.save_settings();
        }
        if engine_card(
            ui,
            half_w2,
            is_local,
            "2. AI Lokal Offline",
            "whisper-cli.exe (Ringan / Pro)",
            "100% Offline · Tanpa Server Luar",
        ) {
            s.caption.set_profile(CaptionProfile::LocalOnly);
            s.save_settings();
        }
    });

    // Contextual panel below the 2 engine cards
    if is_local {
        let downloading = s
            .caption
            .model_dl
            .as_ref()
            .is_some_and(|dl| !dl.done.load(std::sync::atomic::Ordering::Relaxed));
        const MODEL_CARDS: &[(usize, &str, &str, &str, &str)] = &[
            (
                0,
                "ggml-tiny.bin",
                "Ringan · Tiny (~75 MB)",
                "PALING LANCAR",
                "~1 dtk/chunk di CPU. Paling responsif untuk live.",
            ),
            (
                1,
                "ggml-base.bin",
                "Seimbang · Base (~142 MB)",
                "CEPAT",
                "Lebih akurat dari Tiny, masih cepat di CPU.",
            ),
            (
                2,
                "ggml-small-q5_1.bin",
                "Pro · Small Q5 (~181 MB)",
                "SEDANG",
                "~6 dtk/chunk di CPU. Lebih akurat tapi agak jeda.",
            ),
            (
                3,
                "ggml-medium-q5_0.bin",
                "Studio · Medium Q5 (~539 MB)",
                "BERAT CPU",
                "Bahasa Indonesia lebih rapi; disarankan GPU.",
            ),
            (
                4,
                "ggml-large-v3-turbo-q5_0.bin",
                "Turbo · Large v3 (~574 MB)",
                "BUTUH GPU",
                "~27 dtk/chunk di CPU; hanya cocok dengan GPU.",
            ),
            (
                5,
                "ggml-large-v3-q5_0.bin",
                "Ultra · Large v3 (~1.08 GB)",
                "BUTUH GPU",
                "Akurasi tertinggi; sangat berat tanpa GPU.",
            ),
        ];
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Pilih Model AI Lokal (tersimpan permanen di disk)")
                    .size(10.5)
                    .color(TEXT_DIM),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.small_button(tr(ui, "Rescan")).clicked() {
                    s.caption.rescan_local();
                }
            });
        });
        for pair in MODEL_CARDS.chunks(2) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                for (i, &(choice_idx, filename, title, badge, desc)) in pair.iter().enumerate() {
                    let mw = if i == 0 { half_w } else { half_w2 };
                    let card_inner_w = (mw - frame_pad_x).max(160.0);
                    let model_path = crate::caption::local::models_dir().join(filename);
                    let installed = model_path.is_file();
                    let size_mb = std::fs::metadata(&model_path)
                        .map(|m| m.len() as f64 / 1_048_576.0)
                        .unwrap_or(0.0);
                    let sel = s.caption.model_choice == choice_idx;
                    let frame = egui::Frame::new()
                        .fill(if sel {
                            TEAL_DARK
                        } else {
                            Color32::from_rgb(0x13, 0x18, 0x1f)
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if sel {
                                TEAL
                            } else {
                                Color32::from_rgb(0x25, 0x2e, 0x3a)
                            },
                        ))
                        .corner_radius(8.0)
                        .inner_margin(egui::Margin::symmetric(12, 8));
                    ui.allocate_ui_with_layout(
                        Vec2::new(mw, 0.0),
                        egui::Layout::top_down(egui::Align::Min),
                        |ui| {
                            ui.set_min_width(mw);
                            ui.set_max_width(mw);
                            frame.show(ui, |ui| {
                                ui.set_min_width(card_inner_w);
                                ui.set_max_width(card_inner_w);
                                ui.set_min_height(66.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                                    ui.label(
                                        RichText::new(title)
                                            .strong()
                                            .size(11.0)
                                            .color(Color32::WHITE),
                                    );
                                    ui.label(RichText::new(badge).size(8.5).color(TEAL));
                                });
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(desc).size(10.0).color(TEXT_DIM),
                                    )
                                    .wrap(),
                                );
                                ui.add_space(2.0);
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(6.0, 2.0);
                                    if installed {
                                        ui.label(
                                            RichText::new(format!("Tersimpan ({size_mb:.0} MB)"))
                                                .strong()
                                                .size(10.0)
                                                .color(TEAL),
                                        );
                                        if sel {
                                            ui.label(
                                                RichText::new("Aktif").size(10.0).color(TEXT_DIM),
                                            );
                                        } else if ui.small_button("Pakai").clicked() {
                                            s.caption
                                                .select_local_model(choice_idx, model_path.clone());
                                            s.save_settings();
                                        }
                                    } else if ui
                                        .add_enabled(
                                            !downloading,
                                            egui::Button::new(
                                                RichText::new(if downloading && sel {
                                                    "Downloading…"
                                                } else {
                                                    "Download"
                                                })
                                                .size(10.5)
                                                .color(Color32::from_rgb(0x0b, 0x11, 0x17))
                                                .strong(),
                                            )
                                            .fill(TEAL)
                                            .corner_radius(5.0),
                                        )
                                        .clicked()
                                    {
                                        s.caption.model_choice = choice_idx;
                                        s.caption.start_model_download();
                                    }
                                });
                            });
                        },
                    );
                }
            });
        }
        if let Some(dl) = &s.caption.model_dl {
            let done = dl.done.load(std::sync::atomic::Ordering::Relaxed);
            let prog = dl.progress();
            let st = dl.status.lock().map(|g| g.clone()).unwrap_or_default();
            if !done {
                ui.ctx().request_repaint_after_secs(0.1);
                ui.add(
                    egui::ProgressBar::new(prog)
                        .desired_width(ui.available_width())
                        .text(format!(
                            "{:.1} MB ({:.0}%)",
                            dl.downloaded.load(std::sync::atomic::Ordering::Relaxed) as f64
                                / 1_048_576.0,
                            prog * 100.0
                        )),
                );
            } else {
                let err = dl.error.lock().ok().and_then(|g| g.clone());
                if err.is_none() {
                    s.caption.rescan_local();
                }
                ui.label(RichText::new(st).size(10.5).color(if err.is_some() {
                    ACTIVE_RED
                } else {
                    TEAL
                }));
            }
        }
    } else {
        let browser_name = s.caption.detected_browser;
        let bg_running = s.caption.is_bg_browser_running();
        card_frame().show(ui, |ui| {
            ui.set_min_width(card_inner_full);
            ui.set_max_width(card_inner_full);
            ui.label(
                RichText::new(match browser_name {
                    Some(name) => {
                        format!("Mode Browser Ultra-Ringan (0% CPU via {name})")
                    }
                    None => "Mode Browser Ultra-Ringan (Chrome / Edge tidak terdeteksi)".to_owned(),
                })
                .strong()
                .size(12.0)
                .color(Color32::WHITE),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(if bg_running {
                        "Berjalan tersembunyi di latar belakang — dikontrol langsung dari LiveMix (memakai Default Mic Windows)."
                            .to_owned()
                    } else if let Some(name) = browser_name {
                        format!(
                            "Terdeteksi {name}! Klik tombol di bawah untuk menjalankan mesin suara secara tersembunyi di latar belakang (tanpa pop-up jendela browser), langsung masuk ke LiveMix."
                        )
                    } else {
                        format!(
                            "Install Google Chrome untuk mode latar belakang, atau buka {ws_url} secara manual."
                        )
                    })
                    .size(11.0)
                    .color(if bg_running { TEAL } else { TEXT_DIM }),
                )
                .wrap(),
            );
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
                if bg_running {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("Stop Latar Belakang")
                                    .strong()
                                    .color(Color32::WHITE),
                            )
                            .fill(ACTIVE_RED)
                            .corner_radius(5.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        s.caption.stop_bg_browser();
                    }
                } else {
                    let lbl = match browser_name {
                        Some(name) => format!("Aktifkan Latar Belakang ({name})"),
                        None => "Aktifkan Latar Belakang".to_owned(),
                    };
                    if ui
                        .add_enabled(
                            browser_name.is_some(),
                            egui::Button::new(
                                RichText::new(lbl)
                                    .strong()
                                    .color(Color32::from_rgb(0x0b, 0x11, 0x17)),
                            )
                            .fill(TEAL)
                            .corner_radius(5.0),
                        )
                        .on_hover_cursor(egui::CursorIcon::PointingHand)
                        .clicked()
                    {
                        if s.remote.is_none() {
                            let wcfg = automation::WebConfig::from_settings(&s.cfg);
                            if let Ok(r) = automation::Remote::start_with(&wcfg) {
                                s.remote = Some(r);
                            }
                        }
                        match s.caption.start_bg_browser(web_port) {
                            Ok(()) => s.save_settings(),
                            Err(e) => s.alert(&e),
                        }
                    }
                }
                if crate::ui_kit::secondary_btn(ui, "Buka di Browser").clicked() {
                    if s.remote.is_none() {
                        let wcfg = automation::WebConfig::from_settings(&s.cfg);
                        if let Ok(r) = automation::Remote::start_with(&wcfg) {
                            s.remote = Some(r);
                        }
                    }
                    s.caption.set_enabled(true);
                    ui.ctx().open_url(egui::OpenUrl::new_tab(&ws_url));
                }
                if crate::ui_kit::secondary_btn(ui, tr(ui, "Test Line")).clicked() {
                    s.caption.set_enabled(true);
                    s.caption.send_test_line();
                }
                if crate::ui_kit::secondary_btn(ui, tr(ui, "Clear Active")).clicked() {
                    s.caption.clear_active();
                }
            });
        });
    }

    // Output Target, Unified Audio Source & Live Signal Meter
    if s.caption.mic_devices.is_empty() {
        s.caption.refresh_mic_devices();
    }
    card_frame().show(ui, |ui| {
        ui.set_min_width(card_inner_full);
        ui.set_max_width(card_inner_full);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 6.0);
            ui.label(RichText::new("Output").size(11.5).color(TEXT_DIM));
            egui::ComboBox::from_id_salt("cap-target")
                .width(136.0)
                .selected_text(tr(ui, s.caption.cfg.target.label()))
                .show_ui(ui, |ui| {
                    for t in [
                        CaptionTarget::Both,
                        CaptionTarget::Landscape16x9,
                        CaptionTarget::Portrait9x16,
                    ] {
                        if ui
                            .selectable_value(&mut s.caption.cfg.target, t, tr(ui, t.label()))
                            .changed()
                        {
                            s.save_settings();
                        }
                    }
                });
            ui.label(RichText::new("Sumber Audio").size(11.5).color(TEXT_DIM));
            let src_label = if !s.caption.cfg.direct_mic_id.trim().is_empty() {
                s.caption
                    .mic_devices
                    .iter()
                    .find(|(id, _)| id == s.caption.cfg.direct_mic_id.trim())
                    .map(|(_, name)| format!("Mic: {name}"))
                    .unwrap_or_else(|| "Mic Langsung".to_owned())
            } else if s.caption.cfg.audio_bus == 0 {
                "Mixer: Master".to_owned()
            } else {
                format!(
                    "Mixer: Bus {}",
                    AUDIO_BUS_NAMES
                        .get(usize::from(s.caption.cfg.audio_bus))
                        .copied()
                        .unwrap_or("A")
                )
            };
            let mics = s.caption.mic_devices.clone();
            let mut src_changed = false;
            egui::ComboBox::from_id_salt("cap-audio-source")
                .width(190.0)
                .selected_text(src_label)
                .show_ui(ui, |ui| {
                    if ui
                        .selectable_label(
                            s.caption.cfg.direct_mic_id.trim().is_empty()
                                && s.caption.cfg.audio_bus == 0,
                            "Mixer: Master",
                        )
                        .clicked()
                    {
                        s.caption.cfg.direct_mic_id.clear();
                        s.caption.cfg.audio_bus = 0;
                        src_changed = true;
                    }
                    for idx in 1..AUDIO_BUS_NAMES.len() {
                        let lbl = format!("Mixer: Bus {}", AUDIO_BUS_NAMES[idx]);
                        if ui
                            .selectable_label(
                                s.caption.cfg.direct_mic_id.trim().is_empty()
                                    && s.caption.cfg.audio_bus == idx as u8,
                                lbl,
                            )
                            .clicked()
                        {
                            s.caption.cfg.direct_mic_id.clear();
                            s.caption.cfg.audio_bus = idx as u8;
                            src_changed = true;
                        }
                    }
                    if !mics.is_empty() {
                        ui.separator();
                        for (id, name) in &mics {
                            if ui
                                .selectable_label(
                                    s.caption.cfg.direct_mic_id.trim() == id,
                                    format!("Mic Langsung: {name}"),
                                )
                                .clicked()
                            {
                                s.caption.cfg.direct_mic_id = id.clone();
                                src_changed = true;
                            }
                        }
                    }
                });
            if src_changed {
                s.save_settings();
            }
            if ui.small_button("Refresh").clicked() {
                s.caption.refresh_mic_devices();
            }
            ui.label(RichText::new("Lang").size(11.5).color(TEXT_DIM));
            ui.add_sized(
                [42.0, 22.0],
                egui::TextEdit::singleline(&mut s.caption.cfg.language),
            );
            ui.label(RichText::new("Delay").size(11.5).color(TEXT_DIM));
            ui.add(
                egui::DragValue::new(&mut s.caption.cfg.delay_offset_ms)
                    .range(-3000..=3000)
                    .speed(10.0)
                    .suffix(" ms"),
            );
        });
        if is_local || is_cloud {
            if s.caption.cfg.enabled {
                ui.ctx().request_repaint_after_secs(0.05);
            }
            let rms = s.caption.bus.last_rms;
            let lvl = (rms * 6.0).clamp(0.0, 1.0);
            let has_sig = rms >= 0.002;
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let (mr, _) = ui.allocate_exact_size(Vec2::new(150.0, 10.0), Sense::hover());
                let p = ui.painter();
                p.rect_filled(mr, 4.0, Color32::from_rgb(0x0b, 0x10, 0x16));
                if lvl > 0.01 {
                    let bar_col = if lvl >= 0.90 {
                        ACTIVE_RED
                    } else if lvl >= 0.65 {
                        Color32::from_rgb(0xf5, 0x9e, 0x0b)
                    } else {
                        TEAL
                    };
                    p.rect_filled(
                        egui::Rect::from_min_size(mr.min, Vec2::new(mr.width() * lvl, mr.height())),
                        4.0,
                        bar_col,
                    );
                }
                let (msg, col) = if has_sig {
                    ("Sinyal Masuk OK", TEAL)
                } else {
                    (
                        "Tidak ada sinyal audio — pilih 'Mic Langsung' atau nyalakan Audio Input di LiveMix",
                        Color32::from_rgb(0xf5, 0x9e, 0x0b),
                    )
                };
                ui.add(egui::Label::new(RichText::new(msg).size(10.5).color(col)).wrap());
            });
        }
    });

    // Bottom 3-Column Strip (Auto-Clear | Kamus Koreksi | Deepgram Cloud)
    let col_w = ((row_w - 20.0) / 3.0).floor().max(150.0);
    let col_w3 = (row_w - 20.0 - 2.0 * col_w).max(150.0);
    let col_inner_w = (col_w - frame_pad_x).max(120.0);
    let col_inner_w3 = (col_w3 - frame_pad_x).max(120.0);
    let card_min_h = 90.0_f32;
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.allocate_ui_with_layout(
            Vec2::new(col_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(col_w);
                ui.set_max_width(col_w);
                card_frame().show(ui, |ui| {
                    ui.set_min_width(col_inner_w);
                    ui.set_max_width(col_inner_w);
                    ui.set_min_height(card_min_h);
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_inner_w, 20.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.label(RichText::new("Auto-Clear").strong().size(11.5));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let lbl = if s.caption.cfg.auto_clear_secs <= 0.05 {
                                        "Off".into()
                                    } else {
                                        format!("{:.1} s", s.caption.cfg.auto_clear_secs)
                                    };
                                    ui.label(RichText::new(lbl).size(11.0).color(TEAL));
                                },
                            );
                        },
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new("Hapus teks otomatis saat berhenti bicara.")
                                .size(10.0)
                                .color(TEXT_DIM),
                        )
                        .wrap(),
                    );
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        ui.spacing_mut().slider_width = (col_inner_w - 8.0).max(80.0);
                        ui.add(
                            egui::Slider::new(&mut s.caption.cfg.auto_clear_secs, 0.0..=8.0)
                                .show_value(false),
                        );
                    });
                });
            },
        );

        ui.allocate_ui_with_layout(
            Vec2::new(col_w, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(col_w);
                ui.set_max_width(col_w);
                card_frame().show(ui, |ui| {
                    ui.set_min_width(col_inner_w);
                    ui.set_max_width(col_inner_w);
                    ui.set_min_height(card_min_h);
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_inner_w, 20.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.label(RichText::new("Kamus Koreksi").strong().size(11.5));
                        },
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new("Format: salah=benar, dipisah koma.")
                                .size(10.0)
                                .color(TEXT_DIM),
                        )
                        .wrap(),
                    );
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        ui.add_sized(
                            [col_inner_w, 22.0],
                            egui::TextEdit::singleline(&mut s.caption.cfg.correction_dict)
                                .hint_text("cekot=checkout, riski=Rizky"),
                        );
                    });
                });
            },
        );

        ui.allocate_ui_with_layout(
            Vec2::new(col_w3, 0.0),
            egui::Layout::top_down(egui::Align::Min),
            |ui| {
                ui.set_min_width(col_w3);
                ui.set_max_width(col_w3);
                card_frame().show(ui, |ui| {
                    ui.set_min_width(col_inner_w3);
                    ui.set_max_width(col_inner_w3);
                    ui.set_min_height(card_min_h);
                    ui.spacing_mut().item_spacing.y = 5.0;
                    ui.allocate_ui_with_layout(
                        Vec2::new(col_inner_w3, 20.0),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| {
                            ui.label(RichText::new("3. Deepgram Cloud").strong().size(11.5));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    if ui.small_button("Use").clicked() {
                                        s.caption.cfg.cloud_ws_url =
                                            "wss://api.deepgram.com/v1/listen".into();
                                        s.caption.set_profile(CaptionProfile::CloudFirst);
                                    }
                                },
                            );
                        },
                    );
                    ui.add(
                        egui::Label::new(
                            RichText::new("Opsional cloud STT (butuh API key).")
                                .size(10.0)
                                .color(TEXT_DIM),
                        )
                        .wrap(),
                    );
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                        ui.add_sized(
                            [col_inner_w3, 22.0],
                            egui::TextEdit::singleline(&mut s.caption.cfg.cloud_api_key)
                                .password(true)
                                .hint_text("API Key Deepgram…"),
                        );
                    });
                });
            },
        );
    });

    // Pin Manual Override
    card_frame().show(ui, |ui| {
        ui.set_min_width(card_inner_full);
        ui.set_max_width(card_inner_full);
        ui.horizontal(|ui| {
            ui.label(RichText::new("Pin Manual:").strong().size(11.5));
            let text_w = (ui.available_width() - 166.0).max(160.0);
            ui.add_sized(
                [text_w, 24.0],
                egui::TextEdit::singleline(&mut s.caption.manual_draft)
                    .hint_text("Pengumuman atau teks manual…"),
            );
            if crate::ui_kit::primary_btn(ui, "Pin").clicked() {
                let txt = s.caption.manual_draft.clone();
                s.caption.pin_manual_text(txt);
            }
            if crate::ui_kit::secondary_btn(ui, "Unpin").clicked() {
                s.caption.pinned_text = None;
            }
        });
    });
}

fn draw_style_tab(ui: &mut egui::Ui, s: &mut Switcher) {
    let sample_text = s
        .caption
        .active_display_text()
        .map(|(t, _)| t.to_owned())
        .unwrap_or_else(|| "Halo guys selamat datang di live!".into());
    let elapsed = s.caption.active_started_at.elapsed().as_secs_f32();
    let portrait = s.caption.preview_portrait;

    // Live Preview Card with 16:9 / 9:16 + Backdrop switcher
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Pratinjau Live Subtitle")
                    .strong()
                    .size(12.0)
                    .color(TEAL),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::ui_kit::secondary_btn(ui, "Tes Gerak").clicked() {
                    s.caption.replay_animation();
                }
                if ui.selectable_label(portrait, "9:16").clicked() {
                    s.caption.preview_portrait = true;
                }
                if ui.selectable_label(!portrait, "16:9").clicked() {
                    s.caption.preview_portrait = false;
                }
            });
        });
        ui.add_space(4.0);
        let (pw, ph) = if portrait {
            (140.0, 210.0)
        } else {
            (400.0, 175.0)
        };
        ui.vertical_centered(|ui| {
            let (pr, _) = ui.allocate_exact_size(Vec2::new(pw, ph), Sense::hover());
            let p = ui.painter_at(pr);
            match s.caption.preview_bg {
                0 => {
                    // Checkerboard (Transparan)
                    let t = 10.0;
                    let cols = (pr.width() / t).ceil() as i32;
                    let rows = (pr.height() / t).ceil() as i32;
                    for ry in 0..rows {
                        for cx in 0..cols {
                            let c = if (cx + ry) % 2 == 0 {
                                Color32::from_rgb(0x1f, 0x24, 0x2c)
                            } else {
                                Color32::from_rgb(0x15, 0x18, 0x1e)
                            };
                            p.rect_filled(
                                egui::Rect::from_min_size(
                                    egui::pos2(pr.left() + cx as f32 * t, pr.top() + ry as f32 * t),
                                    Vec2::splat(t),
                                ),
                                0.0,
                                c,
                            );
                        }
                    }
                }
                1 => {
                    p.rect_filled(pr, 8.0, Color32::from_rgb(0x09, 0x0b, 0x10));
                }
                3 => {
                    p.rect_filled(pr, 8.0, Color32::from_rgb(0xe2, 0xe8, 0xf0));
                }
                _ => {
                    let mut mesh = egui::epaint::Mesh::default();
                    mesh.colored_vertex(pr.left_top(), Color32::from_rgb(0x1e, 0x29, 0x3b));
                    mesh.colored_vertex(pr.right_top(), Color32::from_rgb(0x3b, 0x1d, 0x38));
                    mesh.colored_vertex(pr.right_bottom(), Color32::from_rgb(0x0f, 0x17, 0x2a));
                    mesh.colored_vertex(pr.left_bottom(), Color32::from_rgb(0x11, 0x18, 0x27));
                    mesh.add_triangle(0, 1, 2);
                    mesh.add_triangle(0, 2, 3);
                    p.add(egui::Shape::mesh(mesh));
                }
            }
            let sz = if portrait {
                s.caption.cfg.safe_9x16
            } else {
                s.caption.cfg.safe_16x9
            };
            draw_caption_sample(
                &p,
                pr,
                &sample_text,
                true,
                &s.caption.cfg,
                elapsed,
                s.caption.last_word_at.elapsed().as_secs_f32(),
                sz,
                portrait,
            );
            p.rect_stroke(
                pr,
                8.0,
                Stroke::new(1.0_f32, Color32::from_rgb(0x33, 0x41, 0x55)),
                egui::StrokeKind::Inside,
            );
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            for (idx, lbl) in [
                (0u8, "Transparan"),
                (1u8, "Gelap"),
                (2u8, "Kamera"),
                (3u8, "Terang"),
            ] {
                if ui
                    .selectable_label(s.caption.preview_bg == idx, lbl)
                    .clicked()
                {
                    s.caption.preview_bg = idx;
                }
            }
        });
    });

    // 1-Click Kinetic Quick Presets (2-column grid matching reference screenshot)
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Preset Gaya Cepat (1-Klik)")
                    .strong()
                    .size(12.0)
                    .color(TEAL),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new("10 Gaya").size(10.5).color(TEXT_DIM));
            });
        });
        ui.label(
            RichText::new("Langsung atur style, animasi kinetic, jumlah kata & ukuran font.")
                .size(10.5)
                .color(TEXT_DIM),
        );
        ui.add_space(4.0);

        struct QuickPreset {
            label: &'static str,
            dot: Color32,
            style: CaptionStylePreset,
            anim: CaptionAnimation,
            words: u8,
            font: f32,
            caps: bool,
            hl: bool,
            stroke: bool,
            opacity: f32,
        }
        let quick: [QuickPreset; 10] = [
            QuickPreset {
                label: "Viral 4 Kata (Hormozi Gold)",
                dot: Color32::from_rgb(0xfa, 0xcc, 0x15),
                style: CaptionStylePreset::VibrantPop,
                anim: CaptionAnimation::PopScale,
                words: 4,
                font: 28.0,
                caps: true,
                hl: true,
                stroke: false,
                opacity: 0.95,
            },
            QuickPreset {
                label: "Sticker Box TikTok (Elastic)",
                dot: TEAL,
                style: CaptionStylePreset::StickerBox,
                anim: CaptionAnimation::PopScale,
                words: 4,
                font: 24.0,
                caps: false,
                hl: true,
                stroke: true,
                opacity: 0.85,
            },
            QuickPreset {
                label: "1 Kata Hype (Zoom Punch)",
                dot: PINK,
                style: CaptionStylePreset::BreakingAlert,
                anim: CaptionAnimation::PopScale,
                words: 1,
                font: 36.0,
                caps: true,
                hl: true,
                stroke: true,
                opacity: 0.95,
            },
            QuickPreset {
                label: "Glass Transparan (Poppins)",
                dot: Color32::from_rgb(0x94, 0xa3, 0xb8),
                style: CaptionStylePreset::MinimalGlass,
                anim: CaptionAnimation::FadeIn,
                words: 6,
                font: 21.0,
                caps: false,
                hl: false,
                stroke: true,
                opacity: 0.65,
            },
            QuickPreset {
                label: "Broadcast News Ribbon",
                dot: Color32::from_rgb(0x3b, 0x82, 0xf6),
                style: CaptionStylePreset::BroadcastLower,
                anim: CaptionAnimation::SlideUp,
                words: 8,
                font: 20.0,
                caps: false,
                hl: false,
                stroke: false,
                opacity: 0.88,
            },
            QuickPreset {
                label: "Gradient Glow (Modern)",
                dot: Color32::from_rgb(0x8b, 0x5c, 0xf6),
                style: CaptionStylePreset::GradientGlow,
                anim: CaptionAnimation::SlideUp,
                words: 6,
                font: 22.0,
                caps: false,
                hl: false,
                stroke: true,
                opacity: 0.85,
            },
            QuickPreset {
                label: "3D Keycap Per Kata (CAPS)",
                dot: Color32::from_rgb(0xf5, 0x9e, 0x0b),
                style: CaptionStylePreset::StickerBox,
                anim: CaptionAnimation::SlideUp,
                words: 3,
                font: 26.0,
                caps: true,
                hl: true,
                stroke: true,
                opacity: 0.92,
            },
            QuickPreset {
                label: "Netflix Putih Sinematik",
                dot: Color32::WHITE,
                style: CaptionStylePreset::CinemaSub,
                anim: CaptionAnimation::FadeIn,
                words: 8,
                font: 22.0,
                caps: false,
                hl: false,
                stroke: false,
                opacity: 0.0,
            },
            QuickPreset {
                label: "Typewriter Live Story",
                dot: Color32::from_rgb(0x38, 0xbd, 0xf8),
                style: CaptionStylePreset::MinimalGlass,
                anim: CaptionAnimation::Typewriter,
                words: 6,
                font: 21.0,
                caps: false,
                hl: false,
                stroke: true,
                opacity: 0.78,
            },
            QuickPreset {
                label: "YouTube CC Klasik",
                dot: Color32::from_rgb(0x64, 0x74, 0x8b),
                style: CaptionStylePreset::MinimalGlass,
                anim: CaptionAnimation::None,
                words: 8,
                font: 19.0,
                caps: false,
                hl: false,
                stroke: false,
                opacity: 0.82,
            },
        ];

        let gap = 8.0_f32;
        let btn_w = ((ui.available_width() - gap) * 0.5).max(160.0);
        for row in 0..5 {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                for col in 0..2 {
                    let qp = &quick[row * 2 + col];
                    let is_active = s.caption.cfg.style_preset == qp.style
                        && s.caption.cfg.animation == qp.anim
                        && s.caption.cfg.max_words == qp.words
                        && s.caption.cfg.uppercase == qp.caps;
                    let (r, resp) = ui.allocate_exact_size(Vec2::new(btn_w, 30.0), Sense::click());
                    let resp = resp.on_hover_cursor(egui::CursorIcon::PointingHand);
                    let p = ui.painter();
                    p.rect_filled(
                        r,
                        6.0,
                        if is_active {
                            TEAL
                        } else if resp.hovered() {
                            Color32::from_rgb(0x22, 0x2b, 0x38)
                        } else {
                            Color32::from_rgb(0x18, 0x1f, 0x29)
                        },
                    );
                    p.rect_stroke(
                        r,
                        6.0,
                        Stroke::new(
                            1.0_f32,
                            if is_active {
                                TEAL
                            } else {
                                Color32::from_rgb(0x2a, 0x34, 0x43)
                            },
                        ),
                        egui::StrokeKind::Inside,
                    );
                    p.circle_filled(
                        egui::pos2(r.left() + 12.0, r.center().y),
                        4.5,
                        if is_active {
                            Color32::from_rgb(0x0b, 0x11, 0x17)
                        } else {
                            qp.dot
                        },
                    );
                    p.text(
                        egui::pos2(r.left() + 24.0, r.center().y),
                        egui::Align2::LEFT_CENTER,
                        qp.label,
                        egui::FontId::proportional(11.0),
                        if is_active {
                            Color32::from_rgb(0x0b, 0x11, 0x17)
                        } else {
                            TEXT
                        },
                    );
                    if resp.clicked() {
                        s.caption.cfg.style_preset = qp.style;
                        s.caption.cfg.animation = qp.anim;
                        s.caption.cfg.max_words = qp.words;
                        s.caption.cfg.font_size = qp.font;
                        s.caption.cfg.uppercase = qp.caps;
                        s.caption.cfg.highlight_active = qp.hl;
                        s.caption.cfg.stroke_enabled = qp.stroke;
                        s.caption.cfg.bg_opacity = qp.opacity;
                        s.caption.replay_animation();
                    }
                }
            });
            ui.add_space(5.0);
        }
    });

    // Quick Style Template Gallery
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(
            RichText::new("Gaya Tampilan")
                .strong()
                .size(12.0)
                .color(TEAL),
        );
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            for preset in CaptionStylePreset::ALL {
                let on = s.caption.cfg.style_preset == preset;
                let btn =
                    egui::Button::new(RichText::new(preset.label()).strong().size(11.0).color(
                        if on {
                            Color32::from_rgb(0x0b, 0x11, 0x17)
                        } else {
                            TEXT_DIM
                        },
                    ))
                    .fill(if on {
                        TEAL
                    } else {
                        Color32::from_rgb(0x1b, 0x22, 0x2d)
                    })
                    .corner_radius(5.0)
                    .min_size(Vec2::new(98.0, 26.0));
                if ui.add(btn).clicked() {
                    s.caption.cfg.style_preset = preset;
                    s.caption.replay_animation();
                }
            }
        });
    });

    // Animation, Pills & Safe Zone sliders
    card_frame().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(6.0, 6.0);
            ui.label(RichText::new("Animasi:").size(11.0).color(TEXT_DIM));
            for anim in CaptionAnimation::ALL {
                let on = s.caption.cfg.animation == anim;
                if ui.selectable_label(on, anim.label()).clicked() {
                    s.caption.cfg.animation = anim;
                    s.caption.replay_animation();
                }
            }
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            ui.toggle_value(&mut s.caption.cfg.highlight_active, "Highlight");
            ui.toggle_value(&mut s.caption.cfg.uppercase, "CAPS");
            ui.toggle_value(&mut s.caption.cfg.stroke_enabled, "Stroke");
            ui.add_space(10.0);
            ui.label(RichText::new("Align:").size(11.0).color(TEXT_DIM));
            for (idx, lbl) in [(0u8, "Kiri"), (1u8, "Tengah"), (2u8, "Kanan")] {
                if ui
                    .selectable_label(s.caption.cfg.align == idx, lbl)
                    .clicked()
                {
                    s.caption.cfg.align = idx;
                }
            }
        });
        ui.add_space(4.0);
        egui::Grid::new("caption-style-sliders")
            .num_columns(2)
            .spacing([14.0, 6.0])
            .show(ui, |ui| {
                ui.label("Maks Kata di Layar");
                ui.add(egui::Slider::new(&mut s.caption.cfg.max_words, 1..=16).suffix(" kata"));
                ui.end_row();
                ui.label("Ukuran Font");
                ui.add(egui::Slider::new(&mut s.caption.cfg.font_size, 12.0..=42.0).suffix(" px"));
                ui.end_row();
                ui.label("Transparansi Box");
                ui.add(egui::Slider::new(&mut s.caption.cfg.bg_opacity, 0.0..=1.0));
                ui.end_row();
                ui.label("Safe Zone 16:9 / 9:16");
                ui.horizontal(|ui| {
                    ui.add(
                        egui::DragValue::new(&mut s.caption.cfg.safe_16x9.bottom_pct)
                            .range(2.0..=30.0)
                            .suffix("% 16:9"),
                    );
                    ui.add(
                        egui::DragValue::new(&mut s.caption.cfg.safe_9x16.bottom_pct)
                            .range(5.0..=40.0)
                            .suffix("% 9:16"),
                    );
                });
                ui.end_row();
            });
    });
}

fn draw_log_tab(ui: &mut egui::Ui, s: &mut Switcher) {
    let card_inner_w = (ui.available_width() - 26.0).max(200.0);
    card_frame().show(ui, |ui| {
        ui.set_min_width(card_inner_w);
        ui.set_max_width(card_inner_w);
        ui.horizontal(|ui| {
            ui.label(
                RichText::new(format!(
                    "{}: {} entries",
                    tr(ui, "Finalized Transcript"),
                    s.caption.session_log.len()
                ))
                .strong()
                .size(12.0),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if crate::ui_kit::secondary_btn(ui, "Clear Log").clicked() {
                    s.caption.session_log.clear();
                }
                if crate::ui::icons::bar_icon_btn(
                    ui,
                    crate::ui::icons::Icon::Save,
                    "Export .VTT",
                    false,
                )
                .clicked()
                {
                    match s.caption.export_vtt() {
                        Ok(p) => s.notice(&format!("Caption VTT saved: {}", p.display())),
                        Err(e) => s.alert(&e),
                    }
                }
                if crate::ui::icons::bar_icon_btn(
                    ui,
                    crate::ui::icons::Icon::Save,
                    "Export .SRT",
                    true,
                )
                .clicked()
                {
                    match s.caption.export_srt() {
                        Ok(p) => s.notice(&format!("Caption SRT saved: {}", p.display())),
                        Err(e) => s.alert(&e),
                    }
                }
            });
        });
        if !s.caption.last_export.is_empty() {
            ui.add(
                egui::Label::new(
                    RichText::new(format!("Last export: {}", s.caption.last_export))
                        .size(10.5)
                        .color(TEXT_DIM),
                )
                .wrap(),
            );
        }
        ui.separator();
        if s.caption.session_log.is_empty() {
            ui.add(
                egui::Label::new(
                    RichText::new(
                        "Belum ada teks final. Gunakan Web Speech, Local Whisper, atau Test Line.",
                    )
                    .size(11.5)
                    .color(TEXT_DIM),
                )
                .wrap(),
            );
            return;
        }
        let text_w = (card_inner_w - 64.0).max(160.0);
        for entry in s.caption.session_log.iter().rev().take(100) {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                let secs = entry.start_ms / 1000;
                let (ts_r, _) = ui.allocate_exact_size(Vec2::new(50.0, 20.0), Sense::hover());
                ui.painter()
                    .rect_filled(ts_r, 4.0, Color32::from_rgb(0x1e, 0x29, 0x3b));
                ui.painter().text(
                    ts_r.center(),
                    egui::Align2::CENTER_CENTER,
                    format!("{:02}:{:02}", secs / 60, secs % 60),
                    egui::FontId::proportional(10.5),
                    TEAL,
                );
                ui.allocate_ui_with_layout(
                    Vec2::new(text_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_min_width(text_w);
                        ui.set_max_width(text_w);
                        ui.add(
                            egui::Label::new(RichText::new(&entry.text).size(11.5).color(TEXT))
                                .wrap(),
                        );
                    },
                );
            });
            ui.add_space(4.0);
        }
    });
}
