//! Lightweight GPU-friendly backdrop gradients painted via `egui::Mesh`
//! with zero per-frame image allocations.
use super::theme::{MotionLevel, ThemeTokens};
use eframe::egui::{Color32, Mesh, Painter, Pos2, Rect, Shape};

/// Paints a subtle multi-stop linear backdrop gradient and (when `motion != LowPower`)
/// very low-opacity ambient corner glows behind panels.
pub fn paint_subtle_backdrop(
    painter: &Painter,
    rect: Rect,
    tokens: &ThemeTokens,
    motion: MotionLevel,
) {
    if rect.width() <= 1.0 || rect.height() <= 1.0 {
        return;
    }
    let mut mesh = Mesh::default();
    mesh.colored_vertex(rect.left_top(), tokens.backdrop_top);
    mesh.colored_vertex(rect.right_top(), tokens.backdrop_top);
    mesh.colored_vertex(rect.right_bottom(), tokens.backdrop_bottom);
    mesh.colored_vertex(rect.left_bottom(), tokens.backdrop_bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    painter.add(Shape::mesh(mesh));

    if motion.allows_ambient_glow() {
        let radius = rect.width().max(rect.height()) * 0.42;
        paint_soft_glow(
            painter,
            Pos2::new(rect.left() + rect.width() * 0.14, rect.top() + 18.0),
            radius * 0.65,
            tokens.glow_primary,
        );
        paint_soft_glow(
            painter,
            Pos2::new(rect.right() - rect.width() * 0.12, rect.bottom() - 24.0),
            radius * 0.55,
            tokens.glow_secondary,
        );
    }
}

fn paint_soft_glow(painter: &Painter, center: Pos2, radius: f32, color: Color32) {
    if radius <= 2.0 || color.a() == 0 {
        return;
    }
    const SEGMENTS: usize = 20;
    let mut mesh = Mesh::default();
    let edge = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 0);
    mesh.colored_vertex(center, color);
    for i in 0..=SEGMENTS {
        let ang = (i as f32 / SEGMENTS as f32) * std::f32::consts::TAU;
        let p = Pos2::new(center.x + ang.cos() * radius, center.y + ang.sin() * radius);
        mesh.colored_vertex(p, edge);
    }
    for i in 1..=SEGMENTS as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    painter.add(Shape::mesh(mesh));
}
