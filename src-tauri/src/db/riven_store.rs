use rusqlite::params;

use crate::market::{CachedRivenAttribute, CachedRivenWeapon, RivenAttribute, RivenWeapon};

use super::cache::ItemCache;
use super::models::CacheError;

impl ItemCache {
    pub fn upsert_riven_weapons(
        &self,
        weapons: &[RivenWeapon],
        lang: &str,
    ) -> Result<usize, CacheError> {
        let mut conn = self.conn.lock().expect("SQLite mutex poisoned");
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO riven_weapons (id, slug, name, name_lower, riven_type, disposition, req_mastery_rank, thumb)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET
                   slug = excluded.slug,
                   name = excluded.name,
                   name_lower = excluded.name_lower,
                   riven_type = excluded.riven_type,
                   disposition = excluded.disposition,
                   req_mastery_rank = excluded.req_mastery_rank,
                   thumb = excluded.thumb",
            )?;
            for w in weapons {
                let name = w.display_name(lang);
                let name_lower = name.to_lowercase();
                let thumb = w.thumb_url(lang);
                let group_norm = w
                    .group
                    .as_deref()
                    .map(|g| g.trim().to_lowercase().replace(['-', '_'], ""));
                let effective_riven_type = if group_norm.as_deref() == Some("archgun") {
                    Some("archgun".to_string())
                } else {
                    w.riven_type.clone()
                };
                stmt.execute(params![
                    w.id,
                    w.slug,
                    name,
                    name_lower,
                    effective_riven_type,
                    w.disposition,
                    w.req_mastery_rank,
                    thumb,
                ])?;
            }
        }
        tx.commit()?;
        if let Ok(mut guard) = self.riven_weapons_mem.write() {
            *guard = None;
        }
        Ok(weapons.len())
    }

    pub fn upsert_riven_attributes(
        &self,
        attrs: &[RivenAttribute],
        lang: &str,
    ) -> Result<usize, CacheError> {
        let mut conn = self.conn.lock().expect("SQLite mutex poisoned");
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO riven_attributes (id, slug, name, attr_group, positive_only, negative_only, unit, prefix, suffix)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(id) DO UPDATE SET
                   slug = excluded.slug,
                   name = excluded.name,
                   attr_group = excluded.attr_group,
                   positive_only = excluded.positive_only,
                   negative_only = excluded.negative_only,
                   unit = excluded.unit,
                   prefix = excluded.prefix,
                   suffix = excluded.suffix",
            )?;
            for a in attrs {
                let name = a.display_name(lang);
                let prefix = a.prefix(lang);
                let suffix = a.suffix(lang);
                stmt.execute(params![
                    a.id,
                    a.slug,
                    name,
                    a.group,
                    if a.positive_only.unwrap_or(false) { 1 } else { 0 },
                    if a.negative_only.unwrap_or(false) { 1 } else { 0 },
                    a.unit,
                    prefix,
                    suffix,
                ])?;
            }
        }
        tx.commit()?;
        if let Ok(mut guard) = self.riven_attrs_mem.write() {
            *guard = None;
        }
        Ok(attrs.len())
    }

    pub fn list_riven_weapons(&self) -> Result<Vec<CachedRivenWeapon>, CacheError> {
        if let Ok(guard) = self.riven_weapons_mem.read() {
            if let Some(ref cached) = *guard {
                return Ok(cached.clone());
            }
        }
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare_cached(
            "SELECT id, slug, name, riven_type, disposition, req_mastery_rank, thumb
             FROM riven_weapons
             ORDER BY name ASC",
        )?;
        let rows: Vec<CachedRivenWeapon> = stmt
            .query_map([], |row| {
                Ok(CachedRivenWeapon {
                    id: row.get(0)?,
                    slug: row.get(1)?,
                    name: row.get(2)?,
                    riven_type: row.get(3)?,
                    disposition: row.get(4)?,
                    req_mastery_rank: row.get(5)?,
                    thumb: row.get(6)?,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        if !rows.is_empty() {
            if let Ok(mut guard) = self.riven_weapons_mem.write() {
                *guard = Some(rows.clone());
            }
        }
        Ok(rows)
    }

    pub fn list_riven_attributes(&self) -> Result<Vec<CachedRivenAttribute>, CacheError> {
        if let Ok(guard) = self.riven_attrs_mem.read() {
            if let Some(ref cached) = *guard {
                return Ok(cached.clone());
            }
        }
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut stmt = conn.prepare_cached(
            "SELECT id, slug, name, attr_group, positive_only, negative_only, unit, prefix, suffix
             FROM riven_attributes
             ORDER BY name ASC",
        )?;
        let rows: Vec<CachedRivenAttribute> = stmt
            .query_map([], |row| {
                Ok(CachedRivenAttribute {
                    id: row.get(0)?,
                    slug: row.get(1)?,
                    name: row.get(2)?,
                    group: row.get(3)?,
                    positive_only: row.get::<_, i32>(4)? != 0,
                    negative_only: row.get::<_, i32>(5)? != 0,
                    unit: row.get(6)?,
                    prefix: row.get(7)?,
                    suffix: row.get(8)?,
                })
            })?
            .filter_map(Result::ok)
            .collect();
        if !rows.is_empty() {
            if let Ok(mut guard) = self.riven_attrs_mem.write() {
                *guard = Some(rows.clone());
            }
        }
        Ok(rows)
    }
}
