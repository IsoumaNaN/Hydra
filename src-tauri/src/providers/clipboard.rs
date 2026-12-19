use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use chrono::Utc;
use parking_lot::RwLock;
use sha2::{Digest, Sha256};
use tracing::{debug, warn};

use crate::core::db::{ClipboardRow, Database};
use crate::core::icons::IconCache;
use crate::core::provider::{
    fuzzy_match, ExecutionContext, SearchContext, SearchProvider, SearchQuery,
};
use crate::core::types::{
    ActionDescriptor, ActionOutcome, AppSettings, ClipboardEntry, ExecuteActionRequest, IconSource,
    SearchResultItem, SearchScope,
};
use crate::providers::calculator::is_color_literal;

const MAX_CLIPBOARD_TEXT_BYTES: usize = 2 * 1024 * 1024; // 2 MiB safety cap
const MAX_IMAGE_DIM: u32 = 16_384;

#[cfg(windows)]
const CF_DIB: u32 = 8;
#[cfg(windows)]
const CF_UNICODETEXT: u32 = 13;
#[cfg(windows)]
const CF_DIBV5: u32 = 17;

struct ClipboardConfig {
    max_items: usize,
    excluded_apps: Vec<String>,
}

pub struct ClipboardProvider {
    db: Arc<Database>,
    icons: Arc<IconCache>,
    enabled: AtomicBool,
    ignore_next_capture: AtomicBool,
    listener_started: AtomicBool,
    config: RwLock<ClipboardConfig>,
}

impl ClipboardProvider {
    pub fn new(db: Arc<Database>, icons: Arc<IconCache>, settings: AppSettings) -> Self {
        Self {
            db,
            icons,
            enabled: AtomicBool::new(settings.clipboard_enabled),
            ignore_next_capture: AtomicBool::new(false),
            listener_started: AtomicBool::new(false),
            config: RwLock::new(ClipboardConfig {
                max_items: settings.clipboard_max_items,
                excluded_apps: settings.clipboard_excluded_apps,
            }),
        }
    }

    pub fn start_listener(self: &Arc<Self>, app_handle: Option<tauri::AppHandle>) {
        if self.listener_started.swap(true, Ordering::SeqCst) {
            return;
        }

        #[cfg(windows)]
        {
            let provider = Arc::clone(self);
            let spawn_res = std::thread::Builder::new()
                .name("hydra-clipboard-listener".to_string())
                .spawn(move || {
                    run_win32_clipboard_listener(provider, app_handle);
                });
            if let Err(e) = spawn_res {
                warn!("Failed to spawn clipboard listener thread: {e}");
                self.listener_started.store(false, Ordering::SeqCst);
            }
        }

        #[cfg(not(windows))]
        let _ = app_handle;
    }

    pub fn update_config(&self, enabled: bool, max_items: usize, excluded_apps: Vec<String>) {
        let was_enabled = self.enabled.swap(enabled, Ordering::SeqCst);
        if enabled && !was_enabled {
            self.ignore_next_capture.store(false, Ordering::SeqCst);
        }
        let mut cfg = self.config.write();
        cfg.max_items = max_items;
        cfg.excluded_apps = excluded_apps;
    }

    pub fn get_items(
        &self,
        query: Option<String>,
        filter: Option<String>,
        limit: Option<usize>,
    ) -> Result<Vec<ClipboardEntry>, String> {
        let cap = limit.unwrap_or(100).clamp(1, 500);
        let query_trimmed = query.as_deref().unwrap_or("").trim();
        let filter_norm = filter
            .as_deref()
            .unwrap_or("all")
            .trim()
            .to_ascii_lowercase();

        let db_filter = match filter_norm.as_str() {
            "text" => Some("text"),
            "image" | "images" => Some("image"),
            "pinned" => Some("pinned"),
            _ => None,
        };

        // Fetch a wider pool when filtering/fuzzy-searching in memory so results stay complete
        let fetch_limit = if !query_trimmed.is_empty() || filter_norm == "color" {
            cap.max(500)
        } else {
            cap
        };

        let mut rows = self
            .db
            .list_clipboard_items(None, db_filter, fetch_limit)
            .map_err(|e| e.to_string())?;

        if filter_norm == "color" {
            rows.retain(|r| r.content_type == "color");
        }

        if !query_trimmed.is_empty() {
            let needle_lower = query_trimmed.to_ascii_lowercase();
            let mut scored: Vec<(i64, u32, ClipboardRow)> = rows
                .into_iter()
                .filter_map(|row| {
                    let text = row.text_content.as_deref().unwrap_or("");
                    let app = row.source_app.as_deref().unwrap_or("");
                    let kind = row.content_type.as_str();

                    let mut best: Option<u32> = None;

                    if text.to_ascii_lowercase().contains(&needle_lower) {
                        best = Some(best.unwrap_or(0).max(500));
                    } else if let Some((s, _)) = fuzzy_match(query_trimmed, text) {
                        best = Some(best.unwrap_or(0).max(s));
                    }

                    if app.to_ascii_lowercase().contains(&needle_lower) {
                        best = Some(best.unwrap_or(0).max(300));
                    } else if let Some((s, _)) = fuzzy_match(query_trimmed, app) {
                        best = Some(best.unwrap_or(0).max(s / 2));
                    }

                    if kind.eq_ignore_ascii_case(&needle_lower) {
                        best = Some(best.unwrap_or(0).max(200));
                    }

                    let score = best?;
                    let pin_rank = if row.pinned { 1 } else { 0 };
                    Some((pin_rank, score, row))
                })
                .collect();

            scored.sort_by(|a, b| {
                b.0.cmp(&a.0)
                    .then_with(|| b.1.cmp(&a.1))
                    .then_with(|| b.2.created_at.cmp(&a.2.created_at))
            });

            rows = scored.into_iter().map(|(_, _, r)| r).collect();
        }

        rows.truncate(cap);
        Ok(rows.into_iter().map(ClipboardRow::into_entry).collect())
    }

