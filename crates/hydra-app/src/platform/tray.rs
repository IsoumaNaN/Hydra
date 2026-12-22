use tray_icon::menu::{Menu, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, TrayIcon, TrayIconBuilder};

use crate::platform::PlatformEvent;

pub const MENU_OPEN: &str = "tray_open";
pub const MENU_CLIPBOARD: &str = "tray_clipboard";
pub const MENU_SETTINGS: &str = "tray_settings";
pub const MENU_REINDEX: &str = "tray_reindex";
pub const MENU_QUIT: &str = "tray_quit";

const TRAY_ICON_PNG: &[u8] = include_bytes!("../../../../assets/icons/32x32.png");

pub fn create_tray_icon() -> Result<TrayIcon, String> {
    let img = image::load_from_memory(TRAY_ICON_PNG)
        .map_err(|e| format!("Failed to decode tray icon PNG: {e}"))?
        .into_rgba8();
    let (width, height) = img.dimensions();
    let icon = Icon::from_rgba(img.into_raw(), width, height)
        .map_err(|e| format!("Failed to build tray icon: {e}"))?;

    let open_item = MenuItem::with_id(MENU_OPEN, "Open Hydra", true, None);
    let clipboard_item = MenuItem::with_id(MENU_CLIPBOARD, "Clipboard History", true, None);
    let settings_item = MenuItem::with_id(MENU_SETTINGS, "Settings", true, None);
    let reindex_item = MenuItem::with_id(MENU_REINDEX, "Reindex Apps & Files", true, None);
    let quit_item = MenuItem::with_id(MENU_QUIT, "Quit", true, None);

    let menu = Menu::new();
    menu.append(&open_item)
        .map_err(|e| format!("Tray menu append error: {e}"))?;
    menu.append(&clipboard_item)
        .map_err(|e| format!("Tray menu append error: {e}"))?;
    menu.append(&settings_item)
        .map_err(|e| format!("Tray menu append error: {e}"))?;
    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| format!("Tray menu append error: {e}"))?;
    menu.append(&reindex_item)
        .map_err(|e| format!("Tray menu append error: {e}"))?;
    menu.append(&PredefinedMenuItem::separator())
        .map_err(|e| format!("Tray menu append error: {e}"))?;
    menu.append(&quit_item)
        .map_err(|e| format!("Tray menu append error: {e}"))?;

    TrayIconBuilder::new()
        .with_id("hydra-tray")
        .with_tooltip("Hydra Launcher")
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .build()
        .map_err(|e| format!("Failed to create tray icon: {e}"))
}

pub fn map_menu_event_id(id: &str) -> Option<PlatformEvent> {
    match id {
        MENU_OPEN => Some(PlatformEvent::ToggleLauncher),
        MENU_CLIPBOARD => Some(PlatformEvent::OpenClipboard),
        MENU_SETTINGS => Some(PlatformEvent::OpenSettings),
        MENU_REINDEX => Some(PlatformEvent::TriggerReindex),
        MENU_QUIT => Some(PlatformEvent::QuitRequested),
        _ => None,
    }
}
