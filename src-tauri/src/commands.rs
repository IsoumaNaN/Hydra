use std::sync::Arc;

use parking_lot::RwLock;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt as AutostartExt;
use tauri_plugin_dialog::DialogExt;
use tracing::warn;

use crate::core::config::HydraPaths;
use crate::core::db::Database;
use crate::core::engine::SearchEngine;
use crate::core::icons::IconCache;
use crate::core::provider::{ExecutionContext, SearchContext};
use crate::core::types::{
    ActionOutcome, AppSettings, ClipboardEntry, ExecuteActionRequest, FilePreview, IndexStats,
    Quicklink, SearchRequest, SearchResponse,
};
use crate::core::window_mgr::WindowManager;
use crate::providers::ProviderBundle;
use crate::register_global_shortcuts;

pub struct AppState {
    pub paths: HydraPaths,
    pub db: Arc<Database>,
    pub icons: Arc<IconCache>,
    pub window_mgr: Arc<WindowManager>,
    pub providers: ProviderBundle,
    pub engine: Arc<SearchEngine>,
    pub settings: RwLock<AppSettings>,
}

impl AppState {
    pub fn search_context(&self) -> SearchContext {
        SearchContext {
            db: self.db.clone(),
            settings: self.settings.read().clone(),
            icons: self.icons.clone(),
        }
    }

    pub fn execution_context(&self, app_handle: Option<AppHandle>) -> ExecutionContext {
        ExecutionContext {
            db: self.db.clone(),
            settings: self.settings.read().clone(),
            icons: self.icons.clone(),
            window_mgr: self.window_mgr.clone(),
            app_handle,
        }
    }

    pub fn index_stats(&self) -> IndexStats {
        let app_ts = self.providers.apps.last_indexed_at();
        let file_ts = self.providers.files.last_indexed_at();
        let last_indexed_at = match (app_ts, file_ts) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        };
        IndexStats {
            app_count: self.providers.apps.app_count(),
            file_count: self.providers.files.file_count(),
            is_indexing: self.providers.apps.is_indexing() || self.providers.files.is_indexing(),
            last_indexed_at,
        }
    }
}

#[tauri::command]
pub fn search(state: State<'_, AppState>, request: SearchRequest) -> Result<SearchResponse, String> {
    let ctx = state.search_context();
    Ok(state.engine.search(&request, &ctx))
}

#[tauri::command]
pub fn execute_action(
    app: AppHandle,
    state: State<'_, AppState>,
    request: ExecuteActionRequest,
) -> Result<ActionOutcome, String> {
    let ctx = state.execution_context(Some(app.clone()));
    let outcome = state.engine.execute(&request, &ctx)?;
    if outcome.kind == "hide" {
        state.window_mgr.hide_launcher(&app);
    }
    Ok(outcome)
}