    pub fn perform_action(
        &self,
        id: i64,
        action: &str,
        ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        match action {
            "paste" => {
                let row = self
                    .db
                    .get_clipboard_item(id)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("Clipboard item {id} not found"))?;

                self.write_row_to_clipboard(&row)?;

                if let Some(ref app) = ctx.app_handle {
                    ctx.window_mgr.hide_launcher(app);
                }
                ctx.window_mgr.restore_previous_foreground();

                // Brief delay so Windows finishes activating the previous foreground window
                std::thread::sleep(Duration::from_millis(45));
                synthesize_ctrl_v()?;

                Ok(ActionOutcome::hide())
            }
            "copy" => {
                let row = self
                    .db
                    .get_clipboard_item(id)
                    .map_err(|e| e.to_string())?
                    .ok_or_else(|| format!("Clipboard item {id} not found"))?;

                self.write_row_to_clipboard(&row)?;
                Ok(ActionOutcome::toast("Copied to clipboard"))
            }
            "pin" | "unpin" | "toggle_pin" | "togglePin" => {
                let pinned = self
                    .db
                    .toggle_clipboard_pin(id)
                    .map_err(|e| e.to_string())?;
                Ok(ActionOutcome::refresh(Some(if pinned {
                    "Pinned clipboard item".to_string()
                } else {
                    "Unpinned clipboard item".to_string()
                })))
            }
            "delete" => {
                if let Some(img_path) = self
                    .db
                    .delete_clipboard_item(id)
                    .map_err(|e| e.to_string())?
                {
                    let _ = fs::remove_file(img_path);
                }
                Ok(ActionOutcome::refresh(Some(
                    "Deleted clipboard item".to_string(),
                )))
            }
            "clear_unpinned" | "clearUnpinned" | "clear" => {
                let images = self
                    .db
                    .clear_unpinned_clipboard()
                    .map_err(|e| e.to_string())?;
                for img in images {
                    let _ = fs::remove_file(img);
                }
                self.clean_orphaned_clipboard_images();
                Ok(ActionOutcome::refresh(Some(
                    "Cleared unpinned clipboard history".to_string(),
                )))
            }
            other => Err(format!("Unknown clipboard action: '{other}'")),
        }
    }

    fn clean_orphaned_clipboard_images(&self) {
        let referenced: std::collections::HashSet<std::ffi::OsString> = self
            .db
            .list_clipboard_items(None, Some("all"), 10_000)
            .unwrap_or_default()
            .into_iter()
            .filter_map(|row| row.image_path)
            .filter_map(|p| Path::new(&p).file_name().map(|n| n.to_os_string()))
            .collect();

        let Ok(entries) = fs::read_dir(self.icons.clipboard_dir()) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                if let Some(name) = path.file_name() {
                    if !referenced.contains(name) {
                        let _ = fs::remove_file(&path);
                    }
                }
            }
        }
    }

    fn write_row_to_clipboard(&self, row: &ClipboardRow) -> Result<(), String> {
        let should_ignore =
            self.enabled.load(Ordering::SeqCst) && self.listener_started.load(Ordering::SeqCst);
        if should_ignore {
            self.ignore_next_capture.store(true, Ordering::SeqCst);
        }

        let write_result = if row.content_type == "image" {
            let img_path = row
                .image_path
                .as_deref()
                .ok_or_else(|| "Clipboard image file path missing".to_string())?;
            write_clipboard_image_from_png(Path::new(img_path))
        } else {
            let text = row
                .text_content
                .as_deref()
                .ok_or_else(|| "Clipboard text content missing".to_string())?;
            write_clipboard_text(text)
        };

        if write_result.is_err() && should_ignore {
            self.ignore_next_capture.store(false, Ordering::SeqCst);
        }

        write_result
    }

    #[cfg(windows)]
    fn handle_clipboard_update(&self) {
        if !self.enabled.load(Ordering::SeqCst) {
            return;
        }
        if self.ignore_next_capture.swap(false, Ordering::SeqCst) {
            debug!("Skipping clipboard capture triggered by Hydra");
            return;
        }

        let source_app = get_foreground_process_name();
        let (max_items, excluded_apps) = {
            let cfg = self.config.read();
            (cfg.max_items, cfg.excluded_apps.clone())
        };

        if is_excluded_app(source_app.as_deref(), &excluded_apps) {
            debug!(
                "Skipping clipboard capture from excluded app: {:?}",
                source_app
            );
            return;
        }

        let captured = match read_win32_clipboard_snapshot() {
            Ok(Some(item)) => item,
            Ok(None) => return,
            Err(e) => {
                debug!("Clipboard snapshot skipped: {e}");
                return;
            }
        };

        match captured {
            CapturedClipboard::Text(text) => {
                if text.trim().is_empty() || text.len() > MAX_CLIPBOARD_TEXT_BYTES {
                    return;
                }
                let content_type = if is_color_literal(text.trim()) {
                    "color"
                } else {
                    "text"
                };
                let hash = compute_text_hash(&text);
                match self.db.insert_clipboard_item(
                    content_type,
                    Some(&text),
                    None,
                    &hash,
                    source_app.as_deref(),
                    max_items,
                ) {
                    Ok((_id, evicted)) => remove_files(evicted),
                    Err(e) => warn!("Failed to persist clipboard text: {e}"),
                }
            }
            CapturedClipboard::Dib(dib_bytes) => {
                let (width, height, rgba) = match decode_dib_to_rgba(&dib_bytes) {
                    Ok(decoded) => decoded,
                    Err(e) => {
                        debug!("Failed to decode clipboard DIB bitmap: {e}");
                        return;
                    }
                };
                let hash = compute_image_hash(width, height, &rgba);
                let png_path = match self.icons.save_clipboard_png(&hash, width, height, rgba) {
                    Ok(p) => p,
                    Err(e) => {
                        warn!("Failed to save clipboard PNG: {e}");
                        return;
                    }
                };
                let path_str = png_path.to_string_lossy().to_string();
                match self.db.insert_clipboard_item(
                    "image",
                    None,
                    Some(&path_str),
                    &hash,
                    source_app.as_deref(),
                    max_items,
                ) {
                    Ok((_id, evicted)) => remove_files(evicted),
                    Err(e) => warn!("Failed to persist clipboard image: {e}"),
                }
            }
        }
    }
}

