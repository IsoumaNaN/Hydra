use chrono::{Local, TimeZone};
use hydra_core::core::types::AppSettings;
use iced::border::Radius;
use iced::font::{Font, Weight};
use iced::gradient;
use iced::widget::{
    button, column, container, image, row, scrollable, slider, stack, text, text_input, toggler,
    Space,
};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding};

use crate::state::{HotkeySlot, HydraApp, Message, SettingsTab};
use crate::theme::{
    preset_artwork_handle, preset_meta, styles, with_alpha, PresetMeta, ThemePalette,
    ACCENT_SWATCHES, EFFECT_OPTIONS, THEME_PRESETS,
};
use crate::views::components;

const CLIPBOARD_LIMIT_PRESETS: &[usize] = &[100, 250, 500, 1000, 2000];
const BACKDROP_MODES: &[(&str, &str)] = &[
    ("acrylic", "Acrylic"),
    ("mica", "Mica"),
    ("solid", "Solid"),
];
const COLOR_MODES: &[(&str, &str)] = &[
    ("system", "System"),
    ("dark", "Dark"),
    ("light", "Light"),
];
const BG_POSITIONS: &[(&str, &str)] = &[
    ("right", "Right"),
    ("center", "Center"),
    ("top", "Top"),
    ("left", "Left"),
];

