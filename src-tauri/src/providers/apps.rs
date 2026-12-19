use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::mpsc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use chrono::Utc;
use notify::{Event, RecursiveMode, Watcher};
use parking_lot::RwLock;
use tauri::{Emitter, Manager};
use tracing::{debug, info, warn};

use crate::core::icons::IconCache;
use crate::core::provider::{
    ExecutionContext, FuzzyMatcher, SearchContext, SearchProvider, SearchQuery,
};
use crate::core::types::{
    ActionDescriptor, ActionOutcome, ExecuteActionRequest, IconSource, SearchResultItem,
    SearchScope,
};

#[derive(Debug, Clone)]
struct AppEntry {
    id: String,
    name: String,
    exe_name: Option<String>,
    aumid: Option<String>,
    exe_path: Option<String>,
    lnk_path: Option<String>,
    icon: IconSource,
}

pub struct AppProvider {
    icons: Arc<IconCache>,
    apps: RwLock<Vec<AppEntry>>,
    app_count: AtomicUsize,
    is_indexing: AtomicBool,
    last_indexed_at: AtomicI64,
    watcher_started: AtomicBool,
}

impl AppProvider {
    pub fn new(icons: Arc<IconCache>) -> Self {
        Self {
            icons,
            apps: RwLock::new(Vec::new()),
            app_count: AtomicUsize::new(0),
            is_indexing: AtomicBool::new(false),
            last_indexed_at: AtomicI64::new(0),
            watcher_started: AtomicBool::new(false),
        }
    }

    pub fn start_background_tasks(self: &Arc<Self>, app_handle: Option<tauri::AppHandle>) {
        self.trigger_reindex(app_handle.clone());
        self.start_start_menu_watcher(app_handle);
    }

    pub fn trigger_reindex(self: &Arc<Self>, app_handle: Option<tauri::AppHandle>) {
        if self
            .is_indexing
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        let this = Arc::clone(self);
        std::thread::Builder::new()
            .name("hydra-app-indexer".to_string())
            .spawn(move || {
                let start = Instant::now();
                let indexed = this.scan_all_apps();
                let count = indexed.len();
                *this.apps.write() = indexed;
                this.app_count.store(count, Ordering::Relaxed);
                this.last_indexed_at
                    .store(Utc::now().timestamp(), Ordering::Relaxed);
                this.is_indexing.store(false, Ordering::SeqCst);

                info!(
                    "Indexed {} installed applications in {}ms",
                    count,
                    start.elapsed().as_millis()
                );

                if let Some(app) = app_handle {
                    if let Some(state) = app.try_state::<crate::commands::AppState>() {
                        let _ = app.emit("hydra:index-updated", state.index_stats());
                    }
                }
            })
            .ok();
    }

    pub fn app_count(&self) -> usize {
        self.app_count.load(Ordering::Relaxed)
    }

    pub fn is_indexing(&self) -> bool {
        self.is_indexing.load(Ordering::Relaxed)
    }

    pub fn last_indexed_at(&self) -> Option<i64> {
        let ts = self.last_indexed_at.load(Ordering::Relaxed);
        if ts > 0 { Some(ts) } else { None }
    }

    fn start_start_menu_watcher(self: &Arc<Self>, app_handle: Option<tauri::AppHandle>) {
        if self
            .watcher_started
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .is_err()
        {
            return;
        }

        let dirs = start_menu_directories();
        if dirs.is_empty() {
            return;
        }

        let this = Arc::clone(self);
        std::thread::Builder::new()
            .name("hydra-app-watcher".to_string())
            .spawn(move || {
                let (tx, rx) = mpsc::channel::<notify::Result<Event>>();
                let mut watcher = match notify::recommended_watcher(move |res| {
                    let _ = tx.send(res);
                }) {
                    Ok(w) => w,
                    Err(e) => {
                        warn!("Failed to start Start Menu watcher: {e}");
                        return;
                    }
                };

                for dir in &dirs {
                    if let Err(e) = watcher.watch(dir, RecursiveMode::Recursive) {
                        warn!("Failed to watch Start Menu dir {:?}: {e}", dir);
                    }
                }

                let mut dirty = false;
                let mut last_event = Instant::now();
                let debounce = Duration::from_secs(2);

                loop {
                    match rx.recv_timeout(Duration::from_millis(500)) {
                        Ok(Ok(_ev)) => {
                            dirty = true;
                            last_event = Instant::now();
                        }
                        Ok(Err(e)) => {
                            debug!("Start Menu watcher event error: {e}");
                        }
                        Err(mpsc::RecvTimeoutError::Timeout) => {
                            if dirty && last_event.elapsed() >= debounce {
                                dirty = false;
                                debug!("Start Menu change detected; reindexing applications");
                                this.trigger_reindex(app_handle.clone());
                            }
                        }
                        Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    }
                }
            })
            .ok();
    }

