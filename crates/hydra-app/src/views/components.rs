#![allow(dead_code)]

use std::collections::HashSet;

use hydra_core::core::types::{CalculatorResult, SearchResultItem, SearchScope};
use iced::border::Radius;
use iced::font::{Font, Weight};
use iced::widget::{
    button, column, container, mouse_area, rich_text, row, scrollable, span, text, text_input,
    Space,
};
use iced::{Alignment, Background, Border, Color, Element, Length, Padding, Renderer, Theme};

use crate::icons::IconStore;
use crate::state::{
    actions_input_id, scope_icon_name, scope_label, scope_placeholder, search_input_id, HydraApp,
    Message,
};
use crate::theme::{styles, with_alpha, ThemePalette};

pub fn divider<'a>(palette: &ThemePalette) -> Element<'a, Message> {
    container(Space::new().width(Length::Fill).height(Length::Fixed(1.0)))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(styles::divider_line(palette.clone()))
        .into()
}

pub fn vertical_divider<'a>(palette: &ThemePalette) -> Element<'a, Message> {
    container(Space::new().width(Length::Fixed(1.0)).height(Length::Fill))
        .width(Length::Fixed(1.0))
        .height(Length::Fill)
        .style(styles::divider_line(palette.clone()))
        .into()
}

pub fn kbd_chip<'a>(label: impl Into<String>, palette: &ThemePalette) -> Element<'a, Message> {
    container(
        text(label.into())
            .size(11)
            .color(palette.kbd_text)
            .font(Font {
                weight: Weight::Medium,
                ..Font::DEFAULT
            }),
    )
    .padding(Padding {
        top: 2.0,
        right: 6.0,
        bottom: 2.0,
        left: 6.0,
    })
    .style(styles::kbd_badge(palette.clone()))
    .into()
}

pub fn shortcut_chips<'a>(shortcut: &str, palette: &ThemePalette) -> Element<'a, Message> {
    let mut r = row![].spacing(3).align_y(Alignment::Center);
    for raw in shortcut.split('+') {
        let part = raw.trim();
        if part.is_empty() {
            continue;
        }
        let display = match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => "Ctrl".to_string(),
            "alt" => "Alt".to_string(),
            "shift" => "Shift".to_string(),
            "enter" | "return" => "↵".to_string(),
            "esc" | "escape" => "Esc".to_string(),
            "del" | "delete" => "Del".to_string(),
            "space" => "Space".to_string(),
            "tab" => "Tab".to_string(),
            other if other.len() == 1 => other.to_ascii_uppercase(),
            other => other.to_string(),
        };
        r = r.push(kbd_chip(display, palette));
    }
    r.into()
}

pub fn section_header<'a>(label: &str, palette: &ThemePalette) -> Element<'a, Message> {
    container(
        text(label.to_ascii_uppercase())
            .size(10.5)
            .color(palette.text_muted)
            .font(Font {
                weight: Weight::Semibold,
                ..Font::DEFAULT
            }),
    )
    .padding(Padding {
        top: 6.0,
        right: 14.0,
        bottom: 2.0,
        left: 14.0,
    })
    .into()
}

pub fn highlighted_title<'a>(
    title: &str,
    match_indices: &[u32],
    palette: &ThemePalette,
    font_size: f32,
) -> Element<'a, Message> {
    if match_indices.is_empty() {
        return text(title.to_string())
            .size(font_size)
            .color(palette.text_primary)
            .font(Font {
                weight: Weight::Medium,
                ..Font::DEFAULT
            })
            .wrapping(text::Wrapping::None)
            .into();
    }

    let set: HashSet<usize> = match_indices.iter().map(|&i| i as usize).collect();
    let mut spans = Vec::new();
    let mut buf = String::new();
    let mut cur_matched = set.contains(&0);

    for (idx, ch) in title.chars().enumerate() {
        let m = set.contains(&idx);
        if m == cur_matched {
            buf.push(ch);
        } else {
            if !buf.is_empty() {
                spans.push(build_title_span(std::mem::take(&mut buf), cur_matched, palette));
            }
            buf.push(ch);
            cur_matched = m;
        }
    }
    if !buf.is_empty() {
        spans.push(build_title_span(buf, cur_matched, palette));
    }

    rich_text::<(), Message, Theme, Renderer>(spans)
        .size(font_size)
        .wrapping(text::Wrapping::None)
        .into()
}

