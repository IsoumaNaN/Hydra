use std::sync::Arc;

use parking_lot::RwLock;
use serde_json::json;

use crate::core::db::Database;
use crate::core::provider::{
    fuzzy_match, ExecutionContext, SearchContext, SearchProvider, SearchQuery,
};
use crate::core::types::{
    ActionDescriptor, ActionOutcome, ExecuteActionRequest, IconSource, Quicklink, SearchResultItem,
    SearchScope,
};
use crate::providers::clipboard::write_clipboard_text;

const FALLBACK_SEARCH_URL: &str = "https://www.google.com/search?q={query}";

pub struct WebProvider {
    db: Arc<Database>,
    quicklinks: RwLock<Vec<Quicklink>>,
}

impl WebProvider {
    pub fn new(db: Arc<Database>) -> Self {
        let initial = db.list_quicklinks().unwrap_or_default();
        Self {
            db,
            quicklinks: RwLock::new(initial),
        }
    }

    pub fn reload_quicklinks(&self) {
        if let Ok(links) = self.db.list_quicklinks() {
            *self.quicklinks.write() = links;
        }
    }
}

impl SearchProvider for WebProvider {
    fn id(&self) -> &'static str {
        "web"
    }

    fn name(&self) -> &'static str {
        "Web & Quicklinks"
    }

    fn prefixes(&self) -> &'static [&'static str] {
        &["g", "gh", "yt", "mdn", "rs", "npm", "wiki"]
    }

    fn matches_prefix(&self, token: &str, _ctx: &SearchContext) -> bool {
        self.quicklinks
            .read()
            .iter()
            .any(|ql| ql.keyword.eq_ignore_ascii_case(token))
    }

    fn search(&self, query: &SearchQuery, _ctx: &SearchContext) -> Vec<SearchResultItem> {
        if query.scope != SearchScope::Root {
            return Vec::new();
        }

        let links = self.quicklinks.read().clone();

        // 1. Prefix bang search (e.g. `g rust tauri`, `gh tauri`, or custom quicklink keyword)
        if let Some(ref pfx) = query.prefix {
            let Some(ql) = links.iter().find(|l| l.keyword.eq_ignore_ascii_case(pfx)) else {
                return Vec::new();
            };

            let term = query.text.trim();
            let resolved_url = expand_url_template(&ql.url_template, term);
            let title = if term.is_empty() || !template_has_placeholder(&ql.url_template) {
                format!("Open {}", ql.name)
            } else {
                format!("Search {} for \"{term}\"", ql.name)
            };

            return vec![SearchResultItem {
                id: format!("web:bang:{}:{}", ql.keyword, term.to_ascii_lowercase()),
                provider_id: self.id().to_string(),
                title,
                subtitle: Some(resolved_url.clone()),
                category: "Web Search".to_string(),
                score: 1500.0,
                match_indices: Vec::new(),
                icon: quicklink_icon(ql.icon.as_deref()),
                accessory_text: Some(ql.name.clone()),
                accessory_tag: Some(ql.keyword.clone()),
                pinned: false,
                actions: build_url_actions(&resolved_url),
            }];
        }

        let trimmed = query.text.trim();
        if trimmed.is_empty() {
            return Vec::new();
        }

        let mut results = Vec::new();

        // 2. Direct URL / localhost / IP / clean domain detector
        if let Some(url) = detect_direct_url(trimmed) {
            results.push(SearchResultItem {
                id: format!("web:url:{url}"),
                provider_id: self.id().to_string(),
                title: format!("Open URL: {trimmed}"),
                subtitle: Some(url.clone()),
                category: "Web".to_string(),
                score: 1200.0,
                match_indices: Vec::new(),
                icon: IconSource::Lucide("globe".to_string()),
                accessory_text: Some("Browser".to_string()),
                accessory_tag: Some("URL".to_string()),
                pinned: false,
                actions: build_url_actions(&url),
            });
        }

        // 3. Quicklink discovery by fuzzy-matching name or keyword (e.g. "github", "youtube")
        for ql in &links {
            let name_match = fuzzy_match(trimmed, &ql.name);
            let kw_match = if ql.keyword.eq_ignore_ascii_case(trimmed) {
                Some((220u32, Vec::new()))
            } else {
                fuzzy_match(trimmed, &ql.keyword)
            };

            let (best_score, match_indices) = match (name_match, kw_match) {
                (Some((ns, ni)), Some((ks, _))) => {
                    if ns >= ks {
                        (ns as f64, ni)
                    } else {
                        (ks as f64, Vec::new())
                    }
                }
                (Some((ns, ni)), None) => (ns as f64, ni),
                (None, Some((ks, _))) => (ks as f64 * 0.85, Vec::new()),
                (None, None) => continue,
            };

            let target_url = expand_url_template(&ql.url_template, "");
            let subtitle = if template_has_placeholder(&ql.url_template) {
                format!("Type '{} <query>' to search · {target_url}", ql.keyword)
            } else {
                target_url.clone()
            };

            results.push(SearchResultItem {
                id: format!("web:ql:{}", ql.id),
                provider_id: self.id().to_string(),
                title: ql.name.clone(),
                subtitle: Some(subtitle),
                category: "Quicklinks".to_string(),
                score: best_score * 0.85,
                match_indices,
                icon: quicklink_icon(ql.icon.as_deref()),
                accessory_text: Some("Quicklink".to_string()),
                accessory_tag: Some(ql.keyword.clone()),
                pinned: false,
                actions: build_url_actions(&target_url),
            });
        }

        // 4. Low-priority fallback web search on Root scope when query has >= 2 chars
        if trimmed.chars().count() >= 2 {
            let default_ql = links.iter().find(|l| l.keyword.eq_ignore_ascii_case("g"));
            let (engine_name, engine_kw, template) = match default_ql {
                Some(ql) => (
                    ql.name.as_str(),
                    ql.keyword.as_str(),
                    ql.url_template.as_str(),
                ),
                None => ("Google", "g", FALLBACK_SEARCH_URL),
            };

            let resolved_url = expand_url_template(template, trimmed);
            results.push(SearchResultItem {
                id: format!("web:fallback:{}", trimmed.to_ascii_lowercase()),
                provider_id: self.id().to_string(),
                title: format!("Search {engine_name} for \"{trimmed}\""),
                subtitle: Some(resolved_url.clone()),
                category: "Web Search".to_string(),
                score: 5.0,
                match_indices: Vec::new(),
                icon: IconSource::Lucide("search".to_string()),
                accessory_text: Some("Fallback".to_string()),
                accessory_tag: Some(engine_kw.to_string()),
                pinned: false,
                actions: build_url_actions(&resolved_url),
            });
        }

        results
    }

    fn execute(
        &self,
        action: &ExecuteActionRequest,
        _ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        let url = action
            .payload
            .as_ref()
            .and_then(|p| p.get("url"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| "Missing URL in web action payload".to_string())?;

        match action.action_id.as_str() {
            "open_url" | "open" => {
                open_url_in_browser(url)?;
                Ok(ActionOutcome::hide())
            }
            "copy_url" | "copy" => {
                write_clipboard_text(url)?;
                Ok(ActionOutcome::toast(format!("Copied {url}")))
            }
            other => Err(format!("Unknown web action: '{other}'")),
        }
    }
}