impl SearchProvider for ClipboardProvider {
    fn id(&self) -> &'static str {
        "clipboard"
    }

    fn name(&self) -> &'static str {
        "Clipboard History"
    }

    fn prefixes(&self) -> &'static [&'static str] {
        &["cb"]
    }

    fn search(&self, query: &SearchQuery, _ctx: &SearchContext) -> Vec<SearchResultItem> {
        let active = query.scope == SearchScope::Clipboard
            || (query.scope == SearchScope::Root && query.prefix.as_deref() == Some("cb"));
        if !active {
            return Vec::new();
        }

        let needle = query.text.trim();
        let query_opt = if needle.is_empty() {
            None
        } else {
            Some(needle.to_string())
        };

        let entries = match self.get_items(query_opt, None, Some(query.limit)) {
            Ok(list) => list,
            Err(_) => return Vec::new(),
        };

        let now_ms = Utc::now().timestamp_millis();

        entries
            .into_iter()
            .enumerate()
            .map(|(idx, entry)| build_clipboard_search_item(entry, idx, needle, now_ms))
            .collect()
    }

    fn execute(
        &self,
        action: &ExecuteActionRequest,
        ctx: &ExecutionContext,
    ) -> Result<ActionOutcome, String> {
        let id = action
            .item_id
            .strip_prefix("cb:")
            .unwrap_or(&action.item_id)
            .parse::<i64>()
            .unwrap_or(0);
        self.perform_action(id, &action.action_id, ctx)
    }
}

fn build_clipboard_search_item(
    entry: ClipboardEntry,
    idx: usize,
    needle: &str,
    now_ms: i64,
) -> SearchResultItem {
    let title = if entry.content_type == "image" {
        "Image clip".to_string()
    } else {
        entry
            .text_content
            .as_deref()
            .and_then(|t| t.lines().map(str::trim).find(|l| !l.is_empty()))
            .map(|line| truncate_chars(line, 110))
            .unwrap_or_else(|| "(Empty clip)".to_string())
    };

    let match_indices = if !needle.is_empty() {
        fuzzy_match(needle, &title)
            .map(|(_, indices)| indices)
            .unwrap_or_default()
    } else {
        Vec::new()
    };

    let source = entry.source_app.as_deref().unwrap_or("Clipboard");
    let detail = match entry.content_type.as_str() {
        "image" => "Image".to_string(),
        "color" => "Color".to_string(),
        _ => match entry.char_count {
            Some(n) => format!("{n} chars"),
            None => "Text".to_string(),
        },
    };
    let subtitle = Some(format!("{source} · {detail}"));

    let icon = match entry.content_type.as_str() {
        "color" => IconSource::Color(
            entry
                .text_content
                .as_deref()
                .map(str::trim)
                .unwrap_or("#6366f1")
                .to_string(),
        ),
        "image" => entry
            .image_url
            .clone()
            .map(IconSource::ImageFile)
            .unwrap_or_else(|| IconSource::Lucide("image".to_string())),
        _ => IconSource::Lucide("clipboard".to_string()),
    };

    let pin_title = if entry.pinned { "Unpin Entry" } else { "Pin Entry" };
    let pin_icon = if entry.pinned { "pin-off" } else { "pin" };

    let actions = vec![
        ActionDescriptor::new("paste", "Paste to Active App")
            .shortcut("Enter")
            .icon("clipboard"),
        ActionDescriptor::new("copy", "Copy Only")
            .shortcut("Ctrl+Enter")
            .icon("copy"),
        ActionDescriptor::new("pin", pin_title)
            .shortcut("Ctrl+P")
            .icon(pin_icon),
        ActionDescriptor::new("delete", "Delete Entry")
            .shortcut("Del")
            .icon("trash-2")
            .destructive(),
        ActionDescriptor::new("clear_unpinned", "Clear Unpinned History")
            .icon("trash-2")
            .destructive()
            .requires_confirm(),
    ];

    SearchResultItem {
        id: format!("cb:{}", entry.id),
        provider_id: "clipboard".to_string(),
        title,
        subtitle,
        category: "Clipboard".to_string(),
        score: (1000.0 - idx as f64).max(1.0),
        match_indices,
        icon,
        accessory_text: Some(format_relative_time_ms(entry.created_at, now_ms)),
        accessory_tag: Some(if entry.pinned {
            "Pinned".to_string()
        } else {
            entry.content_type
        }),
        pinned: entry.pinned,
        actions,
    }
}

fn truncate_chars(s: &str, max_chars: usize) -> String {
    let mut chars = s.chars();
    let collected: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{collected}…")
    } else {
        collected
    }
}

fn format_relative_time_ms(created_at: i64, now_ms: i64) -> String {
    let ts_ms = if created_at < 1_000_000_000_000 {
        created_at.saturating_mul(1000)
    } else {
        created_at
    };
    let diff_secs = (now_ms - ts_ms).max(0) / 1000;
    if diff_secs < 45 {
        "Just now".to_string()
    } else if diff_secs < 3600 {
        format!("{}m ago", diff_secs / 60)
    } else if diff_secs < 86_400 {
        format!("{}h ago", diff_secs / 3600)
    } else {
        format!("{}d ago", diff_secs / 86_400)
    }
}

fn compute_text_hash(text: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"text:");
    hasher.update(text.as_bytes());
    hex::encode(hasher.finalize())
}

fn compute_image_hash(width: u32, height: u32, rgba: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(b"img:");
    hasher.update(width.to_le_bytes());
    hasher.update(height.to_le_bytes());
    hasher.update(rgba);
    hex::encode(hasher.finalize())
}

fn remove_files(paths: Vec<String>) {
    for p in paths {
        let _ = fs::remove_file(p);
    }
}

