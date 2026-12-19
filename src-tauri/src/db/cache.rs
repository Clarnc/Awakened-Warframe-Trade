use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, RwLock};

use chrono::Utc;
use rusqlite::{params, Connection};
use strsim::jaro_winkler;

use crate::market::{
    CacheStatus, CachedItem, CachedRivenAttribute, CachedRivenWeapon, MarketItem, WfcdMod,
};

pub use super::models::{
    AppSettings, CacheError, DmHistoryEntry, OcrMatchOutcome, RelicRewardMatch, TradeHistoryEntry,
    TradeHistoryItem,
};

pub(super) fn clean_ocr_text(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == ' ' || c == '&' || c == '-' || c == '\'' {
                c
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn contains_word_boundary(haystack: &str, needle: &str) -> bool {
    if let Some(idx) = haystack.find(needle) {
        let before_ok = idx == 0 || haystack.as_bytes()[idx - 1] == b' ';
        let after_idx = idx + needle.len();
        let after_ok = after_idx == haystack.len() || haystack.as_bytes()[after_idx] == b' ';
        before_ok && after_ok
    } else {
        false
    }
}

const FINGERPRINT_STOPWORDS: &[&str] = &[
    "the", "and", "for", "per", "with", "from", "into", "that", "this", "are", "all", "can",
    "has", "have", "your", "when", "while", "until",
];

/// Produces a rank-independent word fingerprint from mod stat text by stripping `<TAGS>`,
/// numeric values (`+120%`, `12s`, `5x`), punctuation, and common stopwords.
pub(super) fn normalize_stat_fingerprint(raw: &str) -> String {
    // Strip inline <TAGS> like <DT_BLAST> or <LOWER_IS_BETTER>
    let mut no_tags = String::with_capacity(raw.len());
    let mut in_tag = false;
    for ch in raw.chars() {
        match ch {
            '<' => {
                in_tag = true;
                no_tags.push(' ');
            }
            '>' => {
                in_tag = false;
                no_tags.push(' ');
            }
            _ if !in_tag => no_tags.push(ch),
            _ => {}
        }
    }

    let mut seen: HashSet<String> = HashSet::new();
    let mut words: Vec<String> = Vec::new();

    for token in no_tags.split(|c: char| !c.is_alphabetic()) {
        if token.len() < 3 {
            continue;
        }
        let lower = token.to_ascii_lowercase();
        if FINGERPRINT_STOPWORDS.contains(&lower.as_str()) {
            continue;
        }
        if seen.insert(lower.clone()) {
            words.push(lower);
        }
    }

    words.join(" ")
}

pub(super) fn compat_matches(card_cat: &str, mod_compat: &str) -> i8 {
    if card_cat.is_empty() || mod_compat.is_empty() {
        return 0;
    }
    if card_cat == mod_compat {
        return 1;
    }
    // Warframe displays "PISTOL" on cards while WFCD sometimes uses "SECONDARY" (and vice versa)
    let is_sec = |s: &str| matches!(s, "PISTOL" | "SECONDARY");
    let is_pri = |s: &str| matches!(s, "PRIMARY" | "RIFLE" | "SHOTGUN" | "SNIPER" | "BOW");
    if is_sec(card_cat) && is_sec(mod_compat) {
        return 1;
    }
    if (card_cat == "PRIMARY" && is_pri(mod_compat))
        || (mod_compat == "PRIMARY" && is_pri(card_cat))
    {
        return 1;
    }
    -1
}

pub use super::tooltip_extract::{extract_cropped_tooltip_top_title, extract_inventory_tooltip_title};

pub struct ItemCache {
    pub(super) conn: Mutex<Connection>,
    pub(super) auth_file_path: PathBuf,
    pub(super) riven_weapons_mem: RwLock<Option<Vec<CachedRivenWeapon>>>,
    pub(super) riven_attrs_mem: RwLock<Option<Vec<CachedRivenAttribute>>>,
}

impl ItemCache {
    pub fn open(db_path: &Path) -> Result<Self, CacheError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let conn = Connection::open(db_path)?;
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        conn.pragma_update(None, "temp_store", "MEMORY")?;
        conn.pragma_update(None, "cache_size", -16000)?;

        conn.execute_batch(
            "
            CREATE TABLE IF NOT EXISTS items (
                id          TEXT PRIMARY KEY,
                slug        TEXT NOT NULL UNIQUE,
                name        TEXT NOT NULL,
                name_lower  TEXT NOT NULL,
                tags_json   TEXT NOT NULL,
                ducats      INTEGER,
                max_rank    INTEGER,
                vaulted     INTEGER,
                trading_tax INTEGER,
                thumb       TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_items_name_lower ON items(name_lower);
            CREATE INDEX IF NOT EXISTS idx_items_slug ON items(slug);

            CREATE TABLE IF NOT EXISTS sync_meta (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS trade_history (
                id          INTEGER PRIMARY KEY AUTOINCREMENT,
                item_slug   TEXT NOT NULL,
                item_name   TEXT NOT NULL,
                trade_type  TEXT NOT NULL, -- 'buy' or 'sell'
                platinum    INTEGER NOT NULL,
                quantity    INTEGER NOT NULL DEFAULT 1,
                counterpart TEXT,
                traded_at   TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS auth_session (
                id           INTEGER PRIMARY KEY CHECK (id = 1),
                token        TEXT NOT NULL,
                user_json    TEXT NOT NULL,
                saved_at     TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS riven_weapons (
                id               TEXT PRIMARY KEY,
                slug             TEXT NOT NULL UNIQUE,
                name             TEXT NOT NULL,
                name_lower       TEXT NOT NULL,
                riven_type       TEXT,
                disposition      REAL,
                req_mastery_rank INTEGER,
                thumb            TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_riven_weapons_name ON riven_weapons(name_lower);

            CREATE TABLE IF NOT EXISTS riven_attributes (
                id            TEXT PRIMARY KEY,
                slug          TEXT NOT NULL UNIQUE,
                name          TEXT NOT NULL,
                attr_group    TEXT,
                positive_only INTEGER NOT NULL DEFAULT 0,
                negative_only INTEGER NOT NULL DEFAULT 0,
                unit          TEXT,
                prefix        TEXT,
                suffix        TEXT
            );

            CREATE TABLE IF NOT EXISTS warframe_mods (
                unique_name      TEXT PRIMARY KEY,
                name             TEXT NOT NULL,
                name_lower       TEXT NOT NULL,
                compat_name      TEXT,
                tradable         INTEGER NOT NULL DEFAULT 0,
                stat_fingerprint TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_warframe_mods_name ON warframe_mods(name_lower);

            CREATE TABLE IF NOT EXISTS app_settings (
                key   TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS dm_favorites (
                nickname_lower TEXT PRIMARY KEY,
                nickname       TEXT NOT NULL,
                added_at       TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS dm_history (
                nickname_lower TEXT NOT NULL,
                source         TEXT NOT NULL,
                nickname       TEXT NOT NULL,
                last_updated   TEXT NOT NULL,
                PRIMARY KEY (nickname_lower, source)
            );
            CREATE INDEX IF NOT EXISTS idx_dm_history_updated ON dm_history(last_updated DESC);
            ",
        )?;

        // Safe schema migration for existing SQLite databases created before prefix/suffix or rich trade columns
        let _ = conn.execute("ALTER TABLE riven_attributes ADD COLUMN prefix TEXT", []);
        let _ = conn.execute("ALTER TABLE riven_attributes ADD COLUMN suffix TEXT", []);
        let _ = conn.execute("ALTER TABLE trade_history ADD COLUMN offered_json TEXT", []);
        let _ = conn.execute("ALTER TABLE trade_history ADD COLUMN received_json TEXT", []);
        let _ = conn.execute("ALTER TABLE trade_history ADD COLUMN source TEXT NOT NULL DEFAULT 'manual'", []);
        let _ = conn.execute("ALTER TABLE trade_history ADD COLUMN wfm_synced INTEGER NOT NULL DEFAULT 0", []);

        let auth_file_path = db_path.with_file_name("auth_session.json");
        Ok(Self {
            conn: Mutex::new(conn),
            auth_file_path,
            riven_weapons_mem: RwLock::new(None),
            riven_attrs_mem: RwLock::new(None),
        })
    }

    /// Flushes SQLite WAL changes directly into the main database file (safe before app exit).
    pub fn checkpoint(&self) {
        if let Ok(conn) = self.conn.lock() {
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
    }

    /// Replaces the local item catalog inside a single fast SQLite transaction.
    pub fn upsert_items(&self, items: &[MarketItem], lang: &str) -> Result<usize, CacheError> {
        let mut conn = self.conn.lock().expect("SQLite mutex poisoned");
        let tx = conn.transaction()?;

        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO items (id, slug, name, name_lower, tags_json, ducats, max_rank, vaulted, trading_tax, thumb)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)
                 ON CONFLICT(id) DO UPDATE SET
                   slug = excluded.slug,
                   name = excluded.name,
                   name_lower = excluded.name_lower,
                   tags_json = excluded.tags_json,
                   ducats = excluded.ducats,
                   max_rank = excluded.max_rank,
                   vaulted = excluded.vaulted,
                   trading_tax = excluded.trading_tax,
                   thumb = excluded.thumb",
            )?;

            for item in items {
                let name = item.display_name(lang);
                let name_lower = name.to_lowercase();
                let tags_json = serde_json::to_string(&item.tags)?;
                let thumb = item.thumb_url(lang);
                let vaulted = item.vaulted.map(|v| if v { 1 } else { 0 });

                stmt.execute(params![
                    item.id,
                    item.slug,
                    name,
                    name_lower,
                    tags_json,
                    item.ducats,
                    item.max_rank,
                    vaulted,
                    item.trading_tax,
                    thumb,
                ])?;
            }
        }

        let now = Utc::now().to_rfc3339();
        tx.execute(
            "INSERT INTO sync_meta (key, value) VALUES ('items_last_synced', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![now],
        )?;

        tx.commit()?;
        Ok(items.len())
    }

    pub fn status(&self) -> Result<CacheStatus, CacheError> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let item_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM items", [], |row| row.get(0))?;
        let mod_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM warframe_mods", [], |row| row.get(0))?;
        let last_synced_at: Option<String> = conn
            .query_row(
                "SELECT value FROM sync_meta WHERE key = 'items_last_synced'",
                [],
                |row| row.get(0),
            )
            .ok();

        Ok(CacheStatus {
            item_count: item_count.max(0) as usize,
            mod_count: mod_count.max(0) as usize,
            last_synced_at,
        })
    }

    /// Upserts the full WFCD Warframe mod database (tradable + untradable) with rank-independent
    /// stat fingerprints so OCR can identify mods from their descriptions even if the title is occluded.
    pub fn upsert_wfcd_mods(&self, mods: &[WfcdMod]) -> Result<usize, CacheError> {
        let mut conn = self.conn.lock().expect("SQLite mutex poisoned");
        let tx = conn.transaction()?;

        let mut inserted = 0usize;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO warframe_mods (unique_name, name, name_lower, compat_name, tradable, stat_fingerprint)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(unique_name) DO UPDATE SET
                   name = excluded.name,
                   name_lower = excluded.name_lower,
                   compat_name = excluded.compat_name,
                   tradable = excluded.tradable,
                   stat_fingerprint = excluded.stat_fingerprint",
            )?;

            for m in mods {
                let trimmed_name = m.name.trim();
                if trimmed_name.is_empty() || m.unique_name.contains("/PVP/") {
                    continue;
                }
                // Build rank-independent stat fingerprint from the max-rank stats (or description)
                let raw_stats = if let Some(last) = m.level_stats.last() {
                    last.stats.join(" ")
                } else {
                    m.description.clone().unwrap_or_default()
                };
                let fingerprint = normalize_stat_fingerprint(&raw_stats);
                if fingerprint.is_empty() && m.compat_name.is_none() {
                    continue;
                }

                let compat = m
                    .compat_name
                    .as_ref()
                    .map(|c| c.trim().to_uppercase())
                    .filter(|c| !c.is_empty());

                stmt.execute(params![
                    m.unique_name,
                    trimmed_name,
                    trimmed_name.to_lowercase(),
                    compat,
                    if m.tradable { 1 } else { 0 },
                    fingerprint,
                ])?;
                inserted += 1;
            }
        }

        tx.commit()?;
        Ok(inserted)
    }

    /// Hybrid substring + Jaro-Winkler fuzzy search (handles both manual typing and noisy OCR).
    pub fn search_items(&self, query: &str, limit: usize) -> Result<Vec<CachedItem>, CacheError> {
        let normalized = query.trim().to_lowercase();
        if normalized.is_empty() {
            return Ok(Vec::new());
        }

        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare_cached(
            "SELECT id, slug, name, name_lower, tags_json, ducats, max_rank, vaulted, trading_tax, thumb
             FROM items",
        )?;

        let mut scored: Vec<CachedItem> = stmt
            .query_map([], |row| {
                let tags_json: String = row.get(4)?;
                let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
                let vaulted_int: Option<i32> = row.get(7)?;
                Ok((
                    CachedItem {
                        id: row.get(0)?,
                        slug: row.get(1)?,
                        name: row.get(2)?,
                        tags,
                        ducats: row.get(5)?,
                        max_rank: row.get(6)?,
                        vaulted: vaulted_int.map(|v| v != 0),
                        trading_tax: row.get(8)?,
                        thumb: row.get(9)?,
                        score: 0.0,
                    },
                    row.get::<_, String>(3)?,
                ))
            })?
            .filter_map(Result::ok)
            .filter_map(|(mut item, name_lower)| {
                let score = if name_lower == normalized {
                    1.0
                } else if name_lower.starts_with(&normalized) {
                    0.96
                } else if name_lower.contains(&normalized) {
                    0.90
                } else {
                    jaro_winkler(&normalized, &name_lower)
                };

                if score >= 0.68 {
                    item.score = score;
                    Some(item)
                } else {
                    None
                }
            })
            .collect();

        scored.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.name.len().cmp(&b.name.len()))
        });
        scored.truncate(limit);
        Ok(scored)
    }

    /// Looks up a single tradable Warframe.market item by exact case-insensitive name.
    pub fn get_item_by_name_lower(&self, name_lower: &str) -> Result<Option<CachedItem>, CacheError> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let item = conn
            .query_row(
                "SELECT id, slug, name, tags_json, ducats, max_rank, vaulted, trading_tax, thumb
                 FROM items
                 WHERE name_lower = ?1
                 LIMIT 1",
                params![name_lower],
                |row| {
                    let tags_json: String = row.get(3)?;
                    let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
                    let vaulted_int: Option<i32> = row.get(6)?;
                    Ok(CachedItem {
                        id: row.get(0)?,
                        slug: row.get(1)?,
                        name: row.get(2)?,
                        tags,
                        ducats: row.get(4)?,
                        max_rank: row.get(5)?,
                        vaulted: vaulted_int.map(|v| v != 0),
                        trading_tax: row.get(7)?,
                        thumb: row.get(8)?,
                        score: 1.0,
                    })
                },
            )
            .ok();
        Ok(item)
    }

    /// Identifies a hovered mod card against the full WFCD Warframe mod database (`warframe_mods`)
    /// by fusing its column-isolated title, rank-independent stat fingerprint (F1 overlap),
    /// Fast batch lookup of cached items by their Warframe.market item IDs.
    pub fn get_items_by_ids(&self, ids: &[String]) -> Result<HashMap<String, CachedItem>, CacheError> {
        let mut map = HashMap::new();
        if ids.is_empty() {
            return Ok(map);
        }

        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare_cached(
            "SELECT id, slug, name, tags_json, ducats, max_rank, vaulted, trading_tax, thumb
             FROM items
             WHERE id = ?1",
        )?;

        for id in ids {
            if map.contains_key(id) {
                continue;
            }
            let item = stmt
                .query_row(params![id], |row| {
                    let tags_json: String = row.get(3)?;
                    let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
                    let vaulted_int: Option<i32> = row.get(6)?;
                    Ok(CachedItem {
                        id: row.get(0)?,
                        slug: row.get(1)?,
                        name: row.get(2)?,
                        tags,
                        ducats: row.get(4)?,
                        max_rank: row.get(5)?,
                        vaulted: vaulted_int.map(|v| v != 0),
                        trading_tax: row.get(7)?,
                        thumb: row.get(8)?,
                        score: 1.0,
                    })
                })
                .ok();
            if let Some(found) = item {
                map.insert(id.clone(), found);
            }
        }

        Ok(map)
    }

    /// Resolves an exact (or normalized) item name from Warframe's `EE.log` against our cached WFM items.
    pub fn find_item_by_exact_name(&self, raw_name: &str) -> Option<CachedItem> {
        let cleaned = raw_name.trim().to_lowercase();
        if cleaned.is_empty() {
            return None;
        }
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let try_lookup = |candidate: &str| -> Option<CachedItem> {
            let mut stmt = conn
                .prepare_cached(
                    "SELECT id, slug, name, tags_json, ducats, max_rank, vaulted, trading_tax, thumb
                     FROM items WHERE name_lower = ?1 LIMIT 1",
                )
                .ok()?;
            stmt.query_row(params![candidate], |row| {
                let tags_json: String = row.get(3)?;
                let tags: Vec<String> = serde_json::from_str(&tags_json).unwrap_or_default();
                let vaulted_int: Option<i64> = row.get(6)?;
                Ok(CachedItem {
                    id: row.get(0)?,
                    slug: row.get(1)?,
                    name: row.get(2)?,
                    tags,
                    ducats: row.get(4)?,
                    max_rank: row.get(5)?,
                    vaulted: vaulted_int.map(|v| v != 0),
                    trading_tax: row.get(7)?,
                    thumb: row.get(8)?,
                    score: 1.0,
                })
            })
            .ok()
        };

        if let Some(hit) = try_lookup(&cleaned) {
            return Some(hit);
        }
        // Warframe EE.log prints `"Akarius Prime Link"` or `"Mesa Prime Systems Blueprint"`,
        // while WFM sometimes omits/includes `"Blueprint"` or `"Relic"`.
        if let Some(stripped) = cleaned.strip_suffix(" blueprint") {
            if let Some(hit) = try_lookup(stripped.trim()) {
                return Some(hit);
            }
        } else {
            let with_bp = format!("{cleaned} blueprint");
            if let Some(hit) = try_lookup(&with_bp) {
                return Some(hit);
            }
        }
        None
    }

}
