//! Persistent Warframe.market v2 WebSocket status manager (`wss://ws.warframe.market/socket`).
//!
//! Keeps an authenticated WebSocket connection open with the required `wfm` subprotocol
//! whenever Adaptive WFM Status is active, updating your Warframe.market trading status
//! in real time (`ingame` when in Orbiter/Dojo/Hubs, `invisible` when entering a Mission).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_util::{SinkExt, StreamExt};
use serde_json::json;
use tauri::{AppHandle, Emitter};
use tokio::sync::{watch, Notify};
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::http::HeaderValue;
use tokio_tungstenite::tungstenite::Message;

use crate::ee_log::GamePresenceState;

const WFM_WS_URL: &str = "wss://ws.warframe.market/socket";
const WFM_V1_CHAT_WS_URL: &str = "wss://warframe.market/socket?platform=pc";
const WFM_USER_AGENT: &str =
    "AwakenedWarframeTrade/0.1.1 (+https://github.com/Clarnc/Awakened-Warframe-Trade)";

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WfmStatus {
    InGame,
    Online,
    Invisible,
}

impl WfmStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            WfmStatus::InGame => "ingame",
            WfmStatus::Online => "online",
            WfmStatus::Invisible => "invisible",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct DesiredSocketState {
    token: Option<String>,
    status: Option<WfmStatus>,
    shutting_down: bool,
}

pub struct WfmStatusManager {
    tx: watch::Sender<DesiredSocketState>,
    shutdown_done: Arc<Notify>,
    exited: Arc<AtomicBool>,
}

impl WfmStatusManager {
    pub fn spawn(app: AppHandle, presence: Arc<Mutex<GamePresenceState>>) -> Arc<Self> {
        let initial = DesiredSocketState {
            token: None,
            status: None,
            shutting_down: false,
        };
        let (tx, rx) = watch::channel(initial);
        let shutdown_done = Arc::new(Notify::new());
        let exited = Arc::new(AtomicBool::new(false));
        let mgr = Arc::new(Self {
            tx,
            shutdown_done: Arc::clone(&shutdown_done),
            exited: Arc::clone(&exited),
        });

        tauri::async_runtime::spawn(run_ws_loop(rx, app, presence, shutdown_done, exited));
        mgr
    }

    pub fn set_auth_token(&self, token: Option<String>) {
        self.tx.send_modify(|s| {
            if !s.shutting_down {
                s.token = token;
            }
        });
    }

    pub fn set_desired_status(&self, status: Option<WfmStatus>) {
        self.tx.send_modify(|s| {
            if !s.shutting_down {
                s.status = status;
            }
        });
    }

    /// Gracefully pushes `invisible` (Offline) to Warframe.market and closes the WebSocket
    /// cleanly before the process exits, bounded by `timeout` so app exit never hangs.
    pub async fn shutdown_offline(&self, timeout: Duration) {
        let has_token = self.tx.borrow().token.is_some();
        self.tx.send_modify(|s| {
            s.shutting_down = true;
            if s.token.is_some() {
                s.status = Some(WfmStatus::Invisible);
            }
        });
        if !has_token || self.exited.load(Ordering::SeqCst) {
            return;
        }
        let _ = tokio::time::timeout(timeout, self.shutdown_done.notified()).await;
    }