fn is_excluded_app(source_app: Option<&str>, excluded_apps: &[String]) -> bool {
    let Some(proc_name) = source_app else {
        return false;
    };
    let proc_lower = proc_name.trim().to_ascii_lowercase();
    if proc_lower.is_empty() {
        return false;
    }
    let proc_stem = proc_lower.strip_suffix(".exe").unwrap_or(&proc_lower);

    excluded_apps.iter().any(|entry| {
        let e = entry.trim().to_ascii_lowercase();
        if e.is_empty() {
            return false;
        }
        let e_stem = e.strip_suffix(".exe").unwrap_or(&e);
        proc_lower == e || proc_stem == e_stem || proc_stem.contains(e_stem)
    })
}

// -----------------------------------------------------------------------------
// DIB / DIBV5 -> RGBA8 Decoder (pure Rust, testable without Win32 handles)
// -----------------------------------------------------------------------------

fn decode_dib_to_rgba(data: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if data.len() < 40 {
        return Err("DIB buffer smaller than BITMAPINFOHEADER".to_string());
    }

    let bi_size = u32::from_le_bytes([data[0], data[1], data[2], data[3]]) as usize;
    if bi_size < 40 || bi_size > data.len() {
        return Err(format!("Invalid DIB header size: {bi_size}"));
    }

    let bi_width = i32::from_le_bytes([data[4], data[5], data[6], data[7]]);
    let bi_height = i32::from_le_bytes([data[8], data[9], data[10], data[11]]);
    let bi_bit_count = u16::from_le_bytes([data[14], data[15]]);
    let bi_compression = u32::from_le_bytes([data[16], data[17], data[18], data[19]]);
    let bi_clr_used = u32::from_le_bytes([data[32], data[33], data[34], data[35]]) as usize;

    if bi_width <= 0 || bi_height == 0 {
        return Err("Invalid DIB dimensions".to_string());
    }
    let width = bi_width as u32;
    let height = bi_height.unsigned_abs();
    if width > MAX_IMAGE_DIM || height > MAX_IMAGE_DIM {
        return Err(format!("DIB dimensions too large: {width}x{height}"));
    }
    let top_down = bi_height < 0;

    const BI_RGB_VAL: u32 = 0;
    const BI_BITFIELDS_VAL: u32 = 3;

    if bi_compression != BI_RGB_VAL && bi_compression != BI_BITFIELDS_VAL {
        return Err(format!("Unsupported DIB compression: {bi_compression}"));
    }

    let row_stride = match bi_bit_count {
        32 => (width as usize)
            .checked_mul(4)
            .ok_or_else(|| "DIB stride overflow".to_string())?,
        24 => ((width as usize)
            .checked_mul(3)
            .ok_or_else(|| "DIB stride overflow".to_string())?
            + 3)
            & !3,
        16 => ((width as usize)
            .checked_mul(2)
            .ok_or_else(|| "DIB stride overflow".to_string())?
            + 3)
            & !3,
        other => return Err(format!("Unsupported DIB bit depth: {other}")),
    };

    let expected_pixel_bytes = row_stride
        .checked_mul(height as usize)
        .ok_or_else(|| "DIB pixel buffer size overflow".to_string())?;

    let (r_mask, g_mask, b_mask, a_mask, pixel_offset) = if bi_compression == BI_BITFIELDS_VAL {
        if bi_size == 40 {
            if data.len() < 52 {
                return Err("Truncated BI_BITFIELDS color masks".to_string());
            }
            let r = read_u32_le(data, 40);
            let g = read_u32_le(data, 44);
            let b = read_u32_le(data, 48);
            let offset = 52 + bi_clr_used.saturating_mul(4);
            (r, g, b, 0u32, offset)
        } else if bi_size >= 56 {
            let r = read_u32_le(data, 40);
            let g = read_u32_le(data, 44);
            let b = read_u32_le(data, 48);
            let a = read_u32_le(data, 52);
            let base_offset = bi_size + bi_clr_used.saturating_mul(4);
            // Some Windows apps append 12 extra mask bytes after BITMAPV5HEADER
            let offset = if bi_clr_used == 0
                && data.len() == base_offset.saturating_add(12).saturating_add(expected_pixel_bytes)
            {
                base_offset + 12
            } else {
                base_offset
            };
            (r, g, b, a, offset)
        } else {
            return Err(format!("Unsupported BI_BITFIELDS header size: {bi_size}"));
        }
    } else {
        let offset = bi_size + bi_clr_used.saturating_mul(4);
        let default_masks = if bi_bit_count == 16 {
            (0x7C00, 0x03E0, 0x001F, 0u32)
        } else {
            (0x00FF_0000, 0x0000_FF00, 0x0000_00FF, 0xFF00_0000)
        };
        (
            default_masks.0,
            default_masks.1,
            default_masks.2,
            default_masks.3,
            offset,
        )
    };

    if pixel_offset
        .checked_add(expected_pixel_bytes)
        .is_none_or(|end| end > data.len())
    {
        return Err("Truncated DIB pixel payload".to_string());
    }

    let pixels = &data[pixel_offset..pixel_offset + expected_pixel_bytes];
    let rgba_len = (width as usize)
        .checked_mul(height as usize)
        .and_then(|px| px.checked_mul(4))
        .ok_or_else(|| "RGBA buffer overflow".to_string())?;
    let mut rgba = vec![0u8; rgba_len];
    let mut any_alpha_nonzero = false;

    for y in 0..height as usize {
        let dst_y = if top_down {
            y
        } else {
            (height as usize) - 1 - y
        };
        let src_row = &pixels[y * row_stride..(y + 1) * row_stride];
        let dst_row = &mut rgba[dst_y * (width as usize) * 4..(dst_y + 1) * (width as usize) * 4];

        match bi_bit_count {
            32 => {
                for x in 0..width as usize {
                    let s = x * 4;
                    let d = x * 4;
                    if bi_compression == BI_BITFIELDS_VAL {
                        let px = read_u32_le(src_row, s);
                        dst_row[d] = extract_masked_channel(px, r_mask);
                        dst_row[d + 1] = extract_masked_channel(px, g_mask);
                        dst_row[d + 2] = extract_masked_channel(px, b_mask);
                        let a = if a_mask != 0 {
                            extract_masked_channel(px, a_mask)
                        } else {
                            255
                        };
                        if a != 0 {
                            any_alpha_nonzero = true;
                        }
                        dst_row[d + 3] = a;
                    } else {
                        dst_row[d] = src_row[s + 2];
                        dst_row[d + 1] = src_row[s + 1];
                        dst_row[d + 2] = src_row[s];
                        let a = src_row[s + 3];
                        if a != 0 {
                            any_alpha_nonzero = true;
                        }
                        dst_row[d + 3] = a;
                    }
                }
            }
            24 => {
                any_alpha_nonzero = true;
                for x in 0..width as usize {
                    let s = x * 3;
                    let d = x * 4;
                    dst_row[d] = src_row[s + 2];
                    dst_row[d + 1] = src_row[s + 1];
                    dst_row[d + 2] = src_row[s];
                    dst_row[d + 3] = 255;
                }
            }
            16 => {
                any_alpha_nonzero = true;
                for x in 0..width as usize {
                    let s = x * 2;
                    let d = x * 4;
                    let px = u16::from_le_bytes([src_row[s], src_row[s + 1]]) as u32;
                    dst_row[d] = extract_masked_channel(px, r_mask);
                    dst_row[d + 1] = extract_masked_channel(px, g_mask);
                    dst_row[d + 2] = extract_masked_channel(px, b_mask);
                    dst_row[d + 3] = 255;
                }
            }
            _ => unreachable!(),
        }
    }

    if !any_alpha_nonzero {
        for chunk in rgba.as_chunks_mut::<4>().0 {
            chunk[3] = 255;
        }
    }

    Ok((width, height, rgba))
}

