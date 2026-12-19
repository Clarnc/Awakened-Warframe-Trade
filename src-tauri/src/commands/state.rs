use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri_plugin_global_shortcut::Shortcut;

use crate::db::{AppSettings, ItemCache};
use crate::ee_log::GamePresenceState;
use crate::market::{AuthSession, ItemSalesSummary, MarketClient, WfmStatusManager};
use crate::ocr::PaddleOcrManager;

use super::relic::RelicOverlayPayload;
/// Handles to native system-tray `CheckMenuItem` entries so toggling settings from either
/// the Dashboard UI or the tray popup stays bidirectionally synchronized.
pub struct TrayMenuHandles {
    pub notifications: tauri::menu::CheckMenuItem<tauri::Wry>,
    pub afk_check: tauri::menu::CheckMenuItem<tauri::Wry>,
    pub dnd: tauri::menu::CheckMenuItem<tauri::Wry>,
    pub adaptive: tauri::menu::CheckMenuItem<tauri::Wry>,
    pub hide_to_tray: tauri::menu::CheckMenuItem<tauri::Wry>,
}

pub struct AppState {
    pub market: Arc<MarketClient>,
    pub cache: Arc<ItemCache>,
    pub settings: Arc<Mutex<AppSettings>>,
    pub presence: Arc<Mutex<GamePresenceState>>,
    pub ws_status: Arc<WfmStatusManager>,
    pub paddle_ocr: Arc<PaddleOcrManager>,
    pub cached_auth: Mutex<Option<AuthSession>>,
    pub active_shortcut: Mutex<Shortcut>,
    pub overlay_shown_at: Mutex<Option<std::time::Instant>>,
    pub overlay_show_seq: AtomicU64,
    pub overlay_scanning: AtomicBool,
    pub overlay_scan_started_at: Mutex<Option<Instant>>,
    pub overlay_scan_tx: tokio::sync::mpsc::Sender<()>,
    pub last_hotkey_ms: AtomicU64,
    pub exiting: AtomicBool,
    pub tray_menu: Mutex<Option<TrayMenuHandles>>,
    pub latest_relic_payload: Mutex<Option<RelicOverlayPayload>>,
    pub relic_overlay_seq: AtomicU64,
    pub relic_screen_active: AtomicBool,
    pub last_relic_trigger_at: Mutex<Option<Instant>>,
    pub last_own_relic_reward: Mutex<Option<(Instant, String)>>,
    pub sma_cache: Mutex<HashMap<String, (Instant, ItemSalesSummary)>>,
    pub tessdata_dir: PathBuf,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnvironmentInfo {
    pub os: &'static str,
    pub ee_log_path: Option<String>,
    pub ee_log_exists: bool,
}
