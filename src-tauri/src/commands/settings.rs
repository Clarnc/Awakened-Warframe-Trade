use std::str::FromStr;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

use crate::db::AppSettings;
use crate::ee_log::{compute_desired_wfm_status, GamePresenceState};
use crate::ocr::{OcrConfig, PaddleOcrStatus};
use crate::platform;

use super::relic::hide_relic_overlay_window_sync;
use super::state::AppState;
pub(crate) fn build_ocr_config(state: &AppState) -> OcrConfig {
    let debug_border = state
        .settings
        .lock()
        .expect("settings mutex poisoned")
        .debug_capture_border;
    OcrConfig::warframe_default(Some(state.tessdata_dir.clone()), debug_border)
}

#[tauri::command]
pub fn get_ocr_config(state: State<'_, AppState>) -> OcrConfig {
    build_ocr_config(&state)
}

#[tauri::command]
pub fn get_app_settings(state: State<'_, AppState>) -> AppSettings {
    state
        .settings
        .lock()
        .expect("settings mutex poisoned")
        .clone()
}

#[tauri::command]
pub fn get_game_presence(state: State<'_, AppState>) -> GamePresenceState {
    state
        .presence
        .lock()
        .expect("presence mutex poisoned")
        .clone()
}

pub fn sync_tray_menu_checks(state: &AppState, settings: &AppSettings) {
    if let Ok(guard) = state.tray_menu.lock() {
        if let Some(ref handles) = *guard {
            let _ = handles.notifications.set_checked(settings.ingame_notifications);
            let _ = handles.afk_check.set_checked(settings.afk_check_enabled);
            let _ = handles
                .afk_check
                .set_text(format!("AFK Auto-Offline ({}m)", settings.afk_timeout_minutes));
            let _ = handles.dnd.set_checked(settings.dnd_mode);
            let _ = handles.adaptive.set_checked(settings.adaptive_wfm_status);
            let _ = handles.hide_to_tray.set_checked(settings.hide_to_tray);
        }
    }
}

pub fn reconcile_wfm_status(state: &AppState) {
    let s = state
        .settings
        .lock()
        .expect("settings mutex poisoned")
        .clone();
    let p = state
        .presence
        .lock()
        .expect("presence mutex poisoned")
        .clone();
    state
        .ws_status
        .set_desired_status(compute_desired_wfm_status(&s, &p));
}

pub fn persist_and_emit_settings(
    app: &AppHandle,
    state: &AppState,
    settings: &AppSettings,
) -> Result<(), String> {
    state
        .cache
        .save_app_settings(settings)
        .map_err(|e| e.to_string())?;
    sync_tray_menu_checks(state, settings);
    let _ = app.emit("settings:updated", settings);
    Ok(())
}

