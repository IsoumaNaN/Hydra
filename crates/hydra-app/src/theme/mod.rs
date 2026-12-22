#![allow(dead_code)]

pub mod particles;
pub mod styles;

use std::sync::OnceLock;

use hydra_core::core::types::AppSettings;
use hydra_core::core::window_mgr::WindowManager;
use iced::theme::Palette as IcedPalette;
use iced::widget::{canvas, image};
use iced::{Color, Point, Rectangle, Renderer, Theme};

pub const ANIME_WAIFU_ART: &[u8] = include_bytes!("../../../../assets/themes/anime-waifu.jpg");
pub const CHRISTMAS_ART: &[u8] = include_bytes!("../../../../assets/themes/christmas.jpg");
pub const TET_ART: &[u8] = include_bytes!("../../../../assets/themes/tet.jpg");

static ANIME_WAIFU_HANDLE: OnceLock<image::Handle> = OnceLock::new();
static CHRISTMAS_HANDLE: OnceLock<image::Handle> = OnceLock::new();
static TET_HANDLE: OnceLock<image::Handle> = OnceLock::new();

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EffectKind {
    None,
    Sakura,
    Snow,
    Tet,
    Sparkles,
    Fireflies,
}

impl EffectKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Sakura => "sakura",
            Self::Snow => "snow",
            Self::Tet => "tet",
            Self::Sparkles => "sparkles",
            Self::Fireflies => "fireflies",
        }
    }

    pub fn from_str_id(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "sakura" => Self::Sakura,
            "snow" => Self::Snow,
            "tet" => Self::Tet,
            "sparkles" => Self::Sparkles,
            "fireflies" => Self::Fireflies,
            _ => Self::None,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct PresetMeta {
    pub id: &'static str,
    pub name: &'static str,
    pub subtitle: &'static str,
    pub accent_hex: &'static str,
    pub default_effect: EffectKind,
    pub force_dark: bool,
    pub has_artwork: bool,
}

pub const THEME_PRESETS: &[PresetMeta] = &[
    PresetMeta {
        id: "default",
        name: "Obsidian",
        subtitle: "Classic dark & light glass",
        accent_hex: "#818cf8",
        default_effect: EffectKind::None,
        force_dark: false,
        has_artwork: false,
    },
    PresetMeta {
        id: "anime-waifu",
        name: "Anime Dusk",
        subtitle: "Kyoto dusk window",
        accent_hex: "#d88aa4",
        default_effect: EffectKind::Sakura,
        force_dark: true,
        has_artwork: true,
    },
    PresetMeta {
        id: "christmas",
        name: "Nordic Winter",
        subtitle: "Giáng Sinh · Frost & brass",
        accent_hex: "#cca35e",
        default_effect: EffectKind::Snow,
        force_dark: true,
        has_artwork: true,
    },
    PresetMeta {
        id: "tet",
        name: "Lacquer Tết",
        subtitle: "Tết Nguyên Đán · Sơn mài",
        accent_hex: "#d6ad5c",
        default_effect: EffectKind::Tet,
        force_dark: true,
        has_artwork: true,
    },
    PresetMeta {
        id: "sakura",
        name: "Rosé Dusk",
        subtitle: "Muted twilight sakura",
        accent_hex: "#d48aa6",
        default_effect: EffectKind::Sakura,
        force_dark: true,
        has_artwork: false,
    },
    PresetMeta {
        id: "cyberpunk",
        name: "Tokyo Midnight",
        subtitle: "Restrained slate cyan",
        accent_hex: "#7dcfff",
        default_effect: EffectKind::None,
        force_dark: true,
        has_artwork: false,
    },
    PresetMeta {
        id: "aurora",
        name: "Nordic Mist",
        subtitle: "Deep frost teal",
        accent_hex: "#76b5b0",
        default_effect: EffectKind::None,
        force_dark: true,
        has_artwork: false,
    },
    PresetMeta {
        id: "forest",
        name: "Everforest",
        subtitle: "Calm charcoal sage",
        accent_hex: "#8fb996",
        default_effect: EffectKind::Fireflies,
        force_dark: true,
        has_artwork: false,
    },
    PresetMeta {
        id: "custom",
        name: "Custom Studio",
        subtitle: "Your own wallpaper & accent",
        accent_hex: "#d88aa4",
        default_effect: EffectKind::None,
        force_dark: false,
        has_artwork: false,
    },
];

pub const ACCENT_SWATCHES: &[(&str, &str)] = &[
    ("Dusty Rose", "#d88aa4"),
    ("Antique Gold", "#d6ad5c"),
    ("Warm Brass", "#cca35e"),
    ("Ice Cyan", "#7dcfff"),
    ("Soft Indigo", "#8b96f6"),
    ("Sage", "#8fb996"),
    ("Terracotta", "#cf7e6a"),
    ("Lavender", "#b49ae6"),
];

pub const EFFECT_OPTIONS: &[(&str, &str, EffectKind)] = &[
    ("none", "None", EffectKind::None),
    ("sakura", "Sakura Petals", EffectKind::Sakura),
    ("snow", "Winter Snow", EffectKind::Snow),
    ("tet", "Tết Gold Dust", EffectKind::Tet),
    ("sparkles", "Soft Glints", EffectKind::Sparkles),
    ("fireflies", "Woodland Fireflies", EffectKind::Fireflies),
];

pub fn preset_meta(id: &str) -> &'static PresetMeta {
    THEME_PRESETS
        .iter()
        .find(|p| p.id == id)
        .unwrap_or(&THEME_PRESETS[0])
}

