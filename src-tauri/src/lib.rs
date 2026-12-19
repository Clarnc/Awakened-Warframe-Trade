pub mod commands;
pub mod db;
pub mod ee_log;
pub mod market;
pub mod ocr;
pub mod platform;
pub mod updater;

use std::str::FromStr;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

use commands::{AppState, TrayMenuHandles};
use db::ItemCache;
use ee_log::GamePresenceState;
use market::{MarketClient, Platform, WfmStatusManager};
use ocr::PaddleOcrManager;

/// Gracefully shuts down the application: immediately hides all windows for an instant UI feel,
/// sets Warframe.market status to Offline (`invisible`) over WebSocket (bounded to 1.8s),
/// checkpoints SQLite WAL, and exits cleanly with code 0.
fn graceful_exit_app(app: &tauri::AppHandle) {
    if let Some(st) = app.try_state::<AppState>() {
        if st.exiting.swap(true, Ordering::SeqCst) {
            return;
        }
    }
    for label in ["main", "overlay", "debug_border", "relic_overlay"] {
        if let Some(win) = app.get_webview_window(label) {
            let _ = win.hide();
        }
    }
    let app_handle = app.clone();
    tauri::async_runtime::spawn(async move {
        if let Some(st) = app_handle.try_state::<AppState>() {
            st.ws_status
                .shutdown_offline(std::time::Duration::from_millis(1800))
                .await;
            st.cache.checkpoint();
        }
        app_handle.exit(0);
    });
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Enforce single instance BEFORE initializing WebView2, SQLite, or hotkeys.
    // If another instance is already running, it is signaled to show/focus its Dashboard and we exit.
    let Some(mut single_instance_guard) = platform::acquire_single_instance() else {
        return;
    };

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "awakened_warframe_trade_lib=info".into()),
        )
        .init();

    tauri::Builder::default()
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, shortcut, event| {
                    if event.state() != ShortcutState::Pressed {
                        return;
                    }
                    let Some(st) = app.try_state::<AppState>() else {
                        return;
                    };
                    let matches_active = *st
                        .active_shortcut
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        == *shortcut;

                    if !matches_active {
                        return;
                    }

                    // Drop rapid key-repeat / mash presses while a scan is actively running
                    // or within 250ms of the previous accepted trigger (lock-free, zero task spam).
                    if st.overlay_scanning.load(Ordering::SeqCst) {
                        return;
                    }
                    let now_ms = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map(|d| d.as_millis() as u64)
                        .unwrap_or(0);
                    let prev_ms = st.last_hotkey_ms.load(Ordering::SeqCst);
                    if now_ms.saturating_sub(prev_ms) < 250 {
                        return;
                    }
                    if st
                        .last_hotkey_ms
                        .compare_exchange(prev_ms, now_ms, Ordering::SeqCst, Ordering::SeqCst)
                        .is_err()
                    {
                        return;
                    }

                    // Dispatch to the single serialized overlay worker (capacity 1)
                    let _ = st.overlay_scan_tx.try_send(());
                })
                .build(),
        )
        .setup(move |app| {
            // Wake & focus the existing Dashboard window if the user launches the .exe a second time
            {
                let wake_app = app.handle().clone();
                single_instance_guard.spawn_wake_listener(move || {
                    let app_c = wake_app.clone();
                    let _ = wake_app.run_on_main_thread(move || {
                        if let Some(main_win) = app_c.get_webview_window("main") {
                            let _ = main_win.unminimize();
                            let _ = main_win.show();
                            let _ = main_win.set_focus();
                        }
                    });
                });
                // Keep the kernel mutex handle alive for the entire lifetime of the process
                std::mem::forget(single_instance_guard);
            }

            let app_data_dir = app
                .path()
                .app_data_dir()
                .expect("Failed to resolve app data directory");
            let db_path = app_data_dir.join("cache.db");
            let tessdata_dir = app_data_dir.join("tessdata");
            let paddle_dir = app_data_dir.join("paddle_models");
            let _ = std::fs::create_dir_all(&tessdata_dir);
            let paddle_ocr = Arc::new(PaddleOcrManager::new(paddle_dir));

            let cache = Arc::new(ItemCache::open(&db_path).expect("Failed to open SQLite cache"));
            let market = Arc::new(
                MarketClient::new(Platform::Pc, "en").expect("Failed to initialize MarketClient"),
            );

            let mut loaded_settings = cache.load_app_settings().unwrap_or_default();
            // Always reflect actual OS startup registry state in case user toggled it in Task Manager
            loaded_settings.start_with_windows = platform::is_autostart_enabled();
            let parsed_shortcut = Shortcut::from_str(&loaded_settings.price_check_hotkey)
                .unwrap_or_else(|_| Shortcut::new(Some(Modifiers::ALT), Code::KeyD));

            // When auto-launched by Windows at login (`--autostart`), keep the Dashboard tucked in the tray
            if std::env::args().any(|a| a == "--autostart") {
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.hide();
                }
            }

            let settings = Arc::new(Mutex::new(loaded_settings));
            let presence = Arc::new(Mutex::new(GamePresenceState::default()));
            let ws_status = WfmStatusManager::spawn(app.handle().clone(), Arc::clone(&presence));

            // Restore saved Warframe.market session token SYNCHRONOUSLY before UI commands can run
            let restored_auth = cache.load_auth_session().ok().flatten();
            if let Some(ref session) = restored_auth {
                market.set_auth_token_sync(Some(session.token.clone()));
                ws_status.set_auth_token(Some(session.token.clone()));
            }

            // Single serialized worker for global-shortcut overlay scans (prevents concurrent
            // hide/show/OCR/Win32 races even if the user mashes the hotkey rapidly).
            let (overlay_scan_tx, mut overlay_scan_rx) = tokio::sync::mpsc::channel::<()>(1);
            {
                let scan_app = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    while overlay_scan_rx.recv().await.is_some() {
                        if let Err(err) = commands::run_overlay_price_check(&scan_app).await {
                            tracing::warn!("Price check hotkey failed: {err}");
                        }
                        // Drain any stray queued trigger that arrived right before completion
                        while overlay_scan_rx.try_recv().is_ok() {}
                    }
                });
            }

            // Register AppState IMMEDIATELY (before any background queries/watchers) so embedded
            // release-build WebViews never race ahead of `.manage(AppState)` on startup!
            app.manage(AppState {
                market: Arc::clone(&market),
                cache: Arc::clone(&cache),
                settings: Arc::clone(&settings),
                presence: Arc::clone(&presence),
                ws_status: Arc::clone(&ws_status),
                paddle_ocr: Arc::clone(&paddle_ocr),
                cached_auth: Mutex::new(restored_auth),
                active_shortcut: Mutex::new(parsed_shortcut),
                overlay_shown_at: Mutex::new(None),
                overlay_show_seq: std::sync::atomic::AtomicU64::new(0),
                overlay_scanning: std::sync::atomic::AtomicBool::new(false),
                overlay_scan_started_at: Mutex::new(None),
                overlay_scan_tx,
                last_hotkey_ms: std::sync::atomic::AtomicU64::new(0),
                exiting: std::sync::atomic::AtomicBool::new(false),
                tray_menu: Mutex::new(None),
                latest_relic_payload: Mutex::new(None),
                relic_overlay_seq: std::sync::atomic::AtomicU64::new(0),
                relic_screen_active: std::sync::atomic::AtomicBool::new(false),
                last_relic_trigger_at: Mutex::new(None),
                last_own_relic_reward: Mutex::new(None),
                sma_cache: Mutex::new(std::collections::HashMap::new()),
                tessdata_dir,
            });
            let _ = app.emit("app:ready", ());
            commands::spawn_auto_bump_worker(app.handle().clone());
            commands::spawn_wfm_dm_poller(app.handle().clone());

            // Build native System Tray icon & quick-toggle popup menu
            {
                let initial = settings.lock().expect("settings mutex poisoned").clone();
                if let (
                    Ok(item_toggle),
                    Ok(sep1),
                    Ok(item_notif),
                    Ok(item_afk),
                    Ok(item_dnd),
                    Ok(item_adaptive),
                    Ok(item_hide_tray),
                    Ok(sep2),
                    Ok(item_reset_hotkey),
                    Ok(item_quit),
                ) = (
                    MenuItem::with_id(app, "tray-toggle-main", "Show / Hide Dashboard", true, None::<&str>),
                    PredefinedMenuItem::separator(app),
                    CheckMenuItem::with_id(
                        app,
                        "tray-notifications",
                        "Notifications",
                        true,
                        initial.ingame_notifications,
                        None::<&str>,
                    ),
                    CheckMenuItem::with_id(
                        app,
                        "tray-afk",
                        format!("AFK Auto-Offline ({}m)", initial.afk_timeout_minutes),
                        true,
                        initial.afk_check_enabled,
                        None::<&str>,
                    ),
                    CheckMenuItem::with_id(
                        app,
                        "tray-dnd",
                        "Do Not Disturb (DND)",
                        true,
                        initial.dnd_mode,
                        None::<&str>,
                    ),
                    CheckMenuItem::with_id(
                        app,
                        "tray-adaptive",
                        "Adaptive WFM Status",
                        true,
                        initial.adaptive_wfm_status,
                        None::<&str>,
                    ),
                    CheckMenuItem::with_id(
                        app,
                        "tray-hide-to-tray",
                        "Close Button Hides to Tray",
                        true,
                        initial.hide_to_tray,
                        None::<&str>,
                    ),
                    PredefinedMenuItem::separator(app),
                    MenuItem::with_id(
                        app,
                        "tray-reset-hotkey",
                        "Reset Overlay Hotkey",
                        true,
                        None::<&str>,
                    ),
                    MenuItem::with_id(app, "tray-quit", "Quit", true, None::<&str>),
                ) {
                    if let Ok(tray_menu) = Menu::with_items(
                        app,
                        &[
                            &item_toggle,
                            &sep1,
                            &item_notif,
                            &item_afk,
                            &item_dnd,
                            &item_adaptive,
                            &item_hide_tray,
                            &sep2,
                            &item_reset_hotkey,
                            &item_quit,
                        ],
                    ) {
                        if let Some(st) = app.try_state::<AppState>() {
                            if let Ok(mut guard) = st.tray_menu.lock() {
                                *guard = Some(TrayMenuHandles {
                                    notifications: item_notif.clone(),
                                    afk_check: item_afk.clone(),
                                    dnd: item_dnd.clone(),
                                    adaptive: item_adaptive.clone(),
                                    hide_to_tray: item_hide_tray.clone(),
                                });
                            }
                        }

                        let mut builder = TrayIconBuilder::with_id("awt-tray")
                            .menu(&tray_menu)
                            .tooltip("Awakened Warframe Trade")
                            .show_menu_on_left_click(false)
                            .on_tray_icon_event(|tray, event| {
                                if let TrayIconEvent::Click {
                                    button: MouseButton::Left,
                                    button_state: MouseButtonState::Up,
                                    ..
                                } = event
                                {
                                    let app = tray.app_handle();
                                    if let Some(main_win) = app.get_webview_window("main") {
                                        if main_win.is_visible().unwrap_or(false)
                                            && !main_win.is_minimized().unwrap_or(false)
                                        {
                                            let _ = main_win.hide();
                                        } else {
                                            let _ = main_win.unminimize();
                                            let _ = main_win.show();
                                            let _ = main_win.set_focus();
                                        }
                                    }
                                }
                            })
                            .on_menu_event(|app, event| match event.id.as_ref() {
                                "tray-toggle-main" => {
                                    if let Some(main_win) = app.get_webview_window("main") {
                                        if main_win.is_visible().unwrap_or(false)
                                            && !main_win.is_minimized().unwrap_or(false)
                                        {
                                            let _ = main_win.hide();
                                        } else {
                                            let _ = main_win.unminimize();
                                            let _ = main_win.show();
                                            let _ = main_win.set_focus();
                                        }
                                    }
                                }
                                "tray-notifications" => {
                                    if let Some(st) = app.try_state::<AppState>() {
                                        let updated = {
                                            let mut g =
                                                st.settings.lock().expect("settings mutex poisoned");
                                            g.ingame_notifications = !g.ingame_notifications;
                                            g.clone()
                                        };
                                        let _ = commands::persist_and_emit_settings(app, &st, &updated);
                                    }
                                }
                                "tray-afk" => {
                                    if let Some(st) = app.try_state::<AppState>() {
                                        let updated = {
                                            let mut g =
                                                st.settings.lock().expect("settings mutex poisoned");
                                            g.afk_check_enabled = !g.afk_check_enabled;
                                            g.clone()
                                        };
                                        if !updated.afk_check_enabled {
                                            let snap = {
                                                let mut p = st
                                                    .presence
                                                    .lock()
                                                    .expect("presence mutex poisoned");
                                                if p.is_afk {
                                                    p.is_afk = false;
                                                    Some(p.clone())
                                                } else {
                                                    None
                                                }
                                            };
                                            if let Some(s) = snap {
                                                let _ = app.emit("eelog:state", &s);
                                            }
                                        }
                                        commands::reconcile_wfm_status(&st);
                                        let _ = commands::persist_and_emit_settings(app, &st, &updated);
                                    }
                                }
                                "tray-dnd" => {
                                    if let Some(st) = app.try_state::<AppState>() {
                                        let updated = {
                                            let mut g =
                                                st.settings.lock().expect("settings mutex poisoned");
                                            g.dnd_mode = !g.dnd_mode;
                                            g.clone()
                                        };
                                        commands::reconcile_wfm_status(&st);
                                        let _ = commands::persist_and_emit_settings(app, &st, &updated);
                                    }
                                }
                                "tray-adaptive" => {
                                    if let Some(st) = app.try_state::<AppState>() {
                                        let updated = {
                                            let mut g =
                                                st.settings.lock().expect("settings mutex poisoned");
                                            g.adaptive_wfm_status = !g.adaptive_wfm_status;
                                            g.clone()
                                        };
                                        commands::reconcile_wfm_status(&st);
                                        let _ = commands::persist_and_emit_settings(app, &st, &updated);
                                    }
                                }
                                "tray-hide-to-tray" => {
                                    if let Some(st) = app.try_state::<AppState>() {
                                        let updated = {
                                            let mut g =
                                                st.settings.lock().expect("settings mutex poisoned");
                                            g.hide_to_tray = !g.hide_to_tray;
                                            g.clone()
                                        };
                                        let _ = commands::persist_and_emit_settings(app, &st, &updated);
                                    }
                                }
                                "tray-reset-hotkey" => {
                                    if let Err(err) = commands::reset_overlay_and_hotkey(app) {
                                        tracing::warn!("Tray hotkey reset failed: {err}");
                                    }
                                }
                                "tray-quit" => {
                                    graceful_exit_app(app);
                                }
                                _ => {}
                            });

                        if let Some(icon) = app.default_window_icon().cloned() {
                            builder = builder.icon(icon);
                        }
                        if let Err(err) = builder.build(app) {
                            tracing::warn!("Failed to build system tray icon: {err}");
                        }
                    }
                }
            }

            // Auto-sync the full Warframe.market item catalog on every app startup
            {
                let market_clone = Arc::clone(&market);
                let cache_clone = Arc::clone(&cache);
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    match market_clone.fetch_all_items().await {
                        Ok(items) => match cache_clone.upsert_items(&items, "en") {
                            Ok(count) => {
                                tracing::info!(
                                    "Startup Warframe.market item sync completed: {count} items"
                                );
                                if let Ok(status) = cache_clone.status() {
                                    let _ = app_handle.emit("catalog:synced", &status);
                                }
                            }
                            Err(err) => {
                                tracing::warn!("Startup WFM item cache upsert failed: {err}");
                            }
                        },
                        Err(err) => tracing::warn!("Startup WFM item sync failed: {err}"),
                    }
                });
            }

            // Auto-download PaddleOCR (PP-OCRv5 ONNX) models on first launch, then warm up ONNX sessions
            // on a background thread so the very first Alt+D press has zero cold-start latency.
            if !paddle_ocr.models_installed() {
                let paddle_clone = Arc::clone(&paddle_ocr);
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    let mut starting = paddle_clone.status();
                    starting.downloading = true;
                    let _ = app_handle.emit("paddle:status", &starting);
                    match paddle_clone.download_models().await {
                        Ok(_) => {
                            tracing::info!("PaddleOCR models downloaded and ready");
                            let p_warm = Arc::clone(&paddle_clone);
                            let _ = tokio::task::spawn_blocking(move || p_warm.warmup()).await;
                        }
                        Err(err) => {
                            tracing::warn!("First-launch PaddleOCR model download failed: {err}");
                        }
                    }
                    let _ = app_handle.emit("paddle:status", paddle_clone.status());
                });
            } else {
                let paddle_clone = Arc::clone(&paddle_ocr);
                let _ = std::thread::Builder::new()
                    .name("paddle-warmup".into())
                    .spawn(move || {
                        if let Err(err) = paddle_clone.warmup() {
                            tracing::warn!("Background OCR warmup failed: {err}");
                        } else {
                            tracing::info!("Local OCR engine pre-warmed and ready");
                        }
                    });
            }

            // Auto-populate the WFCD Warframe mod database in the background on first launch
            if cache.status().map(|s| s.mod_count == 0).unwrap_or(false) {
                let market_clone = Arc::clone(&market);
                let cache_clone = Arc::clone(&cache);
                tauri::async_runtime::spawn(async move {
                    match market_clone.fetch_wfcd_mods().await {
                        Ok(mods) => {
                            if let Ok(n) = cache_clone.upsert_wfcd_mods(&mods) {
                                tracing::info!("Cached {n} Warframe mods from WFCD");
                            }
                        }
                        Err(err) => tracing::warn!("Background WFCD mod sync failed: {err}"),
                    }
                });
            }

            // Auto-populate Riven weapons & attributes (including 2026 spliced attributes like Viral / Weak Point)
            let needs_riven_sync = cache
                .list_riven_weapons()
                .map(|w| w.is_empty())
                .unwrap_or(true)
                || cache
                    .list_riven_attributes()
                    .map(|a| {
                        a.is_empty()
                            || a.iter().all(|x| x.prefix.is_none())
                            || !a
                                .iter()
                                .any(|x| x.name.to_lowercase().contains("viral"))
                    })
                    .unwrap_or(true);
            if needs_riven_sync {
                let market_clone = Arc::clone(&market);
                let cache_clone = Arc::clone(&cache);
                let app_handle = app.handle().clone();
                tauri::async_runtime::spawn(async move {
                    for attempt in 1..=3u8 {
                        let mut have_weapons = cache_clone
                            .list_riven_weapons()
                            .map(|w| !w.is_empty())
                            .unwrap_or(false);
                        let mut have_attrs = cache_clone
                            .list_riven_attributes()
                            .map(|a| {
                                !a.is_empty()
                                    && a.iter().any(|x| x.prefix.is_some())
                                    && a.iter().any(|x| x.name.to_lowercase().contains("viral"))
                            })
                            .unwrap_or(false);
                        let mut synced_any = false;

                        if !have_weapons {
                            match market_clone.fetch_riven_weapons().await {
                                Ok(weapons) => {
                                    if cache_clone.upsert_riven_weapons(&weapons, "en").is_ok() {
                                        have_weapons = true;
                                        synced_any = true;
                                    }
                                }
                                Err(err) => {
                                    tracing::warn!(
                                        "Startup Riven weapon sync attempt {attempt}/3 failed: {err}"
                                    );
                                }
                            }
                        }
                        if !have_attrs {
                            match market_clone.fetch_riven_attributes().await {
                                Ok(attrs) => {
                                    if cache_clone.upsert_riven_attributes(&attrs, "en").is_ok() {
                                        have_attrs = true;
                                        synced_any = true;
                                    }
                                }
                                Err(err) => {
                                    tracing::warn!(
                                        "Startup Riven attribute sync attempt {attempt}/3 failed: {err}"
                                    );
                                }
                            }
                        }
                        if synced_any {
                            let _ = app_handle.emit("riven-catalog:synced", ());
                        }
                        if have_weapons && have_attrs {
                            break;
                        }
                        tokio::time::sleep(std::time::Duration::from_secs(3 * attempt as u64)).await;
                    }
                });
            }

            // Start passive EE.log background watcher (Hub/Mission adaptive WFM status, whispers, & trades)
            ee_log::spawn_ee_log_watcher(
                app.handle().clone(),
                settings,
                presence,
                ws_status,
                cache,
                market,
            );

            // Start low-latency visual VOID FISSURE header watcher (bypasses EE.log 4KB write buffer)
            commands::spawn_relic_screen_watcher(app.handle().clone());

            // Keep debug border & relic reward overlay click-through; display affinity is applied lazily
            // when shown (never on hidden transparent WebView2 windows, which triggers a Win11 DWM white box).
            for label in ["debug_border", "relic_overlay"] {
                if let Some(win) = app.get_webview_window(label) {
                    let _ = win.set_ignore_cursor_events(true);
                }
            }

            // Register global price-check shortcut (default Alt+D, customizable in Settings)
            if let Err(err) = app.global_shortcut().register(parsed_shortcut) {
                tracing::warn!("Failed to register global shortcut: {err}");
            }

            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let hide_to_tray = window
                        .app_handle()
                        .try_state::<AppState>()
                        .and_then(|st| st.settings.lock().ok().map(|s| s.hide_to_tray))
                        .unwrap_or(false);
                    if hide_to_tray {
                        let _ = window.hide();
                        return;
                    }
                    graceful_exit_app(window.app_handle());
                    return;
                }
            }
            // Never let overlay helper windows get permanently destroyed (e.g. via Alt+F4 while focused);
            // hide them instead so the global shortcut always keeps working without restarting!
            if matches!(window.label(), "overlay" | "debug_border" | "relic_overlay") {
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    let _ = window.hide();
                    return;
                }
            }
            if window.label() == "overlay" {
                if let tauri::WindowEvent::Focused(false) = event {
                    let app = window.app_handle().clone();
                    let (skip, show_seq) = app
                        .try_state::<AppState>()
                        .map(|st| {
                            let scanning = st.overlay_scanning.load(Ordering::SeqCst);
                            let recent = st
                                .overlay_shown_at
                                .lock()
                                .ok()
                                .and_then(|g| *g)
                                .map(|t| t.elapsed() < std::time::Duration::from_millis(400))
                                .unwrap_or(false);
                            let seq = st.overlay_show_seq.load(Ordering::SeqCst);
                            (scanning || recent, seq)
                        })
                        .unwrap_or((false, 0));
                    if skip {
                        return;
                    }
                    tauri::async_runtime::spawn(async move {
                        for _ in 0..650 {
                            tokio::time::sleep(std::time::Duration::from_millis(90)).await;
                            let Some(st) = app.try_state::<AppState>() else {
                                return;
                            };
                            // Abort immediately if a newer scan started or re-opened the overlay!
                            if st.overlay_scanning.load(Ordering::SeqCst)
                                || st.overlay_show_seq.load(Ordering::SeqCst) != show_seq
                            {
                                return;
                            }
                            let still_recent = st
                                .overlay_shown_at
                                .lock()
                                .ok()
                                .and_then(|g| *g)
                                .map(|t| t.elapsed() < std::time::Duration::from_millis(400))
                                .unwrap_or(false);
                            if still_recent {
                                return;
                            }
                            let Some(overlay) = app.get_webview_window("overlay") else {
                                return;
                            };
                            if !overlay.is_visible().unwrap_or(false) {
                                return;
                            }
                            match platform::window_focus_state(&overlay) {
                                platform::WindowFocusState::FocusedSelf => return,
                                platform::WindowFocusState::FocusedOwnedPopup => continue,
                                platform::WindowFocusState::Unfocused => {
                                    // Never hide the overlay while ShareX / Snipping Tool is capturing it!
                                    if platform::is_screenshot_tool_foreground() {
                                        continue;
                                    }
                                    // Hide atomically on the main thread after re-verifying show_seq
                                    let app_c = app.clone();
                                    let _ = app.run_on_main_thread(move || {
                                        if let Some(st2) = app_c.try_state::<AppState>() {
                                            if st2.overlay_scanning.load(Ordering::SeqCst)
                                                || st2.overlay_show_seq.load(Ordering::SeqCst)
                                                    != show_seq
                                            {
                                                return;
                                            }
                                        }
                                        if let Some(ov) = app_c.get_webview_window("overlay") {
                                            let _ = ov.hide();
                                        }
                                        if let Some(dbg) = app_c.get_webview_window("debug_border")
                                        {
                                            let _ = dbg.hide();
                                        }
                                    });
                                    return;
                                }
                            }
                        }
                    });
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::sync_items,
            commands::get_cache_status,
            commands::search_items,
            commands::get_top_orders,
            commands::get_item_sales_summary,
            commands::get_user_orders,
            commands::get_environment_info,
            commands::get_ocr_config,
            commands::get_app_settings,
            commands::get_game_presence,
            commands::get_paddle_ocr_status,
            commands::download_paddle_ocr_models,
            commands::set_price_check_hotkey,
            commands::set_debug_mode,
            commands::set_debug_capture_border,
            commands::set_debug_show_raw_ocr,
            commands::set_debug_show_diagnostics,
            commands::set_exclude_overlay_from_capture,
            commands::set_use_paddle_ocr,
            commands::set_ingame_notifications,
            commands::set_adaptive_wfm_status,
            commands::set_hide_to_tray,
            commands::set_start_with_windows,
            commands::set_afk_check_enabled,
            commands::set_afk_timeout_minutes,
            commands::set_dnd_mode,
            commands::hide_main_to_tray,
            commands::reregister_global_shortcut,
            commands::set_auto_sync_trades,
            commands::set_sma_price_offset,
            commands::set_sma_pretty_rounding,
            commands::set_auto_bump_enabled,
            commands::set_auto_bump_mode,
            commands::set_auto_bump_raise_to_next,
            commands::set_app_theme,
            commands::set_custom_theme_colors,
            commands::set_manual_wfm_status,
            commands::set_relic_reward_overlay,
            commands::get_latest_relic_rewards,
            commands::trigger_test_relic_overlay,
            commands::trigger_test_whisper,
            commands::sign_in,
            commands::sign_in_with_token,
            commands::sign_in_via_webview,
            commands::sign_out,
            commands::get_auth_user,
            commands::get_my_orders,
            commands::create_order,
            commands::update_order,
            commands::suggest_item_price,
            commands::update_single_order,
            commands::update_all_orders,
            commands::mark_order_sold,
            commands::set_all_orders_visibility,
            commands::delete_order,
            commands::sync_riven_catalog,
            commands::get_riven_catalog,
            commands::get_my_auctions,
            commands::search_riven_auctions,
            commands::get_lich_weapons,
            commands::search_lich_auctions,
            commands::create_riven_auction,
            commands::update_auction,
            commands::set_all_auctions_visibility,
            commands::close_auction,
            commands::get_trade_history,
            commands::delete_trade_history_entry,
            commands::clear_trade_history,
            commands::get_wfm_chats,
            commands::get_wfm_chat_messages,
            commands::send_wfm_chat_message,
            commands::delete_wfm_chat,
            commands::delete_non_favorite_wfm_chats,
            commands::get_dm_history,
            commands::get_dm_favorites,
            commands::toggle_dm_favorite,
            commands::start_wfm_chat,
            commands::open_wfm_dm_in_dashboard,
            commands::open_wfm_profile,
            commands::get_related_items,
            commands::decode_riven_name_cmd,
            commands::send_riven_to_dashboard,
            commands::send_item_to_dashboard,
            commands::scan_screen_price_check,
            commands::hide_overlay_window,
            commands::toggle_overlay_window,
            updater::check_for_updates,
            updater::download_and_install_update,
            updater::open_release_url,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
