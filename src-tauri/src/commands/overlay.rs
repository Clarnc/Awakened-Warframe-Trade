use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, State};

use crate::market::{
    CachedItem, ItemSalesSummary, MarketAuction, SearchRivenAuctionsQuery, TopOrders,
};
use crate::ocr::{self, DetectedModBox, ParsedModCard, ParsedRiven, PixelRect, RivenDetectedStat};
use crate::platform;

use super::settings::build_ocr_config;
use super::state::AppState;
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DebugBorderPayload {
    pub width: u32,
    pub height: u32,
    pub cursor_x: f64,
    pub cursor_y: f64,
    pub detected_box: Option<DetectedModBox>,
    pub card_center_x: Option<f64>,
    pub footer_rect: Option<PixelRect>,
    pub ocr_pass_used: String,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayPriceCheckPayload {
    pub ocr_lines: Vec<String>,
    pub ocr_pass_used: String,
    pub parsed_card: Option<ParsedModCard>,
    pub untradable_name: Option<String>,
    pub untradable_reason: Option<String>,
    pub matches: Vec<CachedItem>,
    pub related_items: Vec<CachedItem>,
    pub selected_item: Option<CachedItem>,
    pub top_orders: Option<TopOrders>,
    pub sales_summary: Option<ItemSalesSummary>,
    pub riven_auctions: Option<Vec<MarketAuction>>,
    pub auto_max_rank: bool,
    pub elapsed_ms: u128,
}

fn card_quality(card: &Option<ParsedModCard>) -> i32 {
    let Some(c) = card else {
        return 0;
    };
    let mut score = (c.stats.len() as i32) * 20 + (c.title_lines.len() as i32) * 8;
    if c.category.is_some() {
        score += 15;
    }
    if c.footer_rect.is_some() {
        score += 15;
    }
    if let Some(ref r) = c.riven {
        score += 40 + (r.stats.len() as i32) * 25;
        for st in &r.stats {
            if let Some(v) = st.value {
                let is_tiny_pct_glitch = st.unit.as_deref() == Some("%") && v.abs() < 8.0;
                if is_tiny_pct_glitch {
                    score -= 12;
                } else {
                    score += 12;
                }
            }
        }
        if r.weapon_slug.is_some() {
            score += 30;
        }
        if r.stats.iter().any(|s| !s.positive) {
            score += 15;
        }
    }
    score
}

struct OverlayScanGuard<'a> {
    slot: &'a Mutex<Option<Instant>>,
    flag: &'a AtomicBool,
    started: Instant,
}

impl Drop for OverlayScanGuard<'_> {
    fn drop(&mut self) {
        if let Ok(mut guard) = self.slot.lock() {
            if *guard == Some(self.started) {
                *guard = None;
                self.flag.store(false, Ordering::SeqCst);
            }
        } else {
            self.flag.store(false, Ordering::SeqCst);
        }
    }
}

