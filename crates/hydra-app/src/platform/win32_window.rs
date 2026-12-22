use hydra_core::core::types::AppSettings;
use hydra_core::core::window_mgr::WindowManager;
use raw_window_handle::RawWindowHandle;
use tracing::warn;

/// Extracts the Win32 `HWND` as an `isize` from an `iced::Window`.
pub fn extract_hwnd(win: &dyn iced::Window) -> Option<isize> {
    #[cfg(windows)]
    {
        match win.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
            _ => None,
        }
    }
    #[cfg(not(windows))]
    {
        let _ = win;
        None
    }
}

/// Applies official Windows 11 22H2+ DWM System Backdrop (`DWMSBT_TRANSIENTWINDOW` Acrylic,
/// `DWMSBT_MAINWINDOW` Mica, or `DWMSBT_NONE` Solid), `DwmExtendFrameIntoClientArea`,
/// `DWMWA_USE_IMMERSIVE_DARK_MODE`, and native `DWMWCP_ROUND` rounded corners.
pub fn apply_window_style(win: &dyn iced::Window, settings: &AppSettings) {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use std::mem::size_of;
        use windows::Win32::Foundation::{BOOL, HWND};
        use windows::Win32::Graphics::Dwm::{
            DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMSBT_NONE,
            DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE,
            DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND, DWM_SYSTEMBACKDROP_TYPE,
            DWM_WINDOW_CORNER_PREFERENCE,
        };
        use windows::Win32::UI::Controls::MARGINS;

        let (_, is_dark) = WindowManager::acrylic_tint_for(
            &settings.theme,
            &settings.theme_preset,
            settings.has_custom_bg_image(),
        );

        let Some(raw_hwnd) = extract_hwnd(win) else {
            return;
        };

        let (margins, backdrop_type): (MARGINS, DWM_SYSTEMBACKDROP_TYPE) =
            match settings.backdrop.as_str() {
                "mica" => (
                    MARGINS {
                        cxLeftWidth: -1,
                        cxRightWidth: -1,
                        cyTopHeight: -1,
                        cyBottomHeight: -1,
                    },
                    DWMSBT_MAINWINDOW,
                ),
                "solid" => (
                    MARGINS {
                        cxLeftWidth: 0,
                        cxRightWidth: 0,
                        cyTopHeight: 0,
                        cyBottomHeight: 0,
                    },
                    DWMSBT_NONE,
                ),
                _ => (
                    MARGINS {
                        cxLeftWidth: -1,
                        cxRightWidth: -1,
                        cyTopHeight: -1,
                        cyBottomHeight: -1,
                    },
                    DWMSBT_TRANSIENTWINDOW,
                ),
            };

        unsafe {
            let hwnd = HWND(raw_hwnd as *mut c_void);

            if let Err(e) = DwmExtendFrameIntoClientArea(hwnd, &margins) {
                warn!("DwmExtendFrameIntoClientArea failed: {e}");
            }

            let dark_val = BOOL(i32::from(is_dark));
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_USE_IMMERSIVE_DARK_MODE,
                &dark_val as *const BOOL as *const c_void,
                size_of::<BOOL>() as u32,
            );

            let corner: DWM_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const DWM_WINDOW_CORNER_PREFERENCE as *const c_void,
                size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
            );

            if let Err(e) = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &backdrop_type as *const DWM_SYSTEMBACKDROP_TYPE as *const c_void,
                size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
            ) {
                warn!("DwmSetWindowAttribute(DWMWA_SYSTEMBACKDROP_TYPE) failed: {e}");
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (win, settings);
    }
}

