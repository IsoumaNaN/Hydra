#![allow(dead_code)]

use std::f32::consts::FRAC_PI_2;

use iced::border::Radius;
use iced::gradient;
use iced::widget::{button, container, scrollable, slider, text_input, toggler};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

use crate::theme::{with_alpha, ThemePalette};

pub fn shell_frame(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(p.text_primary),
        background: Some(Background::Color(p.shell_bg)),
        border: Border {
            color: p.border_shell,
            width: 1.0,
            radius: Radius::from(8.0),
        },
        shadow: Shadow::default(),
        snap: true,
    }
}

/// Left-to-right readability gradient over bundled or custom wallpapers so left
/// search text stays ultra-crisp while right-hand artwork breathes cleanly.
pub fn artwork_scrim(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let grad = gradient::Linear::new(FRAC_PI_2)
            .add_stop(0.0, p.scrim_left)
            .add_stop(0.52, p.scrim_mid)
            .add_stop(1.0, p.scrim_right);

        container::Style {
            background: Some(Background::Gradient(iced::Gradient::Linear(grad))),
            border: Border {
                radius: Radius::from(8.0),
                ..Border::default()
            },
            ..container::Style::default()
        }
    }
}

/// Subtle muted ambient corner wash for non-artwork presets (Rosé Dusk, Tokyo
/// Midnight, Nordic Mist, Everforest, image-free Custom Studio).
pub fn ambient_wash(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let grad = gradient::Linear::new(2.25)
            .add_stop(0.0, with_alpha(p.accent, 0.09))
            .add_stop(0.42, with_alpha(p.accent, 0.03))
            .add_stop(1.0, Color::TRANSPARENT);

        container::Style {
            background: Some(Background::Gradient(iced::Gradient::Linear(grad))),
            border: Border {
                radius: Radius::from(8.0),
                ..Border::default()
            },
            ..container::Style::default()
        }
    }
}

pub fn header_bar(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(p.text_primary),
        background: None,
        ..container::Style::default()
    }
}

pub fn footer_bar(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(p.text_secondary),
        background: Some(Background::Color(p.footer_bg)),
        border: Border {
            radius: Radius {
                top_left: 0.0,
                top_right: 0.0,
                bottom_right: 8.0,
                bottom_left: 8.0,
            },
            ..Border::default()
        },
        ..container::Style::default()
    }
}

pub fn divider_line(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.border_subtle)),
        ..container::Style::default()
    }
}

pub fn icon_well(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.icon_well)),
        border: Border {
            radius: Radius::from(7.0),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

pub fn card_box(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(p.text_primary),
        background: Some(Background::Color(p.surface_card)),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        ..container::Style::default()
    }
}

pub fn preview_pane(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(p.text_primary),
        background: Some(Background::Color(p.surface_card)),
        border: Border {
            color: p.border_subtle,
            width: 1.0,
            radius: Radius::from(8.0),
        },
        ..container::Style::default()
    }
}

pub fn kbd_badge(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(p.kbd_text),
        background: Some(Background::Color(p.kbd_bg)),
        border: Border {
            color: p.kbd_border,
            width: 1.0,
            radius: Radius::from(5.0),
        },
        ..container::Style::default()
    }
}

pub fn scope_pill(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(p.accent_strong),
        background: Some(Background::Color(p.accent_soft)),
        border: Border {
            color: p.accent_border,
            width: 1.0,
            radius: Radius::from(6.0),
        },
        ..container::Style::default()
    }
}

pub fn tag_badge(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(p.text_secondary),
        background: Some(Background::Color(p.surface_pill)),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(5.0),
        },
        ..container::Style::default()
    }
}

pub fn popover_panel(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(p.text_primary),
        background: Some(Background::Color(p.surface_elevated)),
        border: Border {
            color: p.border_popover,
            width: 1.0,
            radius: Radius::from(10.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_dark { 0.50 } else { 0.16 }),
            offset: Vector::new(0.0, 8.0),
            blur_radius: 24.0,
        },
        snap: true,
    }
}