fn build_title_span(
    segment: String,
    matched: bool,
    palette: &ThemePalette,
) -> iced::widget::text::Span<'static, (), Font> {
    if matched {
        span(segment)
            .color(palette.match_text)
            .background(palette.match_bg)
            .font(Font {
                weight: Weight::Semibold,
                ..Font::DEFAULT
            })
    } else {
        span(segment)
            .color(palette.text_primary)
            .font(Font {
                weight: Weight::Medium,
                ..Font::DEFAULT
            })
    }
}

pub fn search_header<'a>(
    scope: SearchScope,
    query: &'a str,
    can_go_back: bool,
    right_slot: Option<Element<'a, Message>>,
    icons: &'a IconStore,
    palette: &'a ThemePalette,
) -> Element<'a, Message> {
    let mut bar = row![].spacing(10).align_y(Alignment::Center);

    if can_go_back {
        let back_btn = button(icons.render_svg("chevron-left", palette.text_secondary, 15.0))
            .on_press(Message::PopScope)
            .padding(Padding::from([5, 6]))
            .style(styles::ghost_button(palette.clone()));

        let pill = container(
            row![
                icons.render_svg(scope_icon_name(scope), palette.accent_strong, 12.0),
                text(scope_label(scope))
                    .size(11.5)
                    .color(palette.accent_strong)
                    .font(Font {
                        weight: Weight::Medium,
                        ..Font::DEFAULT
                    }),
            ]
            .spacing(5)
            .align_y(Alignment::Center),
        )
        .padding(Padding::from([4, 8]))
        .style(styles::scope_pill(palette.clone()));

        bar = bar.push(back_btn).push(pill);
    } else {
        bar = bar.push(
            container(icons.render_svg("search", palette.text_muted, 16.0))
                .width(Length::Fixed(22.0))
                .align_x(Alignment::Center),
        );
    }

    let input = text_input(scope_placeholder(scope), query)
        .id(search_input_id())
        .on_input(Message::QueryChanged)
        .size(15.5)
        .padding(Padding::from([6, 2]))
        .width(Length::Fill)
        .style(styles::search_input(palette.clone()));

    bar = bar.push(input);

    if let Some(slot) = right_slot {
        bar = bar.push(slot);
    }

    if !query.is_empty() {
        let clear_btn = button(icons.render_svg("x", palette.text_secondary, 13.0))
            .on_press(Message::QueryChanged(String::new()))
            .padding(Padding::from([4, 5]))
            .style(styles::ghost_button(palette.clone()));
        bar = bar.push(clear_btn);
    }

    container(bar)
        .width(Length::Fill)
        .height(Length::Fixed(52.0))
        .padding(Padding::from([0, 14]))
        .align_y(Alignment::Center)
        .style(styles::header_bar(palette.clone()))
        .into()
}

pub fn result_row<'a>(
    item: &'a SearchResultItem,
    index: usize,
    selected: bool,
    icons: &'a IconStore,
    palette: &'a ThemePalette,
) -> Element<'a, Message> {
    let icon_widget = icons.render_icon(&item.icon, palette, 26.0);

    let mut title_line = row![highlighted_title(
        &item.title,
        &item.match_indices,
        palette,
        13.5,
    )]
    .spacing(8)
    .align_y(Alignment::Center);

    if let Some(ref sub) = item.subtitle {
        if !sub.is_empty() {
            title_line = title_line.push(
                text(truncate_str(sub, 56))
                    .size(12.0)
                    .color(palette.text_secondary)
                    .wrapping(text::Wrapping::None),
            );
        }
    }

    let mut right_meta = row![].spacing(6).align_y(Alignment::Center);

    if item.pinned {
        right_meta = right_meta.push(icons.render_svg("pin", palette.accent, 12.0));
    }

    if let Some(ref acc_text) = item.accessory_text {
        if !acc_text.is_empty() {
            right_meta = right_meta.push(
                text(truncate_str(acc_text, 24))
                    .size(11.5)
                    .color(palette.text_muted)
                    .wrapping(text::Wrapping::None),
            );
        }
    }

    if let Some(ref tag) = item.accessory_tag {
        if !tag.is_empty() {
            let tag_text_color = if selected {
                palette.accent_strong
            } else {
                palette.text_secondary
            };
            let tag_container = container(
                text(tag.clone())
                    .size(10.5)
                    .color(tag_text_color)
                    .font(Font {
                        weight: Weight::Medium,
                        ..Font::DEFAULT
                    }),
            )
            .padding(Padding::from([2, 6]));
            let tag_widget = if selected {
                tag_container.style(styles::scope_pill(palette.clone()))
            } else {
                tag_container.style(styles::tag_badge(palette.clone()))
            };
            right_meta = right_meta.push(tag_widget);
        }
    }

    let content = row![
        icon_widget,
        container(title_line).width(Length::Fill).clip(true),
        right_meta,
    ]
    .spacing(10)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let on_press = if selected {
        Message::ExecuteItemAction(index, 0)
    } else {
        Message::SelectIndex(index)
    };

    container(
        button(content)
            .on_press(on_press)
            .width(Length::Fill)
            .height(Length::Fixed(38.0))
            .padding(Padding::from([4, 10]))
            .style(styles::row_button(palette.clone(), selected)),
    )
    .padding(Padding::from([0, 8]))
    .into()
}

