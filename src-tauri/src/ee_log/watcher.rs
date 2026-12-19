use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use chrono::Utc;
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;

use crate::commands;
use crate::db::{AppSettings, ItemCache};
use crate::market::{MarketClient, WfmStatus, WfmStatusManager};
use crate::platform;

use super::parser::{
    compute_desired_wfm_status, merge_location_update, parse_ee_log_line, EeLogEvent,
    GameLocationKind, GamePresenceState, IngameWhisperEvent,
};
use super::trade::{record_and_sync_ee_trade, TradeLogParser};

/// open file handle never blocks Warframe from writing or rotating the log on restart.
fn open_ee_log_shared(path: &Path) -> std::io::Result<File> {
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // FILE_SHARE_READ (1) | FILE_SHARE_WRITE (2) | FILE_SHARE_DELETE (4)
        opts.share_mode(0x1 | 0x2 | 0x4);
    }
    opts.open(path)
}

/// Fires a native OS toast notification on a detached background thread so WinRT/OS toast COM
/// initialization NEVER blocks the `EE.log` watcher or delays in-app chimes/overlay banners.
pub fn send_native_whisper_notification(app: &AppHandle, sender: &str, message: &str) {
    let app_c = app.clone();
    let title = format!("Warframe DM — {sender}");
    let body = message.to_string();
    let _ = thread::Builder::new()
        .name("awt-toast".into())
        .spawn(move || {
            if let Err(err) = app_c
                .notification()
                .builder()
                .title(&title)
                .body(&body)
                .sound("Ping")
                .show()
            {
                tracing::debug!("Native OS notification skipped/failed: {err}");
            }
        });
}

pub fn send_native_trade_notification(app: &AppHandle, title: &str, body: &str) {
    let app_c = app.clone();
    let title_owned = title.to_string();
    let body_owned = body.to_string();
    let _ = thread::Builder::new()
        .name("awt-toast".into())
        .spawn(move || {
            if let Err(err) = app_c
                .notification()
                .builder()
                .title(&title_owned)
                .body(&body_owned)
                .sound("Ping")
                .show()
            {
                tracing::debug!("Native trade notification skipped/failed: {err}");
            }
        });
}

// ---------------------------------------------------------------------------
// Multi-line EE.log Trade Dialog Parser & Auto-Sync
// ---------------------------------------------------------------------------

#[inline]
pub fn line_might_be_relevant(raw: &[u8]) -> bool {
    if raw.len() < 12 {
        return false;
    }
    const NEEDLES: &[&[u8]] = &[
        b"ChatRedux",
        b"Dialog.lua",
        b"CreateOkCancel",
        b"CreateOk(",
        b"OnTradeAccepted",
        b"VoidProjections:",
        b"ProjectionRewardChoice.lua",
        b"ProjectionsCountdown.lua",
        b"game rules:",
        b"Init town",
        b"HMSG_JOIN",
        b"Hub.lua: Location",
        b"OnStateStarted",
        b"MissionName:",
        b"EidolonMP.lua",
        b"Current UI mode:",
        b"OpenLevel",
        b"connected to:",
        b"LoadLevel",
    ];
    NEEDLES
        .iter()
        .any(|needle| raw.windows(needle.len()).any(|w| w == *needle))
}

/// Appends newly read bytes into `pending`, yielding every complete newline-terminated line
/// while preserving any incomplete trailing fragment for the next 15ms read.
pub fn drain_complete_lines(pending: &mut Vec<u8>, chunk: &[u8], mut on_line: impl FnMut(&[u8])) {
    pending.extend_from_slice(chunk);
    let mut start = 0usize;
    while let Some(rel_nl) = pending[start..].iter().position(|&b| b == b'\n') {
        let end = start + rel_nl;
        let line_bytes = if end > start && pending[end - 1] == b'\r' {
            &pending[start..end - 1]
        } else {
            &pending[start..end]
        };
        on_line(line_bytes);
        start = end + 1;
    }
    if start > 0 {
        pending.drain(..start);
    }
    // Safety cap against pathological multi-MB line without newline
    if pending.len() > 64 * 1024 {
        pending.clear();
    }
}

