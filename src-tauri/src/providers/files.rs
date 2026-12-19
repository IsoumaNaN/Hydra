use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, AtomicI64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Instant, UNIX_EPOCH};

use chrono::Utc;
use ignore::{WalkBuilder, WalkState};
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};
use tauri::{Emitter, Manager};
use tracing::{debug, info, warn};

use crate::core::config::HydraPaths;
use crate::core::icons::IconCache;
use crate::core::provider::{
    fold_vietnamese_char, ExecutionContext, FuzzyMatcher, SearchContext, SearchProvider,
    SearchQuery,
};
use crate::core::types::{
    ActionDescriptor, ActionOutcome, AppSettings, ExecuteActionRequest, FilePreview, IconSource,
    SearchResultItem, SearchScope,
};

const MAX_INDEXED_ENTRIES: usize = 250_000;
const MAX_WALK_DEPTH: usize = 12;
const SNAPSHOT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub parent_display: String,
    pub ext: Option<String>,
    pub is_dir: bool,
    pub size: u64,
    pub modified_ts: i64,
    #[serde(skip)]
    name_folded: String,
    #[serde(skip)]
    path_folded: String,
}

impl FileEntry {
    pub fn new(
        name: String,
        path: String,
        parent_display: String,
        ext: Option<String>,
        is_dir: bool,
        size: u64,
        modified_ts: i64,
    ) -> Self {
        let name_folded = fold_lower(&name);
        let path_folded = fold_lower(&path);
        Self {
            name,
            path,
            parent_display,
            ext,
            is_dir,
            size,
            modified_ts,
            name_folded,
            path_folded,
        }
    }

    fn hydrate_folded(&mut self) {
        self.name_folded = fold_lower(&self.name);
        self.path_folded = fold_lower(&self.path);
    }

    pub fn from_path(path: &Path) -> Option<Self> {
        let meta = fs::metadata(path).ok()?;
        let name = path.file_name()?.to_string_lossy().to_string();
        if name.is_empty() {
            return None;
        }
        let is_dir = meta.is_dir();
        let size = if is_dir { 0 } else { meta.len() };
        let modified_ts = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let ext = if is_dir {
            None
        } else {
            path.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
        };
        let parent_display = path
            .parent()
            .map(compact_parent_display)
            .unwrap_or_default();
        let path_str = path.to_string_lossy().to_string();
        Some(Self::new(
            name,
            path_str,
            parent_display,
            ext,
            is_dir,
            size,
            modified_ts,
        ))
    }
}

#[derive(Debug, Default)]
pub struct FileIndex {
    entries: Vec<FileEntry>,
    path_to_idx: HashMap<String, usize>,
}

impl FileIndex {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn rebuild(&mut self, entries: Vec<FileEntry>) {
        let mut map = HashMap::with_capacity(entries.len());
        for (i, entry) in entries.iter().enumerate() {
            map.insert(entry.path.to_lowercase(), i);
        }
        self.entries = entries;
        self.path_to_idx = map;
    }

    pub fn upsert(&mut self, entry: FileEntry) {
        let key = entry.path.to_lowercase();
        if let Some(&idx) = self.path_to_idx.get(&key) {
            self.entries[idx] = entry;
        } else {
            if self.entries.len() >= MAX_INDEXED_ENTRIES {
                return;
            }
            let idx = self.entries.len();
            self.entries.push(entry);
            self.path_to_idx.insert(key, idx);
        }
    }

    pub fn remove_path(&mut self, raw_path: &str) {
        let key = raw_path.to_lowercase();
        let mut to_remove = Vec::new();
        if let Some(&idx) = self.path_to_idx.get(&key) {
            let is_dir = self.entries[idx].is_dir;
            to_remove.push(key.clone());
            if is_dir {
                let prefix_win = format!("{key}\\");
                let prefix_unix = format!("{key}/");
                for k in self.path_to_idx.keys() {
                    if k.starts_with(&prefix_win) || k.starts_with(&prefix_unix) {
                        to_remove.push(k.clone());
                    }
                }
            }
        }
        for k in to_remove {
            if let Some(idx) = self.path_to_idx.remove(&k) {
                let last_idx = self.entries.len() - 1;
                self.entries.swap_remove(idx);
                if idx < last_idx {
                    let moved_key = self.entries[idx].path.to_lowercase();
                    self.path_to_idx.insert(moved_key, idx);
                }
            }
        }
    }
}

#[derive(Serialize, Deserialize)]
struct FileSnapshot {
    version: u32,
    saved_at: i64,
    entries: Vec<FileEntry>,
}

#[derive(Debug, Clone)]
struct IgnoreMatcher {
    segment_exact: Vec<String>,
    segment_globs: Vec<String>,
    path_patterns: Vec<String>,
}

