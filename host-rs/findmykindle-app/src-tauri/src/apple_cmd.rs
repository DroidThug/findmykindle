//! Tauri command bindings for native Rust `apple-core` session management.

use findmykindle_core::apple::cloudkit::client::CloudKitClient;
use findmykindle_core::apple::cloudkit::pcs::{unwrap_protection, ObjectSignature, ShareProtection};
use findmykindle_core::apple::cloudkit::CloudKitApi;
use findmykindle_core::apple::keychain::escrow::EscrowRecord;
use findmykindle_core::apple::keychain::session::KeychainSession;
use findmykindle_core::apple::login::{bundles, LoginResult, LoginState, SecondFactorMethod};
use findmykindle_core::apple::session::{zeroize_password, OpenFinderSession};
use findmykindle_core::beacon_store::select_zone_signing_key;
use findmykindle_core::cloudkit_save::{
    build_record_save_url, prepare_registration, send_record_save_create_only,
    verify_registration_readback, CloudKitRequestMeta,
};
use findmykindle_core::coreadi_anisette::{
    check_local_setup, default_app_data_dir, open_session_with_coreadi, provision_and_save_machine,
    LocalAppleSetupStatus,
};
use findmykindle_core::coreadi_fetch::{ensure_coreadi, import_coreadi_from_file, DMG_URL};
use findmykindle_core::seed;
use serde::Serialize;
use std::path::Path;
use std::sync::{Arc, Mutex};

#[derive(Default)]
pub struct AppleState {
    pub session: Mutex<Option<Arc<OpenFinderSession>>>,
    pub recovery_devices: Mutex<Vec<EscrowRecord>>,
}

#[derive(Debug, Serialize)]
pub struct RecoveryDeviceDto {
    pub index: usize,
    pub label: String,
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

fn resolve_apple_paths(
    coreadi_path: Option<String>,
    machine_path: Option<String>,
) -> (String, String) {
    let dir = default_app_data_dir();
    let coreadi = coreadi_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.join("CoreADI.x86_64").display().to_string());
    let machine = machine_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| dir.join("machine.json").display().to_string());
    (coreadi, machine)
}

#[tauri::command]
pub fn apple_local_setup_status() -> LocalAppleSetupStatus {
    let dir = default_app_data_dir();
    check_local_setup(&dir)
}

#[tauri::command]
pub async fn apple_fetch_coreadi(coreadi_path: Option<String>) -> Result<String, String> {
    let (target, _) = resolve_apple_paths(coreadi_path, None);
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
    let (target, _) = resolve_apple_paths(coreadi_path, None);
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
    let (coreadi, machine) = resolve_apple_paths(coreadi_path, machine_path);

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
    let (coreadi, machine) = resolve_apple_paths(coreadi_path, machine_path);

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

    let username = username.trim().to_string();
    let mut pw = password.into_bytes();
    let res = session.login(&username, &mut pw, true).await;
    zeroize_password(&mut pw);
    match res {
        Ok(login_res) => {
            let mut guard = state.session.lock().map_err(|_| "lock poisoned")?;
            *guard = Some(session);
            Ok(map_login_result(login_res))
        }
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
    const MAX_SYNC_PAGES: usize = 50;
    let mut baseline_ids: Vec<String> = Vec::new();
    let mut token: Option<Vec<u8>> = None;
    let mut pages = 0usize;
    loop {
        pages += 1;
        if pages > MAX_SYNC_PAGES {
            return Err(format!(
                "BeaconStore sync exceeded max page limit ({MAX_SYNC_PAGES})."
            ));
        }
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
        if page.continuation_token == token {
            return Err("BeaconStore sync returned a repeating continuation token.".into());
        }
        token = page.continuation_token;
    }

    Ok(format!(
        "BeaconStore preflight OK for \"{name}\" {emoji}\n\
         Baseline records found: {}\n\
         Target endpoint: {save_url}\n\
         Ready to create once you unlock your trusted device keychain below.",
        baseline_ids.len()
    ))
}

async fn collect_beacon_store_ids(ck: &CloudKitClient) -> Result<Vec<String>, String> {
    const MAX_SYNC_PAGES: usize = 50;
    let mut ids: Vec<String> = Vec::new();
    let mut token: Option<Vec<u8>> = None;
    let mut pages = 0usize;
    loop {
        pages += 1;
        if pages > MAX_SYNC_PAGES {
            return Err(format!(
                "BeaconStore sync exceeded max page limit ({MAX_SYNC_PAGES})."
            ));
        }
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
                if !ids.iter().any(|existing| existing == id_name) {
                    ids.push(id_name.to_string());
                }
            }
        }
        if page.complete() || page.continuation_token.is_none() {
            break;
        }
        if page.continuation_token == token {
            return Err("BeaconStore sync returned a repeating continuation token.".into());
        }
        token = page.continuation_token;
    }
    Ok(ids)
}

