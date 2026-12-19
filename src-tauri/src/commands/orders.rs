use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::{ItemCache, TradeHistoryEntry, TradeHistoryItem};
use crate::market::{
    CreateOrderRequest, ItemSalesSummary, MarketClient, MarketOrder, TopOrders, UpdateOrderRequest,
};

use super::catalog::enrich_orders_with_cache;
use super::state::AppState;
#[tauri::command]
pub async fn get_my_orders(state: State<'_, AppState>) -> Result<Vec<MarketOrder>, String> {
    let mut orders = state
        .market
        .fetch_my_orders()
        .await
        .map_err(|e| e.to_string())?;
    enrich_orders_with_cache(&mut orders, &state.cache);
    Ok(orders)
}

#[tauri::command]
pub async fn create_order(
    request: CreateOrderRequest,
    state: State<'_, AppState>,
) -> Result<MarketOrder, String> {
    let mut order = state
        .market
        .create_order(&request)
        .await
        .map_err(|e| e.to_string())?;
    enrich_orders_with_cache(std::slice::from_mut(&mut order), &state.cache);
    Ok(order)
}

#[tauri::command]
pub async fn update_order(
    order_id: String,
    request: UpdateOrderRequest,
    state: State<'_, AppState>,
) -> Result<MarketOrder, String> {
    let mut order = state
        .market
        .update_order(&order_id, &request)
        .await
        .map_err(|e| e.to_string())?;
    enrich_orders_with_cache(std::slice::from_mut(&mut order), &state.cache);
    Ok(order)
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkOrderChange {
    pub order_id: String,
    pub item_name: String,
    pub order_type: String,
    pub old_platinum: u32,
    pub new_platinum: u32,
    /// `"matched"` (matched an undercutting competitor), `"bumped"` (refreshed at same price), or `"failed"`.
    pub status: String,
    pub error: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkUpdateProgress {
    pub current: usize,
    pub total: usize,
    pub item_name: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BulkUpdateOrdersResult {
    pub total_visible: usize,
    pub updated_count: usize,
    pub matched_count: usize,
    pub bumped_count: usize,
    pub failed_count: usize,
    pub orders: Vec<MarketOrder>,
    pub changes: Vec<BulkOrderChange>,
}

/// Computes the target platinum price for a single order during bulk update.
/// - When `match_undercut == false`: keeps `order.platinum` (refreshes position only).
/// - When `match_undercut == true`: matches the best competing online/in-game order on the same
///   side/rank/subtype if someone undercut (lower sell) or outbid (higher buy) the user; otherwise
///   keeps `order.platinum` to refresh position.
pub fn compute_bulk_update_price(
    order: &MarketOrder,
    competitors: Option<&TopOrders>,
    my_ingame_name: Option<&str>,
    match_undercut: bool,
) -> (u32, bool) {
    compute_bulk_update_price_ex(order, competitors, my_ingame_name, match_undercut, false)
}

/// Extended pricing helper for bulk updates and Auto-Bump.
/// When `raise_to_next_lowest` is true and your order is the sole lowest seller (or sole highest buyer),
/// adjusts your price to match the next competing order so you never undersell/overpay unnecessarily.
pub fn compute_bulk_update_price_ex(
    order: &MarketOrder,
    competitors: Option<&TopOrders>,
    my_ingame_name: Option<&str>,
    match_undercut: bool,
    raise_to_next_lowest: bool,
) -> (u32, bool) {
    if !match_undercut {
        return (order.platinum, false);
    }
    let Some(top) = competitors else {
        return (order.platinum, false);
    };

    let is_self = |o: &MarketOrder| -> bool {
        if o.id == order.id {
            return true;
        }
        if let (Some(me), Some(ref u)) = (my_ingame_name, &o.user) {
            if u.ingame_name.eq_ignore_ascii_case(me) {
                return true;
            }
        }
        false
    };

    let matches_variant = |o: &MarketOrder| -> bool {
        if let Some(r) = order.rank {
            if o.rank != Some(r) {
                return false;
            }
        }
        if let Some(ref sub) = order.subtype {
            if o.subtype.as_deref() != Some(sub.as_str()) {
                return false;
            }
        }
        true
    };

    if order.order_type.eq_ignore_ascii_case("sell") {
        let best_comp = top
            .sell
            .iter()
            .filter(|o| !is_self(o) && matches_variant(o) && o.platinum > 0)
            .map(|o| o.platinum)
            .min();
        if let Some(comp_plat) = best_comp {
            if comp_plat < order.platinum {
                return (comp_plat, true);
            }
            if raise_to_next_lowest && comp_plat > order.platinum {
                return (comp_plat, true);
            }
        }
    } else if order.order_type.eq_ignore_ascii_case("buy") {
        let best_comp = top
            .buy
            .iter()
            .filter(|o| !is_self(o) && matches_variant(o) && o.platinum > 0)
            .map(|o| o.platinum)
            .max();
        if let Some(comp_plat) = best_comp {
            if comp_plat > order.platinum {
                return (comp_plat, true);
            }
            if raise_to_next_lowest && comp_plat < order.platinum {
                return (comp_plat, true);
            }
        }
    }

    (order.platinum, false)
}

/// Rounds a platinum price to the nearest "pretty" multiple of 5 (e.g. 31,32 -> 30; 33,34 -> 35).
/// Preserves small prices `< 5` (clamped to `>= 1`) so cheap junk items stay accurate.
pub fn round_to_perfect_number(price: u32) -> u32 {
    if price < 5 {
        price.max(1)
    } else {
        ((price + 2) / 5) * 5
    }
}

/// Computes a platinum price from Warframe.market's closed-trade Simple Moving Average (SMA)
/// plus a user-configurable platinum adjustment (`sma_offset`, e.g. `-3`, `0`, `+5`),
/// clamped to at least `1` platinum.
pub fn compute_sma_price(
    sales: Option<&ItemSalesSummary>,
    sma_offset: i32,
) -> Option<(u32, f64)> {
    compute_sma_price_with_rounding(sales, sma_offset, false)
}

/// Computes SMA price with optional "Perfect Number" rounding to the nearest multiple of 5.
pub fn compute_sma_price_with_rounding(
    sales: Option<&ItemSalesSummary>,
    sma_offset: i32,
    pretty_rounding: bool,
) -> Option<(u32, f64)> {
    let s = sales?;
    let base = s.moving_avg.or(s.avg_price_24h)?;
    if !base.is_finite() || base <= 0.0 {
        return None;
    }
    let adjusted = (base.round() as i64 + sma_offset as i64).max(1) as u32;
    let final_price = if pretty_rounding {
        round_to_perfect_number(adjusted)
    } else {
        adjusted
    };
    Some((final_price, base))
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestedPriceResult {
    pub platinum: u32,
    pub base_price: f64,
    pub mode: String,
    pub source_label: String,
}

#[tauri::command]
pub async fn suggest_item_price(
    slug: String,
    order_type: String,
    rank: Option<u32>,
    mode: String,
    sma_offset: Option<i32>,
    state: State<'_, AppState>,
) -> Result<SuggestedPriceResult, String> {
    let mode_l = mode.trim().to_lowercase();
    if mode_l == "sma" {
        let (default_offset, pretty_rounding) = {
            let s = state.settings.lock().expect("settings mutex poisoned");
            (s.sma_price_offset, s.sma_pretty_rounding)
        };
        let eff_offset = sma_offset.unwrap_or(default_offset);
        let sales = state
            .market
            .fetch_item_sales_summary(&slug, rank)
            .await
            .map_err(|e| e.to_string())?;
        let Some((platinum, base_price)) =
            compute_sma_price_with_rounding(Some(&sales), eff_offset, pretty_rounding)
        else {
            return Err("No recent closed-trade SMA data found for this item/rank".to_string());
        };
        let offset_label = if eff_offset > 0 {
            format!(" +{eff_offset}p")
        } else if eff_offset < 0 {
            format!(" {eff_offset}p")
        } else {
            String::new()
        };
        return Ok(SuggestedPriceResult {
            platinum,
            base_price,
            mode: "sma".to_string(),
            source_label: format!("SMA {base_price}p{offset_label}"),
        });
    }

    // Default: "undercut" (match lowest competing sell or highest competing buy)
    let my_ingame_name = state
        .cache
        .load_auth_session()
        .ok()
        .flatten()
        .map(|s| s.user.ingame_name);
    let top = state
        .market
        .fetch_top_orders(&slug, rank)
        .await
        .map_err(|e| e.to_string())?;
    let is_self = |o: &MarketOrder| -> bool {
        if let (Some(ref me), Some(ref u)) = (&my_ingame_name, &o.user) {
            u.ingame_name.eq_ignore_ascii_case(me)
        } else {
            false
        }
    };

    if order_type.eq_ignore_ascii_case("buy") {
        let best = top
            .buy
            .iter()
            .filter(|o| !is_self(o) && o.platinum > 0)
            .map(|o| o.platinum)
            .max()
            .ok_or_else(|| "No active online buyers found for this item/rank".to_string())?;
        Ok(SuggestedPriceResult {
            platinum: best,
            base_price: best as f64,
            mode: "undercut".to_string(),
            source_label: format!("Highest buy: {best}p"),
        })
    } else {
        let best = top
            .sell
            .iter()
            .filter(|o| !is_self(o) && o.platinum > 0)
            .map(|o| o.platinum)
            .min()
            .ok_or_else(|| "No active online sellers found for this item/rank".to_string())?;
        Ok(SuggestedPriceResult {
            platinum: best,
            base_price: best as f64,
            mode: "undercut".to_string(),
            source_label: format!("Lowest sell: {best}p"),
        })
    }
}

#[tauri::command]
pub async fn update_all_orders(
    match_undercut: bool,
    pricing_mode: Option<String>,
    sma_offset: Option<i32>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<BulkUpdateOrdersResult, String> {
    let eff_mode = pricing_mode
        .as_deref()
        .map(|m| m.trim().to_lowercase())
        .unwrap_or_else(|| {
            if match_undercut {
                "undercut".to_string()
            } else {
                "bump".to_string()
            }
        });
    let (default_sma_offset, pretty_rounding, raise_to_next) = {
        let s = state.settings.lock().expect("settings mutex poisoned");
        (s.sma_price_offset, s.sma_pretty_rounding, s.auto_bump_raise_to_next)
    };
    let eff_sma_offset = sma_offset.unwrap_or(default_sma_offset);

    let my_ingame_name = state
        .cache
        .load_auth_session()
        .ok()
        .flatten()
        .map(|s| s.user.ingame_name);

    let mut my_orders = state
        .market
        .fetch_my_orders()
        .await
        .map_err(|e| e.to_string())?;
    enrich_orders_with_cache(&mut my_orders, &state.cache);

    let visible_indices: Vec<usize> = my_orders
        .iter()
        .enumerate()
        .filter(|(_, o)| o.visible != Some(false))
        .map(|(i, _)| i)
        .collect();

    let total_visible = visible_indices.len();
    let mut updated_count = 0usize;
    let mut matched_count = 0usize;
    let mut bumped_count = 0usize;
    let mut failed_count = 0usize;
    let mut changes: Vec<BulkOrderChange> = Vec::with_capacity(total_visible);

    for (step, idx) in visible_indices.into_iter().enumerate() {
        let order = my_orders[idx].clone();
        let item_name = order
            .item
            .as_ref()
            .map(|i| i.name.clone())
            .or_else(|| order.item_id.clone())
            .unwrap_or_else(|| order.id.clone());

        let _ = app.emit(
            "orders:bulk-update-progress",
            &BulkUpdateProgress {
                current: step + 1,
                total: total_visible,
                item_name: item_name.clone(),
            },
        );

        let (target_plat, did_match) = if eff_mode == "sma" {
            let sales = if let Some(slug) = order.item.as_ref().map(|i| i.slug.as_str()) {
                state
                    .market
                    .fetch_item_sales_summary(slug, order.rank)
                    .await
                    .ok()
            } else {
                None
            };
            match compute_sma_price_with_rounding(sales.as_ref(), eff_sma_offset, pretty_rounding) {
                Some((sma_plat, _)) => (sma_plat, sma_plat != order.platinum),
                None => (order.platinum, false),
            }
        } else {
            let use_undercut = eff_mode == "undercut";
            let competitors = if use_undercut {
                if let Some(slug) = order.item.as_ref().map(|i| i.slug.as_str()) {
                    state.market.fetch_top_orders(slug, order.rank).await.ok()
                } else {
                    None
                }
            } else {
                None
            };
            compute_bulk_update_price_ex(
                &order,
                competitors.as_ref(),
                my_ingame_name.as_deref(),
                use_undercut,
                raise_to_next,
            )
        };

        let req = UpdateOrderRequest {
            platinum: Some(target_plat),
            quantity: Some(order.quantity),
            rank: order.rank,
            per_trade: None,
            visible: Some(true),
        };

        match state.market.update_order(&order.id, &req).await {
            Ok(mut updated) => {
                enrich_orders_with_cache(std::slice::from_mut(&mut updated), &state.cache);
                if updated.item.is_none() {
                    updated.item = order.item.clone();
                }
                my_orders[idx] = updated;
                updated_count += 1;
                if did_match {
                    matched_count += 1;
                } else {
                    bumped_count += 1;
                }
                changes.push(BulkOrderChange {
                    order_id: order.id,
                    item_name,
                    order_type: order.order_type,
                    old_platinum: order.platinum,
                    new_platinum: target_plat,
                    status: if did_match { "matched" } else { "bumped" }.into(),
                    error: None,
                });
            }
            Err(err) => {
                failed_count += 1;
                changes.push(BulkOrderChange {
                    order_id: order.id,
                    item_name,
                    order_type: order.order_type,
                    old_platinum: order.platinum,
                    new_platinum: order.platinum,
                    status: "failed".into(),
                    error: Some(err.to_string()),
                });
            }
        }
    }

    Ok(BulkUpdateOrdersResult {
        total_visible,
        updated_count,
        matched_count,
        bumped_count,
        failed_count,
        orders: my_orders,
        changes,
    })
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SingleOrderUpdateResult {
    pub order: MarketOrder,
    pub old_platinum: u32,
    pub new_platinum: u32,
    pub matched: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarkOrderSoldResult {
    pub deleted: bool,
    pub remaining_order: Option<MarketOrder>,
    pub trade_entry: TradeHistoryEntry,
}

#[tauri::command]
pub async fn update_single_order(
    order_id: String,
    match_undercut: bool,
    pricing_mode: Option<String>,
    sma_offset: Option<i32>,
    state: State<'_, AppState>,
) -> Result<SingleOrderUpdateResult, String> {
    let eff_mode = pricing_mode
        .as_deref()
        .map(|m| m.trim().to_lowercase())
        .unwrap_or_else(|| {
            if match_undercut {
                "undercut".to_string()
            } else {
                "bump".to_string()
            }
        });
    let (default_sma_offset, pretty_rounding, raise_to_next) = {
        let s = state.settings.lock().expect("settings mutex poisoned");
        (s.sma_price_offset, s.sma_pretty_rounding, s.auto_bump_raise_to_next)
    };
    let eff_sma_offset = sma_offset.unwrap_or(default_sma_offset);

    let my_ingame_name = state
        .cache
        .load_auth_session()
        .ok()
        .flatten()
        .map(|s| s.user.ingame_name);

    let mut my_orders = state
        .market
        .fetch_my_orders()
        .await
        .map_err(|e| e.to_string())?;
    enrich_orders_with_cache(&mut my_orders, &state.cache);

    let order = my_orders
        .into_iter()
        .find(|o| o.id == order_id)
        .ok_or_else(|| "Order not found on Warframe.market".to_string())?;

    let (target_plat, did_match) = if eff_mode == "sma" {
        let slug = order
            .item
            .as_ref()
            .map(|i| i.slug.as_str())
            .ok_or_else(|| "Item metadata not synced yet â€” sync catalog first".to_string())?;
        let sales = state
            .market
            .fetch_item_sales_summary(slug, order.rank)
            .await
            .map_err(|e| e.to_string())?;
        let (sma_plat, _) = compute_sma_price_with_rounding(Some(&sales), eff_sma_offset, pretty_rounding)
            .ok_or_else(|| "No recent SMA statistics available for this item".to_string())?;
        (sma_plat, sma_plat != order.platinum)
    } else {
        let use_undercut = eff_mode == "undercut";
        let competitors = if use_undercut {
            if let Some(slug) = order.item.as_ref().map(|i| i.slug.as_str()) {
                state.market.fetch_top_orders(slug, order.rank).await.ok()
            } else {
                None
            }
        } else {
            None
        };
        compute_bulk_update_price_ex(
            &order,
            competitors.as_ref(),
            my_ingame_name.as_deref(),
            use_undercut,
            raise_to_next,
        )
    };

    let req = UpdateOrderRequest {
        platinum: Some(target_plat),
        quantity: Some(order.quantity),
        rank: order.rank,
        per_trade: None,
        visible: order.visible.or(Some(true)),
    };

    let mut updated = state
        .market
        .update_order(&order.id, &req)
        .await
        .map_err(|e| e.to_string())?;
    enrich_orders_with_cache(std::slice::from_mut(&mut updated), &state.cache);
    if updated.item.is_none() {
        updated.item = order.item.clone();
    }

    Ok(SingleOrderUpdateResult {
        order: updated,
        old_platinum: order.platinum,
        new_platinum: target_plat,
        matched: did_match,
    })
}

/// Helper used by both manual `Sold (-1)` button and automatic `EE.log` trade sync to decrement
/// or close a Warframe.market order by `qty` units.
pub async fn close_or_decrement_wfm_order(
    market: &MarketClient,
    cache: &ItemCache,
    order: &MarketOrder,
    qty: u32,
) -> Result<Option<MarketOrder>, String> {
    let take = qty.max(1);
    let expected_remaining = order.quantity.saturating_sub(take);

    // Prefer WFM v2 `/order/{id}/close` so closed sales register in WFM statistics; fall back
    // gracefully to `PATCH` / `DELETE` if the close route returns an error.
    match market.close_order(&order.id, take).await {
        Ok(Some(mut rem)) if expected_remaining > 0 && rem.quantity == expected_remaining => {
            enrich_orders_with_cache(std::slice::from_mut(&mut rem), cache);
            if rem.item.is_none() {
                rem.item = order.item.clone();
            }
            Ok(Some(rem))
        }
        Ok(_) => {
            if expected_remaining == 0 {
                return Ok(None);
            }
            // WFM v2 `/order/{id}/close` returns a Transaction object rather than the updated
            // order; re-fetch live orders so multi-quantity orders decrement (`x5 -> x4`) instead
            // of disappearing from the UI!
            match market.fetch_my_orders().await {
                Ok(live_orders) => {
                    if let Some(mut live) = live_orders.into_iter().find(|o| o.id == order.id) {
                        if live.quantity == 0 {
                            Ok(None)
                        } else {
                            enrich_orders_with_cache(std::slice::from_mut(&mut live), cache);
                            if live.item.is_none() {
                                live.item = order.item.clone();
                            }
                            Ok(Some(live))
                        }
                    } else {
                        Ok(None)
                    }
                }
                Err(_) => {
                    let mut fallback = order.clone();
                    fallback.quantity = expected_remaining;
                    Ok(Some(fallback))
                }
            }
        }
        Err(_) => {
            if expected_remaining == 0 {
                market
                    .delete_order(&order.id)
                    .await
                    .map_err(|e| e.to_string())?;
                Ok(None)
            } else {
                let req = UpdateOrderRequest {
                    platinum: Some(order.platinum),
                    quantity: Some(expected_remaining),
                    rank: order.rank,
                    per_trade: None,
                    visible: order.visible,
                };
                let mut updated = market
                    .update_order(&order.id, &req)
                    .await
                    .map_err(|e| e.to_string())?;
                enrich_orders_with_cache(std::slice::from_mut(&mut updated), cache);
                if updated.item.is_none() {
                    updated.item = order.item.clone();
                }
                Ok(Some(updated))
            }
        }
    }
}

#[tauri::command]
pub async fn mark_order_sold(
    order_id: String,
    quantity: Option<u32>,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<MarkOrderSoldResult, String> {
    let qty = quantity.unwrap_or(1).max(1);
    let mut my_orders = state
        .market
        .fetch_my_orders()
        .await
        .map_err(|e| e.to_string())?;
    enrich_orders_with_cache(&mut my_orders, &state.cache);

    let order = my_orders
        .into_iter()
        .find(|o| o.id == order_id)
        .ok_or_else(|| "Order not found on Warframe.market".to_string())?;

    let remaining = close_or_decrement_wfm_order(&state.market, &state.cache, &order, qty).await?;

    let item_slug = order
        .item
        .as_ref()
        .map(|i| i.slug.clone())
        .or_else(|| order.item_id.clone())
        .unwrap_or_else(|| order.id.clone());
    let item_name = order
        .item
        .as_ref()
        .map(|i| i.name.clone())
        .unwrap_or_else(|| item_slug.clone());
    let is_sell = order.order_type.eq_ignore_ascii_case("sell");
    let trade_type = if is_sell { "sell" } else { "buy" };
    let total_plat = (order.platinum as i64) * (qty as i64);

    let item_row = TradeHistoryItem {
        name: item_name.clone(),
        quantity: qty,
        rank: order.rank,
        subtype: order.subtype.clone(),
        item_slug: Some(item_slug.clone()),
    };
    let plat_row = TradeHistoryItem {
        name: "Platinum".into(),
        quantity: total_plat.max(0) as u32,
        rank: None,
        subtype: None,
        item_slug: None,
    };
    let (offered, received) = if is_sell {
        (vec![item_row], vec![plat_row])
    } else {
        (vec![plat_row], vec![item_row])
    };

    let trade_entry = state
        .cache
        .insert_trade_history(
            &item_slug,
            &item_name,
            trade_type,
            total_plat,
            qty,
            None,
            &offered,
            &received,
            "manual",
            true,
        )
        .map_err(|e| e.to_string())?;

    let _ = app.emit("eelog:trade", &trade_entry);

    Ok(MarkOrderSoldResult {
        deleted: remaining.is_none(),
        remaining_order: remaining,
        trade_entry,
    })
}

#[tauri::command]
pub async fn set_all_orders_visibility(
    visible: bool,
    state: State<'_, AppState>,
) -> Result<Vec<MarketOrder>, String> {
    let mut my_orders = state
        .market
        .fetch_my_orders()
        .await
        .map_err(|e| e.to_string())?;
    enrich_orders_with_cache(&mut my_orders, &state.cache);

    for idx in 0..my_orders.len() {
        let cur_vis = my_orders[idx].visible != Some(false);
        if cur_vis == visible {
            continue;
        }
        let req = UpdateOrderRequest {
            platinum: None,
            quantity: None,
            rank: None,
            per_trade: None,
            visible: Some(visible),
        };
        if let Ok(mut updated) = state.market.update_order(&my_orders[idx].id, &req).await {
            enrich_orders_with_cache(std::slice::from_mut(&mut updated), &state.cache);
            if updated.item.is_none() {
                updated.item = my_orders[idx].item.clone();
            }
            my_orders[idx] = updated;
        }
    }
    Ok(my_orders)
}

#[tauri::command]
pub fn get_trade_history(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<TradeHistoryEntry>, String> {
    state
        .cache
        .list_trade_history(limit.unwrap_or(200))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_trade_history_entry(id: i64, state: State<'_, AppState>) -> Result<(), String> {
    state
        .cache
        .delete_trade_history(id)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn clear_trade_history(state: State<'_, AppState>) -> Result<(), String> {
    state.cache.clear_trade_history().map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn delete_order(
    order_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .market
        .delete_order(&order_id)
        .await
        .map_err(|e| e.to_string())
}

/// Background worker that automatically refreshes visible Warframe.market orders at a rate-limit-safe
/// interval (~15 min cycle, 1.5s pacing per order) when `auto_bump_enabled` is turned on.
pub fn spawn_auto_bump_worker(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        const CYCLE_INTERVAL: Duration = Duration::from_secs(15 * 60);
        let mut last_run: Option<Instant> = None;

        loop {
            tokio::time::sleep(Duration::from_secs(15)).await;

            let Some(state) = app.try_state::<AppState>() else {
                continue;
            };
            if state.exiting.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }

            let settings = match state.settings.lock() {
                Ok(g) => g.clone(),
                Err(_) => continue,
            };
            if !settings.auto_bump_enabled || settings.dnd_mode {
                last_run = None;
                continue;
            }
            if let Some(prev) = last_run {
                if prev.elapsed() < CYCLE_INTERVAL {
                    continue;
                }
            }

            let session = match state.cache.load_auth_session() {
                Ok(Some(s)) => s,
                _ => continue,
            };
            let my_ingame_name = Some(session.user.ingame_name.clone());

            let Ok(mut my_orders) = state.market.fetch_my_orders().await else {
                last_run = Some(Instant::now());
                continue;
            };
            enrich_orders_with_cache(&mut my_orders, &state.cache);

            let visible_orders: Vec<MarketOrder> = my_orders
                .into_iter()
                .filter(|o| o.visible != Some(false))
                .collect();

            if visible_orders.is_empty() {
                last_run = Some(Instant::now());
                continue;
            }

            let use_sma = settings.auto_bump_mode.eq_ignore_ascii_case("sma");
            let mut any_updated = false;

            for order in visible_orders {
                let still_enabled = state
                    .settings
                    .lock()
                    .map(|g| g.auto_bump_enabled && !g.dnd_mode)
                    .unwrap_or(false);
                if !still_enabled || state.exiting.load(std::sync::atomic::Ordering::SeqCst) {
                    break;
                }

                let target_plat = if use_sma {
                    let sales = if let Some(slug) = order.item.as_ref().map(|i| i.slug.as_str()) {
                        state.market.fetch_item_sales_summary(slug, order.rank).await.ok()
                    } else {
                        None
                    };
                    compute_sma_price_with_rounding(
                        sales.as_ref(),
                        settings.sma_price_offset,
                        settings.sma_pretty_rounding,
                    )
                    .map(|(p, _)| p)
                    .unwrap_or(order.platinum)
                } else {
                    let competitors = if let Some(slug) = order.item.as_ref().map(|i| i.slug.as_str()) {
                        state.market.fetch_top_orders(slug, order.rank).await.ok()
                    } else {
                        None
                    };
                    compute_bulk_update_price_ex(
                        &order,
                        competitors.as_ref(),
                        my_ingame_name.as_deref(),
                        true,
                        settings.auto_bump_raise_to_next,
                    )
                    .0
                };

                let req = UpdateOrderRequest {
                    platinum: Some(target_plat),
                    quantity: Some(order.quantity),
                    rank: order.rank,
                    per_trade: None,
                    visible: Some(true),
                };

                if state.market.update_order(&order.id, &req).await.is_ok() {
                    any_updated = true;
                }

                // Gentle 1.5s pacing per order on top of MarketClient's rate limiter
                tokio::time::sleep(Duration::from_millis(1500)).await;
            }

            if any_updated {
                let _ = app.emit("orders:updated", ());
            }
            last_run = Some(Instant::now());
        }
    });
}