impl IgnoreMatcher {
    fn new(patterns: &[String]) -> Self {
        let mut segment_exact = Vec::new();
        let mut segment_globs = Vec::new();
        let mut path_patterns = Vec::new();
        for pat in patterns {
            let norm = pat.trim().replace('/', "\\").to_lowercase();
            if norm.is_empty() {
                continue;
            }
            if norm.contains('\\') {
                path_patterns.push(norm);
            } else if norm.contains('*') || norm.contains('?') {
                segment_globs.push(norm);
            } else {
                segment_exact.push(norm);
            }
        }
        Self {
            segment_exact,
            segment_globs,
            path_patterns,
        }
    }

    fn matches_segment(&self, lower: &str) -> bool {
        self.segment_exact.iter().any(|p| p == lower)
            || self.segment_globs.iter().any(|p| glob_match(p, lower))
    }

    fn is_ignored_path(&self, path: &Path) -> bool {
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            let lower = name.to_lowercase();
            if self.matches_segment(&lower) {
                return true;
            }
        }
        for comp in path.components() {
            if let std::path::Component::Normal(os) = comp {
                let lower = os.to_string_lossy().to_lowercase();
                if self.matches_segment(&lower) {
                    return true;
                }
            }
        }
        if !self.path_patterns.is_empty() {
            let full = path.to_string_lossy().replace('/', "\\").to_lowercase();
            if self.path_patterns.iter().any(|p| {
                if p.contains('*') || p.contains('?') {
                    glob_match(&format!("*{p}*"), &full)
                } else {
                    full.contains(p)
                }
            }) {
                return true;
            }
        }
        false
    }
}

