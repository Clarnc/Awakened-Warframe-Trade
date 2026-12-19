use std::collections::HashMap;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};

use crate::commands;
use crate::db::{ItemCache, TradeHistoryEntry, TradeHistoryItem};
use crate::market::{MarketClient, MarketOrder};

use super::parser::clean_player_name;
use super::watcher::send_native_trade_notification;


#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedTradeItem {
    pub name: String,
    pub quantity: u32,
    pub rank: Option<u32>,
    pub subtype: Option<String>,
    pub is_platinum: bool,
    pub is_credits: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedEeTrade {
    pub counterpart: String,
    pub offered: Vec<ParsedTradeItem>,
    pub received: Vec<ParsedTradeItem>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum TradeCollectPhase {
    #[default]
    Idle,
    Offering,
    Receiving,
}

#[derive(Debug, Default)]
pub struct TradeLogParser {
    phase: TradeCollectPhase,
    current_offered: Vec<ParsedTradeItem>,
    current_received: Vec<ParsedTradeItem>,
    current_partner: String,
    pending_trade: Option<ParsedEeTrade>,
    collecting_lines: usize,
}

fn parse_trade_qty(raw_qty: &str) -> Option<u32> {
    let digits: String = raw_qty
        .chars()
        .filter(|c| c.is_ascii_digit())
        .collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<u32>().ok().filter(|&n| n > 0)
}

/// Parses a single item line from Warframe's `Dialog::CreateOkCancel` trade confirmation block.
/// Handles Platinum/Credits, stackables (`Item x N`), Mods (`Mod Name (Rank N)`),
/// Relics (`Lith C11 Relic [Radiant]`), Arcanes with trailing PUA stars (`Arcane Impetus `),
/// and Rivens (`Felarx Acri-visican (Rank 8)`).
pub fn parse_trade_item_line(raw: &str) -> Option<ParsedTradeItem> {
    let mut text = clean_player_name(raw);
    if text.is_empty()
        || text.eq_ignore_ascii_case("nothing")
        || text.eq_ignore_ascii_case("ничего")
    {
        return None;
    }

    let mut quantity: u32 = 1;
    // Check trailing ` x <N>` or ` X <N>`
    if let Some(pos) = text.rfind(" x ").or_else(|| text.rfind(" X ")) {
        let right = text[pos + 3..].trim();
        if let Some(q) = parse_trade_qty(right) {
            quantity = q;
            text = text[..pos].trim().to_string();
        }
    }

    if text.is_empty() {
        return None;
    }

    let lower = text.to_lowercase();
    if lower == "platinum" || lower == "платина" {
        return Some(ParsedTradeItem {
            name: "Platinum".to_string(),
            quantity,
            rank: None,
            subtype: None,
            is_platinum: true,
            is_credits: false,
        });
    }
    if lower == "credits" || lower == "кредиты" {
        return Some(ParsedTradeItem {
            name: "Credits".to_string(),
            quantity,
            rank: None,
            subtype: None,
            is_platinum: false,
            is_credits: true,
        });
    }

    let mut subtype: Option<String> = None;
    if text.ends_with(']') {
        if let Some(open_idx) = text.rfind('[') {
            let inside = text[open_idx + 1..text.len() - 1].trim();
            if !inside.is_empty() {
                subtype = Some(inside.to_lowercase());
                text = text[..open_idx].trim().to_string();
            }
        }
    }

    let mut rank: Option<u32> = None;
    if text.ends_with(')') {
        if let Some(open_idx) = text.rfind('(') {
            let inside = text[open_idx + 1..text.len() - 1].trim();
            let inside_l = inside.to_lowercase();
            // Warframe logs mod rarity + rank in parentheses, e.g.:
            // `Primed Firestorm (LEGENDARY RANK 10)`, `Bite (RARE RANK 10)`,
            // `Serration (UNCOMMON UNRANKED)`, `Arcane Energize (RANK 5)`
            if inside_l.contains("unranked") || inside_l.contains("без ранга") {
                rank = Some(0);
                text = text[..open_idx].trim().to_string();
            } else if inside_l.contains("rank") || inside_l.contains("ранг") {
                if let Some(r) = inside
                    .split_whitespace()
                    .find_map(|tok| tok.parse::<u32>().ok())
                {
                    rank = Some(r);
                    text = text[..open_idx].trim().to_string();
                }
            }
        }
    }

    if text.is_empty() {
        return None;
    }

    Some(ParsedTradeItem {
        name: text,
        quantity,
        rank,
        subtype,
        is_platinum: false,
        is_credits: false,
    })
}

fn push_or_merge_trade_item(list: &mut Vec<ParsedTradeItem>, item: ParsedTradeItem) {
    if let Some(existing) = list.iter_mut().find(|x| {
        x.is_platinum == item.is_platinum
            && x.is_credits == item.is_credits
            && x.rank == item.rank
            && x.subtype == item.subtype
            && x.name.eq_ignore_ascii_case(&item.name)
    }) {
        existing.quantity = existing.quantity.saturating_add(item.quantity);
    } else {
        list.push(item);
    }
}

fn extract_receive_header(line: &str) -> Option<(String, &str)> {
    const PATTERNS: &[(&str, &str)] = &[
        ("and will receive from ", " the following"),
        ("и получите от ", " следующее"),
    ];
    for &(prefix, suffix) in PATTERNS {
        if let Some(p_idx) = line.find(prefix) {
            let after_prefix = &line[p_idx + prefix.len()..];
            if let Some(s_idx) = after_prefix.find(suffix) {
                let raw_partner = &after_prefix[..s_idx];
                let partner = clean_player_name(raw_partner);
                let mut rest = &after_prefix[s_idx + suffix.len()..];
                if let Some(stripped) = rest.strip_prefix(':') {
                    rest = stripped;
                }
                return Some((partner, rest.trim()));
            }
        }
    }
    None
}

impl TradeLogParser {
    pub fn is_collecting(&self) -> bool {
        self.phase != TradeCollectPhase::Idle
    }

    pub fn reset(&mut self) {
        self.phase = TradeCollectPhase::Idle;
        self.current_offered.clear();
        self.current_received.clear();
        self.current_partner.clear();
        self.pending_trade = None;
        self.collecting_lines = 0;
    }

    fn finalize_current_into_pending(&mut self) {
        if !self.current_offered.is_empty() || !self.current_received.is_empty() {
            self.pending_trade = Some(ParsedEeTrade {
                counterpart: std::mem::take(&mut self.current_partner),
                offered: std::mem::take(&mut self.current_offered),
                received: std::mem::take(&mut self.current_received),
            });
        } else {
            self.current_partner.clear();
            self.current_offered.clear();
            self.current_received.clear();
        }
        self.phase = TradeCollectPhase::Idle;
        self.collecting_lines = 0;
    }

    fn push_raw_item_for_phase(&mut self, text: &str) {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return;
        }
        if let Some(item) = parse_trade_item_line(trimmed) {
            match self.phase {
                TradeCollectPhase::Offering => {
                    push_or_merge_trade_item(&mut self.current_offered, item)
                }
                TradeCollectPhase::Receiving => {
                    push_or_merge_trade_item(&mut self.current_received, item)
                }
                TradeCollectPhase::Idle => {}
            }
        }
    }

    /// Feeds one complete line from `EE.log`. Returns `Some(ParsedEeTrade)` ONLY when Warframe
    /// logs the trade success dialog (`The trade was successful!`).
    pub fn feed_line(&mut self, line: &str) -> Option<ParsedEeTrade> {
        // 1. Start of a new trade confirmation dialog (`Dialog::CreateOkCancel`)
        const START_MARKERS: &[&str] = &[
            "Are you sure you want to accept this trade? You are offering",
            "Вы хотите принять условия сделки? Вы предлагаете",
        ];
        for marker in START_MARKERS {
            if let Some(idx) = line.find(marker) {
                self.phase = TradeCollectPhase::Offering;
                self.current_offered.clear();
                self.current_received.clear();
                self.current_partner.clear();
                self.pending_trade = None;
                self.collecting_lines = 0;

                let mut rest = line[idx + marker.len()..].trim();
                if let Some(stripped) = rest.strip_prefix(':') {
                    rest = stripped.trim();
                }
                if !rest.is_empty() {
                    self.feed_body_segment(rest);
                }
                return None;
            }
        }

        // 2. Collecting multi-line offered / received items inside the active dialog
        if self.phase != TradeCollectPhase::Idle {
            let looks_like_new_log_line = line.contains(" [Info]: ")
                || line.contains(" [Error]: ")
                || line.contains(" [Warning]: ");
            if looks_like_new_log_line || self.collecting_lines >= 40 {
                self.finalize_current_into_pending();
                // Fall through so this timestamped line can still be inspected for success/cancel!
            } else {
                self.collecting_lines += 1;
                self.feed_body_segment(line);
                return None;
            }
        }

        // 3. Waiting for confirmation / cancellation after dialog closed
        if self.pending_trade.is_some() {
            if (line.contains("The trade was successful!")
                || line.contains("Обмен успешно завершён!"))
                && (line.contains("Dialog::CreateOk") || line.contains("description="))
            {
                return self.pending_trade.take();
            }

            if line.contains("The trade was cancelled")
                || line.contains("The trade failed")
                || line.contains("OnTradeAccepted failed")
                || line.contains("Обмен был отменён")
                || line.contains("Обмен не удался")
            {
                self.pending_trade = None;
            }
        }

        None
    }

    fn feed_body_segment(&mut self, segment: &str) {
        let mut terminated = false;
        let content = if let Some(idx) = segment
            .find(", title=")
            .or_else(|| segment.find(", leftItem="))
        {
            terminated = true;
            &segment[..idx]
        } else {
            segment
        };

        if let Some((partner, rest)) = extract_receive_header(content) {
            self.current_partner = partner;
            self.phase = TradeCollectPhase::Receiving;
            if !rest.is_empty() {
                self.push_raw_item_for_phase(rest);
            }
        } else {
            self.push_raw_item_for_phase(content);
        }

        if terminated {
            self.finalize_current_into_pending();
        }
    }
}

