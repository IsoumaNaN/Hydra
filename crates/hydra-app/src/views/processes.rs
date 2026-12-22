use hydra_core::core::types::{SearchResultItem, SearchScope};
use iced::border::Radius;
use iced::font::{Font, Weight};
use iced::widget::{button, column, container, row, scrollable, text, Space};
use iced::{Alignment, Background, Border, Element, Length, Padding, Theme};

use crate::state::{results_scroll_id, HydraApp, Message, ProcessFilter};
use crate::theme::{styles, with_alpha, ThemePalette};
use crate::views::components;

pub fn view(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;

    let mut controls = row![].spacing(4).align_y(Alignment::Center);

    for &filter in ProcessFilter::ALL {
        let active = app.process_filter == filter;
        let label_color = if active {
            p.accent_strong
        } else {
            p.text_secondary
        };
        let pill = button(
            text(filter.label())
                .size(11.0)
                .color(label_color)
                .font(Font {
                    weight: if active {
                        Weight::Semibold
                    } else {
                        Weight::Medium
                    },
                    ..Font::DEFAULT
                }),
        )
        .on_press(Message::SetProcessFilter(filter))
        .padding(Padding::from([4, 7]))
        .style(styles::filter_pill_button(p.clone(), active));
        controls = controls.push(pill);
    }

    let live_dot_color = if app.process_auto_refresh {
        p.success
    } else {
        p.text_muted
    };
    let live_dot = container(Space::new().width(Length::Fixed(6.0)).height(Length::Fixed(6.0)))
        .style(move |_: &Theme| container::Style {
            background: Some(Background::Color(live_dot_color)),
            border: Border {
                radius: Radius::from(999.0),
                ..Border::default()
            },
            ..container::Style::default()
        });

    let live_label = if app.process_auto_refresh {
        "Live 3s"
    } else {
        "Paused"
    };
    let live_text_color = if app.process_auto_refresh {
        p.success
    } else {
        p.text_muted
    };
    let live_pill = button(
        row![
            live_dot,
            text(live_label)
                .size(10.5)
                .color(live_text_color)
                .font(Font {
                    weight: Weight::Medium,
                    ..Font::DEFAULT
                }),
        ]
        .spacing(5)
        .align_y(Alignment::Center),
    )
    .on_press(Message::ToggleProcessAutoRefresh)
    .padding(Padding::from([4, 7]))
    .style(live_toggle_style(p.clone(), app.process_auto_refresh));

    let refresh_btn = button(app.icons.render_svg("refresh-cw", p.text_secondary, 13.0))
        .on_press(Message::RefreshCurrentScope)
        .padding(Padding::from([4, 6]))
        .style(styles::ghost_button(p.clone()));

    controls = controls.push(live_pill).push(refresh_btn);

    let header = components::search_header(
        SearchScope::Processes,
        &app.query,
        true,
        Some(controls.into()),
        &app.icons,
        p,
    );

    let body: Element<'_, Message> = if app.results.is_empty() {
        let (icon_name, title, subtitle) = match app.process_filter {
            ProcessFilter::Ports => (
                "network",
                "No listening TCP ports found",
                if app.query.trim().is_empty() {
                    "No active TCP listeners matched on this machine."
                } else {
                    "Try a different port number or process name."
                },
            ),
            ProcessFilter::HighMemory => (
                "cpu",
                "No matching processes",
                "Try clearing the filter or searching by process name or PID.",
            ),
            ProcessFilter::All => (
                "cpu",
                "No matching processes or ports",
                "Search by process name, PID, or type a port number (e.g. 3000).",
            ),
        };
        components::empty_state(icon_name, title, subtitle, &app.icons, p)
    } else {
        let mut list_col = column![].spacing(3).padding(Padding {
            top: 8.0,
            right: 10.0,
            bottom: 8.0,
            left: 10.0,
        });

        let mut last_cat: Option<&str> = None;
        for (idx, item) in app.results.iter().enumerate() {
            if last_cat != Some(item.category.as_str()) {
                list_col = list_col.push(components::section_header(&item.category, p));
                last_cat = Some(item.category.as_str());
            }
            let selected = idx == app.selected_index;
            list_col = list_col.push(process_row(app, item, idx, selected));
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

    column![header, components::divider(p), body]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn process_row<'a>(
    app: &'a HydraApp,
    item: &'a SearchResultItem,
    index: usize,
    selected: bool,
) -> Element<'a, Message> {
    let p = &app.palette;
    let is_port = item.id.starts_with("port:");

    let icon_box = container(app.icons.render_icon(&item.icon, p, 20.0))
        .width(Length::Fixed(28.0))
        .height(Length::Fixed(28.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(styles::icon_well(p.clone()));

    let truncated_title = components::truncate_str(&item.title, 44);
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

    let mut left_col = column![components::highlighted_title(
        &truncated_title,
        &safe_indices,
        p,
        13.0,
    )]
    .spacing(1)
    .width(Length::Fill);

    if let Some(ref sub) = item.subtitle {
        if !sub.is_empty() {
            left_col = left_col.push(
                text(components::truncate_str(sub, 58))
                    .size(11.0)
                    .color(p.text_secondary)
                    .wrapping(text::Wrapping::None),
            );
        }
    }

    let mut badges = row![].spacing(6).align_y(Alignment::Center);

    if let Some(ref acc_text) = item.accessory_text {
        if !acc_text.is_empty() {
            let text_color = if is_port {
                p.text_muted
            } else {
                p.text_secondary
            };
            badges = badges.push(
                container(
                    text(components::truncate_str(acc_text, 24))
                        .size(11.0)
                        .color(text_color)
                        .font(Font::MONOSPACE)
                        .wrapping(text::Wrapping::None),
                )
                .padding(Padding::from([2, 6]))
                .style(styles::tag_badge(p.clone())),
            );
        }
    }

    if let Some(ref tag) = item.accessory_tag {
        if !tag.is_empty() {
            let tag_badge = if is_port || tag.starts_with(':') {
                container(
                    text(tag.as_str())
                        .size(10.5)
                        .color(p.accent_strong)
                        .font(Font {
                            weight: Weight::Semibold,
                            ..Font::MONOSPACE
                        }),
                )
                .padding(Padding::from([2, 7]))
                .style(styles::scope_pill(p.clone()))
            } else {
                container(
                    text(tag.as_str())
                        .size(10.5)
                        .color(p.text_muted)
                        .font(Font::MONOSPACE),
                )
                .padding(Padding::from([2, 6]))
                .style(styles::tag_badge(p.clone()))
            };
            badges = badges.push(tag_badge);
        }
    }

    let select_body = row![icon_box, left_col, badges]
        .spacing(10)
        .align_y(Alignment::Center)
        .width(Length::Fill);

    if selected {
        let p_bg = p.clone();
        let select_btn = button(select_body)
            .on_press(Message::SelectIndex(index))
            .width(Length::Fill)
            .padding(Padding::from([6, 8]))
            .style(move |_, _| button::Style {
                background: None,
                text_color: p_bg.text_primary,
                border: Border::default(),
                ..button::Style::default()
            });

        let kill_pill = button(
            row![
                app.icons.render_svg("x", p.danger, 11.0),
                text("Kill")
                    .size(11.0)
                    .color(p.danger)
                    .font(Font {
                        weight: Weight::Semibold,
                        ..Font::DEFAULT
                    }),
            ]
            .spacing(4)
            .align_y(Alignment::Center),
        )
        .on_press(Message::ExecutePrimary)
        .padding(Padding::from([4, 8]))
        .style(styles::danger_button(p.clone()));

        let p_sel = p.clone();
        container(
            row![select_btn, kill_pill]
                .spacing(6)
                .align_y(Alignment::Center)
                .width(Length::Fill),
        )
        .padding(Padding {
            top: 0.0,
            right: 8.0,
            bottom: 0.0,
            left: 2.0,
        })
        .width(Length::Fill)
        .style(move |_: &Theme| container::Style {
            background: Some(Background::Color(p_sel.surface_selected)),
            border: Border {
                color: p_sel.surface_selected_ring,
                width: 1.0,
                radius: Radius::from(8.0),
            },
            ..container::Style::default()
        })
        .into()
    } else {
        button(select_body)
            .on_press(Message::SelectIndex(index))
            .width(Length::Fill)
            .padding(Padding::from([6, 10]))
            .style(styles::row_button(p.clone(), false))
            .into()
    }
}

fn live_toggle_style(
    p: ThemePalette,
    active: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, border_color, text_color) = if active {
            (
                Some(Background::Color(p.success_soft)),
                with_alpha(p.success, 0.34),
                p.success,
            )
        } else {
            match status {
                button::Status::Hovered | button::Status::Pressed => (
                    Some(Background::Color(p.surface_hover)),
                    p.border_subtle,
                    p.text_primary,
                ),
                _ => (
                    Some(Background::Color(p.surface_pill)),
                    p.border_subtle,
                    p.text_muted,
                ),
            }
        };

        button::Style {
            background: bg,
            text_color,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: Radius::from(6.0),
            },
            ..button::Style::default()
        }
    }
}