    #[cfg(windows)]
    fn scan_all_apps(&self) -> Vec<AppEntry> {
        let _com = win::ComStaGuard::init();

        let mut by_key: HashMap<String, AppEntry> = HashMap::new();

        // 1. Enumerate FOLDERID_AppsFolder (covers Win32 Start Menu + UWP/Store + PWAs)
        let folder_apps = win::enumerate_apps_folder(&self.icons);
        for app in folder_apps {
            let norm = normalize_app_key(&app.name);
            by_key.entry(norm).or_insert(app);
        }

        // 2. Supplement with Start Menu .lnk shortcuts to populate exe_path for Run as Admin / Open Location
        for lnk_path in collect_start_menu_shortcuts() {
            let Some(stem) = lnk_path
                .file_stem()
                .map(|s| s.to_string_lossy().trim().to_string())
                .filter(|s| !s.is_empty())
            else {
                continue;
            };

            if is_unwanted_shortcut_name(&stem) {
                continue;
            }

            let target = win::resolve_lnk_target(&lnk_path);
            if let Some(ref exe) = target {
                if is_unwanted_target_path(exe) {
                    continue;
                }
            }

            let norm = normalize_app_key(&stem);
            let lnk_str = lnk_path.to_string_lossy().to_string();

            if let Some(existing) = by_key.get_mut(&norm) {
                if existing.lnk_path.is_none() {
                    existing.lnk_path = Some(lnk_str);
                }
                if existing.exe_path.is_none() {
                    if let Some(exe) = target {
                        existing.exe_name = Path::new(&exe)
                            .file_name()
                            .map(|f| f.to_string_lossy().to_string());
                        existing.exe_path = Some(exe);
                    }
                }
            } else if let Some(exe) = target {
                let exe_path_obj = Path::new(&exe);
                if !exe_path_obj.exists() {
                    continue;
                }
                let ext = exe_path_obj
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(|s| s.to_ascii_lowercase());
                if !matches!(ext.as_deref(), Some("exe" | "com" | "bat" | "cmd" | "msc")) {
                    continue;
                }

                let icon_key = format!("lnk:{}", lnk_str.to_ascii_lowercase());
                let icon = self
                    .icons
                    .get_cached_icon(&icon_key)
                    .or_else(|| win::extract_icon_from_path(&self.icons, &icon_key, &lnk_path))
                    .unwrap_or_else(|| IconSource::Lucide("app-window".to_string()));

                let exe_name = exe_path_obj
                    .file_name()
                    .map(|f| f.to_string_lossy().to_string());

                by_key.insert(
                    norm,
                    AppEntry {
                        id: format!("app:{}", lnk_str.to_ascii_lowercase()),
                        name: stem,
                        exe_name,
                        aumid: None,
                        exe_path: Some(exe),
                        lnk_path: Some(lnk_str),
                        icon,
                    },
                );
            }
        }

        let mut list: Vec<AppEntry> = by_key.into_values().collect();
        list.sort_by_key(|a| a.name.to_lowercase());
        list
    }

    #[cfg(not(windows))]
    fn scan_all_apps(&self) -> Vec<AppEntry> {
        Vec::new()
    }

