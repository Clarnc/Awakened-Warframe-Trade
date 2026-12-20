use reqwest::header::AUTHORIZATION;

use super::client::{MarketClient, MarketError, API_V1_BASE, API_V2_BASE};
use super::models::{
    CreateRivenAuctionRequest, LichWeapon, MarketAuction, RivenAttribute, RivenWeapon,
    SearchLichAuctionsQuery, SearchRivenAuctionsQuery, UpdateAuctionRequest, V1AuctionsResponse,
    V1ChatMessagesResponse, V1ChatsResponse, V1SingleAuctionResponse, V2LichWeapon, WfmChat,
    WfmChatMessage,
};

impl MarketClient {
    pub async fn fetch_riven_weapons(&self) -> Result<Vec<RivenWeapon>, MarketError> {
        let url = format!("{API_V2_BASE}/riven/weapons");
        self.send_and_parse(self.http.get(url)).await
    }

    /// `GET /v2/riven/attributes` — Reference catalog of all Riven stat attributes.
    pub async fn fetch_riven_attributes(&self) -> Result<Vec<RivenAttribute>, MarketError> {
        let url = format!("{API_V2_BASE}/riven/attributes");
        self.send_and_parse(self.http.get(url)).await
    }

    /// `GET /v1/profile/{user_slug}/auctions` — Fetch active auctions/contracts for a user.
    pub async fn fetch_user_auctions(
        &self,
        user_slug: &str,
    ) -> Result<Vec<MarketAuction>, MarketError> {
        self.wait_rate_limit().await;
        let url = format!("{API_V1_BASE}/profile/{user_slug}/auctions");
        let mut req = self.http.get(url);
        if let Ok(auth) = self.jwt_v1_header().await {
            req = req.header(AUTHORIZATION, auth);
        }
        let resp = self.apply_common_headers(req).send().await?;
        let status = resp.status();
        if !status.is_success() {
            let body = resp.text().await.unwrap_or_default();
            return Err(MarketError::ApiStatus {
                status: status.as_u16(),
                body,
            });
        }
        let parsed: V1AuctionsResponse = resp.json().await?;
        Ok(parsed.payload.auctions)
    }

    async fn fetch_riven_search_page(
        &self,
        params: &[(&str, String)],
    ) -> Result<Vec<MarketAuction>, MarketError> {
        self.wait_rate_limit().await;
        let url = format!("{API_V1_BASE}/auctions/search");
        let resp = self
            .apply_common_headers(self.http.get(url).query(params))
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
        let parsed: V1AuctionsResponse = resp.json().await?;
        Ok(parsed.payload.auctions)
    }