pub fn preset_artwork_handle(preset_id: &str) -> Option<image::Handle> {
    match preset_id {
        "anime-waifu" => Some(
            ANIME_WAIFU_HANDLE
                .get_or_init(|| image::Handle::from_bytes(ANIME_WAIFU_ART))
                .clone(),
        ),
        "christmas" => Some(
            CHRISTMAS_HANDLE
                .get_or_init(|| image::Handle::from_bytes(CHRISTMAS_ART))
                .clone(),
        ),
        "tet" => Some(
            TET_HANDLE
                .get_or_init(|| image::Handle::from_bytes(TET_ART))
                .clone(),
        ),
        _ => None,
    }
}

#[derive(Debug, Clone)]
pub struct ThemePalette {
    pub shell_bg: Color,
    pub shell_bg_solid: Color,
    pub surface_elevated: Color,
    pub surface_card: Color,
    pub surface_hover: Color,
    pub surface_selected: Color,
    pub surface_selected_ring: Color,
    pub surface_pill: Color,
    pub footer_bg: Color,
    pub icon_well: Color,
    pub border_shell: Color,
    pub border_subtle: Color,
    pub border_popover: Color,
    pub text_primary: Color,
    pub text_secondary: Color,
    pub text_muted: Color,
    pub text_placeholder: Color,
    pub accent: Color,
    pub accent_strong: Color,
    pub accent_soft: Color,
    pub accent_border: Color,
    pub match_bg: Color,
    pub match_text: Color,
    pub success: Color,
    pub success_soft: Color,
    pub warning: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub danger_border: Color,
    pub kbd_bg: Color,
    pub kbd_border: Color,
    pub kbd_text: Color,
    pub scrollbar_thumb: Color,
    pub scrollbar_thumb_hover: Color,
    pub scrim_left: Color,
    pub scrim_mid: Color,
    pub scrim_right: Color,
    pub is_dark: bool,
    pub preset_id: String,
}

