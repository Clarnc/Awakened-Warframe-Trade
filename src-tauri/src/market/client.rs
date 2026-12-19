use std::time::{Duration, Instant};

use chrono::{DateTime, Duration as ChronoDuration, Utc};
use reqwest::header::{HeaderMap, HeaderValue, ACCEPT, AUTHORIZATION, USER_AGENT};
use thiserror::Error;
use tokio::sync::Mutex;

use super::models::{
    ApiResponse, AuthSession, AuthUser, CreateOrderRequest, ItemSalesSummary, MarketItem,
    MarketOrder, TopOrders, UpdateOrderRequest, V1ClosedStatsBuckets, V1ItemStatsResponse,
    V1SignInResponse, V1StatPoint, WfcdMod,
};

pub(super) const API_V1_BASE: &str = "https://api.warframe.market/v1";
pub(super) const API_V2_BASE: &str = "https://api.warframe.market/v2";
const WFCD_MODS_URL: &str =
    "https://raw.githubusercontent.com/WFCD/warframe-items/master/data/json/Mods.json";
const APP_USER_AGENT: &str =
    "AwakenedWarframeTrade/0.1.0 (+https://github.com/awakened-warframe-trade)";
/// Stay comfortably under Warframe.market's ~3 requests/second public rate limit.
const MIN_REQUEST_INTERVAL: Duration = Duration::from_millis(350);

#[derive(Debug, Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    Pc,
    Ps4,
    Xbox,
    Switch,
    Mobile,
}

impl Platform {
    pub fn as_header_value(&self) -> &'static str {
        match self {
            Platform::Pc => "pc",
            Platform::Ps4 => "ps4",
            Platform::Xbox => "xbox",
            Platform::Switch => "switch",
            Platform::Mobile => "mobile",
        }
    }
}

impl Default for Platform {
    fn default() -> Self {
        Self::Pc
    }
}

fn format_api_status_error(status: u16, body: &str) -> String {
    let trimmed = body.trim();
    let lower = trimmed.to_lowercase();
    if lower.contains("challenges.cloudflare.com")
        || lower.contains("cf_chl_opt")
        || lower.contains("<title>just a moment")
    {
        return format!(
            "Warframe.market security check (HTTP {status} Cloudflare). Please try again in a moment, or disable any VPN/proxy if active."
        );
    }
    if lower.starts_with("<!doctype html") || lower.starts_with("<html") {
        return format!("Warframe.market returned HTTP {status} (HTML error page). Please try again shortly.");
    }
    if trimmed.is_empty() {
        return format!("Warframe.market returned HTTP {status}");
    }
    let snippet: String = trimmed.chars().take(240).collect();
    if trimmed.chars().count() > 240 {
        format!("API returned status {status}: {snippet}...")
    } else {
        format!("API returned status {status}: {snippet}")
    }
}

#[derive(Debug, Error)]
pub enum MarketError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),
    #[error("{}", format_api_status_error(*.status, .body))]
    ApiStatus { status: u16, body: String },
    #[error("Warframe.market API error: {0}")]
    ApiPayload(String),
    #[error("Authentication required for this endpoint")]
    AuthRequired,
}

pub struct MarketClient {
    pub(super) http: reqwest::Client,
    platform: Platform,
    language: String,
    crossplay: bool,
    auth_token: std::sync::Mutex<Option<String>>,
    last_request: Mutex<Option<Instant>>,
}

impl MarketClient {
    pub fn new(platform: Platform, language: impl Into<String>) -> Result<Self, MarketError> {
        let mut default_headers = HeaderMap::new();
        default_headers.insert(USER_AGENT, HeaderValue::from_static(APP_USER_AGENT));
        default_headers.insert(ACCEPT, HeaderValue::from_static("application/json"));

        let http = reqwest::Client::builder()
            .default_headers(default_headers)
            .timeout(Duration::from_secs(20))
            .build()?;

        Ok(Self {
            http,
            platform,
            language: language.into(),
            crossplay: true,
            auth_token: std::sync::Mutex::new(None),
            last_request: Mutex::new(None),
        })
    }