    /// `GET /v1/auctions/search` — Search live Riven auctions on Warframe.market.
    /// When a broad weapon search hits Warframe.market's hard 100-result cap (often filled with
    /// offline sellers) and no specific polarity was chosen, fans out across the 3 Riven polarities
    /// (`madurai`, `vazarin`, `naramon`) and merges unique results so online/in-game listings past
    /// rank 100 are surfaced just like on the website.
    pub async fn search_riven_auctions(
        &self,
        query: &SearchRivenAuctionsQuery,
    ) -> Result<Vec<MarketAuction>, MarketError> {
        let sort_by = query
            .sort_by
            .clone()
            .unwrap_or_else(|| "price_asc".to_string());
        let mut params: Vec<(&str, String)> = vec![
            ("type", "riven".to_string()),
            ("weapon_url_name", query.weapon_url_name.clone()),
            ("sort_by", sort_by.clone()),
        ];

        if !query.positive_stats.is_empty() {
            params.push(("positive_stats", query.positive_stats.join(",")));
        }
        if let Some(ref neg) = query.negative_stats {
            if !neg.trim().is_empty() {
                params.push(("negative_stats", neg.trim().to_string()));
            }
        }
        let has_polarity = query
            .polarity
            .as_deref()
            .map(|p| !p.trim().is_empty() && p != "any")
            .unwrap_or(false);
        if has_polarity {
            if let Some(ref pol) = query.polarity {
                params.push(("polarity", pol.trim().to_string()));
            }
        }
        if let Some(ref policy) = query.buyout_policy {
            if !policy.trim().is_empty() && policy != "all" {
                params.push(("buyout_policy", policy.trim().to_string()));
            }
        }

        let mut auctions = self.fetch_riven_search_page(&params).await?;

        let online_count = auctions
            .iter()
            .filter(|a| {
                a.owner
                    .as_ref()
                    .and_then(|o| o.status.as_deref())
                    .map(|s| s.eq_ignore_ascii_case("ingame") || s.eq_ignore_ascii_case("online"))
                    .unwrap_or(false)
            })
            .count();

        // If WFM's 100-item cap was saturated by offline listings, fan out across the 3 Riven
        // polarities (each gets its own 100-item window -> up to 300 unique auctions!).
        if auctions.len() >= 100 && !has_polarity && online_count < 15 {
            let mut seen: std::collections::HashSet<String> =
                auctions.iter().map(|a| a.id.clone()).collect();
            for pol in ["madurai", "vazarin", "naramon"] {
                let mut pol_params = params.clone();
                pol_params.push(("polarity", pol.to_string()));
                if let Ok(extra) = self.fetch_riven_search_page(&pol_params).await {
                    for a in extra {
                        if seen.insert(a.id.clone()) {
                            auctions.push(a);
                        }
                    }
                }
            }
            if sort_by == "price_asc" {
                auctions.sort_by_key(|a| a.buyout_price.unwrap_or(a.starting_price));
            } else if sort_by == "price_desc" {
                auctions.sort_by(|a, b| {
                    b.buyout_price
                        .unwrap_or(b.starting_price)
                        .cmp(&a.buyout_price.unwrap_or(a.starting_price))
                });
            }
        }

        Ok(auctions)
    }

    /// `GET /v2/lich/weapons` or `/v2/sister/weapons` — Fetches Kuva Lich or Tenet Sister weapons.
    pub async fn fetch_lich_weapons(
        &self,
        auction_type: &str,
    ) -> Result<Vec<LichWeapon>, MarketError> {
        let segment = if auction_type.eq_ignore_ascii_case("sister") {
            "sister"
        } else {
            "lich"
        };
        let url = format!("{API_V2_BASE}/{segment}/weapons");
        let raw: Vec<V2LichWeapon> = self.send_and_parse(self.http.get(url)).await?;
        Ok(raw
            .into_iter()
            .map(|w| {
                let loc = w.i18n.get("en").or_else(|| w.i18n.values().next());
                let item_name = loc
                    .map(|l| l.name.clone())
                    .filter(|n| !n.trim().is_empty())
                    .unwrap_or_else(|| {
                        w.slug
                            .split('_')
                            .filter(|s| !s.is_empty())
                            .map(|s| {
                                let mut c = s.chars();
                                match c.next() {
                                    Some(f) => format!("{}{}", f.to_uppercase(), c.as_str()),
                                    None => String::new(),
                                }
                            })
                            .collect::<Vec<_>>()
                            .join(" ")
                    });
                LichWeapon {
                    id: w.id,
                    url_name: w.slug,
                    item_name,
                    icon: loc.and_then(|l| l.icon.clone()),
                    thumb: loc.and_then(|l| l.thumb.clone()),
                }
            })
            .collect())
    }

    /// `GET /v1/auctions/search?type=lich|sister` — Search live Kuva Lich / Tenet Sister auctions.
    pub async fn search_lich_auctions(
        &self,
        query: &SearchLichAuctionsQuery,
    ) -> Result<Vec<MarketAuction>, MarketError> {
        self.wait_rate_limit().await;
        let kind = if query.auction_type.eq_ignore_ascii_case("sister") {
            "sister"
        } else {
            "lich"
        };
        let url = format!("{API_V1_BASE}/auctions/search");
        let mut params: Vec<(&str, String)> = vec![
            ("type", kind.to_string()),
            (
                "sort_by",
                query
                    .sort_by
                    .clone()
                    .unwrap_or_else(|| "price_asc".to_string()),
            ),
        ];

        if let Some(ref w) = query.weapon_url_name {
            if !w.trim().is_empty() {
                params.push(("weapon_url_name", w.trim().to_string()));
            }
        }
        if let Some(ref el) = query.element {
            if !el.trim().is_empty() && el != "any" {
                params.push(("element", el.trim().to_lowercase()));
            }
        }
        if let Some(dmg) = query.damage_min {
            if dmg >= 25 {
                params.push(("damage_min", dmg.min(60).to_string()));
            }
        }
        if let Some(eph) = query.having_ephemera {
            params.push(("having_ephemera", if eph { "true" } else { "false" }.to_string()));
        }
        if let Some(ref policy) = query.buyout_policy {
            if !policy.trim().is_empty() && policy != "all" {
                params.push(("buyout_policy", policy.trim().to_string()));
            }
        }

        let resp = self
            .apply_common_headers(self.http.get(url).query(&params))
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
        let parsed: V1AuctionsResponse = resp.json().await?;
        Ok(parsed.payload.auctions)
    }

