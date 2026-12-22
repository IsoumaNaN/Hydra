use chrono::{DateTime, Local, Utc};
use hydra_core::core::types::{ExecuteActionRequest, FilePreview, SearchResultItem, SearchScope};
use iced::border::Radius;
use iced::font::{Font, Weight};
use iced::widget::{button, column, container, image, row, scrollable, text, Space};
use iced::{Alignment, Background, Border, ContentFit, Element, Length, Padding};

use crate::state::{
    extract_file_path, file_extension, is_folder_item, results_scroll_id, FileFilter, HydraApp,
    Message,
};
use crate::theme::{styles, ThemePalette};
use crate::views::components;

pub fn view<'a>(app: &'a HydraApp) -> Element<'a, Message> {
    let p = &app.palette;

    let mut filter_pills = row![].spacing(3).align_y(Alignment::Center);
    for &filter in FileFilter::ALL {
        let active = app.file_filter == filter;
        filter_pills = filter_pills.push(
            button(
                text(filter.label())
                    .size(11.0)
                    .font(Font {
                        weight: if active { Weight::Semibold } else { Weight::Medium },
                        ..Font::DEFAULT
                    }),
            )
            .on_press(Message::SetFileFilter(filter))
            .padding(Padding::from([4, 8]))
            .style(styles::filter_pill_button(p.clone(), active)),
        );
    }

    let filter_bar = container(filter_pills)
        .padding(Padding::from([2, 3]))
        .style(styles::tag_badge(p.clone()));

    let header = components::search_header(
        SearchScope::Files,
        &app.query,
        true,
        Some(filter_bar.into()),
        &app.icons,
        p,
    );

    let visible = app.visible_file_results();
    let selected_item = visible.get(app.selected_index).map(|(_, item)| *item);

    let left_pane: Element<'a, Message> = if visible.is_empty() {
        let title = if app.query.trim().is_empty() {
            "No indexed files found".to_string()
        } else {
            format!(
                "No {} match \"{}\"",
                if app.file_filter == FileFilter::All {
                    "files"
                } else {
                    app.file_filter.label()
                },
                app.query.trim()
            )
        };
        let hint = if app.query.trim().is_empty() {
            "Add folders or run Reindex in Settings (Ctrl+,)."
        } else {
            "Try another search term or switch back to the All filter."
        };
        components::empty_state("folder", title, hint, &app.icons, p)
    } else {
        let mut list_col = column![].spacing(1);
        for (list_idx, (_raw_idx, item)) in visible.iter().enumerate() {
            list_col = list_col.push(file_row(
                item,
                list_idx,
                list_idx == app.selected_index,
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

    let right_pane = preview_pane(app, selected_item, p);

    let split = row![
        container(left_pane)
            .width(Length::FillPortion(52))
            .height(Length::Fill),
        components::vertical_divider(p),
        container(right_pane)
            .width(Length::FillPortion(48))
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

fn file_row<'a>(
    item: &'a SearchResultItem,
    list_idx: usize,
    selected: bool,
    app: &'a HydraApp,
    p: &'a ThemePalette,
) -> Element<'a, Message> {
    let icon_el = app.icons.render_icon(&item.icon, p, 24.0);

    let mut text_col = column![components::highlighted_title(
        &item.title,
        &item.match_indices,
        p,
        13.0,
    )]
    .spacing(2)
    .width(Length::Fill);

    if let Some(ref sub) = item.subtitle {
        if !sub.is_empty() {
            text_col = text_col.push(
                text(components::truncate_str(sub, 42))
                    .size(11.0)
                    .color(p.text_muted)
                    .wrapping(text::Wrapping::None),
            );
        }
    }

    let mut right_meta = row![].spacing(5).align_y(Alignment::Center);
    if item.pinned {
        right_meta = right_meta.push(app.icons.render_svg("pin", p.accent, 11.5));
    }

    let badge = if is_folder_item(item) {
        "DIR".to_string()
    } else {
        file_extension(&item.title).to_ascii_uppercase()
    };

    if !badge.is_empty() {
        let badge_color = if selected {
            p.accent_strong
        } else {
            p.text_muted
        };
        let badge_box = container(
            text(components::truncate_str(&badge, 6))
                .size(9.5)
                .color(badge_color)
                .font(Font {
                    weight: Weight::Semibold,
                    ..Font::DEFAULT
                }),
        )
        .padding(Padding::from([2, 5]));
        let styled_badge = if selected {
            badge_box.style(styles::scope_pill(p.clone()))
        } else {
            badge_box.style(styles::tag_badge(p.clone()))
        };
        right_meta = right_meta.push(styled_badge);
    }

    let content = row![
        icon_el,
        container(text_col).width(Length::Fill).clip(true),
        right_meta,
    ]
    .spacing(9)
    .align_y(Alignment::Center)
    .width(Length::Fill);

    let on_press = if selected {
        Message::ExecutePrimary
    } else {
        Message::SelectIndex(list_idx)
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
    selected: Option<&'a SearchResultItem>,
    p: &'a ThemePalette,
) -> Element<'a, Message> {
    let Some(item) = selected else {
        return container(components::empty_state(
            "file",
            "No file selected",
            "Pick an indexed file or folder to inspect its live preview.",
            &app.icons,
            p,
        ))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(styles::preview_pane(p.clone()))
        .into();
    };

    let full_path = app
        .file_preview
        .as_ref()
        .map(|pr| pr.path.clone())
        .unwrap_or_else(|| extract_file_path(item));

    // Quick action toolbar for selected file
    let open_btn = button(
        row![
            app.icons.render_svg("external-link", p.accent_strong, 11.5),
            text("Open")
                .size(11.0)
                .color(p.accent_strong)
                .font(Font {
                    weight: Weight::Medium,
                    ..Font::DEFAULT
                }),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .on_press(Message::ExecutePrimary)
    .padding(Padding::from([4, 8]))
    .style(styles::primary_button(p.clone()));

    let folder_req = find_action_request(item, "open_folder", &full_path);
    let folder_btn = button(
        row![
            app.icons.render_svg("folder", p.text_secondary, 11.5),
            text("Folder").size(11.0).color(p.text_secondary),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .on_press(Message::ExecuteAction(Box::new(folder_req)))
    .padding(Padding::from([4, 7]))
    .style(styles::ghost_button(p.clone()));

    let copy_req = find_action_request(item, "copy_path", &full_path);
    let copy_btn = button(
        row![
            app.icons.render_svg("copy", p.text_secondary, 11.5),
            text("Copy Path").size(11.0).color(p.text_secondary),
        ]
        .spacing(4)
        .align_y(Alignment::Center),
    )
    .on_press(Message::ExecuteAction(Box::new(copy_req)))
    .padding(Padding::from([4, 7]))
    .style(styles::ghost_button(p.clone()));

    let header = container(
        column![
            row![
                app.icons.render_icon(&item.icon, p, 20.0),
                text(components::truncate_str(&item.title, 28))
                    .size(12.5)
                    .color(p.text_primary)
                    .font(Font {
                        weight: Weight::Semibold,
                        ..Font::DEFAULT
                    })
                    .wrapping(text::Wrapping::None)
                    .width(Length::Fill),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
            row![open_btn, folder_btn, copy_btn]
                .spacing(5)
                .align_y(Alignment::Center),
        ]
        .spacing(7),
    )
    .width(Length::Fill)
    .padding(Padding::from([9, 10]));

    let body: Element<'a, Message> = if app.file_preview_loading {
        container(
            row![
                app.icons.render_svg("refresh-cw", p.text_muted, 14.0),
                text("Loading preview...")
                    .size(12.0)
                    .color(p.text_muted),
            ]
            .spacing(7)
            .align_y(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    } else if let Some(ref preview) = app.file_preview {
        render_preview_body(app, preview, p)
    } else {
        container(
            column![
                app.icons.render_svg("file", p.text_muted, 22.0),
                text("Preview unavailable")
                    .size(12.0)
                    .color(p.text_secondary),
            ]
            .spacing(6)
            .align_x(Alignment::Center),
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .align_x(Alignment::Center)
        .align_y(Alignment::Center)
        .into()
    };

    let metadata = render_metadata_table(app.file_preview.as_ref(), &full_path, p);

    container(
        column![
            header,
            components::divider(p),
            container(body)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(Padding::from([8, 10])),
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

fn render_preview_body<'a>(
    app: &'a HydraApp,
    preview: &'a FilePreview,
    p: &'a ThemePalette,
) -> Element<'a, Message> {
    match preview.preview_kind.as_str() {
        "text" => {
            let snippet = preview.text_snippet.as_deref().unwrap_or("");
            let mut col = column![].spacing(6).width(Length::Fill);

            if preview.size_bytes >= 8192 {
                let badge = container(
                    text("Showing first 8 KB")
                        .size(10.0)
                        .color(p.accent_strong)
                        .font(Font {
                            weight: Weight::Medium,
                            ..Font::DEFAULT
                        }),
                )
                .padding(Padding::from([2, 6]))
                .style(styles::scope_pill(p.clone()));
                col = col.push(
                    row![
                        app.icons.render_svg("file-code", p.text_muted, 11.5),
                        text("Text preview").size(10.5).color(p.text_muted),
                        Space::new().width(Length::Fill),
                        badge,
                    ]
                    .spacing(5)
                    .align_y(Alignment::Center),
                );
            }

            let content_el: Element<'a, Message> = if snippet.is_empty() {
                text("(Empty file)")
                    .size(11.5)
                    .color(p.text_muted)
                    .font(Font::MONOSPACE)
                    .into()
            } else {
                text(snippet)
                    .size(11.5)
                    .color(p.text_primary)
                    .font(Font::MONOSPACE)
                    .into()
            };

            let code_box = container(
                scrollable(container(content_el).padding(Padding::from([6, 8])))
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

            col.push(code_box).height(Length::Fill).into()
        }
        "image" => {
            let handle = preview
                .image_url
                .as_deref()
                .and_then(|u| app.icons.get_image_handle(u))
                .or_else(|| app.icons.get_image_handle(&preview.path));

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

            let frame_bg = p.icon_well;
            let border_c = p.border_subtle;
            container(inner)
                .width(Length::Fill)
                .height(Length::Fill)
                .padding(8)
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(frame_bg)),
                    border: Border {
                        color: border_c,
                        width: 1.0,
                        radius: Radius::from(8.0),
                    },
                    ..container::Style::default()
                })
                .into()
        }
        "directory" => {
            let count_label = match preview.child_count {
                Some(n) if n >= 1000 => "1,000+ items".to_string(),
                Some(1) => "1 item".to_string(),
                Some(n) => format!("{n} items"),
                None => "Directory".to_string(),
            };

            let icon_well = container(app.icons.render_svg("folder", p.accent, 24.0))
                .width(Length::Fixed(48.0))
                .height(Length::Fixed(48.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(styles::scope_pill(p.clone()));

            let pill = container(
                text(count_label)
                    .size(11.5)
                    .color(p.text_secondary)
                    .font(Font {
                        weight: Weight::Medium,
                        ..Font::DEFAULT
                    }),
            )
            .padding(Padding::from([3, 10]))
            .style(styles::tag_badge(p.clone()));

            container(
                column![
                    icon_well,
                    text(components::truncate_str(&preview.name, 30))
                        .size(13.0)
                        .color(p.text_primary)
                        .font(Font {
                            weight: Weight::Semibold,
                            ..Font::DEFAULT
                        }),
                    pill,
                ]
                .spacing(8)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(styles::card_box(p.clone()))
            .into()
        }
        _ => {
            let icon_well = container(app.icons.render_svg("file", p.text_secondary, 22.0))
                .width(Length::Fixed(44.0))
                .height(Length::Fixed(44.0))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(styles::icon_well(p.clone()));

            container(
                column![
                    icon_well,
                    text(components::truncate_str(&preview.name, 30))
                        .size(12.5)
                        .color(p.text_primary)
                        .font(Font {
                            weight: Weight::Semibold,
                            ..Font::DEFAULT
                        }),
                    text("Press Enter to open with default application")
                        .size(11.0)
                        .color(p.text_muted),
                ]
                .spacing(7)
                .align_x(Alignment::Center),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .align_x(Alignment::Center)
            .align_y(Alignment::Center)
            .style(styles::card_box(p.clone()))
            .into()
        }
    }
}

fn render_metadata_table<'a>(
    preview: Option<&'a FilePreview>,
    full_path: &str,
    p: &'a ThemePalette,
) -> Element<'a, Message> {
    let type_label = match preview {
        Some(pr) if pr.is_dir => "Folder".to_string(),
        Some(pr) => match pr.extension.as_deref() {
            Some(ext) if !ext.is_empty() => format!("{} File", ext.to_ascii_uppercase()),
            _ => "File".to_string(),
        },
        None => "—".to_string(),
    };

    let size_label = match preview {
        Some(pr) if pr.is_dir => match pr.child_count {
            Some(n) => format!("{n} items"),
            None => "—".to_string(),
        },
        Some(pr) => format_bytes(pr.size_bytes),
        None => "—".to_string(),
    };

    let modified_label = preview
        .filter(|pr| pr.modified_at > 0)
        .map(|pr| format_timestamp(pr.modified_at))
        .unwrap_or_else(|| "—".to_string());

    container(
        column![
            meta_row("Type", type_label, false, p),
            meta_row("Size", size_label, false, p),
            meta_row("Modified", modified_label, false, p),
            meta_row("Path", components::truncate_str(full_path, 42), true, p),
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
    mono: bool,
    p: &'a ThemePalette,
) -> Element<'a, Message> {
    row![
        text(label)
            .size(11.0)
            .color(p.text_muted)
            .width(Length::Fixed(58.0)),
        text(value)
            .size(if mono { 10.5 } else { 11.0 })
            .color(p.text_secondary)
            .font(if mono { Font::MONOSPACE } else { Font::DEFAULT })
            .wrapping(text::Wrapping::None)
            .width(Length::Fill),
    ]
    .spacing(6)
    .align_y(Alignment::Center)
    .into()
}

fn find_action_request(
    item: &SearchResultItem,
    action_id: &str,
    fallback_path: &str,
) -> ExecuteActionRequest {
    if let Some(act) = item.actions.iter().find(|a| a.id == action_id) {
        return ExecuteActionRequest {
            provider_id: item.provider_id.clone(),
            item_id: item.id.clone(),
            action_id: act.id.clone(),
            payload: act.payload.clone(),
        };
    }
    ExecuteActionRequest {
        provider_id: item.provider_id.clone(),
        item_id: item.id.clone(),
        action_id: action_id.to_string(),
        payload: Some(serde_json::json!({ "path": fallback_path })),
    }
}

fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes == 0 {
        return "0 B".to_string();
    }
    let mut val = bytes as f64;
    let mut unit_idx = 0;
    while val >= 1024.0 && unit_idx + 1 < UNITS.len() {
        val /= 1024.0;
        unit_idx += 1;
    }
    if unit_idx == 0 || val >= 100.0 {
        format!("{} {}", val.round() as u64, UNITS[unit_idx])
    } else {
        format!("{val:.1} {}", UNITS[unit_idx])
    }
}

fn format_timestamp(ts: i64) -> String {
    let dt = if ts > 1_000_000_000_000 {
        DateTime::<Utc>::from_timestamp_millis(ts)
    } else {
        DateTime::<Utc>::from_timestamp(ts, 0)
    };
    match dt {
        Some(utc) => utc
            .with_timezone(&Local)
            .format("%Y-%m-%d %H:%M")
            .to_string(),
        None => "—".to_string(),
    }
}