    fn build_result_item(
        &self,
        app: &AppEntry,
        score: f64,
        match_indices: Vec<u32>,
    ) -> SearchResultItem {
        let mut actions = vec![ActionDescriptor::new("open", "Open Application")
            .shortcut("Enter")
            .icon("play")];

        let has_fs_target = app.exe_path.is_some() || app.lnk_path.is_some();
        if has_fs_target {
            actions.push(
                ActionDescriptor::new("run_as_admin", "Run as Administrator")
                    .shortcut("Ctrl+Shift+Enter")
                    .icon("shield"),
            );
            actions.push(
                ActionDescriptor::new("open_location", "Open File Location")
                    .shortcut("Ctrl+O")
                    .icon("folder-open"),
            );
        }

        actions.push(
            ActionDescriptor::new("copy_path", "Copy Path")
                .shortcut("Ctrl+Shift+C")
                .icon("copy"),
        );
        actions.push(
            ActionDescriptor::new("toggle_pin", "Toggle Pin")
                .shortcut("Ctrl+P")
                .icon("pin"),
        );

        let subtitle = app
            .exe_path
            .clone()
            .or_else(|| app.lnk_path.clone())
            .or_else(|| Some("Application".to_string()));

        SearchResultItem {
            id: app.id.clone(),
            provider_id: "apps".to_string(),
            title: app.name.clone(),
            subtitle,
            category: "Applications".to_string(),
            score,
            match_indices,
            icon: app.icon.clone(),
            accessory_text: None,
            accessory_tag: Some("App".to_string()),
            pinned: false,
            actions,
        }
    }
}

impl SearchProvider for AppProvider {
    fn id(&self) -> &'static str {
        "apps"
    }

    fn name(&self) -> &'static str {
        "Applications"
    }

    fn search(&self, query: &SearchQuery, ctx: &SearchContext) -> Vec<SearchResultItem> {
        if query.scope != SearchScope::Root {
            return Vec::new();
        }

        let apps = self.apps.read();
        if apps.is_empty() {
            return Vec::new();
        }

        // Empty query on Root: surface pinned / frecent apps so Hydra feels alive immediately.
        if query.text.is_empty() {
            let frecency = ctx.db.get_frecency_map().unwrap_or_default();
            let mut results = Vec::new();
            for app in apps.iter() {
                if let Some(rec) = frecency.get(&app.id) {
                    if rec.pinned || rec.use_count > 0 {
                        results.push(self.build_result_item(app, 90.0, Vec::new()));
                    }
                }
            }
            if results.is_empty() {
                // First-run friendly defaults: pick up to 6 apps
                for (i, app) in apps.iter().take(6).enumerate() {
                    results.push(self.build_result_item(app, 40.0 - i as f64, Vec::new()));
                }
            }
            return results;
        }

        let mut matcher = FuzzyMatcher::new(false);
        let pattern = FuzzyMatcher::compile_pattern(&query.text);
        let mut results = Vec::new();

        for app in apps.iter() {
            if let Some((score, indices)) = matcher.match_with_indices(&pattern, &app.name) {
                results.push(self.build_result_item(app, score as f64 + 120.0, indices));
            } else if let Some(ref exe) = app.exe_name {
                if let Some(exe_score) = matcher.score_only(&pattern, exe) {
                    results.push(self.build_result_item(
                        app,
                        exe_score as f64 * 0.85 + 80.0,
                        Vec::new(),
                    ));
                }
            }
        }

        results
    }

    fn execute(
        &self,
        action: &ExecuteActionRequest,
        ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        if action.action_id == "toggle_pin" {
            let pinned = ctx
                .db
                .toggle_pinned(&action.item_id, "apps")
                .map_err(|e| e.to_string())?;
            return Ok(ActionOutcome::refresh(Some(if pinned {
                "Pinned application".to_string()
            } else {
                "Unpinned application".to_string()
            })));
        }

        let app = {
            let guard = self.apps.read();
            guard.iter().find(|a| a.id == action.item_id).cloned()
        }
        .ok_or_else(|| format!("Application not found: {}", action.item_id))?;

        match action.action_id.as_str() {
            "open" => {
                if let Some(ref aumid) = app.aumid {
                    let target = format!("shell:AppsFolder\\{aumid}");
                    win::shell_execute(&target, "open")?;
                } else if let Some(ref lnk) = app.lnk_path {
                    win::shell_execute(lnk, "open")?;
                } else if let Some(ref exe) = app.exe_path {
                    win::shell_execute(exe, "open")?;
                } else {
                    return Err("Application has no launch target".to_string());
                }
                Ok(ActionOutcome::hide())
            }
            "run_as_admin" => {
                let target = app
                    .exe_path
                    .as_deref()
                    .or(app.lnk_path.as_deref())
                    .ok_or_else(|| {
                        "This Store/UWP app does not expose an executable for Run as Administrator"
                            .to_string()
                    })?;
                ctx.window_mgr.set_suppress_auto_hide(true);
                let res = win::shell_execute(target, "runas");
                ctx.window_mgr.set_suppress_auto_hide(false);
                res?;
                Ok(ActionOutcome::hide())
            }
            "open_location" => {
                let target = app
                    .exe_path
                    .as_deref()
                    .or(app.lnk_path.as_deref())
                    .ok_or_else(|| "No file path available for this application".to_string())?;
                open_in_explorer_select(target)?;
                Ok(ActionOutcome::hide())
            }
            "copy_path" => {
                let text = app
                    .exe_path
                    .as_deref()
                    .or(app.lnk_path.as_deref())
                    .or(app.aumid.as_deref())
                    .unwrap_or(&app.name);
                crate::providers::clipboard::write_clipboard_text(text)?;
                Ok(ActionOutcome::toast(format!("Copied: {text}")))
            }
            other => Err(format!("Unsupported AppProvider action: {other}")),
        }
    }
}