#[tauri::command]
pub fn hide_window(app: AppHandle, state: State<'_, AppState>) {
    state.window_mgr.hide_launcher(&app);
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> AppSettings {
    state.settings.read().clone()
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    mut settings: AppSettings,
) -> Result<AppSettings, String> {
    settings.sanitize();
    let prev = state.settings.read().clone();

    let shortcuts_changed =
        prev.hotkey != settings.hotkey || prev.clipboard_hotkey != settings.clipboard_hotkey;
    if shortcuts_changed {
        if let Err(err) = register_global_shortcuts(&app, &settings) {
            // Restore previous shortcuts best-effort so launcher stays reachable
            let _ = register_global_shortcuts(&app, &prev);
            return Err(err);
        }
    }

    state
        .db
        .save_settings(&settings)
        .map_err(|e| format!("Failed to persist settings: {e}"))?;

    *state.settings.write() = settings.clone();

    if prev.backdrop != settings.backdrop
        || prev.theme != settings.theme
        || prev.theme_preset != settings.theme_preset
        || prev.has_custom_bg_image() != settings.has_custom_bg_image()
    {
        if let Some(window) = app.get_webview_window("main") {
            WindowManager::apply_window_style(
                &window,
                &settings.backdrop,
                &settings.theme,
                &settings.theme_preset,
                settings.has_custom_bg_image(),
            );
        }
    }

    if prev.launch_at_startup != settings.launch_at_startup {
        let autolaunch = app.autolaunch();
        let res = if settings.launch_at_startup {
            autolaunch.enable()
        } else {
            autolaunch.disable()
        };
        if let Err(e) = res {
            warn!("Failed to update autostart setting: {e}");
        }
    }

    if prev.indexed_folders != settings.indexed_folders
        || prev.ignore_patterns != settings.ignore_patterns
    {
        state.providers.files.update_config(
            settings.indexed_folders.clone(),
            settings.ignore_patterns.clone(),
            Some(app.clone()),
        );
    }

    if prev.clipboard_enabled != settings.clipboard_enabled
        || prev.clipboard_max_items != settings.clipboard_max_items
        || prev.clipboard_excluded_apps != settings.clipboard_excluded_apps
    {
        state.providers.clipboard.update_config(
            settings.clipboard_enabled,
            settings.clipboard_max_items,
            settings.clipboard_excluded_apps.clone(),
        );
    }

    let _ = app.emit("hydra:settings-updated", &settings);

    Ok(settings)
}

#[tauri::command]
pub fn get_index_stats(state: State<'_, AppState>) -> IndexStats {
    state.index_stats()
}

#[tauri::command]
pub fn trigger_reindex(
    app: AppHandle,
    state: State<'_, AppState>,
    target: Option<String>,
) -> Result<(), String> {
    match target.as_deref().unwrap_or("all") {
        "apps" => state.providers.apps.trigger_reindex(Some(app.clone())),
        "files" => state.providers.files.trigger_reindex(Some(app.clone())),
        _ => {
            state.providers.apps.trigger_reindex(Some(app.clone()));
            state.providers.files.trigger_reindex(Some(app.clone()));
        }
    }
    let _ = app.emit("hydra:index-updated", state.index_stats());
    Ok(())
}

#[tauri::command]
pub fn get_quicklinks(state: State<'_, AppState>) -> Result<Vec<Quicklink>, String> {
    state.db.list_quicklinks().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn upsert_quicklink(
    state: State<'_, AppState>,
    mut link: Quicklink,
) -> Result<Quicklink, String> {
    if link.name.trim().is_empty() || link.keyword.trim().is_empty() || link.url_template.trim().is_empty() {
        return Err("Quicklink name, keyword, and URL template are required".to_string());
    }
    if link.id.trim().is_empty() {
        link.id = format!("ql-{}", uuid::Uuid::new_v4());
    }
    link.keyword = link.keyword.trim().to_lowercase();
    link.name = link.name.trim().to_string();
    link.url_template = link.url_template.trim().to_string();

    state
        .db
        .upsert_quicklink(&link)
        .map_err(|e| e.to_string())?;
    state.providers.web.reload_quicklinks();
    Ok(link)
}

#[tauri::command]
pub fn delete_quicklink(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state
        .db
        .delete_quicklink(&id)
        .map_err(|e| e.to_string())?;
    state.providers.web.reload_quicklinks();
    Ok(())
}

#[tauri::command]
pub fn get_clipboard_items(
    state: State<'_, AppState>,
    query: Option<String>,
    filter: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<ClipboardEntry>, String> {
    state.providers.clipboard.get_items(query, filter, limit)
}

#[tauri::command]
pub fn clipboard_action(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
    action: String,
) -> Result<ActionOutcome, String> {
    let ctx = state.execution_context(Some(app.clone()));
    let outcome = state.providers.clipboard.perform_action(id, &action, &ctx)?;
    if outcome.kind == "hide" {
        state.window_mgr.hide_launcher(&app);
    }
    Ok(outcome)
}

#[tauri::command]
pub fn get_file_preview(state: State<'_, AppState>, path: String) -> Result<FilePreview, String> {
    state.providers.files.get_file_preview(&path)
}

#[tauri::command]
pub async fn pick_folder(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    state.window_mgr.set_suppress_auto_hide(true);
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog().file().pick_folder(move |folder| {
        let _ = tx.send(folder);
    });

    let picked = rx
        .await
        .ok()
        .flatten()
        .and_then(|fp| fp.into_path().ok())
        .map(|p| p.to_string_lossy().to_string());

    state.window_mgr.set_suppress_auto_hide(false);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_focus();
    }

    Ok(picked)
}

#[tauri::command]
pub async fn pick_image(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<Option<String>, String> {
    state.window_mgr.set_suppress_auto_hide(true);
    let (tx, rx) = tokio::sync::oneshot::channel();
    app.dialog()
        .file()
        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
        .pick_file(move |file| {
            let _ = tx.send(file);
        });

    let picked = rx
        .await
        .ok()
        .flatten()
        .and_then(|fp| fp.into_path().ok())
        .map(|p| p.to_string_lossy().to_string());

    state.window_mgr.set_suppress_auto_hide(false);
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_focus();
    }

    Ok(picked)
}