const fn rgba8(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

const fn rgb8(r: u8, g: u8, b: u8) -> Color {
    rgba8(r, g, b, 1.0)
}

pub fn with_alpha(c: Color, a: f32) -> Color {
    Color {
        a: a.clamp(0.0, 1.0),
        ..c
    }
}

pub fn mix_color(a: Color, b: Color, t: f32) -> Color {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color {
        r: a.r * inv + b.r * t,
        g: a.g * inv + b.g * t,
        b: a.b * inv + b.b * t,
        a: a.a * inv + b.a * t,
    }
}

impl ThemePalette {
    pub fn parse_hex_color(hex: &str) -> Option<Color> {
        let s = hex.trim().strip_prefix('#').unwrap_or(hex.trim());
        match s.len() {
            6 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                Some(rgb8(r, g, b))
            }
            3 => {
                let r = u8::from_str_radix(&s[0..1], 16).ok()? * 17;
                let g = u8::from_str_radix(&s[1..2], 16).ok()? * 17;
                let b = u8::from_str_radix(&s[2..3], 16).ok()? * 17;
                Some(rgb8(r, g, b))
            }
            8 => {
                let r = u8::from_str_radix(&s[0..2], 16).ok()?;
                let g = u8::from_str_radix(&s[2..4], 16).ok()?;
                let b = u8::from_str_radix(&s[4..6], 16).ok()?;
                let a = u8::from_str_radix(&s[6..8], 16).ok()? as f32 / 255.0;
                Some(rgba8(r, g, b, a))
            }
            _ => None,
        }
    }

    pub fn resolve_active_effect(settings: &AppSettings) -> EffectKind {
        if !settings.theme_effects {
            return EffectKind::None;
        }
        if settings.theme_preset == "custom" {
            return EffectKind::from_str_id(&settings.custom_effect);
        }
        preset_meta(&settings.theme_preset).default_effect
    }

    pub fn from_settings(settings: &AppSettings) -> Self {
        let preset_id = settings.theme_preset.as_str();
        let has_custom_bg = settings.has_custom_bg_image();
        let pref_dark = match settings.theme.as_str() {
            "dark" => true,
            "light" => false,
            _ => WindowManager::windows_prefers_dark_mode(),
        };

        let mut p = match preset_id {
            "anime-waifu" => Self::dark_preset(
                "anime-waifu",
                rgba8(18, 21, 30, 0.62),
                rgb8(19, 22, 32),
                rgb8(216, 138, 164),
                rgb8(235, 178, 197),
                rgb8(240, 242, 248),
                rgb8(168, 176, 194),
                rgba8(200, 208, 224, 0.11),
                rgba8(18, 21, 30, 0.80),
                rgba8(18, 21, 30, 0.48),
                rgba8(18, 21, 30, 0.08),
            ),
            "christmas" => Self::dark_preset(
                "christmas",
                rgba8(14, 21, 21, 0.62),
                rgb8(15, 22, 22),
                rgb8(204, 163, 94),
                rgb8(227, 196, 136),
                rgb8(240, 244, 242),
                rgb8(162, 176, 173),
                rgba8(202, 214, 212, 0.11),
                rgba8(14, 21, 21, 0.80),
                rgba8(14, 21, 21, 0.50),
                rgba8(14, 21, 21, 0.10),
            ),
            "tet" => Self::dark_preset(
                "tet",
                rgba8(26, 15, 16, 0.64),
                rgb8(25, 15, 16),
                rgb8(214, 173, 92),
                rgb8(235, 208, 148),
                rgb8(246, 241, 234),
                rgb8(186, 168, 158),
                rgba8(226, 200, 164, 0.12),
                rgba8(26, 15, 16, 0.80),
                rgba8(26, 15, 16, 0.46),
                rgba8(26, 15, 16, 0.08),
            ),
            "sakura" => Self::dark_preset(
                "sakura",
                rgba8(22, 19, 29, 0.66),
                rgb8(23, 20, 30),
                rgb8(212, 138, 166),
                rgb8(232, 180, 200),
                rgb8(242, 239, 246),
                rgb8(170, 164, 184),
                rgba8(212, 192, 216, 0.11),
                rgba8(22, 19, 29, 0.80),
                rgba8(22, 19, 29, 0.48),
                rgba8(22, 19, 29, 0.12),
            ),
            "cyberpunk" => Self::dark_preset(
                "cyberpunk",
                rgba8(16, 20, 31, 0.68),
                rgb8(16, 20, 31),
                rgb8(125, 207, 255),
                rgb8(180, 228, 255),
                rgb8(238, 242, 250),
                rgb8(160, 173, 196),
                rgba8(180, 204, 232, 0.11),
                rgba8(16, 20, 31, 0.80),
                rgba8(16, 20, 31, 0.48),
                rgba8(16, 20, 31, 0.12),
            ),
            "aurora" => Self::dark_preset(
                "aurora",
                rgba8(16, 24, 32, 0.66),
                rgb8(16, 24, 32),
                rgb8(118, 181, 176),
                rgb8(165, 211, 207),
                rgb8(238, 244, 246),
                rgb8(162, 180, 188),
                rgba8(186, 210, 214, 0.11),
                rgba8(16, 24, 32, 0.80),
                rgba8(16, 24, 32, 0.48),
                rgba8(16, 24, 32, 0.12),
            ),
            "forest" => Self::dark_preset(
                "forest",
                rgba8(19, 26, 22, 0.66),
                rgb8(19, 26, 22),
                rgb8(143, 185, 150),
                rgb8(183, 214, 188),
                rgb8(238, 244, 238),
                rgb8(164, 180, 168),
                rgba8(196, 214, 198, 0.11),
                rgba8(19, 26, 22, 0.80),
                rgba8(19, 26, 22, 0.48),
                rgba8(19, 26, 22, 0.12),
            ),
            "custom" => {
                let accent = Self::parse_hex_color(&settings.custom_accent)
                    .unwrap_or_else(|| rgb8(216, 138, 164));
                let use_dark = pref_dark || has_custom_bg;
                if use_dark {
                    let strong = mix_color(accent, Color::WHITE, 0.28);
                    let mut base = Self::dark_preset(
                        "custom",
                        if has_custom_bg {
                            rgba8(15, 16, 22, 0.62)
                        } else {
                            rgba8(15, 16, 21, 0.64)
                        },
                        rgb8(19, 20, 26),
                        accent,
                        strong,
                        rgb8(242, 244, 248),
                        rgb8(166, 174, 192),
                        rgba8(220, 226, 240, 0.11),
                        rgba8(14, 16, 22, 0.82),
                        rgba8(14, 16, 22, 0.50),
                        rgba8(14, 16, 22, 0.16),
                    );
                    base.match_text = mix_color(accent, Color::WHITE, 0.55);
                    base
                } else {
                    let strong = mix_color(accent, Color::BLACK, 0.24);
                    let mut base = Self::light_default("custom");
                    base.accent = accent;
                    base.accent_strong = strong;
                    base.accent_soft = with_alpha(accent, 0.14);
                    base.accent_border = with_alpha(accent, 0.30);
                    base.surface_selected = with_alpha(accent, 0.13);
                    base.surface_selected_ring = with_alpha(accent, 0.26);
                    base.match_bg = with_alpha(accent, 0.16);
                    base.match_text = mix_color(accent, Color::BLACK, 0.35);
                    base
                }
            }
            _ => {
                if pref_dark {
                    Self::dark_default("default")
                } else {
                    Self::light_default("default")
                }
            }
        };

        // Backdrop material alpha tuning (Acrylic / Mica / Solid)
        match settings.backdrop.as_str() {
            "solid" => {
                p.shell_bg = p.shell_bg_solid;
            }
            "mica" => {
                let target_alpha = if p.is_dark {
                    (p.shell_bg.a - 0.08).clamp(0.52, 0.62)
                } else {
                    (p.shell_bg.a - 0.10).clamp(0.66, 0.78)
                };
                p.shell_bg = with_alpha(p.shell_bg, target_alpha);
            }
            _ => {
                // Acrylic default alpha already tuned per preset
            }
        }

        p
    }

    #[allow(clippy::too_many_arguments)]
    fn dark_preset(
        preset_id: &str,
        shell_bg: Color,
        shell_bg_solid: Color,
        accent: Color,
        accent_strong: Color,
        text_primary: Color,
        text_secondary: Color,
        border_shell: Color,
        scrim_left: Color,
        scrim_mid: Color,
        scrim_right: Color,
    ) -> Self {
        let surface_elevated = with_alpha(mix_color(shell_bg_solid, Color::WHITE, 0.06), 0.96);
        let footer_bg = with_alpha(mix_color(shell_bg_solid, Color::BLACK, 0.32), 0.44);
        Self {
            shell_bg,
            shell_bg_solid,
            surface_elevated,
            surface_card: rgba8(255, 255, 255, 0.048),
            surface_hover: rgba8(255, 255, 255, 0.062),
            surface_selected: with_alpha(accent, 0.145),
            surface_selected_ring: with_alpha(accent, 0.25),
            surface_pill: rgba8(255, 255, 255, 0.085),
            footer_bg,
            icon_well: rgba8(255, 255, 255, 0.075),
            border_shell,
            border_subtle: rgba8(255, 255, 255, 0.08),
            border_popover: rgba8(255, 255, 255, 0.14),
            text_primary,
            text_secondary,
            text_muted: mix_color(text_secondary, shell_bg_solid, 0.22),
            text_placeholder: mix_color(text_secondary, shell_bg_solid, 0.26),
            accent,
            accent_strong,
            accent_soft: with_alpha(accent, 0.15),
            accent_border: with_alpha(accent, 0.30),
            match_bg: with_alpha(accent, 0.22),
            match_text: mix_color(accent_strong, Color::WHITE, 0.38),
            success: rgb8(110, 212, 148),
            success_soft: rgba8(110, 212, 148, 0.14),
            warning: rgb8(232, 188, 102),
            danger: rgb8(239, 122, 122),
            danger_soft: rgba8(239, 104, 104, 0.15),
            danger_border: rgba8(239, 104, 104, 0.34),
            kbd_bg: rgba8(255, 255, 255, 0.085),
            kbd_border: rgba8(255, 255, 255, 0.14),
            kbd_text: rgb8(208, 216, 228),
            scrollbar_thumb: rgba8(255, 255, 255, 0.16),
            scrollbar_thumb_hover: rgba8(255, 255, 255, 0.28),
            scrim_left,
            scrim_mid,
            scrim_right,
            is_dark: true,
            preset_id: preset_id.to_string(),
        }
    }

    fn dark_default(preset_id: &str) -> Self {
        Self::dark_preset(
            preset_id,
            rgba8(15, 16, 21, 0.64),
            rgb8(18, 19, 25),
            rgb8(129, 140, 248),
            rgb8(165, 180, 252),
            rgb8(243, 245, 250),
            rgb8(166, 174, 192),
            rgba8(255, 255, 255, 0.11),
            rgba8(15, 16, 21, 0.82),
            rgba8(15, 16, 21, 0.50),
            rgba8(15, 16, 21, 0.16),
        )
    }

    fn light_default(preset_id: &str) -> Self {
        let accent = rgb8(79, 70, 229);
        Self {
            shell_bg: rgba8(247, 248, 252, 0.82),
            shell_bg_solid: rgb8(246, 247, 251),
            surface_elevated: rgba8(255, 255, 255, 0.96),
            surface_card: rgba8(255, 255, 255, 0.68),
            surface_hover: rgba8(15, 23, 42, 0.048),
            surface_selected: rgba8(79, 70, 229, 0.115),
            surface_selected_ring: rgba8(79, 70, 229, 0.24),
            surface_pill: rgba8(15, 23, 42, 0.065),
            footer_bg: rgba8(239, 241, 247, 0.72),
            icon_well: rgba8(15, 23, 42, 0.055),
            border_shell: rgba8(15, 23, 42, 0.13),
            border_subtle: rgba8(15, 23, 42, 0.085),
            border_popover: rgba8(15, 23, 42, 0.14),
            text_primary: rgb8(16, 19, 26),
            text_secondary: rgb8(82, 91, 108),
            text_muted: rgb8(124, 132, 150),
            text_placeholder: rgb8(137, 146, 164),
            accent,
            accent_strong: rgb8(67, 56, 202),
            accent_soft: rgba8(79, 70, 229, 0.12),
            accent_border: rgba8(79, 70, 229, 0.28),
            match_bg: rgba8(79, 70, 229, 0.14),
            match_text: rgb8(55, 48, 163),
            success: rgb8(21, 128, 61),
            success_soft: rgba8(21, 128, 61, 0.11),
            warning: rgb8(180, 83, 9),
            danger: rgb8(220, 38, 38),
            danger_soft: rgba8(220, 38, 38, 0.10),
            danger_border: rgba8(220, 38, 38, 0.28),
            kbd_bg: rgba8(15, 23, 42, 0.06),
            kbd_border: rgba8(15, 23, 42, 0.12),
            kbd_text: rgb8(71, 85, 105),
            scrollbar_thumb: rgba8(15, 23, 42, 0.20),
            scrollbar_thumb_hover: rgba8(15, 23, 42, 0.32),
            scrim_left: rgba8(247, 248, 252, 0.88),
            scrim_mid: rgba8(247, 248, 252, 0.56),
            scrim_right: rgba8(247, 248, 252, 0.18),
            is_dark: false,
            preset_id: preset_id.to_string(),
        }
    }

    pub fn to_iced_theme(&self) -> Theme {
        Theme::custom(
            format!("Hydra-{}", self.preset_id),
            IcedPalette {
                background: Color::TRANSPARENT,
                text: self.text_primary,
                primary: self.accent,
                success: self.success,
                warning: self.warning,
                danger: self.danger,
            },
        )
    }
}

