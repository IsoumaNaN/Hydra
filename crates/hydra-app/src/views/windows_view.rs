use hydra_core::core::types::{ExecuteActionRequest, SearchResultItem, SearchScope};
use iced::border::Radius;
use iced::font::{Font, Weight};
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding, Theme};

use crate::state::{results_scroll_id, HydraApp, Message};
use crate::theme::{styles, with_alpha, ThemePalette};
use crate::views::components;

#[derive(Clone, Copy)]
enum SnapGlyph {
    LeftHalf,
    RightHalf,
    TopHalf,
    BottomHalf,
    Maximize,
    Center75,
    AlmostMax,
    NextDisplay,
}

const SNAP_ROWS: [[(&str, &str, SnapGlyph); 2]; 4] = [
    [
        ("Left Half", "snap_left", SnapGlyph::LeftHalf),
        ("Right Half", "snap_right", SnapGlyph::RightHalf),
    ],
    [
        ("Top Half", "snap_top", SnapGlyph::TopHalf),
        ("Bottom Half", "snap_bottom", SnapGlyph::BottomHalf),
    ],
    [
        ("Maximize", "snap_maximize", SnapGlyph::Maximize),
        ("Center 75%", "snap_center", SnapGlyph::Center75),
    ],
    [
        ("Almost Max", "snap_almost_max", SnapGlyph::AlmostMax),
        ("Next Display", "snap_next_display", SnapGlyph::NextDisplay),
    ],
];