    pub fn set_auth_token_sync(&self, token: Option<String>) {
        let mut guard = self.auth_token.lock().expect("auth_token mutex poisoned");
        *guard = token;
    }

    pub async fn set_auth_token(&self, token: Option<String>) {
        self.set_auth_token_sync(token);
    }

    /// Enforces a polite minimum delay between outbound API calls.
    pub(super) async fn wait_rate_limit(&self) {
        let mut guard = self.last_request.lock().await;
        if let Some(prev) = *guard {
            let elapsed = prev.elapsed();
            if elapsed < MIN_REQUEST_INTERVAL {
                tokio::time::sleep(MIN_REQUEST_INTERVAL - elapsed).await;
            }
        }
        *guard = Some(Instant::now());
    }

    pub(super) fn apply_common_headers(&self, req: reqwest::RequestBuilder) -> reqwest::RequestBuilder {
        req.header("Platform", self.platform.as_header_value())
            .header("Language", &self.language)
            .header("Crossplay", if self.crossplay { "true" } else { "false" })
    }

    pub(super) async fn send_and_parse<T: serde::de::DeserializeOwned>(
        &self,
        req: reqwest::RequestBuilder,
    ) -> Result<T, MarketError> {
        self.wait_rate_limit().await;
        let resp = self.apply_common_headers(req).send().await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(MarketError::ApiStatus {
                status: status.as_u16(),
                body,
            });
        }

        let envelope: ApiResponse<T> = resp.json().await?;
        if let Some(err) = envelope.error {
            if !err.is_null() {
                return Err(MarketError::ApiPayload(err.to_string()));
            }
        }

