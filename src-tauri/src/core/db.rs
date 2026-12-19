use std::collections::HashMap;
use std::path::Path;

use chrono::Utc;
use parking_lot::Mutex;
use rusqlite::{params, Connection, OptionalExtension};
use thiserror::Error;

use crate::core::icons::IconCache;
use crate::core::types::{AppSettings, ClipboardEntry, Quicklink};

#[derive(Debug, Error)]
pub enum DbError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct FrecencyRecord {
    pub item_id: String,
    pub provider_id: String,
    pub use_count: i64,
    pub last_used: i64,
    pub pinned: bool,
}

#[derive(Debug, Clone)]
pub struct ClipboardRow {
    pub id: i64,
    pub content_type: String,
    pub text_content: Option<String>,
    pub image_path: Option<String>,
    pub content_hash: String,
    pub source_app: Option<String>,
    pub pinned: bool,
    pub created_at: i64,
}

impl ClipboardRow {
    pub fn into_entry(self) -> ClipboardEntry {
        let char_count = self.text_content.as_ref().map(|t| t.chars().count());
        let image_url = self
            .image_path
            .as_deref()
            .map(|p| IconCache::file_url(Path::new(p)));
        ClipboardEntry {
            id: self.id,
            content_type: self.content_type,
            text_content: self.text_content,
            image_url,
            source_app: self.source_app,
            pinned: self.pinned,
            created_at: self.created_at,
            char_count,
        }
    }
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, DbError> {
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.configure_and_migrate()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.configure_and_migrate()?;
        Ok(db)
    }

    fn configure_and_migrate(&self) -> Result<(), DbError> {
        let conn = self.conn.lock();
        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            PRAGMA foreign_keys = ON;
            PRAGMA busy_timeout = 5000;

            CREATE TABLE IF NOT EXISTS frecency (
                item_id     TEXT PRIMARY KEY,
                provider_id TEXT NOT NULL,
                use_count   INTEGER NOT NULL DEFAULT 1,
                last_used   INTEGER NOT NULL,
                pinned      INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS clipboard_history (
                id           INTEGER PRIMARY KEY AUTOINCREMENT,
                content_type TEXT NOT NULL,
                text_content TEXT,
                image_path   TEXT,
                content_hash TEXT NOT NULL UNIQUE,
                source_app   TEXT,
                pinned       INTEGER NOT NULL DEFAULT 0,
                created_at   INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_clipboard_created
                ON clipboard_history(pinned DESC, created_at DESC);

            CREATE TABLE IF NOT EXISTS quicklinks (
                id           TEXT PRIMARY KEY,
                name         TEXT NOT NULL,
                keyword      TEXT NOT NULL UNIQUE,
                url_template TEXT NOT NULL,
                icon         TEXT,
                built_in     INTEGER NOT NULL DEFAULT 0
            );

            CREATE TABLE IF NOT EXISTS settings (
                key        TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );
            ",
        )?;

        let built_ins: [(&str, &str, &str, &str, &str); 7] = [
            (
                "builtin-g",
                "Google",
                "g",
                "https://www.google.com/search?q={query}",
                "search",
            ),
            (
                "builtin-gh",
                "GitHub",
                "gh",
                "https://github.com/search?q={query}",
                "github",
            ),
            (
                "builtin-yt",
                "YouTube",
                "yt",
                "https://www.youtube.com/results?search_query={query}",
                "youtube",
            ),
            (
                "builtin-mdn",
                "MDN Web Docs",
                "mdn",
                "https://developer.mozilla.org/en-US/search?q={query}",
                "book-open",
            ),
            (
                "builtin-rs",
                "crates.io",
                "rs",
                "https://crates.io/search?q={query}",
                "package",
            ),
            (
                "builtin-npm",
                "npm",
                "npm",
                "https://www.npmjs.com/search?q={query}",
                "package",
            ),
            (
                "builtin-wiki",
                "Wikipedia",
                "wiki",
                "https://en.wikipedia.org/w/index.php?search={query}",
                "globe",
            ),
        ];

        for (id, name, keyword, url_template, icon) in built_ins {
            conn.execute(
                "INSERT OR IGNORE INTO quicklinks (id, name, keyword, url_template, icon, built_in)
                 VALUES (?1, ?2, ?3, ?4, ?5, 1)",
                params![id, name, keyword, url_template, icon],
            )?;
        }

        Ok(())
    }

    // -------------------------------------------------------------------------
    // Frecency
    // -------------------------------------------------------------------------

    pub fn record_use(&self, item_id: &str, provider_id: &str) -> Result<(), DbError> {
        let now = Utc::now().timestamp();
        self.record_use_at(item_id, provider_id, now)
    }

    pub fn record_use_at(
        &self,
        item_id: &str,
        provider_id: &str,
        timestamp: i64,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO frecency (item_id, provider_id, use_count, last_used, pinned)
             VALUES (?1, ?2, 1, ?3, 0)
             ON CONFLICT(item_id) DO UPDATE SET
                provider_id = excluded.provider_id,
                use_count = frecency.use_count + 1,
                last_used = excluded.last_used",
            params![item_id, provider_id, timestamp],
        )?;
        Ok(())
    }

