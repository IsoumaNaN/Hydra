use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use chrono::Utc;

use crate::core::db::Database;
use crate::core::events::HydraEvent;
use crate::core::provider::{
    fuzzy_match, ExecutionContext, SearchContext, SearchProvider, SearchQuery,
};
use crate::core::types::{
    ActionDescriptor, ActionOutcome, CalculatorResult, ExecuteActionRequest, IconSource,
    SearchRequest, SearchResponse, SearchResultItem, SearchScope,
};

struct BuiltInViewCommand {
    id: &'static str,
    title: &'static str,
    subtitle: &'static str,
    keywords: &'static str,
    icon: &'static str,
    shortcut: Option<&'static str>,
    accessory_tag: Option<&'static str>,
    scope: SearchScope,
}

const BUILTIN_VIEW_COMMANDS: &[BuiltInViewCommand] = &[
    BuiltInViewCommand {
        id: "hydra:view:files",
        title: "Search Files",
        subtitle: "Browse and preview indexed files and folders",
        keywords: "files folders browse documents explorer f",
        icon: "folder-search",
        shortcut: None,
        accessory_tag: Some("f"),
        scope: SearchScope::Files,
    },
    BuiltInViewCommand {
        id: "hydra:view:clipboard",
        title: "Clipboard History",
        subtitle: "Search, preview, and paste recent clipboard entries",
        keywords: "clipboard history copy paste snippets cb",
        icon: "clipboard-list",
        shortcut: Some("Alt+Shift+V"),
        accessory_tag: Some("cb"),
        scope: SearchScope::Clipboard,
    },
    BuiltInViewCommand {
        id: "hydra:view:windows",
        title: "Window Switcher",
        subtitle: "Switch to, close, or snap open application windows",
        keywords: "window switcher snap layout desktop focus w",
        icon: "app-window",
        shortcut: None,
        accessory_tag: Some("w"),
        scope: SearchScope::Windows,
    },
    BuiltInViewCommand {
        id: "hydra:view:processes",
        title: "Process & Port Manager",
        subtitle: "Inspect running processes and kill listening TCP ports",
        keywords: "process manager task kill port pid cpu memory proc",
        icon: "cpu",
        shortcut: None,
        accessory_tag: Some("kill"),
        scope: SearchScope::Processes,
    },
    BuiltInViewCommand {
        id: "hydra:view:settings",
        title: "Hydra Settings",
        subtitle: "Configure hotkeys, theme, backdrop, folders, and quicklinks",
        keywords: "settings preferences config hotkey theme backdrop quicklinks",
        icon: "settings",
        shortcut: Some("Ctrl+,"),
        accessory_tag: None,
        scope: SearchScope::Settings,
    },
];

