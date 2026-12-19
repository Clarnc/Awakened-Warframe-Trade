use chrono::Utc;
use rusqlite::params;

use super::cache::ItemCache;
use super::models::{CacheError, DmHistoryEntry, TradeHistoryEntry, TradeHistoryItem};

impl ItemCache {
    pub fn record_dm_history(
        &self,
        nickname: &str,
        source: &str,
        last_updated: &str,
    ) -> Result<(), CacheError> {
        let trimmed = nickname.trim();
        if trimmed.is_empty() {
            return Ok(());
        }
        let lower = trimmed.to_lowercase();
        let ts = if last_updated.trim().is_empty() {
            Utc::now().to_rfc3339()
        } else {
            last_updated.trim().to_string()
        };
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        conn.execute(
            "INSERT INTO dm_history (nickname_lower, source, nickname, last_updated)
             VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(nickname_lower, source) DO UPDATE SET
               nickname = excluded.nickname,
               last_updated = CASE
                 WHEN excluded.last_updated > dm_history.last_updated THEN excluded.last_updated
                 ELSE dm_history.last_updated
               END",
            params![lower, source, trimmed, ts],
        )?;
        Ok(())
    }

    pub fn list_dm_history(&self, limit: usize) -> Result<Vec<DmHistoryEntry>, CacheError> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare_cached(
            "SELECT h.nickname, h.source, h.last_updated,
                    CASE WHEN f.nickname_lower IS NOT NULL THEN 1 ELSE 0 END AS is_fav
             FROM dm_history h
             LEFT JOIN dm_favorites f ON f.nickname_lower = h.nickname_lower
             ORDER BY h.last_updated DESC
             LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit.clamp(1, 500) as i64], |row| {
            let fav_int: i32 = row.get(3)?;
            Ok(DmHistoryEntry {
                nickname: row.get(0)?,
                source: row.get(1)?,
                last_updated: row.get(2)?,
                is_favorite: fav_int != 0,
            })
        })?;
        Ok(rows.flatten().collect())
    }

    pub fn list_favorite_dm_contacts(&self) -> Result<Vec<String>, CacheError> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare_cached(
            "SELECT nickname_lower FROM dm_favorites ORDER BY added_at DESC",
        )?;
        let rows = stmt.query_map([], |row| row.get::<_, String>(0))?;
        Ok(rows.flatten().collect())
    }

    pub fn toggle_favorite_dm_contact(&self, nickname: &str) -> Result<bool, CacheError> {
        let trimmed = nickname.trim();
        if trimmed.is_empty() {
            return Ok(false);
        }
        let lower = trimmed.to_lowercase();
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let exists: bool = conn
            .query_row(
                "SELECT 1 FROM dm_favorites WHERE nickname_lower = ?1",
                params![&lower],
                |_| Ok(true),
            )
            .unwrap_or(false);
        if exists {
            conn.execute(
                "DELETE FROM dm_favorites WHERE nickname_lower = ?1",
                params![&lower],
            )?;
            Ok(false)
        } else {
            conn.execute(
                "INSERT INTO dm_favorites (nickname_lower, nickname, added_at)
                 VALUES (?1, ?2, ?3)",
                params![&lower, trimmed, Utc::now().to_rfc3339()],
            )?;
            Ok(true)
        }
    }

    pub fn insert_trade_history(
        &self,
        item_slug: &str,
        item_name: &str,
        trade_type: &str,
        platinum: i64,
        quantity: u32,
        counterpart: Option<&str>,
        offered_items: &[TradeHistoryItem],
        received_items: &[TradeHistoryItem],
        source: &str,
        wfm_synced: bool,
    ) -> Result<TradeHistoryEntry, CacheError> {
        let traded_at = Utc::now().to_rfc3339();
        let offered_json = serde_json::to_string(offered_items)?;
        let received_json = serde_json::to_string(received_items)?;
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        conn.execute(
            "INSERT INTO trade_history
                (item_slug, item_name, trade_type, platinum, quantity, counterpart, traded_at, offered_json, received_json, source, wfm_synced)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                item_slug,
                item_name,
                trade_type,
                platinum,
                quantity as i64,
                counterpart,
                &traded_at,
                &offered_json,
                &received_json,
                source,
                if wfm_synced { 1i64 } else { 0i64 },
            ],
        )?;
        let id = conn.last_insert_rowid();
        Ok(TradeHistoryEntry {
            id,
            item_slug: item_slug.to_string(),
            item_name: item_name.to_string(),
            trade_type: trade_type.to_string(),
            platinum,
            quantity,
            counterpart: counterpart.map(|s| s.to_string()),
            traded_at,
            offered_items: offered_items.to_vec(),
            received_items: received_items.to_vec(),
            source: source.to_string(),
            wfm_synced,
        })
    }

    pub fn update_trade_history_synced(&self, id: i64, wfm_synced: bool) -> Result<(), CacheError> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        conn.execute(
            "UPDATE trade_history SET wfm_synced = ?1 WHERE id = ?2",
            params![if wfm_synced { 1i64 } else { 0i64 }, id],
        )?;
        Ok(())
    }

    pub fn list_trade_history(&self, limit: usize) -> Result<Vec<TradeHistoryEntry>, CacheError> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare_cached(
            "SELECT id, item_slug, item_name, trade_type, platinum, quantity, counterpart, traded_at, offered_json, received_json, source, wfm_synced
             FROM trade_history
             ORDER BY id DESC
             LIMIT ?1",
        )?;
        let rows = stmt
            .query_map(params![limit as i64], |row| {
                let offered_str: Option<String> = row.get(8)?;
                let received_str: Option<String> = row.get(9)?;
                let offered_items: Vec<TradeHistoryItem> = offered_str
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_default();
                let received_items: Vec<TradeHistoryItem> = received_str
                    .and_then(|s| serde_json::from_str(&s).ok())
                    .unwrap_or_default();
                Ok(TradeHistoryEntry {
                    id: row.get(0)?,
                    item_slug: row.get(1)?,
                    item_name: row.get(2)?,
                    trade_type: row.get(3)?,
                    platinum: row.get(4)?,
                    quantity: row.get::<_, i64>(5)?.max(1) as u32,
                    counterpart: row.get(6)?,
                    traded_at: row.get(7)?,
                    offered_items,
                    received_items,
                    source: row.get::<_, Option<String>>(10)?.unwrap_or_else(|| "manual".into()),
                    wfm_synced: row.get::<_, Option<i64>>(11)?.unwrap_or(0) != 0,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        Ok(rows)
    }

    pub fn delete_trade_history(&self, id: i64) -> Result<(), CacheError> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        conn.execute("DELETE FROM trade_history WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_trade_history(&self) -> Result<(), CacheError> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        conn.execute("DELETE FROM trade_history", [])?;
        Ok(())
    }
}
