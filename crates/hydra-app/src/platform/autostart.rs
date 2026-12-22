use auto_launch::{AutoLaunch, AutoLaunchBuilder};

fn build_auto_launch() -> Result<AutoLaunch, String> {
    let exe = std::env::current_exe()
        .map_err(|e| format!("Failed to resolve current executable path: {e}"))?;
    let exe_str = exe.to_string_lossy().to_string();

    AutoLaunchBuilder::new()
        .set_app_name("Hydra")
        .set_app_path(&exe_str)
        .build()
        .map_err(|e| format!("Failed to initialize AutoLaunch: {e}"))
}

pub fn sync_autostart(enabled: bool) -> Result<(), String> {
    let al = build_auto_launch()?;
    if enabled {
        al.enable()
            .map_err(|e| format!("Failed to enable autostart: {e}"))
    } else if al.is_enabled().unwrap_or(false) {
        al.disable()
            .map_err(|e| format!("Failed to disable autostart: {e}"))
    } else {
        Ok(())
    }
}

pub fn is_autostart_enabled() -> bool {
    build_auto_launch()
        .and_then(|al| al.is_enabled().map_err(|e| e.to_string()))
        .unwrap_or(false)
}