/// Iterative linear-time wildcard glob matcher supporting `*` and `?`.
fn glob_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_pi: Option<usize> = None;
    let mut star_ti: usize = 0;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_pi = Some(pi);
            pi += 1;
            star_ti = ti;
        } else if let Some(sp) = star_pi {
            pi = sp + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

pub struct FileProvider {
    paths: HydraPaths,
    settings: RwLock<AppSettings>,
    index: Arc<RwLock<FileIndex>>,
    watcher: Mutex<Option<RecommendedWatcher>>,
    file_count: AtomicUsize,
    is_indexing: AtomicBool,
    last_indexed_at: AtomicI64,
}

impl FileProvider {
    pub fn new(paths: HydraPaths, settings: AppSettings) -> Self {
        Self {
            paths,
            settings: RwLock::new(settings),
            index: Arc::new(RwLock::new(FileIndex::default())),
            watcher: Mutex::new(None),
            file_count: AtomicUsize::new(0),
            is_indexing: AtomicBool::new(false),
            last_indexed_at: AtomicI64::new(0),
        }
    }

    pub fn start_background_tasks(self: &Arc<Self>, app_handle: Option<tauri::AppHandle>) {
        // 1. Hydrate from snapshot on startup for near-instant search
        let this = Arc::clone(self);
        let handle_for_boot = app_handle.clone();
        std::thread::Builder::new()
            .name("hydra-file-boot".to_string())
            .spawn(move || {
                if this.load_snapshot() {
                    emit_index_updated(&handle_for_boot);
                }
                this.restart_watcher();
                this.trigger_reindex(handle_for_boot);
            })
            .ok();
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
            .name("hydra-file-indexer".to_string())
            .spawn(move || {
                let start = Instant::now();
                let (folders, ignores) = {
                    let cfg = this.settings.read();
                    (cfg.indexed_folders.clone(), cfg.ignore_patterns.clone())
                };

                let entries = walk_folders(&folders, &ignores, MAX_WALK_DEPTH, MAX_INDEXED_ENTRIES);
                let count = entries.len();
                let now = Utc::now().timestamp();

                {
                    let mut idx = this.index.write();
                    idx.rebuild(entries);
                }
                this.file_count.store(count, Ordering::Relaxed);
                this.last_indexed_at.store(now, Ordering::Relaxed);
                this.is_indexing.store(false, Ordering::SeqCst);

                info!(
                    "Indexed {} files/folders across {} roots in {}ms",
                    count,
                    folders.len(),
                    start.elapsed().as_millis()
                );

                this.save_snapshot(now);
                emit_index_updated(&app_handle);
            })
            .ok();
    }

    pub fn update_config(
        self: &Arc<Self>,
        folders: Vec<String>,
        ignore_patterns: Vec<String>,
        app_handle: Option<tauri::AppHandle>,
    ) {
        {
            let mut cfg = self.settings.write();
            cfg.indexed_folders = folders;
            cfg.ignore_patterns = ignore_patterns;
        }
        self.restart_watcher();
        self.trigger_reindex(app_handle);
    }

    pub fn file_count(&self) -> usize {
        self.file_count.load(Ordering::Relaxed)
    }

    pub fn is_indexing(&self) -> bool {
        self.is_indexing.load(Ordering::Relaxed)
    }

    pub fn last_indexed_at(&self) -> Option<i64> {
        let ts = self.last_indexed_at.load(Ordering::Relaxed);
        if ts > 0 { Some(ts) } else { None }
    }

    fn load_snapshot(&self) -> bool {
        let start = Instant::now();
        let snap_path = &self.paths.file_index_snapshot_path;
        let Ok(bytes) = fs::read(snap_path) else {
            return false;
        };
        let Ok(mut snap) = serde_json::from_slice::<FileSnapshot>(&bytes) else {
            return false;
        };
        if snap.version != SNAPSHOT_VERSION {
            return false;
        }
        for entry in &mut snap.entries {
            entry.hydrate_folded();
        }
        let count = snap.entries.len();
        self.index.write().rebuild(snap.entries);
        self.file_count.store(count, Ordering::Relaxed);
        self.last_indexed_at.store(snap.saved_at, Ordering::Relaxed);
        info!(
            "Hydrated {} file index entries from snapshot in {}ms",
            count,
            start.elapsed().as_millis()
        );
        true
    }

    fn save_snapshot(&self, saved_at: i64) {
        let snap_path = &self.paths.file_index_snapshot_path;
        let entries = self.index.read().entries.clone();
        let snap = FileSnapshot {
            version: SNAPSHOT_VERSION,
            saved_at,
            entries,
        };
        let Ok(bytes) = serde_json::to_vec(&snap) else {
            return;
        };
        let tmp = snap_path.with_extension("json.tmp");
        if fs::write(&tmp, bytes).is_ok() && fs::rename(&tmp, snap_path).is_err() {
            let _ = fs::copy(&tmp, snap_path);
            let _ = fs::remove_file(&tmp);
        }
    }

    fn restart_watcher(self: &Arc<Self>) {
        let (folders, ignores) = {
            let cfg = self.settings.read();
            (cfg.indexed_folders.clone(), cfg.ignore_patterns.clone())
        };
        let ignore_matcher = Arc::new(IgnoreMatcher::new(&ignores));
        let index_ref = Arc::clone(&self.index);
        let this = Arc::clone(self);

        let watcher_res = notify::recommended_watcher(move |res: notify::Result<Event>| {
            let Ok(event) = res else {
                return;
            };
            match event.kind {
                EventKind::Create(_) | EventKind::Modify(_) => {
                    let mut guard = index_ref.write();
                    for path in &event.paths {
                        if ignore_matcher.is_ignored_path(path) {
                            continue;
                        }
                        if path.exists() {
                            if let Some(entry) = FileEntry::from_path(path) {
                                guard.upsert(entry);
                            }
                        } else {
                            guard.remove_path(&path.to_string_lossy());
                        }
                    }
                    this.file_count.store(guard.len(), Ordering::Relaxed);
                }
                EventKind::Remove(_) => {
                    let mut guard = index_ref.write();
                    for path in &event.paths {
                        guard.remove_path(&path.to_string_lossy());
                    }
                    this.file_count.store(guard.len(), Ordering::Relaxed);
                }
                _ => {}
            }
        });

        match watcher_res {
            Ok(mut watcher) => {
                for folder in &folders {
                    let p = Path::new(folder);
                    if p.is_dir() {
                        if let Err(e) = watcher.watch(p, RecursiveMode::Recursive) {
                            warn!("Could not watch folder '{}': {e}", folder);
                        } else {
                            debug!("Watching indexed folder: {}", folder);
                        }
                    }
                }
                *self.watcher.lock() = Some(watcher);
            }
            Err(e) => {
                warn!("Failed to initialize file watcher: {e}");
            }
        }
    }

    pub fn get_file_preview(&self, raw_path: &str) -> Result<FilePreview, String> {
        let path = Path::new(raw_path);
        let meta = fs::metadata(path).map_err(|e| format!("Cannot read metadata: {e}"))?;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| raw_path.to_string());
        let is_dir = meta.is_dir();
        let size_bytes = if is_dir { 0 } else { meta.len() };
        let modified_at = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let extension = if is_dir {
            None
        } else {
            path.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_lowercase())
        };

        if is_dir {
            let child_count = fs::read_dir(path)
                .map(|rd| rd.take(1000).count())
                .unwrap_or(0);
            return Ok(FilePreview {
                path: raw_path.to_string(),
                name,
                is_dir: true,
                size_bytes: 0,
                modified_at,
                extension: None,
                preview_kind: "directory".to_string(),
                text_snippet: None,
                image_url: None,
                child_count: Some(child_count),
            });
        }

        let is_image = matches!(
            extension.as_deref(),
            Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "ico" | "svg")
        );
        if is_image {
            return Ok(FilePreview {
                path: raw_path.to_string(),
                name,
                is_dir: false,
                size_bytes,
                modified_at,
                extension,
                preview_kind: "image".to_string(),
                text_snippet: None,
                image_url: Some(IconCache::file_url(path)),
                child_count: None,
            });
        }

        // Read up to 8KB safely, handling multi-byte UTF-8 boundary truncation cleanly
        let mut snippet = None;
        let mut preview_kind = "binary".to_string();
        if let Ok(mut file) = fs::File::open(path) {
            let mut buf = vec![0u8; 8192];
            if let Ok(n) = file.read(&mut buf) {
                buf.truncate(n);
                if !buf.contains(&0) {
                    let valid_utf8 = match std::str::from_utf8(&buf) {
                        Ok(s) => Some(s.to_string()),
                        Err(err) if err.error_len().is_none() => {
                            // Incomplete multi-byte char at buffer cut boundary
                            std::str::from_utf8(&buf[..err.valid_up_to()])
                                .ok()
                                .map(ToString::to_string)
                        }
                        Err(_) => None,
                    };
                    if let Some(text) = valid_utf8 {
                        preview_kind = "text".to_string();
                        snippet = Some(text);
                    }
                }
            }
        }

        Ok(FilePreview {
            path: raw_path.to_string(),
            name,
            is_dir: false,
            size_bytes,
            modified_at,
            extension,
            preview_kind,
            text_snippet: snippet,
            image_url: None,
            child_count: None,
        })
    }

    fn search_entries(&self, query: &SearchQuery) -> Vec<SearchResultItem> {
        let is_root = query.scope == SearchScope::Root;
        let is_prefixed = query.prefix.as_deref() == Some("f");
        let text = query.text.trim();

        // On plain Root Search, require >= 2 chars before showing files so 1-letter typing stays crisp
        if is_root && !is_prefixed && text.chars().count() < 2 {
            return Vec::new();
        }

        let max_results = if is_root && !is_prefixed {
            6
        } else {
            query.limit.clamp(1, 150)
        };

        let index = self.index.read();
        if index.entries.is_empty() {
            return Vec::new();
        }

        let now = Utc::now().timestamp();

        // Empty query in Files view (or `f ` prefix): return most recently modified entries
        if text.is_empty() {
            let mut recent: Vec<&FileEntry> = index.entries.iter().collect();
            recent.sort_by_key(|a| std::cmp::Reverse(a.modified_ts));
            return recent
                .into_iter()
                .take(max_results)
                .enumerate()
                .map(|(i, e)| build_file_result_item(e, 100.0 - i as f64 * 0.1, Vec::new()))
                .collect();
        }

        let folded_query = fold_lower(text);
        let tokens: Vec<&[u8]> = folded_query
            .split_whitespace()
            .filter(|t| !t.is_empty())
            .map(|t| t.as_bytes())
            .collect();
        if tokens.is_empty() {
            return Vec::new();
        }
        let is_path_query = text.contains('\\') || text.contains('/');

        // Fast pre-filter pass over all indexed entries (tiered to cap nucleo scoring work)
        const MAX_CANDIDATES: usize = 450;
        let mut tier_exact: Vec<(usize, bool)> = Vec::new();
        let mut tier_prefix: Vec<(usize, bool)> = Vec::new();
        let mut tier_substr: Vec<(usize, bool)> = Vec::new();
        let mut tier_subseq: Vec<(usize, bool)> = Vec::new();

        for (i, entry) in index.entries.iter().enumerate() {
            if !is_path_query {
                let name_bytes = entry.name_folded.as_bytes();
                if tokens
                    .iter()
                    .all(|tok| is_subsequence_bytes(tok, name_bytes))
                {
                    if entry.name_folded == folded_query {
                        tier_exact.push((i, true));
                    } else if entry.name_folded.starts_with(&folded_query) {
                        if tier_prefix.len() < MAX_CANDIDATES {
                            tier_prefix.push((i, true));
                        }
                    } else if entry.name_folded.contains(&folded_query) {
                        if tier_substr.len() < MAX_CANDIDATES {
                            tier_substr.push((i, true));
                        }
                    } else if tier_exact.len() + tier_prefix.len() + tier_substr.len()
                        < MAX_CANDIDATES
                        && tier_subseq.len() < MAX_CANDIDATES
                    {
                        tier_subseq.push((i, true));
                    }
                    continue;
                }
            }

            // Path fallback when path query or not enough name matches yet
            if is_path_query
                || (tier_exact.len() + tier_prefix.len() + tier_substr.len() < max_results)
            {
                let path_bytes = entry.path_folded.as_bytes();
                if tier_subseq.len() < MAX_CANDIDATES
                    && tokens
                        .iter()
                        .all(|tok| is_subsequence_bytes(tok, path_bytes))
                {
                    tier_subseq.push((i, false));
                }
            }
        }

        let mut candidates: Vec<(usize, bool)> = Vec::with_capacity(MAX_CANDIDATES);
        for bucket in [tier_exact, tier_prefix, tier_substr, tier_subseq] {
            for cand in bucket {
                if candidates.len() >= MAX_CANDIDATES {
                    break;
                }
                candidates.push(cand);
            }
        }

        let mut name_matcher = FuzzyMatcher::new(false);
        let mut path_matcher = FuzzyMatcher::new(true);
        let pattern = FuzzyMatcher::compile_pattern(text);

        let mut scored: Vec<(f64, usize, Vec<u32>)> = Vec::with_capacity(candidates.len());

        for (idx, matched_name) in candidates {
            let entry = &index.entries[idx];
            let recency_days = ((now - entry.modified_ts).max(0) as f64) / 86_400.0;
            let recency_boost = 40.0 * (-recency_days / 7.0).exp();

            if matched_name {
                if let Some((fscore, indices)) =
                    name_matcher.match_with_indices(&pattern, &entry.name)
                {
                    let mut total = fscore as f64 + 80.0 + recency_boost;
                    if entry.name_folded == folded_query {
                        total += 320.0;
                    } else if entry.name_folded.starts_with(&folded_query) {
                        total += 140.0;
                    }
                    if let Some(pscore) = path_matcher.score_only(&pattern, &entry.path) {
                        total += (pscore as f64) * 0.12;
                    }
                    scored.push((total, idx, indices));
                }
            } else if let Some(pscore) = path_matcher.score_only(&pattern, &entry.path) {
                let total = (pscore as f64) * 0.65 + recency_boost;
                scored.push((total, idx, Vec::new()));
            }
        }

        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| index.entries[a.1].name.cmp(&index.entries[b.1].name))
        });

        scored
            .into_iter()
            .take(max_results)
            .map(|(score, idx, indices)| {
                build_file_result_item(&index.entries[idx], score, indices)
            })
            .collect()
    }
}