#[inline]
fn read_u32_le(buf: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
    ])
}

#[inline]
fn extract_masked_channel(pixel: u32, mask: u32) -> u8 {
    if mask == 0 {
        return 0;
    }
    let shift = mask.trailing_zeros();
    let max_val = mask >> shift;
    if max_val == 0 {
        return 0;
    }
    let val = (pixel & mask) >> shift;
    if max_val == 255 {
        val as u8
    } else {
        ((val as u64 * 255 + (max_val as u64 / 2)) / max_val as u64) as u8
    }
}

// -----------------------------------------------------------------------------
// Win32 Clipboard I/O, Message-Only Listener & SendInput Auto-Paste
// -----------------------------------------------------------------------------

#[cfg(windows)]
enum CapturedClipboard {
    Text(String),
    Dib(Vec<u8>),
}

#[cfg(windows)]
struct ListenerState {
    provider: Arc<ClipboardProvider>,
    _app_handle: Option<tauri::AppHandle>,
}

#[cfg(windows)]
struct ClipboardGuard;

#[cfg(windows)]
impl ClipboardGuard {
    fn open() -> Result<Self, String> {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::DataExchange::OpenClipboard;

        for attempt in 0..8 {
            if unsafe { OpenClipboard(HWND::default()) }.is_ok() {
                return Ok(Self);
            }
            if attempt < 7 {
                std::thread::sleep(Duration::from_millis(10));
            }
        }
        Err("Failed to open Win32 clipboard after retries".to_string())
    }
}

#[cfg(windows)]
impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        use windows::Win32::System::DataExchange::CloseClipboard;
        unsafe {
            let _ = CloseClipboard();
        }
    }
}

#[cfg(windows)]
struct GlobalLockGuard {
    handle: windows::Win32::Foundation::HGLOBAL,
    ptr: *mut std::ffi::c_void,
    len: usize,
}

#[cfg(windows)]
impl GlobalLockGuard {
    unsafe fn lock(handle: windows::Win32::Foundation::HGLOBAL) -> Result<Self, String> {
        use windows::Win32::System::Memory::{GlobalLock, GlobalSize};

        let ptr = GlobalLock(handle);
        if ptr.is_null() {
            return Err("GlobalLock returned null".to_string());
        }
        let len = GlobalSize(handle);
        Ok(Self { handle, ptr, len })
    }

    fn as_bytes(&self) -> &[u8] {
        if self.len == 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(self.ptr as *const u8, self.len) }
        }
    }

    fn as_mut_ptr(&self) -> *mut u8 {
        self.ptr as *mut u8
    }
}

#[cfg(windows)]
impl Drop for GlobalLockGuard {
    fn drop(&mut self) {
        use windows::Win32::System::Memory::GlobalUnlock;
        unsafe {
            let _ = GlobalUnlock(self.handle);
        }
    }
}