/// Captures previous foreground window (when currently hidden), positions Hydra centered
/// horizontally and ~20% down from the top of the cursor's active monitor (DPI-aware),
/// shows and focuses the native window, and returns logical `(x, y)` coordinates.
pub fn prepare_show_on_cursor_monitor(
    win: &dyn iced::Window,
    window_mgr: &WindowManager,
    logical_w: f32,
    logical_h: f32,
) -> Option<(f32, f32)> {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::HiDpi::GetDpiForWindow;
        use windows::Win32::UI::WindowsAndMessaging::{
            IsWindowVisible, SetWindowPos, ShowWindow, HWND_TOPMOST, SWP_NOACTIVATE, SWP_NOSIZE,
            SW_SHOW,
        };

        let raw_hwnd = extract_hwnd(win)?;
        window_mgr.set_hydra_hwnd(raw_hwnd);

        unsafe {
            let hwnd = HWND(raw_hwnd as *mut c_void);

            if !IsWindowVisible(hwnd).as_bool() {
                window_mgr.capture_foreground_window();
            }

            let dpi = GetDpiForWindow(hwnd);
            let scale = if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 };

            let phys_w = (logical_w * scale).round() as i32;
            let phys_h = (logical_h * scale).round() as i32;

            let logical_pos =
                if let Some((phys_x, phys_y)) = window_mgr.compute_cursor_monitor_pos(phys_w, phys_h)
                {
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        phys_x,
                        phys_y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                    Some((phys_x as f32 / scale, phys_y as f32 / scale))
                } else {
                    None
                };

            let _ = ShowWindow(hwnd, SW_SHOW);
            force_foreground_hwnd(hwnd);
            window_mgr.mark_shown();

            logical_pos
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (win, window_mgr, logical_w, logical_h);
        None
    }
}

/// Hides the native Hydra window immediately via Win32 `SW_HIDE`.
pub fn hide_window_native(win: &dyn iced::Window, window_mgr: &WindowManager) {
    #[cfg(windows)]
    {
        if let Some(raw_hwnd) = extract_hwnd(win) {
            window_mgr.set_hydra_hwnd(raw_hwnd);
            unsafe {
                use std::ffi::c_void;
                use windows::Win32::Foundation::HWND;
                use windows::Win32::UI::WindowsAndMessaging::{ShowWindow, SW_HIDE};
                let _ = ShowWindow(HWND(raw_hwnd as *mut c_void), SW_HIDE);
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = (win, window_mgr);
    }
}

/// Returns whether the native Win32 window is currently visible.
pub fn is_window_visible_native(win: &dyn iced::Window) -> bool {
    #[cfg(windows)]
    {
        let Some(raw_hwnd) = extract_hwnd(win) else {
            return false;
        };
        unsafe {
            use std::ffi::c_void;
            use windows::Win32::Foundation::HWND;
            use windows::Win32::UI::WindowsAndMessaging::IsWindowVisible;
            IsWindowVisible(HWND(raw_hwnd as *mut c_void)).as_bool()
        }
    }
    #[cfg(not(windows))]
    {
        let _ = win;
        false
    }
}

#[cfg(windows)]
unsafe fn force_foreground_hwnd(hwnd: windows::Win32::Foundation::HWND) {
    use windows::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
    use windows::Win32::UI::WindowsAndMessaging::{
        BringWindowToTop, GetForegroundWindow, GetWindowThreadProcessId, IsIconic,
        SetForegroundWindow, ShowWindow, SW_RESTORE, SW_SHOW,
    };

    if IsIconic(hwnd).as_bool() {
        let _ = ShowWindow(hwnd, SW_RESTORE);
    }
    if SetForegroundWindow(hwnd).as_bool() {
        return;
    }

    let fg = GetForegroundWindow();
    if fg.0.is_null() {
        let _ = BringWindowToTop(hwnd);
        return;
    }

    let fg_tid = GetWindowThreadProcessId(fg, None);
    let our_tid = GetCurrentThreadId();
    let attached = fg_tid != 0 && fg_tid != our_tid && AttachThreadInput(our_tid, fg_tid, true).as_bool();

    let _ = ShowWindow(hwnd, SW_SHOW);
    let _ = BringWindowToTop(hwnd);
    let _ = SetForegroundWindow(hwnd);

    if attached {
        let _ = AttachThreadInput(our_tid, fg_tid, false);
    }
}
