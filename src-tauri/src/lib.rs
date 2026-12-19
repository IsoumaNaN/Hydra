pub mod commands;
pub mod core;
pub mod providers;

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use parking_lot::RwLock;
use tauri::http::{header, Response, StatusCode};
use tauri::image::Image;
use tauri::menu::{MenuBuilder, MenuItemBuilder};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tracing::{error, info, warn};

use crate::commands::AppState;
use crate::core::config::HydraPaths;
use crate::core::db::Database;
use crate::core::engine::SearchEngine;
use crate::core::icons::IconCache;
use crate::core::types::{AppSettings, SearchScope};
use crate::core::window_mgr::WindowManager;
use crate::providers::ProviderBundle;

pub fn register_global_shortcuts(app: &AppHandle, settings: &AppSettings) -> Result<(), String> {
    let gs = app.global_shortcut();
    if let Err(e) = gs.unregister_all() {
        warn!("Failed to clear existing global shortcuts: {e}");
    }

    let mut errors = Vec::new();

    let main_trimmed = settings.hotkey.trim();
    if !main_trimmed.is_empty() {
        match main_trimmed.parse::<Shortcut>() {
            Ok(sc) => {
                if let Err(e) = gs.register(sc) {
                    let msg = format!(
                        "Could not register main hotkey '{main_trimmed}': {e}"
                    );
                    warn!("{msg}");
                    errors.push(msg);
                } else {
                    info!("Registered main hotkey: {main_trimmed}");
                }
            }
            Err(e) => {
                let msg = format!("Invalid main hotkey '{main_trimmed}': {e}");
                warn!("{msg}");
                errors.push(msg);
            }
        }
    }

    let cb_trimmed = settings.clipboard_hotkey.trim();
    if !cb_trimmed.is_empty() && !cb_trimmed.eq_ignore_ascii_case(main_trimmed) {
        match cb_trimmed.parse::<Shortcut>() {
            Ok(sc) => {
                if let Err(e) = gs.register(sc) {
                    let msg = format!(
                        "Could not register clipboard hotkey '{cb_trimmed}': {e}"
                    );
                    warn!("{msg}");
                    errors.push(msg);
                } else {
                    info!("Registered clipboard hotkey: {cb_trimmed}");
                }
            }
            Err(e) => {
                let msg = format!("Invalid clipboard hotkey '{cb_trimmed}': {e}");
                warn!("{msg}");
                errors.push(msg);
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn setup_tray(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let open_item = MenuItemBuilder::with_id("tray_open", "Open Hydra").build(app)?;
    let clipboard_item =
        MenuItemBuilder::with_id("tray_clipboard", "Clipboard History").build(app)?;
    let settings_item = MenuItemBuilder::with_id("tray_settings", "Settings").build(app)?;
    let reindex_item =
        MenuItemBuilder::with_id("tray_reindex", "Reindex Apps & Files").build(app)?;
    let quit_item = MenuItemBuilder::with_id("tray_quit", "Quit").build(app)?;

    let menu = MenuBuilder::new(app)
        .item(&open_item)
        .item(&clipboard_item)
        .item(&settings_item)
        .separator()
        .item(&reindex_item)
        .separator()
        .item(&quit_item)
        .build()?;

    let icon = Image::from_bytes(include_bytes!("../icons/32x32.png"))?;

    TrayIconBuilder::with_id("hydra-tray")
        .icon(icon)
        .tooltip("Hydra Launcher")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let state = app.state::<AppState>();
            match event.id().as_ref() {
                "tray_open" => state.window_mgr.show_launcher(app, Some(SearchScope::Root)),
                "tray_clipboard" => {
                    state
                        .window_mgr
                        .show_launcher(app, Some(SearchScope::Clipboard));
                }
                "tray_settings" => {
                    state
                        .window_mgr
                        .show_launcher(app, Some(SearchScope::Settings));
                }
                "tray_reindex" => {
                    state.providers.apps.trigger_reindex(Some(app.clone()));
                    state.providers.files.trigger_reindex(Some(app.clone()));
                    let _ = app.emit(
                        "hydra:toast",
                        serde_json::json!({
                            "message": "Reindexing apps & files...",
                            "tone": "info"
                        }),
                    );
                }
                "tray_quit" => {
                    app.exit(0);
                }
                _ => {}
            }
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                let state = app.state::<AppState>();
                state.window_mgr.toggle_launcher(app, None);
            }
        })
        .build(app)?;

    Ok(())
}

fn build_not_found() -> Response<Vec<u8>> {
    Response::builder()
        .status(StatusCode::NOT_FOUND)
        .header(header::CONTENT_TYPE, "text/plain")
        .body(b"Not Found".to_vec())
        .expect("valid 404 response")
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    let paths = HydraPaths::resolve();
    if let Err(e) = paths.ensure_dirs() {
        error!("Failed to initialize Hydra data directories: {e}");
    }

    let db = Arc::new(Database::open(&paths.db_path).unwrap_or_else(|e| {
        error!(
            "Failed to open SQLite database at {:?}: {e}; falling back to in-memory DB",
            paths.db_path
        );
        Database::open_in_memory().expect("in-memory SQLite fallback")
    }));

    let initial_settings = db.load_settings();
    let icons = Arc::new(IconCache::new(
        paths.icons_dir.clone(),
        paths.clipboard_dir.clone(),
    ));
    let window_mgr = Arc::new(WindowManager::new());

    let providers = ProviderBundle::new(
        db.clone(),
        icons.clone(),
        paths.clone(),
        initial_settings.clone(),
    );

    let mut engine_inner = SearchEngine::new();
    providers.register_all(&mut engine_inner);
    let engine = Arc::new(engine_inner);

    let state = AppState {
        paths,
        db,
        icons: icons.clone(),
        window_mgr,
        providers,
        engine,
        settings: RwLock::new(initial_settings),
    };

    let icons_for_icon_proto = icons.clone();
    let icons_for_file_proto = icons;

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            let state = app.state::<AppState>();
            state.window_mgr.show_launcher(app, None);
        }))
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let state = app.state::<AppState>();
                    let settings = state.settings.read().clone();
                    if let Ok(main_sc) = settings.hotkey.trim().parse::<Shortcut>() {
                        if shortcut == &main_sc {
                            state.window_mgr.toggle_launcher(app, None);
                            return;
                        }
                    }
                    if let Ok(cb_sc) = settings.clipboard_hotkey.trim().parse::<Shortcut>() {
                        if shortcut == &cb_sc {
                            state
                                .window_mgr
                                .toggle_launcher(app, Some(SearchScope::Clipboard));
                        }
                    }
                })
                .build(),
        )
        .register_uri_scheme_protocol("hydra-icon", move |_ctx, request| {
            let raw_name = request.uri().path().trim_start_matches('/');
            let Some(file_path) = icons_for_icon_proto.resolve_icon_file(raw_name) else {
                return build_not_found();
            };
            match fs::read(&file_path) {
                Ok(bytes) => Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, "image/png")
                    .header(header::CACHE_CONTROL, "public, max-age=86400")
                    .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                    .body(bytes)
                    .unwrap_or_else(|_| build_not_found()),
                Err(_) => build_not_found(),
            }
        })
        .register_uri_scheme_protocol("hydra-file", move |_ctx, request| {
            let raw_path = if let Some(query) = request.uri().query() {
                query
                    .split('&')
                    .find_map(|pair| pair.strip_prefix("path="))
                    .unwrap_or_else(|| request.uri().path().trim_start_matches('/'))
            } else {
                request.uri().path().trim_start_matches('/')
            };

            let Some((file_path, mime)) = icons_for_file_proto.resolve_safe_image_file(raw_path)
            else {
                return build_not_found();
            };
            match fs::read(&file_path) {
                Ok(bytes) => Response::builder()
                    .status(StatusCode::OK)
                    .header(header::CONTENT_TYPE, mime)
                    .header(header::CACHE_CONTROL, "private, max-age=3600")
                    .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*")
                    .body(bytes)
                    .unwrap_or_else(|_| build_not_found()),
                Err(_) => build_not_found(),
            }
        })
        .manage(state)
        .setup(|app| {
            let handle = app.handle().clone();
            let state = app.state::<AppState>();
            let settings = state.settings.read().clone();

            if let Some(window) = app.get_webview_window("main") {
                WindowManager::apply_window_style(
                    &window,
                    &settings.backdrop,
                    &settings.theme,
                    &settings.theme_preset,
                    settings.has_custom_bg_image(),
                );

                let win_handle = handle.clone();
                let win_clone = window.clone();
                window.on_window_event(move |event| match event {
                    WindowEvent::Focused(false) => {
                        let app_ref = win_handle.clone();
                        let win_ref = win_clone.clone();
                        tauri::async_runtime::spawn(async move {
                            tokio::time::sleep(Duration::from_millis(60)).await;
                            let state = app_ref.state::<AppState>();
                            if state.window_mgr.is_auto_hide_suppressed()
                                || state.window_mgr.is_within_show_grace_period()
                            {
                                return;
                            }
                            if !win_ref.is_focused().unwrap_or(false) {
                                let _ = win_ref.hide();
                            }
                        });
                    }
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                    _ => {}
                });
            }

            if let Err(e) = setup_tray(&handle) {
                error!("Failed to initialize system tray: {e}");
            }

            if let Err(msg) = register_global_shortcuts(&handle, &settings) {
                warn!("Shortcut conflict during startup: {msg}");
                let _ = handle.emit(
                    "hydra:toast",
                    serde_json::json!({
                        "message": format!("{msg}. Change it in Settings."),
                        "tone": "warning"
                    }),
                );
            }

            state.providers.start_background_tasks(Some(handle));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::search,
            commands::execute_action,
            commands::hide_window,
            commands::get_settings,
            commands::update_settings,
            commands::get_index_stats,
            commands::trigger_reindex,
            commands::get_quicklinks,
            commands::upsert_quicklink,
            commands::delete_quicklink,
            commands::get_clipboard_items,
            commands::clipboard_action,
            commands::get_file_preview,
            commands::pick_folder,
            commands::pick_image,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Hydra");
}
