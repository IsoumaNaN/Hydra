use chrono::{DateTime, Local, Utc};
use hydra_core::core::types::{ClipboardEntry, SearchScope};
use iced::border::Radius;
use iced::font::{Font, Weight};
use iced::widget::{button, column, container, image, row, scrollable, text, Space};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Padding};

use crate::state::{results_scroll_id, ClipboardFilter, HydraApp, Message};
use crate::theme::{styles, ThemePalette};
use crate::views::components;

pub fn view<'a>(app: &'a HydraApp) -> Element<'a, Message> {
    let p = &app.palette;

    let mut filter_pills = row![].spacing(3).align_y(Alignment::Center);
    for &filter in ClipboardFilter::ALL {
        let active = app.clipboard_filter == filter;
        filter_pills = filter_pills.push(
            button(
                text(filter.label())
                    .size(11.0)
                    .font(Font {
                        weight: if active { Weight::Semibold } else { Weight::Medium },
                        ..Font::DEFAULT
                    }),
            )
            .on_press(Message::SetClipboardFilter(filter))
            .padding(Padding::from([4, 8]))
            .style(styles::filter_pill_button(p.clone(), active)),
        );
    }

    let clear_btn = button(app.icons.render_svg("trash", p.danger, 13.0))
        .on_press(Message::RequestClearUnpinnedClipboard)
        .padding(Padding::from([5, 6]))
        .style(styles::ghost_button(p.clone()));

    let right_slot = row![
        container(filter_pills)
            .padding(Padding::from([2, 3]))
            .style(styles::tag_badge(p.clone())),
        clear_btn,
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    let header = components::search_header(
        SearchScope::Clipboard,
        &app.query,
        true,
        Some(right_slot.into()),
        &app.icons,
        p,
    );

    let left_pane: Element<'a, Message> = if app.clipboard_items.is_empty() {
        let title = if !app.query.trim().is_empty() {
            format!("No clips match \"{}\"", app.query.trim())
        } else if app.clipboard_filter == ClipboardFilter::Pinned {
            "No pinned clips yet".to_string()
        } else {
            "Clipboard history is empty".to_string()
        };
        let hint = if app.clipboard_filter == ClipboardFilter::Pinned {
            "Press Ctrl+P on any clip to keep it pinned."
        } else {
            "Copy text, colors, or screenshots anywhere in Windows to capture them."
        };
        components::empty_state("clipboard", title, hint, &app.icons, p)
    } else {
        let mut list_col = column![].spacing(1);
        for (idx, entry) in app.clipboard_items.iter().enumerate() {
            list_col = list_col.push(clipboard_row(
                entry,
                idx,
                idx == app.clipboard_selected,
                app,
                p,
            ));
        }

        scrollable(container(list_col).padding(Padding::from([6, 0])))
            .id(results_scroll_id())
            .width(Length::Fill)
            .height(Length::Fill)
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(4)
                    .scroller_width(4)
                    .margin(2),
            ))
            .style(styles::thin_scrollable(p.clone()))
            .into()
    };

    let selected = app.selected_clipboard_entry();
    let right_pane = preview_pane(app, selected, p);

    let split = row![
        container(left_pane)
            .width(Length::FillPortion(48))
            .height(Length::Fill),
        components::vertical_divider(p),
        container(right_pane)
            .width(Length::FillPortion(52))
            .height(Length::Fill)
            .padding(Padding::from([10, 10])),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    column![header, components::divider(p), split]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn clipboard_row<'a>(
    entry: &'a ClipboardEntry,
    idx: usize,
    selected: bool,
    app: &'a HydraApp,
    p: &'a ThemePalette,
) -> Element<'a, Message> {
    let leading: Element<'a, Message> = match entry.content_type.as_str() {
        "color" => {
            let swatch = entry
                .text_content
                .as_deref()
                .and_then(parse_color_details)
                .map(|c| c.color)
                .unwrap_or(p.accent);
            let border_c = p.border_popover;
            container(Space::new().width(Length::Fixed(26.0)).height(Length::Fixed(26.0)))
                .width(Length::Fixed(26.0))
                .height(Length::Fixed(26.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(swatch)),
                    border: Border {
                        color: border_c,
                        width: 1.0,
                        radius: Radius::from(7.0),
                    },
                    ..container::Style::default()
                })
                .into()
        }
        "image" => {
            if let Some(handle) = entry
                .image_url
                .as_deref()
                .and_then(|u| app.icons.get_image_handle(u))
            {
                let border_c = p.border_subtle;
                container(
                    image(handle)
                        .width(Length::Fixed(26.0))
                        .height(Length::Fixed(26.0))
                        .content_fit(ContentFit::Cover),
                )
                .width(Length::Fixed(26.0))
                .height(Length::Fixed(26.0))
                .clip(true)
                .style(move |_| container::Style {
                    border: Border {
                        color: border_c,
                        width: 1.0,
                        radius: Radius::from(6.0),
                    },
                    ..container::Style::default()
                })
                .into()
            } else {
                container(app.icons.render_svg("image", p.accent, 14.0))
                    .width(Length::Fixed(26.0))
                    .height(Length::Fixed(26.0))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(styles::icon_well(p.clone()))
                    .into()
            }
        }
        _ => container(app.icons.render_svg(
            "file-text",
            if selected {
                p.accent
            } else {
                p.text_secondary
            },
            14.0,
        ))
        .width(Length::Fixed(26.0))
        .height(Length::Fixed(26.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(styles::icon_well(p.clone()))
        .into(),
    };

    let snippet = first_line_snippet(entry);
    let source = entry.source_app.as_deref().unwrap_or("Clipboard");
    let rel_time = format_relative_time(entry.created_at);

    let title_text = text(components::truncate_str(&snippet, 34))
        .size(12.5)
        .color(p.text_primary)
        .font(if entry.content_type == "color" {
            Font::MONOSPACE
        } else {
            Font {
                weight: Weight::Medium,
                ..Font::DEFAULT
            }
        })
        .wrapping(text::Wrapping::None);

    let meta_text = text(format!("{} · {}", components::truncate_str(source, 20), rel_time))
        .size(10.5)
        .color(p.text_muted)
        .wrapping(text::Wrapping::None);

    let mut content = row![
        leading,
        container(column![title_text, meta_text].spacing(2))
            .width(Length::Fill)
            .clip(true),
    ]
    .spacing(9)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    if entry.pinned {
        content = content.push(app.icons.render_svg("pin", p.accent, 11.5));
    }

    let on_press = if selected {
        Message::RunClipboardAction(entry.id, "paste".to_string())
    } else {
        Message::SelectClipboard(idx)
    };

    container(
        button(content)
            .on_press(on_press)
            .width(Length::Fill)
            .height(Length::Fixed(44.0))
            .padding(Padding::from([5, 9]))
            .style(styles::row_button(p.clone(), selected)),
    )
    .padding(Padding::from([0, 8]))
    .into()
}

