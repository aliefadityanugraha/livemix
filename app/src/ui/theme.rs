//! Modular modern broadcast theming system (`ThemePreset`, `MotionLevel`, `ThemeTokens`,
//! `ThemeConfig`) for LiveMix. Applied only on startup or when preset/motion settings change.
use eframe::egui::{self, Color32, CornerRadius, Stroke, Vec2};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    #[default]
    MidnightSlate,
    ObsidianCyan,
    StudioGraphite,
    BroadcastEmerald,
}

impl ThemePreset {
    pub const ALL: [Self; 4] = [
        Self::MidnightSlate,
        Self::ObsidianCyan,
        Self::StudioGraphite,
        Self::BroadcastEmerald,
    ];

    pub const fn label(self) -> &'static str {
        match self {
            Self::MidnightSlate => "Midnight Slate",
            Self::ObsidianCyan => "Obsidian Cyan",
            Self::StudioGraphite => "Studio Graphite",
            Self::BroadcastEmerald => "Broadcast Emerald",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::MidnightSlate => "midnight_slate",
            Self::ObsidianCyan => "obsidian_cyan",
            Self::StudioGraphite => "studio_graphite",
            Self::BroadcastEmerald => "broadcast_emerald",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "midnight_slate" | "midnight" => Some(Self::MidnightSlate),
            "obsidian_cyan" | "obsidian" | "cyan" => Some(Self::ObsidianCyan),
            "studio_graphite" | "graphite" => Some(Self::StudioGraphite),
            "broadcast_emerald" | "emerald" | "slate" => Some(Self::BroadcastEmerald),
            _ => None,
        }
    }

    pub fn tokens(self) -> ThemeTokens {
        match self {
            Self::MidnightSlate => ThemeTokens {
                backdrop_top: Color32::from_rgb(0x0b, 0x10, 0x1a),
                backdrop_bottom: Color32::from_rgb(0x10, 0x17, 0x26),
                panel_bg: Color32::from_rgb(0x12, 0x18, 0x23),
                card_bg: Color32::from_rgb(0x17, 0x20, 0x2e),
                card_hover: Color32::from_rgb(0x21, 0x2d, 0x40),
                extreme_bg: Color32::from_rgb(0x0a, 0x0f, 0x18),
                border_subtle: Color32::from_rgb(0x27, 0x35, 0x49),
                border_focus: Color32::from_rgb(0x5b, 0x9b, 0xf8),
                accent: Color32::from_rgb(0x5b, 0x9b, 0xf8),
                accent_soft: Color32::from_rgba_unmultiplied(0x5b, 0x9b, 0xf8, 56),
                glow_primary: Color32::from_rgba_unmultiplied(0x3b, 0x82, 0xf6, 20),
                glow_secondary: Color32::from_rgba_unmultiplied(0x63, 0x66, 0xf1, 14),
                tally_pvw: Color32::from_rgb(0x22, 0xc5, 0x5e),
                tally_pgm: Color32::from_rgb(0xef, 0x44, 0x44),
                meter_ok: Color32::from_rgb(0x22, 0xc5, 0x5e),
                meter_warn: Color32::from_rgb(0xf5, 0x9e, 0x0b),
                meter_clip: Color32::from_rgb(0xef, 0x44, 0x44),
                text: Color32::from_rgb(0xec, 0xf2, 0xf8),
                text_dim: Color32::from_rgb(0x94, 0xa3, 0xb8),
                corner_panel: CornerRadius::same(10),
                corner_card: CornerRadius::same(8),
                corner_pill: CornerRadius::same(6),
                shadow_panel: egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 20,
                    spread: 1,
                    color: Color32::from_black_alpha(150),
                },
                shadow_popup: egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 1,
                    color: Color32::from_black_alpha(170),
                },
            },
            Self::ObsidianCyan => ThemeTokens {
                backdrop_top: Color32::from_rgb(0x09, 0x0e, 0x13),
                backdrop_bottom: Color32::from_rgb(0x0d, 0x15, 0x1d),
                panel_bg: Color32::from_rgb(0x0f, 0x16, 0x1e),
                card_bg: Color32::from_rgb(0x14, 0x1d, 0x27),
                card_hover: Color32::from_rgb(0x1c, 0x29, 0x36),
                extreme_bg: Color32::from_rgb(0x08, 0x0c, 0x10),
                border_subtle: Color32::from_rgb(0x22, 0x33, 0x40),
                border_focus: Color32::from_rgb(0x38, 0xbd, 0xf8),
                accent: Color32::from_rgb(0x4e, 0xcb, 0xb0),
                accent_soft: Color32::from_rgba_unmultiplied(0x4e, 0xcb, 0xb0, 56),
                glow_primary: Color32::from_rgba_unmultiplied(0x14, 0xb8, 0xa6, 20),
                glow_secondary: Color32::from_rgba_unmultiplied(0x0e, 0xa5, 0xe9, 14),
                tally_pvw: Color32::from_rgb(0x22, 0xc5, 0x5e),
                tally_pgm: Color32::from_rgb(0xf4, 0x3f, 0x5e),
                meter_ok: Color32::from_rgb(0x2d, 0xd4, 0xbf),
                meter_warn: Color32::from_rgb(0xfa, 0xcc, 0x15),
                meter_clip: Color32::from_rgb(0xf4, 0x3f, 0x5e),
                text: Color32::from_rgb(0xed, 0xf4, 0xf7),
                text_dim: Color32::from_rgb(0x8b, 0xa1, 0xb0),
                corner_panel: CornerRadius::same(10),
                corner_card: CornerRadius::same(8),
                corner_pill: CornerRadius::same(6),
                shadow_panel: egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 20,
                    spread: 1,
                    color: Color32::from_black_alpha(160),
                },
                shadow_popup: egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 1,
                    color: Color32::from_black_alpha(180),
                },
            },
            Self::StudioGraphite => ThemeTokens {
                backdrop_top: Color32::from_rgb(0x12, 0x12, 0x14),
                backdrop_bottom: Color32::from_rgb(0x18, 0x18, 0x1b),
                panel_bg: Color32::from_rgb(0x19, 0x19, 0x1c),
                card_bg: Color32::from_rgb(0x22, 0x22, 0x26),
                card_hover: Color32::from_rgb(0x2c, 0x2c, 0x32),
                extreme_bg: Color32::from_rgb(0x0f, 0x0f, 0x11),
                border_subtle: Color32::from_rgb(0x36, 0x36, 0x3d),
                border_focus: Color32::from_rgb(0x8c, 0xbd, 0xae),
                accent: Color32::from_rgb(0x8c, 0xbd, 0xae),
                accent_soft: Color32::from_rgba_unmultiplied(0x8c, 0xbd, 0xae, 56),
                glow_primary: Color32::from_rgba_unmultiplied(0x8c, 0xbd, 0xae, 14),
                glow_secondary: Color32::from_rgba_unmultiplied(0x71, 0x71, 0x7a, 14),
                tally_pvw: Color32::from_rgb(0x22, 0xc5, 0x5e),
                tally_pgm: Color32::from_rgb(0xef, 0x44, 0x44),
                meter_ok: Color32::from_rgb(0x22, 0xc5, 0x5e),
                meter_warn: Color32::from_rgb(0xf5, 0x9e, 0x0b),
                meter_clip: Color32::from_rgb(0xef, 0x44, 0x44),
                text: Color32::from_rgb(0xf0, 0xf0, 0xf3),
                text_dim: Color32::from_rgb(0xa1, 0xa1, 0xaa),
                corner_panel: CornerRadius::same(10),
                corner_card: CornerRadius::same(8),
                corner_pill: CornerRadius::same(6),
                shadow_panel: egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 20,
                    spread: 1,
                    color: Color32::from_black_alpha(150),
                },
                shadow_popup: egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 1,
                    color: Color32::from_black_alpha(170),
                },
            },
            Self::BroadcastEmerald => ThemeTokens {
                backdrop_top: Color32::from_rgb(0x0c, 0x15, 0x14),
                backdrop_bottom: Color32::from_rgb(0x10, 0x1e, 0x1c),
                panel_bg: Color32::from_rgb(0x12, 0x1d, 0x1c),
                card_bg: Color32::from_rgb(0x18, 0x26, 0x25),
                card_hover: Color32::from_rgb(0x22, 0x35, 0x33),
                extreme_bg: Color32::from_rgb(0x09, 0x11, 0x10),
                border_subtle: Color32::from_rgb(0x2a, 0x42, 0x3f),
                border_focus: Color32::from_rgb(0x34, 0xd3, 0x99),
                accent: Color32::from_rgb(0x34, 0xd3, 0x99),
                accent_soft: Color32::from_rgba_unmultiplied(0x34, 0xd3, 0x99, 54),
                glow_primary: Color32::from_rgba_unmultiplied(0x10, 0xb9, 0x81, 18),
                glow_secondary: Color32::from_rgba_unmultiplied(0x06, 0xb6, 0xd4, 12),
                tally_pvw: Color32::from_rgb(0x34, 0xd3, 0x99),
                tally_pgm: Color32::from_rgb(0xef, 0x44, 0x44),
                meter_ok: Color32::from_rgb(0x34, 0xd3, 0x99),
                meter_warn: Color32::from_rgb(0xfb, 0xbf, 0x24),
                meter_clip: Color32::from_rgb(0xef, 0x44, 0x44),
                text: Color32::from_rgb(0xec, 0xf6, 0xf4),
                text_dim: Color32::from_rgb(0x90, 0xaa, 0xa5),
                corner_panel: CornerRadius::same(10),
                corner_card: CornerRadius::same(8),
                corner_pill: CornerRadius::same(6),
                shadow_panel: egui::epaint::Shadow {
                    offset: [0, 6],
                    blur: 20,
                    spread: 1,
                    color: Color32::from_black_alpha(155),
                },
                shadow_popup: egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 14,
                    spread: 1,
                    color: Color32::from_black_alpha(175),
                },
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MotionLevel {
    High,
    #[default]
    Subtle,
    LowPower,
}

