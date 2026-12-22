use serde_json::json;

use crate::core::provider::{
    fuzzy_match, ExecutionContext, SearchContext, SearchProvider, SearchQuery,
};
use crate::core::types::{
    ActionDescriptor, ActionOutcome, ExecuteActionRequest, IconSource, SearchResultItem,
    SearchScope,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SystemCommandKind {
    LockScreen,
    Sleep,
    Restart,
    Shutdown,
    EmptyRecycleBin,
    ToggleMute,
    VolumeUp,
    VolumeDown,
    ToggleDarkMode,
    ShellOpen {
        target: &'static str,
        params: Option<&'static str>,
        toast: &'static str,
    },
}

struct SystemCommandDef {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    category: &'static str,
    keywords: &'static str,
    icon: &'static str,
    destructive: bool,
    confirm_title: Option<&'static str>,
    confirm_message: Option<&'static str>,
    kind: SystemCommandKind,
}

const SYSTEM_COMMANDS: &[SystemCommandDef] = &[
    // Power
    SystemCommandDef {
        id: "sys:lock",
        title: "Lock Screen",
        subtitle: "Lock Windows immediately",
        category: "System",
        keywords: "lock screen workstation sign out security win+l power",
        icon: "lock",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::LockScreen,
    },
    SystemCommandDef {
        id: "sys:sleep",
        title: "Sleep",
        subtitle: "Put the computer into sleep mode",
        category: "System",
        keywords: "sleep suspend standby power low power",
        icon: "moon",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::Sleep,
    },
    SystemCommandDef {
        id: "sys:restart",
        title: "Restart Computer",
        subtitle: "Reboot Windows immediately (asks for confirmation)",
        category: "System",
        keywords: "restart reboot power cycle reset computer pc",
        icon: "rotate-ccw",
        destructive: true,
        confirm_title: Some("Restart Computer?"),
        confirm_message: Some(
            "Windows will close all open apps and restart immediately. Any unsaved work may be lost.",
        ),
        kind: SystemCommandKind::Restart,
    },
    SystemCommandDef {
        id: "sys:shutdown",
        title: "Shut Down Computer",
        subtitle: "Power off Windows immediately (asks for confirmation)",
        category: "System",
        keywords: "shut down shutdown power off turn off halt computer pc",
        icon: "power",
        destructive: true,
        confirm_title: Some("Shut Down Computer?"),
        confirm_message: Some(
            "Windows will close all open apps and shut down immediately. Any unsaved work may be lost.",
        ),
        kind: SystemCommandKind::Shutdown,
    },
    // Maintenance
    SystemCommandDef {
        id: "sys:empty_recycle_bin",
        title: "Empty Recycle Bin",
        subtitle: "Permanently delete all items in the Windows Recycle Bin",
        category: "System",
        keywords: "empty recycle bin trash delete clean storage garbage",
        icon: "trash-2",
        destructive: true,
        confirm_title: Some("Empty Recycle Bin?"),
        confirm_message: Some(
            "All files and folders currently in the Recycle Bin will be permanently deleted and cannot be recovered.",
        ),
        kind: SystemCommandKind::EmptyRecycleBin,
    },
    // Audio
    SystemCommandDef {
        id: "sys:toggle_mute",
        title: "Toggle Mute",
        subtitle: "Mute or unmute system master audio output",
        category: "System",
        keywords: "mute unmute audio sound volume silence speaker toggle",
        icon: "volume-x",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::ToggleMute,
    },
    SystemCommandDef {
        id: "sys:volume_up",
        title: "Volume Up (+10%)",
        subtitle: "Increase system master volume by 10%",
        category: "System",
        keywords: "volume up louder increase raise sound audio speaker +10",
        icon: "volume-2",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::VolumeUp,
    },
    SystemCommandDef {
        id: "sys:volume_down",
        title: "Volume Down (-10%)",
        subtitle: "Decrease system master volume by 10%",
        category: "System",
        keywords: "volume down quieter lower decrease sound audio speaker -10",
        icon: "volume-1",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::VolumeDown,
    },
    // Appearance
    SystemCommandDef {
        id: "sys:toggle_dark_mode",
        title: "Toggle Dark / Light Mode",
        subtitle: "Switch Windows app and system theme between Dark and Light mode",
        category: "System",
        keywords: "dark light mode theme appearance personalize color night day",
        icon: "sun",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::ToggleDarkMode,
    },
    // System Utilities & Windows Settings Deep Links
    SystemCommandDef {
        id: "sys:task_manager",
        title: "Task Manager",
        subtitle: "Open Windows Task Manager (taskmgr.exe)",
        category: "System",
        keywords: "task manager taskmgr processes performance cpu ram gpu",
        icon: "activity",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::ShellOpen {
            target: "taskmgr.exe",
            params: None,
            toast: "Opened Task Manager",
        },
    },
    SystemCommandDef {
        id: "sys:settings_display",
        title: "Display Settings",
        subtitle: "Open Windows Display & Monitor Settings",
        category: "System",
        keywords: "display monitor screen resolution scale refresh rate hdr settings",
        icon: "monitor",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::ShellOpen {
            target: "ms-settings:display",
            params: None,
            toast: "Opened Display Settings",
        },
    },
    SystemCommandDef {
        id: "sys:settings_bluetooth",
        title: "Bluetooth & Devices",
        subtitle: "Open Windows Bluetooth & Devices Settings",
        category: "System",
        keywords: "bluetooth devices headphones mouse keyboard pair audio settings",
        icon: "bluetooth",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::ShellOpen {
            target: "ms-settings:bluetooth",
            params: None,
            toast: "Opened Bluetooth & Devices",
        },
    },
    SystemCommandDef {
        id: "sys:settings_wifi",
        title: "Wi-Fi & Network",
        subtitle: "Open Windows Wi-Fi & Network Settings",
        category: "System",
        keywords: "wifi wi-fi wireless network internet ethernet settings",
        icon: "wifi",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::ShellOpen {
            target: "ms-settings:network-wifi",
            params: None,
            toast: "Opened Wi-Fi & Network Settings",
        },
    },
    SystemCommandDef {
        id: "sys:settings_sound",
        title: "Sound Settings",
        subtitle: "Open Windows Sound Output & Input Settings",
        category: "System",
        keywords: "sound audio speakers microphone output input mixer settings",
        icon: "volume-2",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::ShellOpen {
            target: "ms-settings:sound",
            params: None,
            toast: "Opened Sound Settings",
        },
    },
    SystemCommandDef {
        id: "sys:settings_apps",
        title: "Installed Apps",
        subtitle: "Manage and uninstall installed Windows apps",
        category: "System",
        keywords: "installed apps programs uninstall remove software features settings",
        icon: "package",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::ShellOpen {
            target: "ms-settings:appsfeatures",
            params: None,
            toast: "Opened Installed Apps",
        },
    },
    SystemCommandDef {
        id: "sys:settings_startup",
        title: "Startup Apps",
        subtitle: "Manage applications launched at Windows sign-in",
        category: "System",
        keywords: "startup apps boot autostart login programs settings",
        icon: "zap",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::ShellOpen {
            target: "ms-settings:startupapps",
            params: None,
            toast: "Opened Startup Apps",
        },
    },
    SystemCommandDef {
        id: "sys:settings_update",
        title: "Windows Update",
        subtitle: "Check for Windows updates and security patches",
        category: "System",
        keywords: "windows update patch upgrade security check settings",
        icon: "download",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::ShellOpen {
            target: "ms-settings:windowsupdate",
            params: None,
            toast: "Opened Windows Update",
        },
    },
    SystemCommandDef {
        id: "sys:env_vars",
        title: "Environment Variables",
        subtitle: "Edit Windows user and system environment variables (PATH)",
        category: "System",
        keywords: "environment variables env path sysdm system properties",
        icon: "sliders",
        destructive: false,
        confirm_title: None,
        confirm_message: None,
        kind: SystemCommandKind::ShellOpen {
            target: "rundll32.exe",
            params: Some("sysdm.cpl,EditEnvironmentVariables"),
            toast: "Opened Environment Variables",
        },
    },
];

pub struct SystemProvider;

impl Default for SystemProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemProvider {
    pub fn new() -> Self {
        Self
    }

    fn build_item(
        &self,
        cmd: &SystemCommandDef,
        score: f64,
        match_indices: Vec<u32>,
    ) -> SearchResultItem {
        let mut run_action = ActionDescriptor::new("run", cmd.title)
            .shortcut("Enter")
            .icon(cmd.icon);
        if cmd.destructive {
            run_action = run_action.destructive();
        }
        let pin_action = ActionDescriptor::new("hydra:toggle_pin", "Toggle Pin")
            .shortcut("Ctrl+P")
            .icon("pin");

        SearchResultItem {
            id: cmd.id.to_string(),
            provider_id: self.id().to_string(),
            title: cmd.title.to_string(),
            subtitle: Some(cmd.subtitle.to_string()),
            category: cmd.category.to_string(),
            score,
            match_indices,
            icon: IconSource::Lucide(cmd.icon.to_string()),
            accessory_text: None,
            accessory_tag: Some(if cmd.destructive {
                "Confirm".to_string()
            } else {
                "System".to_string()
            }),
            pinned: false,
            actions: vec![run_action, pin_action],
        }
    }
}

fn is_confirmed(payload: &Option<serde_json::Value>) -> bool {
    payload
        .as_ref()
        .and_then(|v| v.get("confirmed"))
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
}

fn build_confirmed_request(action: &ExecuteActionRequest) -> ExecuteActionRequest {
    let mut payload_obj = match &action.payload {
        Some(serde_json::Value::Object(map)) => map.clone(),
        _ => serde_json::Map::new(),
    };
    payload_obj.insert("confirmed".to_string(), json!(true));
    ExecuteActionRequest {
        provider_id: action.provider_id.clone(),
        item_id: action.item_id.clone(),
        action_id: action.action_id.clone(),
        payload: Some(serde_json::Value::Object(payload_obj)),
    }
}

impl SearchProvider for SystemProvider {
    fn id(&self) -> &'static str {
        "system"
    }

    fn name(&self) -> &'static str {
        "System Commands"
    }

    fn search(&self, query: &SearchQuery, _ctx: &SearchContext) -> Vec<SearchResultItem> {
        if query.scope != SearchScope::Root || query.prefix.is_some() {
            return Vec::new();
        }

        let needle = query.text.trim();
        if needle.is_empty() {
            return Vec::new();
        }

        let mut results = Vec::new();
        for cmd in SYSTEM_COMMANDS {
            if let Some((score, indices)) = fuzzy_match(needle, cmd.title) {
                results.push(self.build_item(cmd, score as f64 + 120.0, indices));
            } else if let Some((kw_score, _)) = fuzzy_match(needle, cmd.keywords) {
                results.push(self.build_item(cmd, kw_score as f64 * 0.8 + 45.0, Vec::new()));
            }
        }
        results
    }

    fn execute(
        &self,
        action: &ExecuteActionRequest,
        _ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        let Some(cmd) = SYSTEM_COMMANDS.iter().find(|c| c.id == action.item_id) else {
            return Err(format!("Unknown system command: {}", action.item_id));
        };

        // Guard destructive system commands behind Hydra's native confirmation dialog
        if cmd.destructive && !is_confirmed(&action.payload) {
            let title = cmd.confirm_title.unwrap_or(cmd.title);
            let message = cmd
                .confirm_message
                .unwrap_or("Are you sure you want to execute this system command?");
            return Ok(ActionOutcome::confirm(
                title,
                message,
                build_confirmed_request(action),
            ));
        }

        execute_system_command(cmd.kind)
    }
}

