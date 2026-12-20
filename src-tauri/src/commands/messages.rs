use std::collections::{HashMap, HashSet};
use std::time::Duration;

use chrono::Utc;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::db::DmHistoryEntry;
use crate::ee_log::send_native_trade_notification;
use crate::market::{WfmChat, WfmChatMessage};

use super::state::AppState;

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WfmDmUpdatePayload {
    pub chats: Vec<WfmChat>,
    pub total_unread: u32,
    pub incoming_sender: Option<String>,
    pub incoming_preview: Option<String>,
}

fn chat_partner_name(chat: &WfmChat, my_user_id: Option<&str>, my_ign: Option<&str>) -> String {
    for u in &chat.chat_with {
        let is_me = my_user_id.map(|id| id == u.id).unwrap_or(false)
            || my_ign
                .map(|ign| ign.eq_ignore_ascii_case(&u.ingame_name))
                .unwrap_or(false);
        if !is_me && !u.ingame_name.trim().is_empty() {
            return u.ingame_name.clone();
        }
    }
    chat.chat_with
        .first()
        .map(|u| u.ingame_name.clone())
        .filter(|s| !s.is_empty())
        .or_else(|| chat.chat_name.clone())
        .unwrap_or_else(|| "Warframe.market User".to_string())
}

fn record_wfm_chats_in_history(state: &AppState, chats: &[WfmChat]) {
    let session = state.cache.load_auth_session().ok().flatten();
    let my_id = session.as_ref().map(|s| s.user.id.as_str());
    let my_ign = session.as_ref().map(|s| s.user.ingame_name.as_str());
    let fallback_ts = Utc::now().to_rfc3339();
    for chat in chats {
        let partner = chat_partner_name(chat, my_id, my_ign);
        let ts = chat.last_update.as_deref().unwrap_or(&fallback_ts);
        let _ = state.cache.record_dm_history(&partner, "wfm", ts);
    }
}

#[tauri::command]
pub async fn get_wfm_chats(state: State<'_, AppState>) -> Result<Vec<WfmChat>, String> {
    let chats = state
        .market
        .fetch_chats()
        .await
        .map_err(|e| e.to_string())?;
    record_wfm_chats_in_history(&state, &chats);
    Ok(chats)
}

/// Strips HTML tags (e.g. `<p>...</p>`, `<br>`) and decodes basic entities from WFM chat text.
fn strip_wfm_html(raw: &str) -> String {
    let with_newlines = raw
        .replace("</p><p>", "\n")
        .replace("</p>\n<p>", "\n")
        .replace("<br/>", "\n")
        .replace("<br />", "\n")
        .replace("<br>", "\n");
    let mut out = String::with_capacity(with_newlines.len());
    let mut in_tag = false;
    for ch in with_newlines.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&nbsp;", " ")
        .trim()
        .to_string()
}