/// Spawns the low-latency passive `EE.log` watcher on a dedicated OS thread (inspired by
/// `Kenya-DK/quantframe-react`'s dedicated `FileWatcher`, upgraded to a persistent open
/// handle + direct 15ms kernel-cache `read()` to bypass Windows NTFS lazy metadata caching).
pub fn spawn_ee_log_watcher(
    app: AppHandle,
    settings: Arc<Mutex<AppSettings>>,
    presence: Arc<Mutex<GamePresenceState>>,
    ws_manager: Arc<WfmStatusManager>,
    cache: Arc<ItemCache>,
    market: Arc<MarketClient>,
) {
    thread::Builder::new()
        .name("awt-ee-log-watcher".into())
        .spawn(move || {
            let mut open_file: Option<File> = None;
            let mut file_offset: u64 = 0;
            let mut pending: Vec<u8> = Vec::with_capacity(8192);
            let mut read_buf = [0u8; 16 * 1024];
            let mut last_whisper_at: HashMap<String, Instant> = HashMap::new();
            let mut whisper_seq: u64 = 0;
            let mut trade_parser = TradeLogParser::default();
            let mut last_own_relic_reward: Option<String> = None;
            let mut last_relic_trigger_at: Option<Instant> = None;
            let mut last_applied_status: Option<Option<WfmStatus>> = None;
            let mut last_rotation_check = Instant::now();
            let mut last_afk_check = Instant::now() - Duration::from_secs(10);

            let reconcile_status = |last_applied: &mut Option<Option<WfmStatus>>| {
                let s = settings.lock().expect("settings mutex poisoned").clone();
                let p = presence.lock().expect("presence mutex poisoned").clone();
                let target = compute_desired_wfm_status(&s, &p);
                if last_applied.as_ref() != Some(&target) {
                    *last_applied = Some(target);
                    ws_manager.set_desired_status(target);
                }
            };

            let poll_afk_state = |last_check: &mut Instant,
                                  last_applied: &mut Option<Option<WfmStatus>>| {
                if last_check.elapsed() < Duration::from_secs(2) {
                    return;
                }
                *last_check = Instant::now();
                let (afk_enabled, timeout_mins) = {
                    let s = settings.lock().expect("settings mutex poisoned");
                    (s.afk_check_enabled, s.afk_timeout_minutes.clamp(1, 120))
                };
                let now_afk = if afk_enabled {
                    platform::system_idle_seconds()
                        .map(|idle| idle >= (timeout_mins as u64) * 60)
                        .unwrap_or(false)
                } else {
                    false
                };
                let changed_snapshot = {
                    let mut p = presence.lock().expect("presence mutex poisoned");
                    if p.is_afk != now_afk {
                        p.is_afk = now_afk;
                        Some(p.clone())
                    } else {
                        None
                    }
                };
                if let Some(snapshot) = changed_snapshot {
                    let _ = app.emit("eelog:state", &snapshot);
                }
                reconcile_status(last_applied);
            };

            let mut cached_log_path: Option<std::path::PathBuf> = platform::default_ee_log_path();

            loop {
                poll_afk_state(&mut last_afk_check, &mut last_applied_status);

                if cached_log_path.is_none() {
                    cached_log_path = platform::default_ee_log_path();
                }
                let Some(ref log_path) = cached_log_path else {
                    thread::sleep(Duration::from_secs(2));
                    continue;
                };

                // Acquire persistent open handle if not open yet
                if open_file.is_none() {
                    let exists = log_path.exists();
                    {
                        let mut p = presence.lock().expect("presence mutex poisoned");
                        if p.ee_log_found != exists {
                            p.ee_log_found = exists;
                            let snapshot = p.clone();
                            drop(p);
                            let _ = app.emit("eelog:state", &snapshot);
                        }
                    }

                    if !exists {
                        reconcile_status(&mut last_applied_status);
                        thread::sleep(Duration::from_secs(2));
                        continue;
                    }

                    match open_ee_log_shared(&log_path) {
                        Ok(mut file) => {
                            let len = file.metadata().map(|m| m.len()).unwrap_or(0);
                            // Scan last 256 KB once on attach/restart to seed Hub/Mission state (skip old whispers)
                            let start_pos = len.saturating_sub(256 * 1024);
                            if file.seek(SeekFrom::Start(start_pos)).is_ok() {
                                let mut reader = BufReader::new(&mut file);
                                let mut buf = Vec::new();
                                let mut latest_kind = GameLocationKind::Unknown;
                                let mut latest_label = String::new();
                                while let Ok(n) = reader.read_until(b'\n', &mut buf) {
                                    if n == 0 {
                                        break;
                                    }
                                    if line_might_be_relevant(&buf) {
                                        let line = String::from_utf8_lossy(&buf);
                                        if let Some(EeLogEvent::Location { kind, label }) =
                                            parse_ee_log_line(&line)
                                        {
                                            if let Some((nk, nl)) = merge_location_update(
                                                &latest_kind,
                                                &latest_label,
                                                kind,
                                                label,
                                            ) {
                                                latest_kind = nk;
                                                latest_label = nl;
                                            }
                                        }
                                    }
                                    buf.clear();
                                }
                                if latest_kind != GameLocationKind::Unknown {
                                    let mut p = presence.lock().expect("presence mutex poisoned");
                                    p.state = latest_kind;
                                    p.location_label = latest_label;
                                    p.last_updated = Some(Utc::now().to_rfc3339());
                                    let snapshot = p.clone();
                                    drop(p);
                                    let _ = app.emit("eelog:state", &snapshot);
                                }
                            }
                            file_offset = file.stream_position().unwrap_or(len);
                            pending.clear();
                            open_file = Some(file);
                            last_rotation_check = Instant::now();
                            reconcile_status(&mut last_applied_status);
                        }
                        Err(_) => {
                            thread::sleep(Duration::from_millis(500));
                            continue;
                        }
                    }
                }

                // Direct non-metadata-gated read straight from the kernel page cache!
                let mut total_read = 0usize;
                let mut handle_broken = false;
                if let Some(ref mut file) = open_file {
                    loop {
                        match file.read(&mut read_buf) {
                            Ok(0) => break,
                            Ok(n) => {
                                total_read += n;
                                file_offset += n as u64;
                                drain_complete_lines(&mut pending, &read_buf[..n], |raw_line| {
                                    let relevant = line_might_be_relevant(raw_line);
                                    if !trade_parser.is_collecting() && !relevant {
                                        return;
                                    }
                                    let line = String::from_utf8_lossy(raw_line);
                                    if let Some(confirmed_trade) = trade_parser.feed_line(&line) {
                                        let (auto_sync, notify_enabled) = {
                                            let s = settings
                                                .lock()
                                                .expect("settings mutex poisoned");
                                            (
                                                s.auto_sync_trades,
                                                s.ingame_notifications && !s.dnd_mode,
                                            )
                                        };
                                        let app_c = app.clone();
                                        let cache_c = Arc::clone(&cache);
                                        let market_c = Arc::clone(&market);
                                        tauri::async_runtime::spawn(async move {
                                            record_and_sync_ee_trade(
                                                app_c,
                                                cache_c,
                                                market_c,
                                                auto_sync,
                                                notify_enabled,
                                                confirmed_trade,
                                            )
                                            .await;
                                        });
                                    }
                                    if !relevant {
                                        return;
                                    }
                                    let Some(event) = parse_ee_log_line(&line) else {
                                        return;
                                    };
                                    match event {
                                        EeLogEvent::Location { kind, label } => {
                                            let updated_snapshot = {
                                                let mut p = presence
                                                    .lock()
                                                    .expect("presence mutex poisoned");
                                                if let Some((nk, nl)) = merge_location_update(
                                                    &p.state,
                                                    &p.location_label,
                                                    kind,
                                                    label,
                                                ) {
                                                    p.state = nk;
                                                    p.location_label = nl;
                                                    p.last_updated =
                                                        Some(Utc::now().to_rfc3339());
                                                    Some(p.clone())
                                                } else {
                                                    None
                                                }
                                            };
                                            if let Some(snapshot) = updated_snapshot {
                                                let _ = app.emit("eelog:state", &snapshot);
                                                reconcile_status(&mut last_applied_status);
                                            }
                                        }
                                        EeLogEvent::Whisper { sender, message } => {
                                            let notify_enabled = {
                                                let s = settings
                                                    .lock()
                                                    .expect("settings mutex poisoned");
                                                s.ingame_notifications && !s.dnd_mode
                                            };
                                            if !notify_enabled {
                                                return;
                                            }
                                            let key = sender.to_lowercase();
                                            let now = Instant::now();
                                            let is_dup = last_whisper_at
                                                .get(&key)
                                                .map(|t| {
                                                    now.duration_since(*t) < Duration::from_millis(1500)
                                                })
                                                .unwrap_or(false);
                                            if is_dup {
                                                return;
                                            }
                                            last_whisper_at.insert(key, now);
                                            whisper_seq += 1;
                                            let body = message.unwrap_or_else(|| {
                                                format!("New in-game whisper from {sender}")
                                            });
                                            let now_iso = Utc::now().to_rfc3339();
                                            let _ = cache.record_dm_history(&sender, "ingame", &now_iso);
                                            // Emit IPC event FIRST for instant (<1ms) chime + UI toast
                                            let payload = IngameWhisperEvent {
                                                id: format!("w-{whisper_seq}"),
                                                sender: sender.clone(),
                                                message: body.clone(),
                                                timestamp: now_iso,
                                            };
                                            let _ = app.emit("eelog:whisper", &payload);
                                            // Fire native OS toast asynchronously on a background thread
                                            send_native_whisper_notification(&app, &sender, &body);
                                        }
                                        EeLogEvent::RelicOwnReward { item_name } => {
                                            commands::set_own_relic_reward_hint(&app, item_name.clone());
                                            last_own_relic_reward = Some(item_name);
                                        }
                                        EeLogEvent::RelicRewardsReady => {
                                            let now = Instant::now();
                                            let debounced = last_relic_trigger_at
                                                .map(|t| now.duration_since(t) < Duration::from_secs(4))
                                                .unwrap_or(false);
                                            if debounced {
                                                return;
                                            }
                                            last_relic_trigger_at = Some(now);
                                            let enabled = settings
                                                .lock()
                                                .expect("settings mutex poisoned")
                                                .relic_reward_overlay;
                                            let hint = last_own_relic_reward.take();
                                            if enabled {
                                                let app_c = app.clone();
                                                tauri::async_runtime::spawn(async move {
                                                    commands::run_relic_reward_price_check(
                                                        app_c, hint, false,
                                                    )
                                                    .await;
                                                });
                                            }
                                        }
                                        EeLogEvent::RelicRewardsClosed => {
                                            last_own_relic_reward = None;
                                            last_relic_trigger_at = None;
                                            commands::hide_relic_overlay_window_sync(&app);
                                        }
                                    }
                                });
                            }
                            Err(_) => {
                                handle_broken = true;
                                break;
                            }
                        }
                    }
                }

                if handle_broken {
                    open_file = None;
                    pending.clear();
                    trade_parser.reset();
                    continue;
                }

                // When idle, periodically check (every 1.5s) if Warframe restarted & truncated/recreated EE.log
                if total_read == 0 && last_rotation_check.elapsed() >= Duration::from_millis(1500) {
                    last_rotation_check = Instant::now();
                    reconcile_status(&mut last_applied_status);
                    match std::fs::metadata(&log_path) {
                        Ok(disk_meta) => {
                            if disk_meta.len() < file_offset {
                                // Warframe restarted & truncated EE.log -> reopen fresh from start
                                open_file = None;
                                file_offset = 0;
                                pending.clear();
                                trade_parser.reset();
                                continue;
                            }
                        }
                        Err(_) => {
                            open_file = None;
                            file_offset = 0;
                            pending.clear();
                            trade_parser.reset();
                            continue;
                        }
                    }
                }

                // 10ms cadence (~100 Hz): instant (<10ms) DM notification latency at near-0% CPU!
                thread::sleep(Duration::from_millis(10));
            }
        })
        .expect("Failed to spawn EE.log watcher thread");
}
