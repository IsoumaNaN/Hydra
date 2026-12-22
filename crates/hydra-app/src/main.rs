#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod icons;
mod platform;
mod state;
mod theme;
mod views;

use std::sync::Arc;

use hydra_core::HydraRuntime;
use iced::{window, Size};
use tracing::info;

use crate::state::{HydraApp, LAUNCHER_HEIGHT, LAUNCHER_WIDTH};

fn main() -> iced::Result {
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .try_init();

    let Some(_instance_guard) = platform::acquire_single_instance() else {
        info!("Hydra is already running; exiting duplicate instance");
        return Ok(());
    };

    let runtime = Arc::new(HydraRuntime::boot());
    runtime.start_background_tasks();

    let settings = runtime.get_settings();
    let bridge = platform::start_platform_thread(&settings.hotkey, &settings.clipboard_hotkey);

    #[cfg(target_os = "windows")]
    let platform_specific = window::settings::PlatformSpecific {
        skip_taskbar: true,
        undecorated_shadow: false,
        corner_preference: window::settings::platform::CornerPreference::Round,
        ..Default::default()
    };
    #[cfg(not(target_os = "windows"))]
    let platform_specific = window::settings::PlatformSpecific::default();

    let boot_rt = Arc::clone(&runtime);
    let boot_bridge = bridge.clone();

    let result = iced::application(
        move || HydraApp::new(Arc::clone(&boot_rt), boot_bridge.clone()),
        HydraApp::update,
        HydraApp::view,
    )
    .title("Hydra")
    .subscription(HydraApp::subscription)
    .theme(HydraApp::iced_theme)
    .style(HydraApp::application_style)
    .exit_on_close_request(false)
    .window(window::Settings {
        size: Size::new(LAUNCHER_WIDTH, LAUNCHER_HEIGHT),
        resizable: false,
        decorations: false,
        transparent: true,
        level: window::Level::AlwaysOnTop,
        visible: true,
        platform_specific,
        ..window::Settings::default()
    })
    .run();

    bridge.shutdown();
    result
}
