#![allow(dead_code)]

pub mod autostart;
pub mod dialogs;
pub mod hotkeys;
pub mod tray;
pub mod win32_window;

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use global_hotkey::hotkey::HotKey;
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};
use hydra_core::core::types::AppSettings;
use hydra_core::core::window_mgr::WindowManager;
use single_instance::SingleInstance;
use tokio::sync::{broadcast, mpsc};
use tracing::{info, warn};
use tray_icon::menu::MenuEvent;
use tray_icon::{MouseButton, MouseButtonState, TrayIconEvent};

#[allow(unused_imports)]
pub use win32_window::{
    apply_window_style, extract_hwnd, hide_window_native, is_window_visible_native,
    prepare_show_on_cursor_monitor,
};

#[cfg(windows)]
const WM_PLATFORM_CMD: u32 = windows::Win32::UI::WindowsAndMessaging::WM_USER + 1;

#[derive(Debug, Clone)]
pub enum PlatformEvent {
    ToggleLauncher,
    OpenClipboard,
    OpenSettings,
    TriggerReindex,
    QuitRequested,
    HotkeyError(String),
}

#[derive(Debug, Clone)]
pub enum PlatformCommand {
    RebindHotkeys {
        hotkey: String,
        clipboard_hotkey: String,
    },
    Shutdown,
}

/// Handle returned by [`start_platform_thread`] allowing Iced subscriptions to listen for
/// native tray/hotkey events and commands to rebind hotkeys or shut down the Win32 loop cleanly.
#[derive(Clone)]
pub struct PlatformBridge {
    cmd_tx: mpsc::UnboundedSender<PlatformCommand>,
    event_tx: broadcast::Sender<PlatformEvent>,
    win32_thread_id: Arc<AtomicU32>,
    startup_hotkey_error: Arc<Mutex<Option<String>>>,
}

impl PlatformBridge {
    pub fn subscribe(&self) -> broadcast::Receiver<PlatformEvent> {
        self.event_tx.subscribe()
    }

    pub fn take_startup_hotkey_error(&self) -> Option<String> {
        self.startup_hotkey_error
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .take()
    }

    pub fn send_command(&self, cmd: PlatformCommand) {
        let _ = self.cmd_tx.send(cmd);
        self.wake_win32_loop();
    }

    pub fn rebind_hotkeys(&self, hotkey: String, clipboard_hotkey: String) {
        self.send_command(PlatformCommand::RebindHotkeys {
            hotkey,
            clipboard_hotkey,
        });
    }

    pub fn shutdown(&self) {
        self.send_command(PlatformCommand::Shutdown);
    }

    pub fn bridge_id(&self) -> usize {
        Arc::as_ptr(&self.win32_thread_id) as usize
    }

    fn wake_win32_loop(&self) {
        #[cfg(windows)]
        {
            let tid = self.win32_thread_id.load(Ordering::SeqCst);
            if tid != 0 {
                unsafe {
                    use windows::Win32::Foundation::{LPARAM, WPARAM};
                    use windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW;
                    let _ = PostThreadMessageW(tid, WM_PLATFORM_CMD, WPARAM(0), LPARAM(0));
                }
            }
        }
    }
}

/// Keeps the OS-level single-instance mutex alive for the lifetime of the Hydra process.
pub struct SingleInstanceGuard {
    _inner: SingleInstance,
}

/// Attempts to acquire the Hydra single-instance lock. Returns `None` if another instance
/// of Hydra is already running.
pub fn acquire_single_instance() -> Option<SingleInstanceGuard> {
    match SingleInstance::new("com.hydra.launcher.single-instance") {
        Ok(instance) if instance.is_single() => Some(SingleInstanceGuard { _inner: instance }),
        Ok(_) => None,
        Err(e) => {
            warn!("SingleInstance lock error (continuing): {e}");
            None
        }
    }
}

pub fn resolve_acrylic_tint(settings: &AppSettings) -> ((u8, u8, u8, u8), bool) {
    WindowManager::acrylic_tint_for(
        &settings.theme,
        &settings.theme_preset,
        settings.has_custom_bg_image(),
    )
}

#[derive(Default)]
struct ActiveHotkeys {
    main: Option<HotKey>,
    clipboard: Option<HotKey>,
}

