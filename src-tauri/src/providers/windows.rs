use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;

use parking_lot::RwLock;
use serde_json::json;

use crate::core::icons::IconCache;
use crate::core::provider::{
    fuzzy_match, ExecutionContext, SearchContext, SearchProvider, SearchQuery,
};
use crate::core::types::{
    ActionDescriptor, ActionOutcome, ExecuteActionRequest, IconSource, SearchResultItem,
    SearchScope,
};

#[derive(Debug, Clone)]
struct DesktopWindowInfo {
    hwnd: isize,
    title: String,
    pid: u32,
    exe_path: Option<String>,
    process_name: String,
    minimized: bool,
    z_order: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SnapLayout {
    Left,
    Right,
    Top,
    Bottom,
    Maximize,
    Center,
    AlmostMax,
    NextDisplay,
}

struct SnapCommandDef {
    id: &'static str,
    action_id: &'static str,
    layout: SnapLayout,
    title: &'static str,
    subtitle: &'static str,
    keywords: &'static str,
    icon: &'static str,
}

const SNAP_COMMANDS: &[SnapCommandDef] = &[
    SnapCommandDef {
        id: "window:snap:left",
        action_id: "snap_left",
        layout: SnapLayout::Left,
        title: "Left Half",
        subtitle: "Snap active window to the left half of the screen",
        keywords: "snap window left half tile split manage",
        icon: "layout-panel-left",
    },
    SnapCommandDef {
        id: "window:snap:right",
        action_id: "snap_right",
        layout: SnapLayout::Right,
        title: "Right Half",
        subtitle: "Snap active window to the right half of the screen",
        keywords: "snap window right half tile split manage",
        icon: "layout-panel-left",
    },
    SnapCommandDef {
        id: "window:snap:top",
        action_id: "snap_top",
        layout: SnapLayout::Top,
        title: "Top Half",
        subtitle: "Snap active window to the top half of the screen",
        keywords: "snap window top upper half tile split manage",
        icon: "layout-panel-top",
    },
    SnapCommandDef {
        id: "window:snap:bottom",
        action_id: "snap_bottom",
        layout: SnapLayout::Bottom,
        title: "Bottom Half",
        subtitle: "Snap active window to the bottom half of the screen",
        keywords: "snap window bottom lower half tile split manage",
        icon: "layout-panel-top",
    },
    SnapCommandDef {
        id: "window:snap:maximize",
        action_id: "snap_maximize",
        layout: SnapLayout::Maximize,
        title: "Maximize Window",
        subtitle: "Maximize active window to fill the screen",
        keywords: "snap window maximize full screen expand zoom manage",
        icon: "maximize-2",
    },
    SnapCommandDef {
        id: "window:snap:center",
        action_id: "snap_center",
        layout: SnapLayout::Center,
        title: "Center Window",
        subtitle: "Center active window at 75% of the monitor work area",
        keywords: "snap window center middle 75% focus manage",
        icon: "square",
    },
    SnapCommandDef {
        id: "window:snap:almost_max",
        action_id: "snap_almost_max",
        layout: SnapLayout::AlmostMax,
        title: "Almost Maximize",
        subtitle: "Center active window at 90% of the monitor work area",
        keywords: "snap window almost maximize 90% large wide manage",
        icon: "maximize-2",
    },
    SnapCommandDef {
        id: "window:snap:next_display",
        action_id: "snap_next_display",
        layout: SnapLayout::NextDisplay,
        title: "Move to Next Display",
        subtitle: "Move active window to the next monitor preserving relative size",
        keywords: "snap window move next display monitor screen multi manage",
        icon: "monitor",
    },
];

pub struct WindowProvider {
    icons: Arc<IconCache>,
    failed_icon_keys: RwLock<HashSet<String>>,
}

impl WindowProvider {
    pub fn new(icons: Arc<IconCache>) -> Self {
        Self {
            icons,
            failed_icon_keys: RwLock::new(HashSet::new()),
        }
    }

    fn resolve_window_icon(&self, exe_path: Option<&str>) -> IconSource {
        let Some(path) = exe_path.filter(|p| !p.is_empty()) else {
            return IconSource::Lucide("app-window".to_string());
        };

        let cache_key = format!("exe:{}", path.to_ascii_lowercase());
        if let Some(cached) = self.icons.get_cached_icon(&cache_key) {
            return cached;
        }

        if self.failed_icon_keys.read().contains(&cache_key) {
            return IconSource::Lucide("app-window".to_string());
        }

        #[cfg(windows)]
        {
            if let Some(icon) = win32::extract_and_cache_exe_icon(path, &cache_key, &self.icons) {
                return icon;
            }
        }

        self.failed_icon_keys.write().insert(cache_key);
        IconSource::Lucide("app-window".to_string())
    }