    pub fn set_pinned(
        &self,
        item_id: &str,
        provider_id: &str,
        pinned: bool,
    ) -> Result<(), DbError> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO frecency (item_id, provider_id, use_count, last_used, pinned)
             VALUES (?1, ?2, 0, ?3, ?4)
             ON CONFLICT(item_id) DO UPDATE SET
                pinned = excluded.pinned",
            params![item_id, provider_id, now, if pinned { 1 } else { 0 }],
        )?;
        Ok(())
    }

    pub fn toggle_pinned(&self, item_id: &str, provider_id: &str) -> Result<bool, DbError> {
        let now = Utc::now().timestamp();
        let conn = self.conn.lock();
        let current: Option<i64> = conn
            .query_row(
                "SELECT pinned FROM frecency WHERE item_id = ?1",
                params![item_id],
                |row| row.get(0),
            )
            .optional()?;
        let new_pinned = current.unwrap_or(0) == 0;
        conn.execute(
            "INSERT INTO frecency (item_id, provider_id, use_count, last_used, pinned)
             VALUES (?1, ?2, 0, ?3, ?4)
             ON CONFLICT(item_id) DO UPDATE SET
                pinned = excluded.pinned",
            params![item_id, provider_id, now, if new_pinned { 1 } else { 0 }],
        )?;
        Ok(new_pinned)
    }

    pub fn get_frecency_map(&self) -> Result<HashMap<String, FrecencyRecord>, DbError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT item_id, provider_id, use_count, last_used, pinned FROM frecency",
        )?;
        let rows = stmt.query_map([], |row| {
            Ok(FrecencyRecord {
                item_id: row.get(0)?,
                provider_id: row.get(1)?,
                use_count: row.get(2)?,
                last_used: row.get(3)?,
                pinned: row.get::<_, i64>(4)? != 0,
            })
        })?;

        let mut map = HashMap::new();
        for rec in rows {
            let rec = rec?;
            map.insert(rec.item_id.clone(), rec);
        }
        Ok(map)
    }

    /// Computes exponential decay frecency: `count * exp(-0.05 * days_since_last_use)`.
    pub fn compute_frecency_score(use_count: i64, last_used_unix: i64, now_unix: i64) -> f64 {
        if use_count <= 0 {
            return 0.0;
        }
        let elapsed_secs = (now_unix - last_used_unix).max(0) as f64;
        let days = elapsed_secs / 86_400.0;
        (use_count as f64) * (-0.05 * days).exp()
    }

    // -------------------------------------------------------------------------
    // Clipboard History
    // -------------------------------------------------------------------------

    /// Inserts or deduplicates a clipboard item (bumping timestamp on duplicate hash)
    /// and evicts oldest unpinned entries beyond `max_items`.
    /// Returns `(row_id, evicted_image_paths)`.
    pub fn insert_clipboard_item(
        &self,
        content_type: &str,
        text_content: Option<&str>,
        image_path: Option<&str>,
        content_hash: &str,
        source_app: Option<&str>,
        max_items: usize,
    ) -> Result<(i64, Vec<String>), DbError> {
        let now = Utc::now().timestamp_millis();
        self.insert_clipboard_item_at(
            content_type,
            text_content,
            image_path,
            content_hash,
            source_app,
            max_items,
            now,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn insert_clipboard_item_at(
        &self,
        content_type: &str,
        text_content: Option<&str>,
        image_path: Option<&str>,
        content_hash: &str,
        source_app: Option<&str>,
        max_items: usize,
        created_at: i64,
    ) -> Result<(i64, Vec<String>), DbError> {
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO clipboard_history
                (content_type, text_content, image_path, content_hash, source_app, pinned, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, 0, ?6)
             ON CONFLICT(content_hash) DO UPDATE SET
                created_at = excluded.created_at,
                source_app = COALESCE(excluded.source_app, clipboard_history.source_app),
                text_content = COALESCE(excluded.text_content, clipboard_history.text_content),
                image_path = COALESCE(excluded.image_path, clipboard_history.image_path)",
            params![
                content_type,
                text_content,
                image_path,
                content_hash,
                source_app,
                created_at
            ],
        )?;

        let id: i64 = conn.query_row(
            "SELECT id FROM clipboard_history WHERE content_hash = ?1",
            params![content_hash],
            |row| row.get(0),
        )?;

        let mut evicted_images = Vec::new();
        if max_items > 0 {
            let total_unpinned: i64 = conn.query_row(
                "SELECT COUNT(*) FROM clipboard_history WHERE pinned = 0",
                [],
                |row| row.get(0),
            )?;
            if total_unpinned as usize > max_items {
                let overflow = total_unpinned as usize - max_items;
                let mut stmt = conn.prepare(
                    "SELECT id, image_path FROM clipboard_history
                     WHERE pinned = 0
                     ORDER BY created_at ASC, id ASC
                     LIMIT ?1",
                )?;
                let to_delete: Vec<(i64, Option<String>)> = stmt
                    .query_map(params![overflow as i64], |row| Ok((row.get(0)?, row.get(1)?)))?
                    .collect::<Result<Vec<_>, _>>()?;
                drop(stmt);

                for (del_id, img) in to_delete {
                    conn.execute("DELETE FROM clipboard_history WHERE id = ?1", params![del_id])?;
                    if let Some(p) = img {
                        evicted_images.push(p);
                    }
                }
            }
        }

        Ok((id, evicted_images))
    }

    pub fn list_clipboard_items(
        &self,
        query: Option<&str>,
        filter: Option<&str>,
        limit: usize,
    ) -> Result<Vec<ClipboardRow>, DbError> {
        let conn = self.conn.lock();
        let query_str = query.unwrap_or("").trim();
        let filter_str = filter.unwrap_or("all").to_lowercase();
        let cap = if limit == 0 { 100 } else { limit } as i64;

        let mut sql = String::from(
            "SELECT id, content_type, text_content, image_path, content_hash, source_app, pinned, created_at
             FROM clipboard_history WHERE 1=1",
        );

        match filter_str.as_str() {
            "text" => sql.push_str(" AND content_type IN ('text', 'color')"),
            "image" | "images" => sql.push_str(" AND content_type = 'image'"),
            "pinned" => sql.push_str(" AND pinned = 1"),
            _ => {}
        }

        let like_pattern = if !query_str.is_empty() {
            sql.push_str(
                " AND (LOWER(COALESCE(text_content, '')) LIKE ?1 OR LOWER(COALESCE(source_app, '')) LIKE ?1)",
            );
            Some(format!("%{}%", query_str.to_lowercase()))
        } else {
            None
        };

        sql.push_str(" ORDER BY pinned DESC, created_at DESC, id DESC LIMIT ");
        sql.push_str(&cap.to_string());

        let mut stmt = conn.prepare(&sql)?;
        let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<ClipboardRow> {
            Ok(ClipboardRow {
                id: row.get(0)?,
                content_type: row.get(1)?,
                text_content: row.get(2)?,
                image_path: row.get(3)?,
                content_hash: row.get(4)?,
                source_app: row.get(5)?,
                pinned: row.get::<_, i64>(6)? != 0,
                created_at: row.get(7)?,
            })
        };

        let rows = if let Some(pat) = like_pattern {
            stmt.query_map(params![pat], map_row)?
                .collect::<Result<Vec<_>, _>>()?
        } else {
            stmt.query_map([], map_row)?
                .collect::<Result<Vec<_>, _>>()?
        };

        Ok(rows)
    }

    pub fn get_clipboard_item(&self, id: i64) -> Result<Option<ClipboardRow>, DbError> {
        let conn = self.conn.lock();
        let row = conn
            .query_row(
                "SELECT id, content_type, text_content, image_path, content_hash, source_app, pinned, created_at
                 FROM clipboard_history WHERE id = ?1",
                params![id],
                |row| {
                    Ok(ClipboardRow {
                        id: row.get(0)?,
                        content_type: row.get(1)?,
                        text_content: row.get(2)?,
                        image_path: row.get(3)?,
                        content_hash: row.get(4)?,
                        source_app: row.get(5)?,
                        pinned: row.get::<_, i64>(6)? != 0,
                        created_at: row.get(7)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn toggle_clipboard_pin(&self, id: i64) -> Result<bool, DbError> {
        let conn = self.conn.lock();
        let current: Option<i64> = conn
            .query_row(
                "SELECT pinned FROM clipboard_history WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?;
        let new_pinned = match current {
            Some(v) => v == 0,
            None => return Ok(false),
        };
        conn.execute(
            "UPDATE clipboard_history SET pinned = ?1 WHERE id = ?2",
            params![if new_pinned { 1 } else { 0 }, id],
        )?;
        Ok(new_pinned)
    }

    pub fn delete_clipboard_item(&self, id: i64) -> Result<Option<String>, DbError> {
        let conn = self.conn.lock();
        let img: Option<String> = conn
            .query_row(
                "SELECT image_path FROM clipboard_history WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()?
            .flatten();
        conn.execute("DELETE FROM clipboard_history WHERE id = ?1", params![id])?;
        Ok(img)
    }

    pub fn clear_unpinned_clipboard(&self) -> Result<Vec<String>, DbError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT image_path FROM clipboard_history WHERE pinned = 0 AND image_path IS NOT NULL",
        )?;
        let images: Vec<String> = stmt
            .query_map([], |row| row.get(0))?
            .collect::<Result<Vec<_>, _>>()?;
        drop(stmt);
        conn.execute("DELETE FROM clipboard_history WHERE pinned = 0", [])?;
        Ok(images)
    }

    // -------------------------------------------------------------------------
    // Quicklinks
    // -------------------------------------------------------------------------

    pub fn list_quicklinks(&self) -> Result<Vec<Quicklink>, DbError> {
        let conn = self.conn.lock();
        let mut stmt = conn.prepare(
            "SELECT id, name, keyword, url_template, icon, built_in
             FROM quicklinks
             ORDER BY built_in ASC, name ASC",
        )?;
        let links = stmt
            .query_map([], |row| {
                Ok(Quicklink {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    keyword: row.get(2)?,
                    url_template: row.get(3)?,
                    icon: row.get(4)?,
                    built_in: row.get::<_, i64>(5)? != 0,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(links)
    }

    pub fn upsert_quicklink(&self, link: &Quicklink) -> Result<(), DbError> {
        let conn = self.conn.lock();
        let keyword = link.keyword.trim().to_lowercase();
        let id = if link.id.trim().is_empty() {
            format!("ql-{}", uuid::Uuid::new_v4())
        } else {
            link.id.clone()
        };
        conn.execute(
            "INSERT INTO quicklinks (id, name, keyword, url_template, icon, built_in)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)
             ON CONFLICT(id) DO UPDATE SET
                name = excluded.name,
                keyword = excluded.keyword,
                url_template = excluded.url_template,
                icon = excluded.icon",
            params![
                id,
                link.name.trim(),
                keyword,
                link.url_template.trim(),
                link.icon,
                if link.built_in { 1 } else { 0 }
            ],
        )?;
        Ok(())
    }

    pub fn delete_quicklink(&self, id: &str) -> Result<bool, DbError> {
        let conn = self.conn.lock();
        let affected = conn.execute("DELETE FROM quicklinks WHERE id = ?1", params![id])?;
        Ok(affected > 0)
    }

    // -------------------------------------------------------------------------
    // Settings
    // -------------------------------------------------------------------------

    pub fn load_settings(&self) -> AppSettings {
        let conn = self.conn.lock();
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()
            .ok()
            .flatten();

        match raw {
            Some(json) => serde_json::from_str::<AppSettings>(&json).unwrap_or_default(),
            None => AppSettings::default(),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), DbError> {
        let json = serde_json::to_string(settings)?;
        let conn = self.conn.lock();
        conn.execute(
            "INSERT INTO settings (key, value_json) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![json],
        )?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migrations_seed_builtin_quicklinks() {
        let db = Database::open_in_memory().expect("in-memory db");
        let links = db.list_quicklinks().expect("list quicklinks");
        let keywords: Vec<&str> = links.iter().map(|l| l.keyword.as_str()).collect();
        for expected in ["g", "gh", "yt", "mdn", "rs", "npm", "wiki"] {
            assert!(
                keywords.contains(&expected),
                "missing seeded bang: {expected}"
            );
        }
        assert!(links.iter().all(|l| l.built_in));
    }

    #[test]
    fn frecency_upsert_decay_and_pin() {
        let db = Database::open_in_memory().expect("in-memory db");
        let now = 1_700_000_000;
        let ten_days_ago = now - 10 * 86_400;

        db.record_use_at("app:code", "apps", now).unwrap();
        db.record_use_at("app:code", "apps", now).unwrap();
        db.record_use_at("app:old", "apps", ten_days_ago).unwrap();
        db.record_use_at("app:old", "apps", ten_days_ago).unwrap();

        let map = db.get_frecency_map().unwrap();
        assert_eq!(map["app:code"].use_count, 2);
        assert_eq!(map["app:old"].use_count, 2);

        let recent_score =
            Database::compute_frecency_score(map["app:code"].use_count, map["app:code"].last_used, now);
        let old_score =
            Database::compute_frecency_score(map["app:old"].use_count, map["app:old"].last_used, now);
        assert!(recent_score > old_score);
        assert!((recent_score - 2.0).abs() < 1e-6);
        assert!((old_score - 2.0 * (-0.5_f64).exp()).abs() < 1e-6);

        let pinned = db.toggle_pinned("app:old", "apps").unwrap();
        assert!(pinned);
        let map2 = db.get_frecency_map().unwrap();
        assert!(map2["app:old"].pinned);
    }

    #[test]
    fn clipboard_dedup_pin_and_eviction_cap() {
        let db = Database::open_in_memory().expect("in-memory db");
        let (id1, ev1) = db
            .insert_clipboard_item_at("text", Some("first"), None, "h1", Some("Code.exe"), 3, 100)
            .unwrap();
        assert!(ev1.is_empty());

        let (_id2, _) = db
            .insert_clipboard_item_at("text", Some("second"), None, "h2", Some("Code.exe"), 3, 200)
            .unwrap();
        let (_id3, _) = db
            .insert_clipboard_item_at("text", Some("third"), None, "h3", Some("Chrome.exe"), 3, 300)
            .unwrap();

        // Duplicate h1 should bump to top without creating a 4th item
        let (dup_id, ev_dup) = db
            .insert_clipboard_item_at("text", Some("first"), None, "h1", Some("Notepad.exe"), 3, 400)
            .unwrap();
        assert_eq!(dup_id, id1);
        assert!(ev_dup.is_empty());

        let items = db.list_clipboard_items(None, None, 10).unwrap();
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].content_hash, "h1");

        // Pin oldest (h2), then add h4 and h5 -> unpinned h3 should be evicted, pinned h2 kept!
        let h2_id = items.iter().find(|i| i.content_hash == "h2").unwrap().id;
        assert!(db.toggle_clipboard_pin(h2_id).unwrap());

        let (_id4, _) = db
            .insert_clipboard_item_at("image", None, Some("C:\\img4.png"), "h4", None, 2, 500)
            .unwrap();
        let (_id5, ev5) = db
            .insert_clipboard_item_at("text", Some("fifth"), None, "h5", None, 2, 600)
            .unwrap();
        assert!(ev5.is_empty());

        let remaining = db.list_clipboard_items(None, None, 10).unwrap();
        // 1 pinned (h2) + 2 unpinned (h5, h4) = 3 rows
        assert_eq!(remaining.len(), 3);
        assert_eq!(remaining[0].content_hash, "h2");
        assert!(remaining[0].pinned);

        let cleared_imgs = db.clear_unpinned_clipboard().unwrap();
        assert_eq!(cleared_imgs, vec!["C:\\img4.png".to_string()]);
        let after_clear = db.list_clipboard_items(None, None, 10).unwrap();
        assert_eq!(after_clear.len(), 1);
        assert_eq!(after_clear[0].content_hash, "h2");
    }

    #[test]
    fn quicklinks_and_settings_crud() {
        let db = Database::open_in_memory().expect("in-memory db");
        let custom = Quicklink {
            id: "ql-docs".to_string(),
            name: "Rust Docs".to_string(),
            keyword: "docs".to_string(),
            url_template: "https://docs.rs/releases/search?query={query}".to_string(),
            icon: Some("book".to_string()),
            built_in: false,
        };
        db.upsert_quicklink(&custom).unwrap();
        let links = db.list_quicklinks().unwrap();
        assert!(links.iter().any(|l| l.id == "ql-docs" && l.keyword == "docs"));

        assert!(db.delete_quicklink("ql-docs").unwrap());
        assert!(!db.delete_quicklink("ql-docs").unwrap());

        let mut settings = db.load_settings();
        assert_eq!(settings.hotkey, "Alt+Space");
        settings.hotkey = "Ctrl+Space".to_string();
        settings.theme = "dark".to_string();
        db.save_settings(&settings).unwrap();

        let reloaded = db.load_settings();
        assert_eq!(reloaded.hotkey, "Ctrl+Space");
        assert_eq!(reloaded.theme, "dark");
    }
}