fn normalize_app_key(name: &str) -> String {
    name.trim()
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

fn is_unwanted_shortcut_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.starts_with("uninstall ")
        || lower.starts_with("remove ")
        || lower.ends_with(" uninstall")
        || lower.contains("uninstaller")
        || lower.ends_with(" help")
        || lower == "readme"
        || lower == "website"
}

fn is_unwanted_target_path(path: &str) -> bool {
    let lower = path.to_ascii_lowercase();
    lower.contains("unins000") || lower.contains("uninstall") || lower.ends_with(".url")
}

fn start_menu_directories() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(appdata) = std::env::var("APPDATA") {
        let p = PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        if p.is_dir() {
            dirs.push(p);
        }
    }
    if let Ok(programdata) = std::env::var("PROGRAMDATA") {
        let p = PathBuf::from(programdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs");
        if p.is_dir() {
            dirs.push(p);
        }
    }
    dirs
}

fn collect_start_menu_shortcuts() -> Vec<PathBuf> {
    let mut out = Vec::new();
    for root in start_menu_directories() {
        collect_lnk_recursive(&root, 0, &mut out);
    }
    out
}

fn collect_lnk_recursive(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 6 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_lnk_recursive(&path, depth + 1, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("lnk"))
        {
            out.push(path);
        }
    }
}

fn open_in_explorer_select(path: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        Command::new("explorer.exe")
            .raw_arg(format!("/select,\"{path}\""))
            .spawn()
            .map_err(|e| format!("Failed to open Explorer: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Explorer is only available on Windows".to_string())
    }
}

#[cfg(windows)]
mod win {
    use super::{is_unwanted_shortcut_name, is_unwanted_target_path, AppEntry};
    use crate::core::icons::IconCache;
    use crate::core::types::IconSource;
    use std::ffi::c_void;
    use std::path::Path;
    use tracing::debug;
    use windows::core::{GUID, HSTRING, Interface, PCWSTR, PWSTR};
    use windows::Win32::Foundation::{HANDLE, HWND, SIZE};
    use windows::Win32::Graphics::Gdi::{DeleteObject, HGDIOBJ};
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;
    use windows::Win32::UI::Shell::{
        BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2,
        IShellItemImageFactory, KF_FLAG_DEFAULT, SHCreateItemFromParsingName,
        SHGetKnownFolderItem, ShellExecuteW, SIGDN_FILESYSPATH, SIGDN_NORMALDISPLAY,
        SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT,
    };
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    // System.Link.TargetParsingPath {B9B4B3FC-2B51-4A42-B5D8-324146AFCF25}, pid 2
    const PKEY_LINK_TARGET_PARSING_PATH: PROPERTYKEY = PROPERTYKEY {
        fmtid: GUID::from_u128(0xB9B4B3FC_2B51_4A42_B5D8_324146AFCF25),
        pid: 2,
    };

    pub struct ComStaGuard {
        initialized: bool,
    }

    impl ComStaGuard {
        pub fn init() -> Self {
            unsafe {
                let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                Self {
                    initialized: hr.is_ok(),
                }
            }
        }
    }

    impl Drop for ComStaGuard {
        fn drop(&mut self) {
            if self.initialized {
                unsafe {
                    CoUninitialize();
                }
            }
        }
    }