enum ThemeIconKind {
    Color(&'static str),
    CustomAccent,
    Lucide(&'static str),
}

struct BuiltInThemeCommand {
    id: &'static str,
    title: &'static str,
    label: &'static str,
    subtitle: &'static str,
    keywords: &'static str,
    icon: ThemeIconKind,
    preset: Option<&'static str>, // None => toggle ambient effects
}

const BUILTIN_THEME_COMMANDS: &[BuiltInThemeCommand] = &[
    BuiltInThemeCommand {
        id: "builtin:theme:anime-waifu",
        title: "Theme: Anime Dusk (Waifu)",
        label: "Anime Dusk",
        subtitle: "Kyoto dusk window artwork with dusty-rose slate glass",
        keywords: "theme waifu anime dusk kyoto sakura rose pink",
        icon: ThemeIconKind::Color("#d88aa4"),
        preset: Some("anime-waifu"),
    },
    BuiltInThemeCommand {
        id: "builtin:theme:christmas",
        title: "Theme: Nordic Winter (Giáng Sinh)",
        label: "Nordic Winter (Giáng Sinh)",
        subtitle: "Midnight pine spruce, antique brass & soft falling snow",
        keywords: "theme christmas giang sinh noel nordic winter snow tuyet holiday",
        icon: ThemeIconKind::Color("#cca35e"),
        preset: Some("christmas"),
    },
    BuiltInThemeCommand {
        id: "builtin:theme:tet",
        title: "Theme: Lacquer Tết (Tết Nguyên Đán)",
        label: "Lacquer Tết",
        subtitle: "Matte oxblood sơn mài lacquer & antique-gold hoa mai",
        keywords: "theme tet nguyen dan lacquer lunar new year hoa mai hoa dao son mai xuan",
        icon: ThemeIconKind::Color("#d6ad5c"),
        preset: Some("tet"),
    },
    BuiltInThemeCommand {
        id: "builtin:theme:sakura",
        title: "Theme: Rosé Dusk (Sakura)",
        label: "Rosé Dusk",
        subtitle: "Muted twilight rose-violet glass with gentle sakura petals",
        keywords: "theme sakura rose dusk cherry blossom twilight pink",
        icon: ThemeIconKind::Color("#d48aa6"),
        preset: Some("sakura"),
    },
    BuiltInThemeCommand {
        id: "builtin:theme:cyberpunk",
        title: "Theme: Tokyo Midnight",
        label: "Tokyo Midnight",
        subtitle: "Restrained slate-indigo midnight glass with ice-cyan accents",
        keywords: "theme cyberpunk tokyo midnight night slate cyan",
        icon: ThemeIconKind::Color("#7dcfff"),
        preset: Some("cyberpunk"),
    },
    BuiltInThemeCommand {
        id: "builtin:theme:aurora",
        title: "Theme: Nordic Mist (Aurora)",
        label: "Nordic Mist",
        subtitle: "Deep arctic slate glass with muted frost-teal highlights",
        keywords: "theme aurora nordic mist nord borealis frost teal",
        icon: ThemeIconKind::Color("#76b5b0"),
        preset: Some("aurora"),
    },
    BuiltInThemeCommand {
        id: "builtin:theme:forest",
        title: "Theme: Everforest",
        label: "Everforest",
        subtitle: "Calm charcoal-sage woodland palette with subtle fireflies",
        keywords: "theme forest everforest matcha sage woodland nature calm",
        icon: ThemeIconKind::Color("#8fb996"),
        preset: Some("forest"),
    },
    BuiltInThemeCommand {
        id: "builtin:theme:default",
        title: "Theme: Obsidian Default",
        label: "Obsidian Default",
        subtitle: "Classic crisp Windows 11 translucent Acrylic/Mica glass",
        keywords: "theme default obsidian glass classic reset",
        icon: ThemeIconKind::Color("#818cf8"),
        preset: Some("default"),
    },
    BuiltInThemeCommand {
        id: "builtin:theme:custom",
        title: "Theme: Custom Studio",
        label: "Custom Studio",
        subtitle: "Your custom wallpaper/GIF, accent color & ambient particles",
        keywords: "theme custom studio wallpaper gif background accent",
        icon: ThemeIconKind::CustomAccent,
        preset: Some("custom"),
    },
    BuiltInThemeCommand {
        id: "builtin:theme:toggle-effects",
        title: "Theme: Toggle Ambient Effects",
        label: "Toggle Ambient Effects",
        subtitle: "Enable or disable subtle snow, sakura petals & particles",
        keywords: "theme effects particles snow petals animation toggle",
        icon: ThemeIconKind::Lucide("sparkles"),
        preset: None,
    },
];

pub struct SearchEngine {
    providers: Vec<Arc<dyn SearchProvider>>,
}

impl Default for SearchEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SearchEngine {
    pub fn new() -> Self {
        Self {
            providers: Vec::new(),
        }
    }

    pub fn register_provider(&mut self, provider: Arc<dyn SearchProvider>) {
        self.providers.push(provider);
    }

    pub fn providers(&self) -> &[Arc<dyn SearchProvider>] {
        &self.providers
    }

    pub fn search(&self, request: &SearchRequest, ctx: &SearchContext) -> SearchResponse {
        let start = Instant::now();
        let limit = request.limit.unwrap_or(50).clamp(1, 200);
        let parsed = self.parse_query(request, limit, ctx);

        let mut calculator: Option<CalculatorResult> = None;
        let mut items: Vec<SearchResultItem> = Vec::new();

        match request.scope {
            SearchScope::Settings => {
                // Settings view is rendered directly by frontend.
            }
            SearchScope::Root => {
                // Calculator / color live card (only when not routed to a non-calculator prefix)
                if parsed.prefix.is_none() && !parsed.text.is_empty() {
                    for provider in &self.providers {
                        if let Some(calc) = provider.evaluate_calculator(&parsed, ctx) {
                            calculator = Some(calc);
                            break;
                        }
                    }
                }

                if let Some(ref pfx) = parsed.prefix {
                    // Prefix-routed query: only invoke providers that claim this prefix
                    for provider in &self.providers {
                        if provider.matches_prefix(pfx, ctx) {
                            items.extend(provider.search(&parsed, ctx));
                        }
                    }
                } else {
                    // Built-in Hydra commands & Theme Switcher
                    items.extend(self.search_builtin_commands(&parsed, ctx));

                    // All registered providers
                    for provider in &self.providers {
                        items.extend(provider.search(&parsed, ctx));
                    }
                }
            }
            scope => {
                let target_provider_id = match scope {
                    SearchScope::Files => "files",
                    SearchScope::Clipboard => "clipboard",
                    SearchScope::Windows => "windows",
                    SearchScope::Processes => "dev_tools",
                    SearchScope::Root | SearchScope::Settings => "",
                };
                for provider in &self.providers {
                    if provider.id() == target_provider_id {
                        items.extend(provider.search(&parsed, ctx));
                    }
                }
            }
        }

        self.apply_frecency_and_sort(&parsed, ctx, &mut items);
        items.truncate(limit);

        if request.scope == SearchScope::Root {
            Self::group_items_by_category(&mut items, parsed.text.is_empty());
        }

        SearchResponse {
            query: request.query.clone(),
            scope: request.scope,
            items,
            calculator,
            elapsed_ms: start.elapsed().as_millis() as u64,
        }
    }

    pub fn execute(
        &self,
        action: &ExecuteActionRequest,
        ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        if action.action_id == "hydra:toggle_pin" {
            let now_pinned = ctx
                .db
                .toggle_pinned(&action.item_id, &action.provider_id)
                .map_err(|e| e.to_string())?;
            let msg = if now_pinned {
                "Pinned item".to_string()
            } else {
                "Unpinned item".to_string()
            };
            return Ok(ActionOutcome::refresh(Some(msg)));
        }

        if action.provider_id == "hydra" || action.provider_id == "builtin" {
            if let Some(cmd) = BUILTIN_VIEW_COMMANDS.iter().find(|c| c.id == action.item_id) {
                let _ = ctx.db.record_use(&action.item_id, &action.provider_id);
                return Ok(ActionOutcome::navigate(cmd.scope));
            }
            if let Some(tcmd) = BUILTIN_THEME_COMMANDS.iter().find(|c| c.id == action.item_id) {
                return self.execute_theme_command(tcmd, ctx);
            }
            return Err(format!("Unknown built-in command: {}", action.item_id));
        }

        let provider = self
            .providers
            .iter()
            .find(|p| p.id() == action.provider_id)
            .ok_or_else(|| format!("Unknown provider: {}", action.provider_id))?;

        let outcome = provider.execute(action, ctx)?;

        if matches!(outcome.kind.as_str(), "hide" | "toast" | "navigate") {
            let _ = ctx.db.record_use(&action.item_id, &action.provider_id);
        }

        Ok(outcome)
    }

    fn parse_query(
        &self,
        request: &SearchRequest,
        limit: usize,
        ctx: &SearchContext,
    ) -> SearchQuery {
        let trimmed_start = request.query.trim_start();

        if request.scope == SearchScope::Root {
            if let Some(space_idx) = trimmed_start.find(char::is_whitespace) {
                let token = &trimmed_start[..space_idx];
                let rest = trimmed_start[space_idx..].trim();
                let claimed = self.providers.iter().any(|p| p.matches_prefix(token, ctx));
                if claimed {
                    return SearchQuery {
                        raw: request.query.clone(),
                        text: rest.to_string(),
                        prefix: Some(token.to_ascii_lowercase()),
                        scope: request.scope,
                        limit,
                    };
                }
            }
        }

        SearchQuery {
            text: request.query.trim().to_string(),
            raw: request.query.clone(),
            prefix: None,
            scope: request.scope,
            limit,
        }
    }

    fn execute_theme_command(
        &self,
        cmd: &BuiltInThemeCommand,
        ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        let mut settings = ctx.db.load_settings();
        let toast_message = match cmd.preset {
            Some(preset) => {
                settings.theme_preset = preset.to_string();
                format!("Theme: {}", cmd.label)
            }
            None => {
                settings.theme_effects = !settings.theme_effects;
                if settings.theme_effects {
                    "Ambient Effects: On".to_string()
                } else {
                    "Ambient Effects: Off".to_string()
                }
            }
        };

        settings.sanitize();
        ctx.db
            .save_settings(&settings)
            .map_err(|e| format!("Failed to save theme setting: {e}"))?;

        if let Some(ref shared) = ctx.shared_settings {
            *shared.write() = settings.clone();
        }
        ctx.events.emit(HydraEvent::SettingsUpdated(settings.clone()));
        if cmd.preset.is_some() {
            ctx.events.emit(HydraEvent::WindowStyleChanged(settings));
        }

        let _ = ctx.db.record_use(cmd.id, "builtin");
        Ok(ActionOutcome::toast(toast_message))
    }

    fn search_builtin_commands(
        &self,
        query: &SearchQuery,
        ctx: &SearchContext,
    ) -> Vec<SearchResultItem> {
        let mut out = Vec::new();
        for (idx, cmd) in BUILTIN_VIEW_COMMANDS.iter().enumerate() {
            if query.text.is_empty() {
                out.push(self.build_command_item(cmd, 80.0 - idx as f64, Vec::new()));
                continue;
            }

            if let Some((score, indices)) = fuzzy_match(&query.text, cmd.title) {
                out.push(self.build_command_item(cmd, score as f64 + 60.0, indices));
            } else if let Some((kw_score, _)) = fuzzy_match(&query.text, cmd.keywords) {
                out.push(self.build_command_item(cmd, kw_score as f64 * 0.75, Vec::new()));
            }
        }

        // Theme Switcher commands appear on non-empty Root queries matching title or EN/VI keywords
        if !query.text.is_empty() {
            for tcmd in BUILTIN_THEME_COMMANDS {
                if let Some((score, indices)) = fuzzy_match(&query.text, tcmd.title) {
                    out.push(self.build_theme_command_item(
                        tcmd,
                        score as f64 + 75.0,
                        indices,
                        ctx,
                    ));
                } else if let Some((kw_score, _)) = fuzzy_match(&query.text, tcmd.keywords) {
                    out.push(self.build_theme_command_item(
                        tcmd,
                        kw_score as f64 * 0.85 + 30.0,
                        Vec::new(),
                        ctx,
                    ));
                }
            }
        }

        out
    }

    fn build_theme_command_item(
        &self,
        cmd: &BuiltInThemeCommand,
        score: f64,
        match_indices: Vec<u32>,
        ctx: &SearchContext,
    ) -> SearchResultItem {
        let is_active = cmd
            .preset
            .is_some_and(|p| p == ctx.settings.theme_preset.as_str());
        let accessory_tag = match cmd.preset {
            Some(_) if is_active => Some("Active".to_string()),
            Some(_) => Some("Theme".to_string()),
            None => Some(if ctx.settings.theme_effects {
                "On".to_string()
            } else {
                "Off".to_string()
            }),
        };

        let apply_action = ActionDescriptor::new(
            "apply_theme",
            if cmd.preset.is_some() {
                "Apply Theme"
            } else {
                "Toggle Effects"
            },
        )
        .shortcut("Enter")
        .icon("sparkles");

        let pin_action = ActionDescriptor::new("hydra:toggle_pin", "Toggle Pin")
            .shortcut("Ctrl+P")
            .icon("pin");

        let icon = match cmd.icon {
            ThemeIconKind::Color(hex) => IconSource::Color(hex.to_string()),
            ThemeIconKind::CustomAccent => IconSource::Color(ctx.settings.custom_accent.clone()),
            ThemeIconKind::Lucide(name) => IconSource::Lucide(name.to_string()),
        };

        SearchResultItem {
            id: cmd.id.to_string(),
            provider_id: "builtin".to_string(),
            title: cmd.title.to_string(),
            subtitle: Some(cmd.subtitle.to_string()),
            category: "Themes".to_string(),
            score,
            match_indices,
            icon,
            accessory_text: None,
            accessory_tag,
            pinned: false,
            actions: vec![apply_action, pin_action],
        }
    }

    fn build_command_item(
        &self,
        cmd: &BuiltInViewCommand,
        score: f64,
        match_indices: Vec<u32>,
    ) -> SearchResultItem {
        let mut open_action = ActionDescriptor::new("open", "Open View").icon("arrow-right");
        if let Some(sc) = cmd.shortcut {
            open_action = open_action.shortcut(sc);
        } else {
            open_action = open_action.shortcut("Enter");
        }
        let pin_action = ActionDescriptor::new("hydra:toggle_pin", "Toggle Pin")
            .shortcut("Ctrl+P")
            .icon("pin");

        SearchResultItem {
            id: cmd.id.to_string(),
            provider_id: "hydra".to_string(),
            title: cmd.title.to_string(),
            subtitle: Some(cmd.subtitle.to_string()),
            category: "Hydra".to_string(),
            score,
            match_indices,
            icon: IconSource::Lucide(cmd.icon.to_string()),
            accessory_text: cmd.shortcut.map(ToString::to_string),
            accessory_tag: cmd.accessory_tag.map(ToString::to_string),
            pinned: false,
            actions: vec![open_action, pin_action],
        }
    }

    fn apply_frecency_and_sort(
        &self,
        query: &SearchQuery,
        ctx: &SearchContext,
        items: &mut [SearchResultItem],
    ) {
        let frecency_map = ctx.db.get_frecency_map().unwrap_or_default();
        let now = Utc::now().timestamp();
        let query_lower = query.text.to_lowercase();

        for item in items.iter_mut() {
            if let Some(rec) = frecency_map.get(&item.id) {
                if rec.pinned {
                    item.pinned = true;
                }
                let fscore = Database::compute_frecency_score(rec.use_count, rec.last_used, now);
                item.score += fscore * 35.0;
            }

            if item.pinned {
                item.score += 10_000.0;
            }

            if !query_lower.is_empty() {
                let title_lower = item.title.to_lowercase();
                if title_lower == query_lower {
                    item.score += 300.0;
                } else if title_lower.starts_with(&query_lower) {
                    item.score += 150.0;
                }
            }
        }

        items.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(Ordering::Equal)
                .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        });
    }

