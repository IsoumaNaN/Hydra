use tokio::sync::broadcast;

use crate::core::types::{AppSettings, SearchScope};

#[derive(Debug, Clone)]
pub enum HydraEvent {
    Opened { scope: SearchScope },
    Navigate { scope: SearchScope },
    IndexUpdated,
    ClipboardUpdated,
    SettingsUpdated(AppSettings),
    Toast { message: String, tone: String },
    HideRequested,
    ShowRequested { scope: SearchScope },
    WindowStyleChanged(AppSettings),
}

pub struct EventBus {
    tx: broadcast::Sender<HydraEvent>,
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}

impl EventBus {
    pub fn new() -> Self {
        let (tx, _) = broadcast::channel(64);
        Self { tx }
    }

    pub fn emit(&self, event: HydraEvent) {
        let _ = self.tx.send(event);
    }

    pub fn subscribe(&self) -> broadcast::Receiver<HydraEvent> {
        self.tx.subscribe()
    }
}