pub fn calculator_card<'a>(
    calc: &'a CalculatorResult,
    selected: bool,
    icons: &'a IconStore,
    palette: &'a ThemePalette,
) -> Element<'a, Message> {
    let format_badge = container(
        row![
            icons.render_svg("calculator", palette.accent_strong, 11.0),
            text(if calc.format_label.is_empty() {
                "CALCULATOR".to_string()
            } else {
                calc.format_label.to_ascii_uppercase()
            })
            .size(10.0)
            .color(palette.accent_strong)
            .font(Font {
                weight: Weight::Semibold,
                ..Font::DEFAULT
            }),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([2, 6]))
    .style(styles::scope_pill(palette.clone()));

    let left_col = column![
        format_badge,
        text(truncate_str(&calc.expression, 34))
            .size(13.5)
            .color(palette.text_secondary)
            .font(Font::MONOSPACE)
            .wrapping(text::Wrapping::None),
    ]
    .spacing(6)
    .width(Length::FillPortion(5));

    let arrow_box = container(
        text("→")
            .size(15.0)
            .color(palette.text_muted),
    )
    .width(Length::Fixed(28.0))
    .height(Length::Fixed(28.0))
    .align_x(Alignment::Center)
    .align_y(Alignment::Center)
    .style(styles::icon_well(palette.clone()));

    let mut answer_col = column![
        text(truncate_str(&calc.answer, 28))
            .size(21.0)
            .color(palette.text_primary)
            .font(Font {
                weight: Weight::Semibold,
                ..Font::DEFAULT
            })
            .wrapping(text::Wrapping::None),
    ]
    .spacing(3);

    if let Some(ref sec) = calc.secondary {
        if !sec.is_empty() {
            answer_col = answer_col.push(
                text(truncate_str(sec, 34))
                    .size(11.5)
                    .color(palette.text_secondary)
                    .font(Font::MONOSPACE)
                    .wrapping(text::Wrapping::None),
            );
        }
    }

    let mut right_row = row![].spacing(10).align_y(Alignment::Center);

    if let Some(ref hex) = calc.color_hex {
        let swatch_color = ThemePalette::parse_hex_color(hex).unwrap_or(palette.accent);
        let border_c = palette.border_popover;
        right_row = right_row.push(
            container(Space::new().width(Length::Fixed(30.0)).height(Length::Fixed(30.0)))
                .width(Length::Fixed(30.0))
                .height(Length::Fixed(30.0))
                .style(move |_| container::Style {
                    background: Some(Background::Color(swatch_color)),
                    border: Border {
                        color: border_c,
                        width: 1.0,
                        radius: Radius::from(8.0),
                    },
                    ..container::Style::default()
                }),
        );
    }

    let copy_pill = container(
        row![
            icons.render_svg("copy", palette.text_secondary, 11.0),
            text("Copy").size(11.0).color(palette.text_secondary),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([4, 8]))
    .style(styles::kbd_badge(palette.clone()));

    right_row = right_row
        .push(container(answer_col).width(Length::Fill).clip(true))
        .push(copy_pill);

    let card_body = row![
        left_col,
        arrow_box,
        container(right_row).width(Length::FillPortion(7)),
    ]
    .spacing(12)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let card_bg = if selected {
        palette.surface_selected
    } else {
        palette.surface_card
    };
    let card_border = if selected {
        palette.surface_selected_ring
    } else {
        palette.border_subtle
    };
    let hover_bg = if selected {
        palette.surface_selected
    } else {
        palette.surface_hover
    };
    let text_c = palette.text_primary;

    container(
        button(card_body)
            .on_press(Message::CopyCalculatorAnswer)
            .width(Length::Fill)
            .padding(Padding::from([12, 16]))
            .style(move |_, status| {
                let bg = match status {
                    button::Status::Hovered | button::Status::Pressed => hover_bg,
                    _ => card_bg,
                };
                button::Style {
                    background: Some(Background::Color(bg)),
                    text_color: text_c,
                    border: Border {
                        color: card_border,
                        width: 1.0,
                        radius: Radius::from(10.0),
                    },
                    shadow: iced::Shadow::default(),
                    snap: true,
                }
            }),
    )
    .padding(Padding {
        top: 10.0,
        right: 10.0,
        bottom: 4.0,
        left: 10.0,
    })
    .into()
}

pub fn empty_state<'a>(
    icon_name: &str,
    title: impl Into<String>,
    subtitle: impl Into<String>,
    icons: &'a IconStore,
    palette: &'a ThemePalette,
) -> Element<'a, Message> {
    let icon_box = container(icons.render_svg(icon_name, palette.text_muted, 20.0))
        .width(Length::Fixed(42.0))
        .height(Length::Fixed(42.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(styles::card_box(palette.clone()));

    let body = column![
        icon_box,
        text(title.into())
            .size(13.5)
            .color(palette.text_primary)
            .font(Font {
                weight: Weight::Medium,
                ..Font::DEFAULT
            }),
        text(subtitle.into())
            .size(12.0)
            .color(palette.text_muted),
    ]
    .spacing(6)
    .align_x(Alignment::Center);

    container(body)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .padding(24)
        .into()
}

pub fn footer_bar(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;

    let status_text = if app.index_stats.is_indexing {
        "Indexing apps & files...".to_string()
    } else if app.current_scope() == SearchScope::Root {
        if !app.query.trim().is_empty() {
            let count = app.results.len();
            let unit = if count == 1 { "result" } else { "results" };
            if app.elapsed_ms > 0 {
                format!("{count} {unit} · {}ms", app.elapsed_ms)
            } else {
                format!("{count} {unit}")
            }
        } else if app.index_stats.app_count > 0 || app.index_stats.file_count > 0 {
            format!(
                "{} apps · {} files",
                app.index_stats.app_count, app.index_stats.file_count
            )
        } else {
            format!("{} commands", app.results.len())
        }
    } else {
        format!("Hydra · {}", scope_label(app.current_scope()))
    };

    let left_status = row![
        container(app.icons.render_svg("command", p.accent, 13.0))
            .width(Length::Fixed(20.0))
            .height(Length::Fixed(20.0))
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(styles::icon_well(p.clone())),
        text(status_text)
            .size(11.5)
            .color(p.text_muted)
            .font(Font {
                weight: Weight::Medium,
                ..Font::DEFAULT
            }),
    ]
    .spacing(8)
    .align_y(Alignment::Center);

    let actions = app.current_actions();
    let mut right_controls = row![].spacing(6).align_y(Alignment::Center);

    if let Some(primary) = actions.first() {
        let primary_btn = button(
            row![
                text(truncate_str(&primary.descriptor.title, 22))
                    .size(12.0)
                    .color(p.text_primary)
                    .font(Font {
                        weight: Weight::Medium,
                        ..Font::DEFAULT
                    }),
                kbd_chip("↵", p),
            ]
            .spacing(6)
            .align_y(Alignment::Center),
        )
        .on_press(Message::ExecutePrimary)
        .padding(Padding::from([4, 8]))
        .style(styles::ghost_button(p.clone()));

        right_controls = right_controls.push(primary_btn);
        right_controls = right_controls.push(
            container(Space::new().width(Length::Fixed(1.0)).height(Length::Fixed(14.0)))
                .style(styles::divider_line(p.clone())),
        );
    }

    let actions_label_color = if app.actions_open {
        p.accent_strong
    } else {
        p.text_secondary
    };
    let mut actions_btn = button(
        row![
            text("Actions")
                .size(12.0)
                .color(actions_label_color)
                .font(Font {
                    weight: Weight::Medium,
                    ..Font::DEFAULT
                }),
            kbd_chip("Ctrl", p),
            kbd_chip("K", p),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([4, 8]))
    .style(styles::filter_pill_button(p.clone(), app.actions_open));

    if !actions.is_empty() {
        actions_btn = actions_btn.on_press(Message::ToggleActions);
    }
    right_controls = right_controls.push(actions_btn);

    let bar = row![
        left_status,
        Space::new().width(Length::Fill),
        right_controls,
    ]
    .align_y(Alignment::Center)
    .width(Length::Fill);

    container(bar)
        .width(Length::Fill)
        .height(Length::Fixed(38.0))
        .padding(Padding::from([0, 12]))
        .align_y(Alignment::Center)
        .style(styles::footer_bar(p.clone()))
        .into()
}

pub fn actions_overlay(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;
    let filtered = app.filtered_overlay_actions();

    let mut list_col = column![].spacing(2).padding(6);
    if filtered.is_empty() {
        list_col = list_col.push(
            container(
                text("No matching actions")
                    .size(12.0)
                    .color(p.text_muted),
            )
            .width(Length::Fill)
            .padding(16)
            .align_x(Alignment::Center),
        );
    } else {
        for (idx, entry) in filtered.iter().enumerate() {
            let is_selected = idx == app.actions_selected;
            let destructive = entry.descriptor.destructive;
            let icon_name = entry
                .descriptor
                .icon
                .as_deref()
                .unwrap_or(if destructive { "x" } else { "play" });
            let text_color = if destructive {
                p.danger
            } else if is_selected {
                p.text_primary
            } else {
                p.text_secondary
            };

            let mut r = row![
                app.icons.render_svg(icon_name, text_color, 13.5),
                text(entry.descriptor.title.clone())
                    .size(12.5)
                    .color(text_color)
                    .font(Font {
                        weight: Weight::Medium,
                        ..Font::DEFAULT
                    })
                    .width(Length::Fill),
            ]
            .spacing(8)
            .align_y(Alignment::Center);

            if let Some(ref sc) = entry.descriptor.shortcut {
                r = r.push(shortcut_chips(sc, p));
            }

            let row_bg = if is_selected {
                if destructive {
                    p.danger_soft
                } else {
                    p.surface_selected
                }
            } else {
                Color::TRANSPARENT
            };
            let hover_bg = if destructive {
                p.danger_soft
            } else {
                p.surface_hover
            };

            let exec_btn = button(r)
                .on_press(Message::ExecuteOverlayAction(idx))
                .width(Length::Fill)
                .padding(Padding::from([6, 8]))
                .style(move |_, status| {
                    let bg = match status {
                        button::Status::Hovered | button::Status::Pressed => hover_bg,
                        _ => row_bg,
                    };
                    button::Style {
                        background: Some(Background::Color(bg)),
                        text_color,
                        border: Border {
                            radius: Radius::from(7.0),
                            ..Border::default()
                        },
                        shadow: iced::Shadow::default(),
                        snap: true,
                    }
                });

            list_col = list_col.push(exec_btn);
        }
    }

    let filter_bar = container(
        row![
            app.icons.render_svg("search", p.text_muted, 13.0),
            text_input("Search actions...", &app.actions_filter)
                .id(actions_input_id())
                .on_input(Message::ActionsFilterChanged)
                .size(12.0)
                .padding(Padding::from([4, 2]))
                .style(styles::search_input(p.clone())),
        ]
        .spacing(6)
        .align_y(Alignment::Center),
    )
    .padding(Padding::from([5, 10]))
    .style(styles::footer_bar(p.clone()));

    let panel = container(
        column![
            scrollable(list_col)
                .height(Length::Shrink)
                .direction(scrollable::Direction::Vertical(
                    scrollable::Scrollbar::new()
                        .width(4)
                        .scroller_width(4)
                        .margin(2),
                ))
                .style(styles::thin_scrollable(p.clone())),
            divider(p),
            filter_bar,
        ]
        .max_width(282.0),
    )
    .width(Length::Fixed(282.0))
    .max_height(300.0)
    .style(styles::popover_panel(p.clone()));

    let positioned = container(mouse_area(panel).on_press(Message::Noop))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::End)
        .align_y(Alignment::End)
        .padding(Padding {
            top: 0.0,
            right: 12.0,
            bottom: 46.0,
            left: 0.0,
        });

    mouse_area(positioned)
        .on_press(Message::CloseActions)
        .into()
}

pub fn confirm_modal(app: &HydraApp) -> Element<'_, Message> {
    let Some(ref state) = app.confirm_dialog else {
        return Space::new().into();
    };
    let p = &app.palette;

    let icon_color = if state.destructive {
        p.danger
    } else {
        p.accent
    };
    let icon_bg = if state.destructive {
        p.danger_soft
    } else {
        p.accent_soft
    };
    let icon_border = if state.destructive {
        p.danger_border
    } else {
        p.accent_border
    };

    let icon_badge = container(app.icons.render_svg("shield", icon_color, 18.0))
        .width(Length::Fixed(38.0))
        .height(Length::Fixed(38.0))
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(move |_| container::Style {
            background: Some(Background::Color(icon_bg)),
            border: Border {
                color: icon_border,
                width: 1.0,
                radius: Radius::from(10.0),
            },
            ..container::Style::default()
        });

    let body = row![
        icon_badge,
        column![
            text(state.title.clone())
                .size(14.5)
                .color(p.text_primary)
                .font(Font {
                    weight: Weight::Semibold,
                    ..Font::DEFAULT
                }),
            text(state.message.clone())
                .size(12.5)
                .color(p.text_secondary),
        ]
        .spacing(5)
        .width(Length::Fill),
    ]
    .spacing(12)
    .align_y(Alignment::Start);

    let cancel_btn = button(
        text("Cancel")
            .size(12.5)
            .color(p.text_primary)
            .font(Font {
                weight: Weight::Medium,
                ..Font::DEFAULT
            }),
    )
    .on_press(Message::ConfirmCancel)
    .padding(Padding::from([7, 14]))
    .style(styles::ghost_button(p.clone()));

    let confirm_base = button(
        text(state.confirm_label.clone())
            .size(12.5)
            .font(Font {
                weight: Weight::Semibold,
                ..Font::DEFAULT
            }),
    )
    .on_press(Message::ConfirmAccept)
    .padding(Padding::from([7, 14]));
    let confirm_btn = if state.destructive {
        confirm_base.style(styles::danger_button(p.clone()))
    } else {
        confirm_base.style(styles::primary_button(p.clone()))
    };

    let actions_row = container(
        row![Space::new().width(Length::Fill), cancel_btn, confirm_btn]
            .spacing(8)
            .align_y(Alignment::Center),
    )
    .width(Length::Fill)
    .padding(Padding::from([10, 16]))
    .style(styles::footer_bar(p.clone()));

    let card = container(
        column![
            container(body).padding(Padding::from([18, 18])),
            divider(p),
            actions_row,
        ]
        .width(Length::Fill),
    )
    .width(Length::Fixed(396.0))
    .style(styles::modal_card(p.clone()));

    let centered = container(mouse_area(card).on_press(Message::Noop))
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .style(styles::modal_backdrop());

    mouse_area(centered)
        .on_press(Message::ConfirmCancel)
        .into()
}

