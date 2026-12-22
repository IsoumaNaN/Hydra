#![allow(dead_code)]

use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::stream::BoxStream;
use futures::StreamExt;
use hydra_core::core::events::{EventBus, HydraEvent};
use hydra_core::core::types::{
    ActionDescriptor, ActionOutcome, AppSettings, CalculatorResult, ClipboardEntry,
    ExecuteActionRequest, FilePreview, IndexStats, Quicklink, SearchRequest, SearchResultItem,
    SearchScope,
};
use hydra_core::HydraRuntime;
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::widget::operation;
use iced::widget::scrollable::AbsoluteOffset;
use iced::{window, Color, Element, Subscription, Task, Theme};
use tracing::warn;

use crate::icons::IconStore;
use crate::platform::{self, PlatformBridge, PlatformEvent};
use crate::theme::particles::ParticleEngine;
use crate::theme::{preset_meta, ThemePalette};
use crate::views;

pub const LAUNCHER_WIDTH: f32 = 750.0;
pub const LAUNCHER_HEIGHT: f32 = 490.0;
const ROW_STRIDE_PX: f32 = 39.0;
const VISIBLE_LIST_HEIGHT_PX: f32 = 360.0;
const FOCUS_LOSS_DEBOUNCE: Duration = Duration::from_millis(80);
const TOAST_DURATION: Duration = Duration::from_secs(2);

pub fn search_input_id() -> iced::widget::Id {
    iced::widget::Id::new("hydra-search-input")
}

pub fn results_scroll_id() -> iced::widget::Id {
    iced::widget::Id::new("hydra-results-scroll")
}