fn build_url_actions(url: &str) -> Vec<ActionDescriptor> {
    vec![
        ActionDescriptor::new("open_url", "Open in Browser")
            .shortcut("Enter")
            .icon("external-link")
            .payload(json!({ "url": url })),
        ActionDescriptor::new("copy_url", "Copy URL")
            .shortcut("Ctrl+Shift+C")
            .icon("copy")
            .payload(json!({ "url": url })),
    ]
}

fn quicklink_icon(icon: Option<&str>) -> IconSource {
    let normalized = icon.map(|s| s.trim().to_ascii_lowercase());
    let mapped = match normalized.as_deref() {
        Some("github") => "code-2",
        Some("youtube") => "video",
        Some(other) if !other.is_empty() => other,
        _ => "globe",
    };
    IconSource::Lucide(mapped.to_string())
}

fn template_has_placeholder(template: &str) -> bool {
    template.contains("{query}") || template.contains("%s")
}

/// Expands `{query}` (or `%s`) in a quicklink URL template using RFC 3986 percent-encoding.
/// When `query` is empty and the template contains a placeholder, resolves to the site origin.
pub fn expand_url_template(template: &str, query: &str) -> String {
    let trimmed = query.trim();
    if trimmed.is_empty() && template_has_placeholder(template) {
        return extract_origin(template).unwrap_or_else(|| {
            template
                .replace("{query}", "")
                .replace("%s", "")
        });
    }

    let encoded = urlencoding::encode(trimmed);
    if template.contains("{query}") {
        template.replace("{query}", &encoded)
    } else if template.contains("%s") {
        template.replace("%s", &encoded)
    } else {
        template.to_string()
    }
}

