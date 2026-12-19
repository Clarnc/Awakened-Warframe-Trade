use rusqlite::params;

use super::cache::ItemCache;
use super::models::{AppSettings, CacheError};

fn bool_str(v: bool) -> &'static str {
    if v { "true" } else { "false" }
}

impl ItemCache {
    pub fn load_app_settings(&self) -> Result<AppSettings, CacheError> {
        let conn = self.conn.lock().expect("SQLite mutex poisoned");
        let mut settings = AppSettings::default();
        let mut stmt = conn.prepare_cached("SELECT key, value FROM app_settings")?;
        let rows = stmt.query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?;
        for row in rows.flatten() {
            let is_true = row.1 == "true" || row.1 == "1";
            match row.0.as_str() {
                "price_check_hotkey" if !row.1.trim().is_empty() => settings.price_check_hotkey = row.1,
                "debug_mode" => settings.debug_mode = is_true,
                "debug_capture_border" => settings.debug_capture_border = is_true,
                "debug_show_raw_ocr" => settings.debug_show_raw_ocr = is_true,
                "debug_show_diagnostics" => settings.debug_show_diagnostics = is_true,
                "exclude_overlay_from_capture_v2" => settings.exclude_overlay_from_capture = is_true,
                "use_paddle_ocr" => settings.use_paddle_ocr = true,
                "ingame_notifications" => settings.ingame_notifications = is_true,
                "adaptive_wfm_status" => settings.adaptive_wfm_status = is_true,
                "auto_sync_trades" => settings.auto_sync_trades = is_true,
                "sma_price_offset" => {
                    if let Ok(v) = row.1.trim().parse::<i32>() {
                        settings.sma_price_offset = v.clamp(-500, 500);
                    }
                }
                "sma_pretty_rounding" => settings.sma_pretty_rounding = is_true,
                "auto_bump_enabled" => settings.auto_bump_enabled = is_true,
                "auto_bump_mode" => {
                    let m = row.1.trim().to_lowercase();
                    if m == "sma" || m == "undercut" {
                        settings.auto_bump_mode = m;
                    }
                }
                "auto_bump_raise_to_next" => settings.auto_bump_raise_to_next = is_true,
                "relic_reward_overlay" => settings.relic_reward_overlay = is_true,
                "hide_to_tray" => settings.hide_to_tray = is_true,
                "start_with_windows" => settings.start_with_windows = is_true,
                "afk_check_enabled" => settings.afk_check_enabled = is_true,
                "afk_timeout_minutes" => {
                    if let Ok(v) = row.1.trim().parse::<u32>() {
                        settings.afk_timeout_minutes = v.clamp(1, 120);
                    }
                }
                "dnd_mode" => settings.dnd_mode = is_true,
                "theme" => {
                    let t = row.1.trim().to_lowercase();
                    if t == "antigravity" {
                        settings.theme = "obsidian".to_string();
                    } else if matches!(
                        t.as_str(),
                        "obsidian" | "orokin" | "void" | "corpus" | "light" | "custom"
                    ) {
                        settings.theme = t;
                    }
                }
                "custom_theme_bg" => {
                    let hex = row.1.trim();
                    if hex.len() == 7 && hex.starts_with('#') {
                        settings.custom_theme_bg = hex.to_lowercase();
                    }
                }
                "custom_theme_accent" => {
                    let hex = row.1.trim();
                    if hex.len() == 7 && hex.starts_with('#') {
                        settings.custom_theme_accent = hex.to_lowercase();
                    }
                }
                "manual_wfm_status" => {
                    let s = row.1.trim().to_lowercase();
                    if matches!(s.as_str(), "" | "ingame" | "online" | "invisible") {
                        settings.manual_wfm_status = s;
                    }
                }
                _ => {}
            }
        }
        Ok(settings)
    }

    pub fn save_app_settings(&self, settings: &AppSettings) -> Result<(), CacheError> {
        let mut conn = self.conn.lock().expect("SQLite mutex poisoned");
        let tx = conn.transaction()?;
        {
            let mut stmt = tx.prepare_cached(
                "INSERT INTO app_settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            )?;
            let pairs: [(&str, String); 25] = [
                ("price_check_hotkey", settings.price_check_hotkey.clone()),
                ("debug_mode", bool_str(settings.debug_mode).into()),
                ("debug_capture_border", bool_str(settings.debug_capture_border).into()),
                ("debug_show_raw_ocr", bool_str(settings.debug_show_raw_ocr).into()),
                ("debug_show_diagnostics", bool_str(settings.debug_show_diagnostics).into()),
                (
                    "exclude_overlay_from_capture_v2",
                    bool_str(settings.exclude_overlay_from_capture).into(),
                ),
                ("use_paddle_ocr", bool_str(settings.use_paddle_ocr).into()),
                ("ingame_notifications", bool_str(settings.ingame_notifications).into()),
                ("adaptive_wfm_status", bool_str(settings.adaptive_wfm_status).into()),
                ("auto_sync_trades", bool_str(settings.auto_sync_trades).into()),
                ("sma_price_offset", settings.sma_price_offset.to_string()),
                ("sma_pretty_rounding", bool_str(settings.sma_pretty_rounding).into()),
                ("auto_bump_enabled", bool_str(settings.auto_bump_enabled).into()),
                ("auto_bump_mode", settings.auto_bump_mode.clone()),
                ("auto_bump_raise_to_next", bool_str(settings.auto_bump_raise_to_next).into()),
                ("relic_reward_overlay", bool_str(settings.relic_reward_overlay).into()),
                ("hide_to_tray", bool_str(settings.hide_to_tray).into()),
                ("start_with_windows", bool_str(settings.start_with_windows).into()),
                ("afk_check_enabled", bool_str(settings.afk_check_enabled).into()),
                ("afk_timeout_minutes", settings.afk_timeout_minutes.to_string()),
                ("dnd_mode", bool_str(settings.dnd_mode).into()),
                ("theme", settings.theme.clone()),
                ("custom_theme_bg", settings.custom_theme_bg.clone()),
                ("custom_theme_accent", settings.custom_theme_accent.clone()),
                ("manual_wfm_status", settings.manual_wfm_status.clone()),
            ];
            for (k, v) in pairs {
                stmt.execute(params![k, v])?;
            }
        }
        tx.commit()?;
        Ok(())
    }
}
