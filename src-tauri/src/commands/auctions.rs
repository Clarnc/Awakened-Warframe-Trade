use tauri::State;

use crate::market::{
    CachedRivenAttribute, CachedRivenWeapon, CreateRivenAuctionRequest, LichWeapon, MarketAuction,
    SearchLichAuctionsQuery, SearchRivenAuctionsQuery, UpdateAuctionRequest,
};

use super::state::AppState;
#[tauri::command]
pub async fn set_all_auctions_visibility(
    visible: bool,
    state: State<'_, AppState>,
) -> Result<Vec<MarketAuction>, String> {
    let session = state
        .cache
        .load_auth_session()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Sign in to update your auctions".to_string())?;
    let user_slug = session
        .user
        .slug
        .unwrap_or_else(|| session.user.ingame_name.to_lowercase().replace(' ', "_"));

    let mut auctions = state
        .market
        .fetch_user_auctions(&user_slug)
        .await
        .map_err(|e| e.to_string())?;

    for idx in 0..auctions.len() {
        if auctions[idx].closed == Some(true) {
            continue;
        }
        let cur_vis = auctions[idx].visible != Some(false);
        if cur_vis == visible {
            continue;
        }
        let req = UpdateAuctionRequest {
            starting_price: auctions[idx].starting_price,
            buyout_price: auctions[idx].buyout_price,
            minimal_reputation: auctions[idx].minimal_reputation,
            visible: Some(visible),
            note: auctions[idx].note.clone().unwrap_or_default(),
        };
        if let Ok(updated) = state.market.update_auction(&auctions[idx].id, &req).await {
            auctions[idx] = updated;
        }
    }
    Ok(auctions)
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RivenCatalog {
    pub weapons: Vec<CachedRivenWeapon>,
    pub attributes: Vec<CachedRivenAttribute>,
}

#[tauri::command]
pub async fn sync_riven_catalog(state: State<'_, AppState>) -> Result<RivenCatalog, String> {
    let weapons = state
        .market
        .fetch_riven_weapons()
        .await
        .map_err(|e| e.to_string())?;
    let attrs = state
        .market
        .fetch_riven_attributes()
        .await
        .map_err(|e| e.to_string())?;

    state
        .cache
        .upsert_riven_weapons(&weapons, "en")
        .map_err(|e| e.to_string())?;
    state
        .cache
        .upsert_riven_attributes(&attrs, "en")
        .map_err(|e| e.to_string())?;

    Ok(RivenCatalog {
        weapons: state
            .cache
            .list_riven_weapons()
            .map_err(|e| e.to_string())?,
        attributes: state
            .cache
            .list_riven_attributes()
            .map_err(|e| e.to_string())?,
    })
}

#[tauri::command]
pub async fn get_riven_catalog(state: State<'_, AppState>) -> Result<RivenCatalog, String> {
    let weapons = state
        .cache
        .list_riven_weapons()
        .map_err(|e| e.to_string())?;
    let attributes = state
        .cache
        .list_riven_attributes()
        .map_err(|e| e.to_string())?;

    if weapons.is_empty() || attributes.is_empty() {
        return sync_riven_catalog(state).await;
    }

    Ok(RivenCatalog {
        weapons,
        attributes,
    })
}

#[tauri::command]
pub async fn get_my_auctions(state: State<'_, AppState>) -> Result<Vec<MarketAuction>, String> {
    let session = state
        .cache
        .load_auth_session()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Sign in to view your auctions".to_string())?;

    let user_slug = session
        .user
        .slug
        .unwrap_or_else(|| session.user.ingame_name.to_lowercase().replace(' ', "_"));

    state
        .market
        .fetch_user_auctions(&user_slug)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_riven_auctions(
    query: SearchRivenAuctionsQuery,
    state: State<'_, AppState>,
) -> Result<Vec<MarketAuction>, String> {
    state
        .market
        .search_riven_auctions(&query)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn create_riven_auction(
    request: CreateRivenAuctionRequest,
    state: State<'_, AppState>,
) -> Result<MarketAuction, String> {
    state
        .market
        .create_riven_auction(&request)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn update_auction(
    auction_id: String,
    request: UpdateAuctionRequest,
    state: State<'_, AppState>,
) -> Result<MarketAuction, String> {
    state
        .market
        .update_auction(&auction_id, &request)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn close_auction(
    auction_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .market
        .close_auction(&auction_id)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn get_lich_weapons(
    auction_type: String,
    state: State<'_, AppState>,
) -> Result<Vec<LichWeapon>, String> {
    state
        .market
        .fetch_lich_weapons(&auction_type)
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn search_lich_auctions(
    query: SearchLichAuctionsQuery,
    state: State<'_, AppState>,
) -> Result<Vec<MarketAuction>, String> {
    state
        .market
        .search_lich_auctions(&query)
        .await
        .map_err(|e| e.to_string())
}