#[cfg(windows)]
struct ProcessHandleGuard(windows::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for ProcessHandleGuard {
    fn drop(&mut self) {
        use windows::Win32::Foundation::CloseHandle;
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[cfg(windows)]
fn run_win32_clipboard_listener(
    provider: Arc<ClipboardProvider>,
    app_handle: Option<tauri::AppHandle>,
) {
    use windows::core::w;
    use windows::Win32::Foundation::{HINSTANCE, HWND};
    use windows::Win32::System::DataExchange::AddClipboardFormatListener;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DestroyWindow, DispatchMessageW, GetMessageW, RegisterClassW,
        SetWindowLongPtrW, TranslateMessage, GWLP_USERDATA, HWND_MESSAGE, MSG, WINDOW_EX_STYLE,
        WINDOW_STYLE, WNDCLASSW,
    };

    unsafe {
        let hmodule = match GetModuleHandleW(None) {
            Ok(m) => m,
            Err(e) => {
                warn!("GetModuleHandleW failed for clipboard listener: {e}");
                return;
            }
        };
        let hinstance = HINSTANCE(hmodule.0);
        let class_name = w!("HydraClipboardListenerWindow");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(clipboard_wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name,
            ..Default::default()
        };
        let _ = RegisterClassW(&wc);

        let hwnd = match CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class_name,
            w!("Hydra Clipboard Listener"),
            WINDOW_STYLE(0),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            hinstance,
            None,
        ) {
            Ok(h) => h,
            Err(e) => {
                warn!("CreateWindowExW(HWND_MESSAGE) failed for clipboard listener: {e}");
                return;
            }
        };

        let state = Box::new(ListenerState {
            provider,
            _app_handle: app_handle,
        });
        let state_ptr = Box::into_raw(state);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);

        if let Err(e) = AddClipboardFormatListener(hwnd) {
            warn!("AddClipboardFormatListener failed: {e}");
            let _ = DestroyWindow(hwnd);
            return;
        }

        debug!("Win32 zero-polling clipboard listener started");

        let mut msg = MSG::default();
        loop {
            let ret = GetMessageW(&mut msg, HWND::default(), 0, 0).0;
            if ret <= 0 {
                if ret < 0 {
                    warn!("GetMessageW returned error ({ret}); shutting down clipboard listener");
                    let _ = DestroyWindow(hwnd);
                }
                break;
            }
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
}

#[cfg(windows)]
unsafe extern "system" fn clipboard_wnd_proc(
    hwnd: windows::Win32::Foundation::HWND,
    msg: u32,
    wparam: windows::Win32::Foundation::WPARAM,
    lparam: windows::Win32::Foundation::LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    use windows::Win32::Foundation::LRESULT;
    use windows::Win32::System::DataExchange::RemoveClipboardFormatListener;
    use windows::Win32::UI::WindowsAndMessaging::{
        DefWindowProcW, GetWindowLongPtrW, PostQuitMessage, SetWindowLongPtrW, GWLP_USERDATA,
        WM_CLIPBOARDUPDATE, WM_DESTROY,
    };

    match msg {
        WM_CLIPBOARDUPDATE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const ListenerState;
            if !ptr.is_null() {
                let state = &*ptr;
                state.provider.handle_clipboard_update();
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            let _ = RemoveClipboardFormatListener(hwnd);
            let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut ListenerState;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

#[cfg(windows)]
fn read_win32_clipboard_snapshot() -> Result<Option<CapturedClipboard>, String> {
    use windows::core::w;
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::{
        GetClipboardData, IsClipboardFormatAvailable, RegisterClipboardFormatW,
    };

    let _clip = ClipboardGuard::open()?;

    unsafe {
        // Privacy format 1: Windows Cloud/Monitor exclusion marker
        let exclude_fmt =
            RegisterClipboardFormatW(w!("ExcludeClipboardContentFromMonitorProcessing"));
        if exclude_fmt != 0 && IsClipboardFormatAvailable(exclude_fmt).is_ok() {
            debug!("Clipboard item marked ExcludeClipboardContentFromMonitorProcessing; skipping");
            return Ok(None);
        }

        // Privacy format 2: Legacy password-manager ignore marker (KeePass, etc.)
        let ignore_fmt = RegisterClipboardFormatW(w!("Clipboard Viewer Ignore"));
        if ignore_fmt != 0 && IsClipboardFormatAvailable(ignore_fmt).is_ok() {
            debug!("Clipboard item marked Clipboard Viewer Ignore; skipping");
            return Ok(None);
        }

        // Privacy format 3: Windows 10/11 CanIncludeInClipboardHistory == 0
        let history_fmt = RegisterClipboardFormatW(w!("CanIncludeInClipboardHistory"));
        if history_fmt != 0 && IsClipboardFormatAvailable(history_fmt).is_ok() {
            if let Ok(handle) = GetClipboardData(history_fmt) {
                if let Ok(lock) = GlobalLockGuard::lock(HGLOBAL(handle.0)) {
                    let bytes = lock.as_bytes();
                    if bytes.len() >= 4
                        && u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) == 0
                    {
                        debug!("Clipboard item has CanIncludeInClipboardHistory == 0; skipping");
                        return Ok(None);
                    }
                }
            }
        }

        // Prefer UTF-16 Unicode text when present
        if IsClipboardFormatAvailable(CF_UNICODETEXT).is_ok() {
            let handle = GetClipboardData(CF_UNICODETEXT)
                .map_err(|e| format!("GetClipboardData(CF_UNICODETEXT) failed: {e}"))?;
            let lock = GlobalLockGuard::lock(HGLOBAL(handle.0))?;
            let raw_bytes = lock.as_bytes();
            let u16_len = raw_bytes.len() / 2;
            let u16_slice = std::slice::from_raw_parts(raw_bytes.as_ptr() as *const u16, u16_len);
            let nul_pos = u16_slice.iter().position(|&c| c == 0).unwrap_or(u16_len);
            let text = String::from_utf16_lossy(&u16_slice[..nul_pos]);
            return Ok(Some(CapturedClipboard::Text(text)));
        }

        // Fallback to DIBV5 / DIB bitmap
        for fmt in [CF_DIBV5, CF_DIB] {
            if IsClipboardFormatAvailable(fmt).is_ok() {
                if let Ok(handle) = GetClipboardData(fmt) {
                    let lock = GlobalLockGuard::lock(HGLOBAL(handle.0))?;
                    let bytes = lock.as_bytes();
                    if bytes.len() >= 40 {
                        return Ok(Some(CapturedClipboard::Dib(bytes.to_vec())));
                    }
                }
            }
        }
    }

    Ok(None)
}

#[cfg(windows)]
fn get_foreground_process_name() -> Option<String> {
    use windows::core::PWSTR;
    use windows::Win32::System::Threading::{
        OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid: u32 = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }

        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let _guard = ProcessHandleGuard(handle);

        let mut buf = [0u16; 1024];
        let mut len = buf.len() as u32;
        QueryFullProcessImageNameW(
            handle,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .ok()?;

        let full_path = String::from_utf16_lossy(&buf[..len as usize]);
        Path::new(&full_path)
            .file_name()
            .and_then(|n| n.to_str())
            .map(ToString::to_string)
    }
}

/// Writes UTF-16 text (`CF_UNICODETEXT`) to the Windows clipboard safely using RAII guards.
pub(crate) fn write_clipboard_text(text: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::{GlobalFree, HANDLE};
        use windows::Win32::System::DataExchange::{EmptyClipboard, SetClipboardData};
        use windows::Win32::System::Memory::{GlobalAlloc, GMEM_MOVEABLE};

        let utf16: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let byte_len = utf16.len() * std::mem::size_of::<u16>();

        let _clip = ClipboardGuard::open()?;
        unsafe {
            EmptyClipboard().map_err(|e| format!("EmptyClipboard failed: {e}"))?;

            let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len)
                .map_err(|e| format!("GlobalAlloc failed: {e}"))?;

            let copy_res = (|| -> Result<(), String> {
                let lock = GlobalLockGuard::lock(hmem)?;
                std::ptr::copy_nonoverlapping(
                    utf16.as_ptr() as *const u8,
                    lock.as_mut_ptr(),
                    byte_len,
                );
                Ok(())
            })();

            if let Err(e) = copy_res {
                let _ = GlobalFree(hmem);
                return Err(e);
            }

            if let Err(e) = SetClipboardData(CF_UNICODETEXT, HANDLE(hmem.0)) {
                let _ = GlobalFree(hmem);
                return Err(format!("SetClipboardData(CF_UNICODETEXT) failed: {e}"));
            }
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = text;
        Err("Clipboard writing is only supported on Windows".to_string())
    }
}

fn write_clipboard_image_from_png(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows::Win32::Foundation::{GlobalFree, HANDLE};
        use windows::Win32::Graphics::Gdi::{BITMAPINFOHEADER, BI_RGB};
        use windows::Win32::System::DataExchange::{EmptyClipboard, SetClipboardData};
        use windows::Win32::System::Memory::{GlobalAlloc, GMEM_MOVEABLE};

        let img = image::open(path)
            .map_err(|e| format!("Failed to open clipboard PNG '{}': {e}", path.display()))?
            .to_rgba8();
        let (width, height) = img.dimensions();
        let raw_rgba = img.into_raw();

        let header = BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: width as i32,
            biHeight: height as i32, // bottom-up for broadest Win32 app compatibility
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            biSizeImage: width
                .checked_mul(height)
                .and_then(|px| px.checked_mul(4))
                .ok_or_else(|| "Image size overflow".to_string())?,
            ..Default::default()
        };

        let header_size = size_of::<BITMAPINFOHEADER>();
        let pixel_bytes = (width as usize) * (height as usize) * 4;
        let total_bytes = header_size + pixel_bytes;

        let mut dib = vec![0u8; total_bytes];
        unsafe {
            std::ptr::copy_nonoverlapping(
                &header as *const BITMAPINFOHEADER as *const u8,
                dib.as_mut_ptr(),
                header_size,
            );
        }

        let row_bytes = (width as usize) * 4;
        for y in 0..height as usize {
            let src_y = (height as usize) - 1 - y;
            let src_row = &raw_rgba[src_y * row_bytes..(src_y + 1) * row_bytes];
            let dst_row =
                &mut dib[header_size + y * row_bytes..header_size + (y + 1) * row_bytes];
            for x in 0..width as usize {
                let o = x * 4;
                dst_row[o] = src_row[o + 2]; // B
                dst_row[o + 1] = src_row[o + 1]; // G
                dst_row[o + 2] = src_row[o]; // R
                dst_row[o + 3] = src_row[o + 3]; // A
            }
        }

        let _clip = ClipboardGuard::open()?;
        unsafe {
            EmptyClipboard().map_err(|e| format!("EmptyClipboard failed: {e}"))?;

            let hmem = GlobalAlloc(GMEM_MOVEABLE, total_bytes)
                .map_err(|e| format!("GlobalAlloc failed: {e}"))?;

            let copy_res = (|| -> Result<(), String> {
                let lock = GlobalLockGuard::lock(hmem)?;
                std::ptr::copy_nonoverlapping(dib.as_ptr(), lock.as_mut_ptr(), total_bytes);
                Ok(())
            })();

            if let Err(e) = copy_res {
                let _ = GlobalFree(hmem);
                return Err(e);
            }

            if let Err(e) = SetClipboardData(CF_DIB, HANDLE(hmem.0)) {
                let _ = GlobalFree(hmem);
                return Err(format!("SetClipboardData(CF_DIB) failed: {e}"));
            }
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Clipboard image writing is only supported on Windows".to_string())
    }
}

fn synthesize_ctrl_v() -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::mem::size_of;
        use windows::Win32::UI::Input::KeyboardAndMouse::{
            SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS,
            KEYEVENTF_KEYUP, VIRTUAL_KEY, VK_CONTROL, VK_V,
        };

        let make_key = |vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    wScan: 0,
                    dwFlags: flags,
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        };

        let inputs = [
            make_key(VK_CONTROL, KEYBD_EVENT_FLAGS(0)),
            make_key(VK_V, KEYBD_EVENT_FLAGS(0)),
            make_key(VK_V, KEYEVENTF_KEYUP),
            make_key(VK_CONTROL, KEYEVENTF_KEYUP),
        ];

        let sent = unsafe { SendInput(&inputs, size_of::<INPUT>() as i32) };
        if sent != inputs.len() as u32 {
            return Err(format!(
                "SendInput sent {sent} of {} keyboard events",
                inputs.len()
            ));
        }
        Ok(())
    }

    #[cfg(not(windows))]
    {
        Err("Auto-paste is only supported on Windows".to_string())
    }
}