pub fn actions_input_id() -> iced::widget::Id {
    iced::widget::Id::new("hydra-actions-input")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FileFilter {
    #[default]
    All,
    Folders,
    Docs,
    Code,
    Images,
}

impl FileFilter {
    pub const ALL: &'static [Self] = &[
        Self::All,
        Self::Folders,
        Self::Docs,
        Self::Code,
        Self::Images,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Folders => "Folders",
            Self::Docs => "Docs",
            Self::Code => "Code",
            Self::Images => "Images",
        }
    }

    pub fn matches_item(self, item: &SearchResultItem) -> bool {
        if self == Self::All {
            return true;
        }
        let is_folder = is_folder_item(item);
        if self == Self::Folders {
            return is_folder;
        }
        if is_folder {
            return false;
        }
        let ext = file_extension(&item.title);
        match self {
            Self::Docs => matches!(
                ext.as_str(),
                "pdf"
                    | "doc"
                    | "docx"
                    | "txt"
                    | "md"
                    | "markdown"
                    | "rtf"
                    | "odt"
                    | "xls"
                    | "xlsx"
                    | "csv"
                    | "ppt"
                    | "pptx"
                    | "epub"
                    | "log"
            ),
            Self::Code => matches!(
                ext.as_str(),
                "rs" | "ts"
                    | "tsx"
                    | "js"
                    | "jsx"
                    | "py"
                    | "go"
                    | "java"
                    | "kt"
                    | "c"
                    | "h"
                    | "cpp"
                    | "hpp"
                    | "cs"
                    | "rb"
                    | "php"
                    | "swift"
                    | "sh"
                    | "ps1"
                    | "bat"
                    | "sql"
                    | "html"
                    | "css"
                    | "scss"
                    | "json"
                    | "yaml"
                    | "yml"
                    | "toml"
                    | "xml"
                    | "ini"
                    | "vue"
                    | "svelte"
                    | "zig"
                    | "lua"
                    | "dockerfile"
                    | "makefile"
            ),
            Self::Images => matches!(
                ext.as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif"
            ),
            Self::All | Self::Folders => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ClipboardFilter {
    #[default]
    All,
    Text,
    Images,
    Pinned,
}

impl ClipboardFilter {
    pub const ALL: &'static [Self] = &[Self::All, Self::Text, Self::Images, Self::Pinned];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::Text => "Text",
            Self::Images => "Images",
            Self::Pinned => "Pinned",
        }
    }

    pub fn as_query_str(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Text => "text",
            Self::Images => "image",
            Self::Pinned => "pinned",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum ProcessFilter {
    #[default]
    All,
    HighMemory,
    Ports,
}

impl ProcessFilter {
    pub const ALL: &'static [Self] = &[Self::All, Self::HighMemory, Self::Ports];

    pub fn label(self) -> &'static str {
        match self {
            Self::All => "All",
            Self::HighMemory => "High Memory",
            Self::Ports => "Listening Ports",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum SettingsTab {
    #[default]
    General,
    Themes,
    FileSearch,
    Clipboard,
    Quicklinks,
}

impl SettingsTab {
    pub const ALL: &'static [Self] = &[
        Self::General,
        Self::Themes,
        Self::FileSearch,
        Self::Clipboard,
        Self::Quicklinks,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::Themes => "Themes",
            Self::FileSearch => "File Search",
            Self::Clipboard => "Clipboard",
            Self::Quicklinks => "Quicklinks",
        }
    }

    pub fn icon_name(self) -> &'static str {
        match self {
            Self::General => "sliders",
            Self::Themes => "palette",
            Self::FileSearch => "search",
            Self::Clipboard => "clipboard",
            Self::Quicklinks => "globe",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HotkeySlot {
    Main,
    Clipboard,
}

#[derive(Debug, Clone)]
pub struct QuicklinkDraft {
    pub id: Option<String>,
    pub name: String,
    pub keyword: String,
    pub url_template: String,
    pub icon: String,
}

impl Default for QuicklinkDraft {
    fn default() -> Self {
        Self {
            id: None,
            name: String::new(),
            keyword: String::new(),
            url_template: String::new(),
            icon: "globe".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum ConfirmTarget {
    ExecuteAction(Box<ExecuteActionRequest>),
    ClipboardClearUnpinned,
    DeleteQuicklink(String),
}

#[derive(Debug, Clone)]
pub struct ConfirmState {
    pub title: String,
    pub message: String,
    pub confirm_label: String,
    pub destructive: bool,
    pub target: ConfirmTarget,
}

#[derive(Debug, Clone)]
pub struct ToastState {
    pub message: String,
    pub tone: String,
    pub expires_at: Instant,
}

#[derive(Debug, Clone)]
pub struct OverlayActionEntry {
    pub descriptor: ActionDescriptor,
    pub target: OverlayActionTarget,
}

#[derive(Debug, Clone)]
pub enum OverlayActionTarget {
    Execute(Box<ExecuteActionRequest>),
    Clipboard { id: i64, action: String },
    ClipboardClearUnpinned,
    SnapWindow { hwnd: Option<isize>, action_id: &'static str },
    CopyCalculator { text: String },
}

#[derive(Debug, Clone)]
pub enum Message {
    // Window & platform lifecycle
    WindowOpened(window::Id),
    WindowEvent(window::Id, window::Event),
    WindowPrepared,
    PlatformEvent(PlatformEvent),
    RuntimeEvent(Box<HydraEvent>),
    Tick(Instant),
    AutoRefreshTick,
    CheckAutoHide,
    KeyEvent(keyboard::Event, iced::event::Status),

    // Navigation & search
    QueryChanged(String),
    PushScope(SearchScope),
    PopScope,
    SelectIndex(usize),
    ExecutePrimary,
    ExecuteSecondary,
    ExecuteAction(Box<ExecuteActionRequest>),
    ExecuteItemAction(usize, usize),
    RefreshCurrentScope,

    // Overlays
    ToggleActions,
    CloseActions,
    ActionsFilterChanged(String),
    ActionsSelect(usize),
    ExecuteOverlayAction(usize),
    ExecuteSelectedAction,
    CopyCalculatorAnswer,
    ConfirmAccept,
    ConfirmCancel,
    DismissToast,
    HideLauncher,

    // File search
    SetFileFilter(FileFilter),
    FilePreviewLoaded(String, Result<FilePreview, String>),

    // Clipboard
    SetClipboardFilter(ClipboardFilter),
    SelectClipboard(usize),
    RunClipboardAction(i64, String),
    RequestClearUnpinnedClipboard,

    // Processes
    SetProcessFilter(ProcessFilter),
    ToggleProcessAutoRefresh,

    // Window switcher
    SnapWindow {
        hwnd: Option<isize>,
        action_id: &'static str,
    },

    // Settings
    SetSettingsTab(SettingsTab),
    UpdateSettings(Box<AppSettings>),
    StartRecordHotkey(HotkeySlot),
    CancelRecordHotkey,
    PickFolder,
    FolderPicked(Option<String>),
    RemoveIndexedFolder(usize),
    NewIgnorePatternChanged(String),
    AddIgnorePattern,
    RemoveIgnorePattern(usize),
    NewExcludedAppChanged(String),
    AddExcludedApp,
    RemoveExcludedApp(usize),
    PickWallpaper,
    WallpaperPicked(Option<String>),
    ClearWallpaper,
    CustomAccentInputChanged(String),
    TriggerReindex(String),
    OpenNewQuicklink,
    EditQuicklink(Box<Quicklink>),
    CloseQuicklinkEditor,
    QuicklinkDraftName(String),
    QuicklinkDraftKeyword(String),
    QuicklinkDraftUrl(String),
    QuicklinkDraftIcon(String),
    SaveQuicklinkDraft,
    RequestDeleteQuicklink(String, String),
    Noop,
}

pub struct HydraApp {
    // Core handles
    pub runtime: Arc<HydraRuntime>,
    pub platform: PlatformBridge,
    pub window_id: Option<window::Id>,
    pub visible: bool,
    pub settings: AppSettings,
    pub palette: ThemePalette,
    pub icons: IconStore,
    pub particles: ParticleEngine,
    pub last_frame: Option<Instant>,
    pub index_stats: IndexStats,

    // Navigation & root/list search
    pub scope_stack: Vec<SearchScope>,
    pub query: String,
    pub results: Vec<SearchResultItem>,
    pub calculator: Option<CalculatorResult>,
    pub selected_index: usize,
    pub elapsed_ms: u64,

    // File search state
    pub file_filter: FileFilter,
    pub file_preview: Option<FilePreview>,
    pub file_preview_loading: bool,
    pub file_preview_path: Option<String>,

    // Clipboard state
    pub clipboard_filter: ClipboardFilter,
    pub clipboard_items: Vec<ClipboardEntry>,
    pub clipboard_selected: usize,

    // Processes state
    pub process_filter: ProcessFilter,
    pub process_auto_refresh: bool,

    // Settings state
    pub settings_tab: SettingsTab,
    pub quicklinks: Vec<Quicklink>,
    pub recording_hotkey: Option<HotkeySlot>,
    pub new_ignore_pattern: String,
    pub new_excluded_app: String,
    pub quicklink_editor: Option<QuicklinkDraft>,
    pub custom_accent_input: String,

    // Overlays
    pub actions_open: bool,
    pub actions_filter: String,
    pub actions_selected: usize,
    pub confirm_dialog: Option<ConfirmState>,
    pub toast: Option<ToastState>,
    pub unfocused_at: Option<Instant>,
    query_edited_this_key: bool,
}

impl HydraApp {
    pub fn new(runtime: Arc<HydraRuntime>, platform: PlatformBridge) -> (Self, Task<Message>) {
        let settings = runtime.get_settings();
        let palette = ThemePalette::from_settings(&settings);
        let active_effect = ThemePalette::resolve_active_effect(&settings);
        let particles = ParticleEngine::new(active_effect);
        let mut icons = IconStore::new(Arc::clone(&runtime.icons));
        icons.set_wallpaper(settings.custom_bg_image.as_deref());
        let index_stats = runtime.get_index_stats();
        let quicklinks = runtime.get_quicklinks().unwrap_or_default();
        let custom_accent_input = settings.custom_accent.clone();
        let startup_hotkey_toast = platform.take_startup_hotkey_error().map(|err| ToastState {
            message: format!("{err}. Change it in Settings."),
            tone: "warning".to_string(),
            expires_at: Instant::now() + Duration::from_secs(5),
        });

        let mut app = Self {
            runtime,
            platform,
            window_id: None,
            visible: true,
            settings,
            palette,
            icons,
            particles,
            last_frame: None,
            index_stats,
            scope_stack: vec![SearchScope::Root],
            query: String::new(),
            results: Vec::new(),
            calculator: None,
            selected_index: 0,
            elapsed_ms: 0,
            file_filter: FileFilter::All,
            file_preview: None,
            file_preview_loading: false,
            file_preview_path: None,
            clipboard_filter: ClipboardFilter::All,
            clipboard_items: Vec::new(),
            clipboard_selected: 0,
            process_filter: ProcessFilter::All,
            process_auto_refresh: true,
            settings_tab: SettingsTab::General,
            quicklinks,
            recording_hotkey: None,
            new_ignore_pattern: String::new(),
            new_excluded_app: String::new(),
            quicklink_editor: None,
            custom_accent_input,
            actions_open: false,
            actions_filter: String::new(),
            actions_selected: 0,
            confirm_dialog: None,
            toast: startup_hotkey_toast,
            unfocused_at: None,
            query_edited_this_key: false,
        };

        let init_task = app.refresh_current_scope(false);
        (app, init_task)
    }

    pub fn current_scope(&self) -> SearchScope {
        self.scope_stack.last().copied().unwrap_or(SearchScope::Root)
    }

    pub fn iced_theme(&self) -> Theme {
        self.palette.to_iced_theme()
    }

    pub fn application_style(&self, _theme: &Theme) -> iced::theme::Style {
        iced::theme::Style {
            background_color: Color::TRANSPARENT,
            text_color: self.palette.text_primary,
        }
    }

    /// Returns the index of the calculator item in `self.results` when `self.calculator` is active.
    /// `refresh_current_scope` hoists any `provider_id == "calculator"` item to index `0`.
    pub fn calculator_item_index(&self) -> Option<usize> {
        self.calculator.as_ref()?;
        self.results
            .iter()
            .position(|item| item.provider_id == "calculator")
    }

    /// Returns filtered results for FileSearch (client-side category filter) or raw results otherwise.
    pub fn visible_file_results(&self) -> Vec<(usize, &SearchResultItem)> {
        self.results
            .iter()
            .enumerate()
            .filter(|(_, item)| self.file_filter.matches_item(item))
            .collect()
    }

    pub fn selected_result_item(&self) -> Option<&SearchResultItem> {
        if self.current_scope() == SearchScope::Files {
            self.visible_file_results()
                .get(self.selected_index)
                .map(|(_, item)| *item)
        } else {
            self.results.get(self.selected_index)
        }
    }

    pub fn selected_clipboard_entry(&self) -> Option<&ClipboardEntry> {
        self.clipboard_items.get(self.clipboard_selected)
    }

    pub fn current_list_len(&self) -> usize {
        match self.current_scope() {
            SearchScope::Clipboard => self.clipboard_items.len(),
            SearchScope::Files => self.visible_file_results().len(),
            SearchScope::Settings => 0,
            _ => self.results.len(),
        }
    }

    pub fn current_actions(&self) -> Vec<OverlayActionEntry> {
        match self.current_scope() {
            SearchScope::Clipboard => {
                let mut entries = Vec::new();
                if let Some(item) = self.selected_clipboard_entry() {
                    entries.push(OverlayActionEntry {
                        descriptor: ActionDescriptor::new("paste", "Paste to Active App")
                            .shortcut("Enter")
                            .icon("clipboard"),
                        target: OverlayActionTarget::Clipboard {
                            id: item.id,
                            action: "paste".to_string(),
                        },
                    });
                    entries.push(OverlayActionEntry {
                        descriptor: ActionDescriptor::new("copy", "Copy Only")
                            .shortcut("Ctrl+Enter")
                            .icon("copy"),
                        target: OverlayActionTarget::Clipboard {
                            id: item.id,
                            action: "copy".to_string(),
                        },
                    });
                    entries.push(OverlayActionEntry {
                        descriptor: ActionDescriptor::new(
                            "pin",
                            if item.pinned {
                                "Unpin Entry"
                            } else {
                                "Pin Entry"
                            },
                        )
                        .shortcut("Ctrl+P")
                        .icon("pin"),
                        target: OverlayActionTarget::Clipboard {
                            id: item.id,
                            action: "pin".to_string(),
                        },
                    });
                    entries.push(OverlayActionEntry {
                        descriptor: ActionDescriptor::new("delete", "Delete Entry")
                            .shortcut("Del")
                            .icon("trash")
                            .destructive(),
                        target: OverlayActionTarget::Clipboard {
                            id: item.id,
                            action: "delete".to_string(),
                        },
                    });
                }
                entries.push(OverlayActionEntry {
                    descriptor: ActionDescriptor::new("clear_unpinned", "Clear Unpinned History")
                        .icon("trash")
                        .destructive(),
                    target: OverlayActionTarget::ClipboardClearUnpinned,
                });
                entries
            }
            SearchScope::Settings => Vec::new(),
            _ => {
                if let Some(item) = self.selected_result_item() {
                    return item
                        .actions
                        .iter()
                        .map(|act| OverlayActionEntry {
                            descriptor: act.clone(),
                            target: OverlayActionTarget::Execute(Box::new(ExecuteActionRequest {
                                provider_id: item.provider_id.clone(),
                                item_id: item.id.clone(),
                                action_id: act.id.clone(),
                                payload: act.payload.clone(),
                            })),
                        })
                        .collect();
                }

                if let Some(ref calc) = self.calculator {
                    let mut entries = vec![OverlayActionEntry {
                        descriptor: ActionDescriptor::new("copy_answer", "Copy Result")
                            .shortcut("Enter")
                            .icon("copy"),
                        target: OverlayActionTarget::CopyCalculator {
                            text: calc.answer.clone(),
                        },
                    }];
                    if let Some(ref sec) = calc.secondary {
                        entries.push(OverlayActionEntry {
                            descriptor: ActionDescriptor::new(
                                "copy_secondary",
                                "Copy Alternate Format",
                            )
                            .shortcut("Ctrl+Enter")
                            .icon("clipboard"),
                            target: OverlayActionTarget::CopyCalculator { text: sec.clone() },
                        });
                    }
                    return entries;
                }

                Vec::new()
            }
        }
    }

    pub fn filtered_overlay_actions(&self) -> Vec<OverlayActionEntry> {
        let all = self.current_actions();
        let needle = self.actions_filter.trim().to_ascii_lowercase();
        if needle.is_empty() {
            return all;
        }
        all.into_iter()
            .filter(|e| e.descriptor.title.to_ascii_lowercase().contains(&needle))
            .collect()
    }

    pub fn subscription(&self) -> Subscription<Message> {
        let mut subs = vec![
            window::open_events().map(Message::WindowOpened),
            window::events().map(|(id, ev)| Message::WindowEvent(id, ev)),
            iced::event::listen_with(|event, status, _id| match event {
                iced::Event::Keyboard(kb_ev) => Some(Message::KeyEvent(kb_ev, status)),
                _ => None,
            }),
            Subscription::run_with(
                EventBusKey(Arc::clone(&self.runtime.events)),
                event_bus_stream,
            ),
            Subscription::run_with(PlatformBridgeKey(self.platform.clone()), platform_stream),
        ];

        if self.visible && self.particles.is_active() {
            subs.push(window::frames().map(Message::Tick));
        }

        if self.visible
            && self.current_scope() == SearchScope::Processes
            && self.process_auto_refresh
        {
            subs.push(iced::time::every(Duration::from_secs(3)).map(|_| Message::AutoRefreshTick));
        }

        if self.unfocused_at.is_some() || self.toast.is_some() {
            subs.push(iced::time::every(Duration::from_millis(90)).map(|_| Message::CheckAutoHide));
        }

        Subscription::batch(subs)
    }

    pub fn view(&self) -> Element<'_, Message> {
        views::view(self)
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::WindowOpened(id) => {
                self.window_id = Some(id);
                let settings = self.settings.clone();
                let window_mgr = Arc::clone(&self.runtime.window_mgr);
                let init_win = window::run(id, move |win| {
                    platform::apply_window_style(win, &settings);
                    let _ = platform::prepare_show_on_cursor_monitor(
                        win,
                        &window_mgr,
                        LAUNCHER_WIDTH,
                        LAUNCHER_HEIGHT,
                    );
                })
                .map(|()| Message::WindowPrepared);
                return Task::batch([init_win, self.focus_search_input()]);
            }

            Message::WindowPrepared => {
                if let Some(id) = self.window_id {
                    return Task::batch([window::gain_focus(id), self.focus_search_input()]);
                }
                return self.focus_search_input();
            }

            Message::WindowEvent(id, ev) => match ev {
                window::Event::Focused => {
                    if self.window_id.is_none() {
                        self.window_id = Some(id);
                    }
                    self.unfocused_at = None;
                }
                window::Event::Unfocused => {
                    if self.visible
                        && !self.runtime.window_mgr.is_auto_hide_suppressed()
                        && !self.runtime.window_mgr.is_within_show_grace_period()
                    {
                        self.unfocused_at = Some(Instant::now());
                    }
                }
                window::Event::CloseRequested => {
                    return self.hide_launcher();
                }
                _ => {}
            },

            Message::PlatformEvent(ev) => match ev {
                PlatformEvent::ToggleLauncher => {
                    if self.visible {
                        return self.hide_launcher();
                    }
                    return self.show_launcher(Some(SearchScope::Root));
                }
                PlatformEvent::OpenClipboard => {
                    if self.visible && self.current_scope() == SearchScope::Clipboard {
                        return self.hide_launcher();
                    }
                    return self.show_launcher(Some(SearchScope::Clipboard));
                }
                PlatformEvent::OpenSettings => {
                    return self.show_launcher(Some(SearchScope::Settings));
                }
                PlatformEvent::TriggerReindex => {
                    self.runtime.trigger_reindex("all");
                    self.index_stats = self.runtime.get_index_stats();
                    self.show_toast("Reindexing apps & files...", "info");
                }
                PlatformEvent::QuitRequested => {
                    self.platform.shutdown();
                    return iced::exit();
                }
                PlatformEvent::HotkeyError(err) => {
                    self.show_toast(format!("{err}. Change it in Settings."), "warning");
                }
            },

            Message::RuntimeEvent(ev) => match *ev {
                HydraEvent::Opened { scope } => {
                    return self.show_launcher(Some(scope));
                }
                HydraEvent::Navigate { scope } => {
                    return self.navigate_scope(scope);
                }
                HydraEvent::IndexUpdated => {
                    self.index_stats = self.runtime.get_index_stats();
                    if matches!(
                        self.current_scope(),
                        SearchScope::Root | SearchScope::Files
                    ) {
                        return self.refresh_current_scope(true);
                    }
                }
                HydraEvent::ClipboardUpdated => {
                    if self.current_scope() == SearchScope::Clipboard {
                        return self.refresh_current_scope(true);
                    }
                }
                HydraEvent::SettingsUpdated(new_settings) => {
                    self.apply_local_settings(new_settings);
                }
                HydraEvent::WindowStyleChanged(new_settings) => {
                    self.apply_local_settings(new_settings.clone());
                    return self.apply_window_style_task(new_settings);
                }
                HydraEvent::Toast { message, tone } => {
                    self.show_toast(message, &tone);
                }
                HydraEvent::HideRequested => {
                    self.visible = false;
                    self.actions_open = false;
                    self.confirm_dialog = None;
                    self.unfocused_at = None;
                    self.last_frame = None;
                }
                HydraEvent::ShowRequested { scope } => {
                    return self.show_launcher(Some(scope));
                }
            },

            Message::Tick(now) => {
                if let Some(prev) = self.last_frame {
                    let dt = now.saturating_duration_since(prev).as_secs_f32();
                    self.particles.tick(dt);
                }
                self.last_frame = Some(now);
            }

            Message::AutoRefreshTick => {
                if self.visible && self.current_scope() == SearchScope::Processes {
                    return self.refresh_current_scope(true);
                }
            }

            Message::CheckAutoHide => {
                let now = Instant::now();
                if let Some(ref toast) = self.toast {
                    if now >= toast.expires_at {
                        self.toast = None;
                    }
                }
                if let Some(lost_at) = self.unfocused_at {
                    if self.runtime.window_mgr.is_auto_hide_suppressed()
                        || self.runtime.window_mgr.is_within_show_grace_period()
                    {
                        self.unfocused_at = None;
                    } else if now.saturating_duration_since(lost_at) >= FOCUS_LOSS_DEBOUNCE {
                        self.unfocused_at = None;
                        return self.hide_launcher();
                    }
                }
            }

            Message::KeyEvent(ev, status) => {
                return self.handle_key_event(ev, status);
            }

            Message::QueryChanged(new_query) => {
                if self.confirm_dialog.is_some() || self.recording_hotkey.is_some() {
                    return Task::none();
                }
                if new_query == self.query {
                    return Task::none();
                }
                self.query = new_query;
                self.query_edited_this_key = true;
                self.actions_open = false;
                return self.refresh_current_scope(false);
            }

            Message::PushScope(scope) => {
                return self.push_scope(scope);
            }

            Message::PopScope => {
                if self.pop_scope() {
                    let refresh = self.refresh_current_scope(false);
                    return Task::batch([refresh, self.focus_search_input()]);
                }
            }

            Message::SelectIndex(idx) => {
                let len = self.current_list_len();
                if len > 0 {
                    self.selected_index = idx.min(len - 1);
                    let preview_task = self.maybe_request_file_preview();
                    return Task::batch([preview_task, self.scroll_to_selected()]);
                }
            }

            Message::ExecutePrimary => {
                return self.execute_primary_selection();
            }

            Message::ExecuteSecondary => {
                return self.execute_secondary_selection();
            }

            Message::ExecuteAction(req) => {
                return self.run_execute_request(*req, false);
            }

            Message::ExecuteItemAction(item_idx, action_idx) => {
                let item = if self.current_scope() == SearchScope::Files {
                    self.visible_file_results()
                        .get(item_idx)
                        .map(|(_, item)| (*item).clone())
                } else {
                    self.results.get(item_idx).cloned()
                };
                if let Some(item) = item {
                    if let Some(action) = item.actions.get(action_idx) {
                        return self.execute_item_descriptor(&item, action);
                    }
                }
            }

            Message::RefreshCurrentScope => {
                return self.refresh_current_scope(true);
            }

            Message::ToggleActions => {
                if self.actions_open {
                    self.actions_open = false;
                    return self.focus_search_input();
                } else if !self.current_actions().is_empty() {
                    self.actions_open = true;
                    self.actions_filter.clear();
                    self.actions_selected = 0;
                    return operation::focus(actions_input_id());
                }
            }

            Message::CloseActions => {
                self.actions_open = false;
                return self.focus_search_input();
            }

            Message::ActionsFilterChanged(filter) => {
                self.actions_filter = filter;
                let count = self.filtered_overlay_actions().len();
                if count == 0 {
                    self.actions_selected = 0;
                } else if self.actions_selected >= count {
                    self.actions_selected = count - 1;
                }
            }

            Message::ActionsSelect(idx) => {
                let count = self.filtered_overlay_actions().len();
                if count > 0 {
                    self.actions_selected = idx.min(count - 1);
                }
            }

            Message::ExecuteOverlayAction(idx) => {
                let actions = self.filtered_overlay_actions();
                if let Some(entry) = actions.get(idx).cloned() {
                    self.actions_open = false;
                    return self.run_overlay_action(entry);
                }
            }

            Message::ExecuteSelectedAction => {
                let actions = self.filtered_overlay_actions();
                if let Some(entry) = actions.get(self.actions_selected).cloned() {
                    self.actions_open = false;
                    return self.run_overlay_action(entry);
                }
            }

            Message::CopyCalculatorAnswer => {
                if let Some(ref calc) = self.calculator {
                    let answer = calc.answer.clone();
                    return self.copy_calculator_text(&answer);
                }
            }

            Message::ConfirmAccept => {
                if let Some(state) = self.confirm_dialog.take() {
                    return match state.target {
                        ConfirmTarget::ExecuteAction(req) => self.run_execute_request(*req, true),
                        ConfirmTarget::ClipboardClearUnpinned => {
                            let res = self.runtime.clipboard_action(0, "clear_unpinned");
                            self.handle_outcome_result(res, true)
                        }
                        ConfirmTarget::DeleteQuicklink(id) => {
                            match self.runtime.delete_quicklink(&id) {
                                Ok(()) => {
                                    self.quicklinks =
                                        self.runtime.get_quicklinks().unwrap_or_default();
                                    self.show_toast("Deleted quicklink", "success");
                                }
                                Err(e) => self.show_toast(e, "error"),
                            }
                            self.focus_search_input()
                        }
                    };
                }
            }

            Message::ConfirmCancel => {
                self.confirm_dialog = None;
                return self.focus_search_input();
            }

            Message::DismissToast => {
                self.toast = None;
            }

            Message::HideLauncher => {
                return self.hide_launcher();
            }

            Message::SetFileFilter(filter) => {
                self.file_filter = filter;
                self.selected_index = 0;
                return Task::batch([self.maybe_request_file_preview(), self.scroll_to_selected()]);
            }

            Message::FilePreviewLoaded(path, result) => {
                if self.file_preview_path.as_deref() == Some(path.as_str()) {
                    self.file_preview_loading = false;
                    match result {
                        Ok(preview) => {
                            if let Some(ref img_url) = preview.image_url {
                                self.icons.preload_image_path(img_url);
                            }
                            self.file_preview = Some(preview);
                        }
                        Err(_) => {
                            self.file_preview = None;
                        }
                    }
                }
            }

            Message::SetClipboardFilter(filter) => {
                self.clipboard_filter = filter;
                self.clipboard_selected = 0;
                return self.refresh_current_scope(false);
            }

            Message::SelectClipboard(idx) => {
                if !self.clipboard_items.is_empty() {
                    self.clipboard_selected = idx.min(self.clipboard_items.len() - 1);
                    if let Some(entry) = self.clipboard_items.get(self.clipboard_selected) {
                        if let Some(ref url) = entry.image_url {
                            self.icons.preload_image_path(url);
                        }
                    }
                    return self.scroll_to_selected();
                }
            }

            Message::RunClipboardAction(id, action) => {
                let res = self.runtime.clipboard_action(id, &action);
                return self.handle_outcome_result(res, false);
            }

            Message::RequestClearUnpinnedClipboard => {
                self.actions_open = false;
                self.confirm_dialog = Some(ConfirmState {
                    title: "Clear Clipboard History".to_string(),
                    message:
                        "Remove all unpinned clipboard items from history? Pinned items will be kept."
                            .to_string(),
                    confirm_label: "Clear History".to_string(),
                    destructive: true,
                    target: ConfirmTarget::ClipboardClearUnpinned,
                });
            }

            Message::SetProcessFilter(filter) => {
                self.process_filter = filter;
                self.selected_index = 0;
                return self.refresh_current_scope(false);
            }

            Message::ToggleProcessAutoRefresh => {
                self.process_auto_refresh = !self.process_auto_refresh;
            }

            Message::SnapWindow { hwnd, action_id } => {
                let payload = hwnd.map(|h| serde_json::json!({ "hwnd": h }));
                let item_id = hwnd
                    .map(|h| format!("win:{h}"))
                    .unwrap_or_else(|| format!("snap:{action_id}"));
                let req = ExecuteActionRequest {
                    provider_id: "windows".to_string(),
                    item_id,
                    action_id: action_id.to_string(),
                    payload,
                };
                return self.run_execute_request(req, false);
            }

            Message::SetSettingsTab(tab) => {
                self.settings_tab = tab;
                self.recording_hotkey = None;
                if tab == SettingsTab::Quicklinks {
                    self.quicklinks = self.runtime.get_quicklinks().unwrap_or_default();
                } else if tab == SettingsTab::FileSearch {
                    self.index_stats = self.runtime.get_index_stats();
                }
            }

            Message::UpdateSettings(next) => {
                return self.save_settings(*next, None);
            }

            Message::StartRecordHotkey(slot) => {
                self.recording_hotkey = if self.recording_hotkey == Some(slot) {
                    None
                } else {
                    Some(slot)
                };
            }

            Message::CancelRecordHotkey => {
                self.recording_hotkey = None;
            }

            Message::PickFolder => {
                let window_mgr = Arc::clone(&self.runtime.window_mgr);
                return Task::perform(platform::dialogs::pick_folder(window_mgr), |picked| {
                    Message::FolderPicked(picked)
                });
            }

            Message::FolderPicked(Some(folder)) => {
                let mut next = self.settings.clone();
                if next
                    .indexed_folders
                    .iter()
                    .any(|f| f.eq_ignore_ascii_case(&folder))
                {
                    self.show_toast("Folder is already indexed", "info");
                    return Task::none();
                }
                next.indexed_folders.push(folder);
                return self.save_settings(next, Some("Added indexed folder"));
            }

            Message::FolderPicked(None) => {}

            Message::RemoveIndexedFolder(idx) => {
                if idx < self.settings.indexed_folders.len() {
                    let mut next = self.settings.clone();
                    next.indexed_folders.remove(idx);
                    return self.save_settings(next, Some("Removed indexed folder"));
                }
            }

            Message::NewIgnorePatternChanged(val) => {
                self.new_ignore_pattern = val;
            }

            Message::AddIgnorePattern => {
                let trimmed = self.new_ignore_pattern.trim().to_string();
                if !trimmed.is_empty() {
                    self.new_ignore_pattern.clear();
                    if !self.settings.ignore_patterns.contains(&trimmed) {
                        let mut next = self.settings.clone();
                        next.ignore_patterns.push(trimmed);
                        return self.save_settings(next, None);
                    }
                }
            }

            Message::RemoveIgnorePattern(idx) => {
                if idx < self.settings.ignore_patterns.len() {
                    let mut next = self.settings.clone();
                    next.ignore_patterns.remove(idx);
                    return self.save_settings(next, None);
                }
            }

            Message::NewExcludedAppChanged(val) => {
                self.new_excluded_app = val;
            }

            Message::AddExcludedApp => {
                let trimmed = self.new_excluded_app.trim().to_string();
                if !trimmed.is_empty() {
                    self.new_excluded_app.clear();
                    if !self
                        .settings
                        .clipboard_excluded_apps
                        .iter()
                        .any(|a| a.eq_ignore_ascii_case(&trimmed))
                    {
                        let mut next = self.settings.clone();
                        next.clipboard_excluded_apps.push(trimmed);
                        return self.save_settings(next, None);
                    }
                }
            }

            Message::RemoveExcludedApp(idx) => {
                if idx < self.settings.clipboard_excluded_apps.len() {
                    let mut next = self.settings.clone();
                    next.clipboard_excluded_apps.remove(idx);
                    return self.save_settings(next, None);
                }
            }

            Message::PickWallpaper => {
                let window_mgr = Arc::clone(&self.runtime.window_mgr);
                return Task::perform(platform::dialogs::pick_image(window_mgr), |picked| {
                    Message::WallpaperPicked(picked)
                });
            }

            Message::WallpaperPicked(Some(path)) => {
                self.icons.set_wallpaper(Some(&path));
                let mut next = self.settings.clone();
                next.theme_preset = "custom".to_string();
                next.custom_bg_image = Some(path);
                return self.save_settings(next, Some("Updated custom wallpaper"));
            }

            Message::WallpaperPicked(None) => {}

            Message::ClearWallpaper => {
                if self.settings.custom_bg_image.is_some() {
                    self.icons.set_wallpaper(None);
                    let mut next = self.settings.clone();
                    next.custom_bg_image = None;
                    return self.save_settings(next, Some("Removed custom wallpaper"));
                }
            }

            Message::CustomAccentInputChanged(val) => {
                self.custom_accent_input = val.clone();
                let trimmed = val.trim();
                if trimmed.len() == 7
                    && trimmed.starts_with('#')
                    && trimmed[1..].bytes().all(|b| b.is_ascii_hexdigit())
                {
                    let mut next = self.settings.clone();
                    next.custom_accent = trimmed.to_ascii_lowercase();
                    return self.save_settings(next, None);
                }
            }

            Message::TriggerReindex(target) => {
                self.runtime.trigger_reindex(&target);
                self.index_stats = self.runtime.get_index_stats();
                self.show_toast("Reindexing apps & files...", "info");
            }

            Message::OpenNewQuicklink => {
                self.quicklink_editor = Some(QuicklinkDraft::default());
            }

            Message::EditQuicklink(link) => {
                self.quicklink_editor = Some(QuicklinkDraft {
                    id: Some(link.id),
                    name: link.name,
                    keyword: link.keyword,
                    url_template: link.url_template,
                    icon: link.icon.unwrap_or_else(|| "globe".to_string()),
                });
            }

            Message::CloseQuicklinkEditor => {
                self.quicklink_editor = None;
            }

            Message::QuicklinkDraftName(name) => {
                if let Some(ref mut draft) = self.quicklink_editor {
                    draft.name = name;
                }
            }

            Message::QuicklinkDraftKeyword(keyword) => {
                if let Some(ref mut draft) = self.quicklink_editor {
                    draft.keyword = keyword.chars().filter(|c| !c.is_whitespace()).collect();
                }
            }

            Message::QuicklinkDraftUrl(url) => {
                if let Some(ref mut draft) = self.quicklink_editor {
                    draft.url_template = url;
                }
            }

            Message::QuicklinkDraftIcon(icon) => {
                if let Some(ref mut draft) = self.quicklink_editor {
                    draft.icon = icon;
                }
            }

            Message::SaveQuicklinkDraft => {
                if let Some(draft) = self.quicklink_editor.clone() {
                    let link = Quicklink {
                        id: draft.id.unwrap_or_default(),
                        name: draft.name,
                        keyword: draft.keyword,
                        url_template: draft.url_template,
                        icon: Some(draft.icon),
                        built_in: false,
                    };
                    match self.runtime.upsert_quicklink(link) {
                        Ok(saved) => {
                            self.quicklink_editor = None;
                            self.quicklinks = self.runtime.get_quicklinks().unwrap_or_default();
                            self.show_toast(format!("Saved quicklink \"{}\"", saved.name), "success");
                        }
                        Err(e) => self.show_toast(e, "warning"),
                    }
                }
            }

            Message::RequestDeleteQuicklink(id, name) => {
                self.confirm_dialog = Some(ConfirmState {
                    title: format!("Delete \"{name}\""),
                    message: "Remove this quicklink permanently?".to_string(),
                    confirm_label: "Delete".to_string(),
                    destructive: true,
                    target: ConfirmTarget::DeleteQuicklink(id),
                });
            }

            Message::Noop => {}
        }

        Task::none()
    }

    fn apply_local_settings(&mut self, settings: AppSettings) {
        self.icons.set_wallpaper(settings.custom_bg_image.as_deref());
        self.custom_accent_input = settings.custom_accent.clone();
        self.palette = ThemePalette::from_settings(&settings);
        let eff = ThemePalette::resolve_active_effect(&settings);
        self.particles.set_effect(eff);
        self.settings = settings;
    }

    fn apply_window_style_task(&self, settings: AppSettings) -> Task<Message> {
        if let Some(id) = self.window_id {
            window::run(id, move |win| {
                platform::apply_window_style(win, &settings);
            })
            .map(|()| Message::Noop)
        } else {
            Task::none()
        }
    }

    fn save_settings(
        &mut self,
        next: AppSettings,
        toast_msg: Option<&str>,
    ) -> Task<Message> {
        let prev = self.settings.clone();

        if prev.hotkey != next.hotkey || prev.clipboard_hotkey != next.clipboard_hotkey {
            self.recording_hotkey = None;
            self.platform
                .rebind_hotkeys(next.hotkey.clone(), next.clipboard_hotkey.clone());
        }

        if prev.launch_at_startup != next.launch_at_startup {
            if let Err(e) = platform::autostart::sync_autostart(next.launch_at_startup) {
                warn!("Failed to sync autostart: {e}");
                self.show_toast(e, "warning");
            }
        }

        // `runtime.update_settings` already emits `HydraEvent::WindowStyleChanged` when
        // backdrop/theme/preset/custom wallpaper changes, so avoid calling
        // `apply_window_style_task` a second time here (prevents DWM flicker).
        match self.runtime.update_settings(next) {
            Ok(saved) => {
                self.apply_local_settings(saved);
                if let Some(msg) = toast_msg {
                    self.show_toast(msg, "success");
                }
            }
            Err(e) => {
                self.show_toast(e, "error");
            }
        }
        Task::none()
    }

    fn show_toast(&mut self, message: impl Into<String>, tone: &str) {
        self.toast = Some(ToastState {
            message: message.into(),
            tone: tone.to_string(),
            expires_at: Instant::now() + TOAST_DURATION,
        });
    }

    fn focus_search_input(&self) -> Task<Message> {
        if self.current_scope() == SearchScope::Settings
            || self.confirm_dialog.is_some()
            || self.actions_open
        {
            return Task::none();
        }
        operation::focus(search_input_id())
    }

    fn scroll_to_selected(&self) -> Task<Message> {
        let idx = match self.current_scope() {
            SearchScope::Clipboard => self.clipboard_selected,
            SearchScope::Settings => return Task::none(),
            _ => self.selected_index,
        };
        let row_top = (idx as f32) * ROW_STRIDE_PX;
        let target_y = (row_top - VISIBLE_LIST_HEIGHT_PX * 0.45).max(0.0);
        operation::scroll_to(
            results_scroll_id(),
            AbsoluteOffset {
                x: 0.0,
                y: target_y,
            },
        )
    }

    fn show_launcher(&mut self, scope: Option<SearchScope>) -> Task<Message> {
        let target_scope = scope.unwrap_or(SearchScope::Root);
        self.scope_stack = if target_scope == SearchScope::Root {
            vec![SearchScope::Root]
        } else {
            vec![SearchScope::Root, target_scope]
        };
        self.query.clear();
        self.selected_index = 0;
        self.clipboard_selected = 0;
        self.actions_open = false;
        self.confirm_dialog = None;
        self.recording_hotkey = None;
        self.unfocused_at = None;
        self.visible = true;
        self.last_frame = Some(Instant::now());

        let refresh_task = self.refresh_current_scope(false);

        // Run `prepare_show_on_cursor_monitor` FIRST so it captures the previous
        // foreground HWND before `Message::WindowPrepared` calls `window::gain_focus`.
        let show_task = if let Some(id) = self.window_id {
            let window_mgr = Arc::clone(&self.runtime.window_mgr);
            let settings = self.settings.clone();
            window::run(id, move |win| {
                platform::apply_window_style(win, &settings);
                let _ = platform::prepare_show_on_cursor_monitor(
                    win,
                    &window_mgr,
                    LAUNCHER_WIDTH,
                    LAUNCHER_HEIGHT,
                );
            })
            .map(|()| Message::WindowPrepared)
        } else {
            Task::none()
        };

        Task::batch([refresh_task, show_task])
    }

    fn hide_launcher(&mut self) -> Task<Message> {
        self.visible = false;
        self.actions_open = false;
        self.confirm_dialog = None;
        self.recording_hotkey = None;
        self.unfocused_at = None;
        self.last_frame = None;

        if let Some(id) = self.window_id {
            let window_mgr = Arc::clone(&self.runtime.window_mgr);
            window::run(id, move |win| {
                platform::hide_window_native(win, &window_mgr);
            })
            .map(|()| Message::Noop)
        } else {
            self.runtime.window_mgr.hide_launcher();
            Task::none()
        }
    }

    fn push_scope(&mut self, scope: SearchScope) -> Task<Message> {
        if self.current_scope() != scope {
            if scope == SearchScope::Root {
                self.scope_stack = vec![SearchScope::Root];
            } else {
                self.scope_stack.push(scope);
            }
        }
        self.query.clear();
        self.selected_index = 0;
        self.clipboard_selected = 0;
        self.actions_open = false;
        self.recording_hotkey = None;
        let refresh = self.refresh_current_scope(false);
        Task::batch([refresh, self.focus_search_input()])
    }

    fn navigate_scope(&mut self, scope: SearchScope) -> Task<Message> {
        self.scope_stack = if scope == SearchScope::Root {
            vec![SearchScope::Root]
        } else {
            vec![SearchScope::Root, scope]
        };
        self.query.clear();
        self.selected_index = 0;
        self.clipboard_selected = 0;
        self.actions_open = false;
        self.recording_hotkey = None;
        let refresh = self.refresh_current_scope(false);
        Task::batch([refresh, self.focus_search_input()])
    }

    fn pop_scope(&mut self) -> bool {
        if self.scope_stack.len() <= 1 {
            return false;
        }
        self.scope_stack.pop();
        self.query.clear();
        self.selected_index = 0;
        self.clipboard_selected = 0;
        self.actions_open = false;
        self.recording_hotkey = None;
        true
    }

    pub fn refresh_current_scope(&mut self, preserve_selection: bool) -> Task<Message> {
        match self.current_scope() {
            SearchScope::Settings => {
                self.quicklinks = self.runtime.get_quicklinks().unwrap_or_default();
                self.index_stats = self.runtime.get_index_stats();
                Task::none()
            }
            SearchScope::Clipboard => {
                let query = if self.query.trim().is_empty() {
                    None
                } else {
                    Some(self.query.clone())
                };
                let filter = Some(self.clipboard_filter.as_query_str().to_string());
                match self.runtime.get_clipboard_items(query, filter, Some(150)) {
                    Ok(items) => {
                        for item in &items {
                            if let Some(ref url) = item.image_url {
                                self.icons.preload_image_path(url);
                            }
                        }
                        self.clipboard_items = items;
                        if self.clipboard_items.is_empty() {
                            self.clipboard_selected = 0;
                        } else if preserve_selection {
                            self.clipboard_selected = self
                                .clipboard_selected
                                .min(self.clipboard_items.len() - 1);
                        } else {
                            self.clipboard_selected = 0;
                        }
                    }
                    Err(e) => self.show_toast(format!("Clipboard load failed: {e}"), "error"),
                }
                Task::none()
            }
            scope => {
                let effective_query = if scope == SearchScope::Processes {
                    match self.process_filter {
                        ProcessFilter::Ports => {
                            let trimmed = self.query.trim();
                            if trimmed.to_ascii_lowercase().starts_with("port ")
                                || trimmed.eq_ignore_ascii_case("port")
                            {
                                trimmed.to_string()
                            } else if trimmed.is_empty() {
                                "port ".to_string()
                            } else {
                                format!("port {trimmed}")
                            }
                        }
                        _ => self.query.clone(),
                    }
                } else {
                    self.query.clone()
                };

                let limit = match scope {
                    SearchScope::Files => Some(100),
                    SearchScope::Processes => Some(80),
                    SearchScope::Windows => Some(60),
                    _ => Some(50),
                };

                let mut resp = self.runtime.search(SearchRequest {
                    query: effective_query,
                    scope,
                    limit,
                });

                // Hoist calculator item to index 0 when calculator card is active so
                // CalculatorCard + ActionsOverlay stay synchronized without rendering duplicates.
                if resp.calculator.is_some() {
                    if let Some(pos) = resp
                        .items
                        .iter()
                        .position(|item| item.provider_id == "calculator")
                    {
                        if pos > 0 {
                            let calc_item = resp.items.remove(pos);
                            resp.items.insert(0, calc_item);
                        }
                    }
                }

                // Client-side High Memory filter in Processes scope (>= 100 MB)
                if scope == SearchScope::Processes
                    && self.process_filter == ProcessFilter::HighMemory
                {
                    resp.items.retain(|item| {
                        !item.id.starts_with("port:") && is_high_memory_process(item)
                    });
                }

                self.icons.preload_items(&resp.items);
                self.results = resp.items;
                self.calculator = resp.calculator;
                self.elapsed_ms = resp.elapsed_ms;

                let len = self.current_list_len();
                if len == 0 {
                    self.selected_index = 0;
                } else if preserve_selection {
                    self.selected_index = self.selected_index.min(len - 1);
                } else {
                    self.selected_index = 0;
                }

                if scope == SearchScope::Files {
                    self.maybe_request_file_preview()
                } else {
                    Task::none()
                }
            }
        }
    }

    fn maybe_request_file_preview(&mut self) -> Task<Message> {
        if self.current_scope() != SearchScope::Files {
            return Task::none();
        }
        let Some(item) = self.selected_result_item() else {
            self.file_preview = None;
            self.file_preview_path = None;
            self.file_preview_loading = false;
            return Task::none();
        };
        let path = extract_file_path(item);
        if self.file_preview_path.as_deref() == Some(path.as_str())
            && (self.file_preview.is_some() || self.file_preview_loading)
        {
            return Task::none();
        }
        self.file_preview_path = Some(path.clone());
        self.file_preview_loading = true;

        let runtime = Arc::clone(&self.runtime);
        let path_clone = path.clone();
        Task::perform(
            async move {
                let res =
                    tokio::task::spawn_blocking(move || runtime.get_file_preview(&path_clone))
                        .await
                        .unwrap_or_else(|e| Err(format!("Preview worker failed: {e}")));
                (path, res)
            },
            |(p, res)| Message::FilePreviewLoaded(p, res),
        )
    }

    fn handle_key_event(
        &mut self,
        ev: keyboard::Event,
        status: iced::event::Status,
    ) -> Task<Message> {
        let query_edited = std::mem::take(&mut self.query_edited_this_key);

        let keyboard::Event::KeyPressed { key, modifiers, .. } = ev else {
            return Task::none();
        };

        // 1. Hotkey recorder takes priority in Settings (regardless of widget capture status)
        if let Some(slot) = self.recording_hotkey {
            if matches!(key.as_ref(), Key::Named(Named::Escape)) {
                self.recording_hotkey = None;
                return Task::none();
            }
            if let Some(chord) = format_recorded_hotkey(&key, modifiers) {
                self.recording_hotkey = None;
                let mut next = self.settings.clone();
                match slot {
                    HotkeySlot::Main => next.hotkey = chord.clone(),
                    HotkeySlot::Clipboard => next.clipboard_hotkey = chord.clone(),
                }
                return self.save_settings(next, Some(&format!("Updated shortcut to {chord}")));
            }
            return Task::none();
        }

        // 2. Confirmation modal owns Esc / Enter (regardless of background text_input focus)
        if self.confirm_dialog.is_some() {
            match key.as_ref() {
                Key::Named(Named::Escape) => return self.update(Message::ConfirmCancel),
                Key::Named(Named::Enter) => return self.update(Message::ConfirmAccept),
                _ => return Task::none(),
            }
        }

        // 3. Quicklink editor modal owns Esc
        if self.quicklink_editor.is_some() {
            if matches!(key.as_ref(), Key::Named(Named::Escape)) {
                self.quicklink_editor = None;
            }
            return Task::none();
        }

        // 4. Actions Overlay (Ctrl+K) owns Esc, arrows, Enter (even when filter input is focused)
        if self.actions_open {
            if matches!(key.as_ref(), Key::Named(Named::Escape))
                || (modifiers.control() && is_char_key(&key, 'k'))
            {
                return self.update(Message::CloseActions);
            }
            let count = self.filtered_overlay_actions().len();
            if matches!(key.as_ref(), Key::Named(Named::ArrowDown))
                || (modifiers.control() && is_char_key(&key, 'n'))
            {
                if count > 0 {
                    self.actions_selected = (self.actions_selected + 1) % count;
                }
                return Task::none();
            }
            if matches!(key.as_ref(), Key::Named(Named::ArrowUp))
                || (modifiers.control() && is_char_key(&key, 'p'))
            {
                if count > 0 {
                    self.actions_selected = (self.actions_selected + count - 1) % count;
                }
                return Task::none();
            }
            if matches!(key.as_ref(), Key::Named(Named::Enter)) {
                return self.update(Message::ExecuteSelectedAction);
            }
            return Task::none();
        }

        let ctrl_only = modifiers.control() && !modifiers.alt() && !modifiers.shift();
        let ctrl_shift = modifiers.control() && modifiers.shift() && !modifiers.alt();
        let plain = !modifiers.control() && !modifiers.alt() && !modifiers.shift();

        // 5. Global shortcuts
        if ctrl_only && is_char_key(&key, 'k') {
            return self.update(Message::ToggleActions);
        }

        if ctrl_only && is_char_key(&key, ',') {
            if self.current_scope() == SearchScope::Settings {
                return self.update(Message::PopScope);
            }
            return self.push_scope(SearchScope::Settings);
        }

        if plain && matches!(key.as_ref(), Key::Named(Named::Escape)) {
            if self.current_scope() != SearchScope::Root {
                if !self.query.is_empty() && self.current_scope() != SearchScope::Settings {
                    self.query.clear();
                    return Task::batch([
                        self.refresh_current_scope(false),
                        self.focus_search_input(),
                    ]);
                }
                return self.update(Message::PopScope);
            } else if !self.query.is_empty() {
                self.query.clear();
                return Task::batch([
                    self.refresh_current_scope(false),
                    self.focus_search_input(),
                ]);
            } else {
                return self.hide_launcher();
            }
        }

        // Backspace on already-empty query pops back from sub-view (even when search_input
        // captured Backspace; `!query_edited` ensures deleting the last character doesn't pop).
        if plain
            && matches!(key.as_ref(), Key::Named(Named::Backspace))
            && self.query.is_empty()
            && !query_edited
            && self.current_scope() != SearchScope::Root
            && self.current_scope() != SearchScope::Settings
        {
            return self.update(Message::PopScope);
        }

        if self.current_scope() == SearchScope::Settings {
            return Task::none();
        }

        // Ctrl+Shift+C: Copy path (always check regardless of text_input capture status,
        // because iced text_input checks `command()` without `!shift()`)
        if ctrl_shift && is_char_key(&key, 'c') {
            if let Some(item) = self.selected_result_item().cloned() {
                if let Some(act) = item.actions.iter().find(|a| {
                    shortcut_matches(a.shortcut.as_deref(), "ctrl+shift+c") || a.id == "copy_path"
                }) {
                    return self.execute_item_descriptor(&item, act);
                }
            }
        }

        // Delete / Ctrl+Delete in Clipboard scope (even when search_input captured Delete)
        if matches!(key.as_ref(), Key::Named(Named::Delete))
            && self.current_scope() == SearchScope::Clipboard
            && ((self.query.is_empty() && !query_edited) || modifiers.control())
        {
            if let Some(entry) = self.selected_clipboard_entry() {
                return self.update(Message::RunClipboardAction(entry.id, "delete".to_string()));
            }
        }

        // Enter / Ctrl+Enter / Ctrl+Shift+Enter: handled here (`.on_submit` removed from
        // search_header so modifiers are preserved cleanly)
        if matches!(key.as_ref(), Key::Named(Named::Enter)) {
            if ctrl_only {
                return self.execute_secondary_selection();
            }
            if ctrl_shift {
                if let Some(item) = self.selected_result_item().cloned() {
                    if let Some(act) = item
                        .actions
                        .iter()
                        .find(|a| shortcut_matches(a.shortcut.as_deref(), "ctrl+shift+enter"))
                    {
                        return self.execute_item_descriptor(&item, act);
                    }
                }
                return self.update(Message::ToggleActions);
            }
            if plain {
                return self.execute_primary_selection();
            }
        }

        // Ignore remaining key events already consumed by a focused widget (e.g. text editing)
        if status == iced::event::Status::Captured {
            return Task::none();
        }

        // 6. List navigation & remaining scope-specific actions
        if (plain && matches!(key.as_ref(), Key::Named(Named::ArrowDown)))
            || (ctrl_only && is_char_key(&key, 'n'))
        {
            return self.move_selection(1);
        }

        if plain && matches!(key.as_ref(), Key::Named(Named::ArrowUp)) {
            return self.move_selection(-1);
        }

        // Ctrl+P: run pin action if selected item claims Ctrl+P; otherwise move up
        if ctrl_only && is_char_key(&key, 'p') {
            if self.current_scope() == SearchScope::Clipboard {
                if let Some(entry) = self.selected_clipboard_entry() {
                    return self.update(Message::RunClipboardAction(entry.id, "pin".to_string()));
                }
            } else if let Some(item) = self.selected_result_item().cloned() {
                if let Some(pin_action) = item
                    .actions
                    .iter()
                    .find(|a| shortcut_matches(a.shortcut.as_deref(), "ctrl+p"))
                {
                    return self.execute_item_descriptor(&item, pin_action);
                }
            }
            return self.move_selection(-1);
        }

        // Tab on built-in navigation commands opens that view immediately
        if plain && matches!(key.as_ref(), Key::Named(Named::Tab)) {
            if let Some(item) = self.selected_result_item() {
                if item.provider_id == "hydra" {
                    return self.execute_primary_selection();
                }
            }
        }

        // Ctrl+O: Open location / containing folder
        if ctrl_only && is_char_key(&key, 'o') {
            if let Some(item) = self.selected_result_item().cloned() {
                if let Some(act) = item.actions.iter().find(|a| {
                    shortcut_matches(a.shortcut.as_deref(), "ctrl+o")
                        || a.id == "open_location"
                        || a.id == "open_folder"
                }) {
                    return self.execute_item_descriptor(&item, act);
                }
            }
        }

        // Ctrl+W: Close window in Windows scope
        if ctrl_only && is_char_key(&key, 'w') && self.current_scope() == SearchScope::Windows {
            if let Some(item) = self.selected_result_item().cloned() {
                if let Some(act) = item.actions.iter().find(|a| a.id == "close_window") {
                    return self.execute_item_descriptor(&item, act);
                }
            }
        }

        // Ctrl+R: Refresh in Processes / Windows scopes
        if ctrl_only
            && is_char_key(&key, 'r')
            && matches!(
                self.current_scope(),
                SearchScope::Processes | SearchScope::Windows
            )
        {
            return self.refresh_current_scope(true);
        }

        Task::none()
    }

    fn move_selection(&mut self, delta: isize) -> Task<Message> {
        let len = self.current_list_len();
        if len == 0 {
            return Task::none();
        }
        let len_i = len as isize;
        match self.current_scope() {
            SearchScope::Clipboard => {
                let next = ((self.clipboard_selected as isize + delta) % len_i + len_i) % len_i;
                self.clipboard_selected = next as usize;
                if let Some(entry) = self.clipboard_items.get(self.clipboard_selected) {
                    if let Some(ref url) = entry.image_url {
                        self.icons.preload_image_path(url);
                    }
                }
                self.scroll_to_selected()
            }
            _ => {
                let next = ((self.selected_index as isize + delta) % len_i + len_i) % len_i;
                self.selected_index = next as usize;
                let preview = self.maybe_request_file_preview();
                Task::batch([preview, self.scroll_to_selected()])
            }
        }
    }

    fn execute_primary_selection(&mut self) -> Task<Message> {
        if self.current_scope() == SearchScope::Clipboard {
            if let Some(entry) = self.selected_clipboard_entry() {
                return self.update(Message::RunClipboardAction(entry.id, "paste".to_string()));
            }
            return Task::none();
        }

        if let Some(item) = self.selected_result_item().cloned() {
            if let Some(first) = item.actions.first() {
                return self.execute_item_descriptor(&item, first);
            }
        } else if let Some(ref calc) = self.calculator {
            let answer = calc.answer.clone();
            return self.copy_calculator_text(&answer);
        }

        Task::none()
    }

    fn execute_secondary_selection(&mut self) -> Task<Message> {
        if self.current_scope() == SearchScope::Clipboard {
            if let Some(entry) = self.selected_clipboard_entry() {
                return self.update(Message::RunClipboardAction(entry.id, "copy".to_string()));
            }
            return Task::none();
        }

        if let Some(item) = self.selected_result_item().cloned() {
            // Prefer an action explicitly declaring Ctrl+Enter before falling back to actions[1]
            let chosen = item
                .actions
                .iter()
                .find(|a| shortcut_matches(a.shortcut.as_deref(), "ctrl+enter"))
                .or_else(|| item.actions.get(1))
                .or_else(|| item.actions.first());
            if let Some(action) = chosen {
                return self.execute_item_descriptor(&item, action);
            }
        }

        Task::none()
    }

    fn execute_item_descriptor(
        &mut self,
        item: &SearchResultItem,
        action: &ActionDescriptor,
    ) -> Task<Message> {
        self.actions_open = false;
        let req = ExecuteActionRequest {
            provider_id: item.provider_id.clone(),
            item_id: item.id.clone(),
            action_id: action.id.clone(),
            payload: action.payload.clone(),
        };

        if action.requires_confirm {
            self.confirm_dialog = Some(ConfirmState {
                title: action.title.clone(),
                message: format!(
                    "Are you sure you want to run \"{}\" on \"{}\"?",
                    action.title, item.title
                ),
                confirm_label: action.title.clone(),
                destructive: action.destructive,
                target: ConfirmTarget::ExecuteAction(Box::new(req)),
            });
            return Task::none();
        }

        self.run_execute_request(req, false)
    }

    fn run_overlay_action(&mut self, entry: OverlayActionEntry) -> Task<Message> {
        match entry.target {
            OverlayActionTarget::Execute(req) => {
                if entry.descriptor.requires_confirm {
                    self.confirm_dialog = Some(ConfirmState {
                        title: entry.descriptor.title.clone(),
                        message: format!(
                            "Are you sure you want to run \"{}\"?",
                            entry.descriptor.title
                        ),
                        confirm_label: entry.descriptor.title,
                        destructive: entry.descriptor.destructive,
                        target: ConfirmTarget::ExecuteAction(req),
                    });
                    Task::none()
                } else {
                    self.run_execute_request(*req, false)
                }
            }
            OverlayActionTarget::Clipboard { id, action } => {
                self.update(Message::RunClipboardAction(id, action))
            }
            OverlayActionTarget::ClipboardClearUnpinned => {
                self.update(Message::RequestClearUnpinnedClipboard)
            }
            OverlayActionTarget::SnapWindow { hwnd, action_id } => {
                self.update(Message::SnapWindow { hwnd, action_id })
            }
            OverlayActionTarget::CopyCalculator { text } => self.copy_calculator_text(&text),
        }
    }

    fn copy_calculator_text(&mut self, answer: &str) -> Task<Message> {
        let req = ExecuteActionRequest {
            provider_id: "calculator".to_string(),
            item_id: "calc:copy".to_string(),
            action_id: "copy_answer".to_string(),
            payload: Some(serde_json::json!({ "answer": answer })),
        };
        self.run_execute_request(req, false)
    }

    fn run_execute_request(
        &mut self,
        req: ExecuteActionRequest,
        already_confirmed: bool,
    ) -> Task<Message> {
        let res = self.runtime.execute_action(req);
        self.handle_outcome_result(res, already_confirmed)
    }

    fn handle_outcome_result(
        &mut self,
        res: Result<ActionOutcome, String>,
        already_confirmed: bool,
    ) -> Task<Message> {
        match res {
            Ok(outcome) => match outcome.kind.as_str() {
                "hide" => {
                    if let Some(msg) = outcome.message {
                        self.show_toast(msg, "success");
                    }
                    self.hide_launcher()
                }
                "toast" => {
                    self.show_toast(outcome.message.unwrap_or_else(|| "Done".to_string()), "success");
                    self.focus_search_input()
                }
                "navigate" => {
                    if let Some(scope) = outcome.scope {
                        self.push_scope(scope)
                    } else {
                        Task::none()
                    }
                }
                "refresh" => {
                    if let Some(msg) = outcome.message {
                        self.show_toast(msg, "info");
                    }
                    let refresh = self.refresh_current_scope(true);
                    Task::batch([refresh, self.focus_search_input()])
                }
                "confirm" => {
                    if already_confirmed {
                        if let Some(confirm_req) = outcome.confirm_action {
                            return self.run_execute_request(*confirm_req, true);
                        }
                        return Task::none();
                    }
                    if let Some(confirm_req) = outcome.confirm_action {
                        self.confirm_dialog = Some(ConfirmState {
                            title: outcome
                                .confirm_title
                                .unwrap_or_else(|| "Confirm Action".to_string()),
                            message: outcome
                                .confirm_message
                                .unwrap_or_else(|| "Are you sure you want to proceed?".to_string()),
                            confirm_label: "Confirm".to_string(),
                            destructive: true,
                            target: ConfirmTarget::ExecuteAction(confirm_req),
                        });
                    }
                    Task::none()
                }
                _ => Task::none(),
            },
            Err(err) => {
                self.show_toast(err, "error");
                self.focus_search_input()
            }
        }
    }
}

#[derive(Clone)]
struct EventBusKey(Arc<EventBus>);

impl Hash for EventBusKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        Arc::as_ptr(&self.0).hash(state);
    }
}

fn event_bus_stream(key: &EventBusKey) -> BoxStream<'static, Message> {
    let rx = key.0.subscribe();
    futures::stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(ev) => return Some((Message::RuntimeEvent(Box::new(ev)), rx)),
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
            }
        }
    })
    .boxed()
}