impl SearchProvider for FileProvider {
    fn id(&self) -> &'static str {
        "files"
    }

    fn name(&self) -> &'static str {
        "Files"
    }

    fn prefixes(&self) -> &'static [&'static str] {
        &["f"]
    }

    fn search(&self, query: &SearchQuery, _ctx: &SearchContext) -> Vec<SearchResultItem> {
        if !matches!(query.scope, SearchScope::Root | SearchScope::Files) {
            return Vec::new();
        }
        self.search_entries(query)
    }

    fn execute(
        &self,
        action: &ExecuteActionRequest,
        ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        if action.action_id == "toggle_pin" {
            let pinned = ctx
                .db
                .toggle_pinned(&action.item_id, "files")
                .map_err(|e| e.to_string())?;
            return Ok(ActionOutcome::refresh(Some(if pinned {
                "Pinned file".to_string()
            } else {
                "Unpinned file".to_string()
            })));
        }

        let path_str = action
            .payload
            .as_ref()
            .and_then(|v| v.get("path"))
            .and_then(|v| v.as_str())
            .map(ToString::to_string)
            .or_else(|| action.item_id.strip_prefix("file:").map(ToString::to_string))
            .ok_or_else(|| "Missing file path in action request".to_string())?;

        let path = Path::new(&path_str);

        match action.action_id.as_str() {
            "open" => {
                win::shell_execute(&path_str, "open")?;
                Ok(ActionOutcome::hide())
            }
            "open_folder" => {
                open_containing_folder(path)?;
                Ok(ActionOutcome::hide())
            }
            "copy_path" => {
                crate::providers::clipboard::write_clipboard_text(&path_str)?;
                Ok(ActionOutcome::toast("Copied path to clipboard"))
            }
            "open_terminal" => {
                let dir = if path.is_dir() {
                    path
                } else {
                    path.parent().unwrap_or(path)
                };
                open_in_terminal(dir)?;
                Ok(ActionOutcome::hide())
            }
            other => Err(format!("Unsupported FileProvider action: {other}")),
        }
    }
}

