use std::fs;
use std::path::PathBuf;

use crate::core::types::AppSettings;

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            hotkey: "Alt+Space".to_string(),
            clipboard_hotkey: "Alt+Shift+V".to_string(),
            theme: "system".to_string(),
            backdrop: "acrylic".to_string(),
            launch_at_startup: false,
            indexed_folders: default_indexed_folders(),
            ignore_patterns: default_ignore_patterns(),
            clipboard_enabled: true,
            clipboard_max_items: 500,
            clipboard_excluded_apps: vec![
                "1Password".to_string(),
                "Bitwarden".to_string(),
                "KeePassXC".to_string(),
                "KeePass".to_string(),
            ],
            theme_preset: "default".to_string(),
            theme_effects: true,
            custom_accent: "#d88aa4".to_string(),
            custom_bg_image: None,
            custom_bg_opacity: 0.42,
            custom_bg_blur: 2,
            custom_bg_position: "right".to_string(),
            custom_effect: "sakura".to_string(),
        }
    }
}

pub fn default_indexed_folders() -> Vec<String> {
    let candidates = [
        dirs::desktop_dir(),
        dirs::document_dir(),
        dirs::download_dir(),
        dirs::picture_dir(),
        dirs::video_dir(),
        dirs::audio_dir(),
    ];

    let mut folders = Vec::new();
    for dir in candidates.into_iter().flatten() {
        if dir.exists() {
            let s = dir.to_string_lossy().to_string();
            if !folders.contains(&s) {
                folders.push(s);
            }
        }
    }
    folders
}

pub fn default_ignore_patterns() -> Vec<String> {
    vec![
        "node_modules".to_string(),
        ".git".to_string(),
        "target".to_string(),
        "dist".to_string(),
        "build".to_string(),
        ".venv".to_string(),
        "__pycache__".to_string(),
        ".cache".to_string(),
        "$RECYCLE.BIN".to_string(),
        "AppData\\Local\\Temp".to_string(),
    ]
}

#[derive(Debug, Clone)]
pub struct HydraPaths {
    pub data_dir: PathBuf,
    pub icons_dir: PathBuf,
    pub clipboard_dir: PathBuf,
    pub db_path: PathBuf,
    pub file_index_snapshot_path: PathBuf,
}

impl HydraPaths {
    pub fn resolve() -> Self {
        let base = dirs::data_local_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Hydra");
        Self::from_root(base)
    }

    pub fn from_root(data_dir: PathBuf) -> Self {
        let icons_dir = data_dir.join("icons");
        let clipboard_dir = data_dir.join("clipboard");
        let db_path = data_dir.join("hydra.db");
        let file_index_snapshot_path = data_dir.join("file_index.json");
        Self {
            data_dir,
            icons_dir,
            clipboard_dir,
            db_path,
            file_index_snapshot_path,
        }
    }

    pub fn ensure_dirs(&self) -> std::io::Result<()> {
        fs::create_dir_all(&self.data_dir)?;
        fs::create_dir_all(&self.icons_dir)?;
        fs::create_dir_all(&self.clipboard_dir)?;
        Ok(())
    }
}