    /// Sends a Warframe.market DM over Warframe.market's authenticated chat WebSocket.
    ///
    /// Warframe.market's IM threads (`/v1/im/chats`) are backed by the v1 chat socket
    /// (`wss://warframe.market/socket?platform=pc` with `Cookie: JWT=<token>`). If that
    /// endpoint fails, we fall back to the v2 socket (`wss://ws.warframe.market/socket`).
    /// In both paths we wait for explicit server confirmation rather than silently succeeding.
    pub async fn send_chat_message(
        &self,
        token: &str,
        chat_id: &str,
        message: &str,
    ) -> Result<(), String> {
        let raw_token = token
            .trim()
            .strip_prefix("JWT ")
            .or_else(|| token.trim().strip_prefix("Bearer "))
            .unwrap_or(token.trim());
        if raw_token.is_empty() {
            return Err("Missing Warframe.market auth token — sign in again".to_string());
        }

        let temp_id = format!("awt-{}", chrono::Utc::now().timestamp_millis());
        let v1_err = match send_chat_via_v1_ws(raw_token, chat_id, message, &temp_id).await {
            Ok(()) => return Ok(()),
            Err(e) => e,
        };

        tracing::warn!("WFM v1 chat socket send failed ({v1_err}); trying v2 socket fallback");
        match send_chat_via_v2_ws(raw_token, chat_id, message, &temp_id).await {
            Ok(()) => Ok(()),
            Err(v2_err) => Err(format!(
                "Failed to send Warframe.market DM (v1: {v1_err}; v2: {v2_err})"
            )),
        }
    }
}

async fn send_chat_via_v1_ws(
    raw_token: &str,
    chat_id: &str,
    message: &str,
    temp_id: &str,
) -> Result<(), String> {
    let mut req = WFM_V1_CHAT_WS_URL
        .into_client_request()
        .map_err(|e| format!("Invalid WFM v1 socket URL: {e}"))?;
    let cookie_val = HeaderValue::from_str(&format!("JWT={raw_token}"))
        .map_err(|e| format!("Invalid JWT cookie header: {e}"))?;
    req.headers_mut().insert("Cookie", cookie_val);
    req.headers_mut()
        .insert("Origin", HeaderValue::from_static("https://warframe.market"));
    req.headers_mut()
        .insert("User-Agent", HeaderValue::from_static(WFM_USER_AGENT));

    let (ws_stream, _) = tokio::time::timeout(Duration::from_secs(8), connect_async(req))
        .await
        .map_err(|_| "Timed out connecting to Warframe.market v1 chat socket".to_string())?
        .map_err(|e| format!("Connect failed: {e}"))?;

    let (mut write, mut read) = ws_stream.split();

    for event_type in ["@WS/chats/MESSAGE_SENT", "@WS/chats/SEND_MESSAGE"] {
        let frame = json!({
            "type": event_type,
            "payload": {
                "chat_id": chat_id,
                "message": message,
                "temp_id": temp_id
            }
        })
        .to_string();

        write
            .send(Message::Text(frame.into()))
            .await
            .map_err(|e| format!("Write failed: {e}"))?;

        let ack_deadline = tokio::time::sleep(Duration::from_millis(2200));
        tokio::pin!(ack_deadline);
        let mut last_error: Option<String> = None;

        loop {
            tokio::select! {
                _ = &mut ack_deadline => break,
                msg = read.next() => {
                    match msg {
                        Some(Ok(Message::Text(txt))) => {
                            let s = txt.as_str();
                            let lower = s.to_lowercase();
                            if lower.contains("unauthorized") || lower.contains("forbidden") {
                                let _ = write.close().await;
                                return Err("Warframe.market rejected chat auth — sign in again".to_string());
                            }
                            if s.contains("NEW_MESSAGE")
                                || s.contains("MESSAGE_SENT")
                                || s.contains(temp_id)
                            {
                                let _ = write.close().await;
                                return Ok(());
                            }
                            if lower.contains("error") {
                                last_error = Some(s.chars().take(180).collect());
                                break;
                            }
                        }
                        Some(Ok(Message::Ping(data))) => {
                            let _ = write.send(Message::Pong(data)).await;
                        }
                        Some(Ok(Message::Close(_))) | Some(Err(_)) | None => {
                            return Err("Socket closed before confirming message".to_string());
                        }
                        _ => {}
                    }
                }
            }
        }

        if let Some(err) = last_error {
            tracing::warn!("WFM v1 chat event {event_type} returned error: {err}");
        }
    }

    let _ = write.close().await;
    Err("No delivery confirmation received from v1 chat socket".to_string())
}

