pub mod clipboard;
pub mod components;
pub mod file_search;
pub mod processes;
pub mod root_search;
pub mod settings;
pub mod windows_view;

use hydra_core::core::types::SearchScope;
use iced::widget::{column, container, image, stack, Space};
use iced::{ContentFit, Element, Length, Rectangle};

use crate::state::{HydraApp, Message, LAUNCHER_HEIGHT, LAUNCHER_WIDTH};
use crate::theme::{preset_artwork_handle, styles};

/// Bundled artworks (`anime-waifu`, `christmas`, `tet`) are 1344×756 with the subject framed
/// on the right. Cropping to 750:490 anchored right (`x = 187, y = 0, w = 1157, h = 756`)
/// ensures the right-hand subject is never clipped when scaling into the 750×490 shell.
const BUNDLED_ARTWORK_RIGHT_CROP: Rectangle<u32> = Rectangle {
    x: 187,
    y: 0,
    width: 1157,
    height: 756,
};

fn compute_wallpaper_crop(
    img_w: u32,
    img_h: u32,
    position: &str,
) -> Option<Rectangle<u32>> {
    if img_w == 0 || img_h == 0 {
        return None;
    }
    let target_aspect = LAUNCHER_WIDTH / LAUNCHER_HEIGHT;
    let img_aspect = (img_w as f32) / (img_h as f32);

    if (img_aspect - target_aspect).abs() < 0.01 {
        return None;
    }

    if img_aspect > target_aspect {
        let crop_w = ((img_h as f32) * target_aspect)
            .round()
            .clamp(1.0, img_w as f32) as u32;
        let max_x = img_w.saturating_sub(crop_w);
        let x = match position {
            "left" => 0,
            "right" => max_x,
            _ => max_x / 2,
        };
        Some(Rectangle {
            x,
            y: 0,
            width: crop_w,
            height: img_h,
        })
    } else {
        let crop_h = ((img_w as f32) / target_aspect)
            .round()
            .clamp(1.0, img_h as f32) as u32;
        let max_y = img_h.saturating_sub(crop_h);
        let y = match position {
            "top" => 0,
            _ => max_y / 2,
        };
        Some(Rectangle {
            x: 0,
            y,
            width: img_w,
            height: crop_h,
        })
    }
}

pub fn view(app: &HydraApp) -> Element<'_, Message> {
    let p = app.palette.clone();
    let preset = app.settings.theme_preset.as_str();

    // 1. Base layered backdrop (artwork + scrim OR subtle atmospheric wash)
    let mut layers: Vec<Element<'_, Message>> = Vec::with_capacity(6);

    // Base translucent shell surface behind artwork so solid/acrylic tint harmonizes
    layers.push(
        container(Space::new().width(Length::Fill).height(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(styles::shell_frame(p.clone()))
            .into(),
    );

    if preset == "custom" {
        if let Some(ref bg_path) = app.settings.custom_bg_image {
            if let Some((handle, dims)) = app.icons.get_wallpaper(bg_path) {
                let mut bg_img = image(handle)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover)
                    .border_radius(8.0_f32)
                    .opacity(app.settings.custom_bg_opacity.clamp(0.0, 1.0));
                if let Some((w, h)) = dims {
                    if let Some(region) =
                        compute_wallpaper_crop(w, h, &app.settings.custom_bg_position)
                    {
                        bg_img = bg_img.crop(region);
                    }
                }
                layers.push(
                    container(bg_img)
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .clip(true)
                        .into(),
                );
                layers.push(
                    container(Space::new().width(Length::Fill).height(Length::Fill))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(styles::artwork_scrim(p.clone()))
                        .into(),
                );
            } else {
                layers.push(
                    container(Space::new().width(Length::Fill).height(Length::Fill))
                        .width(Length::Fill)
                        .height(Length::Fill)
                        .style(styles::ambient_wash(p.clone()))
                        .into(),
                );
            }
        } else {
            layers.push(
                container(Space::new().width(Length::Fill).height(Length::Fill))
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .style(styles::ambient_wash(p.clone()))
                    .into(),
            );
        }
    } else if let Some(handle) = preset_artwork_handle(preset) {
        layers.push(
            container(
                image(handle)
                    .width(Length::Fill)
                    .height(Length::Fill)
                    .content_fit(ContentFit::Cover)
                    .crop(BUNDLED_ARTWORK_RIGHT_CROP)
                    .border_radius(8.0_f32)
                    .opacity(0.58_f32),
            )
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .into(),
        );
        layers.push(
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(styles::artwork_scrim(p.clone()))
                .into(),
        );
    } else if preset != "default" {
        layers.push(
            container(Space::new().width(Length::Fill).height(Length::Fill))
                .width(Length::Fill)
                .height(Length::Fill)
                .style(styles::ambient_wash(p.clone()))
                .into(),
        );
    }

    // 2. Ambient particles canvas (zero work when disabled)
    if app.particles.is_active() {
        layers.push(app.particles.view());
    }

    // 3. Foreground active view + FooterBar inside hairline-bordered shell container
    let active_content: Element<'_, Message> = match app.current_scope() {
        SearchScope::Root => root_search::view(app),
        SearchScope::Files => file_search::view(app),
        SearchScope::Clipboard => clipboard::view(app),
        SearchScope::Windows => windows_view::view(app),
        SearchScope::Processes => processes::view(app),
        SearchScope::Settings => settings::view(app),
    };

    let foreground = column![
        container(active_content)
            .width(Length::Fill)
            .height(Length::Fill),
        components::divider(&p),
        components::footer_bar(app),
    ]
    .width(Length::Fill)
    .height(Length::Fill);

    // Outer shell border frame wrapping the foreground (transparent background so artwork shows)
    let border_color = p.border_shell;
    let text_color = p.text_primary;
    layers.push(
        container(foreground)
            .width(Length::Fill)
            .height(Length::Fill)
            .clip(true)
            .style(move |_| iced::widget::container::Style {
                text_color: Some(text_color),
                background: None,
                border: iced::Border {
                    color: border_color,
                    width: 1.0,
                    radius: iced::border::Radius::from(8.0),
                },
                ..iced::widget::container::Style::default()
            })
            .into(),
    );

    // 4. Actions Overlay (Ctrl+K)
    if app.actions_open {
        layers.push(components::actions_overlay(app));
    }

    // 5. Confirmation Modal
    if app.confirm_dialog.is_some() {
        layers.push(components::confirm_modal(app));
    }

    // 6. Toast HUD
    if app.toast.is_some() {
        layers.push(components::toast_hud(app));
    }

    stack(layers)
        .width(Length::Fill)
        .height(Length::Fill)
        .into()
}