    fn group_items_by_category(items: &mut Vec<SearchResultItem>, is_empty_query: bool) {
        if items.len() <= 1 {
            return;
        }

        let mut category_order: Vec<String> = Vec::new();
        let mut buckets: HashMap<String, Vec<SearchResultItem>> = HashMap::new();

        for item in items.drain(..) {
            if !buckets.contains_key(&item.category) {
                category_order.push(item.category.clone());
            }
            buckets.entry(item.category.clone()).or_default().push(item);
        }

        if is_empty_query {
            category_order.sort_by_key(|cat| match cat.as_str() {
                "Applications" => 0usize,
                "Hydra" => 1usize,
                _ => 2usize,
            });
        }

        for cat in category_order {
            if let Some(mut bucket) = buckets.remove(&cat) {
                items.append(&mut bucket);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::events::EventBus;
    use crate::core::icons::IconCache;
    use crate::core::types::AppSettings;
    use crate::core::window_mgr::WindowManager;
    use tempfile::tempdir;

    struct MockProvider {
        id: &'static str,
        prefixes: &'static [&'static str],
        items: Vec<(&'static str, &'static str)>,
    }

    impl SearchProvider for MockProvider {
        fn id(&self) -> &'static str {
            self.id
        }
        fn name(&self) -> &'static str {
            self.id
        }
        fn prefixes(&self) -> &'static [&'static str] {
            self.prefixes
        }
        fn search(&self, query: &SearchQuery, _ctx: &SearchContext) -> Vec<SearchResultItem> {
            self.items
                .iter()
                .filter_map(|(id, title)| {
                    let (score, indices) = fuzzy_match(&query.text, title)?;
                    Some(SearchResultItem {
                        id: (*id).to_string(),
                        provider_id: self.id.to_string(),
                        title: (*title).to_string(),
                        subtitle: None,
                        category: self.id.to_string(),
                        score: score as f64,
                        match_indices: indices,
                        icon: IconSource::Lucide("box".to_string()),
                        accessory_text: None,
                        accessory_tag: None,
                        pinned: false,
                        actions: vec![ActionDescriptor::new("open", "Open")],
                    })
                })
                .collect()
        }
        fn execute(
            &self,
            _action: &ExecuteActionRequest,
            _ctx: &ExecutionContext,
        ) -> Result<ActionOutcome, String> {
            Ok(ActionOutcome::hide())
        }
    }

    fn test_ctx() -> (SearchContext, ExecutionContext, tempfile::TempDir) {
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
            events: Arc::new(EventBus::new()),
        };
        (sctx, ectx, dir)
    }

    #[test]
    fn fuzzy_match_vietnamese_normalization_and_indices() {
        let res = fuzzy_match("tieng viet", "Tiếng Việt Launcher");
        assert!(res.is_some(), "should match normalized Vietnamese text");
        let (score, indices) = res.unwrap();
        assert!(score > 0);
        assert!(!indices.is_empty());
        assert_eq!(indices[0], 0);

        let res2 = fuzzy_match("dien thoai", "Điện Thoại");
        assert!(res2.is_some(), "should match Vietnamese Đ/ệ/ạ");
        let (_, indices2) = res2.unwrap();
        assert_eq!(indices2[0], 0);
    }

    #[test]
    fn prefix_routing_isolates_provider() {
        let (sctx, _ectx, _dir) = test_ctx();
        let mut engine = SearchEngine::new();
        engine.register_provider(Arc::new(MockProvider {
            id: "apps",
            prefixes: &[],
            items: vec![("app:firefox", "Firefox")],
        }));
        engine.register_provider(Arc::new(MockProvider {
            id: "files",
            prefixes: &["f"],
            items: vec![("file:readme", "README.md"), ("file:report", "report.pdf")],
        }));

        let resp = engine.search(
            &SearchRequest {
                query: "f rep".to_string(),
                scope: SearchScope::Root,
                limit: Some(10),
            },
            &sctx,
        );
        assert_eq!(resp.items.len(), 1);
        assert_eq!(resp.items[0].provider_id, "files");
        assert_eq!(resp.items[0].id, "file:report");
        assert!(!resp.items[0].match_indices.is_empty());
    }

    #[test]
    fn frecency_and_pinning_boost_ranking() {
        let (sctx, ectx, _dir) = test_ctx();
        let mut engine = SearchEngine::new();
        engine.register_provider(Arc::new(MockProvider {
            id: "apps",
            prefixes: &[],
            items: vec![
                ("app:alpha", "Visual Studio"),
                ("app:beta", "Visual Studio Code"),
            ],
        }));

        // Use app:beta multiple times via execute()
        for _ in 0..4 {
            let outcome = engine
                .execute(
                    &ExecuteActionRequest {
                        provider_id: "apps".to_string(),
                        item_id: "app:beta".to_string(),
                        action_id: "open".to_string(),
                        payload: None,
                    },
                    &ectx,
                )
                .unwrap();
            assert_eq!(outcome.kind, "hide");
        }

        let resp = engine.search(
            &SearchRequest {
                query: "vis".to_string(),
                scope: SearchScope::Root,
                limit: Some(10),
            },
            &sctx,
        );
        assert_eq!(resp.items[0].id, "app:beta");

        // Pin app:alpha -> should leapfrog app:beta
        let pin_out = engine
            .execute(
                &ExecuteActionRequest {
                    provider_id: "apps".to_string(),
                    item_id: "app:alpha".to_string(),
                    action_id: "hydra:toggle_pin".to_string(),
                    payload: None,
                },
                &ectx,
            )
            .unwrap();
        assert_eq!(pin_out.kind, "refresh");

        let resp2 = engine.search(
            &SearchRequest {
                query: "vis".to_string(),
                scope: SearchScope::Root,
                limit: Some(10),
            },
            &sctx,
        );
        assert_eq!(resp2.items[0].id, "app:alpha");
        assert!(resp2.items[0].pinned);
    }

    #[test]
    fn builtin_commands_navigate_on_execute() {
        let (sctx, ectx, _dir) = test_ctx();
        let engine = SearchEngine::new();

        let resp = engine.search(
            &SearchRequest {
                query: "clip".to_string(),
                scope: SearchScope::Root,
                limit: Some(10),
            },
            &sctx,
        );
        assert!(resp.items.iter().any(|i| i.id == "hydra:view:clipboard"));

        let out = engine
            .execute(
                &ExecuteActionRequest {
                    provider_id: "hydra".to_string(),
                    item_id: "hydra:view:clipboard".to_string(),
                    action_id: "open".to_string(),
                    payload: None,
                },
                &ectx,
            )
            .unwrap();
        assert_eq!(out.kind, "navigate");
        assert_eq!(out.scope, Some(SearchScope::Clipboard));
    }

    #[test]
    fn theme_switcher_commands_match_en_vi_keywords_and_persist() {
        let (sctx, ectx, _dir) = test_ctx();
        let engine = SearchEngine::new();

        for (query, expected_id) in [
            ("waifu", "builtin:theme:anime-waifu"),
            ("giang sinh", "builtin:theme:christmas"),
            ("tet", "builtin:theme:tet"),
            ("hoa mai", "builtin:theme:tet"),
            ("tokyo", "builtin:theme:cyberpunk"),
            ("nord", "builtin:theme:aurora"),
        ] {
            let resp = engine.search(
                &SearchRequest {
                    query: query.to_string(),
                    scope: SearchScope::Root,
                    limit: Some(20),
                },
                &sctx,
            );
            let found = resp
                .items
                .iter()
                .find(|i| i.id == expected_id && i.provider_id == "builtin");
            assert!(
                found.is_some(),
                "query '{query}' should return theme command '{expected_id}'"
            );
            assert!(
                !matches!(found.unwrap().icon, IconSource::Emoji(_)),
                "theme commands should use Color/Lucide icons, not Emoji"
            );
        }

        // Execute Theme: Anime Dusk (Waifu) and verify SQLite persistence
        let out = engine
            .execute(
                &ExecuteActionRequest {
                    provider_id: "builtin".to_string(),
                    item_id: "builtin:theme:anime-waifu".to_string(),
                    action_id: "apply_theme".to_string(),
                    payload: None,
                },
                &ectx,
            )
            .unwrap();
        assert_eq!(out.kind, "toast");
        assert_eq!(out.message.as_deref(), Some("Theme: Anime Dusk"));
        assert_eq!(ectx.db.load_settings().theme_preset, "anime-waifu");

        // Toggle ambient effects and verify persisted flip without emitting WindowStyleChanged
        let mut rx = ectx.events.subscribe();
        let out2 = engine
            .execute(
                &ExecuteActionRequest {
                    provider_id: "builtin".to_string(),
                    item_id: "builtin:theme:toggle-effects".to_string(),
                    action_id: "apply_theme".to_string(),
                    payload: None,
                },
                &ectx,
            )
            .unwrap();
        assert_eq!(out2.kind, "toast");
        assert!(!ectx.db.load_settings().theme_effects);
        assert!(matches!(rx.try_recv(), Ok(HydraEvent::SettingsUpdated(_))));
        assert!(
            rx.try_recv().is_err(),
            "toggling ambient effects must not emit WindowStyleChanged"
        );
    }

    #[test]
    fn root_search_groups_categories_without_repeating_headers() {
        let (sctx, _ectx, _dir) = test_ctx();

        struct InterleavedAppsProvider;
        impl SearchProvider for InterleavedAppsProvider {
            fn id(&self) -> &'static str {
                "apps"
            }
            fn name(&self) -> &'static str {
                "Applications"
            }
            fn search(&self, query: &SearchQuery, _ctx: &SearchContext) -> Vec<SearchResultItem> {
                if query.text.is_empty() {
                    // Lower base scores than built-in Hydra commands (80..76) and interleaved
                    vec![
                        SearchResultItem {
                            id: "app:top".to_string(),
                            provider_id: "apps".to_string(),
                            title: "Alpha App".to_string(),
                            subtitle: None,
                            category: "Applications".to_string(),
                            score: 95.0,
                            match_indices: vec![],
                            icon: IconSource::Lucide("box".to_string()),
                            accessory_text: None,
                            accessory_tag: None,
                            pinned: false,
                            actions: vec![ActionDescriptor::new("open", "Open")],
                        },
                        SearchResultItem {
                            id: "app:low".to_string(),
                            provider_id: "apps".to_string(),
                            title: "Beta App".to_string(),
                            subtitle: None,
                            category: "Applications".to_string(),
                            score: 40.0,
                            match_indices: vec![],
                            icon: IconSource::Lucide("box".to_string()),
                            accessory_text: None,
                            accessory_tag: None,
                            pinned: false,
                            actions: vec![ActionDescriptor::new("open", "Open")],
                        },
                    ]
                } else {
                    vec![
                        SearchResultItem {
                            id: "app:s1".to_string(),
                            provider_id: "apps".to_string(),
                            title: "Settings Helper".to_string(),
                            subtitle: None,
                            category: "Applications".to_string(),
                            score: 250.0,
                            match_indices: vec![],
                            icon: IconSource::Lucide("box".to_string()),
                            accessory_text: None,
                            accessory_tag: None,
                            pinned: false,
                            actions: vec![ActionDescriptor::new("open", "Open")],
                        },
                        SearchResultItem {
                            id: "app:s2".to_string(),
                            provider_id: "apps".to_string(),
                            title: "Secondary Set Tool".to_string(),
                            subtitle: None,
                            category: "Applications".to_string(),
                            score: 10.0,
                            match_indices: vec![],
                            icon: IconSource::Lucide("box".to_string()),
                            accessory_text: None,
                            accessory_tag: None,
                            pinned: false,
                            actions: vec![ActionDescriptor::new("open", "Open")],
                        },
                    ]
                }
            }
            fn execute(
                &self,
                _action: &ExecuteActionRequest,
                _ctx: &ExecutionContext,
            ) -> Result<ActionOutcome, String> {
                Ok(ActionOutcome::hide())
            }
        }

        let mut engine = SearchEngine::new();
        engine.register_provider(Arc::new(InterleavedAppsProvider));

        let assert_contiguous_categories = |items: &[SearchResultItem]| {
            let mut seen = std::collections::HashSet::new();
            let mut prev: Option<&str> = None;
            for item in items {
                let cat = item.category.as_str();
                if prev != Some(cat) {
                    assert!(
                        seen.insert(cat),
                        "category '{cat}' repeated in Root Search items"
                    );
                    prev = Some(cat);
                }
            }
        };

        // Empty query: Applications first, then Hydra, strictly contiguous
        let empty_resp = engine.search(
            &SearchRequest {
                query: String::new(),
                scope: SearchScope::Root,
                limit: Some(20),
            },
            &sctx,
        );
        assert_eq!(empty_resp.items[0].category, "Applications");
        assert_contiguous_categories(&empty_resp.items);

        // Non-empty query with interleaved scores: highest category first, zero repeated headers
        let query_resp = engine.search(
            &SearchRequest {
                query: "set".to_string(),
                scope: SearchScope::Root,
                limit: Some(20),
            },
            &sctx,
        );
        assert!(query_resp.items.len() >= 3);
        assert_contiguous_categories(&query_resp.items);
    }
}