fn extract_origin(url: &str) -> Option<String> {
    let scheme_end = url.find("://")?;
    let after_scheme = &url[scheme_end + 3..];
    let host_end = after_scheme
        .find(['/', '?', '#'])
        .unwrap_or(after_scheme.len());
    let host = &after_scheme[..host_end];
    if host.is_empty() {
        return None;
    }
    Some(format!("{}://{}", &url[..scheme_end], host))
}

/// Detects direct URLs (`https://...`, `http://...`), `localhost[:port]`, IPv4 addresses,
/// and clean web domains (`github.com/foo`, `docs.rs`, `example.com`), normalizing to a full URL.
pub fn detect_direct_url(input: &str) -> Option<String> {
    let trimmed = input.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_whitespace) {
        return None;
    }

    let lower = trimmed.to_ascii_lowercase();

    // 1. Explicit http:// or https:// scheme
    if lower.starts_with("https://") || lower.starts_with("http://") {
        let scheme_len = if lower.starts_with("https://") { 8 } else { 7 };
        let rest = &trimmed[scheme_len..];
        let host = rest.split(['/', '?', '#']).next().unwrap_or("");
        if !host.is_empty() && !host.starts_with('.') {
            return Some(trimmed.to_string());
        }
        return None;
    }

    // Split into authority (host[:port]) and path/query/fragment
    let auth_end = trimmed.find(['/', '?', '#']).unwrap_or(trimmed.len());
    let authority = &trimmed[..auth_end];
    let has_path = auth_end < trimmed.len();
    if authority.is_empty() {
        return None;
    }

    // Parse optional :port
    let (host, port_opt) = match authority.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() => {
            let port: u16 = p.parse().ok()?;
            if port == 0 {
                return None;
            }
            (h, Some(port))
        }
        Some(_) => return None,
        None => (authority, None),
    };

    let host_lower = host.to_ascii_lowercase();

    // 2. localhost / localhost:3000 / localhost/api
    if host_lower == "localhost" {
        return Some(format!("http://{trimmed}"));
    }

    // 3. IPv4 literal (e.g. 127.0.0.1:8080, 192.168.1.1)
    if is_valid_ipv4(&host_lower) {
        return Some(format!("http://{trimmed}"));
    }

    // 4. Clean domain name (e.g. github.com, github.com/foo, docs.rs)
    if !host_lower.contains('.') || host_lower.starts_with('.') || host_lower.ends_with('.') {
        return None;
    }

    let labels: Vec<&str> = host_lower.split('.').collect();
    if labels.len() < 2 {
        return None;
    }

    for label in &labels {
        if label.is_empty()
            || label.len() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        {
            return None;
        }
    }

    let tld = *labels.last()?;
    if tld.len() < 2 || tld.len() > 24 || !tld.bytes().all(|b| b.is_ascii_alphabetic()) {
        return None;
    }

    // Avoid hijacking common local filenames like `README.md`, `main.rs`, `app.exe`, `data.json`
    // unless a web TLD is recognized or an explicit path/port accompanies a valid host.
    if is_common_web_tld(tld) || (tld == "rs" && (host_lower == "docs.rs" || has_path)) || port_opt.is_some()
    {
        return Some(format!("https://{trimmed}"));
    }

    None
}

