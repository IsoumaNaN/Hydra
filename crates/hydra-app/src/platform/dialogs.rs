use std::sync::Arc;

use hydra_core::core::window_mgr::WindowManager;

struct AutoHideSuppressGuard(Arc<WindowManager>);

impl AutoHideSuppressGuard {
    fn new(window_mgr: Arc<WindowManager>) -> Self {
        window_mgr.set_suppress_auto_hide(true);
        Self(window_mgr)
    }
}

impl Drop for AutoHideSuppressGuard {
    fn drop(&mut self) {
        self.0.set_suppress_auto_hide(false);
    }
}

/// Opens a native OS folder picker while suppressing launcher auto-hide (RAII drop-safe).
pub async fn pick_folder(window_mgr: Arc<WindowManager>) -> Option<String> {
    let _guard = AutoHideSuppressGuard::new(window_mgr);
    rfd::AsyncFileDialog::new()
        .set_title("Select folder to index")
        .pick_folder()
        .await
        .map(|handle| handle.path().to_string_lossy().to_string())
}

/// Opens a native OS image/GIF picker while suppressing launcher auto-hide (RAII drop-safe).
pub async fn pick_image(window_mgr: Arc<WindowManager>) -> Option<String> {
    let _guard = AutoHideSuppressGuard::new(window_mgr);
    rfd::AsyncFileDialog::new()
        .set_title("Select background image or GIF")
        .add_filter("Images", &["png", "jpg", "jpeg", "webp", "gif", "bmp"])
        .pick_file()
        .await
        .map(|handle| handle.path().to_string_lossy().to_string())
}