    fn build_window_item(
        &self,
        win: &DesktopWindowInfo,
        score: f64,
        match_indices: Vec<u32>,
        is_top_active: bool,
    ) -> SearchResultItem {
        let payload = json!({ "hwnd": win.hwnd });

        let mut actions = Vec::with_capacity(10);
        actions.push(
            ActionDescriptor::new("focus", "Focus Window")
                .shortcut("Enter")
                .icon("app-window")
                .payload(payload.clone()),
        );
        for snap in SNAP_COMMANDS {
            actions.push(
                ActionDescriptor::new(snap.action_id, format!("Snap: {}", snap.title))
                    .icon(snap.icon)
                    .payload(payload.clone()),
            );
        }
        actions.push(
            ActionDescriptor::new("close_window", "Close Window")
                .shortcut("Ctrl+W")
                .icon("x-circle")
                .destructive()
                .payload(payload),
        );

        let accessory_tag = if win.minimized {
            Some("Minimized".to_string())
        } else if is_top_active {
            Some("Active".to_string())
        } else {
            None
        };

        let subtitle = if !win.process_name.is_empty() {
            Some(win.process_name.clone())
        } else {
            Some(format!("PID {}", win.pid))
        };

        SearchResultItem {
            id: format!("window:{}", win.hwnd),
            provider_id: self.id().to_string(),
            title: win.title.clone(),
            subtitle,
            category: "Open Windows".to_string(),
            score,
            match_indices,
            icon: self.resolve_window_icon(win.exe_path.as_deref()),
            accessory_text: None,
            accessory_tag,
            pinned: false,
            actions,
        }
    }

    fn build_snap_item(
        &self,
        cmd: &SnapCommandDef,
        score: f64,
        match_indices: Vec<u32>,
    ) -> SearchResultItem {
        let actions = vec![
            ActionDescriptor::new(cmd.action_id, cmd.title)
                .shortcut("Enter")
                .icon(cmd.icon),
            ActionDescriptor::new("hydra:toggle_pin", "Toggle Pin")
                .shortcut("Ctrl+P")
                .icon("pin"),
        ];

        SearchResultItem {
            id: cmd.id.to_string(),
            provider_id: self.id().to_string(),
            title: cmd.title.to_string(),
            subtitle: Some(cmd.subtitle.to_string()),
            category: "Window Management".to_string(),
            score,
            match_indices,
            icon: IconSource::Lucide(cmd.icon.to_string()),
            accessory_text: None,
            accessory_tag: Some("Snap".to_string()),
            pinned: false,
            actions,
        }
    }