pub fn modal_backdrop() -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(Color::from_rgba(0.0, 0.0, 0.0, 0.54))),
        border: Border {
            radius: Radius::from(8.0),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

pub fn modal_card(p: ThemePalette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        text_color: Some(p.text_primary),
        background: Some(Background::Color(p.surface_elevated)),
        border: Border {
            color: p.border_popover,
            width: 1.0,
            radius: Radius::from(12.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_dark { 0.62 } else { 0.22 }),
            offset: Vector::new(0.0, 12.0),
            blur_radius: 32.0,
        },
        snap: true,
    }
}

pub fn toast_pill(p: ThemePalette, tone: &str) -> impl Fn(&Theme) -> container::Style {
    let accent_border = match tone {
        "success" => with_alpha(p.success, 0.36),
        "warning" => with_alpha(p.warning, 0.38),
        "error" | "danger" => p.danger_border,
        _ => p.border_popover,
    };
    move |_| container::Style {
        text_color: Some(p.text_primary),
        background: Some(Background::Color(p.surface_elevated)),
        border: Border {
            color: accent_border,
            width: 1.0,
            radius: Radius::from(999.0),
        },
        shadow: Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, if p.is_dark { 0.48 } else { 0.16 }),
            offset: Vector::new(0.0, 6.0),
            blur_radius: 18.0,
        },
        snap: true,
    }
}