#[derive(Clone)]
struct PlatformBridgeKey(PlatformBridge);

impl Hash for PlatformBridgeKey {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.0.bridge_id().hash(state);
    }
}

fn platform_stream(key: &PlatformBridgeKey) -> BoxStream<'static, Message> {
    let rx = key.0.subscribe();
    futures::stream::unfold(rx, |mut rx| async move {
        loop {
            match rx.recv().await {
                Ok(ev) => return Some((Message::PlatformEvent(ev), rx)),
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(tokio::sync::broadcast::error::RecvError::Closed) => return None,
            }
        }
    })
    .boxed()
}

fn is_char_key(key: &Key, expected: char) -> bool {
    match key.as_ref() {
        Key::Character(s) => s
            .chars()
            .next()
            .is_some_and(|c| c.eq_ignore_ascii_case(&expected)),
        _ => false,
    }
}

fn shortcut_matches(shortcut: Option<&str>, target: &str) -> bool {
    let Some(raw) = shortcut else {
        return false;
    };
    let normalized: String = raw
        .chars()
        .filter(|c| !c.is_whitespace())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    normalized == target
}

fn format_recorded_hotkey(key: &Key, modifiers: Modifiers) -> Option<String> {
    let main_token = match key.as_ref() {
        Key::Named(Named::Control | Named::Alt | Named::Shift | Named::Super) => return None,
        Key::Named(Named::Space) => "Space".to_string(),
        Key::Named(Named::Tab) => "Tab".to_string(),
        Key::Named(Named::Enter) => "Enter".to_string(),
        Key::Named(Named::Backspace) => "Backspace".to_string(),
        Key::Named(Named::Delete) => "Delete".to_string(),
        Key::Named(Named::Insert) => "Insert".to_string(),
        Key::Named(Named::Home) => "Home".to_string(),
        Key::Named(Named::End) => "End".to_string(),
        Key::Named(Named::PageUp) => "PageUp".to_string(),
        Key::Named(Named::PageDown) => "PageDown".to_string(),
        Key::Named(Named::ArrowUp) => "Up".to_string(),
        Key::Named(Named::ArrowDown) => "Down".to_string(),
        Key::Named(Named::ArrowLeft) => "Left".to_string(),
        Key::Named(Named::ArrowRight) => "Right".to_string(),
        Key::Named(Named::F1) => "F1".to_string(),
        Key::Named(Named::F2) => "F2".to_string(),
        Key::Named(Named::F3) => "F3".to_string(),
        Key::Named(Named::F4) => "F4".to_string(),
        Key::Named(Named::F5) => "F5".to_string(),
        Key::Named(Named::F6) => "F6".to_string(),
        Key::Named(Named::F7) => "F7".to_string(),
        Key::Named(Named::F8) => "F8".to_string(),
        Key::Named(Named::F9) => "F9".to_string(),
        Key::Named(Named::F10) => "F10".to_string(),
        Key::Named(Named::F11) => "F11".to_string(),
        Key::Named(Named::F12) => "F12".to_string(),
        Key::Character(s) => match s {
            "," => "Comma".to_string(),
            "." => "Period".to_string(),
            "/" => "Slash".to_string(),
            "\\" => "Backslash".to_string(),
            "`" => "Backquote".to_string(),
            "-" => "Minus".to_string(),
            "=" => "Equal".to_string(),
            "[" => "BracketLeft".to_string(),
            "]" => "BracketRight".to_string(),
            ";" => "Semicolon".to_string(),
            "'" => "Quote".to_string(),
            other if other.len() == 1 && other.bytes().all(|b| b.is_ascii_alphanumeric()) => {
                other.to_ascii_uppercase()
            }
            _ => return None,
        },
        _ => return None,
    };

    let mut parts = Vec::new();
    if modifiers.control() {
        parts.push("Ctrl");
    }
    if modifiers.alt() {
        parts.push("Alt");
    }
    if modifiers.shift() {
        parts.push("Shift");
    }
    if modifiers.logo() {
        parts.push("Super");
    }

    let is_fn_key = main_token.starts_with('F')
        && main_token.len() >= 2
        && main_token[1..].bytes().all(|b| b.is_ascii_digit());
    if parts.is_empty() && !is_fn_key {
        return None;
    }

    parts.push(&main_token);
    Some(parts.join("+"))
}

