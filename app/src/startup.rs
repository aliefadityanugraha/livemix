use super::*;
use std::time::Duration;

pub(crate) fn icon() -> Arc<egui::IconData> {
    let image = image::load_from_memory(include_bytes!("../assets/livemix-icon.png"))
        .expect("embedded LiveMix icon must be a PNG")
        .into_rgba8();
    let (width, height) = image.dimensions();
    Arc::new(egui::IconData {
        rgba: image.into_raw(),
        width,
        height,
    })
}

pub(crate) fn initialize(
    ctx: &egui::Context,
    gl: Option<&eframe::glow::Context>,
    screenshot: Option<String>,
) -> App {
    let mut app = App::new(screenshot);
    App::refresh_external_devices(ctx.clone());
    if app.s.cfg.theme == InterfaceTheme::Classic {
        apply_style(ctx, app.s.cfg.theme);
    } else {
        apply_fonts(ctx);
        ui::theme::apply_theme(ctx, &app.s.cfg.theme_cfg);
    }
    if let Some(gl) = gl {
        app.graphics_adapter = unsafe { gl.get_parameter_string(eframe::glow::RENDERER) };
        app.performance.set_adapter(&app.graphics_adapter);
    }
    #[cfg(windows)]
    {
        let mut preference = app.s.cfg.video_adapter.clone();
        if preference.is_empty() {
            if let Some(adapter) = media::video_adapter_names()
                .into_iter()
                .find(|adapter| media::renderer_matches_adapter(&app.graphics_adapter, adapter))
            {
                preference = adapter;
            }
        }
        // No adapter matches the OpenGL renderer: take the high-performance (dedicated) GPU
        // instead of whichever adapter Windows lists first.
        if preference.is_empty() {
            preference = "@high".into();
        }
        media::select_video_adapter(&preference);
    }
    app
}

pub(crate) struct Startup {
    logo: Option<egui::TextureHandle>,
    app: Option<App>,
    frames: u8,
}

impl Startup {
    pub fn new(ctx: &egui::Context, icon: &egui::IconData) -> Self {
        let picture = egui::ColorImage::from_rgba_unmultiplied(
            [icon.width as usize, icon.height as usize],
            &icon.rgba,
        );
        let logo = ctx.load_texture("livemix-startup", picture, egui::TextureOptions::LINEAR);
        Self {
            logo: Some(logo),
            app: None,
            frames: 0,
        }
    }
}