        envelope
            .data
            .ok_or_else(|| MarketError::ApiPayload("Missing data field in API response".into()))
    }

    /// `GET /v2/items` — Full tradable item catalog for local SQLite caching.
    pub async fn fetch_all_items(&self) -> Result<Vec<MarketItem>, MarketError> {
        let url = format!("{API_V2_BASE}/items");
        self.send_and_parse(self.http.get(url)).await
    }

    /// Fetches the complete Warframe mod database (tradable AND untradable mods with exact
    /// stat descriptions & `compatName`) from `WFCD/warframe-items`.
    pub async fn fetch_wfcd_mods(&self) -> Result<Vec<WfcdMod>, MarketError> {
        let resp = self.http.get(WFCD_MODS_URL).send().await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(MarketError::ApiStatus {
                status: status.as_u16(),
                body,
            });
        }
        let mods: Vec<WfcdMod> = resp.json().await?;
        Ok(mods)
    }

    /// `GET /v2/orders/item/{slug}/top` — Fast top buy/sell orders for price checking.
    /// Optionally filters by exact `rank` (e.g. Max Rank mods/arcanes).
    pub async fn fetch_top_orders(
        &self,
        slug: &str,
        rank: Option<u32>,
    ) -> Result<TopOrders, MarketError> {
        let url = format!("{API_V2_BASE}/orders/item/{slug}/top");
        let mut req = self.http.get(url);
        if let Some(r) = rank {
            req = req.query(&[("rank", r.to_string())]);
        }
        let mut top: TopOrders = self.send_and_parse(req).await?;
        if let Some(r) = rank {
            top.sell.retain(|o| o.rank == Some(r));
            top.buy.retain(|o| o.rank == Some(r));
        }
        Ok(top)
    }

    /// `GET /v2/orders/item/{slug}` — Full order list for an item.
    pub async fn fetch_item_orders(&self, slug: &str) -> Result<Vec<MarketOrder>, MarketError> {
        let url = format!("{API_V2_BASE}/orders/item/{slug}");
        self.send_and_parse(self.http.get(url)).await
    }

    /// Fetches full live orders for an item, filters to online/in-game users (and optional `rank`),
    /// sorts sell ascending / buy descending, and returns up to `limit` per side.
    pub async fn fetch_item_orders_grouped(
        &self,
        slug: &str,
        rank: Option<u32>,
        limit: usize,
    ) -> Result<TopOrders, MarketError> {
        let all = self.fetch_item_orders(slug).await?;
        let mut sell: Vec<MarketOrder> = Vec::new();
        let mut buy: Vec<MarketOrder> = Vec::new();

        for o in all {
            if o.visible == Some(false) {
                continue;
            }
            if let Some(r) = rank {
                if o.rank != Some(r) {
                    continue;
                }
            }
            let status = o
                .user
                .as_ref()
                .and_then(|u| u.status.as_deref())
                .unwrap_or("offline");
            if !status.eq_ignore_ascii_case("ingame") && !status.eq_ignore_ascii_case("online") {
                continue;
            }
            if o.order_type.eq_ignore_ascii_case("sell") {
                sell.push(o);
            } else if o.order_type.eq_ignore_ascii_case("buy") {
                buy.push(o);
            }
        }

        let status_rank = |o: &MarketOrder| -> u8 {
            match o.user.as_ref().and_then(|u| u.status.as_deref()) {
                Some(s) if s.eq_ignore_ascii_case("ingame") => 0,
                _ => 1,
            }
        };

        sell.sort_by(|a, b| {
            a.platinum
                .cmp(&b.platinum)
                .then_with(|| status_rank(a).cmp(&status_rank(b)))
        });
        buy.sort_by(|a, b| {
            b.platinum
                .cmp(&a.platinum)
                .then_with(|| status_rank(a).cmp(&status_rank(b)))
        });

        let cap = limit.clamp(5, 100);
        sell.truncate(cap);
        buy.truncate(cap);
        Ok(TopOrders { sell, buy })
    }

    /// `GET /v2/orders/user/{slug}` — Active orders for a given Warframe.market user slug.
    pub async fn fetch_user_orders(&self, user_slug: &str) -> Result<Vec<MarketOrder>, MarketError> {
        let url = format!("{API_V2_BASE}/orders/user/{user_slug}");
        self.send_and_parse(self.http.get(url)).await
    }

    /// `POST /v1/auth/signin` — Legacy Warframe.market login (used until public OAuth 2.0 is available).
    /// Extracts the session JWT from the `Authorization` response header and resolves the user profile.
    pub async fn sign_in(
        &self,
        email: &str,
        password: &str,
    ) -> Result<AuthSession, MarketError> {
        self.wait_rate_limit().await;
        let url = format!("{API_V1_BASE}/auth/signin");
        let body = serde_json::json!({
            "auth_type": "header",
            "email": email,
            "password": password,
            "device_id": "awakened-warframe-trade"
        });

        let resp = self
            .apply_common_headers(
                self.http
                    .post(url)
                    .header(AUTHORIZATION, "JWT")
                    .json(&body),
            )
            .send()
            .await?;

        let status = resp.status();
        let raw_auth = resp
            .headers()
            .get(AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.trim().to_string());

        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(MarketError::ApiStatus {
                status: status.as_u16(),
                body: err_body,
            });
        }

        let token = raw_auth
            .map(|h| {
                h.strip_prefix("JWT ")
                    .or_else(|| h.strip_prefix("Bearer "))
                    .unwrap_or(&h)
                    .trim()
                    .to_string()
            })
            .filter(|t| !t.is_empty())
            .ok_or_else(|| {
                MarketError::ApiPayload(
                    "Sign-in succeeded but server did not return an Authorization token".into(),
                )
            })?;

        let v1_parsed: Option<V1SignInResponse> = resp.json().await.ok();
        self.set_auth_token(Some(token.clone())).await;

        // Try fetching the v2 `/me` profile first; fall back to the v1 signin payload.
        let user = match self.fetch_me().await {
            Ok(me) => me,
            Err(_) => {
                let v1_user = v1_parsed
                    .and_then(|r| r.payload)
                    .map(|p| p.user)
                    .ok_or_else(|| {
                        MarketError::ApiPayload("Failed to parse user profile from sign-in".into())
                    })?;
                let slug = v1_user.ingame_name.to_lowercase().replace(' ', "_");
                AuthUser {
                    id: v1_user.id,
                    ingame_name: v1_user.ingame_name,
                    slug: Some(slug),
                    platform: v1_user.platform,
                    status: Some("invisible".into()),
                    reputation: v1_user.reputation,
                    avatar: v1_user.avatar,
                }
            }
        };

        Ok(AuthSession { token, user })
    }

    /// Sign in directly using an existing Warframe.market JWT token (e.g. from browser cookies).
    /// Works for Steam/Discord/Google OAuth accounts and avoids v1 CSRF/email-password issues.
    pub async fn sign_in_with_token(&self, raw_token: &str) -> Result<AuthSession, MarketError> {
        let token = raw_token
            .trim()
            .strip_prefix("JWT ")
            .or_else(|| raw_token.trim().strip_prefix("Bearer "))
            .unwrap_or(raw_token.trim())
            .trim()
            .to_string();

        if token.is_empty() {
            return Err(MarketError::ApiPayload("JWT token cannot be empty".into()));
        }

        self.set_auth_token(Some(token.clone())).await;
        match self.fetch_me().await {
            Ok(user) => Ok(AuthSession { token, user }),
            Err(err) => {
                self.set_auth_token(None).await;
                Err(err)
            }
        }
    }

    /// Best-effort sign-out and local token clear.
    pub async fn sign_out(&self) {
        let token = {
            let mut guard = self.auth_token.lock().expect("auth_token mutex poisoned");
            guard.take()
        };
        if let Some(tok) = token {
            let url = format!("{API_V1_BASE}/auth/signout");
            let _ = self
                .apply_common_headers(
                    self.http
                        .post(url)
                        .header(AUTHORIZATION, format!("JWT {tok}")),
                )
                .send()
                .await;
        }
    }

    async fn bearer_header(&self) -> Result<String, MarketError> {
        let guard = self.auth_token.lock().expect("auth_token mutex poisoned");
        let token = guard.clone().ok_or(MarketError::AuthRequired)?;
        Ok(format!("Bearer {token}"))
    }

    /// `GET /v2/me` — Current authenticated user's profile.
    pub async fn fetch_me(&self) -> Result<AuthUser, MarketError> {
        let auth = self.bearer_header().await?;
        let url = format!("{API_V2_BASE}/me");
        self.send_and_parse(self.http.get(url).header(AUTHORIZATION, auth))
            .await
    }

    /// `GET /v2/orders/my` — Current authenticated user's active orders.
    pub async fn fetch_my_orders(&self) -> Result<Vec<MarketOrder>, MarketError> {
        let auth = self.bearer_header().await?;
        let url = format!("{API_V2_BASE}/orders/my");
        self.send_and_parse(self.http.get(url).header(AUTHORIZATION, auth))
            .await
    }

    /// `POST /v2/order` — Create a new buy or sell order (requires auth token).
    pub async fn create_order(
        &self,
        payload: &CreateOrderRequest,
    ) -> Result<MarketOrder, MarketError> {
        let auth = self.bearer_header().await?;
        let url = format!("{API_V2_BASE}/order");
        let req = self
            .http
            .post(url)
            .header(AUTHORIZATION, auth)
            .json(payload);
        self.send_and_parse(req).await
    }

    /// `PATCH /v2/order/{id}` — Edit/update an existing order (platinum, quantity, rank, visibility).
    pub async fn update_order(
        &self,
        order_id: &str,
        payload: &UpdateOrderRequest,
    ) -> Result<MarketOrder, MarketError> {
        let auth = self.bearer_header().await?;
        let url = format!("{API_V2_BASE}/order/{order_id}");
        let req = self
            .http
            .patch(&url)
            .header(AUTHORIZATION, &auth)
            .json(payload);
        match self.send_and_parse(req).await {
            Err(MarketError::ApiStatus { status: 400, ref body })
                if payload.per_trade.is_some()
                    && body.contains("perTrade")
                    && body.contains("notAllowed") =>
            {
                let mut retry_payload = payload.clone();
                retry_payload.per_trade = None;
                let retry_req = self
                    .http
                    .patch(&url)
                    .header(AUTHORIZATION, auth)
                    .json(&retry_payload);
                self.send_and_parse(retry_req).await
            }
            other => other,
        }
    }

    /// `POST /v2/order/{id}/close` — Reports `quantity` units as traded (decrements order or closes it
    /// when remaining quantity hits 0, recording closed trade statistics on Warframe.market).
    pub async fn close_order(
        &self,
        order_id: &str,
        quantity: u32,
    ) -> Result<Option<MarketOrder>, MarketError> {
        let auth = self.bearer_header().await?;
        self.wait_rate_limit().await;
        let url = format!("{API_V2_BASE}/order/{order_id}/close");
        let resp = self
            .apply_common_headers(
                self.http
                    .post(url)
                    .header(AUTHORIZATION, auth)
                    .json(&serde_json::json!({ "quantity": quantity.max(1) })),
            )
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(MarketError::ApiStatus {
                status: status.as_u16(),
                body,
            });
        }
        let text = resp.text().await.unwrap_or_default();
        if text.trim().is_empty() {
            return Ok(None);
        }
        let envelope: ApiResponse<serde_json::Value> = serde_json::from_str(&text)
            .map_err(|e| MarketError::ApiPayload(format!("Invalid close response JSON: {e}")))?;
        if let Some(err) = envelope.error {
            if !err.is_null() {
                return Err(MarketError::ApiPayload(err.to_string()));
            }
        }
        let Some(data) = envelope.data else {
            return Ok(None);
        };
        if data.is_null() {
            return Ok(None);
        }
        if let Some(nested) = data.get("order") {
            if let Ok(order) = serde_json::from_value::<MarketOrder>(nested.clone()) {
                return Ok(if order.quantity == 0 { None } else { Some(order) });
            }
        }
        // Note: WFM v2 `/order/{id}/close` returns a Transaction record (whose `quantity` is the
        // traded amount, NOT the remaining order quantity). Only treat `data` as the updated order
        // when it carries order-specific fields (`visible` or `itemId` matching an order object).
        if data.get("visible").is_some() {
            if let Ok(order) = serde_json::from_value::<MarketOrder>(data) {
                return Ok(if order.quantity == 0 { None } else { Some(order) });
            }
        }
        Ok(None)
    }

    /// `DELETE /v2/order/{id}` — Delete one of your active orders.
    pub async fn delete_order(&self, order_id: &str) -> Result<(), MarketError> {
        let auth = self.bearer_header().await?;
        self.wait_rate_limit().await;
        let url = format!("{API_V2_BASE}/order/{order_id}");
        let resp = self
            .apply_common_headers(self.http.delete(url).header(AUTHORIZATION, auth))
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(MarketError::ApiStatus {
                status: status.as_u16(),
                body,
            });
        }
        Ok(())
    }

    pub(super) async fn jwt_v1_header(&self) -> Result<String, MarketError> {
        let guard = self.auth_token.lock().expect("auth_token mutex poisoned");
        let token = guard.clone().ok_or(MarketError::AuthRequired)?;
        Ok(format!("JWT {token}"))
    }

    /// `GET /v2/riven/weapons` — Reference catalog of all Riven-compatible weapons.
    /// When `rank` is `Some(r)` and the item statistics include `mod_rank` buckets, filters strictly to rank `r`.
    pub async fn fetch_item_sales_summary(
        &self,
        slug: &str,
        rank: Option<u32>,
    ) -> Result<ItemSalesSummary, MarketError> {
        self.wait_rate_limit().await;
        let url = format!("{API_V1_BASE}/items/{slug}/statistics");
        let resp = self.apply_common_headers(self.http.get(url)).send().await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(MarketError::ApiStatus {
                status: status.as_u16(),
                body,
            });
        }

        let parsed: V1ItemStatsResponse = resp.json().await?;
        Ok(summarize_item_sales(
            &parsed.payload.statistics_closed,
            Utc::now(),
            rank,
        ))
    }
}