pub fn extract_file_path(item: &SearchResultItem) -> String {
    for action in &item.actions {
        if let Some(ref payload) = action.payload {
            if let Some(s) = payload.as_str() {
                if !s.is_empty() {
                    return s.to_string();
                }
            }
            if let Some(s) = payload.get("path").and_then(|v| v.as_str()) {
                if !s.is_empty() {
                    return s.to_string();
                }
            }
        }
    }

    let stripped = item.id.strip_prefix("file:").unwrap_or(&item.id);
    if stripped.contains('\\') || stripped.contains('/') {
        return stripped.to_string();
    }

    if let Some(ref sub) = item.subtitle {
        if sub.to_ascii_lowercase().ends_with(&item.title.to_ascii_lowercase()) {
            return sub.clone();
        }
        let sep = if sub.contains('\\') { '\\' } else { '/' };
        return format!("{}{sep}{}", sub.trim_end_matches(['\\', '/']), item.title);
    }

    item.title.clone()
}

pub fn is_folder_item(item: &SearchResultItem) -> bool {
    if let hydra_core::core::types::IconSource::Lucide(ref name) = item.icon {
        if name.to_ascii_lowercase().contains("folder") {
            return true;
        }
    }
    if let Some(ref tag) = item.accessory_tag {
        let lower = tag.to_ascii_lowercase();
        if lower == "folder" || lower == "dir" || lower == "directory" {
            return true;
        }
    }
    item.category.to_ascii_lowercase().contains("folder")
}