#[cfg(test)]
mod tests {
    use tempfile::tempdir;

    use super::*;

    fn make_provider() -> (ClipboardProvider, SearchContext, tempfile::TempDir) {
        let dir = tempdir().unwrap();
        let db = Arc::new(Database::open_in_memory().unwrap());
        let icons = Arc::new(IconCache::new(
            dir.path().join("icons"),
            dir.path().join("clipboard"),
        ));
        let settings = AppSettings::default();
        let provider = ClipboardProvider::new(db.clone(), icons.clone(), settings.clone());
        let sctx = SearchContext {
            db,
            settings,
            icons,
        };
        (provider, sctx, dir)
    }

    #[test]
    fn excluded_app_matching_is_case_insensitive_and_ignores_exe_suffix() {
        let excluded = vec![
            "1Password".to_string(),
            "Bitwarden".to_string(),
            "KeePassXC".to_string(),
        ];
        assert!(is_excluded_app(Some("1Password.exe"), &excluded));
        assert!(is_excluded_app(Some("bitwarden.EXE"), &excluded));
        assert!(is_excluded_app(Some("KeePassXC.exe"), &excluded));
        assert!(!is_excluded_app(Some("Code.exe"), &excluded));
        assert!(!is_excluded_app(None, &excluded));
    }