fn normalize_name_key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(|c| c.to_lowercase())
        .collect()
}

fn find_matching_order_index(
    orders: &[MarketOrder],
    item: &TradeHistoryItem,
    target_order_type: &str,
) -> Option<usize> {
    let item_name_l = item.name.trim().to_lowercase();
    let item_name_no_bp = item_name_l
        .strip_suffix(" blueprint")
        .unwrap_or(&item_name_l)
        .trim()
        .to_string();

    let mut best: Option<(usize, i32)> = None;

    for (idx, order) in orders.iter().enumerate() {
        if !order.order_type.eq_ignore_ascii_case(target_order_type) || order.quantity == 0 {
            continue;
        }

        // Match item by slug or exact/blueprint-tolerant name
        let slug_match = match (&item.item_slug, order.item.as_ref().map(|i| &i.slug)) {
            (Some(a), Some(b)) => a.eq_ignore_ascii_case(b),
            _ => false,
        };
        let name_match = order
            .item
            .as_ref()
            .map(|i| {
                let on = i.name.trim().to_lowercase();
                let on_no_bp = on.strip_suffix(" blueprint").unwrap_or(&on).trim();
                on == item_name_l || on_no_bp == item_name_no_bp
            })
            .unwrap_or(false);

        if !slug_match && !name_match {
            continue;
        }

        // Strict subtype compatibility when both specify subtype (e.g. Relic intact vs radiant)
        if let (Some(a), Some(b)) = (&item.subtype, &order.subtype) {
            if !a.eq_ignore_ascii_case(b) {
                continue;
            }
        }

        // Rank compatibility: if BOTH sides report a rank, they MUST match so selling a Rank 0
        // mod never closes a Max Rank order (or vice-versa).
        let rank_score = match (item.rank, order.rank) {
            (Some(a), Some(b)) if a == b => 30,
            (Some(_), Some(_)) => continue,
            (None, _) => 10,
            (Some(0), None) => 15,
            (Some(_), None) => 5,
        };

        let mut score = rank_score;
        if slug_match {
            score += 20;
        }
        if order.visible != Some(false) {
            score += 5;
        }

        if best.map(|(_, s)| score > s).unwrap_or(true) {
            best = Some((idx, score));
        }
    }

    best.map(|(idx, _)| idx)
}