pub fn file_extension(name: &str) -> String {
    let lower = name.to_ascii_lowercase();
    if lower == "dockerfile" || lower == "makefile" {
        return lower;
    }
    match lower.rsplit_once('.') {
        Some((stem, ext)) if !stem.is_empty() && !ext.is_empty() => ext.to_string(),
        _ => String::new(),
    }
}

pub fn scope_label(scope: SearchScope) -> &'static str {
    match scope {
        SearchScope::Root => "Hydra",
        SearchScope::Files => "Files",
        SearchScope::Clipboard => "Clipboard",
        SearchScope::Windows => "Windows",
        SearchScope::Processes => "Processes & Ports",
        SearchScope::Settings => "Settings",
    }
}

pub fn scope_placeholder(scope: SearchScope) -> &'static str {
    match scope {
        SearchScope::Root => "Search apps, files, commands, math...",
        SearchScope::Files => "Search indexed files and folders...",
        SearchScope::Clipboard => "Search clipboard history...",
        SearchScope::Windows => "Switch or snap open windows...",
        SearchScope::Processes => "Search running processes or port numbers...",
        SearchScope::Settings => "Hydra Settings — Esc to return",
    }
}

pub fn scope_icon_name(scope: SearchScope) -> &'static str {
    match scope {
        SearchScope::Root => "search",
        SearchScope::Files => "search",
        SearchScope::Clipboard => "clipboard",
        SearchScope::Windows => "app-window",
        SearchScope::Processes => "cpu",
        SearchScope::Settings => "settings",
    }
}