/// Captures a generous 880x680 region around the cursor, locates the hovered mod card's
/// description box in pixels (<2ms), runs fast native multi-pass OCR (clean RGB -> Riven
/// purple isolation / luminance SDF recovery -> full-frame safety fallback), detects exact
/// mod/Riven rank from cyan pips, and updates the overlay.
pub async fn run_overlay_price_check(app: &AppHandle) -> Result<OverlayPriceCheckPayload, String> {
    let started = std::time::Instant::now();
    let state = app.state::<AppState>();

    // Single-flight guard (allow takeover automatically only if a prior scan exceeded 10s)
    {
        let mut guard = state
            .overlay_scan_started_at
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(prev) = *guard {
            if prev.elapsed() < Duration::from_secs(10) {
                return Err("Overlay scan already in progress".into());
            }
        }
        *guard = Some(started);
        state.overlay_scanning.store(true, Ordering::SeqCst);
    }
    let _scan_guard = OverlayScanGuard {
        slot: &state.overlay_scan_started_at,
        flag: &state.overlay_scanning,
        started,
    };

    let cache = Arc::clone(&state.cache);
    let market = Arc::clone(&state.market);
    let paddle = Arc::clone(&state.paddle_ocr);
    let ocr_cfg = build_ocr_config(&state);
    let (exclude_from_capture, debug_mode_on) = {
        let s = state.settings.lock().unwrap_or_else(|e| e.into_inner());
        (s.exclude_overlay_from_capture, s.debug_mode)
    };

    // Ensure base PaddleOCR models are present (waits for first-launch download if still running)
    if !paddle.models_installed() {
        let mut starting = paddle.status();
        starting.downloading = true;
        let _ = app.emit("paddle:status", &starting);
        let res = paddle.download_models().await;
        let _ = app.emit("paddle:status", paddle.status());
        res?;
    }

    // Self-heal empty Riven catalog on fresh installs (parallel + bounded to 2.5s, 45s retry cooldown)
    // so the very first Riven price check resolves weapon names & stats without stalling offline scans.
    let need_riven_weapons = cache
        .list_riven_weapons()
        .map(|w| w.is_empty())
        .unwrap_or(true);
    let need_riven_attrs = cache
        .list_riven_attributes()
        .map(|a| a.is_empty())
        .unwrap_or(true);
    if need_riven_weapons || need_riven_attrs {
        static LAST_RIVEN_HEAL: std::sync::OnceLock<std::sync::Mutex<Option<Instant>>> =
            std::sync::OnceLock::new();
        let should_try = {
            let mut guard = LAST_RIVEN_HEAL
                .get_or_init(|| std::sync::Mutex::new(None))
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            let ready = guard
                .map(|t| t.elapsed() >= Duration::from_secs(45))
                .unwrap_or(true);
            if ready {
                *guard = Some(Instant::now());
            }
            ready
        };
        if should_try {
            let w_fut = async {
                if need_riven_weapons {
                    tokio::time::timeout(
                        Duration::from_millis(2500),
                        market.fetch_riven_weapons(),
                    )
                    .await
                    .ok()
                    .and_then(Result::ok)
                } else {
                    None
                }
            };
            let a_fut = async {
                if need_riven_attrs {
                    tokio::time::timeout(
                        Duration::from_millis(2500),
                        market.fetch_riven_attributes(),
                    )
                    .await
                    .ok()
                    .and_then(Result::ok)
                } else {
                    None
                }
            };
            let (weapons_opt, attrs_opt) = tokio::join!(w_fut, a_fut);
            let mut synced = false;
            if let Some(weapons) = weapons_opt {
                if cache.upsert_riven_weapons(&weapons, "en").is_ok() {
                    synced = true;
                }
            }
            if let Some(attrs) = attrs_opt {
                if cache.upsert_riven_attributes(&attrs, "en").is_ok() {
                    synced = true;
                }
            }
            if synced {
                let _ = app.emit("riven-catalog:synced", ());
            }
        }
    }

    // Hide BOTH overlay and debug_border atomically on the Tauri main thread BEFORE capturing
    // so neither pollutes OCR and no cross-thread Win32 Show/Hide deadlocks can occur.
    let hid_any = {
        let (tx, rx) = tokio::sync::oneshot::channel::<bool>();
        let app_c = app.clone();
        let _ = app.run_on_main_thread(move || {
            let mut hid = false;
            for label in ["overlay", "debug_border"] {
                if let Some(win) = app_c.get_webview_window(label) {
                    if win.is_visible().unwrap_or(false) {
                        let _ = win.hide();
                        hid = true;
                    }
                }
            }
            let _ = tx.send(hid);
        });
        tokio::time::timeout(Duration::from_millis(500), rx)
            .await
            .ok()
            .and_then(Result::ok)
            .unwrap_or(false)
    };
    if hid_any {
        // When WDA_EXCLUDEFROMCAPTURE is ON, Windows capture already ignores the overlay (35ms yield).
        // When OFF (visible to screenshots/OBS), wait 120ms so DWM fully clears hidden windows before OCR.
        let wait_ms = if exclude_from_capture { 35 } else { 120 };
        tokio::time::sleep(std::time::Duration::from_millis(wait_ms)).await;
    }

    let show_debug_border = debug_mode_on && ocr_cfg.debug_capture_border;

    let (ocr, mut parsed_card, outcome, cursor, pass_used, capture_meta, detected_box) =
        tokio::time::timeout(
            Duration::from_secs(8),
            tokio::task::spawn_blocking(move || {
            let (raw_frame, cursor) = platform::capture_around_cursor(880, 680)?;
            let capture_meta = (
                raw_frame.screen_x,
                raw_frame.screen_y,
                raw_frame.width,
                raw_frame.height,
                raw_frame.cursor_x,
                raw_frame.cursor_y,
            );
            let riven_weapons = cache.list_riven_weapons().unwrap_or_default();
            let riven_attrs = cache.list_riven_attributes().unwrap_or_default();

            let recognize_frame = |img: &platform::CapturedFrame| -> Result<platform::OcrResult, String> {
                paddle.recognize(img)
            };

            // Helper: runs our fast multi-pass PaddleOCR strategy on either the cropped mod box or full frame.
            let run_passes = |target: &platform::CapturedFrame,
                              off_x: f64,
                              off_y: f64,
                              pre_cx: Option<f64>,
                              is_riven_border: bool,
                              tag: &str|
             -> Result<(platform::OcrResult, Option<ParsedModCard>, i32, String), String> {
                let shift_back = |res: &mut platform::OcrResult| {
                    if off_x.abs() > 0.1 || off_y.abs() > 0.1 {
                        res.cursor_x += off_x;
                        res.cursor_y += off_y;
                        for l in &mut res.lines {
                            l.min_x += off_x;
                            l.max_x += off_x;
                            l.min_y += off_y;
                            l.max_y += off_y;
                            l.center_x += off_x;
                            l.center_y += off_y;
                        }
                    }
                };

                // Pass 1: Upscale compact card crops (~200x200px) by 2.0x before PaddleOCR so
                // 12-14px Warframe stat text becomes 24-28px for DBNet+CRNN (prevents dropped
                // digits like 121.8 -> 1.8, 41.5 -> 4, and clipped -/x prefixes).
                let is_compact_card = target.width <= 360 && target.height <= 360;
                let mut best_ocr = if is_compact_card {
                    let (up, sx1, sy1) = ocr::upscale_rgb(target, 2.0, 2.0);
                    let mut res = recognize_frame(&up)?;
                    platform::rescale_ocr_result(&mut res, sx1, sy1);
                    res
                } else {
                    recognize_frame(target)?
                };
                shift_back(&mut best_ocr);
                let mut best_card = ocr::parse_mod_card(
                    &best_ocr,
                    &riven_weapons,
                    &riven_attrs,
                    pre_cx,
                    is_riven_border,
                );
                let mut best_q = card_quality(&best_card);
                let mut pass_used = format!("{tag}paddle");

                let looks_riven = is_riven_border
                    || best_card.as_ref().map(|c| c.is_riven).unwrap_or(false);

                // Pass 2 (Riven-only purple-channel isolation): run when Pass 1 missed the weapon,
                // missed any positive stat value, or read a suspicious tiny % glitch (< 8%).
                let is_small_crop = target.width <= 440 && target.height <= 440;
                if looks_riven {
                    let riven_incomplete = best_card
                        .as_ref()
                        .and_then(|c| c.riven.as_ref())
                        .map(|r| {
                            let missing_weapon =
                                r.weapon_slug.is_none() && !riven_weapons.is_empty();
                            let expected_pos = if r.riven_name.contains('-') { 3 } else { 2 };
                            let valued_pos = r
                                .stats
                                .iter()
                                .filter(|s| s.positive && s.value.is_some())
                                .count();
                            let has_tiny_pct_glitch = r.stats.iter().any(|s| {
                                s.unit.as_deref() == Some("%")
                                    && s.value.map(|v| v.abs() < 8.0).unwrap_or(false)
                            });
                            missing_weapon
                                || r.stats.len() < expected_pos
                                || valued_pos < expected_pos
                                || has_tiny_pct_glitch
                        })
                        .unwrap_or(true);
                    if riven_incomplete || best_card.is_none() {
                        // Never run 2x purple-isolation on a full 880x680 grid of 30 Rivens;
                        // crop to a single card column around the hovered Riven first (~75ms vs 1500ms).
                        let (iso_src, iso_ox, iso_oy) = if is_small_crop {
                            (target.clone(), 0.0_f64, 0.0_f64)
                        } else {
                            let focus_x = best_card
                                .as_ref()
                                .and_then(|c| c.card_center_x)
                                .unwrap_or(target.cursor_x);
                            let sub = PixelRect {
                                x: (focus_x - 175.0).max(0.0),
                                y: (target.cursor_y - 140.0).max(0.0),
                                w: 350.0,
                                h: 380.0,
                            };
                            let c = ocr::crop_frame_to_rect(target, sub, 0);
                            let dx = (c.screen_x - target.screen_x) as f64;
                            let dy = (c.screen_y - target.screen_y) as f64;
                            (c, dx, dy)
                        };
                        let (iso, sx2, sy2) = ocr::isolate_riven_purple_text(&iso_src);
                        if let Ok(mut ocr2) = recognize_frame(&iso) {
                            platform::rescale_ocr_result(&mut ocr2, sx2, sy2);
                            if iso_ox.abs() > 0.1 || iso_oy.abs() > 0.1 {
                                ocr2.cursor_x += iso_ox;
                                ocr2.cursor_y += iso_oy;
                                for l in &mut ocr2.lines {
                                    l.min_x += iso_ox;
                                    l.max_x += iso_ox;
                                    l.min_y += iso_oy;
                                    l.max_y += iso_oy;
                                    l.center_x += iso_ox;
                                    l.center_y += iso_oy;
                                }
                            }
                            shift_back(&mut ocr2);
                            let card2 = ocr::parse_mod_card(
                                &ocr2,
                                &riven_weapons,
                                &riven_attrs,
                                pre_cx,
                                is_riven_border,
                            );
                            let q2 = card_quality(&card2);
                            if q2 > best_q {
                                best_ocr = ocr2;
                                best_card = card2;
                                best_q = q2;
                                pass_used = format!("{tag}paddle-iso");
                            }
                        }
                    }
                }

                // Pass 3 (Luminance SDF black-on-white recovery): preserves Gold/Bronze/Silver/White text!
                // Only run on compact crops or when Pass 1 produced almost no text at all.
                let needs_sdf = (is_small_crop || best_ocr.lines.len() < 3)
                    && (best_card.is_none()
                        || best_card
                            .as_ref()
                            .map(|c| c.title_lines.is_empty() || (!c.is_riven && c.stats.is_empty()))
                            .unwrap_or(true));
                if needs_sdf {
                    let (pre, sx3, sy3) = ocr::preprocess_for_ocr(target, &ocr_cfg);
                    if let Ok(mut ocr3) = recognize_frame(&pre) {
                        platform::rescale_ocr_result(&mut ocr3, sx3, sy3);
                        shift_back(&mut ocr3);
                        let card3 = ocr::parse_mod_card(
                            &ocr3,
                            &riven_weapons,
                            &riven_attrs,
                            pre_cx,
                            is_riven_border,
                        );
                        let q3 = card_quality(&card3);
                        if q3 > best_q || (best_ocr.lines.len() < 2 && ocr3.lines.len() > best_ocr.lines.len()) {
                            best_ocr = ocr3;
                            best_card = card3;
                            best_q = q3;
                            pass_used = format!("{tag}paddle-sdf");
                        }
                    }
                }

                Ok((best_ocr, best_card, best_q, pass_used))
            };

            // Step 0: Run BOTH fast (<1.5ms) detectors and arbitrate cleanly:
            // - A confident hovered mod card (any Riven, or Primed/Gold/Silver/Bronze mod with
            //   confidence >= 1.70) ALWAYS wins over tooltip detection.
            // - A crisp neutral-bordered Inventory tooltip strictly outside the cursor wins when
            //   no confident mod card was detected (e.g. Inventory / Prime Parts screens).
            let raw_mod_box = ocr::detect_hovered_mod_box(&raw_frame);
            let strong_mod_card = raw_mod_box
                .as_ref()
                .map(|b| b.is_riven_border || b.confidence >= 1.70)
                .unwrap_or(false);
            let raw_tooltip = if strong_mod_card {
                None
            } else {
                ocr::detect_inventory_tooltip_box(&raw_frame)
            };

            let (mut detected_box, mut detected_tooltip) = if raw_tooltip.is_some() {
                (None, raw_tooltip)
            } else {
                (raw_mod_box, None)
            };

            let (mut best_ocr, mut best_card, mut best_q, mut pass_used) =
                if let Some(ref dbox) = detected_box {
                    let cropped = ocr::crop_frame_to_rect(&raw_frame, dbox.desc_box, 12);
                    let ox = (cropped.screen_x - raw_frame.screen_x) as f64;
                    let oy = (cropped.screen_y - raw_frame.screen_y) as f64;
                    let cx = dbox.desc_box.x + dbox.desc_box.w / 2.0;
                    run_passes(&cropped, ox, oy, Some(cx), dbox.is_riven_border, "box+")?
                } else if let Some(tbox) = detected_tooltip {
                    let cropped = ocr::crop_frame_to_rect(&raw_frame, tbox, 6);
                    let ox = (cropped.screen_x - raw_frame.screen_x) as f64;
                    let oy = (cropped.screen_y - raw_frame.screen_y) as f64;
                    run_passes(&cropped, ox, oy, None, false, "tooltip+")?
                } else {
                    let tight_rect = PixelRect {
                        x: (raw_frame.cursor_x - 260.0).max(0.0),
                        y: (raw_frame.cursor_y - 210.0).max(0.0),
                        w: 520.0,
                        h: 460.0,
                    };
                    let tight = ocr::crop_frame_to_rect(&raw_frame, tight_rect, 0);
                    let ox = (tight.screen_x - raw_frame.screen_x) as f64;
                    let oy = (tight.screen_y - raw_frame.screen_y) as f64;
                    run_passes(&tight, ox, oy, None, false, "full+")?
                };

            let mut outcome = cache
                .match_ocr_lines_ex(
                    &best_ocr.lines,
                    best_card.as_ref(),
                    detected_tooltip.is_some(),
                    5,
                )
                .map_err(|e| e.to_string())?;

            // Safety Net: If `detected_box` or `detected_tooltip` cropped onto only a fragment
            // (or missed the Riven weapon name / item title) and yielded no clean match,
            // retry on a tight 420x440 crop centered on the cursor (~3.3x faster than 880x680!).
            let riven_missing_weapon = !riven_weapons.is_empty()
                && best_card
                    .as_ref()
                    .and_then(|c| c.riven.as_ref())
                    .map(|r| r.weapon_slug.is_none())
                    .unwrap_or(false);
            let box_missed = (detected_box.is_some() || detected_tooltip.is_some())
                && ((outcome.matches.is_empty()
                    && outcome.untradable_name.is_none()
                    && !best_card.as_ref().map(|c| c.is_riven).unwrap_or(false))
                    || riven_missing_weapon);

            if box_missed {
                let is_riv = detected_box.as_ref().map(|b| b.is_riven_border).unwrap_or(false);
                let fb_rect = PixelRect {
                    x: (raw_frame.cursor_x - 210.0).max(0.0),
                    y: (raw_frame.cursor_y - 190.0).max(0.0),
                    w: 420.0,
                    h: 440.0,
                };
                let fb_crop = ocr::crop_frame_to_rect(&raw_frame, fb_rect, 0);
                let fb_ox = (fb_crop.screen_x - raw_frame.screen_x) as f64;
                let fb_oy = (fb_crop.screen_y - raw_frame.screen_y) as f64;
                if let Ok((full_ocr, full_card, full_q, full_pass)) =
                    run_passes(&fb_crop, fb_ox, fb_oy, None, is_riv, "fallback+")
                {
                    if let Ok(full_outcome) =
                        cache.match_ocr_lines(&full_ocr.lines, full_card.as_ref(), 5)
                    {
                        let full_weapon_found = full_card
                            .as_ref()
                            .and_then(|c| c.riven.as_ref())
                            .map(|r| r.weapon_slug.is_some())
                            .unwrap_or(false);
                        let full_has_hit = if riven_missing_weapon {
                            full_weapon_found
                        } else {
                            !full_outcome.matches.is_empty()
                                || full_outcome.untradable_name.is_some()
                                || full_card.as_ref().map(|c| c.is_riven).unwrap_or(false)
                        };
                        if full_has_hit || full_q > best_q {
                            best_ocr = full_ocr;
                            best_card = full_card;
                            best_q = full_q;
                            pass_used = full_pass;
                            outcome = full_outcome;
                            if full_has_hit {
                                detected_box = None;
                                detected_tooltip = None;
                            }
                        }
                    }
                }
            }
            if detected_box.is_none() {
                if let Some(tbox) = detected_tooltip {
                    detected_box = Some(DetectedModBox {
                        desc_box: tbox,
                        capacity_box: PixelRect {
                            x: tbox.x,
                            y: tbox.y,
                            w: 0.0,
                            h: 0.0,
                        },
                        is_riven_border: false,
                        confidence: 1.0,
                    });
                }
            }
            let _ = best_q;

            // Cyan Rank-Pip Reader directly on the untouched raw RGB frame!
            if let Some(ref mut card) = best_card {
                // If OCR missed the bottom MR/category pill text, fall back to the bottom of `desc_box`!
                if card.footer_rect.is_none() {
                    if let Some(ref dbox) = detected_box {
                        let est_h = (dbox.desc_box.h * 0.14).clamp(14.0, 26.0);
                        card.footer_rect = Some(PixelRect {
                            x: dbox.desc_box.x + 12.0,
                            y: dbox.desc_box.y + dbox.desc_box.h - est_h - 4.0,
                            w: (dbox.desc_box.w - 24.0).max(20.0),
                            h: est_h,
                        });
                    }
                }

                if let (Some(cx), Some(footer)) = (card.card_center_x, card.footer_rect) {
                    if card.is_riven {
                        let riven_cx = detected_box
                            .as_ref()
                            .map(|d| d.desc_box.x + d.desc_box.w * 0.5)
                            .unwrap_or(cx);
                        let rank = ocr::detect_rank_from_pips(&raw_frame, riven_cx, footer, 8, true)
                            .or_else(|| {
                                detected_box.as_ref().and_then(|dbox| {
                                    ocr::detect_riven_rank_from_desc_box(&raw_frame, dbox.desc_box)
                                })
                            });
                        card.detected_rank = rank;
                        if let Some(ref mut riv) = card.riven {
                            riv.mod_rank = rank;
                        }
                    } else if let Some(max_r) =
                        outcome.matches.first().and_then(|item| item.max_rank)
                    {
                        if (3..=10).contains(&max_r) {
                            card.detected_rank = ocr::detect_rank_from_pips(
                                &raw_frame,
                                cx,
                                footer,
                                max_r as usize,
                                false,
                            );
                        }
                    }
                }
            }

            Ok::<_, String>((
                best_ocr,
                best_card,
                outcome,
                cursor,
                pass_used,
                capture_meta,
                detected_box,
            ))
        }),
        )
        .await
        .map_err(|_| "Overlay OCR timed out after 8s".to_string())?
        .map_err(|e| format!("Capture worker panicked: {e}"))??;

    // If a Riven was detected with a known weapon, fetch initial matching auctions automatically
    let riven_auctions = if let Some(ref riven) = parsed_card.as_ref().and_then(|c| c.riven.as_ref())
    {
        if let Some(ref weapon_slug) = riven.weapon_slug {
            let pos: Vec<String> = riven
                .stats
                .iter()
                .filter(|s| s.positive)
                .map(|s| s.slug.clone())
                .take(3)
                .collect();
            let neg = riven
                .stats
                .iter()
                .find(|s| !s.positive)
                .map(|s| s.slug.clone());
            let query = SearchRivenAuctionsQuery {
                weapon_url_name: weapon_slug.clone(),
                positive_stats: pos,
                negative_stats: neg,
                polarity: None,
                buyout_policy: Some("direct".into()),
                sort_by: Some("price_asc".into()),
            };
            tokio::time::timeout(
                Duration::from_secs(6),
                market.search_riven_auctions(&query),
            )
            .await
            .ok()
            .and_then(Result::ok)
        } else {
            None
        }
    } else {
        None
    };

    let selected_item = outcome.matches.first().cloned();
    let related_items = selected_item
        .as_ref()
        .and_then(|item| state.cache.find_related_component_items(&item.name).ok())
        .unwrap_or_default();

    // If Cyan Rank-Pip Reader confirmed the hovered mod is Max Rank, query Max Rank orders directly!
    let detected_rank = parsed_card.as_ref().and_then(|c| c.detected_rank);
    let auto_max_rank = selected_item
        .as_ref()
        .and_then(|item| item.max_rank)
        .map(|mr| mr > 0 && detected_rank == Some(mr))
        .unwrap_or(false);

    let (top_orders, sales_summary) = if let Some(ref item) = selected_item {
        let rank_filter = if auto_max_rank { item.max_rank } else { None };
        let (orders_res, stats_res) = tokio::join!(
            tokio::time::timeout(
                Duration::from_secs(6),
                market.fetch_top_orders(&item.slug, rank_filter),
            ),
            tokio::time::timeout(
                Duration::from_secs(6),
                market.fetch_item_sales_summary(&item.slug, rank_filter),
            ),
        );
        (
            orders_res.ok().and_then(Result::ok),
            stats_res.ok().and_then(Result::ok),
        )
    } else {
        (None, None)
    };

    let ocr_lines: Vec<String> = ocr
        .lines
        .into_iter()
        .map(|l| {
            format!(
                "{} [x:{:.0} y:{:.0} d:{:.0}]",
                l.text, l.center_x, l.center_y, l.distance_px
            )
        })
        .collect();

    let payload = OverlayPriceCheckPayload {
        ocr_lines,
        ocr_pass_used: pass_used,
        parsed_card: parsed_card.take(),
        untradable_name: outcome.untradable_name,
        untradable_reason: outcome.untradable_reason,
        matches: outcome.matches,
        related_items,
        selected_item,
        top_orders,
        sales_summary,
        riven_auctions,
        auto_max_rank,
        elapsed_ms: started.elapsed().as_millis(),
    };

    // Present debug_border & overlay atomically on the Tauri UI main thread so Win32
    // SetWindowPos / SetWindowDisplayAffinity / Show / Focus never race or deadlock across threads!
    {
        let (done_tx, done_rx) = tokio::sync::oneshot::channel::<()>();
        let app_c = app.clone();
        let payload_c = payload.clone();
        let mon_rect = platform::monitor_rect_from_point(cursor.0, cursor.1);
        let dbg_payload = if show_debug_border {
            let (_sx, _sy, cw, ch, local_cx, local_cy) = capture_meta;
            Some(DebugBorderPayload {
                width: cw,
                height: ch,
                cursor_x: local_cx,
                cursor_y: local_cy,
                detected_box,
                card_center_x: payload.parsed_card.as_ref().and_then(|c| c.card_center_x),
                footer_rect: payload.parsed_card.as_ref().and_then(|c| c.footer_rect),
                ocr_pass_used: payload.ocr_pass_used.clone(),
            })
        } else {
            None
        };

        let _ = app.run_on_main_thread(move || {
            if let Some(debug_win) = app_c.get_webview_window("debug_border") {
                if let Some(ref dbg) = dbg_payload {
                    let (sx, sy, cw, ch, _, _) = capture_meta;
                    let _ = debug_win.set_ignore_cursor_events(true);
                    let _ = debug_win.set_size(PhysicalSize::new(cw, ch));
                    let _ = debug_win.set_position(PhysicalPosition::new(sx, sy));
                    let _ = debug_win.show();
                    platform::set_window_exclude_from_capture(&debug_win, exclude_from_capture);
                    let _ = debug_win.emit("debug-border:update", dbg);
                } else {
                    let _ = debug_win.hide();
                }
            }

            if let Some(overlay) = app_c.get_webview_window("overlay") {
                let (ov_w, ov_h) = overlay
                    .outer_size()
                    .map(|s| (s.width as i32, s.height as i32))
                    .unwrap_or((440, 540));
                let (pos_x, pos_y) = if let Some((mx, my, mw, mh)) = mon_rect {
                    let max_x = mx + (mw as i32) - ov_w - 12;
                    let max_y = my + (mh as i32) - ov_h - 12;
                    let mut x = cursor.0 + 24;
                    if x > max_x {
                        x = cursor.0 - ov_w - 24;
                    }
                    let clamped_x = x.clamp(mx + 12, max_x.max(mx + 12));
                    let clamped_y = (cursor.1 - 60).clamp(my + 12, max_y.max(my + 12));
                    (clamped_x, clamped_y)
                } else {
                    ((cursor.0 + 24).max(16), (cursor.1 - 60).max(16))
                };

                if let Some(st) = app_c.try_state::<AppState>() {
                    let _ = st.overlay_show_seq.fetch_add(1, Ordering::SeqCst);
                    if let Ok(mut shown) = st.overlay_shown_at.lock() {
                        *shown = Some(std::time::Instant::now());
                    }
                }
                let _ = overlay.set_position(PhysicalPosition::new(pos_x, pos_y));
                platform::present_overlay_on_main_thread(&overlay, exclude_from_capture);
                if let Some(st) = app_c.try_state::<AppState>() {
                    if let Ok(mut shown) = st.overlay_shown_at.lock() {
                        *shown = Some(std::time::Instant::now());
                    }
                }
                let _ = overlay.emit("overlay:price-check", &payload_c);
            }
            let _ = done_tx.send(());
        });
        let _ = tokio::time::timeout(Duration::from_millis(800), done_rx).await;
    }

    Ok(payload)
}

