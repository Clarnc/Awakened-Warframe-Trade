use serde::{Deserialize, Deserializer, Serialize};
use std::collections::HashMap;

fn deserialize_null_default<'de, D, T>(deserializer: D) -> Result<T, D::Error>
where
    T: Default + Deserialize<'de>,
    D: Deserializer<'de>,
{
    let opt = Option::deserialize(deserializer)?;
    Ok(opt.unwrap_or_default())
}

/// On `/v1/profile/{slug}/auctions`, `owner` is often a raw string ID,
/// whereas on `/v1/auctions/search` it is an expanded object.
fn deserialize_auction_owner<'de, D>(deserializer: D) -> Result<Option<AuctionOwner>, D::Error>
where
    D: Deserializer<'de>,
{
    let val: Option<serde_json::Value> = Option::deserialize(deserializer)?;
    match val {
        None | Some(serde_json::Value::Null) => Ok(None),
        Some(serde_json::Value::String(id)) => Ok(Some(AuctionOwner {
            id: Some(id),
            ingame_name: String::new(),
            status: None,
            reputation: None,
            region: None,
            last_seen: None,
        })),
        Some(other) => serde_json::from_value(other)
            .map(Some)
            .map_err(serde::de::Error::custom),
    }
}

/// Standard Warframe.market v2 response envelope.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiResponse<T> {
    pub api_version: Option<String>,
    pub data: Option<T>,
    pub error: Option<serde_json::Value>,
}

/// Localized fields for an item in the `i18n` map.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemI18n {
    pub name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub thumb: Option<String>,
}

/// Item returned by `GET /v2/items`.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketItem {
    pub id: String,
    pub slug: String,
    #[serde(default)]
    pub game_ref: Option<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub ducats: Option<u32>,
    #[serde(default)]
    pub max_rank: Option<u32>,
    #[serde(default)]
    pub vaulted: Option<bool>,
    #[serde(default)]
    pub trading_tax: Option<u64>,
    #[serde(default)]
    pub i18n: HashMap<String, ItemI18n>,
}

impl MarketItem {
    pub fn display_name(&self, lang: &str) -> String {
        self.i18n
            .get(lang)
            .or_else(|| self.i18n.get("en"))
            .map(|entry| entry.name.clone())
            .unwrap_or_else(|| self.slug.replace('_', " "))
    }

    pub fn thumb_url(&self, lang: &str) -> Option<String> {
        self.i18n
            .get(lang)
            .or_else(|| self.i18n.get("en"))
            .and_then(|entry| entry.thumb.clone().or_else(|| entry.icon.clone()))
    }
}