fn is_valid_ipv4(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() != 4 {
        return false;
    }
    parts
        .iter()
        .all(|p| !p.is_empty() && p.len() <= 3 && p.parse::<u8>().is_ok())
}

fn is_common_web_tld(tld: &str) -> bool {
    matches!(
        tld,
        "com"
            | "org"
            | "net"
            | "io"
            | "dev"
            | "app"
            | "ai"
            | "co"
            | "gov"
            | "edu"
            | "me"
            | "tv"
            | "gg"
            | "xyz"
            | "info"
            | "biz"
            | "uk"
            | "de"
            | "fr"
            | "jp"
            | "vn"
            | "ca"
            | "au"
            | "in"
            | "cn"
            | "br"
            | "eu"
            | "us"
            | "ch"
            | "nl"
            | "se"
            | "no"
            | "fi"
            | "kr"
            | "tw"
            | "sg"
            | "hk"
            | "so"
            | "to"
            | "cc"
            | "ly"
            | "fm"
            | "im"
            | "is"
            | "it"
            | "es"
            | "pl"
            | "ru"
            | "ua"
            | "cz"
            | "at"
            | "be"
            | "dk"
            | "nz"
            | "za"
            | "mx"
            | "id"
            | "my"
            | "th"
            | "ph"
            | "tech"
            | "cloud"
            | "site"
            | "online"
            | "store"
            | "blog"
            | "news"
            | "docs"
            | "page"
            | "link"
            | "run"
            | "tools"
            | "codes"
            | "design"
            | "studio"
            | "digital"
            | "agency"
            | "network"
            | "systems"
            | "wiki"
    )
}