/// Spawns a dedicated Win32 OS thread running a 0%-CPU `GetMessageW` pump that owns the
/// Windows System Tray icon and Global Hotkey registrations, forwarding all events via
/// push handlers to [`PlatformBridge`].
pub fn start_platform_thread(hotkey: &str, clipboard_hotkey: &str) -> PlatformBridge {
    let (cmd_tx, cmd_rx) = mpsc::unbounded_channel::<PlatformCommand>();
    let (event_tx, _) = broadcast::channel::<PlatformEvent>(32);
    let win32_thread_id = Arc::new(AtomicU32::new(0));
    let startup_hotkey_error = Arc::new(Mutex::new(None));

    let bridge = PlatformBridge {
        cmd_tx,
        event_tx: event_tx.clone(),
        win32_thread_id: Arc::clone(&win32_thread_id),
        startup_hotkey_error: Arc::clone(&startup_hotkey_error),
    };

    let initial_hotkey = hotkey.to_string();
    let initial_cb_hotkey = clipboard_hotkey.to_string();
    let (ready_tx, ready_rx) = std::sync::mpsc::sync_channel::<()>(1);

    let spawn_res = std::thread::Builder::new()
        .name("hydra-platform-win32".to_string())
        .spawn(move || {
            run_platform_loop(
                initial_hotkey,
                initial_cb_hotkey,
                cmd_rx,
                event_tx,
                win32_thread_id,
                startup_hotkey_error,
                ready_tx,
            );
        });

    if let Err(e) = spawn_res {
        warn!("Failed to spawn platform Win32 thread: {e}");
    } else {
        // Wait briefly so the Win32 message queue & thread ID are ready before returning.
        let _ = ready_rx.recv_timeout(std::time::Duration::from_millis(500));
    }

    bridge
}

fn register_hotkeys(
    manager: &GlobalHotKeyManager,
    active: &Mutex<ActiveHotkeys>,
    hotkey_str: &str,
    clipboard_hotkey_str: &str,
) -> Result<(), String> {
    let mut guard = active.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(prev) = guard.main.take() {
        let _ = manager.unregister(prev);
    }
    if let Some(prev) = guard.clipboard.take() {
        let _ = manager.unregister(prev);
    }

    let mut errors = Vec::new();
    let main_trimmed = hotkey_str.trim();
    if !main_trimmed.is_empty() {
        match hotkeys::parse_hotkey(main_trimmed) {
            Ok(hk) => {
                if let Err(e) = manager.register(hk) {
                    let msg = format!("Could not register main hotkey '{main_trimmed}': {e}");
                    warn!("{msg}");
                    errors.push(msg);
                } else {
                    info!("Registered global hotkey: {main_trimmed}");
                    guard.main = Some(hk);
                }
            }
            Err(e) => {
                warn!("{e}");
                errors.push(e);
            }
        }
    }

    let cb_trimmed = clipboard_hotkey_str.trim();
    if !cb_trimmed.is_empty() && !cb_trimmed.eq_ignore_ascii_case(main_trimmed) {
        match hotkeys::parse_hotkey(cb_trimmed) {
            Ok(hk) => {
                if let Err(e) = manager.register(hk) {
                    let msg = format!("Could not register clipboard hotkey '{cb_trimmed}': {e}");
                    warn!("{msg}");
                    errors.push(msg);
                } else {
                    info!("Registered clipboard hotkey: {cb_trimmed}");
                    guard.clipboard = Some(hk);
                }
            }
            Err(e) => {
                warn!("{e}");
                errors.push(e);
            }
        }
    }

    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors.join("; "))
    }
}