#[tauri::command]
pub async fn apple_recovery_devices(
    state: tauri::State<'_, AppleState>,
) -> Result<Vec<RecoveryDeviceDto>, String> {
    let session = state.get_session()?;
    if session.login_state().await != LoginState::LoggedIn {
        return Err("Sign in to Apple (and complete 2FA) first.".into());
    }
    let kc = KeychainSession::open(session.account_arc())
        .await
        .map_err(|e| e.to_string())?;
    let opts = kc.recovery_options().await.map_err(|e| e.to_string())?;
    let dtos: Vec<RecoveryDeviceDto> = opts
        .recoverable
        .iter()
        .enumerate()
        .map(|(index, rec)| RecoveryDeviceDto {
            index,
            label: rec.describe(),
        })
        .collect();
    *state.recovery_devices.lock().map_err(|_| "lock poisoned")? = opts.recoverable;
    Ok(dtos)
}

#[tauri::command]
pub async fn apple_beacon_register_live(
    state: tauri::State<'_, AppleState>,
    device_index: usize,
    passcode: String,
    name: String,
    emoji: String,
    seed_out_path: Option<String>,
) -> Result<String, String> {
    let session = state.get_session()?;
    if session.login_state().await != LoginState::LoggedIn {
        return Err("Sign in to Apple (and complete 2FA) first.".into());
    }

    let app_dir = default_app_data_dir();
    let block_file = app_dir.join("recovery-blocked.json");
    if block_file.exists() {
        return Err(format!(
            "A previous keychain recovery attempt was blocked/unknown ({}). Inspect and remove it manually before retrying.",
            block_file.display()
        ));
    }

    let escrow = {
        let guard = state.recovery_devices.lock().map_err(|_| "lock poisoned")?;
        guard
            .get(device_index)
            .cloned()
            .ok_or_else(|| "Selected recovery device not found. Click Load Devices first.".to_string())?
    };

    // Checkpoint BEFORE sending passcode so a failed/interrupted attempt never auto-retries.
    std::fs::create_dir_all(&app_dir).map_err(|e| e.to_string())?;
    std::fs::write(
        &block_file,
        r#"{"reason":"recovery attempt pending; outcome unknown","automatic_retries":false}"#,
    )
    .map_err(|e| e.to_string())?;

    let kc = KeychainSession::open(session.account_arc())
        .await
        .map_err(|e| e.to_string())?;
    let peer = kc
        .recover(&escrow, &passcode)
        .await
        .map_err(|e| format!("Keychain recovery failed (no automatic retry): {e}"))?;
    let _ = std::fs::remove_file(&block_file);

    let service_keys = kc.pcs_keys(&peer).await.map_err(|e| e.to_string())?;

    let account = session.account_arc();
    let ck = CloudKitClient::new(account.clone());
    let info = ck.open_container(false).await.map_err(|e| e.to_string())?;
    let gateway = info
        .database_gateway_url
        .as_deref()
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "CloudKit container did not return a database_gateway_url.".to_string())?;

    let zones = ck.zone_retrieve().await.map_err(|e| e.to_string())?;
    let zone = zones
        .iter()
        .filter_map(|z| z.target_zone.as_ref())
        .find(|z| {
            z.zone_identifier
                .as_ref()
                .and_then(|zi| zi.value.as_ref())
                .and_then(|v| v.name.as_deref())
                == Some("BeaconStore")
        })
        .ok_or_else(|| "BeaconStore zone is missing. It will not be created automatically.".to_string())?;

    let pinfo = zone
        .protection_info
        .as_ref()
        .ok_or_else(|| "BeaconStore zone has no protection_info.".to_string())?;
    let zone_der = pinfo
        .protection_info
        .as_deref()
        .ok_or_else(|| "BeaconStore zone protection_info bytes missing.".to_string())?;
    let zone_tag = pinfo
        .protection_info_tag
        .as_deref()
        .ok_or_else(|| "BeaconStore zone protection_info_tag missing.".to_string())?;

    let zone_protection = ShareProtection::from_der(zone_der).map_err(|e| e.to_string())?;
    let parent = unwrap_protection(&zone_protection, &service_keys).map_err(|e| e.to_string())?;
    let zone_obj =
        ObjectSignature::from_der(&zone_protection.signature_data.data).map_err(|e| e.to_string())?;
    let signing_key =
        select_zone_signing_key(&zone_obj.ec_key_list_der, &parent.meta.private_keys)
            .map_err(|e| e.to_string())?;
    let signing_pub = signing_key.public_key();

    let baseline_ids = collect_beacon_store_ids(&ck).await?;
    let paired_at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);

    let mut prepared = prepare_registration(
        &name,
        &emoji,
        paired_at,
        &[signing_pub],
        Some(&signing_key),
        &baseline_ids,
        Some(&info.user_id),
    )
    .map_err(|e| e.to_string())?;

    let ck_token = account
        .service_token("cloudKitToken")
        .await
        .ok_or_else(|| "Missing cloudKitToken; sign in again.".to_string())?;
    let raw_client_info = account.device().identity.client_info(bundles::XCODE);
    let device_uuid = account.device().cloud_kit_device_uuid.clone();
    let device_serial = account.device().serial.clone();
    let ani_headers = account.anisette_headers().await.map_err(|e| e.to_string())?;

    let journal_path = app_dir.join("registration.json");
    std::fs::write(
        &journal_path,
        serde_json::to_string_pretty(&prepared.journal).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let meta = CloudKitRequestMeta {
        user_id: &info.user_id,
        device_uuid: &device_uuid,
        raw_client_info: &raw_client_info,
        serial: device_serial.as_deref(),
        cloudkit_token: &ck_token,
        anisette_headers: &ani_headers,
    };

    let statuses = send_record_save_create_only(
        gateway,
        &meta,
        zone_tag,
        &mut prepared,
        Some(&journal_path),
    )
    .await
    .map_err(|e| e.to_string())?;

    let after_ids = collect_beacon_store_ids(&ck).await?;
    verify_registration_readback(&mut prepared.journal, &after_ids).map_err(|e| e.to_string())?;
    std::fs::write(
        &journal_path,
        serde_json::to_string_pretty(&prepared.journal).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let seed_path = seed_out_path
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| app_dir.join("findmy_seed.txt"));
    seed::write_seed_file(&prepared.seed, &seed_path).map_err(|e| e.to_string())?;

    Ok(format!(
        "Created & verified \"{name}\" {emoji} in Apple Find My!\n\
         Records: {} ({}) + {} ({})\n\
         Baseline intact: {} pre-existing records\n\
         Seed saved: {}\n\
         (First pin in Apple Find My can take ~15–30 min.)",
        prepared.identity.record_id,
        statuses.first().map(|s| s.1).unwrap_or(0),
        prepared.identity.naming_id,
        statuses.get(1).map(|s| s.1).unwrap_or(0),
        baseline_ids.len(),
        seed_path.display()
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