pub fn walk_folders(
    folders: &[String],
    ignore_patterns: &[String],
    max_depth: usize,
    max_entries: usize,
) -> Vec<FileEntry> {
    let ignore_matcher = Arc::new(IgnoreMatcher::new(ignore_patterns));
    let collected: Arc<Mutex<Vec<FileEntry>>> = Arc::new(Mutex::new(Vec::with_capacity(4096)));
    let counter = Arc::new(AtomicUsize::new(0));
    let threads = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 4))
        .unwrap_or(2);

    for folder in folders {
        let root = PathBuf::from(folder);
        if !root.is_dir() {
            continue;
        }
        if counter.load(Ordering::Relaxed) >= max_entries {
            break;
        }

        let filter_matcher = Arc::clone(&ignore_matcher);
        let root_clone = root.clone();

        let mut builder = WalkBuilder::new(&root);
        builder
            .standard_filters(false)
            .max_depth(Some(max_depth))
            .threads(threads)
            .filter_entry(move |entry| {
                if entry.depth() == 0 {
                    return true;
                }
                !filter_matcher.is_ignored_path(entry.path())
            });

        let collected_ref = Arc::clone(&collected);
        let counter_ref = Arc::clone(&counter);

        struct BatchFlusher {
            collected: Arc<Mutex<Vec<FileEntry>>>,
            batch: Vec<FileEntry>,
        }
        impl BatchFlusher {
            fn push(&mut self, entry: FileEntry) {
                self.batch.push(entry);
                if self.batch.len() >= 256 {
                    self.flush();
                }
            }
            fn flush(&mut self) {
                if !self.batch.is_empty() {
                    self.collected.lock().append(&mut self.batch);
                }
            }
        }
        impl Drop for BatchFlusher {
            fn drop(&mut self) {
                self.flush();
            }
        }

        builder.build_parallel().run(|| {
            let counter_local = Arc::clone(&counter_ref);
            let root_local = root_clone.clone();
            let mut flusher = BatchFlusher {
                collected: Arc::clone(&collected_ref),
                batch: Vec::with_capacity(256),
            };

            Box::new(move |entry_res| {
                if counter_local.load(Ordering::Relaxed) >= max_entries {
                    flusher.flush();
                    return WalkState::Quit;
                }
                let Ok(dent) = entry_res else {
                    return WalkState::Continue;
                };
                if dent.depth() == 0 || dent.path() == root_local {
                    return WalkState::Continue;
                }

                let path = dent.path();
                if let Some(fe) = FileEntry::from_path(path) {
                    let prev = counter_local.fetch_add(1, Ordering::Relaxed);
                    if prev >= max_entries {
                        flusher.flush();
                        return WalkState::Quit;
                    }
                    flusher.push(fe);
                }
                WalkState::Continue
            })
        });
    }

    match Arc::try_unwrap(collected) {
        Ok(m) => m.into_inner(),
        Err(arc) => arc.lock().clone(),
    }
}