/// Legacy skeleton stub kept until Wave 2B replaces `views/mod.rs`.
#[derive(Debug, Default)]
pub struct ParticleCanvasStub;

impl<Message> canvas::Program<Message> for ParticleCanvasStub {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        let mut frame = canvas::Frame::new(renderer, bounds.size());
        let dot = canvas::Path::circle(
            Point::new(bounds.width * 0.85, bounds.height * 0.25),
            2.0,
        );
        frame.fill(&dot, Color::from_rgba(1.0, 1.0, 1.0, 0.08));
        vec![frame.into_geometry()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_presets_and_hex_parser_work() {
        assert_eq!(THEME_PRESETS.len(), 9);
        assert_eq!(ACCENT_SWATCHES.len(), 8);
        assert_eq!(EFFECT_OPTIONS.len(), 6);
        assert!(preset_artwork_handle("anime-waifu").is_some());
        assert!(preset_artwork_handle("christmas").is_some());
        assert!(preset_artwork_handle("tet").is_some());
        assert!(preset_artwork_handle("default").is_none());

        let c6 = ThemePalette::parse_hex_color("#d88aa4").expect("valid 6-char hex");
        assert!((c6.r - 216.0 / 255.0).abs() < 0.005);
        assert!(ThemePalette::parse_hex_color("#f0a").is_some());
        assert!(ThemePalette::parse_hex_color("not-a-color").is_none());

        let mut settings = AppSettings {
            theme_preset: "tet".to_string(),
            backdrop: "solid".to_string(),
            ..AppSettings::default()
        };
        let palette = ThemePalette::from_settings(&settings);
        assert!(palette.is_dark);
        assert_eq!(palette.shell_bg, palette.shell_bg_solid);
        assert_eq!(ThemePalette::resolve_active_effect(&settings), EffectKind::Tet);

        settings.theme_effects = false;
        assert_eq!(ThemePalette::resolve_active_effect(&settings), EffectKind::None);
    }
}