    unsafe fn pwstr_to_string_and_free(ptr: PWSTR) -> Option<String> {
        if ptr.is_null() {
            return None;
        }
        let s = ptr.to_string().ok();
        CoTaskMemFree(Some(ptr.0 as *const c_void));
        s.map(|v| v.trim().to_string()).filter(|v| !v.is_empty())
    }

    pub fn enumerate_apps_folder(icons: &IconCache) -> Vec<AppEntry> {
        let mut results = Vec::new();
        unsafe {
            let folder: IShellItem = match SHGetKnownFolderItem(
                &FOLDERID_AppsFolder,
                KF_FLAG_DEFAULT,
                HANDLE::default(),
            ) {
                Ok(f) => f,
                Err(e) => {
                    debug!("SHGetKnownFolderItem(FOLDERID_AppsFolder) failed: {e}");
                    return results;
                }
            };

            let enum_items: IEnumShellItems = match folder.BindToHandler(None, &BHID_EnumItems) {
                Ok(e) => e,
                Err(e) => {
                    debug!("BindToHandler(BHID_EnumItems) failed: {e}");
                    return results;
                }
            };

            let mut batch: [Option<IShellItem>; 32] = std::array::from_fn(|_| None);
            loop {
                let mut fetched = 0u32;
                let hr = enum_items.Next(&mut batch, Some(&mut fetched));
                if fetched == 0 {
                    break;
                }

                for slot in batch.iter_mut().take(fetched as usize) {
                    let Some(item) = slot.take() else {
                        continue;
                    };

                    let Some(display_name) = item
                        .GetDisplayName(SIGDN_NORMALDISPLAY)
                        .ok()
                        .and_then(|p| pwstr_to_string_and_free(p))
                    else {
                        continue;
                    };

                    if is_unwanted_shortcut_name(&display_name) {
                        continue;
                    }

                    let item2: Option<IShellItem2> = item.cast().ok();
                    let aumid = item2.as_ref().and_then(|i2| {
                        i2.GetString(&PKEY_AppUserModel_ID)
                            .ok()
                            .and_then(|p| pwstr_to_string_and_free(p))
                    });

                    let mut exe_path = item2.as_ref().and_then(|i2| {
                        i2.GetString(&PKEY_LINK_TARGET_PARSING_PATH)
                            .ok()
                            .and_then(|p| pwstr_to_string_and_free(p))
                    });
                    if exe_path.is_none() {
                        exe_path = item
                            .GetDisplayName(SIGDN_FILESYSPATH)
                            .ok()
                            .and_then(|p| pwstr_to_string_and_free(p));
                    }

                    if let Some(ref ep) = exe_path {
                        if is_unwanted_target_path(ep) {
                            continue;
                        }
                        if !Path::new(ep).exists() {
                            exe_path = None;
                        }
                    }

                    let Some(key_id) = aumid.clone().or_else(|| exe_path.clone()) else {
                        continue;
                    };

                    let icon_key = format!("aumid:{}", key_id.to_ascii_lowercase());
                    let icon = icons
                        .get_cached_icon(&icon_key)
                        .or_else(|| extract_icon_from_shell_item(icons, &icon_key, &item))
                        .unwrap_or_else(|| IconSource::Lucide("app-window".to_string()));

                    let exe_name = exe_path
                        .as_deref()
                        .and_then(|p| Path::new(p).file_name())
                        .map(|f| f.to_string_lossy().to_string());

                    results.push(AppEntry {
                        id: format!("app:{}", key_id.to_ascii_lowercase()),
                        name: display_name,
                        exe_name,
                        aumid,
                        exe_path,
                        lnk_path: None,
                        icon,
                    });
                }

                if hr.is_err() || (fetched as usize) < batch.len() {
                    break;
                }
            }
        }
        results
    }

    pub fn resolve_lnk_target(lnk_path: &Path) -> Option<String> {
        unsafe {
            let hpath = HSTRING::from(lnk_path.as_os_str());
            let item: IShellItem2 = SHCreateItemFromParsingName(&hpath, None).ok()?;
            let target = item
                .GetString(&PKEY_LINK_TARGET_PARSING_PATH)
                .ok()
                .and_then(|p| pwstr_to_string_and_free(p))?;
            if Path::new(&target).exists() {
                Some(target)
            } else {
                None
            }
        }
    }