#[cfg(windows)]
fn execute_system_command(kind: SystemCommandKind) -> Result<ActionOutcome, String> {
    win32::execute_system_command(kind)
}

#[cfg(not(windows))]
fn execute_system_command(_kind: SystemCommandKind) -> Result<ActionOutcome, String> {
    Err("System commands are only supported on Windows".to_string())
}

#[cfg(windows)]
mod win32 {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::process::CommandExt;
    use std::process::Command;

    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{
        E_UNEXPECTED, HWND, LPARAM, RPC_E_CHANGED_MODE, S_FALSE, S_OK, WPARAM,
    };
    use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
    use windows::Win32::Media::Audio::{
        eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
    };
    use windows::Win32::System::Power::SetSuspendState;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_READ, KEY_SET_VALUE, REG_DWORD, REG_OPTION_NON_VOLATILE, RRF_RT_REG_DWORD,
    };
    use windows::Win32::UI::Shell::{
        SHEmptyRecycleBinW, ShellExecuteW, SHERB_NOCONFIRMATION, SHERB_NOPROGRESSUI,
        SHERB_NOSOUND,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, SW_SHOWNORMAL, WM_SETTINGCHANGE,
    };

    use super::SystemCommandKind;
    use crate::core::types::ActionOutcome;

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    #[link(name = "user32")]
    extern "system" {
        fn LockWorkStation() -> i32;
    }

    struct ComGuard {
        should_uninit: bool,
    }

    impl ComGuard {
        fn init_mta() -> Self {
            unsafe {
                let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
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

    fn to_wide_null(s: &str) -> Vec<u16> {
        std::ffi::OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    /// Holds the COM interface BEFORE the guard so `IAudioEndpointVolume` always
    /// drops (releases) before `CoUninitialize()` runs.
    struct AudioEndpointHandle {
        endpoint: IAudioEndpointVolume,
        _guard: ComGuard,
    }

    fn get_default_audio_endpoint_volume() -> Result<AudioEndpointHandle, String> {
        let guard = ComGuard::init_mta();
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
                    .map_err(|e| format!("Failed to create MMDeviceEnumerator: {e}"))?;
            let device = enumerator
                .GetDefaultAudioEndpoint(eRender, eConsole)
                .map_err(|e| format!("No default audio playback device found: {e}"))?;
            let endpoint: IAudioEndpointVolume = device
                .Activate(CLSCTX_ALL, None)
                .map_err(|e| format!("Failed to activate IAudioEndpointVolume: {e}"))?;
            Ok(AudioEndpointHandle {
                endpoint,
                _guard: guard,
            })
        }
    }

    fn toggle_mute() -> Result<ActionOutcome, String> {
        let audio = get_default_audio_endpoint_volume()?;
        unsafe {
            let currently_muted = audio
                .endpoint
                .GetMute()
                .map_err(|e| format!("Failed to read mute state: {e}"))?
                .as_bool();
            let next_muted = !currently_muted;
            audio
                .endpoint
                .SetMute(next_muted, std::ptr::null())
                .map_err(|e| format!("Failed to update mute state: {e}"))?;
            let pct = audio
                .endpoint
                .GetMasterVolumeLevelScalar()
                .map(|v| (v * 100.0).round() as u32)
                .unwrap_or(0);
            if next_muted {
                Ok(ActionOutcome::toast("Audio muted"))
            } else {
                Ok(ActionOutcome::toast(format!("Audio unmuted ({pct}%)")))
            }
        }
    }

    fn adjust_volume(delta: f32) -> Result<ActionOutcome, String> {
        let audio = get_default_audio_endpoint_volume()?;
        unsafe {
            let current = audio
                .endpoint
                .GetMasterVolumeLevelScalar()
                .map_err(|e| format!("Failed to read master volume: {e}"))?;
            let next = (current + delta).clamp(0.0, 1.0);
            audio
                .endpoint
                .SetMasterVolumeLevelScalar(next, std::ptr::null())
                .map_err(|e| format!("Failed to set master volume: {e}"))?;
            if delta > 0.0 {
                if let Ok(muted) = audio.endpoint.GetMute() {
                    if muted.as_bool() {
                        let _ = audio.endpoint.SetMute(false, std::ptr::null());
                    }
                }
            }
            let pct = (next * 100.0).round() as u32;
            Ok(ActionOutcome::toast(format!("Volume: {pct}%")))
        }
    }

    fn toggle_dark_light_mode() -> Result<ActionOutcome, String> {
        unsafe {
            let subkey = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
            let mut current_light: u32 = 0;
            let mut data_size = size_of::<u32>() as u32;
            let read_status = RegGetValueW(
                HKEY_CURRENT_USER,
                subkey,
                w!("AppsUseLightTheme"),
                RRF_RT_REG_DWORD,
                None,
                Some(&mut current_light as *mut u32 as *mut c_void),
                Some(&mut data_size),
            );
            let is_currently_light = read_status.is_ok() && current_light != 0;
            let next_val: u32 = if is_currently_light { 0 } else { 1 };

            let mut hkey = HKEY::default();
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey,
                0,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_READ | KEY_SET_VALUE,
                None,
                &mut hkey,
                None,
            )
            .ok()
            .map_err(|e| format!("Failed to open Personalize registry key: {e}"))?;

            let bytes = next_val.to_le_bytes();
            let r1 = RegSetValueExW(hkey, w!("AppsUseLightTheme"), 0, REG_DWORD, Some(&bytes));
            let r2 = RegSetValueExW(hkey, w!("SystemUsesLightTheme"), 0, REG_DWORD, Some(&bytes));
            let _ = RegCloseKey(hkey);

            r1.ok()
                .map_err(|e| format!("Failed to write AppsUseLightTheme: {e}"))?;
            r2.ok()
                .map_err(|e| format!("Failed to write SystemUsesLightTheme: {e}"))?;

            // Notify Windows Explorer, DWM, and running UWP/WinUI apps immediately
            let param = to_wide_null("ImmersiveColorSet");
            let _ = SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                WPARAM(0),
                LPARAM(param.as_ptr() as isize),
                SMTO_ABORTIFHUNG,
                1000,
                None,
            );

            if next_val == 0 {
                Ok(ActionOutcome::toast("Switched Windows to Dark Mode"))
            } else {
                Ok(ActionOutcome::toast("Switched Windows to Light Mode"))
            }
        }
    }

    fn shell_open(target: &str, params: Option<&str>, toast: &str) -> Result<ActionOutcome, String> {
        let wide_target = to_wide_null(target);
        let wide_params = params.map(to_wide_null);
        unsafe {
            let params_ptr = wide_params
                .as_ref()
                .map(|v| PCWSTR(v.as_ptr()))
                .unwrap_or(PCWSTR::null());
            let hinst = ShellExecuteW(
                HWND::default(),
                w!("open"),
                PCWSTR(wide_target.as_ptr()),
                params_ptr,
                PCWSTR::null(),
                SW_SHOWNORMAL,
            );
            if (hinst.0 as isize) <= 32 {
                return Err(format!(
                    "Failed to open '{}' (ShellExecute code {})",
                    target, hinst.0 as isize
                ));
            }
            Ok(ActionOutcome::hide_with_message(toast))
        }
    }

    fn run_shutdown(flag: &str, msg: &str) -> Result<ActionOutcome, String> {
        let status = Command::new("shutdown.exe")
            .args([flag, "/t", "0"])
            .creation_flags(CREATE_NO_WINDOW)
            .status()
            .map_err(|e| format!("Failed to invoke shutdown.exe: {e}"))?;
        if !status.success() {
            return Err(format!("shutdown.exe exited with status {status}"));
        }
        Ok(ActionOutcome::hide_with_message(msg))
    }

    pub fn execute_system_command(kind: SystemCommandKind) -> Result<ActionOutcome, String> {
        match kind {
            SystemCommandKind::LockScreen => unsafe {
                if LockWorkStation() == 0 {
                    return Err("LockWorkStation failed".to_string());
                }
                Ok(ActionOutcome::hide_with_message("Locking screen"))
            },
            SystemCommandKind::Sleep => unsafe {
                if !SetSuspendState(false, false, false).as_bool() {
                    return Err("SetSuspendState failed to enter sleep mode".to_string());
                }
                Ok(ActionOutcome::hide_with_message("Putting computer to sleep"))
            },
            SystemCommandKind::Restart => run_shutdown("/r", "Restarting computer..."),
            SystemCommandKind::Shutdown => run_shutdown("/s", "Shutting down computer..."),
            SystemCommandKind::EmptyRecycleBin => unsafe {
                let res = SHEmptyRecycleBinW(
                    HWND::default(),
                    PCWSTR::null(),
                    SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND,
                );
                match res {
                    Ok(()) => Ok(ActionOutcome::toast("Recycle Bin emptied")),
                    Err(err) if err.code() == E_UNEXPECTED => {
                        Ok(ActionOutcome::toast("Recycle Bin is already empty"))
                    }
                    Err(err) => Err(format!("Failed to empty Recycle Bin: {err}")),
                }
            },
            SystemCommandKind::ToggleMute => toggle_mute(),
            SystemCommandKind::VolumeUp => adjust_volume(0.10),
            SystemCommandKind::VolumeDown => adjust_volume(-0.10),
            SystemCommandKind::ToggleDarkMode => toggle_dark_light_mode(),
            SystemCommandKind::ShellOpen {
                target,
                params,
                toast,
            } => shell_open(target, params, toast),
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
            shared_settings: None,
            icons,
            window_mgr: Arc::new(WindowManager::new()),
            events: Arc::new(crate::core::events::EventBus::new()),
        };
        (sctx, ectx, dir)
    }

    #[test]
    fn search_finds_system_commands_by_title_and_keywords() {
        let (sctx, _ectx, _dir) = test_contexts();
        let provider = SystemProvider::new();

        let q = SearchQuery {
            raw: "dark mode".to_string(),
            text: "dark mode".to_string(),
            prefix: None,
            scope: SearchScope::Root,
            limit: 20,
        };
        let res = provider.search(&q, &sctx);
        assert!(res.iter().any(|i| i.id == "sys:toggle_dark_mode"));

        let q_env = SearchQuery {
            raw: "env".to_string(),
            text: "env".to_string(),
            prefix: None,
            scope: SearchScope::Root,
            limit: 20,
        };
        let res_env = provider.search(&q_env, &sctx);
        assert!(res_env.iter().any(|i| i.id == "sys:env_vars"));

        // Empty query should not flood Root Search
        let q_empty = SearchQuery {
            raw: String::new(),
            text: String::new(),
            prefix: None,
            scope: SearchScope::Root,
            limit: 20,
        };
        assert!(provider.search(&q_empty, &sctx).is_empty());
    }

    #[test]
    fn destructive_commands_require_confirmation_payload() {
        let (_sctx, ectx, _dir) = test_contexts();
        let provider = SystemProvider::new();

        for item_id in ["sys:restart", "sys:shutdown", "sys:empty_recycle_bin"] {
            // Missing payload -> must return confirm outcome
            let req = ExecuteActionRequest {
                provider_id: "system".to_string(),
                item_id: item_id.to_string(),
                action_id: "run".to_string(),
                payload: None,
            };
            let outcome = provider.execute(&req, &ectx).unwrap();
            assert_eq!(outcome.kind, "confirm", "expected confirm for {item_id}");
            assert!(outcome.confirm_title.is_some());
            assert!(outcome.confirm_message.is_some());
            let next = outcome.confirm_action.expect("confirm_action must be set");
            assert_eq!(next.item_id, item_id);
            assert_eq!(
                next.payload
                    .as_ref()
                    .and_then(|v| v.get("confirmed"))
                    .and_then(|v| v.as_bool()),
                Some(true)
            );

            // Explicit confirmed: false -> still requires confirm
            let req_false = ExecuteActionRequest {
                provider_id: "system".to_string(),
                item_id: item_id.to_string(),
                action_id: "run".to_string(),
                payload: Some(json!({ "confirmed": false })),
            };
            let outcome_false = provider.execute(&req_false, &ectx).unwrap();
            assert_eq!(
                outcome_false.kind, "confirm",
                "expected confirm when confirmed=false for {item_id}"
            );
        }
    }
}