pub fn row_button(p: ThemePalette, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, border_color, border_width) = if selected {
            (
                Some(Background::Color(p.surface_selected)),
                p.surface_selected_ring,
                1.0,
            )
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (Some(Background::Color(p.surface_hover)), Color::TRANSPARENT, 0.0)
                }
                _ => (None, Color::TRANSPARENT, 0.0),
            }
        };

        button::Style {
            background: bg,
            text_color: p.text_primary,
            border: Border {
                color: border_color,
                width: border_width,
                radius: Radius::from(8.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn filter_pill_button(
    p: ThemePalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, text_color, border_color) = if active {
            (p.accent_soft, p.accent_strong, p.accent_border)
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (p.surface_hover, p.text_primary, Color::TRANSPARENT)
                }
                _ => (Color::TRANSPARENT, p.text_secondary, Color::TRANSPARENT),
            }
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color,
            border: Border {
                color: border_color,
                width: if active { 1.0 } else { 0.0 },
                radius: Radius::from(6.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn ghost_button(p: ThemePalette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, text_color) = match status {
            button::Status::Hovered | button::Status::Pressed => {
                (Some(Background::Color(p.surface_hover)), p.text_primary)
            }
            button::Status::Disabled => (None, p.text_muted),
            button::Status::Active => (None, p.text_secondary),
        };

        button::Style {
            background: bg,
            text_color,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::from(6.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn primary_button(p: ThemePalette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered => with_alpha(p.accent, 0.24),
            button::Status::Pressed => with_alpha(p.accent, 0.30),
            button::Status::Disabled => p.surface_pill,
            button::Status::Active => p.accent_soft,
        };
        let text = match status {
            button::Status::Disabled => p.text_muted,
            _ => p.accent_strong,
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color: text,
            border: Border {
                color: p.accent_border,
                width: 1.0,
                radius: Radius::from(7.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn danger_button(p: ThemePalette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let bg = match status {
            button::Status::Hovered => with_alpha(p.danger, 0.24),
            button::Status::Pressed => with_alpha(p.danger, 0.32),
            button::Status::Disabled => p.surface_pill,
            button::Status::Active => p.danger_soft,
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color: if matches!(status, button::Status::Disabled) {
                p.text_muted
            } else {
                p.danger
            },
            border: Border {
                color: p.danger_border,
                width: 1.0,
                radius: Radius::from(7.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn theme_card_button(
    p: ThemePalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, border_color, border_width) = if active {
            (p.accent_soft, p.accent, 1.5)
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => {
                    (p.surface_hover, p.border_popover, 1.0)
                }
                _ => (p.surface_card, p.border_subtle, 1.0),
            }
        };

        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.text_primary,
            border: Border {
                color: border_color,
                width: border_width,
                radius: Radius::from(9.0),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

pub fn search_input(p: ThemePalette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, _status| text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::from(0.0),
        },
        icon: p.text_muted,
        placeholder: p.text_placeholder,
        value: p.text_primary,
        selection: with_alpha(p.accent, 0.32),
    }
}

pub fn field_input(p: ThemePalette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let border_color = match status {
            text_input::Status::Focused { .. } => p.accent_border,
            text_input::Status::Hovered => p.border_popover,
            _ => p.border_subtle,
        };
        text_input::Style {
            background: Background::Color(p.surface_pill),
            border: Border {
                color: border_color,
                width: 1.0,
                radius: Radius::from(7.0),
            },
            icon: p.text_muted,
            placeholder: p.text_placeholder,
            value: p.text_primary,
            selection: with_alpha(p.accent, 0.32),
        }
    }
}

pub fn thin_scrollable(p: ThemePalette) -> impl Fn(&Theme, scrollable::Status) -> scrollable::Style {
    move |_, status| {
        let hovered = matches!(
            status,
            scrollable::Status::Hovered { .. } | scrollable::Status::Dragged { .. }
        );
        let scroller_color = if hovered {
            p.scrollbar_thumb_hover
        } else {
            p.scrollbar_thumb
        };
        let rail = scrollable::Rail {
            background: None,
            border: Border::default(),
            scroller: scrollable::Scroller {
                background: Background::Color(scroller_color),
                border: Border {
                    radius: Radius::from(2.0),
                    ..Border::default()
                },
            },
        };

        scrollable::Style {
            container: container::Style::default(),
            vertical_rail: rail,
            horizontal_rail: rail,
            gap: None,
            auto_scroll: scrollable::AutoScroll {
                background: Background::Color(p.surface_elevated),
                border: Border {
                    color: p.border_popover,
                    width: 1.0,
                    radius: Radius::from(999.0),
                },
                shadow: Shadow::default(),
                icon: p.text_secondary,
            },
        }
    }
}

pub fn accent_slider(p: ThemePalette) -> impl Fn(&Theme, slider::Status) -> slider::Style {
    move |_, status| {
        let handle_color = match status {
            slider::Status::Hovered | slider::Status::Dragged => p.accent_strong,
            slider::Status::Active => p.accent,
        };
        slider::Style {
            rail: slider::Rail {
                backgrounds: (
                    Background::Color(p.accent),
                    Background::Color(p.surface_pill),
                ),
                width: 4.0,
                border: Border {
                    radius: Radius::from(2.0),
                    ..Border::default()
                },
            },
            handle: slider::Handle {
                shape: slider::HandleShape::Circle { radius: 6.5 },
                background: Background::Color(handle_color),
                border_width: 1.5,
                border_color: p.surface_elevated,
            },
        }
    }
}

pub fn accent_toggler(p: ThemePalette) -> impl Fn(&Theme, toggler::Status) -> toggler::Style {
    move |_, status| {
        let is_toggled = matches!(
            status,
            toggler::Status::Active { is_toggled: true }
                | toggler::Status::Hovered { is_toggled: true }
                | toggler::Status::Disabled { is_toggled: true }
        );
        let bg = if is_toggled {
            p.accent
        } else {
            p.surface_pill
        };
        let fg = if is_toggled {
            Color::WHITE
        } else {
            p.text_secondary
        };

        toggler::Style {
            background: Background::Color(bg),
            background_border_width: 1.0,
            background_border_color: if is_toggled {
                p.accent_border
            } else {
                p.border_subtle
            },
            foreground: Background::Color(fg),
            foreground_border_width: 0.0,
            foreground_border_color: Color::TRANSPARENT,
            text_color: Some(p.text_primary),
            border_radius: Some(Radius::from(999.0)),
            padding_ratio: 0.14,
        }
    }
}