/// Fetches messages for a chat immediately (single network round-trip, zero blocking refresh).
#[tauri::command]
pub async fn get_wfm_chat_messages(
    chat_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<WfmChatMessage>, String> {
    let mut msgs = state
        .market
        .fetch_chat_messages(&chat_id)
        .await
        .map_err(|e| e.to_string())?;
    for m in &mut msgs {
        m.message = strip_wfm_html(&m.message);
    }
    Ok(msgs)
}

#[tauri::command]
pub async fn send_wfm_chat_message(
    chat_id: String,
    message: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    let trimmed = message.trim();
    if trimmed.is_empty() {
        return Err("Message cannot be empty".to_string());
    }
    let session = state
        .cache
        .load_auth_session()
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Sign in to Warframe.market to send messages".to_string())?;

    state
        .ws_status
        .send_chat_message(&session.token, &chat_id, trimmed)
        .await
}

/// Deletes a single conversation immediately (single DELETE call, no extra `fetch_chats` round-trip).
#[tauri::command]
pub async fn delete_wfm_chat(
    chat_id: String,
    state: State<'_, AppState>,
) -> Result<(), String> {
    state
        .market
        .delete_chat(&chat_id)
        .await
        .map_err(|e| e.to_string())
}

/// Deletes all non-favorite Warframe.market conversations, keeping every favorited contact intact.
#[tauri::command]
pub async fn delete_non_favorite_wfm_chats(
    state: State<'_, AppState>,
) -> Result<Vec<String>, String> {
    let favorites: HashSet<String> = state
        .cache
        .list_favorite_dm_contacts()
        .unwrap_or_default()
        .into_iter()
        .collect();
    let session = state.cache.load_auth_session().ok().flatten();
    let my_id = session.as_ref().map(|s| s.user.id.as_str());
    let my_ign = session.as_ref().map(|s| s.user.ingame_name.as_str());

    let chats = state
        .market
        .fetch_chats()
        .await
        .map_err(|e| e.to_string())?;

    let mut deleted_ids = Vec::new();
    for chat in chats {
        let partner = chat_partner_name(&chat, my_id, my_ign);
        if favorites.contains(&partner.to_lowercase()) {
            continue;
        }
        if state.market.delete_chat(&chat.id).await.is_ok() {
            deleted_ids.push(chat.id);
        }
    }
    Ok(deleted_ids)
}

#[tauri::command]
pub fn get_dm_history(
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<DmHistoryEntry>, String> {
    state
        .cache
        .list_dm_history(limit.unwrap_or(100))
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn get_dm_favorites(state: State<'_, AppState>) -> Result<Vec<String>, String> {
    state
        .cache
        .list_favorite_dm_contacts()
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub fn toggle_dm_favorite(
    nickname: String,
    state: State<'_, AppState>,
) -> Result<bool, String> {
    state
        .cache
        .toggle_favorite_dm_contact(&nickname)
        .map_err(|e| e.to_string())
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenWfmDmPayload {
    pub username: String,
    pub user_id: Option<String>,
    pub message: Option<String>,
}

/// Starts or retrieves an existing Warframe.market DM conversation with `username` / `user_id`
/// entirely inside the app (no external browser redirect).
#[tauri::command]
pub async fn start_wfm_chat(
    username: String,
    user_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<WfmChat, String> {
    let trimmed_name = username.trim();
    if trimmed_name.is_empty() && user_id.as_deref().unwrap_or("").trim().is_empty() {
        return Err("Target player name cannot be empty".to_string());
    }

    // 1. Check existing chats first to avoid redundant POST calls
    if let Ok(chats) = state.market.fetch_chats().await {
        let lower_name = trimmed_name.to_lowercase();
        let uid_ref = user_id.as_deref().map(str::trim).filter(|s| !s.is_empty());
        if let Some(existing) = chats.into_iter().find(|c| {
            c.chat_with.iter().any(|u| {
                uid_ref.map(|id| u.id == id).unwrap_or(false)
                    || (!lower_name.is_empty() && u.ingame_name.to_lowercase() == lower_name)
            })
        }) {
            return Ok(existing);
        }
    }

    // 2. Resolve target user_id if not already provided on the order/auction
    let target_id = match user_id.map(|s| s.trim().to_string()).filter(|s| !s.is_empty()) {
        Some(id) => id,
        None => state
            .market
            .fetch_user_id_by_name(trimmed_name)
            .await
            .map_err(|e| e.to_string())?,
    };

    // 3. Create/open the chat thread via Warframe.market API
    let chat = state
        .market
        .start_chat_with_user(&target_id)
        .await
        .map_err(|e| e.to_string())?;
    let _ = state
        .cache
        .record_dm_history(trimmed_name, "wfm", &Utc::now().to_rfc3339());
    Ok(chat)
}

/// Brings the Dashboard to the front and opens an in-app Warframe.market DM thread with `username`.
#[tauri::command]
pub fn open_wfm_dm_in_dashboard(
    username: String,
    user_id: Option<String>,
    message: Option<String>,
    app: AppHandle,
) -> Result<(), String> {
    let payload = OpenWfmDmPayload {
        username,
        user_id,
        message,
    };
    let _ = app.emit("dashboard:open-wfm-dm", &payload);
    if let Some(main_win) = app.get_webview_window("main") {
        let _ = main_win.unminimize();
        let _ = main_win.show();
        let _ = main_win.set_focus();
    }
    Ok(())
}

/// Opens a player's Warframe.market profile page in the default system browser so the user can
/// start a new WFM DM thread with one click.
#[tauri::command]
pub fn open_wfm_profile(username: String) -> Result<(), String> {
    let clean: String = username
        .trim()
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-' || *c == '.')
        .collect();
    if clean.is_empty() {
        return Err("Invalid Warframe.market username".to_string());
    }
    let url = format!("https://warframe.market/profile/{clean}");
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::process::Command::new("cmd")
            .args(["/C", "start", "", &url])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }
    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&url)
            .spawn()
            .map_err(|e| format!("Failed to open browser: {e}"))?;
    }
    Ok(())
}

/// Polls Warframe.market DMs every 20 seconds when signed in, updating the unread count badge,
/// floating bottom-right circle, DM history, and firing a native OS notification on newly arrived DMs.
pub fn spawn_wfm_dm_poller(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        let mut prev_unread: HashMap<String, u32> = HashMap::new();
        let mut prev_last_updates: HashMap<String, Option<String>> = HashMap::new();
        let mut prev_total: Option<u32> = None;
        let mut initialized = false;

        tokio::time::sleep(Duration::from_secs(3)).await;

        loop {
            let Some(state) = app.try_state::<AppState>() else {
                tokio::time::sleep(Duration::from_secs(5)).await;
                continue;
            };
            if state.exiting.load(std::sync::atomic::Ordering::SeqCst) {
                break;
            }

            let session = match state.cache.load_auth_session() {
                Ok(Some(s)) => s,
                _ => {
                    if prev_total.unwrap_or(0) > 0 {
                        prev_total = Some(0);
                        prev_unread.clear();
                        prev_last_updates.clear();
                        initialized = false;
                        let _ = app.emit(
                            "wfm:dm-updated",
                            &WfmDmUpdatePayload {
                                chats: Vec::new(),
                                total_unread: 0,
                                incoming_sender: None,
                                incoming_preview: None,
                            },
                        );
                    }
                    tokio::time::sleep(Duration::from_secs(10)).await;
                    continue;
                }
            };

            if let Ok(chats) = state.market.fetch_chats().await {
                record_wfm_chats_in_history(&state, &chats);
                let total_unread: u32 = chats.iter().map(|c| c.unread_count).sum();
                let mut incoming_sender: Option<String> = None;
                let mut incoming_preview: Option<String> = None;

                let mut chats_changed = prev_last_updates.len() != chats.len();
                for chat in &chats {
                    if prev_last_updates.get(&chat.id) != Some(&chat.last_update) {
                        chats_changed = true;
                        break;
                    }
                }

                if initialized {
                    for chat in &chats {
                        let old = prev_unread.get(&chat.id).copied().unwrap_or(0);
                        if chat.unread_count > old {
                            let sender = chat_partner_name(
                                chat,
                                Some(&session.user.id),
                                Some(&session.user.ingame_name),
                            );
                            let preview = chat
                                .messages
                                .iter()
                                .max_by(|a, b| a.send_date.cmp(&b.send_date))
                                .map(|m| strip_wfm_html(&m.message))
                                .filter(|s| !s.trim().is_empty())
                                .unwrap_or_else(|| {
                                    format!(
                                        "You have {} unread message(s) on Warframe.market",
                                        chat.unread_count
                                    )
                                });
                            incoming_sender = Some(sender);
                            incoming_preview = Some(preview);
                            break;
                        }
                    }
                }

                prev_unread.clear();
                prev_last_updates.clear();
                for chat in &chats {
                    prev_unread.insert(chat.id.clone(), chat.unread_count);
                    prev_last_updates.insert(chat.id.clone(), chat.last_update.clone());
                }

                if let (Some(ref sender), Some(ref preview)) = (&incoming_sender, &incoming_preview) {
                    let allow_notify = state
                        .settings
                        .lock()
                        .map(|s| s.ingame_notifications && !s.dnd_mode)
                        .unwrap_or(true);
                    if allow_notify {
                        send_native_trade_notification(
                            &app,
                            &format!("Warframe.market DM — {sender}"),
                            preview,
                        );
                    }
                }

                if !initialized
                    || chats_changed
                    || incoming_sender.is_some()
                    || prev_total != Some(total_unread)
                {
                    prev_total = Some(total_unread);
                    initialized = true;
                    let _ = app.emit(
                        "wfm:dm-updated",
                        &WfmDmUpdatePayload {
                            chats,
                            total_unread,
                            incoming_sender,
                            incoming_preview,
                        },
                    );
                }
            }

            tokio::time::sleep(Duration::from_secs(20)).await;
        }
    });
}
