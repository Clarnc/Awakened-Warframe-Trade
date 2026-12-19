use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, State};

use crate::db::ItemCache;
use crate::ee_log::GameLocationKind;
use crate::market::ItemSalesSummary;
use crate::ocr::{self, OcrConfig, PaddleOcrManager};
use crate::platform;

use super::settings::build_ocr_config;
use super::state::AppState;
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelicRewardCard {
    pub slug: String,
    pub name: String,
    pub sma_platinum: Option<f64>,
    pub avg_platinum: Option<f64>,
    pub ducats: Option<u32>,
    pub vaulted: Option<bool>,
    pub thumb: Option<String>,
    pub is_forma: bool,
    pub is_best: bool,
    pub is_best_ducats: bool,
    pub loading: bool,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelicOverlayPayload {
    pub rewards: Vec<RelicRewardCard>,
    pub is_test: bool,
    pub elapsed_ms: u128,
}

pub fn hide_relic_overlay_window_sync(app: &AppHandle) {
    if let Some(st) = app.try_state::<AppState>() {
        st.relic_overlay_seq.fetch_add(1, Ordering::SeqCst);
        st.relic_screen_active.store(false, Ordering::SeqCst);
        if let Ok(mut guard) = st.latest_relic_payload.lock() {
            *guard = None;
        }
    }
    if let Some(win) = app.get_webview_window("relic_overlay") {
        let _ = win.hide();
    }
}

pub fn set_own_relic_reward_hint(app: &AppHandle, item_name: String) {
    if let Some(st) = app.try_state::<AppState>() {
        if let Ok(mut g) = st.last_own_relic_reward.lock() {
            *g = Some((Instant::now(), item_name));
        }
    }
}

fn take_fresh_own_relic_hint(state: &AppState) -> Option<String> {
    state
        .last_own_relic_reward
        .lock()
        .ok()
        .and_then(|mut g| {
            let fresh = g
                .as_ref()
                .map(|(t, _)| t.elapsed() < Duration::from_secs(20))
                .unwrap_or(false);
            if fresh {
                g.take().map(|(_, s)| s)
            } else {
                *g = None;
                None
            }
        })
}

/// Checks if a top-left Warframe header OCR result says `VOID FISSURE / REWARDS`.
pub fn is_void_fissure_rewards_header(text: &str) -> bool {
    let l = text.to_lowercase();
    (l.contains("fissure") && (l.contains("reward") || l.contains("void")))
        || (l.contains("void") && l.contains("rewards"))
}

/// Spawns a lightweight Windows visual watcher that polls ONLY the tiny top-left
/// `VOID FISSURE / REWARDS` header strip (`~0.4ms` Win32 GDI capture + `~6ms` WinRT OCR)
/// every 500ms while in a mission. This bypasses Warframe's 4KB `EE.log` write buffer so
/// the Relic Reward SMA overlay pops up in **< 0.7s** (with ~14s left on the countdown)
/// instead of waiting 5–10s for an `EE.log` flush!
pub fn spawn_relic_screen_watcher(app: AppHandle) {
    #[cfg(not(target_os = "windows"))]
    {
        let _ = app;
        return;
    }
    #[cfg(target_os = "windows")]
    {
        std::thread::Builder::new()
            .name("awt-relic-header-watcher".into())
            .spawn(move || {
                let mut consecutive_misses: u8 = 0;
                loop {
                    let Some(st) = app.try_state::<AppState>() else {
                        std::thread::sleep(Duration::from_secs(1));
                        continue;
                    };
                    let enabled = st
                        .settings
                        .lock()
                        .map(|s| s.relic_reward_overlay)
                        .unwrap_or(false);
                    if !enabled {
                        std::thread::sleep(Duration::from_secs(2));
                        continue;
                    }
                    let in_hub = st
                        .presence
                        .lock()
                        .map(|p| p.state == GameLocationKind::Hub)
                        .unwrap_or(false);
                    if in_hub || platform::warframe_window_rect().is_none() {
                        if st.relic_screen_active.load(Ordering::SeqCst) {
                            hide_relic_overlay_window_sync(&app);
                        }
                        consecutive_misses = 0;
                        std::thread::sleep(Duration::from_secs(2));
                        continue;
                    }

                    if !st.paddle_ocr.models_installed() {
                        std::thread::sleep(Duration::from_secs(2));
                        continue;
                    }

                    let header_found = match platform::capture_warframe_header_strip() {
                        Ok(Some(header_frame)) => {
                            // Fast 0.05ms bright-pixel pre-filter so dark loading screens skip OCR
                            let bright_px = header_frame
                                .rgba
                                .chunks_exact(4)
                                .step_by(4)
                                .filter(|p| p[0] > 125 || p[1] > 125 || p[2] > 125)
                                .count();
                            if bright_px < 12 {
                                false
                            } else {
                                st.paddle_ocr
                                    .recognize_with_max_side(&header_frame, 640)
                                    .map(|r| is_void_fissure_rewards_header(&r.raw_text))
                                    .unwrap_or(false)
                            }
                        }
                        _ => false,
                    };

                    if header_found {
                        consecutive_misses = 0;
                        let already_active = st.relic_screen_active.load(Ordering::SeqCst);
                        let recently_triggered = st
                            .last_relic_trigger_at
                            .lock()
                            .ok()
                            .and_then(|g| *g)
                            .map(|t| t.elapsed() < Duration::from_secs(4))
                            .unwrap_or(false);
                        if !already_active && !recently_triggered {
                            let app_c = app.clone();
                            let hint = take_fresh_own_relic_hint(&st);
                            tauri::async_runtime::spawn(async move {
                                run_relic_reward_price_check(app_c, hint, true).await;
                            });
                        }
                    } else if st.relic_screen_active.load(Ordering::SeqCst) {
                        consecutive_misses = consecutive_misses.saturating_add(1);
                        if consecutive_misses >= 2 {
                            consecutive_misses = 0;
                            hide_relic_overlay_window_sync(&app);
                        }
                    }

                    std::thread::sleep(Duration::from_millis(500));
                }
            })
            .expect("Failed to spawn relic header watcher");
    }
}

#[tauri::command]
pub fn get_latest_relic_rewards(state: State<'_, AppState>) -> Option<RelicOverlayPayload> {
    state
        .latest_relic_payload
        .lock()
        .ok()
        .and_then(|g| g.clone())
}

fn show_and_position_relic_overlay(
    app: &AppHandle,
    mon_x: i32,
    mon_y: i32,
    mon_w: u32,
    mon_h: u32,
    exclude_from_capture: bool,
) {
    if let Some(win) = app.get_webview_window("relic_overlay") {
        let overlay_w = win
            .outer_size()
            .map(|s| s.width as i32)
            .ok()
            .filter(|&w| w > 100)
            .unwrap_or(860);
        let x = mon_x + ((mon_w as i32) - overlay_w) / 2;
        let y = mon_y + (((mon_h as f64) * 0.04).round() as i32).max(20);
        let _ = win.set_always_on_top(true);
        let _ = win.set_ignore_cursor_events(true);
        let _ = win.set_position(PhysicalPosition::new(x, y));
        let _ = win.show();
        platform::set_window_exclude_from_capture(&win, exclude_from_capture);
    }
}

pub fn run_relic_ocr_on_frame(
    frame: &platform::CapturedFrame,
    cache: &ItemCache,
    paddle: &PaddleOcrManager,
    ocr_cfg: &OcrConfig,
    own_reward_hint: Option<&str>,
) -> Result<Vec<crate::db::RelicRewardMatch>, String> {
    if !paddle.models_installed() {
        return Err("PaddleOCR models are still downloading".to_string());
    }

    let frame_w = frame.width as f64;
    let mut combined_lines: Vec<platform::OcrLine> = Vec::new();

    // Pass 1 (~110ms): native-resolution PaddleOCR (PP-OCRv5 ONNX)
    if let Ok(res) = paddle.recognize_with_max_side(frame, 1280) {
        combined_lines.extend(res.lines);
    }

    let mut matched = cache
        .match_relic_reward_ocr_lines(&combined_lines, frame_w, own_reward_hint)
        .map_err(|e| e.to_string())?;

    // Pass 2 (ONLY if < 4 cards): 1.5x upscaled RGB -> PaddleOCR for small/dense text recovery
    if matched.len() < 4 {
        let (up, sx, sy) = ocr::upscale_rgb(frame, 1.5, 1.5);
        if let Ok(mut res2) = paddle.recognize_with_max_side(&up, 1440) {
            platform::rescale_ocr_result(&mut res2, sx, sy);
            combined_lines.extend(res2.lines);
            if let Ok(merged) =
                cache.match_relic_reward_ocr_lines(&combined_lines, frame_w, own_reward_hint)
            {
                if merged.len() >= matched.len() {
                    matched = merged;
                }
            }
        }
    }

    // Pass 3 (emergency fallback ONLY if 0 cards matched): high-contrast Luminance SDF + PaddleOCR
    if matched.is_empty() {
        let (sdf, sx3, sy3) = ocr::preprocess_for_ocr(frame, ocr_cfg);
        if let Ok(mut sdf_res) = paddle.recognize_with_max_side(&sdf, 1280) {
            platform::rescale_ocr_result(&mut sdf_res, sx3, sy3);
            combined_lines.extend(sdf_res.lines);
            if let Ok(merged) =
                cache.match_relic_reward_ocr_lines(&combined_lines, frame_w, own_reward_hint)
            {
                matched = merged;
            }
        }
    }

    Ok(matched)
}

fn run_single_relic_ocr_pass(
    cache: &ItemCache,
    paddle: &PaddleOcrManager,
    ocr_cfg: &OcrConfig,
    own_reward_hint: Option<&str>,
) -> Result<(Vec<crate::db::RelicRewardMatch>, (i32, i32, u32, u32)), String> {
    let (frame, monitor_rect) = platform::capture_relic_reward_band()?;
    let matched = run_relic_ocr_on_frame(&frame, cache, paddle, ocr_cfg, own_reward_hint)?;
    Ok((matched, monitor_rect))
}

fn mark_best_relic_cards(cards: &mut [RelicRewardCard]) {
    for c in cards.iter_mut() {
        c.is_best = false;
        c.is_best_ducats = false;
    }
    let max_sma = cards
        .iter()
        .filter(|c| !c.is_forma)
        .filter_map(|c| c.sma_platinum)
        .fold(0.0_f64, f64::max);
    if max_sma > 0.0 {
        for card in cards.iter_mut() {
            if let Some(p) = card.sma_platinum {
                if (p - max_sma).abs() < 0.05 {
                    card.is_best = true;
                }
            }
        }
    }
    let max_ducats = cards
        .iter()
        .filter(|c| !c.is_forma)
        .filter_map(|c| c.ducats)
        .max()
        .unwrap_or(0);
    if max_ducats > 0 {
        for card in cards.iter_mut() {
            if card.ducats == Some(max_ducats) {
                card.is_best_ducats = true;
            }
        }
    }
}

/// Triggered either by the 500ms `VOID FISSURE / REWARDS` header watcher (`from_visual = true`)
/// OR by `EE.log` (`ProjectionRewardChoice.lua: Got rewards`, `from_visual = false`).
/// Captures the tight center reward text band (`~1ms`), OCRs all 1-4 cards (`~50-170ms`),
/// shows the overlay immediately with any 15-min cached SMA prices, and progressively fills
/// remaining uncached SMA prices live.
pub async fn run_relic_reward_price_check(
    app: AppHandle,
    own_reward_hint: Option<String>,
    from_visual: bool,
) {
    let started = Instant::now();
    let state = app.state::<AppState>();

    // Deduplicate visual + EE.log triggers within 4 seconds
    {
        let mut last = state
            .last_relic_trigger_at
            .lock()
            .expect("last_relic_trigger_at mutex poisoned");
        if let Some(prev) = *last {
            if prev.elapsed() < Duration::from_secs(4) && state.relic_screen_active.load(Ordering::SeqCst) {
                return;
            }
        }
        *last = Some(Instant::now());
    }

    let my_seq = state.relic_overlay_seq.fetch_add(1, Ordering::SeqCst) + 1;
    let cache = Arc::clone(&state.cache);
    let market = Arc::clone(&state.market);
    let paddle = Arc::clone(&state.paddle_ocr);
    if !paddle.models_installed() {
        tracing::info!("Skipping relic reward scan while PaddleOCR models finish downloading");
        return;
    }
    let ocr_cfg = build_ocr_config(&state);
    let exclude_from_capture = {
        let s = state.settings.lock().expect("settings mutex poisoned");
        s.exclude_overlay_from_capture
    };

    // Visual trigger fires when the header is already rendered (120ms settle); EE.log waits 300ms
    let settle_ms = if from_visual { 120 } else { 300 };
    tokio::time::sleep(Duration::from_millis(settle_ms)).await;
    if state.relic_overlay_seq.load(Ordering::SeqCst) != my_seq {
        return;
    }

    let eff_hint = own_reward_hint.or_else(|| take_fresh_own_relic_hint(&state));

    let (mut matched, mut monitor_rect) = {
        let cache_c = Arc::clone(&cache);
        let paddle_c = Arc::clone(&paddle);
        let cfg_c = ocr_cfg.clone();
        let hint_c = eff_hint.clone();
        match tokio::task::spawn_blocking(move || {
            run_single_relic_ocr_pass(&cache_c, &paddle_c, &cfg_c, hint_c.as_deref())
        })
        .await
        {
            Ok(Ok(res)) => res,
            _ => {
                tracing::warn!("Relic reward OCR scan failed");
                return;
            }
        }
    };

    // If cards were still fading in (0 cards detected), do 1 quick 350ms retry
    if matched.is_empty() && state.relic_overlay_seq.load(Ordering::SeqCst) == my_seq {
        tokio::time::sleep(Duration::from_millis(350)).await;
        if state.relic_overlay_seq.load(Ordering::SeqCst) != my_seq {
            return;
        }
        let cache_c = Arc::clone(&cache);
        let paddle_c = Arc::clone(&paddle);
        let cfg_c = ocr_cfg.clone();
        let hint_c = eff_hint.clone();
        if let Ok(Ok((retry_matched, retry_rect))) = tokio::task::spawn_blocking(move || {
            run_single_relic_ocr_pass(&cache_c, &paddle_c, &cfg_c, hint_c.as_deref())
        })
        .await
        {
            if retry_matched.len() > matched.len() {
                matched = retry_matched;
                monitor_rect = retry_rect;
            }
        }
    }

    if matched.is_empty() || state.relic_overlay_seq.load(Ordering::SeqCst) != my_seq {
        tracing::info!("Relic reward OCR detected 0 Prime/Forma cards");
        return;
    }

    state.relic_screen_active.store(true, Ordering::SeqCst);
    let (mon_x, mon_y, mon_w, mon_h) = monitor_rect;

    // Pre-fill any 15-minute cached SMA prices instantaneously (0ms!)
    let mut cards: Vec<RelicRewardCard> = {
        let sma_guard = state.sma_cache.lock().ok();
        matched
            .into_iter()
            .map(|m| {
                if m.is_forma {
                    return RelicRewardCard {
                        slug: m.slug,
                        name: m.name,
                        sma_platinum: None,
                        avg_platinum: None,
                        ducats: m.ducats,
                        vaulted: m.vaulted,
                        thumb: m.thumb,
                        is_forma: true,
                        is_best: false,
                        is_best_ducats: false,
                        loading: false,
                    };
                }
                let cached_summary = sma_guard.as_ref().and_then(|map| {
                    map.get(&m.slug)
                        .filter(|(ts, _)| ts.elapsed() < Duration::from_secs(15 * 60))
                        .map(|(_, s)| s.clone())
                });
                let (sma_p, avg_p, is_loading) = match cached_summary {
                    Some(s) => (s.moving_avg.or(s.avg_price_24h), s.avg_price_24h, false),
                    None => (None, None, true),
                };
                RelicRewardCard {
                    slug: m.slug,
                    name: m.name,
                    sma_platinum: sma_p,
                    avg_platinum: avg_p,
                    ducats: m.ducats,
                    vaulted: m.vaulted,
                    thumb: m.thumb,
                    is_forma: false,
                    is_best: false,
                    is_best_ducats: false,
                    loading: is_loading,
                }
            })
            .collect()
    };

    mark_best_relic_cards(&mut cards);
    let initial_payload = RelicOverlayPayload {
        rewards: cards.clone(),
        is_test: false,
        elapsed_ms: started.elapsed().as_millis(),
    };
    if let Ok(mut g) = state.latest_relic_payload.lock() {
        *g = Some(initial_payload.clone());
    }
    show_and_position_relic_overlay(&app, mon_x, mon_y, mon_w, mon_h, exclude_from_capture);
    let _ = app.emit("relic:rewards", &initial_payload);

    // Fetch uncached SMA summaries progressively, updating the overlay as each arrives!
    let mut fetched_this_run: HashMap<String, Option<ItemSalesSummary>> = HashMap::new();
    for idx in 0..cards.len() {
        if state.relic_overlay_seq.load(Ordering::SeqCst) != my_seq {
            return;
        }
        if !cards[idx].loading || cards[idx].is_forma {
            continue;
        }
        let slug = cards[idx].slug.clone();
        let summary = if let Some(prev) = fetched_this_run.get(&slug) {
            prev.clone()
        } else {
            let fetched = market.fetch_item_sales_summary(&slug, None).await.ok();
            if let Some(ref s) = fetched {
                if let Ok(mut cache_map) = state.sma_cache.lock() {
                    cache_map.insert(slug.clone(), (Instant::now(), s.clone()));
                }
            }
            fetched_this_run.insert(slug.clone(), fetched.clone());
            fetched
        };

        if let Some(s) = summary {
            cards[idx].sma_platinum = s.moving_avg.or(s.avg_price_24h);
            cards[idx].avg_platinum = s.avg_price_24h;
        }
        cards[idx].loading = false;
        mark_best_relic_cards(&mut cards);

        if state.relic_overlay_seq.load(Ordering::SeqCst) != my_seq {
            return;
        }
        let prog_payload = RelicOverlayPayload {
            rewards: cards.clone(),
            is_test: false,
            elapsed_ms: started.elapsed().as_millis(),
        };
        if let Ok(mut g) = state.latest_relic_payload.lock() {
            *g = Some(prog_payload.clone());
        }
        let _ = app.emit("relic:rewards", &prog_payload);
    }
}

#[tauri::command]
pub async fn trigger_test_relic_overlay(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let my_seq = state.relic_overlay_seq.fetch_add(1, Ordering::SeqCst) + 1;
    let exclude_from_capture = state
        .settings
        .lock()
        .expect("settings mutex poisoned")
        .exclude_overlay_from_capture;

    // Resolve monitor bounds instantly from the main/relic window (no screenshot capture needed!)
    let (mon_x, mon_y, mon_w, mon_h) = app
        .get_webview_window("main")
        .or_else(|| app.get_webview_window("relic_overlay"))
        .and_then(|w| w.current_monitor().ok().flatten())
        .map(|m| {
            let pos = m.position();
            let sz = m.size();
            (pos.x, pos.y, sz.width, sz.height)
        })
        .unwrap_or((0, 0, 1920, 1080));

    let sample = RelicOverlayPayload {
        rewards: vec![
            RelicRewardCard {
                slug: "forma_blueprint".into(),
                name: "Forma Blueprint".into(),
                sma_platinum: None,
                avg_platinum: None,
                ducats: None,
                vaulted: None,
                thumb: None,
                is_forma: true,
                is_best: false,
                is_best_ducats: false,
                loading: false,
            },
            RelicRewardCard {
                slug: "bronco_prime_barrel".into(),
                name: "Bronco Prime Barrel".into(),
                sma_platinum: Some(4.5),
                avg_platinum: Some(4.5),
                ducats: Some(45),
                vaulted: Some(false),
                thumb: None,
                is_forma: false,
                is_best: false,
                is_best_ducats: false,
                loading: false,
            },
            RelicRewardCard {
                slug: "daikyu_prime_upper_limb".into(),
                name: "Daikyu Prime Upper Limb".into(),
                sma_platinum: Some(14.0),
                avg_platinum: Some(13.5),
                ducats: Some(45),
                vaulted: Some(false),
                thumb: None,
                is_forma: false,
                is_best: false,
                is_best_ducats: false,
                loading: false,
            },
            RelicRewardCard {
                slug: "caliban_prime_blueprint".into(),
                name: "Caliban Prime Blueprint".into(),
                sma_platinum: Some(38.5),
                avg_platinum: Some(39.0),
                ducats: Some(100),
                vaulted: Some(false),
                thumb: None,
                is_forma: false,
                is_best: true,
                is_best_ducats: true,
                loading: false,
            },
        ],
        is_test: true,
        elapsed_ms: 0,
    };

    if let Ok(mut g) = state.latest_relic_payload.lock() {
        *g = Some(sample.clone());
    }
    show_and_position_relic_overlay(&app, mon_x, mon_y, mon_w, mon_h, exclude_from_capture);
    let _ = app.emit("relic:rewards", &sample);

    let app_clone = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(6)).await;
        if let Some(st) = app_clone.try_state::<AppState>() {
            if st.relic_overlay_seq.load(Ordering::SeqCst) == my_seq {
                hide_relic_overlay_window_sync(&app_clone);
            }
        }
    });
    Ok(())
}