pub(super) async fn record_and_sync_ee_trade(
    app: AppHandle,
    cache: Arc<ItemCache>,
    market: Arc<MarketClient>,
    auto_sync: bool,
    notify_enabled: bool,
    trade: ParsedEeTrade,
) {
    let mut offered_plat: i64 = 0;
    let mut received_plat: i64 = 0;

    let to_history_items = |src: &[ParsedTradeItem], plat_acc: &mut i64| -> Vec<TradeHistoryItem> {
        src.iter()
            .map(|it| {
                if it.is_platinum {
                    *plat_acc += it.quantity as i64;
                    return TradeHistoryItem {
                        name: "Platinum".to_string(),
                        quantity: it.quantity,
                        rank: None,
                        subtype: None,
                        item_slug: None,
                    };
                }
                if it.is_credits {
                    return TradeHistoryItem {
                        name: "Credits".to_string(),
                        quantity: it.quantity,
                        rank: None,
                        subtype: None,
                        item_slug: None,
                    };
                }
                let cached = cache.find_item_by_exact_name(&it.name);
                TradeHistoryItem {
                    name: cached
                        .as_ref()
                        .map(|c| c.name.clone())
                        .unwrap_or_else(|| it.name.clone()),
                    quantity: it.quantity,
                    rank: it.rank,
                    subtype: it.subtype.clone(),
                    item_slug: cached.map(|c| c.slug),
                }
            })
            .collect()
    };

    let offered_rows = to_history_items(&trade.offered, &mut offered_plat);
    let received_rows = to_history_items(&trade.received, &mut received_plat);

    let is_currency = |it: &TradeHistoryItem| {
        it.name.eq_ignore_ascii_case("platinum") || it.name.eq_ignore_ascii_case("credits")
    };
    let offered_items_only: Vec<&TradeHistoryItem> =
        offered_rows.iter().filter(|it| !is_currency(it)).collect();
    let received_items_only: Vec<&TradeHistoryItem> =
        received_rows.iter().filter(|it| !is_currency(it)).collect();

    let (trade_type, platinum) =
        if received_plat > 0 && offered_plat == 0 && !offered_items_only.is_empty() {
            ("sell", received_plat)
        } else if offered_plat > 0 && received_plat == 0 && !received_items_only.is_empty() {
            ("buy", offered_plat)
        } else if received_plat > offered_plat && !offered_items_only.is_empty() {
            ("sell", received_plat - offered_plat)
        } else if offered_plat > received_plat && !received_items_only.is_empty() {
            ("buy", offered_plat - received_plat)
        } else {
            ("swap", received_plat.max(offered_plat))
        };

    let primary_list: &[&TradeHistoryItem] = match trade_type {
        "sell" => &offered_items_only,
        "buy" => &received_items_only,
        _ => {
            if !offered_items_only.is_empty() {
                &offered_items_only
            } else {
                &received_items_only
            }
        }
    };

    let (item_slug, item_name, total_qty) = if let Some(first) = primary_list.first() {
        let slug = first
            .item_slug
            .clone()
            .unwrap_or_else(|| first.name.to_lowercase().replace(' ', "_"));
        let name = if primary_list.len() == 1 {
            first.name.clone()
        } else {
            format!("{} (+{} more)", first.name, primary_list.len() - 1)
        };
        let qty: u32 = primary_list
            .iter()
            .map(|x| x.quantity)
            .sum::<u32>()
            .max(1);
        (slug, name, qty)
    } else {
        ("platinum".to_string(), "Platinum Trade".to_string(), 1)
    };

    let partner_opt = if trade.counterpart.trim().is_empty() {
        None
    } else {
        Some(trade.counterpart.as_str())
    };

    let mut entry: TradeHistoryEntry = match cache.insert_trade_history(
        &item_slug,
        &item_name,
        trade_type,
        platinum,
        total_qty,
        partner_opt,
        &offered_rows,
        &received_rows,
        "ee_log",
        false,
    ) {
        Ok(e) => e,
        Err(err) => {
            tracing::warn!("Failed to persist EE.log trade into SQLite: {err}");
            return;
        }
    };

    let _ = app.emit("eelog:trade", &entry);

    if notify_enabled {
        let partner_disp = partner_opt.unwrap_or("Tenno");
        let title = format!("Trade Recorded ({}) — {partner_disp}", trade_type.to_uppercase());
        let body = if platinum > 0 {
            format!("{item_name} · {platinum}p")
        } else {
            item_name.clone()
        };
        send_native_trade_notification(&app, &title, &body);
    }

    if !auto_sync {
        return;
    }

    let Ok(Some(session)) = cache.load_auth_session() else {
        return;
    };

    let mut orders_synced = false;
    let mut auctions_synced = false;

    // 1. Auto-update / close matching WFM buy & sell orders
    if let Ok(mut my_orders) = market.fetch_my_orders().await {
        commands::enrich_orders_with_cache(&mut my_orders, &cache);

        let mut unmatched_offered: Vec<&TradeHistoryItem> = Vec::new();
        for item in &offered_items_only {
            if let Some(idx) = find_matching_order_index(&my_orders, item, "sell") {
                let order = my_orders[idx].clone();
                match commands::close_or_decrement_wfm_order(&market, &cache, &order, item.quantity)
                    .await
                {
                    Ok(Some(rem)) => {
                        my_orders[idx] = rem;
                        orders_synced = true;
                    }
                    Ok(None) => {
                        my_orders.remove(idx);
                        orders_synced = true;
                    }
                    Err(err) => {
                        tracing::warn!(
                            "Auto-sell WFM order close failed for {}: {err}",
                            item.name
                        );
                    }
                }
            } else {
                unmatched_offered.push(item);
            }
        }

        // Prime Set heuristic: if >=2 unmatched offered parts share `<Base> Prime `, check for a `<Base> Prime Set` sell order
        if unmatched_offered.len() >= 2 {
            let mut set_counts: HashMap<String, usize> = HashMap::new();
            for item in &unmatched_offered {
                let lower = item.name.to_lowercase();
                if let Some(pos) = lower.find(" prime ") {
                    let prefix = item.name[..pos + " prime".len()].trim().to_string();
                    *set_counts.entry(prefix).or_insert(0) += 1;
                }
            }
            for (prefix, count) in set_counts {
                if count >= 2 {
                    let set_name = format!("{prefix} Set");
                    let set_probe = TradeHistoryItem {
                        name: set_name.clone(),
                        quantity: 1,
                        rank: None,
                        subtype: None,
                        item_slug: cache.find_item_by_exact_name(&set_name).map(|c| c.slug),
                    };
                    if let Some(idx) = find_matching_order_index(&my_orders, &set_probe, "sell") {
                        let order = my_orders[idx].clone();
                        if let Ok(rem_opt) =
                            commands::close_or_decrement_wfm_order(&market, &cache, &order, 1).await
                        {
                            match rem_opt {
                                Some(rem) => my_orders[idx] = rem,
                                None => {
                                    my_orders.remove(idx);
                                }
                            }
                            orders_synced = true;
                        }
                    }
                }
            }
        }

        for item in &received_items_only {
            if let Some(idx) = find_matching_order_index(&my_orders, item, "buy") {
                let order = my_orders[idx].clone();
                match commands::close_or_decrement_wfm_order(&market, &cache, &order, item.quantity)
                    .await
                {
                    Ok(Some(rem)) => {
                        my_orders[idx] = rem;
                        orders_synced = true;
                    }
                    Ok(None) => {
                        my_orders.remove(idx);
                        orders_synced = true;
                    }
                    Err(err) => {
                        tracing::warn!(
                            "Auto-buy WFM order close failed for {}: {err}",
                            item.name
                        );
                    }
                }
            }
        }

        // 2. Auto-close matching Riven auctions for unmatched offered items without a regular WFM slug
        let possible_rivens: Vec<&TradeHistoryItem> = unmatched_offered
            .into_iter()
            .filter(|it| it.item_slug.is_none())
            .collect();
        if !possible_rivens.is_empty() {
            let user_slug = session
                .user
                .slug
                .unwrap_or_else(|| session.user.ingame_name.to_lowercase().replace(' ', "_"));
            if let Ok(auctions) = market.fetch_user_auctions(&user_slug).await {
                for riven_item in possible_rivens {
                    let target_key = normalize_name_key(&riven_item.name);
                    if target_key.len() < 6 {
                        continue;
                    }
                    if let Some(matched_auc) = auctions.iter().find(|a| {
                        a.closed != Some(true)
                            && a.item.item_type.eq_ignore_ascii_case("riven")
                            && a.item
                                .weapon_url_name
                                .as_deref()
                                .zip(a.item.name.as_deref())
                                .map(|(w, n)| {
                                    let combined =
                                        format!("{} {}", w.replace('_', " "), n);
                                    normalize_name_key(&combined) == target_key
                                })
                                .unwrap_or(false)
                    }) {
                        if market.close_auction(&matched_auc.id).await.is_ok() {
                            auctions_synced = true;
                        }
                    }
                }
            }
        }
    }

    if orders_synced || auctions_synced {
        let _ = cache.update_trade_history_synced(entry.id, true);
        entry.wfm_synced = true;
        let _ = app.emit("eelog:trade", &entry);
        if orders_synced {
            let _ = app.emit("orders:updated", ());
        }
        if auctions_synced {
            let _ = app.emit("auctions:updated", ());
        }
    }
}