pub fn summarize_item_sales(
    closed: &V1ClosedStatsBuckets,
    now: DateTime<Utc>,
    rank: Option<u32>,
) -> ItemSalesSummary {
    let cutoff_24h = now - ChronoDuration::hours(24);
    let cutoff_7d = now - ChronoDuration::days(7);
    let cutoff_30d = now - ChronoDuration::days(30);

    let has_rank_buckets = closed
        .hours_48
        .iter()
        .chain(closed.days_90.iter())
        .any(|pt| pt.mod_rank.is_some());

    let matches_rank = |pt: &V1StatPoint| -> bool {
        match rank {
            Some(target) if has_rank_buckets => pt.mod_rank == Some(target),
            _ => true,
        }
    };

    let mut sold_today: u64 = 0;
    let mut sum_24h: f64 = 0.0;
    let mut vol_48h: u64 = 0;
    let mut sum_48h: f64 = 0.0;
    let mut latest_sma_48h: Option<(DateTime<Utc>, f64)> = None;
    for pt in closed.hours_48.iter().filter(|p| matches_rank(p)) {
        if let Ok(dt) = DateTime::parse_from_rfc3339(&pt.datetime) {
            let utc = dt.with_timezone(&Utc);
            vol_48h += pt.volume;
            if let Some(avg) = pt.avg_price {
                sum_48h += avg * (pt.volume as f64);
            }
            if let Some(ma) = pt.moving_avg.filter(|v| *v > 0.0) {
                if latest_sma_48h.map(|(prev_dt, _)| utc > prev_dt).unwrap_or(true) {
                    latest_sma_48h = Some((utc, ma));
                }
            }
            if utc >= cutoff_24h {
                sold_today += pt.volume;
                if let Some(avg) = pt.avg_price {
                    sum_24h += avg * (pt.volume as f64);
                }
            }
        }
    }

    let mut sold_week: u64 = 0;
    let mut sum_7d: f64 = 0.0;
    let mut sold_month: u64 = 0;
    let mut sum_30d: f64 = 0.0;
    let mut latest_sma_90d: Option<(DateTime<Utc>, f64)> = None;
    for pt in closed.days_90.iter().filter(|p| matches_rank(p)) {
        if let Ok(dt) = DateTime::parse_from_rfc3339(&pt.datetime) {
            let utc = dt.with_timezone(&Utc);
            if let Some(ma) = pt.moving_avg.filter(|v| *v > 0.0) {
                if latest_sma_90d.map(|(prev_dt, _)| utc > prev_dt).unwrap_or(true) {
                    latest_sma_90d = Some((utc, ma));
                }
            }
            if utc >= cutoff_7d {
                sold_week += pt.volume;
                if let Some(avg) = pt.avg_price {
                    sum_7d += avg * (pt.volume as f64);
                }
            }
            if utc >= cutoff_30d {
                sold_month += pt.volume;
                if let Some(avg) = pt.avg_price {
                    sum_30d += avg * (pt.volume as f64);
                }
            }
        }
    }

    // Keep counts monotonic (e.g. if 90days daily bucket hasn't rolled over today's volume yet)
    sold_week = sold_week.max(sold_today);
    sold_month = sold_month.max(sold_week);

    let round1 = |v: f64| (v * 10.0).round() / 10.0;
    let (avg_price_24h, avg_price_period) = if sold_today > 0 && sum_24h > 0.0 {
        (Some(round1(sum_24h / sold_today as f64)), Some("24h".into()))
    } else if vol_48h > 0 && sum_48h > 0.0 {
        (Some(round1(sum_48h / vol_48h as f64)), Some("48h".into()))
    } else if sold_week > 0 && sum_7d > 0.0 {
        (Some(round1(sum_7d / sold_week as f64)), Some("7d".into()))
    } else if sold_month > 0 && sum_30d > 0.0 {
        (Some(round1(sum_30d / sold_month as f64)), Some("30d".into()))
    } else {
        (None, None)
    };

    let moving_avg = latest_sma_48h
        .or(latest_sma_90d)
        .map(|(_, ma)| round1(ma))
        .or(avg_price_24h);

    ItemSalesSummary {
        sold_today,
        sold_week,
        sold_month,
        avg_price_24h,
        moving_avg,
        avg_price_period,
        mod_rank: if has_rank_buckets { rank } else { None },
    }
}