pub fn toast_hud(app: &HydraApp) -> Element<'_, Message> {
    let Some(ref toast) = app.toast else {
        return Space::new().into();
    };
    let p = &app.palette;

    let (icon_name, icon_color) = match toast.tone.as_str() {
        "success" => ("check", p.success),
        "warning" => ("shield", p.warning),
        "error" | "danger" => ("x", p.danger),
        _ => ("sparkles", p.accent),
    };

    let pill = button(
        row![
            app.icons.render_svg(icon_name, icon_color, 13.5),
            text(truncate_str(&toast.message, 64))
                .size(12.0)
                .color(p.text_primary)
                .font(Font {
                    weight: Weight::Medium,
                    ..Font::DEFAULT
                }),
        ]
        .spacing(7)
        .align_y(Alignment::Center),
    )
    .on_press(Message::DismissToast)
    .padding(Padding::from([6, 13]))
    .style({
        let p_clone = p.clone();
        let tone = toast.tone.clone();
        move |_, _| {
            let border = match tone.as_str() {
                "success" => with_alpha(p_clone.success, 0.36),
                "warning" => with_alpha(p_clone.warning, 0.38),
                "error" | "danger" => p_clone.danger_border,
                _ => p_clone.border_popover,
            };
            button::Style {
                background: Some(Background::Color(p_clone.surface_elevated)),
                text_color: p_clone.text_primary,
                border: Border {
                    color: border,
                    width: 1.0,
                    radius: Radius::from(999.0),
                },
                shadow: iced::Shadow {
                    color: Color::from_rgba(0.0, 0.0, 0.0, if p_clone.is_dark { 0.48 } else { 0.16 }),
                    offset: iced::Vector::new(0.0, 6.0),
                    blur_radius: 18.0,
                },
                snap: true,
            }
        }
    });

    container(pill)
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::End)
        .padding(Padding {
            top: 0.0,
            right: 0.0,
            bottom: 48.0,
            left: 0.0,
        })
        .into()
}

pub fn truncate_str(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}
