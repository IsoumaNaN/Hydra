#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;

use hydra_core::core::icons::IconCache;
use hydra_core::core::types::{IconSource, SearchResultItem};
use iced::border::Radius;
use iced::widget::{container, image, svg, text};
use iced::{Alignment, Background, Border, Color, ContentFit, Element, Length, Theme};

use crate::theme::ThemePalette;

const MAX_CACHED_IMAGES: usize = 256;

const SVG_HEADER: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">"#;
const SVG_FOOTER: &str = "</svg>";

const LUCIDE_SVG_PATHS: &[(&str, &str)] = &[
    (
        "search",
        r#"<circle cx="11" cy="11" r="8"/><path d="m21 21-4.3-4.3"/>"#,
    ),
    (
        "folder",
        r#"<path d="M20 20a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z"/>"#,
    ),
    (
        "file",
        r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/>"#,
    ),
    (
        "file-text",
        r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="M10 9H8"/><path d="M16 13H8"/><path d="M16 17H8"/>"#,
    ),
    (
        "file-code",
        r#"<path d="M15 2H6a2 2 0 0 0-2 2v16a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V7Z"/><path d="M14 2v4a2 2 0 0 0 2 2h4"/><path d="m10 13-2 2 2 2"/><path d="m14 17 2-2-2-2"/>"#,
    ),
    (
        "image",
        r#"<rect width="18" height="18" x="3" y="3" rx="2" ry="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-3.086-3.086a2 2 0 0 0-2.828 0L6 21"/>"#,
    ),
    (
        "file-archive",
        r#"<rect width="20" height="5" x="2" y="3" rx="1"/><path d="M4 8v11a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V8"/><path d="M10 12h4"/>"#,
    ),
    (
        "calculator",
        r#"<rect width="16" height="20" x="4" y="2" rx="2"/><line x1="8" x2="16" y1="6" y2="6"/><line x1="16" x2="16" y1="14" y2="18"/><path d="M16 10h.01"/><path d="M12 10h.01"/><path d="M8 10h.01"/><path d="M12 14h.01"/><path d="M8 14h.01"/><path d="M12 18h.01"/><path d="M8 18h.01"/>"#,
    ),
    (
        "clipboard",
        r#"<rect width="8" height="4" x="8" y="2" rx="1" ry="1"/><path d="M16 4h2a2 2 0 0 1 2 2v14a2 2 0 0 1-2 2H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h2"/>"#,
    ),
    (
        "app-window",
        r#"<rect x="2" y="4" width="20" height="16" rx="2"/><path d="M10 4v4"/><path d="M2 8h20"/><path d="M6 4v4"/>"#,
    ),
    (
        "terminal",
        r#"<polyline points="4 17 10 11 4 5"/><line x1="12" x2="20" y1="19" y2="19"/>"#,
    ),
    (
        "cpu",
        r#"<rect width="16" height="16" x="4" y="4" rx="2"/><rect width="6" height="6" x="9" y="9" rx="1"/><path d="M15 2v2"/><path d="M15 20v2"/><path d="M2 15h2"/><path d="M2 9h2"/><path d="M20 15h2"/><path d="M20 9h2"/><path d="M9 2v2"/><path d="M9 20v2"/>"#,
    ),
    (
        "network",
        r#"<rect x="16" y="16" width="6" height="6" rx="1"/><rect x="2" y="16" width="6" height="6" rx="1"/><rect x="9" y="2" width="6" height="6" rx="1"/><path d="M5 16v-3a1 1 0 0 1 1-1h12a1 1 0 0 1 1 1v3"/><path d="M12 12V8"/>"#,
    ),
    (
        "globe",
        r#"<circle cx="12" cy="12" r="10"/><path d="M12 2a14.5 14.5 0 0 0 0 20 14.5 14.5 0 0 0 0-20"/><path d="M2 12h20"/>"#,
    ),
    (
        "github",
        r#"<path d="m18 16 4-4-4-4"/><path d="m6 8-4 4 4 4"/><path d="m14.5 4-5 16"/>"#,
    ),
    (
        "youtube",
        r#"<path d="m16 13 5.223 3.482a.5.5 0 0 0 .777-.416V7.87a.5.5 0 0 0-.752-.432L16 10.5"/><rect x="2" y="6" width="14" height="12" rx="2"/>"#,
    ),
    (
        "settings",
        r#"<path d="M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>"#,
    ),
    (
        "sparkles",
        r#"<path d="M9.937 15.5A2 2 0 0 0 8.5 14.063l-6.135-1.582a.5.5 0 0 1 0-.962L8.5 9.936A2 2 0 0 0 9.937 8.5l1.582-6.135a.5.5 0 0 1 .963 0L14.063 8.5A2 2 0 0 0 15.5 9.937l6.135 1.581a.5.5 0 0 1 0 .964L15.5 14.063a2 2 0 0 0-1.437 1.437l-1.582 6.135a.5.5 0 0 1-.963 0z"/><path d="M20 3v4"/><path d="M22 5h-4"/>"#,
    ),
    (
        "palette",
        r#"<circle cx="13.5" cy="6.5" r=".5" fill="currentColor"/><circle cx="17.5" cy="10.5" r=".5" fill="currentColor"/><circle cx="8.5" cy="7.5" r=".5" fill="currentColor"/><circle cx="6.5" cy="12.5" r=".5" fill="currentColor"/><path d="M12 2C6.5 2 2 6.5 2 12s4.5 10 10 10c.926 0 1.648-.746 1.648-1.688 0-.437-.18-.835-.437-1.125-.29-.289-.438-.652-.438-1.125a1.64 1.64 0 0 1 1.668-1.668h1.996c3.051 0 5.555-2.503 5.555-5.554C21.965 6.012 17.461 2 12 2z"/>"#,
    ),
    (
        "pin",
        r#"<path d="M12 17v5"/><path d="M9 10.76a2 2 0 0 1-1.11 1.79l-1.78.9A2 2 0 0 0 5 15.24V16a1 1 0 0 0 1 1h12a1 1 0 0 0 1-1v-.76a2 2 0 0 0-1.11-1.79l-1.78-.9A2 2 0 0 1 15 10.76V7a1 1 0 0 1 1-1 2 2 0 0 0 0-4H8a2 2 0 0 0 0 4 1 1 0 0 1 1 1z"/>"#,
    ),
    (
        "trash",
        r#"<path d="M3 6h18"/><path d="M19 6v14c0 1-1 2-2 2H7c-1 0-2-1-2-2V6"/><path d="M8 6V4c0-1 1-2 2-2h4c1 0 2 1 2 2v2"/><line x1="10" x2="10" y1="11" y2="17"/><line x1="14" x2="14" y1="11" y2="17"/>"#,
    ),
    (
        "copy",
        r#"<rect width="14" height="14" x="8" y="8" rx="2" ry="2"/><path d="M4 16c-1.1 0-2-.9-2-2V4c0-1.1.9-2 2-2h10c1.1 0 2 .9 2 2"/>"#,
    ),
    (
        "external-link",
        r#"<path d="M15 3h6v6"/><path d="M10 14 21 3"/><path d="M18 13v6a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V8a2 2 0 0 1 2-2h6"/>"#,
    ),
    (
        "power",
        r#"<path d="M12 2v10"/><path d="M18.4 6.6a9 9 0 1 1-12.77.04"/>"#,
    ),
    (
        "moon",
        r#"<path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/>"#,
    ),
    (
        "volume-2",
        r#"<path d="M11 4.702a.705.705 0 0 0-1.203-.498L6.413 7.587A1.4 1.4 0 0 1 5.416 8H3a1 1 0 0 0-1 1v6a1 1 0 0 0 1 1h2.416a1.4 1.4 0 0 1 .997.413l3.383 3.384A.705.705 0 0 0 11 19.298z"/><path d="M16 9a5 5 0 0 1 0 6"/><path d="M19.364 18.364a9 9 0 0 0 0-12.728"/>"#,
    ),
    (
        "refresh-cw",
        r#"<path d="M3 12a9 9 0 0 1 9-9 9.75 9.75 0 0 1 6.74 2.74L21 8"/><path d="M21 3v5h-5"/><path d="M21 12a9 9 0 0 1-9 9 9.75 9.75 0 0 1-6.74-2.74L3 16"/><path d="M8 16H3v5"/>"#,
    ),
    ("check", r#"<path d="M20 6 9 17l-5-5"/>"#),
    ("x", r#"<path d="M18 6 6 18"/><path d="m6 6 12 12"/>"#),
    ("chevron-left", r#"<path d="m15 18-6-6 6-6"/>"#),
    (
        "command",
        r#"<path d="M15 6v12a3 3 0 1 0 3-3H6a3 3 0 1 0 3 3V6a3 3 0 1 0-3 3h12a3 3 0 1 0-3-3"/>"#,
    ),
    (
        "shield",
        r#"<path d="M20 13c0 5-3.5 7.5-7.66 8.95a1 1 0 0 1-.67-.01C7.5 20.5 4 18 4 13V6a1 1 0 0 1 1-1c2 0 4.5-1.2 6.24-2.72a1.17 1.17 0 0 1 1.52 0C14.51 3.81 17 5 19 5a1 1 0 0 1 1 1z"/>"#,
    ),
    (
        "clock",
        r#"<circle cx="12" cy="12" r="10"/><polyline points="12 6 12 12 16 14"/>"#,
    ),
    (
        "hash",
        r#"<line x1="4" x2="20" y1="9" y2="9"/><line x1="4" x2="20" y1="15" y2="15"/><line x1="10" x2="8" y1="3" y2="21"/><line x1="16" x2="14" y1="3" y2="21"/>"#,
    ),
    (
        "key",
        r#"<path d="m15.5 7.5 2.3 2.3a1 1 0 0 0 1.4 0l2.1-2.1a1 1 0 0 0 0-1.4L19 4"/><path d="m21 2-9.6 9.6"/><circle cx="7.5" cy="15.5" r="5.5"/>"#,
    ),
    (
        "layers",
        r#"<path d="m12.83 2.18a2 2 0 0 0-1.66 0L2.6 6.08a1 1 0 0 0 0 1.83l8.58 3.91a2 2 0 0 0 1.66 0l8.58-3.9a1 1 0 0 0 0-1.83Z"/><path d="m22 17.65-9.17 4.16a2 2 0 0 1-1.66 0L2 17.65"/><path d="m22 12.65-9.17 4.16a2 2 0 0 1-1.66 0L2 12.65"/>"#,
    ),
    (
        "sliders",
        r#"<line x1="21" x2="14" y1="4" y2="4"/><line x1="10" x2="3" y1="4" y2="4"/><line x1="21" x2="12" y1="12" y2="12"/><line x1="8" x2="3" y1="12" y2="12"/><line x1="21" x2="16" y1="20" y2="20"/><line x1="12" x2="3" y1="20" y2="20"/><line x1="14" x2="14" y1="2" y2="6"/><line x1="8" x2="8" y1="10" y2="14"/><line x1="16" x2="16" y1="18" y2="22"/>"#,
    ),
    ("plus", r#"<path d="M5 12h14"/><path d="M12 5v14"/>"#),
    ("play", r#"<polygon points="6 3 20 12 6 21 6 3"/>"#),
    (
        "maximize",
        r#"<polyline points="15 3 21 3 21 9"/><polyline points="9 21 3 21 3 15"/><line x1="21" x2="14" y1="3" y2="10"/><line x1="3" x2="10" y1="21" y2="14"/>"#,
    ),
    (
        "layout",
        r#"<rect width="18" height="18" x="3" y="3" rx="2"/><path d="M3 9h18"/><path d="M9 21V9"/>"#,
    ),
];

fn normalize_icon_name(raw: &str) -> &'static str {
    let cleaned: String = raw
        .trim()
        .to_ascii_lowercase()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect();

    match cleaned.as_str() {
        "search" | "foldersearch" => "search",
        "folder" | "folderopen" => "folder",
        "file" => "file",
        "filetext" | "bookopen" | "list" => "file-text",
        "filecode" | "filejson" | "code" | "code2" | "braces" => "file-code",
        "image" | "fileimage" | "pipette" => "image",
        "filearchive" | "archive" | "package" | "harddrive" | "database" => "file-archive",
        "calculator" => "calculator",
        "clipboard" | "clipboardlist" => "clipboard",
        "appwindow" | "window" | "monitor" => "app-window",
        "terminal" => "terminal",
        "cpu" | "activity" | "server" => "cpu",
        "network" | "wifi" | "bluetooth" | "link" | "link2" | "unlink" => "network",
        "globe" | "home" => "globe",
        "github" => "github",
        "youtube" | "video" | "film" | "music" => "youtube",
        "settings" | "wrench" => "settings",
        "sparkles" | "star" | "zap" | "flame" => "sparkles",
        "palette" | "sun" => "palette",
        "pin" | "pinoff" => "pin",
        "trash" | "trash2" => "trash",
        "copy" => "copy",
        "externallink" | "arrowupright" | "arrowright" => "external-link",
        "power" | "logout" | "restart" | "rotateccw" => "power",
        "moon" => "moon",
        "volume2" | "volume1" | "volumex" => "volume-2",
        "refreshcw" | "refresh" => "refresh-cw",
        "check" | "checkcircle" | "checkcircle2" => "check",
        "x" | "xcircle" | "alertcircle" | "alerttriangle" | "shieldalert" => "x",
        "chevronleft" | "arrowleft" => "chevron-left",
        "command" | "keyboard" => "command",
        "shield" | "lock" => "shield",
        "clock" => "clock",
        "hash" => "hash",
        "key" => "key",
        "layers" => "layers",
        "sliders" => "sliders",
        "plus" => "plus",
        "play" => "play",
        "maximize" | "maximize2" | "minimize" | "minimize2" | "square" => "maximize",
        "layout" | "layoutgrid" | "layoutpanelleft" | "layoutpaneltop" => "layout",
        _ => "sparkles",
    }
}

pub fn resolve_icon_file(cache: &IconCache, icon: &IconSource) -> Option<PathBuf> {
    match icon {
        IconSource::CachedIcon(val) => cache.resolve_cached_icon_path(val),
        IconSource::ImageFile(val) => cache.resolve_file_url_to_path(val),
        _ => None,
    }
}

struct CachedWallpaper {
    key: String,
    handle: image::Handle,
    dims: Option<(u32, u32)>,
}

pub struct IconStore {
    icon_cache: Arc<IconCache>,
    images: HashMap<String, image::Handle>,
    lru_order: VecDeque<String>,
    wallpaper: Option<CachedWallpaper>,
    svgs: HashMap<&'static str, svg::Handle>,
}

impl IconStore {
    pub fn new(icon_cache: Arc<IconCache>) -> Self {
        let mut svgs = HashMap::with_capacity(LUCIDE_SVG_PATHS.len());
        for &(name, body) in LUCIDE_SVG_PATHS {
            let full_svg = format!("{SVG_HEADER}{body}{SVG_FOOTER}");
            svgs.insert(name, svg::Handle::from_memory(full_svg.into_bytes()));
        }
        Self {
            icon_cache,
            images: HashMap::new(),
            lru_order: VecDeque::new(),
            wallpaper: None,
            svgs,
        }
    }

    /// Loads or clears the dedicated non-evicting custom wallpaper slot, also reading
    /// image dimensions from the header so `views/mod.rs` can crop for `custom_bg_position`.
    pub fn set_wallpaper(&mut self, path: Option<&str>) {
        let Some(raw) = path.map(str::trim).filter(|s| !s.is_empty()) else {
            self.wallpaper = None;
            return;
        };
        if let Some(ref cur) = self.wallpaper {
            if cur.key == raw {
                return;
            }
        }
        let Some(resolved) = self.icon_cache.resolve_file_url_to_path(raw) else {
            self.wallpaper = None;
            return;
        };
        let Ok(bytes) = std::fs::read(&resolved) else {
            self.wallpaper = None;
            return;
        };
        if bytes.is_empty() {
            self.wallpaper = None;
            return;
        }
        let dims = ::image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()
            .ok()
            .and_then(|r| r.into_dimensions().ok());
        let handle = image::Handle::from_bytes(bytes);
        self.wallpaper = Some(CachedWallpaper {
            key: raw.to_string(),
            handle,
            dims,
        });
    }

    pub fn get_wallpaper(&self, path: &str) -> Option<(image::Handle, Option<(u32, u32)>)> {
        let trimmed = path.trim();
        let wp = self.wallpaper.as_ref()?;
        if wp.key == trimmed {
            Some((wp.handle.clone(), wp.dims))
        } else {
            None
        }
    }

    pub fn preload_icon(&mut self, icon: &IconSource) {
        match icon {
            IconSource::CachedIcon(val) => {
                if self.images.contains_key(val) {
                    self.touch_lru(val);
                    return;
                }
                if let Some(path) = self.icon_cache.resolve_cached_icon_path(val) {
                    self.insert_image_from_path(val.clone(), path);
                }
            }
            IconSource::ImageFile(val) => {
                self.preload_image_path(val);
            }
            _ => {}
        }
    }

    pub fn preload_items(&mut self, items: &[SearchResultItem]) {
        for item in items {
            self.preload_icon(&item.icon);
        }
    }

    pub fn preload_image_path(&mut self, path_or_url: &str) {
        let key = path_or_url.trim();
        if key.is_empty() {
            return;
        }
        if self.images.contains_key(key) {
            self.touch_lru(key);
            return;
        }
        if let Some(path) = self.icon_cache.resolve_file_url_to_path(key) {
            self.insert_image_from_path(key.to_string(), path);
        }
    }

    pub fn get_image_handle(&self, key: &str) -> Option<image::Handle> {
        let trimmed = key.trim();
        if let Some(wp) = self.wallpaper.as_ref() {
            if wp.key == trimmed {
                return Some(wp.handle.clone());
            }
        }
        self.images.get(trimmed).cloned()
    }

    pub fn svg_handle(&self, name: &str) -> svg::Handle {
        let canonical = normalize_icon_name(name);
        self.svgs
            .get(canonical)
            .or_else(|| self.svgs.get("sparkles"))
            .expect("sparkles fallback svg always registered")
            .clone()
    }

    pub fn render_svg<'a, M: 'a>(
        &self,
        name: &str,
        color: Color,
        size: f32,
    ) -> Element<'a, M> {
        let handle = self.svg_handle(name);
        svg(handle)
            .width(Length::Fixed(size))
            .height(Length::Fixed(size))
            .style(move |_theme: &Theme, _status| svg::Style { color: Some(color) })
            .into()
    }

    pub fn render_icon<'a, M: 'a>(
        &self,
        icon: &IconSource,
        palette: &ThemePalette,
        size: f32,
    ) -> Element<'a, M> {
        let well_bg = palette.icon_well;
        let radius = (size * 0.27).clamp(5.0, 9.0);

        match icon {
            IconSource::CachedIcon(val) | IconSource::ImageFile(val) => {
                if let Some(handle) = self.get_image_handle(val) {
                    return container(
                        image(handle)
                            .width(Length::Fixed(size))
                            .height(Length::Fixed(size))
                            .content_fit(ContentFit::Contain),
                    )
                    .width(Length::Fixed(size))
                    .height(Length::Fixed(size))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .into();
                }

                let fallback = if matches!(icon, IconSource::CachedIcon(_)) {
                    "app-window"
                } else {
                    "file"
                };
                let glyph = self.render_svg(fallback, palette.text_secondary, size * 0.58);
                container(glyph)
                    .width(Length::Fixed(size))
                    .height(Length::Fixed(size))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(well_bg)),
                        border: Border {
                            radius: Radius::from(radius),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    })
                    .into()
            }
            IconSource::Color(hex) => {
                let swatch = ThemePalette::parse_hex_color(hex).unwrap_or(palette.accent);
                let border_c = palette.border_popover;
                container(text(""))
                    .width(Length::Fixed(size))
                    .height(Length::Fixed(size))
                    .style(move |_| container::Style {
                        background: Some(Background::Color(swatch)),
                        border: Border {
                            color: border_c,
                            width: 1.0,
                            radius: Radius::from(radius),
                        },
                        ..container::Style::default()
                    })
                    .into()
            }
            IconSource::Emoji(glyph) => {
                let text_c = palette.text_primary;
                container(
                    text(glyph.clone())
                        .size((size * 0.58).max(11.0))
                        .color(text_c),
                )
                .width(Length::Fixed(size))
                .height(Length::Fixed(size))
                .align_x(Alignment::Center)
                .align_y(Alignment::Center)
                .style(move |_| container::Style {
                    background: Some(Background::Color(well_bg)),
                    border: Border {
                        radius: Radius::from(radius),
                        ..Border::default()
                    },
                    ..container::Style::default()
                })
                .into()
            }
            IconSource::Lucide(name) => {
                let glyph = self.render_svg(name, palette.accent, size * 0.58);
                container(glyph)
                    .width(Length::Fixed(size))
                    .height(Length::Fixed(size))
                    .align_x(Alignment::Center)
                    .align_y(Alignment::Center)
                    .style(move |_| container::Style {
                        background: Some(Background::Color(well_bg)),
                        border: Border {
                            radius: Radius::from(radius),
                            ..Border::default()
                        },
                        ..container::Style::default()
                    })
                    .into()
            }
        }
    }

    fn insert_image_from_path(&mut self, key: String, path: PathBuf) {
        if let Ok(bytes) = std::fs::read(&path) {
            if bytes.is_empty() {
                return;
            }
            let handle = image::Handle::from_bytes(bytes);
            self.images.insert(key.clone(), handle);
            self.lru_order.push_back(key);
            while self.images.len() > MAX_CACHED_IMAGES {
                if let Some(evicted) = self.lru_order.pop_front() {
                    self.images.remove(&evicted);
                } else {
                    break;
                }
            }
        }
    }

    fn touch_lru(&mut self, key: &str) {
        if let Some(pos) = self.lru_order.iter().position(|k| k == key) {
            if let Some(item) = self.lru_order.remove(pos) {
                self.lru_order.push_back(item);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn embedded_svg_catalog_covers_aliases() {
        assert!(LUCIDE_SVG_PATHS.len() >= 36);
        assert_eq!(normalize_icon_name("folder-search"), "search");
        assert_eq!(normalize_icon_name("file-archive"), "file-archive");
        assert_eq!(normalize_icon_name("GitHub"), "github");
        assert_eq!(normalize_icon_name("youtube"), "youtube");
        assert_eq!(normalize_icon_name("unknown-icon-xyz"), "sparkles");
    }

    #[test]
    fn dedicated_wallpaper_slot_reads_dimensions_and_survives_lru() {
        let dir = std::env::temp_dir().join(format!(
            "hydra-iconstore-test-{}",
            std::process::id()
        ));
        let _ = std::fs::create_dir_all(&dir);
        let cache = Arc::new(IconCache::new(dir.join("icons"), dir.join("clip")));
        let mut store = IconStore::new(Arc::clone(&cache));

        let img_path = dir.join("wallpaper.png");
        let buf = ::image::RgbaImage::from_pixel(120, 80, ::image::Rgba([40, 80, 120, 255]));
        buf.save(&img_path).expect("save test png");
        let path_str = img_path.to_string_lossy().to_string();

        store.set_wallpaper(Some(&path_str));
        let (_h, dims) = store
            .get_wallpaper(&path_str)
            .expect("wallpaper handle loaded");
        assert_eq!(dims, Some((120, 80)));
        assert!(store.get_image_handle(&path_str).is_some());

        store.set_wallpaper(None);
        assert!(store.get_wallpaper(&path_str).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