fn preview_pane<'a>(
    app: &'a HydraApp,
    selected: Option<&'a ClipboardEntry>,
    p: &'a ThemePalette,
) -> Element<'a, Message> {
    let Some(entry) = selected else {
        return container(components::empty_state(
            "clipboard",
            "No clip selected",
            "Select a clipboard entry to preview or press Enter to paste.",
            &app.icons,
            p,
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(styles::preview_pane(p.clone()))
        .into();
    };

    let paste_btn = button(
        row![
            text("Paste")
                .size(11.0)
                .color(p.accent_strong)
                .font(Font {
                    weight: Weight::Semibold,
                    ..Font::DEFAULT
                }),
            components::kbd_chip("↵", p),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press(Message::RunClipboardAction(entry.id, "paste".to_string()))
    .padding(Padding::from([3, 8]))
    .style(styles::primary_button(p.clone()));

    let copy_btn = button(
        row![
            app.icons.render_svg("copy", p.text_secondary, 11.5),
            text("Copy").size(11.0).color(p.text_secondary),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .on_press(Message::RunClipboardAction(entry.id, "copy".to_string()))
    .padding(Padding::from([4, 7]))
    .style(styles::ghost_button(p.clone()));

    let pin_color = if entry.pinned {
        p.accent_strong
    } else {
        p.text_secondary
    };
    let pin_btn = button(
        row![
            app.icons.render_svg("pin", pin_color, 11.5),
            text(if entry.pinned { "Unpin" } else { "Pin" })
                .size(11.0)
                .color(pin_color),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .on_press(Message::RunClipboardAction(entry.id, "pin".to_string()))
    .padding(Padding::from([4, 7]))
    .style(styles::ghost_button(p.clone()));

    let delete_btn = button(app.icons.render_svg("trash", p.danger, 12.0))
        .on_press(Message::RunClipboardAction(entry.id, "delete".to_string()))
        .padding(Padding::from([4, 6]))
        .style(styles::ghost_button(p.clone()));

    let toolbar = container(
        row![
            paste_btn,
            copy_btn,
            pin_btn,
            Space::new().width(Length::Fill),
            delete_btn,
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([7, 10]));

    let content_body = render_entry_body(app, entry, p);
    let metadata = render_entry_metadata(entry, p);

    container(
        column![
            toolbar,
            components::divider(p),
            container(content_body)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding::from([9, 10])),
            components::divider(p),
            metadata,
        ]
        .width(Length::Fill)
        .height(Length::Fill),
    )
    .width(Length::Fill)
    .height(Length::Fill)
    .style(styles::preview_pane(p.clone()))
    .into()
}

fn render_entry_body<'a>(
    app: &'a HydraApp,
    entry: &'a ClipboardEntry,
    p: &'a ThemePalette,
) -> Element<'a, Message> {
    match entry.content_type.as_str() {
        "color" => {
            let raw = entry.text_content.as_deref().unwrap_or("");
            let details = parse_color_details(raw);
            let swatch_color = details.as_ref().map(|d| d.color).unwrap_or(p.accent);
            let fg_color = if details.as_ref().is_some_and(|d| d.is_light) {
                Color::from_rgb8(17, 24, 39)
            } else {
                Color::from_rgb8(248, 250, 252)
            };
            let hex_title = details
                .as_ref()
                .map(|d| d.hex.clone())
                .unwrap_or_else(|| raw.to_string());
            let border_c = p.border_popover;

            let showcase = container(
                column![
                    text(hex_title)
                        .size(20.0)
                        .color(fg_color)
                        .font(Font {
                            weight: Weight::Semibold,
                            ..Font::MONOSPACE
                        }),
                    text(raw)
                        .size(11.5)
                        .color(Color {
                            a: 0.82,
                            ..fg_color
                        })
                        .font(Font::MONOSPACE),
                ]
                .spacing(4)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(move |_| container::Style {
                background: Some(Background::Color(swatch_color)),
                border: Border {
                    color: border_c,
                    width: 1.0,
                    radius: Radius::from(10.0),
                },
                ..container::Style::default()
            });

            let mut col = column![showcase].spacing(8).height(Length::Fill);

            if let Some(d) = details {
                let info_box = container(
                    row![
                        column![
                            text("RGB").size(9.5).color(p.text_muted),
                            text(d.rgb)
                                .size(11.0)
                                .color(p.text_primary)
                                .font(Font::MONOSPACE),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                        column![
                            text("HSL").size(9.5).color(p.text_muted),
                            text(d.hsl)
                                .size(11.0)
                                .color(p.text_primary)
                                .font(Font::MONOSPACE),
                        ]
                        .spacing(2)
                        .width(Length::Fill),
                    ]
                    .spacing(10),
                )
                .width(Length::Fill)
                .padding(Padding::from([8, 10]))
                .style(styles::card_box(p.clone()));
                col = col.push(info_box);
            }

            col.into()
        }
        "image" => {
            let handle = entry
                .image_url
                .as_deref()
                .and_then(|u| app.icons.get_image_handle(u));

            let inner: Element<'a, Message> = if let Some(h) = handle {
                image(h)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Contain)
                    .into()
            } else {
                column![
                    app.icons.render_svg("image", p.text_muted, 24.0),
                    text("Image preview unavailable")
                        .size(11.5)
                        .color(p.text_muted),
                ]
                .spacing(6)
                .align_x(Alignment::Center)
                .into()
            };

            let bg = p.icon_well;
            let border_c = p.border_subtle;
            container(inner)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(8)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(bg)),
                    border: Border {
                        color: border_c,
                        width: 1.0,
                        radius: Radius::from(8.0),
                    },
                    ..container::Style::default()
                })
                .into()
        }
        _ => {
            let content = entry.text_content.as_deref().unwrap_or("");
            let char_count = entry.char_count.unwrap_or_else(|| content.chars().count());
            let line_count = content.lines().count().max(1);
            let is_multiline = content.contains('\n');

            let metrics_pill = container(
                text(format!(
                    "{char_count} chars · {line_count} {}",
                    if line_count == 1 { "line" } else { "lines" }
                ))
                .size(10.0)
                .color(p.text_muted),
            )
            .padding(Padding::from([2, 7]))
            .style(styles::tag_badge(p.clone()));

            let text_body = if content.is_empty() {
                text("(Empty text entry)").size(12.0).color(p.text_muted)
            } else {
                text(content)
                    .size(if is_multiline { 11.5 } else { 12.5 })
                    .color(p.text_primary)
                    .font(if is_multiline {
                        Font::MONOSPACE
                    } else {
                        Font::DEFAULT
                    })
            };

            let scroll_box = container(
                scrollable(container(text_body).padding(Padding::from([8, 10])))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .direction(scrollable::Direction::Vertical(
                        scrollable::Scrollbar::new()
                            .width(4)
                            .scroller_width(4)
                            .margin(2),
                    ))
                    .style(styles::thin_scrollable(p.clone())),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .style(styles::card_box(p.clone()));

            column![
                row![Space::new().width(Length::Fill), metrics_pill].align_y(Alignment::Center),
                scroll_box,
            ]
            .spacing(6)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        }
    }
}

fn render_entry_metadata<'a>(
    entry: &'a ClipboardEntry,
    p: &'a ThemePalette,
) -> Element<'a, Message> {
    let source = entry
        .source_app
        .as_deref()
        .filter(|s| !s.is_empty())
        .unwrap_or("Unknown application");
    let copied = format!(
        "{} · {}",
        format_relative_time(entry.created_at),
        format_absolute_time(entry.created_at)
    );
    let kind_label = format!(
        "{}{}",
        capitalize_first(&entry.content_type),
        if entry.pinned { " · Pinned" } else { "" }
    );

    container(
        column![
            meta_row("Source", components::truncate_str(source, 34), p),
            meta_row("Copied", copied, p),
            meta_row("Type", kind_label, p),
        ]
        .spacing(4),
    )
    .width(Length::Fill)
    .padding(Padding::from([8, 10]))
    .into()
}

fn meta_row<'a>(
    label: &'static str,
    value: String,
    p: &'a ThemePalette,
) -> Element<'a, Message> {
    row![
        text(label)
            .size(11.0)
            .color(p.text_muted)
            .width(Length::Fixed(54.0)),
        text(value)
            .size(11.0)
            .color(p.text_secondary)
            .wrapping(text::Wrapping::None)
            .width(Length::Fill),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn first_line_snippet(entry: &ClipboardEntry) -> String {
    if entry.content_type == "image" {
        return "Image clip".to_string();
    }
    let Some(raw) = entry.text_content.as_deref() else {
        return "(Empty)".to_string();
    };
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return "(Whitespace)".to_string();
    }
    trimmed
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or(trimmed)
        .to_string()
}