#[tauri::command]
pub fn set_price_check_hotkey(
    hotkey: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let trimmed = hotkey.trim();
    if trimmed.is_empty() {
        return Err("Keybind cannot be empty".into());
    }
    let parsed = Shortcut::from_str(trimmed)
        .map_err(|e| format!("Invalid shortcut '{trimmed}': {e}"))?;

    let prev = *state
        .active_shortcut
        .lock()
        .expect("active_shortcut mutex poisoned");

    if prev != parsed {
        let _ = app.global_shortcut().unregister(prev);
        if let Err(err) = app.global_shortcut().register(parsed) {
            // Roll back to previous shortcut if registration failed
            let _ = app.global_shortcut().register(prev);
            return Err(format!("Could not register shortcut '{trimmed}': {err}"));
        }
        *state
            .active_shortcut
            .lock()
            .expect("active_shortcut mutex poisoned") = parsed;
    }

    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.price_check_hotkey = trimmed.to_string();
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_debug_mode(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.debug_mode = enabled;
        guard.clone()
    };
    if !enabled {
        if let Some(win) = app.get_webview_window("debug_border") {
            let _ = win.hide();
        }
    }
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_debug_capture_border(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.debug_capture_border = enabled;
        guard.clone()
    };
    if !enabled {
        if let Some(win) = app.get_webview_window("debug_border") {
            let _ = win.hide();
        }
    }
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_debug_show_raw_ocr(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.debug_show_raw_ocr = enabled;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_debug_show_diagnostics(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.debug_show_diagnostics = enabled;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_exclude_overlay_from_capture(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.exclude_overlay_from_capture = enabled;
        guard.clone()
    };
    for label in ["overlay", "debug_border", "relic_overlay"] {
        if let Some(win) = app.get_webview_window(label) {
            if win.is_visible().unwrap_or(false) {
                platform::set_window_exclude_from_capture(&win, enabled);
            }
        }
    }
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn get_paddle_ocr_status(state: State<'_, AppState>) -> PaddleOcrStatus {
    state.paddle_ocr.status()
}

#[tauri::command]
pub async fn download_paddle_ocr_models(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<PaddleOcrStatus, String> {
    if !state.paddle_ocr.models_installed() {
        let mut starting = state.paddle_ocr.status();
        starting.downloading = true;
        let _ = app.emit("paddle:status", &starting);
        let res = state.paddle_ocr.download_models().await;
        let current = state.paddle_ocr.status();
        let _ = app.emit("paddle:status", &current);
        res?;
        return Ok(current);
    }
    let current = state.paddle_ocr.status();
    let _ = app.emit("paddle:status", &current);
    Ok(current)
}

#[tauri::command]
pub async fn set_use_paddle_ocr(
    _enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    // PaddleOCR is always the base OCR engine; ensure models are downloaded.
    if !state.paddle_ocr.models_installed() {
        let mut starting = state.paddle_ocr.status();
        starting.downloading = true;
        let _ = app.emit("paddle:status", &starting);
        let res = state.paddle_ocr.download_models().await;
        let _ = app.emit("paddle:status", state.paddle_ocr.status());
        res?;
    }
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.use_paddle_ocr = true;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_ingame_notifications(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.ingame_notifications = enabled;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_adaptive_wfm_status(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.adaptive_wfm_status = enabled;
        guard.clone()
    };
    reconcile_wfm_status(&state);
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_hide_to_tray(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.hide_to_tray = enabled;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_start_with_windows(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    platform::set_autostart_enabled(enabled)?;
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.start_with_windows = enabled;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_afk_check_enabled(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.afk_check_enabled = enabled;
        guard.clone()
    };
    if !enabled {
        let snapshot = {
            let mut p = state.presence.lock().expect("presence mutex poisoned");
            if p.is_afk {
                p.is_afk = false;
                Some(p.clone())
            } else {
                None
            }
        };
        if let Some(snap) = snapshot {
            let _ = app.emit("eelog:state", &snap);
        }
    }
    reconcile_wfm_status(&state);
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_afk_timeout_minutes(
    minutes: u32,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let clamped = minutes.clamp(1, 120);
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.afk_timeout_minutes = clamped;
        guard.clone()
    };
    reconcile_wfm_status(&state);
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_dnd_mode(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.dnd_mode = enabled;
        guard.clone()
    };
    reconcile_wfm_status(&state);
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn hide_main_to_tray(app: AppHandle) -> Result<(), String> {
    if let Some(main_win) = app.get_webview_window("main") {
        main_win.hide().map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Re-registers the active global price-check shortcut (useful if Windows Explorer restarts
/// or fullscreen/UAC transitions drop a hotkey hook) and resets any stuck overlay scan state.
pub fn reset_overlay_and_hotkey(app: &AppHandle) -> Result<(), String> {
    if let Some(state) = app.try_state::<AppState>() {
        state.overlay_scanning.store(false, Ordering::SeqCst);
        state.last_hotkey_ms.store(0, Ordering::SeqCst);
        if let Ok(mut guard) = state.overlay_scan_started_at.lock() {
            *guard = None;
        }
        let active = *state
            .active_shortcut
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        let _ = app.global_shortcut().unregister(active);
        app.global_shortcut()
            .register(active)
            .map_err(|e| format!("Failed to re-register shortcut: {e}"))?;
    }
    Ok(())
}

#[tauri::command]
pub fn reregister_global_shortcut(app: AppHandle) -> Result<(), String> {
    reset_overlay_and_hotkey(&app)
}

#[tauri::command]
pub fn set_auto_sync_trades(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.auto_sync_trades = enabled;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_sma_price_offset(
    offset: i32,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let clamped = offset.clamp(-500, 500);
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.sma_price_offset = clamped;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_relic_reward_overlay(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.relic_reward_overlay = enabled;
        guard.clone()
    };
    if !enabled {
        hide_relic_overlay_window_sync(&app);
    }
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}


#[tauri::command]
pub fn set_sma_pretty_rounding(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.sma_pretty_rounding = enabled;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_auto_bump_enabled(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.auto_bump_enabled = enabled;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_auto_bump_mode(
    mode: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let normalized = if mode.trim().eq_ignore_ascii_case("sma") {
        "sma".to_string()
    } else {
        "undercut".to_string()
    };
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.auto_bump_mode = normalized;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_auto_bump_raise_to_next(
    enabled: bool,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.auto_bump_raise_to_next = enabled;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

fn sanitize_hex_color(raw: &str, fallback: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.len() == 7
        && trimmed.starts_with('#')
        && trimmed[1..].chars().all(|c| c.is_ascii_hexdigit())
    {
        trimmed.to_lowercase()
    } else {
        fallback.to_string()
    }
}

#[tauri::command]
pub fn set_app_theme(
    theme: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let normalized = match theme.trim().to_lowercase().as_str() {
        "orokin" => "orokin",
        "void" => "void",
        "corpus" => "corpus",
        "light" => "light",
        "custom" => "custom",
        _ => "obsidian",
    }
    .to_string();
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.theme = normalized;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_custom_theme_colors(
    bg: String,
    accent: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let bg_hex = sanitize_hex_color(&bg, "#131316");
    let accent_hex = sanitize_hex_color(&accent, "#eceef4");
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.theme = "custom".to_string();
        guard.custom_theme_bg = bg_hex;
        guard.custom_theme_accent = accent_hex;
        guard.clone()
    };
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}

#[tauri::command]
pub fn set_manual_wfm_status(
    status: String,
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AppSettings, String> {
    let normalized = match status.trim().to_lowercase().as_str() {
        "ingame" => "ingame",
        "online" => "online",
        "invisible" | "offline" => "invisible",
        _ => "",
    }
    .to_string();
    let updated = {
        let mut guard = state.settings.lock().expect("settings mutex poisoned");
        guard.manual_wfm_status = normalized;
        guard.clone()
    };
    reconcile_wfm_status(&state);
    persist_and_emit_settings(&app, &state, &updated)?;
    Ok(updated)
}
