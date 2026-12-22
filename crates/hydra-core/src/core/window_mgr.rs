use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use tracing::debug;

use crate::core::events::{EventBus, HydraEvent};

fn now_millis() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

pub struct WindowManager {
    hydra_hwnd: AtomicIsize,
    previous_foreground_hwnd: AtomicIsize,
    suppress_auto_hide: AtomicBool,
    last_shown_ms: AtomicU64,
    events: Option<Arc<EventBus>>,
}

impl Default for WindowManager {
    fn default() -> Self {
        Self::new()
    }
}

impl WindowManager {
    pub fn new() -> Self {
        Self {
            hydra_hwnd: AtomicIsize::new(0),
            previous_foreground_hwnd: AtomicIsize::new(0),
            suppress_auto_hide: AtomicBool::new(false),
            last_shown_ms: AtomicU64::new(0),
            events: None,
        }
    }

    pub fn with_events(events: Arc<EventBus>) -> Self {
        Self {
            hydra_hwnd: AtomicIsize::new(0),
            previous_foreground_hwnd: AtomicIsize::new(0),
            suppress_auto_hide: AtomicBool::new(false),
            last_shown_ms: AtomicU64::new(0),
            events: Some(events),
        }
    }

    pub fn set_hydra_hwnd(&self, hwnd: isize) {
        self.hydra_hwnd.store(hwnd, Ordering::SeqCst);
    }

    pub fn hydra_hwnd(&self) -> isize {
        self.hydra_hwnd.load(Ordering::SeqCst)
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

    pub fn mark_shown(&self) {
        self.last_shown_ms.store(now_millis(), Ordering::SeqCst);
    }

    pub fn is_within_show_grace_period(&self) -> bool {
        let shown = self.last_shown_ms.load(Ordering::SeqCst);
        now_millis().saturating_sub(shown) < 220
    }

    pub fn capture_foreground_window(&self) {
        #[cfg(windows)]
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow;
            let fg = GetForegroundWindow();
            let raw = fg.0 as isize;
            let own = self.hydra_hwnd();
            if raw != 0 && raw != own {
                self.previous_foreground_hwnd.store(raw, Ordering::SeqCst);
                debug!("Captured previous foreground HWND: {raw}");
            }
        }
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
            use windows::Win32::UI::WindowsAndMessaging::{IsWindow, SetForegroundWindow};
            let hwnd = HWND(raw as *mut c_void);
            if IsWindow(hwnd).as_bool() {
                return SetForegroundWindow(hwnd).as_bool();
            }
        }
        false
    }

    /// Computes DPI-aware physical pixel `(x, y)` coordinates centered horizontally and
    /// ~20% down from the top of the monitor currently containing the mouse cursor.
    pub fn compute_cursor_monitor_pos(&self, width_px: i32, height_px: i32) -> Option<(i32, i32)> {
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
                return None;
            }
            let hmon = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
            let mut info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(hmon, &mut info).as_bool() {
                return None;
            }

            let work = info.rcWork;
            let work_w = work.right - work.left;
            let work_h = work.bottom - work.top;

            let x = work.left + (work_w - width_px) / 2;
            let desired_y = work.top + (work_h * 20) / 100;
            let max_y = (work.bottom - height_px).max(work.top);
            let y = desired_y.clamp(work.top, max_y);
            Some((x, y))
        }
        #[cfg(not(windows))]
        {
            let _ = (width_px, height_px);
            None
        }
    }

    /// Hides the Hydra window natively via Win32 `SW_HIDE` (if registered) and notifies
    /// the optional `EventBus` via `HydraEvent::HideRequested`.
    pub fn hide_launcher_native(&self, events: Option<&EventBus>) {
        #[cfg(windows)]
        {
            let raw = self.hydra_hwnd();
            if raw != 0 {
                unsafe {
                    use std::ffi::c_void;
                    use windows::Win32::Foundation::HWND;
                    use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
                    let _ = ShowWindow(HWND(raw as *mut c_void), SW_HIDE);
                }
            }
        }
        if let Some(bus) = events.or(self.events.as_deref()) {
            bus.emit(HydraEvent::HideRequested);
        }
    }

    /// Convenience hide called directly from providers (e.g. clipboard paste / window snap).
    pub fn hide_launcher(&self) {
        self.hide_launcher_native(None);
    }

    /// Returns `((r, g, b, a), mica_dark)` harmonized with each Hydra theme preset.
    pub fn acrylic_tint_for(
        theme: &str,
        theme_preset: &str,
        has_custom_bg: bool,
    ) -> ((u8, u8, u8, u8), bool) {
        let is_dark = match theme {
            "dark" => true,
            "light" => false,
            _ => Self::windows_prefers_dark_mode(),
        };

        match theme_preset {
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
        }
    }

    #[cfg(windows)]
    pub fn windows_prefers_dark_mode() -> bool {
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

    #[cfg(not(windows))]
    pub fn windows_prefers_dark_mode() -> bool {
        true
    }
}