pub fn view(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;

    let count_label = match app.results.len() {
        1 => "1 open".to_string(),
        n => format!("{n} open"),
    };

    let count_pill = container(
        text(count_label)
            .size(11.0)
            .color(p.text_secondary)
            .font(Font {
                weight: Weight::Medium,
                ..Font::DEFAULT
            }),
    )
    .padding(Padding::from([3, 8]))
    .style(styles::tag_badge(p.clone()));

    let refresh_btn = button(app.icons.render_svg("refresh-cw", p.text_secondary, 13.5))
        .on_press(Message::RefreshCurrentScope)
        .padding(Padding::from([5, 6]))
        .style(styles::ghost_button(p.clone()));

    let right_slot: Element<'_, Message> = row![count_pill, refresh_btn]
        .spacing(6)
        .align_y(Alignment::Center)
        .into();

    let header = components::search_header(
        SearchScope::Windows,
        &app.query,
        true,
        Some(right_slot),
        &app.icons,
        p,
    );

    let left_pane: Element<'_, Message> = if app.results.is_empty() {
        let subtitle = if app.query.trim().is_empty() {
            "Open an application window to switch or snap it here."
        } else {
            "Try a different window title or application name."
        };
        components::empty_state(
            "app-window",
            "No open windows",
            subtitle,
            &app.icons,
            p,
        )
    } else {
        let mut list_col = column![].spacing(3).padding(Padding {
            top: 8.0,
            right: 8.0,
            bottom: 8.0,
            left: 10.0,
        });

        for (idx, item) in app.results.iter().enumerate() {
            let selected = idx == app.selected_index;
            list_col = list_col.push(window_row(app, item, idx, selected));
        }

        scrollable(list_col)
            .id(results_scroll_id())
            .direction(scrollable::Direction::Vertical(
                scrollable::Scrollbar::new()
                    .width(4)
                    .scroller_width(4)
                    .margin(2),
            ))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(styles::thin_scrollable(p.clone()))
            .into()
    };

    let right_pane = inspector_panel(app);

    let split = row![
        container(left_pane)
            .width(Length::FillPortion(54))
            .height(Length::Fill),
        components::vertical_divider(p),
        container(right_pane)
            .width(Length::FillPortion(46))
            .height(Length::Fill)
            .padding(Padding::from([10, 12])),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    column![header, components::divider(p), split]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn window_row<'a>(
    app: &'a HydraApp,
    item: &'a SearchResultItem,
    index: usize,
    selected: bool,
) -> Element<'a, Message> {
    let p = &app.palette;

    let icon_box = container(app.icons.render_icon(&item.icon, p, 22.0))
        .width(Length::Fixed(30.0))
        .height(Length::Fixed(30.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(styles::icon_well(p.clone()));

    let truncated_title = components::truncate_str(&item.title, 38);
    let safe_indices: Vec<u32> = if truncated_title.len() < item.title.len() {
        let cap = truncated_title.chars().count().saturating_sub(1) as u32;
        item.match_indices
            .iter()
            .copied()
            .filter(|&i| i < cap)
            .collect()
    } else {
        item.match_indices.clone()
    };

    let mut text_col = column![components::highlighted_title(
        &truncated_title,
        &safe_indices,
        p,
        13.0,
    )]
    .spacing(2)
    .width(Length::Fill);

    if let Some(ref sub) = item.subtitle {
        if !sub.is_empty() {
            text_col = text_col.push(
                text(components::truncate_str(sub, 34))
                    .size(11.0)
                    .color(p.text_secondary)
                    .wrapping(text::Wrapping::None),
            );
        }
    }

    let mut content = row![icon_box, text_col]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    if let Some(ref tag) = item.accessory_tag {
        if !tag.is_empty() {
            let is_active_tag = tag.eq_ignore_ascii_case("active");
            let tag_widget = if is_active_tag {
                container(
                    text(tag.as_str())
                        .size(10.0)
                        .color(p.accent_strong)
                        .font(Font {
                            weight: Weight::Semibold,
                            ..Font::DEFAULT
                        }),
                )
                .padding(Padding::from([2, 6]))
                .style(styles::scope_pill(p.clone()))
            } else {
                container(
                    text(tag.as_str())
                        .size(10.0)
                        .color(p.text_muted)
                        .font(Font {
                            weight: Weight::Medium,
                            ..Font::DEFAULT
                        }),
                )
                .padding(Padding::from([2, 6]))
                .style(styles::tag_badge(p.clone()))
            };
            content = content.push(tag_widget);
        }
    }

    button(content)
        .on_press(Message::SelectIndex(index))
        .width(Length::Fill)
        .padding(Padding::from([7, 10]))
        .style(styles::row_button(p.clone(), selected))
        .into()
}

fn inspector_panel(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;

    let Some(item) = app.selected_result_item() else {
        return container(components::empty_state(
            "layout",
            "No window selected",
            "Select an open window on the left to inspect or snap.",
            &app.icons,
            p,
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(styles::preview_pane(p.clone()))
        .into();
    };

    let target_hwnd = extract_window_hwnd(item);

    let icon_box = container(app.icons.render_icon(&item.icon, p, 26.0))
        .width(Length::Fixed(36.0))
        .height(Length::Fixed(36.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(styles::icon_well(p.clone()));

    let mut header_text = column![text(components::truncate_str(&item.title, 48))
        .size(13.5)
        .color(p.text_primary)
        .font(Font {
            weight: Weight::Semibold,
            ..Font::DEFAULT
        })]
    .spacing(3)
    .width(Length::Fill);

    let mut meta_line = row![].spacing(6).align_y(Alignment::Center);
    if let Some(ref sub) = item.subtitle {
        if !sub.is_empty() {
            meta_line = meta_line.push(
                text(components::truncate_str(sub, 28))
                    .size(11.5)
                    .color(p.text_secondary)
                    .wrapping(text::Wrapping::None),
            );
        }
    }
    if let Some(ref tag) = item.accessory_tag {
        if !tag.is_empty() {
            let tag_color = if tag.eq_ignore_ascii_case("active") {
                p.accent_strong
            } else {
                p.text_muted
            };
            meta_line = meta_line.push(
                container(text(tag.as_str()).size(10.0).color(tag_color))
                    .padding(Padding::from([1, 6]))
                    .style(styles::tag_badge(p.clone())),
            );
        }
    }
    header_text = header_text.push(meta_line);

    let header_row = row![icon_box, header_text]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    let focus_btn = button(
        row![
            app.icons.render_svg("play", p.accent_strong, 12.0),
            text("Focus Window")
                .size(12.0)
                .color(p.accent_strong)
                .font(Font {
                    weight: Weight::Medium,
                    ..Font::DEFAULT
                }),
            Space::new().width(Length::Fill),
            text("↵").size(11.0).color(p.accent_strong),
        ]
        .spacing(6)
        .align_y(Alignment::Center)
        .width(Length::Fill),
    )
    .on_press(Message::ExecutePrimary)
    .width(Length::FillPortion(62))
    .padding(Padding::from([7, 10]))
    .style(styles::primary_button(p.clone()));

    let close_payload = item
        .actions
        .iter()
        .find(|a| a.id == "close_window")
        .and_then(|a| a.payload.clone())
        .or_else(|| target_hwnd.map(|h| serde_json::json!({ "hwnd": h })));

    let close_req = ExecuteActionRequest {
        provider_id: item.provider_id.clone(),
        item_id: item.id.clone(),
        action_id: "close_window".to_string(),
        payload: close_payload,
    };

    let close_btn = button(
        row![
            app.icons.render_svg("x", p.danger, 12.0),
            text("Close")
                .size(12.0)
                .color(p.danger)
                .font(Font {
                    weight: Weight::Medium,
                    ..Font::DEFAULT
                }),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press(Message::ExecuteAction(Box::new(close_req)))
    .width(Length::FillPortion(38))
    .padding(Padding::from([7, 10]))
    .style(styles::danger_button(p.clone()));

    let primary_actions = row![focus_btn, close_btn].spacing(8).width(Length::Fill);

    let snap_label = text("WINDOW SNAPPING")
        .size(10.0)
        .color(p.text_muted)
        .font(Font {
            weight: Weight::Semibold,
            ..Font::DEFAULT
        });

    let mut snap_grid = column![].spacing(6).width(Length::Fill);
    for pair in SNAP_ROWS {
        let left_btn = snap_button(pair[0].0, pair[0].1, pair[0].2, target_hwnd, p);
        let right_btn = snap_button(pair[1].0, pair[1].1, pair[1].2, target_hwnd, p);
        snap_grid = snap_grid.push(row![left_btn, right_btn].spacing(6).width(Length::Fill));
    }

    let hint_bar = row![
        components::kbd_chip("↵", p),
        text("Focus").size(10.5).color(p.text_muted),
        text("·").size(10.5).color(p.text_muted),
        components::kbd_chip("Ctrl+W", p),
        text("Close").size(10.5).color(p.text_muted),
        text("·").size(10.5).color(p.text_muted),
        components::kbd_chip("Ctrl+K", p),
        text("Actions").size(10.5).color(p.text_muted),
    ]
    .spacing(5)
    .align_y(Alignment::Center);

    let body = column![
        header_row,
        primary_actions,
        components::divider(p),
        snap_label,
        snap_grid,
        Space::new().height(Length::Fill),
        hint_bar,
    ]
    .spacing(10)
    .width(Length::Fill)
    .height(Length::Fill);

    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .padding(Padding::from([12, 12]))
        .style(styles::preview_pane(p.clone()))
        .into()
}

fn snap_button<'a>(
    label: &'static str,
    action_id: &'static str,
    glyph: SnapGlyph,
    hwnd: Option<isize>,
    p: &ThemePalette,
) -> Element<'a, Message> {
    let icon = snap_glyph_widget(glyph, p);
    let content = row![
        icon,
        text(label)
            .size(11.5)
            .color(p.text_primary)
            .font(Font {
                weight: Weight::Medium,
                ..Font::DEFAULT
            })
            .wrapping(text::Wrapping::None),
    ]
    .spacing(7)
    .align_y(Alignment::Center);

    let p_owned = p.clone();
    button(content)
        .on_press(Message::SnapWindow { hwnd, action_id })
        .width(Length::Fill)
        .padding(Padding::from([6, 9]))
        .style(move |_, status| {
            let (bg, border_color) = match status {
                button::Status::Hovered | button::Status::Pressed => (
                    Some(Background::Color(p_owned.surface_selected)),
                    p_owned.accent_border,
                ),
                _ => (
                    Some(Background::Color(p_owned.surface_pill)),
                    p_owned.border_subtle,
                ),
            };
            button::Style {
                background: bg,
                text_color: p_owned.text_primary,
                border: Border {
                    color: border_color,
                    width: 1.0,
                    radius: Radius::from(7.0),
                },
                ..button::Style::default()
            }
        })
        .into()
}

fn snap_glyph_widget<'a>(glyph: SnapGlyph, p: &ThemePalette) -> Element<'a, Message> {
    let fill_color = p.accent;
    let dim_border = with_alpha(p.text_secondary, 0.45);
    let inner_bg = with_alpha(p.text_primary, 0.04);
    let muted_fill = with_alpha(p.text_muted, 0.25);

    let fill_box = move || {
        container(Space::new().width(Length::Fill).height(Length::Fill)).style(move |_: &Theme| {
            container::Style {
                background: Some(Background::Color(fill_color)),
                border: Border {
                    radius: Radius::from(1.5),
                    ..Border::default()
                },
                ..container::Style::default()
            }
        })
    };

    let inner: Element<'a, Message> = match glyph {
        SnapGlyph::LeftHalf => row![
            fill_box().width(Length::FillPortion(1)).height(Length::Fill),
            Space::new().width(Length::FillPortion(1)),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        SnapGlyph::RightHalf => row![
            Space::new().width(Length::FillPortion(1)),
            fill_box().width(Length::FillPortion(1)).height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        SnapGlyph::TopHalf => column![
            fill_box().width(Length::Fill).height(Length::FillPortion(1)),
            Space::new().height(Length::FillPortion(1)),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        SnapGlyph::BottomHalf => column![
            Space::new().height(Length::FillPortion(1)),
            fill_box().width(Length::Fill).height(Length::FillPortion(1)),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
        SnapGlyph::Maximize => fill_box().width(Length::Fill).height(Length::Fill).into(),
        SnapGlyph::Center75 => container(fill_box().width(Length::Fixed(10.0)).height(Length::Fixed(6.0)))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into(),
        SnapGlyph::AlmostMax => container(fill_box().width(Length::Fixed(12.0)).height(Length::Fixed(7.0)))
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .into(),
        SnapGlyph::NextDisplay => row![
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::FillPortion(1))
                .height(Length::Fill)
                .style(move |_: &Theme| container::Style {
                    background: Some(Background::Color(muted_fill)),
                    border: Border {
                        radius: Radius::from(1.0),
                        ..Border::default()
                    },
                    ..container::Style::default()
                }),
            Space::new().width(Length::Fixed(1.5)),
            fill_box().width(Length::FillPortion(1)).height(Length::Fill),
        ]
        .width(Length::Fill)
        .height(Length::Fill)
        .into(),
    };

    container(inner)
        .width(Length::Fixed(18.0))
        .height(Length::Fixed(12.0))
        .padding(1.5)
        .style(move |_: &Theme| container::Style {
            background: Some(Background::Color(inner_bg)),
            border: Border {
                color: dim_border,
                width: 1.0,
                radius: Radius::from(3.0),
            },
            ..container::Style::default()
        })
        .into()
}

fn extract_window_hwnd(item: &SearchResultItem) -> Option<isize> {
    for action in &item.actions {
        if let Some(hwnd) = action
            .payload
            .as_ref()
            .and_then(|v| v.get("hwnd"))
            .and_then(|v| v.as_i64())
        {
            return Some(hwnd as isize);
        }
    }

    for prefix in ["win:", "window:", "hwnd:"] {
        if let Some(rest) = item.id.strip_prefix(prefix) {
            if let Ok(parsed) = rest.trim().parse::<isize>() {
                return Some(parsed);
            }
        }
    }

    None
}