fn emit_index_updated(app_handle: &Option<tauri::AppHandle>) {
    if let Some(app) = app_handle {
        if let Some(state) = app.try_state::<crate::commands::AppState>() {
            let _ = app.emit("hydra:index-updated", state.index_stats());
        }
    }
}

#[inline]
fn fold_lower(s: &str) -> String {
    s.chars()
        .map(fold_vietnamese_char)
        .flat_map(char::to_lowercase)
        .collect()
}

#[inline]
fn is_subsequence_bytes(needle: &[u8], haystack: &[u8]) -> bool {
    if needle.is_empty() {
        return true;
    }
    if needle.len() > haystack.len() {
        return false;
    }
    let mut ni = 0;
    let first = needle[0];
    for &b in haystack {
        if b == needle[ni] {
            ni += 1;
            if ni == needle.len() {
                return true;
            }
        } else if ni == 0 && b == first {
            ni = 1;
        }
    }
    false
}

fn compact_parent_display(parent: &Path) -> String {
    let raw = parent.to_string_lossy();
    if let Some(home) = dirs::home_dir() {
        let home_str = home.to_string_lossy();
        if let Some(rest) = raw.strip_prefix(home_str.as_ref()) {
            if rest.is_empty() {
                return "~".to_string();
            }
            return format!("~{rest}");
        }
    }
    raw.to_string()
}

fn icon_for_entry(entry: &FileEntry) -> IconSource {
    if entry.is_dir {
        return IconSource::Lucide("folder".to_string());
    }
    let name = match entry.ext.as_deref() {
        Some(
            "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "c" | "cpp" | "cc" | "h" | "hpp"
            | "cs" | "java" | "kt" | "swift" | "rb" | "php" | "json" | "toml" | "yaml" | "yml"
            | "xml" | "html" | "css" | "scss" | "sql" | "sh" | "ps1" | "bat" | "cmd",
        ) => "file-code",
        Some("png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico") => "image",
        Some("md" | "txt" | "pdf" | "doc" | "docx" | "rtf" | "csv" | "xls" | "xlsx" | "ppt" | "pptx") => {
            "file-text"
        }
        Some("zip" | "7z" | "rar" | "tar" | "gz" | "xz") => "file-archive",
        Some("mp3" | "wav" | "flac" | "ogg" | "m4a") => "music",
        Some("mp4" | "mkv" | "avi" | "mov" | "webm") => "video",
        _ => "file",
    };
    IconSource::Lucide(name.to_string())
}

fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn build_file_result_item(
    entry: &FileEntry,
    score: f64,
    match_indices: Vec<u32>,
) -> SearchResultItem {
    let payload = serde_json::json!({
        "path": entry.path,
        "isDir": entry.is_dir,
    });

    let actions = vec![
        ActionDescriptor::new("open", if entry.is_dir { "Open Folder" } else { "Open File" })
            .shortcut("Enter")
            .icon("external-link")
            .payload(payload.clone()),
        ActionDescriptor::new("open_folder", "Open Containing Folder")
            .shortcut("Ctrl+O")
            .icon("folder-open")
            .payload(payload.clone()),
        ActionDescriptor::new("copy_path", "Copy Full Path")
            .shortcut("Ctrl+Shift+C")
            .icon("copy")
            .payload(payload.clone()),
        ActionDescriptor::new("open_terminal", "Open in Terminal")
            .shortcut("Ctrl+T")
            .icon("terminal")
            .payload(payload),
        ActionDescriptor::new("toggle_pin", "Toggle Pin")
            .shortcut("Ctrl+P")
            .icon("pin"),
    ];

    let accessory_tag = if entry.is_dir {
        Some("Folder".to_string())
    } else {
        entry.ext.as_ref().map(|e| e.to_ascii_uppercase())
    };
    let accessory_text = if entry.is_dir {
        None
    } else {
        Some(format_size(entry.size))
    };

    SearchResultItem {
        id: format!("file:{}", entry.path),
        provider_id: "files".to_string(),
        title: entry.name.clone(),
        subtitle: Some(entry.parent_display.clone()),
        category: "Files".to_string(),
        score,
        match_indices,
        icon: icon_for_entry(entry),
        accessory_text,
        accessory_tag,
        pinned: false,
        actions,
    }
}