fn capitalize_first(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
        None => String::new(),
    }
}

fn format_relative_time(ts: i64) -> String {
    let ts_secs = if ts > 1_000_000_000_000 { ts / 1000 } else { ts };
    let now_secs = Utc::now().timestamp();
    let diff = (now_secs - ts_secs).max(0);
    if diff < 10 {
        "just now".to_string()
    } else if diff < 60 {
        format!("{diff}s ago")
    } else if diff < 3600 {
        format!("{}m ago", diff / 60)
    } else if diff < 86_400 {
        format!("{}h ago", diff / 3600)
    } else if diff < 86_400 * 30 {
        format!("{}d ago", diff / 86_400)
    } else {
        format_absolute_time(ts)
    }
}

fn format_absolute_time(ts: i64) -> String {
    let dt = if ts > 1_000_000_000_000 {
        DateTime::<Utc>::from_timestamp_millis(ts)
    } else {
        DateTime::<Utc>::from_timestamp(ts, 0)
    };
    match dt {
        Some(utc) => utc
            .with_timezone(&Local)
            .format("%b %d, %H:%M")
            .to_string(),
        None => "—".to_string(),
    }
}

struct ColorDetails {
    color: Color,
    hex: String,
    rgb: String,
    hsl: String,
    is_light: bool,
}