    #[test]
    fn decodes_24bit_and_32bit_dib_bitmaps_to_rgba() {
        // 2x1 bottom-up 24-bit DIB: pixel(0,0)=red(255,0,0), pixel(1,0)=blue(0,0,255)
        let mut dib24 = vec![0u8; 40 + 8]; // 2*3=6 -> padded stride 8
        dib24[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib24[4..8].copy_from_slice(&2i32.to_le_bytes());
        dib24[8..12].copy_from_slice(&1i32.to_le_bytes());
        dib24[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib24[14..16].copy_from_slice(&24u16.to_le_bytes());
        // BGR for red then blue
        dib24[40..43].copy_from_slice(&[0, 0, 255]);
        dib24[43..46].copy_from_slice(&[255, 0, 0]);

        let (w, h, rgba) = decode_dib_to_rgba(&dib24).expect("decode 24-bit DIB");
        assert_eq!((w, h), (2, 1));
        assert_eq!(rgba, vec![255, 0, 0, 255, 0, 0, 255, 255]);

        // 1x1 32-bit BI_RGB with zero alpha -> should normalize alpha to 255
        let mut dib32 = vec![0u8; 40 + 4];
        dib32[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib32[4..8].copy_from_slice(&1i32.to_le_bytes());
        dib32[8..12].copy_from_slice(&(-1i32).to_le_bytes()); // top-down
        dib32[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib32[14..16].copy_from_slice(&32u16.to_le_bytes());
        dib32[40..44].copy_from_slice(&[10, 20, 30, 0]); // B=10, G=20, R=30, A=0

        let (w32, h32, rgba32) = decode_dib_to_rgba(&dib32).expect("decode 32-bit DIB");
        assert_eq!((w32, h32), (1, 1));
        assert_eq!(rgba32, vec![30, 20, 10, 255]);
    }

    #[test]
    fn clipboard_search_works_for_scope_and_cb_prefix() {
        let (provider, sctx, _dir) = make_provider();
        provider
            .db
            .insert_clipboard_item("text", Some("cargo test --lib"), None, "h-cargo", Some("wt.exe"), 50)
            .unwrap();
        provider
            .db
            .insert_clipboard_item("color", Some("#ff5733"), None, "h-color", Some("Figma.exe"), 50)
            .unwrap();

        let root_cb = SearchQuery {
            raw: "cb cargo".to_string(),
            text: "cargo".to_string(),
            prefix: Some("cb".to_string()),
            scope: SearchScope::Root,
            limit: 20,
        };
        let results = provider.search(&root_cb, &sctx);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].title, "cargo test --lib");

        let scope_q = SearchQuery {
            raw: "".to_string(),
            text: "".to_string(),
            prefix: None,
            scope: SearchScope::Clipboard,
            limit: 20,
        };
        let all_results = provider.search(&scope_q, &sctx);
        assert_eq!(all_results.len(), 2);

        // Plain Root query without `cb` prefix does not pollute Root Search
        let root_plain = SearchQuery {
            raw: "cargo".to_string(),
            text: "cargo".to_string(),
            prefix: None,
            scope: SearchScope::Root,
            limit: 20,
        };
        assert!(provider.search(&root_plain, &sctx).is_empty());
    }

    #[test]
    fn clear_unpinned_removes_orphaned_images_and_keeps_pinned() {
        let (provider, sctx, _dir) = make_provider();
        let ectx = ExecutionContext {
            db: sctx.db.clone(),
            settings: sctx.settings.clone(),
            icons: sctx.icons.clone(),
            window_mgr: Arc::new(crate::core::window_mgr::WindowManager::new()),
            app_handle: None,
        };

        let pinned_png = provider
            .icons
            .save_clipboard_png("pinned-img", 1, 1, vec![255, 0, 0, 255])
            .unwrap();
        let unpinned_png = provider
            .icons
            .save_clipboard_png("unpinned-img", 1, 1, vec![0, 255, 0, 255])
            .unwrap();
        let orphan_png = provider
            .icons
            .save_clipboard_png("orphan-img", 1, 1, vec![0, 0, 255, 255])
            .unwrap();

        let (pinned_id, _) = provider
            .db
            .insert_clipboard_item(
                "image",
                None,
                Some(&pinned_png.to_string_lossy()),
                "h-pinned-img",
                None,
                50,
            )
            .unwrap();
        let (_unpinned_id, _) = provider
            .db
            .insert_clipboard_item(
                "image",
                None,
                Some(&unpinned_png.to_string_lossy()),
                "h-unpinned-img",
                None,
                50,
            )
            .unwrap();

        let pin_out = provider.perform_action(pinned_id, "pin", &ectx).unwrap();
        assert_eq!(pin_out.kind, "refresh");

        let clear_out = provider.perform_action(0, "clear_unpinned", &ectx).unwrap();
        assert_eq!(clear_out.kind, "refresh");

        assert!(pinned_png.exists(), "pinned image file must be preserved");
        assert!(!unpinned_png.exists(), "unpinned image file must be deleted");
        assert!(!orphan_png.exists(), "orphaned image file must be cleaned up");

        let remaining = provider.get_items(None, Some("all".into()), Some(10)).unwrap();
        assert_eq!(remaining.len(), 1);
        assert!(remaining[0].pinned);
        assert!(remaining[0]
            .image_url
            .as_deref()
            .unwrap_or("")
            .starts_with("http://hydra-file.localhost/"));
    }
}