    pub fn extract_icon_from_path(
        icons: &IconCache,
        icon_key: &str,
        path: &Path,
    ) -> Option<IconSource> {
        unsafe {
            let hpath = HSTRING::from(path.as_os_str());
            let item: IShellItem = SHCreateItemFromParsingName(&hpath, None).ok()?;
            extract_icon_from_shell_item(icons, icon_key, &item)
        }
    }

    unsafe fn extract_icon_from_shell_item(
        icons: &IconCache,
        icon_key: &str,
        item: &IShellItem,
    ) -> Option<IconSource> {
        let factory: IShellItemImageFactory = item.cast().ok()?;
        let size = SIZE { cx: 64, cy: 64 };
        let hbmp = factory
            .GetImage(size, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
            .or_else(|_| factory.GetImage(size, SIIGBF_RESIZETOFIT))
            .ok()?;

        if hbmp.is_invalid() {
            return None;
        }

        let res = icons.save_hbitmap_as_icon(icon_key, hbmp).ok();
        let _ = DeleteObject(HGDIOBJ(hbmp.0));
        res
    }

    pub fn shell_execute(target: &str, verb: &str) -> Result<(), String> {
        unsafe {
            let h_verb = HSTRING::from(verb);
            let h_target = HSTRING::from(target);
            let hinst = ShellExecuteW(
                HWND::default(),
                PCWSTR(h_verb.as_ptr()),
                PCWSTR(h_target.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
            if (hinst.0 as isize) <= 32 {
                Err(format!(
                    "ShellExecuteW('{verb}', '{target}') failed with code {}",
                    hinst.0 as isize
                ))
            } else {
                Ok(())
            }
        }
    }
}

#[cfg(not(windows))]
mod win {
    pub fn shell_execute(_target: &str, _verb: &str) -> Result<(), String> {
        Err("Only supported on Windows".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::db::Database;
    use tempfile::tempdir;

    #[test]
    fn app_provider_fuzzy_matches_display_name_and_exe_name() {
        let dir = tempdir().unwrap();
        let icons = Arc::new(IconCache::new(
            dir.path().join("icons"),
            dir.path().join("clipboard"),
        ));
        let provider = AppProvider::new(icons.clone());
        *provider.apps.write() = vec![
            AppEntry {
                id: "app:vscode".to_string(),
                name: "Visual Studio Code".to_string(),
                exe_name: Some("Code.exe".to_string()),
                aumid: Some("Microsoft.VisualStudioCode".to_string()),
                exe_path: Some("C:\\Users\\Test\\Code.exe".to_string()),
                lnk_path: None,
                icon: IconSource::Lucide("app-window".to_string()),
            },
            AppEntry {
                id: "app:wt".to_string(),
                name: "Windows Terminal".to_string(),
                exe_name: Some("wt.exe".to_string()),
                aumid: Some("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App".to_string()),
                exe_path: None,
                lnk_path: None,
                icon: IconSource::Lucide("terminal".to_string()),
            },
        ];

        let ctx = SearchContext {
            db: Arc::new(Database::open_in_memory().unwrap()),
            settings: Default::default(),
            icons,
        };

        let q1 = SearchQuery {
            raw: "vsc".to_string(),
            text: "vsc".to_string(),
            prefix: None,
            scope: SearchScope::Root,
            limit: 20,
        };
        let r1 = provider.search(&q1, &ctx);
        assert_eq!(r1.len(), 1);
        assert_eq!(r1[0].id, "app:vscode");
        assert!(!r1[0].match_indices.is_empty());
        assert!(r1[0].actions.iter().any(|a| a.id == "run_as_admin"));

        // Matches by executable name "wt"
        let q2 = SearchQuery {
            raw: "wt".to_string(),
            text: "wt".to_string(),
            prefix: None,
            scope: SearchScope::Root,
            limit: 20,
        };
        let r2 = provider.search(&q2, &ctx);
        assert!(r2.iter().any(|item| item.id == "app:wt"));
    }

    #[test]
    fn unwanted_shortcut_filtering_works() {
        assert!(is_unwanted_shortcut_name("Uninstall Git"));
        assert!(is_unwanted_shortcut_name("Remove App"));
        assert!(!is_unwanted_shortcut_name("Visual Studio Code"));
        assert!(is_unwanted_target_path("C:\\App\\unins000.exe"));
        assert!(!is_unwanted_target_path("C:\\App\\app.exe"));
    }
}