impl MotionLevel {
    pub const ALL: [Self; 3] = [Self::High, Self::Subtle, Self::LowPower];

    pub const fn label(self) -> &'static str {
        match self {
            Self::High => "High",
            Self::Subtle => "Subtle",
            Self::LowPower => "Low Power",
        }
    }

    pub const fn code(self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Subtle => "subtle",
            Self::LowPower => "low_power",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "high" => Some(Self::High),
            "subtle" | "default" => Some(Self::Subtle),
            "low_power" | "lowpower" | "low" => Some(Self::LowPower),
            _ => None,
        }
    }

    pub const fn allows_ambient_glow(self) -> bool {
        !matches!(self, Self::LowPower)
    }

    #[allow(dead_code)]
    pub const fn allows_pulse(self) -> bool {
        !matches!(self, Self::LowPower)
    }

    /// Returns transition animation time in seconds (120–220 ms) or 0 in `LowPower`.
    pub const fn animation_time(self) -> f32 {
        match self {
            Self::High => 0.20,
            Self::Subtle => 0.14,
            Self::LowPower => 0.0,
        }
    }
}

#[allow(dead_code)]
#[derive(Clone, Copy, Debug)]
pub struct ThemeTokens {
    pub backdrop_top: Color32,
    pub backdrop_bottom: Color32,
    pub panel_bg: Color32,
    pub card_bg: Color32,
    pub card_hover: Color32,
    pub extreme_bg: Color32,
    pub border_subtle: Color32,
    pub border_focus: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub glow_primary: Color32,
    pub glow_secondary: Color32,
    pub tally_pvw: Color32,
    pub tally_pgm: Color32,
    pub meter_ok: Color32,
    pub meter_warn: Color32,
    pub meter_clip: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub corner_panel: CornerRadius,
    pub corner_card: CornerRadius,
    pub corner_pill: CornerRadius,
    pub shadow_panel: egui::epaint::Shadow,
    pub shadow_popup: egui::epaint::Shadow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub preset: ThemePreset,
    pub motion: MotionLevel,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            preset: ThemePreset::MidnightSlate,
            motion: MotionLevel::Subtle,
        }
    }
}