fn open_containing_folder(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let path_str = path.to_string_lossy();
        if path.is_dir() {
            Command::new("explorer.exe")
                .raw_arg(format!("\"{path_str}\""))
                .spawn()
                .map_err(|e| format!("Failed to launch Explorer: {e}"))?;
        } else {
            Command::new("explorer.exe")
                .raw_arg(format!("/select,\"{path_str}\""))
                .spawn()
                .map_err(|e| format!("Failed to launch Explorer: {e}"))?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Explorer is only supported on Windows".to_string())
    }
}

fn open_in_terminal(dir: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        let dir_str = dir.to_string_lossy().to_string();
        if Command::new("wt.exe").args(["-d", &dir_str]).spawn().is_ok() {
            return Ok(());
        }
        Command::new("cmd.exe")
            .args(["/C", "start", "", "/D", &dir_str, "cmd.exe"])
            .spawn()
            .map_err(|e| format!("Failed to open terminal: {e}"))?;
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = dir;
        Err("Terminal launch is only supported on Windows".to_string())
    }
}

#[cfg(windows)]
mod win {
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::HWND;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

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
    fn walker_respects_ignore_patterns() {
        let dir = tempdir().unwrap();
        let root = dir.path();

        fs::create_dir_all(root.join("node_modules/lodash")).unwrap();
        fs::write(root.join("node_modules/lodash/index.js"), b"module.exports = {}").unwrap();

        fs::create_dir_all(root.join(".git/objects")).unwrap();
        fs::write(root.join(".git/HEAD"), b"ref: refs/heads/main").unwrap();

        fs::create_dir_all(root.join("docs")).unwrap();
        fs::write(root.join("docs/quarterly_report.md"), b"# Report").unwrap();
        fs::write(root.join("docs/scratch.tmp"), b"temp").unwrap();
        fs::write(root.join("docs/debug_01.log"), b"log").unwrap();
        fs::write(root.join("main.rs"), b"fn main() {}").unwrap();

        let entries = walk_folders(
            &[root.to_string_lossy().to_string()],
            &[
                "node_modules".to_string(),
                ".git".to_string(),
                "*.tmp".to_string(),
                "debug_*.log".to_string(),
            ],
            MAX_WALK_DEPTH,
            10_000,
        );

        let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
        assert!(names.contains(&"quarterly_report.md"));
        assert!(names.contains(&"main.rs"));
        assert!(names.contains(&"docs"));
        assert!(!names.contains(&"index.js"), "node_modules must be ignored");
        assert!(!names.contains(&"HEAD"), ".git must be ignored");
        assert!(!names.contains(&"node_modules"));
        assert!(!names.contains(&"scratch.tmp"), "*.tmp glob must be ignored");
        assert!(
            !names.contains(&"debug_01.log"),
            "debug_*.log glob must be ignored"
        );
    }

    #[test]
    fn glob_match_handles_wildcards_and_question_marks() {
        assert!(glob_match("*.tmp", "cache.tmp"));
        assert!(glob_match("*.tmp", ".tmp"));
        assert!(!glob_match("*.tmp", "cache.tmp.bak"));
        assert!(glob_match("file_?.txt", "file_a.txt"));
        assert!(!glob_match("file_?.txt", "file_ab.txt"));
        assert!(glob_match("*cache*", "my_cache_dir"));
        assert!(glob_match("exact", "exact"));
        assert!(!glob_match("exact", "exact2"));
    }

    #[test]
    fn incremental_index_updates_and_vietnamese_search() {
        let dir = tempdir().unwrap();
        let paths = HydraPaths::from_root(dir.path().to_path_buf());
        let provider = FileProvider::new(paths, AppSettings::default());

        {
            let mut idx = provider.index.write();
            idx.upsert(FileEntry::new(
                "Báo cáo tài chính.pdf".to_string(),
                "C:\\Docs\\Báo cáo tài chính.pdf".to_string(),
                "C:\\Docs".to_string(),
                Some("pdf".to_string()),
                false,
                2048,
                Utc::now().timestamp(),
            ));
            idx.upsert(FileEntry::new(
                "project".to_string(),
                "C:\\Work\\project".to_string(),
                "C:\\Work".to_string(),
                None,
                true,
                0,
                Utc::now().timestamp(),
            ));
            idx.upsert(FileEntry::new(
                "notes.txt".to_string(),
                "C:\\Work\\project\\notes.txt".to_string(),
                "C:\\Work\\project".to_string(),
                Some("txt".to_string()),
                false,
                512,
                Utc::now().timestamp(),
            ));
        }

        let ctx = SearchContext {
            db: Arc::new(Database::open_in_memory().unwrap()),
            settings: AppSettings::default(),
            icons: Arc::new(IconCache::new(
                dir.path().join("icons"),
                dir.path().join("clipboard"),
            )),
        };

        let q = SearchQuery {
            raw: "bao cao".to_string(),
            text: "bao cao".to_string(),
            prefix: None,
            scope: SearchScope::Files,
            limit: 20,
        };
        let results = provider.search(&q, &ctx);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "Báo cáo tài chính.pdf");
        assert!(!results[0].match_indices.is_empty());