    fn search_open_windows(&self, needle: &str, max_items: Option<usize>) -> Vec<SearchResultItem> {
        let windows = enumerate_desktop_windows();
        let top_active_hwnd = windows.iter().find(|w| !w.minimized).map(|w| w.hwnd);

        let mut results = Vec::new();
        for win in &windows {
            let is_top_active = top_active_hwnd == Some(win.hwnd);
            if needle.is_empty() {
                let mut score = 1000.0 - (win.z_order as f64 * 2.0);
                if win.minimized {
                    score -= 100.0;
                }
                results.push(self.build_window_item(win, score, Vec::new(), is_top_active));
                continue;
            }

            if let Some((title_score, indices)) = fuzzy_match(needle, &win.title) {
                let mut score = title_score as f64 + 140.0 - (win.z_order as f64 * 0.5);
                if win.minimized {
                    score -= 15.0;
                }
                results.push(self.build_window_item(win, score, indices, is_top_active));
            } else if let Some((proc_score, _)) = fuzzy_match(needle, &win.process_name) {
                let mut score = proc_score as f64 + 90.0 - (win.z_order as f64 * 0.5);
                if win.minimized {
                    score -= 15.0;
                }
                results.push(self.build_window_item(win, score, Vec::new(), is_top_active));
            }
        }

        if let Some(cap) = max_items {
            results.sort_by(|a, b| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            results.truncate(cap);
        }

        results
    }

    fn search_snap_commands(&self, needle: &str) -> Vec<SearchResultItem> {
        if needle.is_empty() {
            return Vec::new();
        }
        let mut results = Vec::new();
        for cmd in SNAP_COMMANDS {
            if let Some((score, indices)) = fuzzy_match(needle, cmd.title) {
                results.push(self.build_snap_item(cmd, score as f64 + 115.0, indices));
            } else if let Some((kw_score, _)) = fuzzy_match(needle, cmd.keywords) {
                results.push(self.build_snap_item(cmd, kw_score as f64 * 0.8 + 40.0, Vec::new()));
            }
        }
        results
    }
}

fn parse_snap_layout(action_id: &str, item_id: &str) -> Option<SnapLayout> {
    let key = match action_id {
        "snap_left" => Some(SnapLayout::Left),
        "snap_right" => Some(SnapLayout::Right),
        "snap_top" => Some(SnapLayout::Top),
        "snap_bottom" => Some(SnapLayout::Bottom),
        "snap_maximize" => Some(SnapLayout::Maximize),
        "snap_center" => Some(SnapLayout::Center),
        "snap_almost_max" => Some(SnapLayout::AlmostMax),
        "snap_next_display" => Some(SnapLayout::NextDisplay),
        _ => None,
    };
    if key.is_some() {
        return key;
    }
    SNAP_COMMANDS
        .iter()
        .find(|c| c.id == item_id)
        .map(|c| c.layout)
}

fn extract_target_hwnd(action: &ExecuteActionRequest, ctx: &ExecutionContext) -> Option<isize> {
    if let Some(hwnd_val) = action
        .payload
        .as_ref()
        .and_then(|p| p.get("hwnd"))
        .and_then(|v| {
            v.as_i64()
                .or_else(|| v.as_str().and_then(|s| s.parse::<i64>().ok()))
        })
    {
        if hwnd_val != 0 {
            return Some(hwnd_val as isize);
        }
    }

    if let Some(rest) = action.item_id.strip_prefix("window:") {
        if let Ok(parsed) = rest.parse::<isize>() {
            if parsed != 0 {
                return Some(parsed);
            }
        }
    }

    let prev = ctx.window_mgr.previous_foreground_hwnd();
    if prev != 0 {
        Some(prev)
    } else {
        None
    }
}

fn friendly_process_name(exe_path: Option<&str>, pid: u32) -> String {
    if let Some(path) = exe_path {
        if let Some(file_name) = Path::new(path).file_name().and_then(|n| n.to_str()) {
            if !file_name.is_empty() {
                return file_name.to_string();
            }
        }
    }
    format!("PID {pid}")
}

impl SearchProvider for WindowProvider {
    fn id(&self) -> &'static str {
        "windows"
    }

    fn name(&self) -> &'static str {
        "Window Switcher"
    }

    fn prefixes(&self) -> &'static [&'static str] {
        &["w"]
    }

    fn search(&self, query: &SearchQuery, _ctx: &SearchContext) -> Vec<SearchResultItem> {
        let is_windows_scope =
            query.scope == SearchScope::Windows || query.prefix.as_deref() == Some("w");

        if is_windows_scope {
            return self.search_open_windows(&query.text, Some(query.limit));
        }

        if query.scope != SearchScope::Root || query.prefix.is_some() {
            return Vec::new();
        }

        let needle = query.text.trim();
        if needle.is_empty() {
            return Vec::new();
        }

        let mut results = self.search_snap_commands(needle);

        // Include high-value open window matches on Root Search once query has >= 2 chars
        if needle.chars().count() >= 2 {
            results.extend(self.search_open_windows(needle, Some(5)));
        }

        results
    }

    fn execute(
        &self,
        action: &ExecuteActionRequest,
        ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        let Some(target_hwnd) = extract_target_hwnd(action, ctx) else {
            return Err("No active target window available".to_string());
        };

        if let Some(layout) = parse_snap_layout(&action.action_id, &action.item_id) {
            return snap_window(target_hwnd, layout, ctx);
        }

        match action.action_id.as_str() {
            "focus" | "switch" | "open" => focus_window(target_hwnd, ctx),
            "close_window" | "close" => close_window(target_hwnd),
            other => Err(format!("Unknown WindowProvider action: {other}")),
        }
    }
}

#[cfg(windows)]
fn enumerate_desktop_windows() -> Vec<DesktopWindowInfo> {
    win32::enumerate_desktop_windows()
}

#[cfg(not(windows))]
fn enumerate_desktop_windows() -> Vec<DesktopWindowInfo> {
    Vec::new()
}

#[cfg(windows)]
fn focus_window(hwnd: isize, ctx: &ExecutionContext) -> Result<ActionOutcome, String> {
    win32::focus_window(hwnd, ctx)
}

#[cfg(not(windows))]
fn focus_window(_hwnd: isize, _ctx: &ExecutionContext) -> Result<ActionOutcome, String> {
    Err("Window focus is only supported on Windows".to_string())
}

#[cfg(windows)]
fn close_window(hwnd: isize) -> Result<ActionOutcome, String> {
    win32::close_window(hwnd)
}

#[cfg(not(windows))]
fn close_window(_hwnd: isize) -> Result<ActionOutcome, String> {
    Err("Window close is only supported on Windows".to_string())
}

