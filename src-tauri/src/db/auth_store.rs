use chrono::Utc;
use rusqlite::params;

use crate::market::AuthSession;

use super::cache::ItemCache;
use super::models::CacheError;

impl ItemCache {
    pub fn save_auth_session(&self, session: &AuthSession) -> Result<(), CacheError> {
        {
            let conn = self.conn.lock().expect("SQLite mutex poisoned");
            let user_json = serde_json::to_string(&session.user)?;
            let now = Utc::now().to_rfc3339();
            conn.execute(
                "INSERT INTO auth_session (id, token, user_json, saved_at) VALUES (1, ?1, ?2, ?3)
                 ON CONFLICT(id) DO UPDATE SET
                   token = excluded.token,
                   user_json = excluded.user_json,
                   saved_at = excluded.saved_at",
                params![session.token, user_json, now],
            )?;
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }

        if let Ok(json) = serde_json::to_string(session) {
            let tmp = self.auth_file_path.with_extension("json.tmp");
            if std::fs::write(&tmp, json.as_bytes()).is_ok() {
                let _ = std::fs::remove_file(&self.auth_file_path);
                if std::fs::rename(&tmp, &self.auth_file_path).is_err() {
                    let _ = std::fs::write(&self.auth_file_path, json.as_bytes());
                    let _ = std::fs::remove_file(&tmp);
                }
            } else {
                let _ = std::fs::write(&self.auth_file_path, json.as_bytes());
            }
        }
        Ok(())
    }

    pub fn load_auth_session(&self) -> Result<Option<AuthSession>, CacheError> {
        let db_res: Result<Option<AuthSession>, CacheError> = (|| {
            let conn = self.conn.lock().expect("SQLite mutex poisoned");
            let mut stmt = conn.prepare("SELECT token, user_json FROM auth_session WHERE id = 1")?;
            let mut rows = stmt.query([])?;
            if let Some(row) = rows.next()? {
                let token: String = row.get(0)?;
                let user_json: String = row.get(1)?;
                Ok(serde_json::from_str(&user_json)
                    .ok()
                    .map(|user| AuthSession { token, user }))
            } else {
                Ok(None)
            }
        })();

        if let Ok(Some(session)) = db_res {
            return Ok(Some(session));
        }
        if let Err(ref err) = db_res {
            tracing::warn!("SQLite load_auth_session failed, trying JSON fallback: {err}");
        }

        if let Ok(raw) = std::fs::read_to_string(&self.auth_file_path) {
            if let Ok(session) = serde_json::from_str::<AuthSession>(&raw) {
                let _ = self.save_auth_session(&session);
                return Ok(Some(session));
            }
        }

        db_res
    }

    pub fn clear_auth_session(&self) -> Result<(), CacheError> {
        {
            let conn = self.conn.lock().expect("SQLite mutex poisoned");
            conn.execute("DELETE FROM auth_session WHERE id = 1", [])?;
            let _ = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);");
        }
        let _ = std::fs::remove_file(&self.auth_file_path);
        Ok(())
    }
}