/// Applies `ThemeConfig` to the `egui::Context` style. Call ONLY on startup or when
/// `preset` / `motion` changes — never every frame.
pub fn apply_theme(ctx: &egui::Context, config: &ThemeConfig) {
    let t = config.preset.tokens();
    let mut v = egui::Visuals::dark();
    v.panel_fill = t.panel_bg;
    v.window_fill = t.card_bg;
    v.extreme_bg_color = t.extreme_bg;
    v.faint_bg_color = Color32::from_white_alpha(8);
    v.window_corner_radius = t.corner_panel;
    v.menu_corner_radius = t.corner_card;
    v.window_stroke = Stroke::new(1.1_f32, t.border_subtle);
    v.window_shadow = t.shadow_panel;
    v.popup_shadow = t.shadow_popup;
    v.selection.bg_fill = t.accent_soft;
    v.selection.stroke = Stroke::new(1.0_f32, t.accent);

    for widget in [
        &mut v.widgets.inactive,
        &mut v.widgets.hovered,
        &mut v.widgets.active,
        &mut v.widgets.open,
    ] {
        widget.corner_radius = t.corner_pill;
        widget.expansion = 0.0;
    }
    v.widgets.inactive.bg_fill = t.card_bg;
    v.widgets.inactive.weak_bg_fill = t.card_bg;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, t.border_subtle);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, t.text);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, t.text);
    v.widgets.hovered.bg_fill = t.card_hover;
    v.widgets.hovered.weak_bg_fill = t.card_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, t.border_focus);
    v.widgets.active.bg_fill = t.accent_soft;
    v.widgets.active.weak_bg_fill = t.accent_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, t.accent);

    let mut style = egui::Style::default();
    style.spacing.window_margin = egui::Margin::same(14);
    style.spacing.menu_margin = egui::Margin::same(8);
    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    style.animation_time = config.motion.animation_time();
    style.visuals = v;
    ctx.set_style(style);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_config_defaults_and_serde_backcompat() {
        let cfg: ThemeConfig = serde_json::from_str("{}").expect("empty JSON uses defaults");
        assert_eq!(cfg.preset, ThemePreset::MidnightSlate);
        assert_eq!(cfg.motion, MotionLevel::Subtle);
    }

    #[test]
    fn codes_roundtrip_and_low_power_disables_motion() {
        for p in ThemePreset::ALL {
            assert_eq!(ThemePreset::from_code(p.code()), Some(p));
        }
        for m in MotionLevel::ALL {
            assert_eq!(MotionLevel::from_code(m.code()), Some(m));
        }
        assert!(!MotionLevel::LowPower.allows_ambient_glow());
        assert!(!MotionLevel::LowPower.allows_pulse());
        assert_eq!(MotionLevel::LowPower.animation_time(), 0.0);
        assert!(MotionLevel::Subtle.allows_ambient_glow());
        assert!(MotionLevel::High.allows_pulse());
    }
}
