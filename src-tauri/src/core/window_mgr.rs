use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, Position, WebviewWindow};
use tracing::{debug, warn};

use crate::core::types::SearchScope;

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub struct WindowManager {
    previous_foreground_hwnd: AtomicIsize,
    suppress_auto_hide: AtomicBool,
    last_shown_ms: AtomicU64,
}

impl Default for WindowManager {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowManager {
    pub fn new() -> Self {
        Self {
            previous_foreground_hwnd: AtomicIsize::new(0),
            suppress_auto_hide: AtomicBool::new(false),
            last_shown_ms: AtomicU64::new(0),
        }
    }

    pub fn previous_foreground_hwnd(&self) -> isize {
        self.previous_foreground_hwnd.load(Ordering::SeqCst)
    }

    pub fn set_suppress_auto_hide(&self, suppress: bool) {
        self.suppress_auto_hide.store(suppress, Ordering::SeqCst);
    }

    pub fn is_auto_hide_suppressed(&self) -> bool {
        self.suppress_auto_hide.load(Ordering::SeqCst)
    }

    pub fn is_within_show_grace_period(&self) -> bool {
        let shown = self.last_shown_ms.load(Ordering::SeqCst);
        now_millis().saturating_sub(shown) < 220
    }

    pub fn capture_foreground_window(&self, hydra_hwnd: Option<isize>) {
        #[cfg(windows)]
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
            let fg = GetForegroundWindow();
            let raw = fg.0 as isize;
            if raw != 0 && hydra_hwnd != Some(raw) {
                self.previous_foreground_hwnd.store(raw, Ordering::SeqCst);
                debug!("Captured previous foreground HWND: {raw}");
            }
        }
        #[cfg(not(windows))]
        let _ = hydra_hwnd;
    }

    /// Restores focus to the window that was active before Hydra opened.
    /// Used by Clipboard Auto-Paste and Window Snapping.
    pub fn restore_previous_foreground(&self) -> bool {
        let raw = self.previous_foreground_hwnd.load(Ordering::SeqCst);
        if raw == 0 {
            return false;
        }
        #[cfg(windows)]
        unsafe {
            use std::ffi::c_void;
            use windows::Win32::Foundation::HWND;
            use windows::Win32::UI::WindowsAndMessaging::{
                IsWindow, SetForegroundWindow,
            };
            let hwnd = HWND(raw as *mut c_void);
            if IsWindow(hwnd).as_bool() {
                return SetForegroundWindow(hwnd).as_bool();
            }
        }
        false
    }

    /// Positions the launcher horizontally centered and ~20% down from the top
    /// of the monitor currently containing the mouse cursor (DPI-aware physical pixels).
    pub fn position_on_cursor_monitor(&self, window: &WebviewWindow) {
        #[cfg(windows)]
        unsafe {
            use std::mem::size_of;
            use windows::Win32::Foundation::POINT;
            use windows::Win32::Graphics::Gdi::{
                GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST,
            };
            use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_err() {
                return;
            }
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(hmon, &mut info).as_bool() {
                return;
            }

            let work = info.rcWork;
            let work_w = work.right - work.left;
            let work_h = work.bottom - work.top;

            let scale = window.scale_factor().unwrap_or(1.0);
            let (win_w, win_h) = match window.outer_size() {
                Ok(sz) if sz.width > 0 && sz.height > 0 => (sz.width as i32, sz.height as i32),
                _ => ((750.0 * scale).round() as i32, (490.0 * scale).round() as i32),
            };

            let x = work.left + (work_w - win_w) / 2;
            let desired_y = work.top + (work_h * 20) / 100;
            let max_y = (work.bottom - win_h).max(work.top);
            let y = desired_y.clamp(work.top, max_y);

            if let Err(e) = window.set_position(Position::Physical(PhysicalPosition::new(x, y))) {
                warn!("Failed to position Hydra window: {e}");
            }
        }
        #[cfg(not(windows))]
        let _ = window;
    }

    pub fn show_launcher(&self, app: &AppHandle, scope: Option<SearchScope>) {
        let Some(window) = app.get_webview_window("main") else {
            warn!("Main window not found when attempting to show launcher");
            return;
        };

        let hydra_hwnd = Self::extract_hwnd(&window);
        self.capture_foreground_window(hydra_hwnd);
        self.position_on_cursor_monitor(&window);
        self.last_shown_ms.store(now_millis(), Ordering::SeqCst);

        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();

        let opened_scope = scope.unwrap_or(SearchScope::Root);
        let _ = app.emit(
            "hydra:opened",
            serde_json::json!({ "scope": opened_scope }),
        );
    }