#[tauri::command]
pub fn get_related_items(
    slug: String,
    state: State<'_, AppState>,
) -> Result<Vec<CachedItem>, String> {
    state
        .cache
        .find_related_component_items_by_slug(&slug)
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn decode_riven_name_cmd(
    riven_name: String,
    weapon_slug: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<RivenDetectedStat>, String> {
    let attrs = state
        .cache
        .list_riven_attributes()
        .map_err(|e| e.to_string())?;
    let is_melee = weapon_slug.and_then(|slug| {
        state
            .cache
            .list_riven_weapons()
            .ok()?
            .into_iter()
            .find(|w| w.slug == slug)
            .and_then(|w| w.riven_type)
            .map(|t| t.eq_ignore_ascii_case("melee") || t.eq_ignore_ascii_case("zaw"))
    });
    Ok(ocr::decode_riven_name(&riven_name, &attrs, is_melee))
}

#[derive(Debug, Clone, serde::Deserialize, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ItemOfferDraft {
    pub item: CachedItem,
    #[serde(default)]
    pub rank: Option<u32>,
    #[serde(default)]
    pub suggested_platinum: Option<u32>,
}

pub(crate) fn close_overlay_windows(app: &AppHandle) {
    if let Some(overlay) = app.get_webview_window("overlay") {
        let _ = overlay.hide();
    }
    if let Some(debug_win) = app.get_webview_window("debug_border") {
        let _ = debug_win.hide();
    }
}

#[tauri::command]
pub fn send_riven_to_dashboard(riven: ParsedRiven, app: AppHandle) -> Result<(), String> {
    close_overlay_windows(&app);
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
        main_win
            .emit("dashboard:fill-riven", &riven)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub fn send_item_to_dashboard(draft: ItemOfferDraft, app: AppHandle) -> Result<(), String> {
    close_overlay_windows(&app);
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
        main_win
            .emit("dashboard:fill-order", &draft)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
pub async fn scan_screen_price_check(app: AppHandle) -> Result<OverlayPriceCheckPayload, String> {
    run_overlay_price_check(&app).await
}

#[tauri::command]
pub fn hide_overlay_window(app: AppHandle) -> Result<(), String> {
    if let Some(overlay) = app.get_webview_window("overlay") {
        overlay.hide().map_err(|e| e.to_string())?;
    }
    if let Some(debug_win) = app.get_webview_window("debug_border") {
        let _ = debug_win.hide();
    }
    Ok(())
}

#[tauri::command]
pub fn toggle_overlay_window(app: AppHandle) -> Result<bool, String> {
    let overlay = app
        .get_webview_window("overlay")
        .ok_or_else(|| "Overlay window not found".to_string())?;

    let is_visible = overlay.is_visible().map_err(|e| e.to_string())?;
    if is_visible {
        close_overlay_windows(&app);
        Ok(false)
    } else {
        if let Some(st) = app.try_state::<AppState>() {
            if let Ok(mut shown) = st.overlay_shown_at.lock() {
                *shown = Some(std::time::Instant::now());
            }
            let _ = st.overlay_show_seq.fetch_add(1, Ordering::SeqCst);
        }
        platform::bring_overlay_to_front(&overlay);
        Ok(true)
    }
}
