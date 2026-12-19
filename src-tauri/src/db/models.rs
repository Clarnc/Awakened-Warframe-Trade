use thiserror::Error;

use crate::market::CachedItem;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub price_check_hotkey: String,
    pub debug_mode: bool,
    pub debug_capture_border: bool,
    pub debug_show_raw_ocr: bool,
    pub debug_show_diagnostics: bool,
    pub exclude_overlay_from_capture: bool,
    pub use_paddle_ocr: bool,
    pub ingame_notifications: bool,
    pub adaptive_wfm_status: bool,
    pub auto_sync_trades: bool,
    pub sma_price_offset: i32,
    pub sma_pretty_rounding: bool,
    pub auto_bump_enabled: bool,
    pub auto_bump_mode: String,
    pub auto_bump_raise_to_next: bool,
    pub relic_reward_overlay: bool,
    pub hide_to_tray: bool,
    pub start_with_windows: bool,
    pub afk_check_enabled: bool,
    pub afk_timeout_minutes: u32,
    pub dnd_mode: bool,
    pub theme: String,
    pub custom_theme_bg: String,
    pub custom_theme_accent: String,
    pub manual_wfm_status: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            price_check_hotkey: "Alt+D".to_string(),
            debug_mode: false,
            debug_capture_border: false,
            debug_show_raw_ocr: false,
            debug_show_diagnostics: false,
            exclude_overlay_from_capture: false,
            use_paddle_ocr: true,
            ingame_notifications: true,
            adaptive_wfm_status: false,
            auto_sync_trades: true,
            sma_price_offset: 0,
            sma_pretty_rounding: false,
            auto_bump_enabled: false,
            auto_bump_mode: "undercut".to_string(),
            auto_bump_raise_to_next: true,
            relic_reward_overlay: true,
            hide_to_tray: false,
            start_with_windows: false,
            afk_check_enabled: false,
            afk_timeout_minutes: 5,
            dnd_mode: false,
            theme: "obsidian".to_string(),
            custom_theme_bg: "#131316".to_string(),
            custom_theme_accent: "#eceef4".to_string(),
            manual_wfm_status: String::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TradeHistoryItem {
    pub name: String,
    pub quantity: u32,
    #[serde(default)]
    pub rank: Option<u32>,
    #[serde(default)]
    pub subtype: Option<String>,
    #[serde(default)]
    pub item_slug: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TradeHistoryEntry {
    pub id: i64,
    pub item_slug: String,
    pub item_name: String,
    pub trade_type: String,
    pub platinum: i64,
    pub quantity: u32,
    pub counterpart: Option<String>,
    pub traded_at: String,
    pub offered_items: Vec<TradeHistoryItem>,
    pub received_items: Vec<TradeHistoryItem>,
    pub source: String,
    pub wfm_synced: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DmHistoryEntry {
    pub nickname: String,
    pub source: String,
    pub last_updated: String,
    pub is_favorite: bool,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RelicRewardMatch {
    pub slug: String,
    pub name: String,
    pub ducats: Option<u32>,
    pub vaulted: Option<bool>,
    pub thumb: Option<String>,
    pub is_forma: bool,
    pub center_x: f64,
    pub score: f64,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OcrMatchOutcome {
    pub untradable_name: Option<String>,
    pub untradable_reason: Option<String>,
    pub matches: Vec<CachedItem>,
}

#[derive(Debug, Error)]
pub enum CacheError {
    #[error("SQLite error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("Serialization error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}
