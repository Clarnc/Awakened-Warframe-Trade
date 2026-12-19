use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, State, Url, WebviewUrl, WebviewWindowBuilder};

use crate::market::AuthUser;

use super::state::AppState;
#[tauri::command]
pub async fn sign_in(
    email: String,
    password: String,
    state: State<'_, AppState>,
) -> Result<AuthUser, String> {
    let session = state
        .market
        .sign_in(&email, &password)
        .await
        .map_err(|e| e.to_string())?;

    state
        .cache
        .save_auth_session(&session)
        .map_err(|e| e.to_string())?;
    state.market.set_auth_token_sync(Some(session.token.clone()));
    state.ws_status.set_auth_token(Some(session.token.clone()));
    if let Ok(mut guard) = state.cached_auth.lock() {
        *guard = Some(session.clone());
    }

    Ok(session.user)
}

#[tauri::command]
pub async fn sign_in_with_token(
    token: String,
    state: State<'_, AppState>,
) -> Result<AuthUser, String> {
    let session = state
        .market
        .sign_in_with_token(&token)
        .await
        .map_err(|e| e.to_string())?;

    state
        .cache
        .save_auth_session(&session)
        .map_err(|e| e.to_string())?;
    state.market.set_auth_token_sync(Some(session.token.clone()));
    state.ws_status.set_auth_token(Some(session.token.clone()));
    if let Ok(mut guard) = state.cached_auth.lock() {
        *guard = Some(session.clone());
    }

    Ok(session.user)
}

#[tauri::command]
pub async fn sign_out(state: State<'_, AppState>) -> Result<(), String> {
    state.market.sign_out().await;
    state.ws_status.set_auth_token(None);
    if let Ok(mut guard) = state.cached_auth.lock() {
        *guard = None;
    }
    state
        .cache
        .clear_auth_session()
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[tauri::command]
pub fn get_auth_user(state: State<'_, AppState>) -> Result<Option<AuthUser>, String> {
    if let Ok(guard) = state.cached_auth.lock() {
        if let Some(ref s) = *guard {
            state.market.set_auth_token_sync(Some(s.token.clone()));
            state.ws_status.set_auth_token(Some(s.token.clone()));
            return Ok(Some(s.user.clone()));
        }
    }
    let session = state
        .cache
        .load_auth_session()
        .map_err(|e| e.to_string())?;
    if let Some(ref s) = session {
        state.market.set_auth_token_sync(Some(s.token.clone()));
        state.ws_status.set_auth_token(Some(s.token.clone()));
        if let Ok(mut guard) = state.cached_auth.lock() {
            *guard = Some(s.clone());
        }
    }
    Ok(session.map(|s| s.user))
}


/// Opens a visible Warframe.market login window so the user can complete any Cloudflare
/// verification or Steam/Discord/Google OAuth sign-in directly, then reads the resulting
/// `JWT` session cookie once login completes.
#[tauri::command]
pub async fn sign_in_via_webview(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<AuthUser, String> {
    if let Some(existing) = app.get_webview_window("wfm_login") {
        let _ = existing.close();
        tokio::time::sleep(Duration::from_millis(150)).await;
    }

    let login_url: Url = "https://warframe.market/auth/signin"
        .parse()
        .map_err(|e| format!("Invalid WFM login URL: {e}"))?;
    let cookie_url: Url = "https://warframe.market/"
        .parse()
        .map_err(|e| format!("Invalid WFM cookie URL: {e}"))?;

    let win = WebviewWindowBuilder::new(&app, "wfm_login", WebviewUrl::External(login_url))
        .title("Sign in to Warframe.market")
        .inner_size(520.0, 720.0)
        .center()
        .resizable(true)
        .build()
        .map_err(|e| format!("Failed to open Warframe.market sign-in window: {e}"))?;

    let _ = win.show();
    let _ = win.set_focus();

    let started = Instant::now();
    let mut last_failed_token: Option<String> = None;

    loop {
        tokio::time::sleep(Duration::from_millis(750)).await;

        let Some(current_win) = app.get_webview_window("wfm_login") else {
            return Err("CANCELLED".to_string());
        };
        if started.elapsed() > Duration::from_secs(300) {
            let _ = current_win.close();
            return Err("Sign-in timed out. Please try again.".to_string());
        }

        let cookies = match current_win.cookies_for_url(cookie_url.clone()) {
            Ok(list) => list,
            Err(_) => continue,
        };

        let jwt_value = cookies
            .into_iter()
            .find(|c| c.name().eq_ignore_ascii_case("jwt") && !c.value().trim().is_empty())
            .map(|c| c.value().trim().to_string());

        let Some(token) = jwt_value else {
            continue;
        };

        if last_failed_token.as_deref() == Some(token.as_str()) {
            continue;
        }

        match state.market.sign_in_with_token(&token).await {
            Ok(session) => {
                state
                    .cache
                    .save_auth_session(&session)
                    .map_err(|e| e.to_string())?;
                state.market.set_auth_token_sync(Some(session.token.clone()));
                state.ws_status.set_auth_token(Some(session.token.clone()));
                if let Ok(mut guard) = state.cached_auth.lock() {
                    *guard = Some(session.clone());
                }
                let _ = current_win.close();
                return Ok(session.user);
            }
            Err(_) => {
                last_failed_token = Some(token);
            }
        }
    }
}
