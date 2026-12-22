pub mod core;
pub mod providers;

use std::sync::Arc;

use parking_lot::RwLock;
use tracing::error;

use crate::core::config::HydraPaths;
use crate::core::db::Database;
use crate::core::engine::SearchEngine;
use crate::core::events::{EventBus, HydraEvent};
use crate::core::icons::IconCache;
use crate::core::provider::{ExecutionContext, SearchContext};
use crate::core::types::{
    ActionOutcome, AppSettings, ClipboardEntry, ExecuteActionRequest, FilePreview, IndexStats,
    Quicklink, SearchRequest, SearchResponse,
};
use crate::core::window_mgr::WindowManager;
use crate::providers::ProviderBundle;

/// Pure-Rust runtime facade encapsulating Hydra's database, search engine, providers,
/// Win32 window state, and broadcast event bus (zero WebView/Tauri overhead).
pub struct HydraRuntime {
    pub paths: HydraPaths,
    pub db: Arc<Database>,
    pub icons: Arc<IconCache>,
    pub window_mgr: Arc<WindowManager>,
    pub events: Arc<EventBus>,
    pub settings: Arc<RwLock<AppSettings>>,
    pub providers: ProviderBundle,
    pub engine: Arc<SearchEngine>,
}

impl HydraRuntime {
    /// Boots Hydra using `%LOCALAPPDATA%\Hydra` storage directories and SQLite WAL DB.
    pub fn boot() -> Self {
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

        Self::from_parts(paths, db)
    }

    /// Boots Hydra against a custom root directory and database (useful for tests).
    pub fn from_parts(paths: HydraPaths, db: Arc<Database>) -> Self {
        let mut initial_settings = db.load_settings();
        initial_settings.sanitize();

        let events = Arc::new(EventBus::new());
        let icons = Arc::new(IconCache::new(
            paths.icons_dir.clone(),
            paths.clipboard_dir.clone(),
        ));
        let window_mgr = Arc::new(WindowManager::with_events(events.clone()));

        let providers = ProviderBundle::new(
            db.clone(),
            icons.clone(),
            paths.clone(),
            initial_settings.clone(),
        );

        let mut engine_inner = SearchEngine::new();
        providers.register_all(&mut engine_inner);
        let engine = Arc::new(engine_inner);

        Self {
            paths,
            db,
            icons,
            window_mgr,
            events,
            settings: Arc::new(RwLock::new(initial_settings)),
            providers,
            engine,
        }
    }

    /// Starts background app indexer, file indexer/watcher, and Win32 clipboard listener.
    pub fn start_background_tasks(&self) {
        self.providers.start_background_tasks(self.events.clone());
    }

    pub fn search_context(&self) -> SearchContext {
        SearchContext {
            db: self.db.clone(),
            settings: self.settings.read().clone(),
            icons: self.icons.clone(),
        }
    }

    pub fn execution_context(&self) -> ExecutionContext {
        ExecutionContext {
            db: self.db.clone(),
            settings: self.settings.read().clone(),
            shared_settings: Some(self.settings.clone()),
            icons: self.icons.clone(),
            window_mgr: self.window_mgr.clone(),
            events: self.events.clone(),
        }
    }

    pub fn search(&self, request: SearchRequest) -> SearchResponse {
        let ctx = self.search_context();
        self.engine.search(&request, &ctx)
    }

    pub fn execute_action(
        &self,
        request: ExecuteActionRequest,
    ) -> Result<ActionOutcome, String> {
        let ctx = self.execution_context();
        let outcome = self.engine.execute(&request, &ctx)?;
        if outcome.kind == "hide" {
            self.window_mgr.hide_launcher_native(Some(&self.events));
        }
        Ok(outcome)
    }

    pub fn get_settings(&self) -> AppSettings {
        self.settings.read().clone()
    }

    pub fn update_settings(&self, mut settings: AppSettings) -> Result<AppSettings, String> {
        settings.sanitize();
        let prev = self.settings.read().clone();

        self.db
            .save_settings(&settings)
            .map_err(|e| format!("Failed to persist settings: {e}"))?;

        *self.settings.write() = settings.clone();

        if prev.backdrop != settings.backdrop
            || prev.theme != settings.theme
            || prev.theme_preset != settings.theme_preset
            || prev.has_custom_bg_image() != settings.has_custom_bg_image()
        {
            self.events
                .emit(HydraEvent::WindowStyleChanged(settings.clone()));
        }

        if prev.indexed_folders != settings.indexed_folders
            || prev.ignore_patterns != settings.ignore_patterns
        {
            self.providers.files.update_config(
                settings.indexed_folders.clone(),
                settings.ignore_patterns.clone(),
                self.events.clone(),
            );
        }

        if prev.clipboard_enabled != settings.clipboard_enabled
            || prev.clipboard_max_items != settings.clipboard_max_items
            || prev.clipboard_excluded_apps != settings.clipboard_excluded_apps
        {
            self.providers.clipboard.update_config(
                settings.clipboard_enabled,
                settings.clipboard_max_items,
                settings.clipboard_excluded_apps.clone(),
            );
        }

        self.events
            .emit(HydraEvent::SettingsUpdated(settings.clone()));
        Ok(settings)
    }