pub fn is_high_memory_process(item: &SearchResultItem) -> bool {
    let Some(raw) = item.accessory_text.as_deref() else {
        return false;
    };
    for segment in raw.split('·') {
        let part = segment.trim();
        let upper = part.to_ascii_uppercase();
        if let Some(gb_str) = upper.strip_suffix("GB") {
            if let Ok(gb) = gb_str.trim().parse::<f64>() {
                if gb >= 0.1 {
                    return true;
                }
            }
        } else if let Some(mb_str) = upper.strip_suffix("MB") {
            if let Ok(mb) = mb_str.trim().parse::<f64>() {
                if mb >= 100.0 {
                    return true;
                }
            }
        }
    }
    false
}

pub fn preset_display_name(preset_id: &str) -> &'static str {
    preset_meta(preset_id).name
}

#[cfg(test)]
mod tests {
    use super::*;
    use hydra_core::core::types::IconSource;

    fn mock_process(accessory: Option<&str>) -> SearchResultItem {
        SearchResultItem {
            id: "proc:123".to_string(),
            provider_id: "dev_tools".to_string(),
            title: "node.exe".to_string(),
            subtitle: None,
            category: "Processes".to_string(),
            score: 100.0,
            match_indices: Vec::new(),
            icon: IconSource::Lucide("cpu".to_string()),
            accessory_text: accessory.map(ToString::to_string),
            accessory_tag: None,
            pinned: false,
            actions: Vec::new(),
        }
    }

    #[test]
    fn high_memory_filter_parses_mb_and_gb_thresholds() {
        assert!(is_high_memory_process(&mock_process(Some("245 MB · 2.1% CPU"))));
        assert!(is_high_memory_process(&mock_process(Some("100 MB"))));
        assert!(is_high_memory_process(&mock_process(Some("1.4 GB · 0.5% CPU"))));
        assert!(!is_high_memory_process(&mock_process(Some("42 MB · 0.1% CPU"))));
        assert!(!is_high_memory_process(&mock_process(Some("840 KB"))));
        assert!(!is_high_memory_process(&mock_process(None)));
    }
}
