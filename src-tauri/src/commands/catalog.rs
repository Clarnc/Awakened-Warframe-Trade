use chrono::Utc;
use tauri::{AppHandle, Emitter, State};

use crate::db::ItemCache;
use crate::ee_log::IngameWhisperEvent;
use crate::market::{CacheStatus, CachedItem, ItemSalesSummary, MarketOrder, TopOrders};
use crate::platform;

use super::state::{AppState, EnvironmentInfo};
#[tauri::command]
pub async fn sync_items(state: State<'_, AppState>) -> Result<CacheStatus, String> {
    let (items_res, mods_res) = tokio::join!(
        state.market.fetch_all_items(),
        state.market.fetch_wfcd_mods()
    );

    let items = items_res.map_err(|e| e.to_string())?;
    state
        .cache
        .upsert_items(&items, "en")
        .map_err(|e| e.to_string())?;

    if let Ok(mods) = mods_res {
        let _ = state.cache.upsert_wfcd_mods(&mods);
    }

    state.cache.status().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_cache_status(state: State<'_, AppState>) -> Result<CacheStatus, String> {
    state.cache.status().map_err(|e| e.to_string())
}

#[tauri::command]
pub fn search_items(
    query: String,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<CachedItem>, String> {
    state
        .cache
        .search_items(&query, limit.unwrap_or(20))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_top_orders(
    slug: String,
    rank: Option<u32>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<TopOrders, String> {
    if let Some(lim) = limit {
        if lim > 5 {
            return state
                .market
                .fetch_item_orders_grouped(&slug, rank, lim)
                .await
                .map_err(|e| e.to_string());
        }
    }
    state
        .market
        .fetch_top_orders(&slug, rank)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_item_sales_summary(
    slug: String,
    rank: Option<u32>,
    state: State<'_, AppState>,
) -> Result<ItemSalesSummary, String> {
    state
        .market
        .fetch_item_sales_summary(&slug, rank)
        .await
        .map_err(|e| e.to_string())
}

pub fn enrich_orders_with_cache(orders: &mut [MarketOrder], cache: &ItemCache) {
    let ids: Vec<String> = orders
        .iter()
        .filter_map(|o| o.item_id.clone())
        .collect();
    if let Ok(items) = cache.get_items_by_ids(&ids) {
        for order in orders.iter_mut() {
            if let Some(ref id) = order.item_id {
                order.item = items.get(id).cloned();
            }
        }
    }
}

#[tauri::command]
pub async fn get_user_orders(
    user_slug: String,
    state: State<'_, AppState>,
) -> Result<Vec<MarketOrder>, String> {
    let mut orders = state
        .market
        .fetch_user_orders(&user_slug)
        .await
        .map_err(|e| e.to_string())?;
    enrich_orders_with_cache(&mut orders, &state.cache);
    Ok(orders)
}

#[tauri::command]
pub fn trigger_test_whisper(app: AppHandle) -> Result<(), String> {
    let payload = IngameWhisperEvent {
        id: format!("test-{}", Utc::now().timestamp_millis()),
        sender: "TestTenno".into(),
        message: "Hi! I want to buy: Heated Charge (rank 5) for 4 platinum. (warframe.market)"
            .into(),
        timestamp: Utc::now().to_rfc3339(),
    };
    crate::ee_log::send_native_whisper_notification(&app, &payload.sender, &payload.message);
    app.emit("eelog:whisper", &payload)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_environment_info() -> EnvironmentInfo {
    let path = platform::default_ee_log_path();
    let ee_log_exists = path.as_ref().map(|p| p.exists()).unwrap_or(false);
    EnvironmentInfo {
        os: std::env::consts::OS,
        ee_log_path: path.map(|p| p.to_string_lossy().into_owned()),
        ee_log_exists,
    }
}