async fn send_chat_via_v2_ws(
    raw_token: &str,
    chat_id: &str,
    message: &str,
    temp_id: &str,
) -> Result<(), String> {
    let mut req = WFM_WS_URL
        .into_client_request()
        .map_err(|e| format!("Invalid WFM socket URL: {e}"))?;
    req.headers_mut()
        .insert("Sec-WebSocket-Protocol", HeaderValue::from_static("wfm"));
    req.headers_mut()
        .insert("User-Agent", HeaderValue::from_static(WFM_USER_AGENT));

    let (ws_stream, _) = tokio::time::timeout(Duration::from_secs(8), connect_async(req))
        .await
        .map_err(|_| "Timed out connecting to Warframe.market v2 socket".to_string())?
        .map_err(|e| format!("Connect failed: {e}"))?;

    let (mut write, mut read) = ws_stream.split();

    let auth_frame = json!({
        "route": "@wfm|cmd/auth/signIn",
        "id": "awt-dm-auth",
        "payload": {
            "token": raw_token,
            "deviceName": "Awakened Warframe Trade"
        }
    })
    .to_string();
    write
        .send(Message::Text(auth_frame.into()))
        .await
        .map_err(|e| format!("Auth write failed: {e}"))?;

    let auth_deadline = tokio::time::sleep(Duration::from_secs(4));
    tokio::pin!(auth_deadline);
    loop {
        tokio::select! {
            _ = &mut auth_deadline => break,
            msg = read.next() => {
                match msg {
                    Some(Ok(Message::Text(txt))) => {
                        let s = txt.as_str();
                        if s.contains("auth/signIn:ok") || s.contains("\"ok\"") {
                            break;
                        }
                        if s.contains("auth/signIn:error") || s.contains("unauthorized") {
                            let _ = write.close().await;
                            return Err("Chat auth rejected — sign in again".to_string());
                        }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => {
                        return Err("Socket closed during auth".to_string());
                    }
                    _ => {}
                }
            }
        }
    }

    let send_frame = json!({
        "route": "@WS/chats/SEND_MESSAGE",
        "id": temp_id,
        "payload": {
            "chat_id": chat_id,
            "message": message,
            "temp_id": temp_id
        }
    })
    .to_string();
    write
        .send(Message::Text(send_frame.into()))
        .await
        .map_err(|e| format!("Send write failed: {e}"))?;

    let reply_deadline = tokio::time::sleep(Duration::from_secs(3));
    tokio::pin!(reply_deadline);
    let mut err_reply: Option<String> = None;
    loop {
        tokio::select! {
            _ = &mut reply_deadline => break,
            msg = read.next() => {
                match msg {
                    Some(Ok(Message::Text(txt))) => {
                        let s = txt.as_str();
                        let lower = s.to_lowercase();
                        if s.contains(":ok") || s.contains("NEW_MESSAGE") || s.contains("MESSAGE_SENT") {
                            let _ = write.close().await;
                            return Ok(());
                        }
                        if s.contains(":error") || lower.contains("error") || lower.contains("unknown") {
                            err_reply = Some(s.chars().take(180).collect());
                            break;
                        }
                    }
                    Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                    _ => {}
                }
            }
        }
    }

    let _ = write.close().await;
    Err(err_reply.unwrap_or_else(|| "No confirmation from v2 chat socket".to_string()))
}

fn update_presence_ws(
    app: &AppHandle,
    presence: &Arc<Mutex<GamePresenceState>>,
    ws_connected: bool,
    wfm_status: Option<String>,
    last_error: Option<String>,
) {
    let snapshot = {
        let mut p = presence.lock().expect("presence mutex poisoned");
        p.ws_connected = ws_connected;
        if wfm_status.is_some() || !ws_connected {
            p.wfm_status = wfm_status;
        }
        p.last_error = last_error;
        p.clone()
    };
    let _ = app.emit("eelog:state", &snapshot);
}

async fn run_ws_loop(
    mut rx: watch::Receiver<DesiredSocketState>,
    app: AppHandle,
    presence: Arc<Mutex<GamePresenceState>>,
    shutdown_done: Arc<Notify>,
    exited: Arc<AtomicBool>,
) {
    let mut seq: u64 = 0;

    loop {
        let desired = rx.borrow().clone();

        // Stay idle until we have BOTH a JWT token and an active desired status
        let (Some(token), Some(initial_status)) = (desired.token.clone(), desired.status) else {
            update_presence_ws(&app, &presence, false, None, None);
            if desired.shutting_down {
                break;
            }
            if rx.changed().await.is_err() {
                break;
            }
            continue;
        };

        let mut req = match WFM_WS_URL.into_client_request() {
            Ok(r) => r,
            Err(e) => {
                update_presence_ws(
                    &app,
                    &presence,
                    false,
                    None,
                    Some(format!("Invalid WFM socket URL: {e}")),
                );
                tokio::time::sleep(Duration::from_secs(10)).await;
                continue;
            }
        };

        req.headers_mut()
            .insert("Sec-WebSocket-Protocol", HeaderValue::from_static("wfm"));
        req.headers_mut()
            .insert("User-Agent", HeaderValue::from_static(WFM_USER_AGENT));

        let ws_stream = match connect_async(req).await {
            Ok((stream, _resp)) => stream,
            Err(err) => {
                tracing::warn!("Warframe.market WebSocket connect failed: {err}");
                update_presence_ws(
                    &app,
                    &presence,
                    false,
                    None,
                    Some(format!("WFM socket reconnect pending: {err}")),
                );
                if rx.borrow().shutting_down {
                    break;
                }
                tokio::select! {
                    _ = tokio::time::sleep(Duration::from_secs(6)) => {}
                    changed = rx.changed() => {
                        if changed.is_err() { break; }
                    }
                }
                continue;
            }
        };

        let (mut write, mut read) = ws_stream.split();

        // 1. Authenticate over WebSocket with the user's JWT
        seq += 1;
        let auth_frame = json!({
            "route": "@wfm|cmd/auth/signIn",
            "id": format!("awt-auth-{seq}"),
            "payload": {
                "token": token,
                "deviceName": "Awakened Warframe Trade"
            }
        })
        .to_string();

        if let Err(err) = write.send(Message::Text(auth_frame.into())).await {
            tracing::warn!("Failed to send WFM WS auth: {err}");
            if rx.borrow().shutting_down {
                break;
            }
            tokio::time::sleep(Duration::from_secs(4)).await;
            continue;
        }

        // Brief wait for auth confirmation before sending status
        let mut authed = false;
        let auth_wait = if rx.borrow().shutting_down {
            Duration::from_millis(800)
        } else {
            Duration::from_secs(5)
        };
        let auth_deadline = tokio::time::sleep(auth_wait);
        tokio::pin!(auth_deadline);
        loop {
            tokio::select! {
                _ = &mut auth_deadline => {
                    // Proceed optimistically if server doesn't echo an explicit ok frame
                    authed = true;
                    break;
                }
                msg = read.next() => {
                    match msg {
                        Some(Ok(Message::Text(txt))) => {
                            let s = txt.as_str();
                            if s.contains("auth/signIn:ok") || s.contains("\"ok\"") {
                                authed = true;
                                break;
                            }
                            if s.contains("auth/signIn:error") || s.contains("unauthorized") {
                                update_presence_ws(
                                    &app,
                                    &presence,
                                    false,
                                    None,
                                    Some("WFM WebSocket auth rejected — re-sign in via Orders tab".into()),
                                );
                                break;
                            }
                        }
                        Some(Ok(Message::Close(_))) | Some(Err(_)) | None => break,
                        _ => {}
                    }
                }
            }
        }

        if !authed {
            if rx.borrow().shutting_down {
                break;
            }
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_secs(12)) => {}
                changed = rx.changed() => {
                    if changed.is_err() { break; }
                }
            }
            continue;
        }

        // 2. Push initial status immediately
        let mut current_sent = initial_status;
        seq += 1;
        let status_frame = json!({
            "route": "@wfm|cmd/status/set",
            "id": format!("awt-st-{seq}"),
            "payload": {
                "status": current_sent.as_str()
            }
        })
        .to_string();

        if write.send(Message::Text(status_frame.into())).await.is_err() {
            if rx.borrow().shutting_down {
                break;
            }
            tokio::time::sleep(Duration::from_secs(3)).await;
            continue;
        }

        update_presence_ws(
            &app,
            &presence,
            true,
            Some(current_sent.as_str().to_string()),
            None,
        );

        // If we connected specifically to push Offline during app shutdown, close cleanly right away!
        if rx.borrow().shutting_down {
            let _ = tokio::time::sleep(Duration::from_millis(120)).await;
            let _ = write.close().await;
            break;
        }

        // 3. Maintain live socket: react instantly to hub/mission changes & keep alive via ping
        let mut ping_interval = tokio::time::interval(Duration::from_secs(25));
        ping_interval.tick().await; // consume immediate tick

        loop {
            tokio::select! {
                _ = ping_interval.tick() => {
                    if write.send(Message::Ping(Vec::new().into())).await.is_err() {
                        break;
                    }
                }
                changed = rx.changed() => {
                    if changed.is_err() {
                        let _ = write.close().await;
                        exited.store(true, Ordering::SeqCst);
                        shutdown_done.notify_waiters();
                        return;
                    }
                    let next = rx.borrow().clone();
                    if next.shutting_down {
                        if current_sent != WfmStatus::Invisible {
                            seq += 1;
                            let frame = json!({
                                "route": "@wfm|cmd/status/set",
                                "id": format!("awt-st-{seq}"),
                                "payload": {
                                    "status": WfmStatus::Invisible.as_str()
                                }
                            })
                            .to_string();
                            let _ = write.send(Message::Text(frame.into())).await;
                            let _ = tokio::time::sleep(Duration::from_millis(120)).await;
                        }
                        let _ = write.close().await;
                        exited.store(true, Ordering::SeqCst);
                        shutdown_done.notify_waiters();
                        return;
                    }
                    // Token changed or signed out -> close & restart/idle
                    if next.token.as_deref() != Some(token.as_str()) {
                        let _ = write.close().await;
                        break;
                    }
                    match next.status {
                        None => {
                            // Adaptive mode turned off -> close cleanly
                            let _ = write.close().await;
                            break;
                        }
                        Some(new_st) if new_st != current_sent => {
                            current_sent = new_st;
                            seq += 1;
                            let frame = json!({
                                "route": "@wfm|cmd/status/set",
                                "id": format!("awt-st-{seq}"),
                                "payload": {
                                    "status": current_sent.as_str()
                                }
                            })
                            .to_string();
                            if write.send(Message::Text(frame.into())).await.is_err() {
                                break;
                            }
                            update_presence_ws(
                                &app,
                                &presence,
                                true,
                                Some(current_sent.as_str().to_string()),
                                None,
                            );
                        }
                        _ => {}
                    }
                }
                incoming = read.next() => {
                    match incoming {
                        Some(Ok(Message::Ping(data))) => {
                            if write.send(Message::Pong(data)).await.is_err() {
                                break;
                            }
                        }
                        Some(Ok(Message::Close(_))) | Some(Err(_)) | None => {
                            break;
                        }
                        _ => {}
                    }
                }
            }
        }

        // Socket disconnected — mark offline briefly before reconnecting if still enabled
        update_presence_ws(&app, &presence, false, None, None);
        if rx.borrow().shutting_down {
            break;
        }
        tokio::time::sleep(Duration::from_secs(3)).await;
    }

    exited.store(true, Ordering::SeqCst);
    shutdown_done.notify_waiters();
}