impl eframe::App for Startup {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        if self.frames >= 2 {
            let app = self
                .app
                .get_or_insert_with(|| initialize(ctx, frame.gl().map(Arc::as_ref), None));
            self.logo = None;
            app.update(ctx, frame);
            return;
        }
        self.frames = self.frames.saturating_add(1);
        let bg_top = Color32::from_rgb(7, 13, 24);
        let bg_bot = Color32::from_rgb(4, 8, 15);
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(bg_top))
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let center = rect.center();
                let p = ui.painter();

                // 1. Deep vertical gradient backdrop
                let mut bg_mesh = egui::Mesh::default();
                bg_mesh.colored_vertex(rect.left_top(), bg_top);
                bg_mesh.colored_vertex(rect.right_top(), Color32::from_rgb(10, 20, 36));
                bg_mesh.colored_vertex(rect.right_bottom(), bg_bot);
                bg_mesh.colored_vertex(rect.left_bottom(), bg_bot);
                bg_mesh.add_triangle(0, 1, 2);
                bg_mesh.add_triangle(0, 2, 3);
                p.add(bg_mesh);

                // 2. Subtle broadcast grid pattern
                let grid_col = Color32::from_rgba_unmultiplied(111, 167, 246, 12);
                let step = 48.0;
                let mut gx = rect.left() + step;
                while gx < rect.right() {
                    p.line_segment(
                        [egui::pos2(gx, rect.top()), egui::pos2(gx, rect.bottom())],
                        Stroke::new(1.0_f32, grid_col),
                    );
                    gx += step;
                }
                let mut gy = rect.top() + step;
                while gy < rect.bottom() {
                    p.line_segment(
                        [egui::pos2(rect.left(), gy), egui::pos2(rect.right(), gy)],
                        Stroke::new(1.0_f32, grid_col),
                    );
                    gy += step;
                }

                // 3. Soft ambient radial glows behind the hero card
                for (offset, radius, col) in [
                    (
                        egui::vec2(-110.0, -40.0),
                        260.0,
                        Color32::from_rgba_unmultiplied(47, 111, 237, 20),
                    ),
                    (
                        egui::vec2(120.0, 20.0),
                        230.0,
                        Color32::from_rgba_unmultiplied(45, 216, 255, 16),
                    ),
                    (
                        egui::vec2(0.0, -56.0),
                        145.0,
                        Color32::from_rgba_unmultiplied(45, 216, 255, 22),
                    ),
                ] {
                    p.circle_filled(center + offset, radius, col);
                }

                // 4. Elevated glass studio card
                let card_w = (rect.width() - 48.0).clamp(360.0, 520.0);
                let card_h = 390.0_f32;
                let card = egui::Rect::from_center_size(center, egui::vec2(card_w, card_h));
                p.rect_filled(
                    card.translate(egui::vec2(0.0, 12.0)),
                    20.0,
                    Color32::from_black_alpha(120),
                );
                p.rect_filled(card, 18.0, Color32::from_rgba_unmultiplied(15, 23, 36, 228));
                p.rect_stroke(
                    card,
                    18.0,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(111, 167, 246, 65)),
                    egui::StrokeKind::Inside,
                );

                // Subtle broadcast viewfinder corner brackets inside the card
                let b_len = 16.0_f32;
                let b_col = Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(45, 216, 255, 95));
                let inner = card.shrink(14.0);
                for (corner, sx, sy) in [
                    (inner.left_top(), 1.0_f32, 1.0_f32),
                    (inner.right_top(), -1.0_f32, 1.0_f32),
                    (inner.left_bottom(), 1.0_f32, -1.0_f32),
                    (inner.right_bottom(), -1.0_f32, -1.0_f32),
                ] {
                    p.line_segment([corner, corner + egui::vec2(sx * b_len, 0.0)], b_col);
                    p.line_segment([corner, corner + egui::vec2(0.0, sy * b_len)], b_col);
                }

                // 5. Logo halo + LiveMix icon
                let logo_center = egui::pos2(center.x, card.top() + 104.0);
                p.circle_filled(
                    logo_center,
                    68.0,
                    Color32::from_rgba_unmultiplied(47, 111, 237, 28),
                );
                p.circle_stroke(
                    logo_center,
                    68.0,
                    Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(45, 216, 255, 70)),
                );
                if let Some(logo) = self.logo.as_ref() {
                    p.image(
                        logo.id(),
                        egui::Rect::from_center_size(logo_center, egui::vec2(108.0, 108.0)),
                        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }

                // 6. Title + version badge
                let title_pos = egui::pos2(center.x, card.top() + 206.0);
                p.text(
                    title_pos,
                    egui::Align2::CENTER_CENTER,
                    "LiveMix",
                    egui::FontId::proportional(44.0),
                    Color32::from_rgb(244, 249, 255),
                );

                // Subtitle
                p.text(
                    egui::pos2(center.x, card.top() + 242.0),
                    egui::Align2::CENTER_CENTER,
                    "LIVE VIDEO PRODUCTION SWITCHER",
                    egui::FontId::proportional(11.5),
                    Color32::from_rgb(138, 170, 206),
                );

                // 7. Compact capability pills
                let tags = ["GPU", "Multi-Cam", "RTMP / SRT", "NDI", "Virtual Cam"];
                let pill_y = card.top() + 278.0;
                let pill_h = 22.0_f32;
                let pill_gap = 6.0_f32;
                let font = egui::FontId::proportional(10.5);
                let widths: Vec<f32> = tags
                    .iter()
                    .map(|t| {
                        p.layout_no_wrap((*t).into(), font.clone(), Color32::WHITE)
                            .size()
                            .x
                            + 16.0
                    })
                    .collect();
                let total_w: f32 =
                    widths.iter().sum::<f32>() + pill_gap * (tags.len().saturating_sub(1) as f32);
                let mut px = center.x - total_w * 0.5;
                for (tag, pw) in tags.iter().zip(widths) {
                    let pr = egui::Rect::from_min_size(
                        egui::pos2(px, pill_y - pill_h * 0.5),
                        egui::vec2(pw, pill_h),
                    );
                    p.rect_filled(pr, 11.0, Color32::from_rgba_unmultiplied(30, 48, 72, 190));
                    p.rect_stroke(
                        pr,
                        11.0,
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(111, 167, 246, 48)),
                        egui::StrokeKind::Inside,
                    );
                    p.text(
                        pr.center(),
                        egui::Align2::CENTER_CENTER,
                        *tag,
                        font.clone(),
                        Color32::from_rgb(198, 220, 245),
                    );
                    px += pw + pill_gap;
                }

                // 8. Sleek progress bar + status line
                let bar = egui::Rect::from_center_size(
                    egui::pos2(center.x, card.bottom() - 56.0),
                    egui::vec2(260.0, 5.0),
                );
                p.rect_filled(bar, 3.0, Color32::from_rgb(24, 38, 56));
                let fill = egui::Rect::from_min_size(bar.left_top(), egui::vec2(118.0, 5.0));
                let mut fill_mesh = egui::Mesh::default();
                fill_mesh.colored_vertex(fill.left_top(), Color32::from_rgb(47, 111, 237));
                fill_mesh.colored_vertex(fill.right_top(), Color32::from_rgb(45, 216, 255));
                fill_mesh.colored_vertex(fill.right_bottom(), Color32::from_rgb(45, 216, 255));
                fill_mesh.colored_vertex(fill.left_bottom(), Color32::from_rgb(47, 111, 237));
                fill_mesh.add_triangle(0, 1, 2);
                fill_mesh.add_triangle(0, 2, 3);
                p.add(fill_mesh);

                p.text(
                    egui::pos2(center.x, card.bottom() - 34.0),
                    egui::Align2::CENTER_CENTER,
                    "Initializing graphics, audio & capture devices…",
                    egui::FontId::proportional(11.5),
                    Color32::from_rgb(148, 170, 196),
                );

                // 9. Version footer below the card
                let version = format!(
                    "v{}  ·  {}",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::OS
                );
                p.text(
                    egui::pos2(center.x, rect.bottom() - 22.0),
                    egui::Align2::CENTER_CENTER,
                    version,
                    egui::FontId::monospace(10.5),
                    Color32::from_rgba_unmultiplied(154, 168, 188, 150),
                );
            });
        ctx.request_repaint_after(Duration::from_millis(220));
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        if let Some(app) = &mut self.app {
            app.on_exit(gl);
        }
    }
}