fn parse_color_details(raw: &str) -> Option<ColorDetails> {
    let trimmed = raw.trim();
    let color = ThemePalette::parse_hex_color(trimmed).or_else(|| parse_rgb_func(trimmed))?;
    let r = (color.r * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = (color.g * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = (color.b * 255.0).round().clamp(0.0, 255.0) as u8;
    let (h, s, l) = rgb_to_hsl(r, g, b);
    let luminance = (0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)) / 255.0;

    Some(ColorDetails {
        color,
        hex: format!("#{r:02X}{g:02X}{b:02X}"),
        rgb: format!("rgb({r}, {g}, {b})"),
        hsl: format!("hsl({h}, {s}%, {l}%)"),
        is_light: luminance > 0.62,
    })
}

fn parse_rgb_func(raw: &str) -> Option<Color> {
    let lower = raw.to_ascii_lowercase();
    let inner = lower
        .strip_prefix("rgb(")
        .or_else(|| lower.strip_prefix("rgba("))?
        .strip_suffix(')')?;
    let mut parts = inner.split(',').map(|s| s.trim());
    let r: u8 = parts.next()?.parse().ok()?;
    let g: u8 = parts.next()?.parse().ok()?;
    let b: u8 = parts.next()?.parse().ok()?;
    Some(Color::from_rgb8(r, g, b))
}

fn rgb_to_hsl(r: u8, g: u8, b: u8) -> (u16, u8, u8) {
    let rn = f32::from(r) / 255.0;
    let gn = f32::from(g) / 255.0;
    let bn = f32::from(b) / 255.0;
    let max = rn.max(gn).max(bn);
    let min = rn.min(gn).min(bn);
    let l = (max + min) * 0.5;
    let (h, s) = if (max - min).abs() < f32::EPSILON {
        (0.0, 0.0)
    } else {
        let d = max - min;
        let s = if l > 0.5 {
            d / (2.0 - max - min)
        } else {
            d / (max + min)
        };
        let mut h = if (max - rn).abs() < f32::EPSILON {
            (gn - bn) / d + if gn < bn { 6.0 } else { 0.0 }
        } else if (max - gn).abs() < f32::EPSILON {
            (bn - rn) / d + 2.0
        } else {
            (rn - gn) / d + 4.0
        };
        h *= 60.0;
        (h, s)
    };
    (
        h.round() as u16,
        (s * 100.0).round() as u8,
        (l * 100.0).round() as u8,
    )
}
