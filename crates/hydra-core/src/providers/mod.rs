pub mod apps;
pub mod calculator;
pub mod clipboard;
pub mod dev_tools;
pub mod files;
pub mod system;
pub mod web;
pub mod windows;

use std::sync::Arc;

use crate::core::config::HydraPaths;
use crate::core::db::Database;
use crate::core::engine::SearchEngine;
use crate::core::events::EventBus;
use crate::core::icons::IconCache;
use crate::core::types::AppSettings;

pub use apps::AppProvider;
pub use calculator::CalculatorProvider;
pub use clipboard::ClipboardProvider;
pub use dev_tools::DevToolsProvider;
pub use files::FileProvider;
pub use system::SystemProvider;
pub use web::WebProvider;
pub use windows::WindowProvider;

/// Holds concrete `Arc<Provider>` handles so `HydraRuntime` and lifecycle hooks can invoke
/// provider-specific methods directly without trait downcasting.
pub struct ProviderBundle {
    pub apps: Arc<AppProvider>,
    pub files: Arc<FileProvider>,
    pub calculator: Arc<CalculatorProvider>,
    pub clipboard: Arc<ClipboardProvider>,
    pub windows: Arc<WindowProvider>,
    pub system: Arc<SystemProvider>,
    pub web: Arc<WebProvider>,
    pub dev_tools: Arc<DevToolsProvider>,
}

impl ProviderBundle {
    pub fn new(
        db: Arc<Database>,
        icons: Arc<IconCache>,
        paths: HydraPaths,
        settings: AppSettings,
    ) -> Self {
        Self {
            apps: Arc::new(AppProvider::new(icons.clone())),
            files: Arc::new(FileProvider::new(paths, settings.clone())),
            calculator: Arc::new(CalculatorProvider::new()),
            clipboard: Arc::new(ClipboardProvider::new(db.clone(), icons.clone(), settings)),
            windows: Arc::new(WindowProvider::new(icons)),
            system: Arc::new(SystemProvider::new()),
            web: Arc::new(WebProvider::new(db)),
            dev_tools: Arc::new(DevToolsProvider::new()),
        }
    }

    pub fn register_all(&self, engine: &mut SearchEngine) {
        engine.register_provider(self.calculator.clone());
        engine.register_provider(self.apps.clone());
        engine.register_provider(self.windows.clone());
        engine.register_provider(self.files.clone());
        engine.register_provider(self.clipboard.clone());
        engine.register_provider(self.system.clone());
        engine.register_provider(self.dev_tools.clone());
        engine.register_provider(self.web.clone());
    }

    pub fn start_background_tasks(&self, events: Arc<EventBus>) {
        self.apps.start_background_tasks(events.clone());
        self.files.start_background_tasks(events.clone());
        self.clipboard.start_listener(events);
    }
}