    /// `POST /v1/auctions/create` — Create a new Riven auction/direct-sale contract.
    pub async fn create_riven_auction(
        &self,
        req_data: &CreateRivenAuctionRequest,
    ) -> Result<MarketAuction, MarketError> {
        let auth = self.jwt_v1_header().await?;
        self.wait_rate_limit().await;
        let url = format!("{API_V1_BASE}/auctions/create");
        let body = serde_json::json!({
            "item": {
                "type": "riven",
                "weapon_url_name": req_data.weapon_url_name,
                "name": req_data.name,
                "mastery_level": req_data.mastery_level,
                "re_rolls": req_data.re_rolls,
                "mod_rank": req_data.mod_rank,
                "polarity": req_data.polarity,
                "attributes": req_data.attributes,
            },
            "starting_price": req_data.starting_price,
            "buyout_price": req_data.buyout_price,
            "minimal_reputation": req_data.minimal_reputation,
            "private": false,
            "note": req_data.note,
        });

        let resp = self
            .apply_common_headers(
                self.http
                    .post(url)
                    .header(AUTHORIZATION, auth)
                    .json(&body),
            )
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(MarketError::ApiStatus {
                status: status.as_u16(),
                body: err_body,
            });
        }
        let parsed: V1SingleAuctionResponse = resp.json().await?;
        Ok(parsed.payload.auction)
    }

    /// `PUT /v1/auctions/entry/{id}` — Update price and/or note on one of your active auctions.
    pub async fn update_auction(
        &self,
        auction_id: &str,
        req_data: &UpdateAuctionRequest,
    ) -> Result<MarketAuction, MarketError> {
        let auth = self.jwt_v1_header().await?;
        self.wait_rate_limit().await;
        let url = format!("{API_V1_BASE}/auctions/entry/{auction_id}");
        let mut body = serde_json::json!({
            "starting_price": req_data.starting_price,
            "buyout_price": req_data.buyout_price,
            "note": req_data.note,
        });
        if let Some(min_rep) = req_data.minimal_reputation {
            body["minimal_reputation"] = serde_json::json!(min_rep);
        }
        if let Some(vis) = req_data.visible {
            body["visible"] = serde_json::json!(vis);
        }

        let resp = self
            .apply_common_headers(
                self.http
                    .put(url)
                    .header(AUTHORIZATION, auth)
                    .json(&body),
            )
            .send()
            .await?;
        let status = resp.status();
        if !status.is_success() {
            let err_body = resp.text().await.unwrap_or_default();
            return Err(MarketError::ApiStatus {
                status: status.as_u16(),
                body: err_body,
            });
        }
        let parsed: V1SingleAuctionResponse = resp.json().await?;
        Ok(parsed.payload.auction)
    }

    /// `PUT /v1/auctions/entry/{id}/close` — Close one of your active auctions.
    pub async fn close_auction(&self, auction_id: &str) -> Result<(), MarketError> {
        let auth = self.jwt_v1_header().await?;
        self.wait_rate_limit().await;
        let url = format!("{API_V1_BASE}/auctions/entry/{auction_id}/close");
        let resp = self
            .apply_common_headers(self.http.put(url).header(AUTHORIZATION, auth))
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

    /// `GET /v1/im/chats` — Fetches all active Warframe.market DM threads for the signed-in user.
    pub async fn fetch_chats(&self) -> Result<Vec<WfmChat>, MarketError> {
        let auth = self.jwt_v1_header().await?;
        self.wait_rate_limit().await;
        let url = format!("{API_V1_BASE}/im/chats");
        let resp = self
            .apply_common_headers(self.http.get(url).header(AUTHORIZATION, auth))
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
        let mut parsed: V1ChatsResponse = resp.json().await?;
        parsed
            .payload
            .chats
            .sort_by(|a, b| b.last_update.cmp(&a.last_update));
        Ok(parsed.payload.chats)
    }

    /// `GET /v1/im/chats/{chat_id}` — Fetches message history for a specific Warframe.market DM thread.
    pub async fn fetch_chat_messages(
        &self,
        chat_id: &str,
    ) -> Result<Vec<WfmChatMessage>, MarketError> {
        let auth = self.jwt_v1_header().await?;
        self.wait_rate_limit().await;
        let url = format!("{API_V1_BASE}/im/chats/{chat_id}");
        let resp = self
            .apply_common_headers(self.http.get(url).header(AUTHORIZATION, auth))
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
        let mut parsed: V1ChatMessagesResponse = resp.json().await?;
        parsed.payload.messages.sort_by(|a, b| {
            let a_ts = a
                .send_date
                .as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.timestamp_millis());
            let b_ts = b
                .send_date
                .as_deref()
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok())
                .map(|dt| dt.timestamp_millis());
            match (a_ts, b_ts) {
                (Some(x), Some(y)) => x.cmp(&y),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.send_date.cmp(&b.send_date),
            }
        });
        Ok(parsed.payload.messages)
    }

    /// `GET /v2/user/{slug}` — Resolves a Warframe.market player's internal `id` from their in-game name.
    pub async fn fetch_user_id_by_name(&self, ingame_name: &str) -> Result<String, MarketError> {
        let slug = ingame_name
            .trim()
            .to_lowercase()
            .replace(' ', "_");
        if slug.is_empty() {
            return Err(MarketError::ApiPayload("Player name cannot be empty".into()));
        }
        let url = format!("{API_V2_BASE}/user/{slug}");
        let val: serde_json::Value = self.send_and_parse(self.http.get(url)).await?;
        val.get("id")
            .and_then(|v| v.as_str())
            .filter(|s| !s.is_empty())
            .map(|s| s.to_string())
            .ok_or_else(|| {
                MarketError::ApiPayload(format!("Could not find Warframe.market user '{ingame_name}'"))
            })
    }

    /// `POST /v1/im/chats` — Creates (or retrieves) a Warframe.market DM thread with `user_id`.
    pub async fn start_chat_with_user(&self, user_id: &str) -> Result<WfmChat, MarketError> {
        let auth = self.jwt_v1_header().await?;
        self.wait_rate_limit().await;
        let url = format!("{API_V1_BASE}/im/chats");
        let resp = self
            .apply_common_headers(
                self.http
                    .post(url)
                    .header(AUTHORIZATION, auth)
                    .json(&serde_json::json!({ "user_id": user_id })),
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
        let val: serde_json::Value = resp.json().await?;
        if let Some(chat_val) = val.pointer("/payload/chat").or_else(|| val.get("payload")) {
            if let Ok(chat) = serde_json::from_value::<WfmChat>(chat_val.clone()) {
                if !chat.id.is_empty() {
                    return Ok(chat);
                }
            }
        }
        // Fallback: re-fetch chats and locate the newly created thread by participant user_id
        let chats = self.fetch_chats().await?;
        chats
            .into_iter()
            .find(|c| c.chat_with.iter().any(|u| u.id == user_id))
            .ok_or_else(|| {
                MarketError::ApiPayload(
                    "Chat was requested on Warframe.market, but no thread was returned".into(),
                )
            })
    }

    /// `DELETE /v1/im/chats/{chat_id}` — Deletes/closes a Warframe.market DM conversation.
    pub async fn delete_chat(&self, chat_id: &str) -> Result<(), MarketError> {
        let auth = self.jwt_v1_header().await?;
        self.wait_rate_limit().await;
        let url = format!("{API_V1_BASE}/im/chats/{chat_id}");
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
}