fn open_url_in_browser(url: &str) -> Result<(), String> {
    let lower = url.to_ascii_lowercase();
    if !lower.starts_with("http://") && !lower.starts_with("https://") {
        return Err(format!(
            "Refusing to open non-HTTP(S) URL: '{url}'"
        ));
    }

    #[cfg(windows)]
    {
        use windows::core::{w, PCWSTR};
        use windows::Win32::Foundation::HWND;
        use windows::Win32::UI::Shell::ShellExecuteW;
        use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

        let wide_url: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
        let res = unsafe {
            ShellExecuteW(
                HWND::default(),
                w!("open"),
                PCWSTR(wide_url.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                SW_SHOWNORMAL,
            )
        };
        if (res.0 as isize) <= 32 {
            return Err(format!(
                "ShellExecuteW failed to open URL '{url}' (code {})",
                res.0 as isize
            ));
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = url;
        Err("Opening URLs via ShellExecuteW is only supported on Windows".to_string())
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;
    use crate::core::icons::IconCache;
    use crate::core::types::AppSettings;

    fn make_provider() -> (WebProvider, SearchContext, tempfile::TempDir) {
        let dir = tempdir().unwrap();
        let db = Arc::new(Database::open_in_memory().unwrap());
        let icons = Arc::new(IconCache::new(
            dir.path().join("icons"),
            dir.path().join("clipboard"),
        ));
        let provider = WebProvider::new(db.clone());
        let ctx = SearchContext {
            db,
            settings: AppSettings::default(),
            icons,
        };
        (provider, ctx, dir)
    }

    #[test]
    fn bang_search_expands_and_url_encodes_query() {
        let (provider, ctx, _dir) = make_provider();

        assert!(provider.matches_prefix("gh", &ctx));
        assert!(provider.matches_prefix("g", &ctx));
        assert!(!provider.matches_prefix("nonexistent", &ctx));

        let q = SearchQuery {
            raw: "gh tauri".to_string(),
            text: "tauri".to_string(),
            prefix: Some("gh".to_string()),
            scope: SearchScope::Root,
            limit: 20,
        };
        let items = provider.search(&q, &ctx);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].title, "Search GitHub for \"tauri\"");
        assert_eq!(
            items[0].subtitle.as_deref(),
            Some("https://github.com/search?q=tauri")
        );
        assert!(items[0].score >= 1000.0);

        // Special characters and spaces must be percent-encoded
        let encoded_url =
            expand_url_template("https://www.google.com/search?q={query}", "rust & tauri v2+");
        assert_eq!(
            encoded_url,
            "https://www.google.com/search?q=rust%20%26%20tauri%20v2%2B"
        );
    }

    #[test]
    fn reload_quicklinks_picks_up_custom_bangs() {
        let (provider, ctx, _dir) = make_provider();
        assert!(!provider.matches_prefix("docs", &ctx));

        ctx.db
            .upsert_quicklink(&Quicklink {
                id: "ql-docs".to_string(),
                name: "Rust Docs".to_string(),
                keyword: "docs".to_string(),
                url_template: "https://docs.rs/releases/search?query={query}".to_string(),
                icon: Some("book-open".to_string()),
                built_in: false,
            })
            .unwrap();
        provider.reload_quicklinks();

        assert!(provider.matches_prefix("docs", &ctx));

        let q = SearchQuery {
            raw: "docs tokio".to_string(),
            text: "tokio".to_string(),
            prefix: Some("docs".to_string()),
            scope: SearchScope::Root,
            limit: 20,
        };
        let items = provider.search(&q, &ctx);
        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0].subtitle.as_deref(),
            Some("https://docs.rs/releases/search?query=tokio")
        );
    }

    #[test]
    fn detects_direct_urls_localhost_ips_and_clean_domains() {
        assert_eq!(
            detect_direct_url("https://example.com").as_deref(),
            Some("https://example.com")
        );
        assert_eq!(
            detect_direct_url("http://example.com/a?b=1").as_deref(),
            Some("http://example.com/a?b=1")
        );
        assert_eq!(
            detect_direct_url("localhost:3000").as_deref(),
            Some("http://localhost:3000")
        );
        assert_eq!(
            detect_direct_url("127.0.0.1:8080/health").as_deref(),
            Some("http://127.0.0.1:8080/health")
        );
        assert_eq!(
            detect_direct_url("github.com/foo").as_deref(),
            Some("https://github.com/foo")
        );
        assert_eq!(
            detect_direct_url("docs.rs").as_deref(),
            Some("https://docs.rs")
        );

        // Plain words and local source/doc filenames must NOT match as URLs
        assert_eq!(detect_direct_url("chrome"), None);
        assert_eq!(detect_direct_url("README.md"), None);
        assert_eq!(detect_direct_url("main.rs"), None);
        assert_eq!(detect_direct_url("package.json"), None);
        assert_eq!(detect_direct_url("hello world.com"), None);
    }

    #[test]
    fn discovers_quicklinks_and_provides_fallback_search() {
        let (provider, ctx, _dir) = make_provider();

        let q = SearchQuery {
            raw: "github".to_string(),
            text: "github".to_string(),
            prefix: None,
            scope: SearchScope::Root,
            limit: 20,
        };
        let items = provider.search(&q, &ctx);
        assert!(
            items.iter().any(|i| i.title == "GitHub" && i.category == "Quicklinks"),
            "should discover GitHub quicklink"
        );
        let fallback = items
            .iter()
            .find(|i| i.title == "Search Google for \"github\"")
            .expect("should include fallback Google search");
        assert!(fallback.score < 20.0, "fallback must remain low priority");

        // Single character query should not emit fallback Google search
        let single = SearchQuery {
            raw: "a".to_string(),
            text: "a".to_string(),
            prefix: None,
            scope: SearchScope::Root,
            limit: 20,
        };
        assert!(provider
            .search(&single, &ctx)
            .iter()
            .all(|i| !i.id.starts_with("web:fallback:")));
    }
}