        // Removing parent folder removes both folder and child entry
        provider.index.write().remove_path("C:\\Work\\project");
        assert_eq!(provider.index.read().len(), 1);
    }

    #[test]
    fn search_latency_under_25ms_on_50k_synthetic_entries() {
        let dir = tempdir().unwrap();
        let paths = HydraPaths::from_root(dir.path().to_path_buf());
        let provider = FileProvider::new(paths, AppSettings::default());

        let now = Utc::now().timestamp();
        let mut entries = Vec::with_capacity(50_000);
        for i in 0..49_999 {
            let name = format!("asset_module_{i:05}.ts");
            let path = format!("C:\\Users\\Dev\\Projects\\app_{}\\src\\{name}", i % 100);
            entries.push(FileEntry::new(
                name,
                path,
                format!("~\\Projects\\app_{}\\src", i % 100),
                Some("ts".to_string()),
                false,
                4096,
                now - (i as i64 % 500_000),
            ));
        }
        entries.push(FileEntry::new(
            "Hydra_Release_Plan_2026.md".to_string(),
            "C:\\Users\\Dev\\Documents\\Hydra_Release_Plan_2026.md".to_string(),
            "~\\Documents".to_string(),
            Some("md".to_string()),
            false,
            12_345,
            now,
        ));
        provider.index.write().rebuild(entries);

        let ctx = SearchContext {
            db: Arc::new(Database::open_in_memory().unwrap()),
            settings: AppSettings::default(),
            icons: Arc::new(IconCache::new(
                dir.path().join("icons"),
                dir.path().join("clipboard"),
            )),
        };

        let query = SearchQuery {
            raw: "hydra plan".to_string(),
            text: "hydra plan".to_string(),
            prefix: None,
            scope: SearchScope::Files,
            limit: 50,
        };

        let start = Instant::now();
        let results = provider.search(&query, &ctx);
        let elapsed = start.elapsed();

        assert!(!results.is_empty());
        assert_eq!(results[0].title, "Hydra_Release_Plan_2026.md");
        assert!(
            elapsed.as_millis() < 25,
            "50k entry search took {}ms (expected <25ms)",
            elapsed.as_millis()
        );
    }

    #[test]
    fn get_file_preview_handles_utf8_text_and_directory() {
        let dir = tempdir().unwrap();
        let paths = HydraPaths::from_root(dir.path().to_path_buf());
        let provider = FileProvider::new(paths, AppSettings::default());

        // Create >8KB multi-byte UTF-8 text file to verify safe boundary slicing
        let text_path = dir.path().join("notes_vi.txt");
        let big_vi = "Xin chào Hydra launcher — Tiếng Việt! ".repeat(400);
        fs::write(&text_path, big_vi.as_bytes()).unwrap();

        let preview = provider
            .get_file_preview(&text_path.to_string_lossy())
            .unwrap();
        assert_eq!(preview.preview_kind, "text");
        assert!(!preview.is_dir);
        assert!(preview.text_snippet.as_deref().unwrap().starts_with("Xin chào Hydra"));
        assert!(preview.size_bytes > 8192);

        // Directory preview
        let sub = dir.path().join("folder_a");
        fs::create_dir(&sub).unwrap();
        fs::write(sub.join("a.txt"), b"1").unwrap();
        fs::write(sub.join("b.txt"), b"2").unwrap();

        let dir_preview = provider.get_file_preview(&sub.to_string_lossy()).unwrap();
        assert_eq!(dir_preview.preview_kind, "directory");
        assert!(dir_preview.is_dir);
        assert_eq!(dir_preview.child_count, Some(2));
    }

    #[test]
    fn snapshot_save_and_reload_hydrates_index() {
        let dir = tempdir().unwrap();
        let paths = HydraPaths::from_root(dir.path().to_path_buf());
        paths.ensure_dirs().unwrap();

        let p1 = FileProvider::new(paths.clone(), AppSettings::default());
        p1.index.write().upsert(FileEntry::new(
            "design.fig".to_string(),
            "C:\\Work\\design.fig".to_string(),
            "C:\\Work".to_string(),
            Some("fig".to_string()),
            false,
            1024,
            1_700_000_000,
        ));
        p1.save_snapshot(1_700_000_123);

        let p2 = FileProvider::new(paths, AppSettings::default());
        assert!(p2.load_snapshot());
        assert_eq!(p2.file_count(), 1);
        assert_eq!(p2.last_indexed_at(), Some(1_700_000_123));

        let ctx = SearchContext {
            db: Arc::new(Database::open_in_memory().unwrap()),
            settings: AppSettings::default(),
            icons: Arc::new(IconCache::new(
                dir.path().join("icons"),
                dir.path().join("clipboard"),
            )),
        };
        let res = p2.search(
            &SearchQuery {
                raw: "design".to_string(),
                text: "design".to_string(),
                prefix: None,
                scope: SearchScope::Files,
                limit: 10,
            },
            &ctx,
        );
        assert_eq!(res.len(), 1);
        assert_eq!(res[0].title, "design.fig");
    }
}
