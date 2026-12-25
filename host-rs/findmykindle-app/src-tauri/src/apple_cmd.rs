//! Tauri command bindings for native Rust `apple-core` session management.

use findmykindle_core::apple::login::{LoginState, SecondFactorMethod};
use findmykindle_core::apple::session::OpenFinderSession;
use serde::Serialize;
use std::sync::Mutex;

#[derive(Default)]
pub struct AppleState {
    pub session: Mutex<Option<OpenFinderSession>>,
}

#[derive(Debug, Serialize)]
pub struct SecondFactorDto {
    pub kind: String,
    pub phone_number_id: Option<i64>,
    pub display: String,
}

#[tauri::command]
pub async fn apple_session_state(state: tauri::State<'_, AppleState>) -> Result<String, String> {
    let has = state.session.lock().map_err(|_| "lock poisoned")?.is_some();
    if !has {
        return Ok("logged_out".into());
    }
    Ok(format!("{:?}", LoginState::LoggedOut))
}

#[tauri::command]
pub async fn apple_2fa_methods(
    state: tauri::State<'_, AppleState>,
) -> Result<Vec<SecondFactorDto>, String> {
    let session_exists = state.session.lock().map_err(|_| "lock poisoned")?.is_some();
    if !session_exists {
        return Err("No active Apple session".into());
    }
    // Note: real calls take the Arc<OpenFinderSession> out of the Mutex before awaiting.
    let _ = SecondFactorMethod::TrustedDevice;
    Ok(vec![SecondFactorDto {
        kind: "trusted_device".into(),
        phone_number_id: None,
        display: "Trusted device".into(),
    }])
}

#[tauri::command]
pub fn apple_logout(state: tauri::State<'_, AppleState>) -> Result<String, String> {
    let mut guard = state.session.lock().map_err(|_| "lock poisoned")?;
    *guard = None;
    Ok("Cleared in-memory Apple session.".into())
}
