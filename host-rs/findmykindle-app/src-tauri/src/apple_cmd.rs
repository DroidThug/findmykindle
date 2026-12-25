//! Tauri command bindings for native Rust `apple-core` session management.

use findmykindle_core::apple::cloudkit::client::CloudKitClient;
use findmykindle_core::apple::cloudkit::CloudKitApi;
use findmykindle_core::apple::login::{LoginResult, LoginState, SecondFactorMethod};
use findmykindle_core::apple::session::{zeroize_password, OpenFinderSession};
use findmykindle_core::cloudkit_save::build_record_save_url;
use findmykindle_core::coreadi_anisette::{
    check_local_setup, default_app_data_dir, open_session_with_coreadi, provision_and_save_machine,
    LocalAppleSetupStatus,
};
use findmykindle_core::coreadi_fetch::{ensure_coreadi, import_coreadi_from_file, DMG_URL};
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
pub fn apple_local_setup_status() -> LocalAppleSetupStatus {
    let dir = default_app_data_dir();
    check_local_setup(&dir)
}

#[tauri::command]
pub async fn apple_fetch_coreadi(coreadi_path: Option<String>) -> Result<String, String> {
    let dir = default_app_data_dir();
    let target = coreadi_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.join("CoreADI.x86_64").display().to_string());
    let fetched = ensure_coreadi(Path::new(&target), DMG_URL)
        .await
        .map_err(|e| e.to_string())?;
    if fetched {
        Ok(format!(
            "Fetched & verified CoreADI.x86_64 (3.5 MB range request) → {target}"
        ))
    } else {
        Ok(format!("CoreADI.x86_64 already verified at {target}"))
    }
}

#[tauri::command]
pub fn apple_import_coreadi(
    src_path: String,
    coreadi_path: Option<String>,
) -> Result<String, String> {
    let dir = default_app_data_dir();
    let target = coreadi_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.join("CoreADI.x86_64").display().to_string());
    let size = import_coreadi_from_file(Path::new(&src_path), Path::new(&target))
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "Verified & imported CoreADI.x86_64 ({size} bytes) → {target}"
    ))
}

#[tauri::command]
pub async fn apple_provision_machine(
    coreadi_path: Option<String>,
    machine_path: Option<String>,
) -> Result<String, String> {
    let dir = default_app_data_dir();
    let coreadi = coreadi_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.join("CoreADI.x86_64").display().to_string());
    let machine = machine_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.join("machine.json").display().to_string());

    if !Path::new(&coreadi).is_file() {
        return Err(format!(
            "CoreADI.x86_64 not found at {coreadi}. Place it there (or specify it under Advanced)."
        ));
    }

    let routing = provision_and_save_machine(Path::new(&coreadi), Path::new(&machine))
        .await
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "Provisioned new virtual machine (routing={routing}) and saved to {machine} (0600)."
    ))
}

#[tauri::command]
pub async fn apple_login(
    state: tauri::State<'_, AppleState>,
    coreadi_path: Option<String>,
    machine_path: Option<String>,
    username: String,
    password: String,
    timezone: Option<String>,
    locale: Option<String>,
) -> Result<LoginResultDto, String> {
    let dir = default_app_data_dir();
    let coreadi = coreadi_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.join("CoreADI.x86_64").display().to_string());
    let machine = machine_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.join("machine.json").display().to_string());

    if !Path::new(&coreadi).is_file() {
        return Err(format!(
            "CoreADI not found at {coreadi}. First-time setup needs iTunes 12.8.3 CoreADI.x86_64 (or set it under Advanced)."
        ));
    }
    if !Path::new(&machine).is_file() {
        return Err(format!(
            "Provisioned machine file not found at {machine}. Set it under Advanced or provision one first."
        ));
    }

    let (session, _anisette) = open_session_with_coreadi(
        Path::new(&coreadi),
        Path::new(&machine),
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
pub async fn apple_beacon_register(
    state: tauri::State<'_, AppleState>,
    name: String,
    emoji: String,
) -> Result<String, String> {
    let session = state.get_session()?;
    if session.login_state().await != LoginState::LoggedIn {
        return Err("Sign in to Apple (and complete 2FA) first.".into());
    }

    let ck = CloudKitClient::new(session.account_arc());
    let info = ck.open_container(false).await.map_err(|e| e.to_string())?;
    let gateway = info
        .database_gateway_url
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "CloudKit container did not return a database_gateway_url.".to_string())?;
    let save_url = build_record_save_url(gateway);

    // Fetch live BeaconStore baseline record IDs (read-only).
    let mut baseline_ids: Vec<String> = Vec::new();
    let mut token: Option<Vec<u8>> = None;
    loop {
        let page = ck
            .record_sync("BeaconStore", token.clone(), None)
            .await
            .map_err(|e| e.to_string())?;
        for change in &page.changes {
            if let Some(id_name) = change
                .identifier
                .as_ref()
                .and_then(|ri| ri.value.as_ref())
                .and_then(|id| id.name.as_deref())
            {
                if !baseline_ids.iter().any(|existing| existing == id_name) {
                    baseline_ids.push(id_name.to_string());
                }
            }
        }
        if page.complete() || page.continuation_token.is_none() {
            break;
        }
        token = page.continuation_token;
    }

    Ok(format!(
        "BeaconStore preflight OK for \"{name}\" {emoji}\n\
         Baseline records found: {}\n\
         Target endpoint: {save_url}\n\
         Note: Live CREATE POST requires the zone PCS recipient key (from keychain recovery); no records were modified.",
        baseline_ids.len()
    ))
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