/// Flattened item stored in local SQLite cache & returned to the UI.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedItem {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub tags: Vec<String>,
    pub ducats: Option<u32>,
    pub max_rank: Option<u32>,
    pub vaulted: Option<bool>,
    pub trading_tax: Option<u64>,
    pub thumb: Option<String>,
    pub score: f64,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OrderUser {
    pub id: Option<String>,
    #[serde(alias = "ingame_name")]
    pub ingame_name: String,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub reputation: Option<i32>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub crossplay: Option<bool>,
    #[serde(default, alias = "last_seen")]
    pub last_seen: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MarketOrder {
    pub id: String,
    #[serde(default, alias = "item_id")]
    pub item_id: Option<String>,
    #[serde(alias = "order_type", alias = "type")]
    pub order_type: String,
    pub platinum: u32,
    pub quantity: u32,
    #[serde(default)]
    pub rank: Option<u32>,
    #[serde(default, alias = "per_trade")]
    pub per_trade: Option<u32>,
    #[serde(default)]
    pub subtype: Option<String>,
    #[serde(default)]
    pub visible: Option<bool>,
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    #[serde(default)]
    pub user: Option<OrderUser>,
    /// Populated locally from the SQLite item cache by `item_id`.
    #[serde(default)]
    pub item: Option<CachedItem>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TopOrders {
    #[serde(default)]
    pub sell: Vec<MarketOrder>,
    #[serde(default)]
    pub buy: Vec<MarketOrder>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateOrderRequest {
    pub item_id: String,
    #[serde(rename = "type")]
    pub order_type: String, // "buy" or "sell"
    pub platinum: u32,
    pub quantity: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateOrderRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub platinum: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub quantity: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rank: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub per_trade: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub visible: Option<bool>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CacheStatus {
    pub item_count: usize,
    pub mod_count: usize,
    pub last_synced_at: Option<String>,
}

/// Entry from WFCD `warframe-items` `Mods.json` (contains ALL Warframe mods: tradable + untradable).
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WfcdModLevelStat {
    #[serde(default)]
    pub stats: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WfcdMod {
    pub unique_name: String,
    pub name: String,
    #[serde(default)]
    pub tradable: bool,
    #[serde(default)]
    pub compat_name: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub level_stats: Vec<WfcdModLevelStat>,
    #[serde(default, rename = "type")]
    pub mod_type: Option<String>,
}

/// Authenticated Warframe.market user profile stored locally and shown in the UI.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthUser {
    pub id: String,
    #[serde(alias = "ingame_name")]
    pub ingame_name: String,
    #[serde(default)]
    pub slug: Option<String>,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub reputation: Option<i32>,
    #[serde(default)]
    pub avatar: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthSession {
    pub token: String,
    pub user: AuthUser,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1SignInResponse {
    pub payload: Option<V1SignInPayload>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1SignInPayload {
    pub user: V1SignInUser,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1SignInUser {
    pub id: String,
    pub ingame_name: String,
    #[serde(default)]
    pub platform: Option<String>,
    #[serde(default)]
    pub reputation: Option<i32>,
    #[serde(default)]
    pub avatar: Option<String>,
}

// ---------- Riven Catalog (v2) ----------

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RivenWeapon {
    pub id: String,
    pub slug: String,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub riven_type: Option<String>,
    #[serde(default)]
    pub disposition: Option<f64>,
    #[serde(default)]
    pub req_mastery_rank: Option<u32>,
    #[serde(default)]
    pub i18n: HashMap<String, ItemI18n>,
}

impl RivenWeapon {
    pub fn display_name(&self, lang: &str) -> String {
        self.i18n
            .get(lang)
            .or_else(|| self.i18n.get("en"))
            .map(|e| e.name.clone())
            .unwrap_or_else(|| self.slug.replace('_', " "))
    }

    pub fn thumb_url(&self, lang: &str) -> Option<String> {
        self.i18n
            .get(lang)
            .or_else(|| self.i18n.get("en"))
            .and_then(|e| e.thumb.clone().or_else(|| e.icon.clone()))
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedRivenWeapon {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub riven_type: Option<String>,
    pub disposition: Option<f64>,
    pub req_mastery_rank: Option<u32>,
    pub thumb: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RivenAttributeI18n {
    pub name: String,
    #[serde(default)]
    pub prefix: Option<String>,
    #[serde(default)]
    pub suffix: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RivenAttribute {
    pub id: String,
    pub slug: String,
    #[serde(default)]
    pub group: Option<String>,
    #[serde(default)]
    pub positive_only: Option<bool>,
    #[serde(default)]
    pub negative_only: Option<bool>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub i18n: HashMap<String, RivenAttributeI18n>,
}

impl RivenAttribute {
    pub fn display_name(&self, lang: &str) -> String {
        self.i18n
            .get(lang)
            .or_else(|| self.i18n.get("en"))
            .map(|e| e.name.clone())
            .unwrap_or_else(|| self.slug.replace('_', " "))
    }

    pub fn prefix(&self, lang: &str) -> Option<String> {
        self.i18n
            .get(lang)
            .or_else(|| self.i18n.get("en"))
            .and_then(|e| e.prefix.clone())
    }

    pub fn suffix(&self, lang: &str) -> Option<String> {
        self.i18n
            .get(lang)
            .or_else(|| self.i18n.get("en"))
            .and_then(|e| e.suffix.clone())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CachedRivenAttribute {
    pub id: String,
    pub slug: String,
    pub name: String,
    pub group: Option<String>,
    pub positive_only: bool,
    pub negative_only: bool,
    pub unit: Option<String>,
    pub prefix: Option<String>,
    pub suffix: Option<String>,
}

// ---------- Auctions / Contracts (v1) ----------

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AuctionRivenAttribute {
    pub url_name: String,
    pub value: f64,
    pub positive: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AuctionItem {
    #[serde(rename = "type", default)]
    pub item_type: String,
    #[serde(default)]
    pub weapon_url_name: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub mastery_level: Option<u32>,
    #[serde(default)]
    pub re_rolls: Option<u32>,
    #[serde(default)]
    pub mod_rank: Option<u32>,
    #[serde(default)]
    pub polarity: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub attributes: Vec<AuctionRivenAttribute>,
    #[serde(default)]
    pub element: Option<String>,
    #[serde(default)]
    pub damage: Option<u32>,
    #[serde(default)]
    pub having_ephemera: Option<bool>,
    #[serde(default)]
    pub ephemera: Option<String>,
    #[serde(default)]
    pub quirk: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AuctionOwner {
    pub id: Option<String>,
    #[serde(default)]
    pub ingame_name: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub reputation: Option<i32>,
    #[serde(default)]
    pub region: Option<String>,
    #[serde(default, alias = "lastSeen")]
    pub last_seen: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct MarketAuction {
    pub id: String,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub starting_price: u32,
    #[serde(default)]
    pub buyout_price: Option<u32>,
    #[serde(default)]
    pub top_bid: Option<u32>,
    #[serde(default)]
    pub is_direct_sell: Option<bool>,
    #[serde(default)]
    pub visible: Option<bool>,
    #[serde(default)]
    pub closed: Option<bool>,
    #[serde(default)]
    pub note: Option<String>,
    #[serde(default)]
    pub minimal_reputation: Option<i32>,
    #[serde(default)]
    pub created: Option<String>,
    #[serde(default)]
    pub updated: Option<String>,
    #[serde(default, deserialize_with = "deserialize_auction_owner")]
    pub owner: Option<AuctionOwner>,
    pub item: AuctionItem,
}

// ---------- Item Sales Statistics (v1) ----------

#[derive(Debug, Clone, Deserialize)]
pub struct V1ItemStatsResponse {
    pub payload: V1ItemStatsPayload,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1ItemStatsPayload {
    pub statistics_closed: V1ClosedStatsBuckets,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1ClosedStatsBuckets {
    #[serde(rename = "48hours", default)]
    pub hours_48: Vec<V1StatPoint>,
    #[serde(rename = "90days", default)]
    pub days_90: Vec<V1StatPoint>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1StatPoint {
    pub datetime: String,
    #[serde(default)]
    pub volume: u64,
    #[serde(default)]
    pub avg_price: Option<f64>,
    #[serde(default)]
    pub moving_avg: Option<f64>,
    #[serde(default)]
    pub median: Option<f64>,
    #[serde(default)]
    pub mod_rank: Option<u32>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemSalesSummary {
    pub sold_today: u64,
    pub sold_week: u64,
    pub sold_month: u64,
    pub avg_price_24h: Option<f64>,
    #[serde(default)]
    pub moving_avg: Option<f64>,
    #[serde(default)]
    pub avg_price_period: Option<String>,
    #[serde(default)]
    pub mod_rank: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1AuctionsResponse {
    pub payload: V1AuctionsPayload,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1AuctionsPayload {
    #[serde(default)]
    pub auctions: Vec<MarketAuction>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1SingleAuctionResponse {
    pub payload: V1SingleAuctionPayload,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1SingleAuctionPayload {
    pub auction: MarketAuction,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateRivenAuctionRequest {
    pub weapon_url_name: String,
    pub name: String,
    pub mastery_level: u32,
    pub re_rolls: u32,
    pub mod_rank: u32,
    pub polarity: String,
    pub attributes: Vec<AuctionRivenAttribute>,
    pub starting_price: u32,
    pub buyout_price: Option<u32>,
    pub minimal_reputation: i32,
    pub note: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateAuctionRequest {
    pub starting_price: u32,
    pub buyout_price: Option<u32>,
    #[serde(default)]
    pub minimal_reputation: Option<i32>,
    #[serde(default)]
    pub visible: Option<bool>,
    pub note: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchRivenAuctionsQuery {
    pub weapon_url_name: String,
    #[serde(default)]
    pub positive_stats: Vec<String>,
    #[serde(default)]
    pub negative_stats: Option<String>,
    #[serde(default)]
    pub polarity: Option<String>,
    #[serde(default)]
    pub buyout_policy: Option<String>, // "direct" or "with"
    #[serde(default)]
    pub sort_by: Option<String>, // "price_asc", "price_desc", "positive_attr_desc"
}



#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LichWeapon {
    pub id: String,
    #[serde(alias = "url_name")]
    pub url_name: String,
    #[serde(alias = "item_name")]
    pub item_name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub thumb: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct V2LichWeapon {
    pub id: String,
    pub slug: String,
    #[serde(default)]
    pub i18n: HashMap<String, ItemI18n>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchLichAuctionsQuery {
    /// `"lich"` or `"sister"`
    pub auction_type: String,
    #[serde(default)]
    pub weapon_url_name: Option<String>,
    #[serde(default)]
    pub element: Option<String>,
    #[serde(default)]
    pub damage_min: Option<u32>,
    #[serde(default)]
    pub having_ephemera: Option<bool>,
    #[serde(default)]
    pub buyout_policy: Option<String>,
    #[serde(default)]
    pub sort_by: Option<String>,
}

// ---------- Warframe.market IM / Direct Messages (v1 REST + WebSocket) ----------

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WfmChatUser {
    #[serde(default)]
    pub id: String,
    #[serde(default, alias = "ingame_name", alias = "ign")]
    pub ingame_name: String,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default, alias = "last_seen")]
    pub last_seen: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WfmChatMessage {
    #[serde(default)]
    pub id: String,
    #[serde(default, alias = "chat_id")]
    pub chat_id: Option<String>,
    #[serde(default, alias = "message_from", alias = "sender")]
    pub message_from: String,
    #[serde(default)]
    pub message: String,
    #[serde(default, alias = "send_date")]
    pub send_date: Option<String>,
    #[serde(default, alias = "raw_message")]
    pub raw_message: Option<String>,
}

fn deserialize_chat_with<'de, D>(deserializer: D) -> Result<Vec<WfmChatUser>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let val = Option::<serde_json::Value>::deserialize(deserializer)?;
    let Some(v) = val else {
        return Ok(Vec::new());
    };
    if let Some(arr) = v.as_array() {
        Ok(arr
            .iter()
            .filter_map(|item| serde_json::from_value::<WfmChatUser>(item.clone()).ok())
            .collect())
    } else if v.is_object() {
        Ok(serde_json::from_value::<WfmChatUser>(v)
            .map(|u| vec![u])
            .unwrap_or_default())
    } else {
        Ok(Vec::new())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WfmChat {
    pub id: String,
    #[serde(default, alias = "chat_with", deserialize_with = "deserialize_chat_with")]
    pub chat_with: Vec<WfmChatUser>,
    #[serde(default, alias = "unread_count")]
    pub unread_count: u32,
    #[serde(default, alias = "last_update")]
    pub last_update: Option<String>,
    #[serde(default, alias = "chat_name")]
    pub chat_name: Option<String>,
    #[serde(default, deserialize_with = "deserialize_null_default")]
    pub messages: Vec<WfmChatMessage>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1ChatsResponse {
    pub payload: V1ChatsPayload,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1ChatsPayload {
    #[serde(default)]
    pub chats: Vec<WfmChat>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1ChatMessagesResponse {
    pub payload: V1ChatMessagesPayload,
}

#[derive(Debug, Clone, Deserialize)]
pub struct V1ChatMessagesPayload {
    #[serde(default)]
    pub messages: Vec<WfmChatMessage>,
}