    pub fn get_index_stats(&self) -> IndexStats {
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

    pub fn trigger_reindex(&self, target: &str) {
        match target {
            "apps" => self.providers.apps.trigger_reindex(self.events.clone()),
            "files" => self.providers.files.trigger_reindex(self.events.clone()),
            _ => {
                self.providers.apps.trigger_reindex(self.events.clone());
                self.providers.files.trigger_reindex(self.events.clone());
            }
        }
        self.events.emit(HydraEvent::IndexUpdated);
    }

    pub fn get_quicklinks(&self) -> Result<Vec<Quicklink>, String> {
        self.db.list_quicklinks().map_err(|e| e.to_string())
    }

    pub fn upsert_quicklink(&self, mut link: Quicklink) -> Result<Quicklink, String> {
        if link.name.trim().is_empty()
            || link.keyword.trim().is_empty()
            || link.url_template.trim().is_empty()
        {
            return Err("Quicklink name, keyword, and URL template are required".to_string());
        }
        if link.id.trim().is_empty() {
            link.id = format!("ql-{}", uuid::Uuid::new_v4());
        }
        link.keyword = link.keyword.trim().to_lowercase();
        link.name = link.name.trim().to_string();
        link.url_template = link.url_template.trim().to_string();

        self.db
            .upsert_quicklink(&link)
            .map_err(|e| e.to_string())?;
        self.providers.web.reload_quicklinks();
        Ok(link)
    }

    pub fn delete_quicklink(&self, id: &str) -> Result<(), String> {
        self.db.delete_quicklink(id).map_err(|e| e.to_string())?;
        self.providers.web.reload_quicklinks();
        Ok(())
    }

    pub fn get_clipboard_items(
        &self,
        query: Option<String>,
        filter: Option<String>,
        limit: Option<usize>,
    ) -> Result<Vec<ClipboardEntry>, String> {
        self.providers.clipboard.get_items(query, filter, limit)
    }

    pub fn clipboard_action(&self, id: i64, action: &str) -> Result<ActionOutcome, String> {
        let ctx = self.execution_context();
        let outcome = self.providers.clipboard.perform_action(id, action, &ctx)?;
        if outcome.kind == "hide" {
            self.window_mgr.hide_launcher_native(Some(&self.events));
        }
        Ok(outcome)
    }

    pub fn get_file_preview(&self, path: &str) -> Result<FilePreview, String> {
        self.providers.files.get_file_preview(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::types::SearchScope;
    use tempfile::tempdir;

    #[test]
    fn runtime_end_to_end_search_settings_and_events() {
        let dir = tempdir().unwrap();
        let paths = HydraPaths::from_root(dir.path().to_path_buf());
        paths.ensure_dirs().unwrap();
        let db = Arc::new(Database::open_in_memory().unwrap());
        let rt = HydraRuntime::from_parts(paths, db);

        let mut rx = rt.events.subscribe();

        // Calculator & theme search work directly via HydraRuntime
        let resp = rt.search(SearchRequest {
            query: "2 + 2".to_string(),
            scope: SearchScope::Root,
            limit: Some(10),
        });
        assert_eq!(resp.calculator.as_ref().map(|c| c.answer.as_str()), Some("4"));

        // Execute built-in theme switcher -> updates in-memory settings + emits events
        let out = rt
            .execute_action(ExecuteActionRequest {
                provider_id: "builtin".to_string(),
                item_id: "builtin:theme:tet".to_string(),
                action_id: "apply_theme".to_string(),
                payload: None,
            })
            .unwrap();
        assert_eq!(out.kind, "toast");
        assert_eq!(rt.get_settings().theme_preset, "tet");

        let ev1 = rx.try_recv().expect("SettingsUpdated event");
        assert!(matches!(ev1, HydraEvent::SettingsUpdated(s) if s.theme_preset == "tet"));
        let ev2 = rx.try_recv().expect("WindowStyleChanged event");
        assert!(matches!(ev2, HydraEvent::WindowStyleChanged(s) if s.theme_preset == "tet"));
    }
}