pub fn view(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;

    let top_bar = settings_top_bar(app);
    let sidebar = settings_sidebar(app);
    let content = match app.settings_tab {
        SettingsTab::General => general_tab(app),
        SettingsTab::Themes => themes_tab(app),
        SettingsTab::FileSearch => file_search_tab(app),
        SettingsTab::Clipboard => clipboard_tab(app),
        SettingsTab::Quicklinks => quicklinks_tab(app),
    };

    let right_pane = scrollable(container(content).padding(Padding::from([14, 18])))
        .direction(scrollable::Direction::Vertical(
            scrollable::Scrollbar::new()
                .width(4)
                .scroller_width(4)
                .margin(2),
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(styles::thin_scrollable(p.clone()));

    let body = row![sidebar, components::vertical_divider(p), right_pane]
        .width(Length::Fill)
        .height(Length::Fill);

    column![top_bar, components::divider(p), body]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn settings_top_bar(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;

    let back_btn = button(app.icons.render_svg("chevron-left", p.text_secondary, 15.0))
        .on_press(Message::PopScope)
        .padding(Padding::from([5, 6]))
        .style(styles::ghost_button(p.clone()));

    let scope_badge = container(
        row![
            app.icons.render_svg("settings", p.accent_strong, 12.0),
            text("Settings")
                .size(12.0)
                .color(p.accent_strong)
                .font(Font {
                    weight: Weight::Medium,
                    ..Font::DEFAULT
                }),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([4, 8]))
    .style(styles::scope_pill(p.clone()));

    let tab_subtitle = match app.settings_tab {
        SettingsTab::General => "Hotkeys, startup, and window material",
        SettingsTab::Themes => "Presets, artwork backdrops, and custom studio",
        SettingsTab::FileSearch => "Indexed folders, ignore rules, and index status",
        SettingsTab::Clipboard => "History capacity and password-manager privacy",
        SettingsTab::Quicklinks => "Bang keywords and custom search templates",
    };

    let esc_hint = row![
        components::kbd_chip("Esc", p),
        text("Back").size(11.5).color(p.text_muted),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let bar = row![
        back_btn,
        scope_badge,
        text(tab_subtitle).size(12.0).color(p.text_secondary),
        Space::new().width(Length::Fill),
        esc_hint,
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(bar)
        .width(Length::Fill)
        .height(Length::Fixed(48.0))
        .padding(Padding::from([0, 14]))
        .align_y(Alignment::Center)
        .style(styles::header_bar(p.clone()))
        .into()
}

fn settings_sidebar(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;
    let mut nav = column![].spacing(4).padding(Padding::from([12, 10]));

    for &tab in SettingsTab::ALL {
        let active = app.settings_tab == tab;
        let icon_color = if active {
            p.accent_strong
        } else {
            p.text_secondary
        };
        let label_color = if active {
            p.accent_strong
        } else {
            p.text_secondary
        };

        let item = button(
            row![
                app.icons.render_svg(tab.icon_name(), icon_color, 14.0),
                text(tab.label())
                    .size(12.5)
                    .color(label_color)
                    .font(Font {
                        weight: if active {
                            Weight::Semibold
                        } else {
                            Weight::Medium
                        },
                        ..Font::DEFAULT
                    }),
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        )
        .on_press(Message::SetSettingsTab(tab))
        .width(Length::Fill)
        .padding(Padding::from([8, 10]))
        .style(styles::filter_pill_button(p.clone(), active));

        nav = nav.push(item);
    }

    container(nav)
        .width(Length::Fixed(158.0))
        .height(Length::Fill)
        .into()
}

fn section_title<'a>(
    title: &'a str,
    subtitle: &'a str,
    p: &ThemePalette,
) -> Element<'a, Message> {
    column![
        text(title)
            .size(13.0)
            .color(p.text_primary)
            .font(Font {
                weight: Weight::Semibold,
                ..Font::DEFAULT
            }),
        text(subtitle).size(11.5).color(p.text_muted),
    ]
    .spacing(2)
    .into()
}

fn with_updated_settings<F>(current: &AppSettings, mutate: F) -> Message
where
    F: FnOnce(&mut AppSettings),
{
    let mut next = current.clone();
    mutate(&mut next);
    Message::UpdateSettings(Box::new(next))
}

// ============================================================================
// TAB 1: GENERAL
// ============================================================================

fn general_tab(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;
    let s = &app.settings;

    let main_hotkey_row = hotkey_row(
        app,
        "Global Hotkey",
        "Show or hide Hydra from anywhere on Windows",
        &s.hotkey,
        HotkeySlot::Main,
        &["Alt+Space", "Ctrl+Space"],
    );

    let clip_hotkey_row = hotkey_row(
        app,
        "Clipboard Hotkey",
        "Jump straight into searchable Clipboard History",
        &s.clipboard_hotkey,
        HotkeySlot::Clipboard,
        &["Alt+Shift+V", "Ctrl+Shift+V"],
    );

    let hotkeys_card = container(
        column![main_hotkey_row, components::divider(p), clip_hotkey_row].spacing(12),
    )
    .width(Length::Fill)
    .padding(Padding::from([12, 14]))
    .style(styles::card_box(p.clone()));

    let startup_card = container(
        row![
            column![
                text("Launch at Windows Startup")
                    .size(12.5)
                    .color(p.text_primary)
                    .font(Font {
                        weight: Weight::Medium,
                        ..Font::DEFAULT
                    }),
                text("Start Hydra silently in the system tray when signing in")
                    .size(11.5)
                    .color(p.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            toggler(s.launch_at_startup)
                .on_toggle(|enabled| {
                    with_updated_settings(s, |cfg| cfg.launch_at_startup = enabled)
                })
                .size(18.0)
                .style(styles::accent_toggler(p.clone())),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([12, 14]))
    .style(styles::card_box(p.clone()));

    let active_meta = preset_meta(&s.theme_preset);
    let supports_light_mode =
        !active_meta.force_dark && !(s.theme_preset == "custom" && s.has_custom_bg_image());

    let mut backdrop_pills = row![].spacing(6);
    for &(id, label) in BACKDROP_MODES {
        let active = s.backdrop == id;
        backdrop_pills = backdrop_pills.push(
            button(text(label).size(11.5))
                .on_press(with_updated_settings(s, |cfg| {
                    cfg.backdrop = id.to_string();
                }))
                .padding(Padding::from([5, 10]))
                .style(styles::filter_pill_button(p.clone(), active)),
        );
    }

    let mut color_mode_pills = row![].spacing(6);
    for &(id, label) in COLOR_MODES {
        let active = s.theme == id;
        let mut btn = button(text(label).size(11.5))
            .padding(Padding::from([5, 10]))
            .style(styles::filter_pill_button(p.clone(), active));
        if supports_light_mode {
            btn = btn.on_press(with_updated_settings(s, |cfg| {
                cfg.theme = id.to_string();
            }));
        }
        color_mode_pills = color_mode_pills.push(btn);
    }

    let mut appearance_col = column![
        row![
            column![
                text("Window Material")
                    .size(12.5)
                    .color(p.text_primary)
                    .font(Font {
                        weight: Weight::Medium,
                        ..Font::DEFAULT
                    }),
                text("Windows 11 DWM backdrop translucency")
                    .size(11.5)
                    .color(p.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            backdrop_pills,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
        components::divider(p),
        row![
            column![
                text("Color Mode")
                    .size(12.5)
                    .color(p.text_primary)
                    .font(Font {
                        weight: Weight::Medium,
                        ..Font::DEFAULT
                    }),
                text(if supports_light_mode {
                    "Follow Windows theme or lock Dark / Light"
                } else {
                    "Current theme uses dark glass for optimal contrast"
                })
                .size(11.5)
                .color(p.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            color_mode_pills,
        ]
        .spacing(10)
        .align_y(Alignment::Center),
    ]
    .spacing(12);

    if !supports_light_mode {
        appearance_col = appearance_col.push(
            text(format!(
                "Active preset \"{}\" uses curated dark glass. Switch to Obsidian or image-free Custom Studio for Light mode.",
                active_meta.name
            ))
            .size(11.0)
            .color(p.text_muted),
        );
    }

    let appearance_card = container(appearance_col)
        .width(Length::Fill)
        .padding(Padding::from([12, 14]))
        .style(styles::card_box(p.clone()));

    column![
        section_title("Shortcuts", "Global keyboard activation", p),
        hotkeys_card,
        section_title("System & Appearance", "Startup behavior and shell glass", p),
        startup_card,
        appearance_card,
    ]
    .spacing(12)
    .width(Length::Fill)
    .into()
}

fn hotkey_row<'a>(
    app: &'a HydraApp,
    title: &'a str,
    subtitle: &'a str,
    current: &'a str,
    slot: HotkeySlot,
    presets: &'static [&'static str],
) -> Element<'a, Message> {
    let p = &app.palette;
    let s = &app.settings;
    let is_recording = app.recording_hotkey == Some(slot);

    let header = row![
        column![
            text(title)
                .size(12.5)
                .color(p.text_primary)
                .font(Font {
                    weight: Weight::Medium,
                    ..Font::DEFAULT
                }),
            text(subtitle).size(11.5).color(p.text_muted),
        ]
        .spacing(2)
        .width(Length::Fill),
        if is_recording {
            row![
                container(
                    text("Press keys… (Esc to cancel)")
                        .size(11.5)
                        .color(p.accent_strong)
                        .font(Font {
                            weight: Weight::Medium,
                            ..Font::DEFAULT
                        }),
                )
                .padding(Padding::from([5, 9]))
                .style(styles::scope_pill(p.clone())),
                button(text("Cancel").size(11.5))
                    .on_press(Message::CancelRecordHotkey)
                    .padding(Padding::from([5, 8]))
                    .style(styles::ghost_button(p.clone())),
            ]
            .spacing(6)
            .align_y(Alignment::Center)
        } else {
            row![
                components::shortcut_chips(current, p),
                button(text("Record Shortcut").size(11.5))
                    .on_press(Message::StartRecordHotkey(slot))
                    .padding(Padding::from([5, 10]))
                    .style(styles::primary_button(p.clone())),
            ]
            .spacing(8)
            .align_y(Alignment::Center)
        },
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    if !is_recording {
        return header.into();
    }

    let mut preset_row = row![text("Quick presets:").size(11.0).color(p.text_muted)]
        .spacing(6)
        .align_y(Alignment::Center);

    for &preset_key in presets {
        let active = current.eq_ignore_ascii_case(preset_key);
        preset_row = preset_row.push(
            button(text(preset_key).size(11.0))
                .on_press(with_updated_settings(s, |cfg| match slot {
                    HotkeySlot::Main => cfg.hotkey = preset_key.to_string(),
                    HotkeySlot::Clipboard => cfg.clipboard_hotkey = preset_key.to_string(),
                }))
                .padding(Padding::from([3, 8]))
                .style(styles::filter_pill_button(p.clone(), active)),
        );
    }

    column![header, preset_row].spacing(8).into()
}

// ============================================================================
// TAB 2: THEMES & CUSTOM STUDIO
// ============================================================================

fn themes_tab(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;
    let s = &app.settings;

    // 3-column Theme Preset Gallery
    let mut gallery = column![].spacing(8).width(Length::Fill);
    for chunk in THEME_PRESETS.chunks(3) {
        let mut r = row![].spacing(8).width(Length::Fill);
        for preset in chunk {
            r = r.push(theme_preset_card(app, preset));
        }
        gallery = gallery.push(r);
    }

    // Ambient Effects + quick Backdrop bar
    let mut backdrop_pills = row![].spacing(5);
    for &(id, label) in BACKDROP_MODES {
        let active = s.backdrop == id;
        backdrop_pills = backdrop_pills.push(
            button(text(label).size(11.0))
                .on_press(with_updated_settings(s, |cfg| {
                    cfg.backdrop = id.to_string();
                }))
                .padding(Padding::from([4, 8]))
                .style(styles::filter_pill_button(p.clone(), active)),
        );
    }

    let controls_card = container(
        column![
            row![
                column![
                    text("Subtle Ambient Particles")
                        .size(12.5)
                        .color(p.text_primary)
                        .font(Font {
                            weight: Weight::Medium,
                            ..Font::DEFAULT
                        }),
                    text("Lightweight snow, sakura, or gold-dust canvas (0% CPU when hidden)")
                        .size(11.0)
                        .color(p.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                toggler(s.theme_effects)
                    .on_toggle(|enabled| {
                        with_updated_settings(s, |cfg| cfg.theme_effects = enabled)
                    })
                    .size(18.0)
                    .style(styles::accent_toggler(p.clone())),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
            components::divider(p),
            row![
                text("Window Backdrop")
                    .size(12.0)
                    .color(p.text_secondary)
                    .width(Length::Fill),
                backdrop_pills,
            ]
            .spacing(8)
            .align_y(Alignment::Center),
        ]
        .spacing(10),
    )
    .width(Length::Fill)
    .padding(Padding::from([11, 14]))
    .style(styles::card_box(p.clone()));

    let mut page = column![
        section_title(
            "Theme Presets",
            "Curated muted glass palettes and bundled illustrations",
            p,
        ),
        gallery,
        controls_card,
    ]
    .spacing(12)
    .width(Length::Fill);

    if s.theme_preset == "custom" {
        page = page.push(custom_studio_section(app));
    } else {
        let cta = container(
            row![
                app.icons.render_svg("palette", p.accent_strong, 15.0),
                column![
                    text("Custom Theme Studio")
                        .size(12.5)
                        .color(p.text_primary)
                        .font(Font {
                            weight: Weight::Medium,
                            ..Font::DEFAULT
                        }),
                    text("Use your own local wallpaper, GIF, accent color, and particles")
                        .size(11.0)
                        .color(p.text_muted),
                ]
                .spacing(1)
                .width(Length::Fill),
                button(text("Open Custom Studio").size(11.5))
                    .on_press(with_updated_settings(s, |cfg| {
                        cfg.theme_preset = "custom".to_string();
                    }))
                    .padding(Padding::from([6, 10]))
                    .style(styles::primary_button(p.clone())),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .padding(Padding::from([10, 14]))
        .style(styles::card_box(p.clone()));

        page = page.push(cta);
    }

    page.into()
}

fn preset_preview_bg_color(preset_id: &str) -> Color {
    match preset_id {
        "anime-waifu" => Color::from_rgb8(18, 21, 30),
        "christmas" => Color::from_rgb8(14, 21, 21),
        "tet" => Color::from_rgb8(26, 15, 16),
        "sakura" => Color::from_rgb8(22, 19, 29),
        "cyberpunk" => Color::from_rgb8(16, 20, 31),
        "aurora" => Color::from_rgb8(16, 24, 32),
        "forest" => Color::from_rgb8(19, 26, 22),
        "custom" => Color::from_rgb8(23, 24, 32),
        _ => Color::from_rgb8(22, 24, 32),
    }
}

fn theme_preset_card<'a>(app: &'a HydraApp, preset: &'static PresetMeta) -> Element<'a, Message> {
    let p = &app.palette;
    let s = &app.settings;
    let active = s.theme_preset == preset.id;
    let accent_hex = if preset.id == "custom" {
        s.custom_accent.as_str()
    } else {
        preset.accent_hex
    };
    let accent = ThemePalette::parse_hex_color(accent_hex).unwrap_or(p.accent);
    let base_bg = preset_preview_bg_color(preset.id);

    // Miniature launcher skeleton bar inside every preview banner
    let skeleton = container(
        column![
            row![
                container(Space::new().width(Length::Fixed(6.0)).height(Length::Fixed(6.0)))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(accent)),
                        border: Border {
                            radius: Radius::from(999.0),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    }),
                container(Space::new().width(Length::Fixed(46.0)).height(Length::Fixed(4.0)))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.34))),
                        border: Border {
                            radius: Radius::from(2.0),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    }),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
            container(Space::new().width(Length::Fixed(62.0)).height(Length::Fixed(6.0)))
                .style(move |_| container::Style {
                    background: Some(Background::Color(with_alpha(accent, 0.32))),
                    border: Border {
                        radius: Radius::from(3.0),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }),
            container(Space::new().width(Length::Fixed(38.0)).height(Length::Fixed(4.0)))
                .style(move |_| container::Style {
                    background: Some(Background::Color(Color::from_rgba(1.0, 1.0, 1.0, 0.16))),
                    border: Border {
                        radius: Radius::from(2.0),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }),
        ]
        .spacing(5),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .padding(Padding::from([9, 10]))
    .align_y(Alignment::Center);

    let banner: Element<'a, Message> = if let Some(handle) = preset
        .has_artwork
        .then(|| preset_artwork_handle(preset.id))
        .flatten()
    {
        let art = image(handle)
            .width(Length::Fill)
            .height(Length::Fixed(52.0))
            .content_fit(ContentFit::Cover);

        let scrim = container(Space::new().width(Length::Fill).height(Length::Fill)).style(
            move |_| {
                let grad = gradient::Linear::new(std::f32::consts::FRAC_PI_2)
                    .add_stop(0.0, with_alpha(base_bg, 0.86))
                    .add_stop(0.55, with_alpha(base_bg, 0.42))
                    .add_stop(1.0, with_alpha(base_bg, 0.08));
                container::Style {
                    background: Some(Background::Gradient(iced::Gradient::Linear(grad))),
                    border: Border {
                        radius: Radius::from(6.0),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }
            },
        );

        container(stack![art, scrim, skeleton])
            .width(Length::Fill)
            .height(Length::Fixed(52.0))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(base_bg)),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                    width: 1.0,
                    radius: Radius::from(6.0),
                },
                ..container::Style::default()
            })
            .into()
    } else {
        let wash = container(Space::new().width(Length::Fill).height(Length::Fill)).style(
            move |_| {
                let grad = gradient::Linear::new(2.2)
                    .add_stop(0.0, with_alpha(accent, 0.24))
                    .add_stop(0.6, with_alpha(base_bg, 0.92))
                    .add_stop(1.0, base_bg);
                container::Style {
                    background: Some(Background::Gradient(iced::Gradient::Linear(grad))),
                    border: Border {
                        radius: Radius::from(6.0),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }
            },
        );

        container(stack![wash, skeleton])
            .width(Length::Fill)
            .height(Length::Fixed(52.0))
            .clip(true)
            .style(move |_| container::Style {
                background: Some(Background::Color(base_bg)),
                border: Border {
                    color: Color::from_rgba(1.0, 1.0, 1.0, 0.08),
                    width: 1.0,
                    radius: Radius::from(6.0),
                },
                ..container::Style::default()
            })
            .into()
    };

    let mut title_row = row![
        text(preset.name)
            .size(12.0)
            .color(p.text_primary)
            .font(Font {
                weight: Weight::Semibold,
                ..Font::DEFAULT
            })
            .width(Length::Fill)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(4)
    .align_y(Alignment::Center);

    if active {
        title_row = title_row.push(app.icons.render_svg("check", p.accent_strong, 12.5));
    }

    let card_content = column![
        banner,
        column![
            title_row,
            text(preset.subtitle)
                .size(10.5)
                .color(p.text_muted)
                .wrapping(text::Wrapping::None),
        ]
        .spacing(1)
        .padding(Padding::from([2, 2])),
    ]
    .spacing(6)
    .width(Length::Fill);

    button(card_content)
        .on_press(with_updated_settings(s, |cfg| {
            cfg.theme_preset = preset.id.to_string();
        }))
        .width(Length::FillPortion(1))
        .padding(Padding::from([6, 6]))
        .style(styles::theme_card_button(p.clone(), active))
        .into()
}

fn custom_studio_section(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;
    let s = &app.settings;

    // 1. Wallpaper / Waifu Image Picker + Thumbnail
    let thumb: Element<'_, Message> = if let Some(handle) = s
        .custom_bg_image
        .as_deref()
        .and_then(|path| app.icons.get_image_handle(path))
    {
        container(
            image(handle)
                .width(Length::Fixed(84.0))
                .height(Length::Fixed(52.0))
                .content_fit(ContentFit::Cover),
        )
        .width(Length::Fixed(84.0))
        .height(Length::Fixed(52.0))
        .clip(true)
        .style(styles::card_box(p.clone()))
        .into()
    } else {
        container(app.icons.render_svg("image", p.text_muted, 18.0))
            .width(Length::Fixed(84.0))
            .height(Length::Fixed(52.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(styles::icon_well(p.clone()))
            .into()
    };

    let wallpaper_label = s
        .custom_bg_image
        .as_deref()
        .and_then(|raw| std::path::Path::new(raw).file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("No custom wallpaper selected");

    let mut wallpaper_btns = row![
        button(text("Choose Image / GIF...").size(11.5))
            .on_press(Message::PickWallpaper)
            .padding(Padding::from([5, 10]))
            .style(styles::primary_button(p.clone())),
    ]
    .spacing(6);

    if s.has_custom_bg_image() {
        wallpaper_btns = wallpaper_btns.push(
            button(text("Remove").size(11.5))
                .on_press(Message::ClearWallpaper)
                .padding(Padding::from([5, 10]))
                .style(styles::danger_button(p.clone())),
        );
    }

    let wallpaper_row = row![
        thumb,
        column![
            text("Wallpaper / Waifu Image")
                .size(12.5)
                .color(p.text_primary)
                .font(Font {
                    weight: Weight::Medium,
                    ..Font::DEFAULT
                }),
            text(components::truncate_str(wallpaper_label, 42))
                .size(11.0)
                .color(p.text_muted),
            wallpaper_btns,
        ]
        .spacing(5)
        .width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Center);

    // 2. Accent Swatches + Hex Input
    let mut swatches_row = row![].spacing(7).align_y(Alignment::Center);
    for &(_name, hex) in ACCENT_SWATCHES {
        let swatch_color = ThemePalette::parse_hex_color(hex).unwrap_or(p.accent);
        let selected = s.custom_accent.eq_ignore_ascii_case(hex);
        let ring_color = if selected {
            Color::WHITE
        } else {
            p.border_popover
        };
        let border_w = if selected { 2.0 } else { 1.0 };

        let dot = button(Space::new().width(Length::Fixed(18.0)).height(Length::Fixed(18.0)))
            .on_press(with_updated_settings(s, |cfg| {
                cfg.custom_accent = hex.to_string();
            }))
            .width(Length::Fixed(22.0))
            .height(Length::Fixed(22.0))
            .padding(0)
            .style(move |_, _| button::Style {
                background: Some(Background::Color(swatch_color)),
                text_color: Color::WHITE,
                border: Border {
                    color: ring_color,
                    width: border_w,
                    radius: Radius::from(999.0),
                },
                shadow: iced::Shadow::default(),
                snap: true,
            });
        swatches_row = swatches_row.push(dot);
    }

    let live_accent_color = ThemePalette::parse_hex_color(&app.custom_accent_input)
        .or_else(|| ThemePalette::parse_hex_color(&s.custom_accent))
        .unwrap_or(p.accent);
    let accent_border = p.border_popover;

    let live_dot = container(Space::new().width(Length::Fixed(16.0)).height(Length::Fixed(16.0)))
        .width(Length::Fixed(16.0))
        .height(Length::Fixed(16.0))
        .style(move |_| container::Style {
            background: Some(Background::Color(live_accent_color)),
            border: Border {
                color: accent_border,
                width: 1.0,
                radius: Radius::from(999.0),
            },
            ..container::Style::default()
        });

    let hex_input = text_input("#d88aa4", &app.custom_accent_input)
        .on_input(Message::CustomAccentInputChanged)
        .size(12.0)
        .font(Font::MONOSPACE)
        .width(Length::Fixed(92.0))
        .padding(Padding::from([5, 8]))
        .style(styles::field_input(p.clone()));

    let accent_section = column![
        text("Accent Color")
            .size(12.5)
            .color(p.text_primary)
            .font(Font {
                weight: Weight::Medium,
                ..Font::DEFAULT
            }),
        row![
            swatches_row,
            Space::new().width(Length::Fill),
            live_dot,
            hex_input,
        ]
        .spacing(8)
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    // 3. Background Opacity Slider
    let opacity_pct = (s.custom_bg_opacity * 100.0).round() as u32;
    let s_for_slider = s.clone();
    let opacity_row = column![
        row![
            text("Background Opacity")
                .size(12.0)
                .color(p.text_secondary)
                .width(Length::Fill),
            text(format!("{opacity_pct}%"))
                .size(11.5)
                .font(Font::MONOSPACE)
                .color(p.text_primary),
        ]
        .align_y(Alignment::Center),
        slider(0.0..=1.0, s.custom_bg_opacity, move |val| {
            let mut next = s_for_slider.clone();
            next.custom_bg_opacity = (val * 100.0).round() / 100.0;
            Message::UpdateSettings(Box::new(next))
        })
        .step(0.02_f32)
        .width(Length::Fill)
        .style(styles::accent_slider(p.clone())),
    ]
    .spacing(6);

    // 4. Image Framing Pills
    let mut pos_pills = row![].spacing(6);
    for &(id, label) in BG_POSITIONS {
        let active = s.custom_bg_position == id;
        pos_pills = pos_pills.push(
            button(text(label).size(11.5))
                .on_press(with_updated_settings(s, |cfg| {
                    cfg.custom_bg_position = id.to_string();
                }))
                .padding(Padding::from([4, 10]))
                .style(styles::filter_pill_button(p.clone(), active)),
        );
    }

    let framing_row = row![
        text("Image Framing")
            .size(12.0)
            .color(p.text_secondary)
            .width(Length::Fill),
        pos_pills,
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    // 5. Particle Overlay Pills
    let mut effect_row_1 = row![].spacing(6);
    let mut effect_row_2 = row![].spacing(6);
    for (idx, &(id, label, _kind)) in EFFECT_OPTIONS.iter().enumerate() {
        let active = s.custom_effect == id;
        let pill = button(text(label).size(11.0))
            .on_press(with_updated_settings(s, |cfg| {
                cfg.custom_effect = id.to_string();
                if id != "none" {
                    cfg.theme_effects = true;
                }
            }))
            .padding(Padding::from([4, 9]))
            .style(styles::filter_pill_button(p.clone(), active));
        if idx < 3 {
            effect_row_1 = effect_row_1.push(pill);
        } else {
            effect_row_2 = effect_row_2.push(pill);
        }
    }

    let effects_section = column![
        text("Particle Overlay")
            .size(12.0)
            .color(p.text_secondary),
        effect_row_1,
        effect_row_2,
    ]
    .spacing(6);

    let studio_card = container(
        column![
            wallpaper_row,
            components::divider(p),
            accent_section,
            components::divider(p),
            opacity_row,
            framing_row,
            components::divider(p),
            effects_section,
        ]
        .spacing(11),
    )
    .width(Length::Fill)
    .padding(Padding::from([12, 14]))
    .style(styles::card_box(p.clone()));

    column![
        section_title(
            "Custom Theme Studio",
            "Fine-tune local wallpaper, accent hue, framing, and ambient overlay",
            p,
        ),
        studio_card,
    ]
    .spacing(8)
    .width(Length::Fill)
    .into()
}

// ============================================================================
// TAB 3: FILE SEARCH
// ============================================================================

fn file_search_tab(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;
    let s = &app.settings;
    let stats = &app.index_stats;

    let last_indexed = stats
        .last_indexed_at
        .and_then(|ts| Local.timestamp_opt(ts, 0).single())
        .map(|dt| dt.format("%H:%M:%S · %b %d").to_string())
        .unwrap_or_else(|| "Not yet indexed".to_string());

    let stats_card = container(
        row![
            column![
                row![
                    stat_pill("Apps", &stats.app_count.to_string(), p),
                    stat_pill("Files", &stats.file_count.to_string(), p),
                ]
                .spacing(8),
                text(if stats.is_indexing {
                    "Status: Indexing in background...".to_string()
                } else {
                    format!("Last indexed: {last_indexed}")
                })
                .size(11.0)
                .color(p.text_muted),
            ]
            .spacing(8)
            .width(Length::Fill),
            button(
                row![
                    app.icons.render_svg("refresh-cw", p.accent_strong, 12.5),
                    text("Reindex Now").size(11.5),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::TriggerReindex("all".to_string()))
            .padding(Padding::from([6, 11]))
            .style(styles::primary_button(p.clone())),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([12, 14]))
    .style(styles::card_box(p.clone()));

    // Indexed folders list
    let mut folders_col = column![
        row![
            text("Indexed Folders")
                .size(12.5)
                .color(p.text_primary)
                .font(Font {
                    weight: Weight::Medium,
                    ..Font::DEFAULT
                })
                .width(Length::Fill),
            button(
                row![
                    app.icons.render_svg("plus", p.accent_strong, 12.0),
                    text("Add Folder...").size(11.5),
                ]
                .spacing(5)
                .align_y(Alignment::Center),
            )
            .on_press(Message::PickFolder)
            .padding(Padding::from([5, 10]))
            .style(styles::primary_button(p.clone())),
        ]
        .align_y(Alignment::Center),
    ]
    .spacing(8);

    if s.indexed_folders.is_empty() {
        folders_col = folders_col.push(
            text("No folders configured. Click \"Add Folder...\" to start indexing.")
                .size(11.5)
                .color(p.text_muted),
        );
    } else {
        for (idx, folder) in s.indexed_folders.iter().enumerate() {
            let folder_row = container(
                row![
                    app.icons.render_svg("folder", p.accent, 14.0),
                    text(components::truncate_str(folder, 54))
                        .size(12.0)
                        .color(p.text_primary)
                        .font(Font::MONOSPACE)
                        .width(Length::Fill)
                        .wrapping(text::Wrapping::None),
                    button(app.icons.render_svg("x", p.text_secondary, 12.5))
                        .on_press(Message::RemoveIndexedFolder(idx))
                        .padding(Padding::from([3, 5]))
                        .style(styles::ghost_button(p.clone())),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([6, 8]))
            .style(styles::tag_badge(p.clone()));

            folders_col = folders_col.push(folder_row);
        }
    }

    let folders_card = container(folders_col)
        .width(Length::Fill)
        .padding(Padding::from([12, 14]))
        .style(styles::card_box(p.clone()));

    // Ignore patterns input + removable tags
    let add_pattern_row = row![
        text_input("e.g. node_modules, *.tmp, target", &app.new_ignore_pattern)
            .on_input(Message::NewIgnorePatternChanged)
            .on_submit(Message::AddIgnorePattern)
            .size(12.0)
            .padding(Padding::from([6, 10]))
            .width(Length::Fill)
            .style(styles::field_input(p.clone())),
        button(text("Add").size(11.5))
            .on_press(Message::AddIgnorePattern)
            .padding(Padding::from([6, 12]))
            .style(styles::primary_button(p.clone())),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let pattern_tags = removable_tag_grid(&s.ignore_patterns, Message::RemoveIgnorePattern, app);

    let ignore_card = container(
        column![
            text("Ignore Patterns")
                .size(12.5)
                .color(p.text_primary)
                .font(Font {
                    weight: Weight::Medium,
                    ..Font::DEFAULT
                }),
            text("Skip matching directories or wildcard filenames (* and ?)")
                .size(11.0)
                .color(p.text_muted),
            add_pattern_row,
            pattern_tags,
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding(Padding::from([12, 14]))
    .style(styles::card_box(p.clone()));

    column![
        section_title("Index Status", "Live in-memory app & file indexer", p),
        stats_card,
        folders_card,
        ignore_card,
    ]
    .spacing(12)
    .width(Length::Fill)
    .into()
}

fn stat_pill<'a>(label: &'a str, value: &str, p: &ThemePalette) -> Element<'a, Message> {
    container(
        row![
            text(label).size(11.0).color(p.text_muted),
            text(value.to_string())
                .size(12.0)
                .font(Font::MONOSPACE)
                .color(p.text_primary),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([4, 9]))
    .style(styles::tag_badge(p.clone()))
    .into()
}

// ============================================================================
// TAB 4: CLIPBOARD
// ============================================================================

fn clipboard_tab(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;
    let s = &app.settings;

    let mut limit_pills = row![].spacing(6);
    for &limit in CLIPBOARD_LIMIT_PRESETS {
        let active = s.clipboard_max_items == limit;
        limit_pills = limit_pills.push(
            button(text(limit.to_string()).size(11.5))
                .on_press(with_updated_settings(s, |cfg| {
                    cfg.clipboard_max_items = limit;
                }))
                .padding(Padding::from([4, 9]))
                .style(styles::filter_pill_button(p.clone(), active)),
        );
    }

    let main_card = container(
        column![
            row![
                column![
                    text("Enable Clipboard History")
                        .size(12.5)
                        .color(p.text_primary)
                        .font(Font {
                            weight: Weight::Medium,
                            ..Font::DEFAULT
                        }),
                    text("Listen for text, images, and color codes with 0% idle CPU")
                        .size(11.0)
                        .color(p.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                toggler(s.clipboard_enabled)
                    .on_toggle(|enabled| {
                        with_updated_settings(s, |cfg| cfg.clipboard_enabled = enabled)
                    })
                    .size(18.0)
                    .style(styles::accent_toggler(p.clone())),
            ]
            .spacing(12)
            .align_y(Alignment::Center),
            components::divider(p),
            row![
                column![
                    text("History Limit")
                        .size(12.5)
                        .color(p.text_primary)
                        .font(Font {
                            weight: Weight::Medium,
                            ..Font::DEFAULT
                        }),
                    text("Pinned clips are always preserved")
                        .size(11.0)
                        .color(p.text_muted),
                ]
                .spacing(2)
                .width(Length::Fill),
                limit_pills,
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        ]
        .spacing(12),
    )
    .width(Length::Fill)
    .padding(Padding::from([12, 14]))
    .style(styles::card_box(p.clone()));

    let add_app_row = row![
        text_input("e.g. 1Password, Bitwarden, KeePassXC", &app.new_excluded_app)
            .on_input(Message::NewExcludedAppChanged)
            .on_submit(Message::AddExcludedApp)
            .size(12.0)
            .padding(Padding::from([6, 10]))
            .width(Length::Fill)
            .style(styles::field_input(p.clone())),
        button(text("Exclude").size(11.5))
            .on_press(Message::AddExcludedApp)
            .padding(Padding::from([6, 12]))
            .style(styles::primary_button(p.clone())),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let excluded_tags =
        removable_tag_grid(&s.clipboard_excluded_apps, Message::RemoveExcludedApp, app);

    let privacy_card = container(
        column![
            row![
                app.icons.render_svg("shield", p.accent, 14.0),
                text("Privacy — Excluded Apps")
                    .size(12.5)
                    .color(p.text_primary)
                    .font(Font {
                        weight: Weight::Medium,
                        ..Font::DEFAULT
                    }),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
            text("Copies from these executables are never recorded in SQLite")
                .size(11.0)
                .color(p.text_muted),
            add_app_row,
            excluded_tags,
        ]
        .spacing(8),
    )
    .width(Length::Fill)
    .padding(Padding::from([12, 14]))
    .style(styles::card_box(p.clone()));

    let danger_card = container(
        row![
            column![
                text("Danger Zone")
                    .size(12.5)
                    .color(p.danger)
                    .font(Font {
                        weight: Weight::Semibold,
                        ..Font::DEFAULT
                    }),
                text("Permanently remove all unpinned clipboard entries and image caches")
                    .size(11.0)
                    .color(p.text_muted),
            ]
            .spacing(2)
            .width(Length::Fill),
            button(
                row![
                    app.icons.render_svg("trash", p.danger, 12.5),
                    text("Clear Unpinned History").size(11.5),
                ]
                .spacing(6)
                .align_y(Alignment::Center),
            )
            .on_press(Message::RequestClearUnpinnedClipboard)
            .padding(Padding::from([6, 11]))
            .style(styles::danger_button(p.clone())),
        ]
        .spacing(12)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([12, 14]))
    .style(styles::card_box(p.clone()));

    column![
        section_title("Clipboard Manager", "Capture settings and privacy guards", p),
        main_card,
        privacy_card,
        danger_card,
    ]
    .spacing(12)
    .width(Length::Fill)
    .into()
}

// ============================================================================
// TAB 5: QUICKLINKS
// ============================================================================

fn quicklinks_tab(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;

    let header = row![
        section_title(
            "Quicklinks & Bangs",
            "Type a keyword followed by space in Root Search (e.g. gh tauri)",
            p,
        ),
        Space::new().width(Length::Fill),
        button(
            row![
                app.icons.render_svg("plus", p.accent_strong, 12.5),
                text("Add Quicklink").size(11.5),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .on_press(Message::OpenNewQuicklink)
        .padding(Padding::from([6, 10]))
        .style(styles::primary_button(p.clone())),
    ]
    .spacing(10)
    .align_y(Alignment::Center);

    let mut page = column![header].spacing(12).width(Length::Fill);

    if let Some(ref draft) = app.quicklink_editor {
        let is_editing = draft.id.is_some();
        let editor_card = container(
            column![
                text(if is_editing {
                    "Edit Quicklink"
                } else {
                    "New Quicklink"
                })
                .size(12.5)
                .color(p.text_primary)
                .font(Font {
                    weight: Weight::Semibold,
                    ..Font::DEFAULT
                }),
                row![
                    column![
                        text("Name").size(11.0).color(p.text_muted),
                        text_input("e.g. Rust Docs", &draft.name)
                            .on_input(Message::QuicklinkDraftName)
                            .size(12.0)
                            .padding(Padding::from([6, 9]))
                            .style(styles::field_input(p.clone())),
                    ]
                    .spacing(4)
                    .width(Length::FillPortion(6)),
                    column![
                        text("Keyword").size(11.0).color(p.text_muted),
                        text_input("e.g. docs", &draft.keyword)
                            .on_input(Message::QuicklinkDraftKeyword)
                            .size(12.0)
                            .font(Font::MONOSPACE)
                            .padding(Padding::from([6, 9]))
                            .style(styles::field_input(p.clone())),
                    ]
                    .spacing(4)
                    .width(Length::FillPortion(4)),
                ]
                .spacing(10),
                column![
                    text("URL Template (use {query} for search terms)")
                        .size(11.0)
                        .color(p.text_muted),
                    text_input(
                        "https://docs.rs/releases/search?query={query}",
                        &draft.url_template,
                    )
                    .on_input(Message::QuicklinkDraftUrl)
                    .on_submit(Message::SaveQuicklinkDraft)
                    .size(12.0)
                    .font(Font::MONOSPACE)
                    .padding(Padding::from([6, 9]))
                    .style(styles::field_input(p.clone())),
                ]
                .spacing(4),
                row![
                    Space::new().width(Length::Fill),
                    button(text("Cancel").size(11.5))
                        .on_press(Message::CloseQuicklinkEditor)
                        .padding(Padding::from([5, 11]))
                        .style(styles::ghost_button(p.clone())),
                    button(text("Save Quicklink").size(11.5))
                        .on_press(Message::SaveQuicklinkDraft)
                        .padding(Padding::from([5, 12]))
                        .style(styles::primary_button(p.clone())),
                ]
                .spacing(8)
                .align_y(Alignment::Center),
            ]
            .spacing(9),
        )
        .width(Length::Fill)
        .padding(Padding::from([12, 14]))
        .style(styles::card_box(p.clone()));

        page = page.push(editor_card);
    }

    let mut list_col = column![].spacing(6).width(Length::Fill);
    if app.quicklinks.is_empty() {
        list_col = list_col.push(
            container(
                text("No quicklinks configured yet.")
                    .size(12.0)
                    .color(p.text_muted),
            )
            .padding(16),
        );
    } else {
        for q in &app.quicklinks {
            let keyword_pill = container(
                text(q.keyword.clone())
                    .size(11.0)
                    .font(Font::MONOSPACE)
                    .color(p.accent_strong),
            )
            .padding(Padding::from([3, 7]))
            .style(styles::scope_pill(p.clone()));

            let info = column![
                text(q.name.clone())
                    .size(12.5)
                    .color(p.text_primary)
                    .font(Font {
                        weight: Weight::Medium,
                        ..Font::DEFAULT
                    }),
                text(components::truncate_str(&q.url_template, 54))
                    .size(11.0)
                    .font(Font::MONOSPACE)
                    .color(p.text_muted)
                    .wrapping(text::Wrapping::None),
            ]
            .spacing(1)
            .width(Length::Fill);

            let trailing: Element<'_, Message> = if q.built_in {
                container(text("Built-in").size(10.5).color(p.text_muted))
                    .padding(Padding::from([3, 7]))
                    .style(styles::tag_badge(p.clone()))
                    .into()
            } else {
                row![
                    button(text("Edit").size(11.0))
                        .on_press(Message::EditQuicklink(Box::new(q.clone())))
                        .padding(Padding::from([4, 8]))
                        .style(styles::ghost_button(p.clone())),
                    button(app.icons.render_svg("trash", p.danger, 12.5))
                        .on_press(Message::RequestDeleteQuicklink(q.id.clone(), q.name.clone()))
                        .padding(Padding::from([4, 6]))
                        .style(styles::ghost_button(p.clone())),
                ]
                .spacing(4)
                .align_y(Alignment::Center)
                .into()
            };

            let row_card = container(
                row![keyword_pill, info, trailing]
                    .spacing(10)
                    .align_y(Alignment::Center),
            )
            .width(Length::Fill)
            .padding(Padding::from([8, 10]))
            .style(styles::card_box(p.clone()));

            list_col = list_col.push(row_card);
        }
    }

    page = page.push(list_col);
    page.into()
}

// ============================================================================
// SHARED TAG CHIPS HELPER
// ============================================================================

fn removable_tag_grid<'a, F>(
    items: &'a [String],
    on_remove: F,
    app: &'a HydraApp,
) -> Element<'a, Message>
where
    F: Fn(usize) -> Message + Copy,
{
    let p = &app.palette;
    if items.is_empty() {
        return text("None configured").size(11.5).color(p.text_muted).into();
    }

    let mut rows_col = column![].spacing(6).width(Length::Fill);
    for (chunk_idx, chunk) in items.chunks(4).enumerate() {
        let mut r = row![].spacing(6);
        for (offset, label) in chunk.iter().enumerate() {
            let index = chunk_idx * 4 + offset;
            let pill = container(
                row![
                    text(components::truncate_str(label, 18))
                        .size(11.0)
                        .font(Font::MONOSPACE)
                        .color(p.text_secondary),
                    button(app.icons.render_svg("x", p.text_muted, 11.0))
                        .on_press(on_remove(index))
                        .padding(Padding::from([1, 2]))
                        .style(styles::ghost_button(p.clone())),
                ]
                .spacing(4)
                .align_y(Alignment::Center),
            )
            .padding(Padding::from([3, 7]))
            .style(styles::tag_badge(p.clone()));

            r = r.push(pill);
        }
        rows_col = rows_col.push(r);
    }
    rows_col.into()
}