fn run_platform_loop(
    initial_hotkey: String,
    initial_cb_hotkey: String,
    mut cmd_rx: mpsc::UnboundedReceiver<PlatformCommand>,
    event_tx: broadcast::Sender<PlatformEvent>,
    win32_thread_id: Arc<AtomicU32>,
    startup_hotkey_error: Arc<Mutex<Option<String>>>,
    ready_tx: std::sync::mpsc::SyncSender<()>,
) {
    let active_hotkeys = Arc::new(Mutex::new(ActiveHotkeys::default()));

    // Install 0%-CPU push handlers BEFORE creating tray/hotkeys so no early events are missed.
    let tray_tx = event_tx.clone();
    TrayIconEvent::set_event_handler(Some(move |event| {
        if let TrayIconEvent::Click {
            button: MouseButton::Left,
            button_state: MouseButtonState::Up,
            ..
        } = event
        {
            let _ = tray_tx.send(PlatformEvent::ToggleLauncher);
        }
    }));

    let menu_tx = event_tx.clone();
    MenuEvent::set_event_handler(Some(Arc::new(move |event: MenuEvent| {
        if let Some(ev) = tray::map_menu_event_id(event.id().as_ref()) {
            let _ = menu_tx.send(ev);
        }
    })));

    let hk_tx = event_tx.clone();
    let hk_ids = Arc::clone(&active_hotkeys);
    GlobalHotKeyEvent::set_event_handler(Some(move |event: GlobalHotKeyEvent| {
        if event.state() != HotKeyState::Pressed {
            return;
        }
        let guard = hk_ids.lock().unwrap_or_else(|p| p.into_inner());
        if guard.main.is_some_and(|h| h.id() == event.id()) {
            let _ = hk_tx.send(PlatformEvent::ToggleLauncher);
        } else if guard.clipboard.is_some_and(|h| h.id() == event.id()) {
            let _ = hk_tx.send(PlatformEvent::OpenClipboard);
        }
    }));

    let mut tray_icon_guard = match tray::create_tray_icon() {
        Ok(icon) => Some(icon),
        Err(e) => {
            warn!("System tray initialization failed: {e}");
            None
        }
    };

    let hotkey_manager = match GlobalHotKeyManager::new() {
        Ok(mgr) => {
            if let Err(err) =
                register_hotkeys(&mgr, &active_hotkeys, &initial_hotkey, &initial_cb_hotkey)
            {
                *startup_hotkey_error
                    .lock()
                    .unwrap_or_else(|p| p.into_inner()) = Some(err.clone());
                let _ = event_tx.send(PlatformEvent::HotkeyError(err));
            }
            Some(mgr)
        }
        Err(e) => {
            let msg = format!("Failed to initialize global hotkey manager: {e}");
            warn!("{msg}");
            *startup_hotkey_error
                .lock()
                .unwrap_or_else(|p| p.into_inner()) = Some(msg.clone());
            let _ = event_tx.send(PlatformEvent::HotkeyError(msg));
            None
        }
    };

    #[cfg(windows)]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::Threading::GetCurrentThreadId;
        use windows::Win32::UI::WindowsAndMessaging::{
            DispatchMessageW, GetMessageW, PeekMessageW, PostQuitMessage, TranslateMessage, MSG,
            PM_NOREMOVE,
        };

        unsafe {
            // Force creation of this thread's Win32 message queue before exposing its TID.
            let mut init_msg = MSG::default();
            let _ = PeekMessageW(&mut init_msg, HWND::default(), 0, 0, PM_NOREMOVE);
            win32_thread_id.store(GetCurrentThreadId(), Ordering::SeqCst);
            let _ = ready_tx.send(());

            let mut msg = MSG::default();
            loop {
                let ret = GetMessageW(&mut msg, HWND::default(), 0, 0).0;
                if ret <= 0 {
                    if ret < 0 {
                        warn!("Platform Win32 GetMessageW error ({ret}); exiting loop");
                    }
                    break;
                }

                if msg.message == WM_PLATFORM_CMD {
                    let mut should_quit = false;
                    while let Ok(cmd) = cmd_rx.try_recv() {
                        match cmd {
                            PlatformCommand::RebindHotkeys {
                                hotkey,
                                clipboard_hotkey,
                            } => {
                                if let Some(ref mgr) = hotkey_manager {
                                    if let Err(err) = register_hotkeys(
                                        mgr,
                                        &active_hotkeys,
                                        &hotkey,
                                        &clipboard_hotkey,
                                    ) {
                                        let _ = event_tx.send(PlatformEvent::HotkeyError(err));
                                    }
                                }
                            }
                            PlatformCommand::Shutdown => {
                                should_quit = true;
                            }
                        }
                    }
                    if should_quit {
                        if let Some(ref mgr) = hotkey_manager {
                            let mut guard = active_hotkeys
                                .lock()
                                .unwrap_or_else(|p| p.into_inner());
                            if let Some(hk) = guard.main.take() {
                                let _ = mgr.unregister(hk);
                            }
                            if let Some(hk) = guard.clipboard.take() {
                                let _ = mgr.unregister(hk);
                            }
                        }
                        tray_icon_guard.take();
                        PostQuitMessage(0);
                    }
                    continue;
                }

                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (win32_thread_id, ready_tx.send(()));
        while let Some(cmd) = cmd_rx.blocking_recv() {
            match cmd {
                PlatformCommand::RebindHotkeys {
                    hotkey,
                    clipboard_hotkey,
                } => {
                    if let Some(ref mgr) = hotkey_manager {
                        if let Err(err) =
                            register_hotkeys(mgr, &active_hotkeys, &hotkey, &clipboard_hotkey)
                        {
                            let _ = event_tx.send(PlatformEvent::HotkeyError(err));
                        }
                    }
                }
                PlatformCommand::Shutdown => break,
            }
        }
        drop(tray_icon_guard);
    }

    win32_thread_id.store(0, Ordering::SeqCst);
}