#[cfg(windows)]
fn snap_window(
    hwnd: isize,
    layout: SnapLayout,
    ctx: &ExecutionContext,
) -> Result<ActionOutcome, String> {
    win32::snap_window(hwnd, layout, ctx)
}

#[cfg(not(windows))]
fn snap_window(
    _hwnd: isize,
    _layout: SnapLayout,
    _ctx: &ExecutionContext,
) -> Result<ActionOutcome, String> {
    Err("Window snapping is only supported on Windows".to_string())
}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::os::windows::ffi::OsStrExt;
    use std::path::Path;

    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::{
        CloseHandle, BOOL, HWND, LPARAM, RECT, RPC_E_CHANGED_MODE, SIZE, S_FALSE, S_OK, WPARAM,
    };
    use windows::Win32::Graphics::Dwm::{
        DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS,
    };
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EnumDisplayMonitors,
        GetMonitorInfoW, MonitorFromWindow, SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
        DIB_RGB_COLORS, HBITMAP, HDC, HGDIOBJ, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    };
    use windows::Win32::System::Com::{
        CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::System::Threading::{
        AttachThreadInput, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
        PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::Shell::{
        ExtractIconExW, IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_BIGGERSIZEOK,
        SIIGBF_ICONONLY,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        AllowSetForegroundWindow, BringWindowToTop, DestroyIcon, DrawIconEx, EnumWindows,
        GetClassNameW, GetForegroundWindow, GetWindowLongW, GetWindowRect, GetWindowTextLengthW,
        GetWindowTextW, GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, IsZoomed,
        PostMessageW, SetForegroundWindow, SetWindowPos, ShowWindow, ASFW_ANY, DI_NORMAL,
        GWL_EXSTYLE, HICON, SWP_NOACTIVATE, SWP_NOZORDER, SWP_SHOWWINDOW, SW_MAXIMIZE, SW_RESTORE,
        SW_SHOW, WM_CLOSE, WS_EX_APPWINDOW, WS_EX_TOOLWINDOW,
    };

    use super::{friendly_process_name, DesktopWindowInfo, SnapLayout};
    use crate::core::icons::IconCache;
    use crate::core::provider::ExecutionContext;
    use crate::core::types::{ActionOutcome, IconSource};

    struct ComGuard {
        should_uninit: bool,
    }

    impl ComGuard {
        fn init_sta() -> Self {
            unsafe {
                let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let should_uninit = hr == S_OK || hr == S_FALSE;
                let _ = hr == RPC_E_CHANGED_MODE;
                Self { should_uninit }
            }
        }
    }

    impl Drop for ComGuard {
        fn drop(&mut self) {
            if self.should_uninit {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    struct EnumState {
        current_pid: u32,
        windows: Vec<DesktopWindowInfo>,
    }

    fn is_ignored_shell_class(class_name: &str) -> bool {
        matches!(
            class_name,
            "Progman"
                | "WorkerW"
                | "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Windows.UI.Core.CoreWindow"
                | "ApplicationManager_ImmersiveShellWindow"
        )
    }

    fn query_process_exe(pid: u32) -> Option<String> {
        unsafe {
            let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buf = vec![0u16; 1024];
            let mut len = buf.len() as u32;
            let res = QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            );
            let _ = CloseHandle(handle);
            if res.is_ok() && len > 0 {
                Some(String::from_utf16_lossy(&buf[..len as usize]))
            } else {
                None
            }
        }
    }

    unsafe extern "system" fn enum_windows_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam.0 as *mut EnumState);

        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }

        let title_len = GetWindowTextLengthW(hwnd);
        if title_len <= 0 {
            return BOOL(1);
        }

        let ex_style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        if (ex_style & WS_EX_TOOLWINDOW.0) != 0 && (ex_style & WS_EX_APPWINDOW.0) == 0 {
            return BOOL(1);
        }

        // Filter out cloaked UWP background shells and inactive virtual-desktop windows
        let mut cloaked: u32 = 0;
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut u32 as *mut c_void,
            size_of::<u32>() as u32,
        )
        .is_ok()
            && cloaked != 0
        {
            return BOOL(1);
        }

        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 || pid == state.current_pid {
            return BOOL(1);
        }

        let mut class_buf = [0u16; 128];
        let class_len = GetClassNameW(hwnd, &mut class_buf);
        if class_len > 0 {
            let class_name = String::from_utf16_lossy(&class_buf[..class_len as usize]);
            if is_ignored_shell_class(&class_name) {
                return BOOL(1);
            }
        }

        let mut title_buf = vec![0u16; (title_len as usize) + 2];
        let copied = GetWindowTextW(hwnd, &mut title_buf);
        if copied <= 0 {
            return BOOL(1);
        }
        let title = String::from_utf16_lossy(&title_buf[..copied as usize])
            .trim()
            .to_string();
        if title.is_empty() {
            return BOOL(1);
        }

        let exe_path = query_process_exe(pid);
        let process_name = friendly_process_name(exe_path.as_deref(), pid);
        let minimized = IsIconic(hwnd).as_bool();
        let z_order = state.windows.len();

        state.windows.push(DesktopWindowInfo {
            hwnd: hwnd.0 as isize,
            title,
            pid,
            exe_path,
            process_name,
            minimized,
            z_order,
        });

        BOOL(1)
    }

    pub fn enumerate_desktop_windows() -> Vec<DesktopWindowInfo> {
        let mut state = EnumState {
            current_pid: std::process::id(),
            windows: Vec::with_capacity(32),
        };
        unsafe {
            let _ = EnumWindows(
                Some(enum_windows_proc),
                LPARAM(&mut state as *mut EnumState as isize),
            );
        }
        state.windows
    }

    pub fn extract_and_cache_exe_icon(
        exe_path: &str,
        cache_key: &str,
        icons: &IconCache,
    ) -> Option<IconSource> {
        let _com = ComGuard::init_sta();
        let wide_path: Vec<u16> = Path::new(exe_path)
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();

        // Primary: IShellItemImageFactory for crisp DPI-aware 48x48 icons
        unsafe {
            if let Ok(factory) =
                SHCreateItemFromParsingName::<PCWSTR, _, IShellItemImageFactory>(
                    PCWSTR(wide_path.as_ptr()),
                    None,
                )
            {
                if let Ok(hbitmap) = factory.GetImage(
                    SIZE { cx: 48, cy: 48 },
                    SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK,
                ) {
                    let saved = icons.save_hbitmap_as_icon(cache_key, hbitmap).ok();
                    let _ = DeleteObject(HGDIOBJ(hbitmap.0));
                    if saved.is_some() {
                        return saved;
                    }
                }
            }
        }

        // Fallback: ExtractIconExW HICON -> 32-bit DIB section via DrawIconEx
        unsafe {
            let mut large_icon = HICON::default();
            let extracted = ExtractIconExW(
                PCWSTR(wide_path.as_ptr()),
                0,
                Some(&mut large_icon),
                None,
                1,
            );
            if extracted == 0 || large_icon.is_invalid() {
                return None;
            }

            let icon_size = 32i32;
            let saved = render_hicon_to_cache(large_icon, icon_size, cache_key, icons);
            let _ = DestroyIcon(large_icon);
            saved
        }
    }

    unsafe fn render_hicon_to_cache(
        hicon: windows::Win32::UI::WindowsAndMessaging::HICON,
        size: i32,
        cache_key: &str,
        icons: &IconCache,
    ) -> Option<IconSource> {
        let hdc = CreateCompatibleDC(HDC::default());
        if hdc.is_invalid() {
            return None;
        }

        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size,
                biHeight: -size,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits: *mut c_void = std::ptr::null_mut();
        let hbm: HBITMAP = match CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(bm) if !bm.is_invalid() => bm,
            _ => {
                let _ = DeleteDC(hdc);
                return None;
            }
        };

        let old = SelectObject(hdc, HGDIOBJ(hbm.0));
        let drawn = DrawIconEx(hdc, 0, 0, hicon, size, size, 0, None, DI_NORMAL).is_ok();
        SelectObject(hdc, old);
        let _ = DeleteDC(hdc);

        let result = if drawn {
            icons.save_hbitmap_as_icon(cache_key, hbm).ok()
        } else {
            None
        };
        let _ = DeleteObject(HGDIOBJ(hbm.0));
        result
    }

    fn force_foreground(hwnd: HWND) -> bool {
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }

            let _ = AllowSetForegroundWindow(ASFW_ANY);
            if SetForegroundWindow(hwnd).as_bool() {
                return true;
            }

            // AttachThreadInput fallback when Windows foreground lock blocks direct activation
            let fg_hwnd = GetForegroundWindow();
            let current_tid = GetCurrentThreadId();
            let fg_tid = if !fg_hwnd.0.is_null() {
                GetWindowThreadProcessId(fg_hwnd, None)
            } else {
                0
            };
            let target_tid = GetWindowThreadProcessId(hwnd, None);

            let attached_fg = fg_tid != 0
                && fg_tid != current_tid
                && AttachThreadInput(current_tid, fg_tid, true).as_bool();
            let attached_target = target_tid != 0
                && target_tid != current_tid
                && target_tid != fg_tid
                && AttachThreadInput(current_tid, target_tid, true).as_bool();

            let _ = BringWindowToTop(hwnd);
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            } else {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
            let ok = SetForegroundWindow(hwnd).as_bool();

            if attached_target {
                let _ = AttachThreadInput(current_tid, target_tid, false);
            }
            if attached_fg {
                let _ = AttachThreadInput(current_tid, fg_tid, false);
            }

            ok
        }
    }

    pub fn focus_window(raw_hwnd: isize, ctx: &ExecutionContext) -> Result<ActionOutcome, String> {
        unsafe {
            let hwnd = HWND(raw_hwnd as *mut c_void);
            if !IsWindow(hwnd).as_bool() {
                return Err("Window no longer exists".to_string());
            }

            if let Some(app) = &ctx.app_handle {
                ctx.window_mgr.hide_launcher(app);
            }

            let _ = force_foreground(hwnd);
            Ok(ActionOutcome::hide())
        }
    }

    pub fn close_window(raw_hwnd: isize) -> Result<ActionOutcome, String> {
        unsafe {
            let hwnd = HWND(raw_hwnd as *mut c_void);
            if !IsWindow(hwnd).as_bool() {
                return Err("Window no longer exists".to_string());
            }
            PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0))
                .map_err(|e| format!("Failed to close window: {e}"))?;
            Ok(ActionOutcome::refresh(Some("Sent close signal to window".to_string())))
        }
    }

    struct MonitorEntry {
        handle: HMONITOR,
        work: RECT,
    }

    unsafe extern "system" fn enum_monitors_proc(
        hmon: HMONITOR,
        _hdc: HDC,
        _lprc: *mut RECT,
        lparam: LPARAM,
    ) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<MonitorEntry>);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(hmon, &mut info).as_bool() {
            list.push(MonitorEntry {
                handle: hmon,
                work: info.rcWork,
            });
        }
        BOOL(1)
    }

    fn enumerate_monitors() -> Vec<MonitorEntry> {
        let mut list: Vec<MonitorEntry> = Vec::new();
        unsafe {
            let _ = EnumDisplayMonitors(
                HDC::default(),
                None,
                Some(enum_monitors_proc),
                LPARAM(&mut list as *mut Vec<MonitorEntry> as isize),
            );
        }
        list.sort_by_key(|m| (m.work.left, m.work.top));
        list
    }

    /// Computes Windows 11 invisible shadow frame insets: `(left, top, right, bottom)`.
    unsafe fn shadow_frame_insets(hwnd: HWND) -> (i32, i32, i32, i32) {
        let mut win_rect = RECT::default();
        let mut ext_rect = RECT::default();
        if GetWindowRect(hwnd, &mut win_rect).is_ok()
            && DwmGetWindowAttribute(
                hwnd,
                DWMWA_EXTENDED_FRAME_BOUNDS,
                &mut ext_rect as *mut RECT as *mut c_void,
                size_of::<RECT>() as u32,
            )
            .is_ok()
        {
            let left = (ext_rect.left - win_rect.left).clamp(0, 64);
            let top = (ext_rect.top - win_rect.top).clamp(0, 64);
            let right = (win_rect.right - ext_rect.right).clamp(0, 64);
            let bottom = (win_rect.bottom - ext_rect.bottom).clamp(0, 64);
            (left, top, right, bottom)
        } else {
            (0, 0, 0, 0)
        }
    }

    unsafe fn visible_bounds(hwnd: HWND) -> Option<RECT> {
        let mut ext_rect = RECT::default();
        if DwmGetWindowAttribute(
            hwnd,
            DWMWA_EXTENDED_FRAME_BOUNDS,
            &mut ext_rect as *mut RECT as *mut c_void,
            size_of::<RECT>() as u32,
        )
        .is_ok()
        {
            return Some(ext_rect);
        }
        let mut win_rect = RECT::default();
        if GetWindowRect(hwnd, &mut win_rect).is_ok() {
            Some(win_rect)
        } else {
            None
        }
    }

    pub fn snap_window(
        raw_hwnd: isize,
        layout: SnapLayout,
        ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        unsafe {
            let hwnd = HWND(raw_hwnd as *mut c_void);
            if !IsWindow(hwnd).as_bool() {
                return Err("Target window no longer exists".to_string());
            }

            // Check display count before hiding Hydra so single-monitor toast stays visible
            let next_display_monitors = if layout == SnapLayout::NextDisplay {
                let monitors = enumerate_monitors();
                if monitors.len() <= 1 {
                    return Ok(ActionOutcome::toast("Only one display detected"));
                }
                Some(monitors)
            } else {
                None
            };

            if let Some(app) = &ctx.app_handle {
                ctx.window_mgr.hide_launcher(app);
            }

            if layout == SnapLayout::Maximize {
                if IsIconic(hwnd).as_bool() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                }
                let _ = ShowWindow(hwnd, SW_MAXIMIZE);
                let _ = force_foreground(hwnd);
                return Ok(ActionOutcome::hide_with_message("Maximized window"));
            }

            // Restore first if maximized or minimized so SetWindowPos places accurately
            if IsZoomed(hwnd).as_bool() || IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }

            let curr_hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            let mut mon_info = MONITORINFO {
                cbSize: size_of::<MONITORINFO>() as u32,
                ..Default::default()
            };
            if !GetMonitorInfoW(curr_hmon, &mut mon_info).as_bool() {
                return Err("Failed to query monitor bounds".to_string());
            }
            let work = mon_info.rcWork;
            let work_w = (work.right - work.left).max(1);
            let work_h = (work.bottom - work.top).max(1);

            let (vis_rect, toast_label, cross_monitor) = match layout {
                SnapLayout::Left => (
                    RECT {
                        left: work.left,
                        top: work.top,
                        right: work.left + work_w / 2,
                        bottom: work.bottom,
                    },
                    "Snapped window to Left Half",
                    false,
                ),
                SnapLayout::Right => (
                    RECT {
                        left: work.left + work_w / 2,
                        top: work.top,
                        right: work.right,
                        bottom: work.bottom,
                    },
                    "Snapped window to Right Half",
                    false,
                ),
                SnapLayout::Top => (
                    RECT {
                        left: work.left,
                        top: work.top,
                        right: work.right,
                        bottom: work.top + work_h / 2,
                    },
                    "Snapped window to Top Half",
                    false,
                ),
                SnapLayout::Bottom => (
                    RECT {
                        left: work.left,
                        top: work.top + work_h / 2,
                        right: work.right,
                        bottom: work.bottom,
                    },
                    "Snapped window to Bottom Half",
                    false,
                ),
                SnapLayout::Center => {
                    let target_w = ((work_w as f64) * 0.75).round() as i32;
                    let target_h = ((work_h as f64) * 0.75).round() as i32;
                    let left = work.left + (work_w - target_w) / 2;
                    let top = work.top + (work_h - target_h) / 2;
                    (
                        RECT {
                            left,
                            top,
                            right: left + target_w,
                            bottom: top + target_h,
                        },
                        "Centered window (75%)",
                        false,
                    )
                }
                SnapLayout::AlmostMax => {
                    let target_w = ((work_w as f64) * 0.90).round() as i32;
                    let target_h = ((work_h as f64) * 0.90).round() as i32;
                    let left = work.left + (work_w - target_w) / 2;
                    let top = work.top + (work_h - target_h) / 2;
                    (
                        RECT {
                            left,
                            top,
                            right: left + target_w,
                            bottom: top + target_h,
                        },
                        "Snapped window to Almost Maximize (90%)",
                        false,
                    )
                }
                SnapLayout::NextDisplay => {
                    let monitors = next_display_monitors.unwrap_or_else(enumerate_monitors);
                    if monitors.len() <= 1 {
                        return Ok(ActionOutcome::toast("Only one display detected"));
                    }
                    let curr_idx = monitors
                        .iter()
                        .position(|m| m.handle == curr_hmon)
                        .unwrap_or(0);
                    let next_mon = &monitors[(curr_idx + 1) % monitors.len()];
                    let nw = (next_mon.work.right - next_mon.work.left).max(1);
                    let nh = (next_mon.work.bottom - next_mon.work.top).max(1);

                    let cur_vis = visible_bounds(hwnd).unwrap_or(work);
                    let cur_w = (cur_vis.right - cur_vis.left).max(200);
                    let cur_h = (cur_vis.bottom - cur_vis.top).max(150);

                    let rel_x = ((cur_vis.left - work.left) as f64 / work_w as f64).clamp(0.0, 0.85);
                    let rel_y = ((cur_vis.top - work.top) as f64 / work_h as f64).clamp(0.0, 0.85);
                    let rel_w = (cur_w as f64 / work_w as f64).clamp(0.25, 1.0);
                    let rel_h = (cur_h as f64 / work_h as f64).clamp(0.25, 1.0);

                    let target_w = (nw as f64 * rel_w).round() as i32;
                    let target_h = (nh as f64 * rel_h).round() as i32;
                    let max_left = (next_mon.work.right - target_w).max(next_mon.work.left);
                    let max_top = (next_mon.work.bottom - target_h).max(next_mon.work.top);
                    let left = (next_mon.work.left + (nw as f64 * rel_x).round() as i32)
                        .clamp(next_mon.work.left, max_left);
                    let top = (next_mon.work.top + (nh as f64 * rel_y).round() as i32)
                        .clamp(next_mon.work.top, max_top);

                    (
                        RECT {
                            left,
                            top,
                            right: left + target_w,
                            bottom: top + target_h,
                        },
                        "Moved window to next display",
                        true,
                    )
                }
                SnapLayout::Maximize => unreachable!(),
            };

            let (inset_l, inset_t, inset_r, inset_b) = shadow_frame_insets(hwnd);
            let x = vis_rect.left - inset_l;
            let y = vis_rect.top - inset_t;
            let w = (vis_rect.right - vis_rect.left) + inset_l + inset_r;
            let h = (vis_rect.bottom - vis_rect.top) + inset_t + inset_b;

            SetWindowPos(
                hwnd,
                HWND::default(),
                x,
                y,
                w,
                h,
                SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            )
            .map_err(|e| format!("SetWindowPos failed: {e}"))?;

            // Cross-DPI monitor moves can change window shadow insets after DPI rescaling;
            // re-apply once with updated insets for pixel-accurate alignment.
            if cross_monitor {
                let (il2, it2, ir2, ib2) = shadow_frame_insets(hwnd);
                let _ = SetWindowPos(
                    hwnd,
                    HWND::default(),
                    vis_rect.left - il2,
                    vis_rect.top - it2,
                    (vis_rect.right - vis_rect.left) + il2 + ir2,
                    (vis_rect.bottom - vis_rect.top) + it2 + ib2,
                    SWP_NOZORDER | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }

            let _ = force_foreground(hwnd);
            Ok(ActionOutcome::hide_with_message(toast_label))
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use tempfile::tempdir;

    use super::*;
    use crate::core::db::Database;
    use crate::core::icons::IconCache;
    use crate::core::types::AppSettings;
    use crate::core::window_mgr::WindowManager;

    fn test_contexts() -> (SearchContext, ExecutionContext, tempfile::TempDir) {
        let dir = tempdir().unwrap();
        let db = Arc::new(Database::open_in_memory().unwrap());
        let icons = Arc::new(IconCache::new(
            dir.path().join("icons"),
            dir.path().join("clipboard"),
        ));
        let settings = AppSettings::default();
        let sctx = SearchContext {
            db: db.clone(),
            settings: settings.clone(),
            icons: icons.clone(),
        };
        let ectx = ExecutionContext {
            db,
            settings,
            icons,
            window_mgr: Arc::new(WindowManager::new()),
            app_handle: None,
        };
        (sctx, ectx, dir)
    }

    #[test]
    fn snap_commands_searchable_on_root_and_parse_layouts() {
        let (sctx, _ectx, _dir) = test_contexts();
        let provider = WindowProvider::new(sctx.icons.clone());

        let q = SearchQuery {
            raw: "left half".to_string(),
            text: "left half".to_string(),
            prefix: None,
            scope: SearchScope::Root,
            limit: 20,
        };
        let items = provider.search(&q, &sctx);
        assert!(items.iter().any(|i| i.id == "window:snap:left"));

        let q_next = SearchQuery {
            raw: "next display".to_string(),
            text: "next display".to_string(),
            prefix: None,
            scope: SearchScope::Root,
            limit: 20,
        };
        let next_items = provider.search(&q_next, &sctx);
        assert!(next_items.iter().any(|i| i.id == "window:snap:next_display"));

        assert_eq!(parse_snap_layout("snap_left", ""), Some(SnapLayout::Left));
        assert_eq!(parse_snap_layout("snap_almost_max", ""), Some(SnapLayout::AlmostMax));
        assert_eq!(parse_snap_layout("", "window:snap:center"), Some(SnapLayout::Center));
    }

    #[test]
    fn target_hwnd_extraction_prefers_payload_then_item_id() {
        let (_sctx, ectx, _dir) = test_contexts();

        let req_payload = ExecuteActionRequest {
            provider_id: "windows".to_string(),
            item_id: "window:111".to_string(),
            action_id: "focus".to_string(),
            payload: Some(json!({ "hwnd": 222 })),
        };
        assert_eq!(extract_target_hwnd(&req_payload, &ectx), Some(222));

        let req_id = ExecuteActionRequest {
            provider_id: "windows".to_string(),
            item_id: "window:333".to_string(),
            action_id: "focus".to_string(),
            payload: None,
        };
        assert_eq!(extract_target_hwnd(&req_id, &ectx), Some(333));

        // Empty payload & non-window item_id with no captured previous foreground -> None
        let req_none = ExecuteActionRequest {
            provider_id: "windows".to_string(),
            item_id: "window:snap:left".to_string(),
            action_id: "snap_left".to_string(),
            payload: None,
        };
        assert_eq!(extract_target_hwnd(&req_none, &ectx), None);
    }
}
