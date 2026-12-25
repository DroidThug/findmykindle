//! Tauri command bindings for native Rust `apple-core` session management.

use findmykindle_core::apple::login::{LoginResult, LoginState, SecondFactorMethod};
use findmykindle_core::apple::session::{zeroize_password, OpenFinderSession};
use findmykindle_core::coreadi_anisette::open_session_with_coreadi;
use serde::Serialize;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct AppleState {
    pub session: Mutex<Option<Arc<OpenFinderSession>>>,
}

impl AppleState {
    fn get_session(&self) -> Result<Arc<OpenFinderSession>, String> {
        let guard = self.session.lock().map_err(|_| "lock poisoned")?;
        guard
            .as_ref()
            .cloned()
            .ok_or_else(|| "No active Apple session".to_string())
    }
}

#[derive(Debug, Serialize)]
pub struct SecondFactorDto {
    pub kind: String,
    pub phone_number_id: Option<i64>,
    pub display: String,
}

#[derive(Debug, Serialize)]
pub struct LoginResultDto {
    pub status: String,
    pub methods: Vec<SecondFactorDto>,
}

fn map_method(m: SecondFactorMethod) -> SecondFactorDto {
    match m {
        SecondFactorMethod::TrustedDevice => SecondFactorDto {
            kind: "trusted_device".into(),
            phone_number_id: None,
            display: "Trusted device".into(),
        },
        SecondFactorMethod::Sms {
            phone_number_id,
            phone_number,
        } => SecondFactorDto {
            kind: "sms".into(),
            phone_number_id: Some(phone_number_id),
            display: phone_number,
        },
    }
}

fn map_login_result(res: LoginResult) -> LoginResultDto {
    match res {
        LoginResult::SignedIn => LoginResultDto {
            status: "signed_in".into(),
            methods: Vec::new(),
        },
        LoginResult::SecondFactorRequired(methods) => LoginResultDto {
            status: "2fa_required".into(),
            methods: methods.into_iter().map(map_method).collect(),
        },
    }
}

#[tauri::command]
pub async fn apple_login(
    state: tauri::State<'_, AppleState>,
    coreadi_path: String,
    machine_path: String,
    username: String,
    password: String,
    timezone: Option<String>,
    locale: Option<String>,
) -> Result<LoginResultDto, String> {
    let (session, _anisette) = open_session_with_coreadi(
        Path::new(&coreadi_path),
        Path::new(&machine_path),
        None,
        timezone.as_deref().filter(|s| !s.is_empty()),
        locale.as_deref().filter(|s| !s.is_empty()),
    )
    .map_err(|e| e.to_string())?;

    {
        let mut guard = state.session.lock().map_err(|_| "lock poisoned")?;
        *guard = Some(session.clone());
    }

    let mut pw = password.into_bytes();
    let res = session.login(&username, &mut pw, true).await;
    zeroize_password(&mut pw);
    match res {
        Ok(login_res) => Ok(map_login_result(login_res)),
        Err(e) => Err(e.to_string()),
    }
}

#[tauri::command]
pub async fn apple_session_state(state: tauri::State<'_, AppleState>) -> Result<String, String> {
    let session = match state.session.lock().map_err(|_| "lock poisoned")?.as_ref().cloned() {
        Some(s) => s,
        None => return Ok("logged_out".into()),
    };
    let s = match session.login_state().await {
        LoginState::LoggedOut => "logged_out",
        LoginState::Require2fa => "require_2fa",
        LoginState::Authenticated => "authenticated",
        LoginState::LoggedIn => "logged_in",
    };
    Ok(s.into())
}

#[tauri::command]
pub async fn apple_2fa_methods(
    state: tauri::State<'_, AppleState>,
) -> Result<Vec<SecondFactorDto>, String> {
    let session = state.get_session()?;
    let methods = session
        .second_factor_methods()
        .await
        .map_err(|e| e.to_string())?;
    Ok(methods.into_iter().map(map_method).collect())
}

#[tauri::command]
pub async fn apple_2fa_request(
    state: tauri::State<'_, AppleState>,
    kind: String,
    phone_number_id: Option<i64>,
) -> Result<String, String> {
    let session = state.get_session()?;
    match kind.as_str() {
        "trusted_device" => {
            session
                .request_trusted_device_code()
                .await
                .map_err(|e| e.to_string())?;
            Ok("Requested trusted-device verification code.".into())
        }
        "sms" => {
            let id = phone_number_id.ok_or_else(|| "Missing phone_number_id for SMS 2FA")?;
            session
                .request_sms_code(id)
                .await
                .map_err(|e| e.to_string())?;
            Ok(format!("Requested SMS verification code (id={id})."))
        }
        other => Err(format!("Unsupported 2FA kind: {other}")),
    }
}

#[tauri::command]
pub async fn apple_2fa_submit(
    state: tauri::State<'_, AppleState>,
    kind: String,
    code: String,
    phone_number_id: Option<i64>,
) -> Result<LoginResultDto, String> {
    let session = state.get_session()?;
    let res = match kind.as_str() {
        "trusted_device" => session
            .submit_trusted_device_code(&code)
            .await
            .map_err(|e| e.to_string())?,
        "sms" => {
            let id = phone_number_id.ok_or_else(|| "Missing phone_number_id for SMS 2FA")?;
            session
                .submit_sms_code(id, &code)
                .await
                .map_err(|e| e.to_string())?
        }
        other => return Err(format!("Unsupported 2FA kind: {other}")),
    };
    Ok(map_login_result(res))
}

#[tauri::command]
pub async fn apple_save_state(state: tauri::State<'_, AppleState>) -> Result<String, String> {
    let session = state.get_session()?;
    session.save_state().await.map_err(|e| e.to_string())
}

#[tauri::command]
pub fn apple_logout(state: tauri::State<'_, AppleState>) -> Result<String, String> {
    let mut guard = state.session.lock().map_err(|_| "lock poisoned")?;
    *guard = None;
    Ok("Cleared in-memory Apple session.".into())
}
