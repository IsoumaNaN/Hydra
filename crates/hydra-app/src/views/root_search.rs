use hydra_core::core::types::SearchScope;
use iced::widget::{column, container, scrollable};
use iced::{Element, Length, Padding};

use crate::state::{results_scroll_id, HydraApp, Message};
use crate::theme::styles;
use crate::views::components;

pub fn view(app: &HydraApp) -> Element<'_, Message> {
    let p = &app.palette;
    let header = components::search_header(
        SearchScope::Root,
        &app.query,
        false,
        None,
        &app.icons,
        p,
    );

    let calc_item_idx = app.calculator_item_index();
    let mut list_col = column![].spacing(1);

    if let Some(ref calc) = app.calculator {
        let calc_selected = match calc_item_idx {
            Some(idx) => app.selected_index == idx,
            None => app.results.is_empty(),
        };
        list_col = list_col.push(components::calculator_card(
            calc,
            calc_selected,
            &app.icons,
            p,
        ));
    }

    let visible_items: Vec<(usize, &hydra_core::core::types::SearchResultItem)> = app
        .results
        .iter()
        .enumerate()
        .filter(|(idx, _)| Some(*idx) != calc_item_idx)
        .collect();

    if visible_items.is_empty() && app.calculator.is_none() {
        let title = if app.query.trim().is_empty() {
            "Start typing to search".to_string()
        } else {
            format!("No results for \"{}\"", app.query.trim())
        };
        let empty = components::empty_state(
            "search",
            title,
            "Try an app name, math (250 * 1.08), or prefixes: f, cb, w, port, g",
            &app.icons,
            p,
        );
        return column![header, components::divider(p), empty]
            .width(Length::Fill)
            .height(Length::Fill)
            .into();
    }

    let mut last_category: Option<&str> = None;
    for (idx, item) in visible_items {
        if !item.category.is_empty() && last_category != Some(item.category.as_str()) {
            list_col = list_col.push(components::section_header(&item.category, p));
            last_category = Some(item.category.as_str());
        }
        list_col = list_col.push(components::result_row(
            item,
            idx,
            idx == app.selected_index,
            &app.icons,
            p,
        ));
    }

    let scroll = scrollable(container(list_col).padding(Padding {
        top: 2.0,
        right: 0.0,
        bottom: 8.0,
        left: 0.0,
    }))
    .id(results_scroll_id())
    .height(Length::Fill)
    .width(Length::Fill)
    .direction(scrollable::Direction::Vertical(
        scrollable::Scrollbar::new()
            .width(4)
            .scroller_width(4)
            .margin(2),
    ))
    .style(styles::thin_scrollable(p.clone()));

    column![header, components::divider(p), scroll]
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