    pub fn hide_launcher(&self, app: &AppHandle) {
        if let Some(window) = app.get_webview_window("main") {
            let _ = window.hide();
        }
    }

    pub fn toggle_launcher(&self, app: &AppHandle, scope: Option<SearchScope>) {
        let Some(window) = app.get_webview_window("main") else {
            return;
        };

        let is_visible = window.is_visible().unwrap_or(false);
        let is_focused = window.is_focused().unwrap_or(false);

        if is_visible && is_focused && matches!(scope, None | Some(SearchScope::Root)) {
            self.hide_launcher(app);
        } else {
            self.show_launcher(app, scope);
        }
    }

    pub fn apply_window_style(
        window: &WebviewWindow,
        backdrop: &str,
        theme: &str,
        theme_preset: &str,
        has_custom_bg: bool,
    ) {
        #[cfg(windows)]
        {
            use std::ffi::c_void;
            use std::mem::size_of;
            use windows::Win32::Foundation::HWND;
            use windows::Win32::Graphics::Dwm::{
                DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
                DWM_WINDOW_CORNER_PREFERENCE,
            };

            if let Some(raw_hwnd) = Self::extract_hwnd(window) {
                unsafe {
                    let hwnd = HWND(raw_hwnd as *mut c_void);
                    let pref: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
                    let _ = DwmSetWindowAttribute(
                        hwnd,
                        DWMWA_WINDOW_CORNER_PREFERENCE,
                        &pref as *const DWM_WINDOW_CORNER_PREFERENCE as *const c_void,
                        size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                    );
                }
            }

            let is_dark = match theme {
                "dark" => true,
                "light" => false,
                _ => Self::windows_prefers_dark_mode(),
            };

            let (acrylic_tint, mica_dark) = match theme_preset {
                "anime-waifu" => ((18, 21, 30, 182), true),
                "christmas" => ((14, 21, 21, 184), true),
                "tet" => ((26, 15, 16, 184), true),
                "sakura" => ((22, 19, 29, 184), true),
                "cyberpunk" => ((16, 20, 31, 186), true),
                "aurora" => ((16, 24, 32, 184), true),
                "forest" => ((19, 26, 22, 184), true),
                "custom" if has_custom_bg => ((15, 16, 22, 185), true),
                _ => {
                    let tint = if is_dark {
                        (18, 19, 24, 185)
                    } else {
                        (245, 247, 252, 190)
                    };
                    (tint, is_dark)
                }
            };

            let _ = window_vibrancy::clear_acrylic(window);
            let _ = window_vibrancy::clear_mica(window);

            match backdrop {
                "mica" => {
                    if let Err(e) = window_vibrancy::apply_mica(window, Some(mica_dark)) {
                        warn!("apply_mica failed (falling back to acrylic): {e}");
                        let _ = window_vibrancy::apply_acrylic(window, Some(acrylic_tint));
                    }
                }
                "solid" => {
                    // Vibrancy cleared; CSS renders opaque surface.
                }
                _ => {
                    // Default: acrylic
                    if let Err(e) = window_vibrancy::apply_acrylic(window, Some(acrylic_tint)) {
                        warn!("apply_acrylic failed: {e}");
                    }
                }
            }
        }
        #[cfg(not(windows))]
        {
            let _ = (window, backdrop, theme, theme_preset, has_custom_bg);
        }
    }

    fn extract_hwnd(window: &WebviewWindow) -> Option<isize> {
        #[cfg(windows)]
        {
            window.hwnd().ok().map(|h| h.0 as isize)
        }
        #[cfg(not(windows))]
        {
            let _ = window;
            None
        }
    }

    #[cfg(windows)]
    fn windows_prefers_dark_mode() -> bool {
        use std::ffi::c_void;
        use std::mem::size_of;
        use windows::core::w;
        use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

        unsafe {
            let mut val: u32 = 0;
            let mut size = size_of::<u32>() as u32;
            let status = RegGetValueW(
                HKEY_CURRENT_USER,
                w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"),
                w!("AppsUseLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut val as *mut u32 as *mut c_void),
                Some(&mut size),
            );
            if status.is_ok() {
                val == 0
            } else {
                true
            }
        }
    }
}
