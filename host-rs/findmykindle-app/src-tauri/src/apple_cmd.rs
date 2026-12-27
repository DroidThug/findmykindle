//! Tauri command bindings for native Rust `apple-core` session management.

use crate::devices::{
    load_devices_from_disk, save_devices_to_disk, write_private_file, DeviceStatusDto,
    ReportSummaryItem,
};
use findmykindle_core::apple::cloudkit::client::CloudKitClient;
use findmykindle_core::apple::cloudkit::pcs::{unwrap_protection, ObjectSignature, ShareProtection};
use findmykindle_core::apple::cloudkit::CloudKitApi;
use findmykindle_core::apple::keychain::escrow::EscrowRecord;
use findmykindle_core::apple::keychain::session::KeychainSession;
use findmykindle_core::apple::login::{bundles, LoginResult, LoginState, SecondFactorMethod};
use findmykindle_core::apple::reports::{
    AccessoryKeys, KeyPair, KeyPairType, LocationReport, ReportClient,
};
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
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Default)]
pub struct AppleState {
    pub session: Mutex<Option<Arc<OpenFinderSession>>>,
    pub email: Mutex<Option<String>>,
    pub recovery_devices: Mutex<Vec<EscrowRecord>>,
}

#[derive(Debug, Clone, Serialize)]
pub struct AppleSessionInfoDto {
    pub state: String,
    pub email: Option<String>,
    pub machine_serial: Option<String>,
    pub saved_state_present: bool,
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

fn session_json_path() -> PathBuf {
    default_app_data_dir().join("session.json")
}

fn read_machine_serial() -> Option<String> {
    let path = default_app_data_dir().join("machine.json");
    let raw = std::fs::read_to_string(path).ok()?;
    let val: serde_json::Value = serde_json::from_str(&raw).ok()?;
    val.get("identity")
        .and_then(|id| id.get("serial"))
        .and_then(|s| s.as_str())
        .map(|s| s.to_string())
        .filter(|s| !s.is_empty())
}

fn login_state_str(s: LoginState) -> &'static str {
    match s {
        LoginState::LoggedOut => "logged_out",
        LoginState::Require2fa => "require_2fa",
        LoginState::Authenticated => "authenticated",
        LoginState::LoggedIn => "logged_in",
    }
}

async fn try_auto_save_session(session: &OpenFinderSession) {
    if let Ok(blob) = session.save_state().await {
        let _ = write_private_file(&session_json_path(), blob.as_bytes());
    }
}

async fn build_session_info(state: &AppleState) -> Result<AppleSessionInfoDto, String> {
    let session = state
        .session
        .lock()
        .map_err(|_| "lock poisoned")?
        .as_ref()
        .cloned();
    let email = state.email.lock().map_err(|_| "lock poisoned")?.clone();
    let state_str = match session {
        Some(s) => login_state_str(s.login_state().await).to_string(),
        None => "logged_out".to_string(),
    };
    Ok(AppleSessionInfoDto {
        state: state_str,
        email,
        machine_serial: read_machine_serial(),
        saved_state_present: session_json_path().is_file(),
    })
}

fn now_unix_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// Convert Unix epoch seconds to an RFC3339 UTC timestamp string (Howard Hinnant algorithm).
fn unix_to_rfc3339(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let day_secs = secs.rem_euclid(86_400);
    let hh = day_secs / 3600;
    let mm = (day_secs % 3600) / 60;
    let ss = day_secs % 60;

    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Parse `findmy_seed.txt` (`<paired_at_unix> <master_key_hex> <skn_hex>`).
fn parse_seed_file(path: &Path) -> Result<(i64, String, String), String> {
    let raw = std::fs::read_to_string(path)
        .map_err(|e| format!("Failed to read seed file {}: {e}", path.display()))?;
    let line = raw
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty())
        .ok_or_else(|| format!("Seed file {} is empty.", path.display()))?;
    let mut parts = line.split_whitespace();
    let paired_at_str = parts
        .next()
        .ok_or_else(|| "Seed file missing paired_at timestamp.".to_string())?;
    let master_key_hex = parts
        .next()
        .ok_or_else(|| "Seed file missing master key hex.".to_string())?;
    let skn_hex = parts
        .next()
        .ok_or_else(|| "Seed file missing skn hex.".to_string())?;

    let paired_at_unix: i64 = paired_at_str
        .parse()
        .map_err(|_| format!("Invalid paired_at timestamp in seed file: {paired_at_str}"))?;
    if master_key_hex.len() != 56 || !master_key_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid master key in seed file (expected 56 hex chars / 28 bytes).".into());
    }
    if skn_hex.len() != 64 || !skn_hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Invalid skn in seed file (expected 64 hex chars / 32 bytes).".into());
    }
    Ok((
        paired_at_unix,
        master_key_hex.to_ascii_lowercase(),
        skn_hex.to_ascii_lowercase(),
    ))
}

/// Inverse of firmware `battery_status_byte` (`findmykindle/src/haystack_beacon.c`).
fn battery_pct_from_status(status: u8) -> u8 {
    match (status >> 6) & 0x03 {
        0 => 100, // Full (>= 60%)
        1 => 45,  // Medium (30-59%)
        2 => 20,  // Low (10-29%)
        _ => 5,   // Critical (< 10%)
    }
}

fn decode_hex_28(s: &str) -> Option<[u8; 28]> {
    if s.len() != 56 {
        return None;
    }
    let bytes = s.as_bytes();
    let mut out = [0u8; 28];
    for i in 0..28 {
        let hi = (bytes[i * 2] as char).to_digit(16)?;
        let lo = (bytes[i * 2 + 1] as char).to_digit(16)?;
        out[i] = ((hi << 4) | lo) as u8;
    }
    Some(out)
}

/// Parse a 28-byte P-224 private key from raw bytes, 56 hex chars, base64, or `kindle.keys`.
fn parse_static_private_key(path: &Path, name: &str) -> Result<KeyPair, String> {
    let raw = std::fs::read(path)
        .map_err(|e| format!("Failed to read key file {}: {e}", path.display()))?;
    if raw.len() == 28 {
        return KeyPair::new(&raw, KeyPairType::Primary, Some(name.to_string()))
            .map_err(|e| format!("Invalid raw 28-byte P-224 private key: {e}"));
    }
    let text = std::str::from_utf8(&raw)
        .map_err(|_| "Key file is not raw 28 bytes or valid UTF-8 (hex/base64/kindle.keys).".to_string())?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err(format!("Key file {} is empty.", path.display()));
    }

    // Handle `kindle.keys` format (`Private key: <base64>`).
    for line in trimmed.lines() {
        let l = line.trim();
        if let Some(rest) = l.strip_prefix("Private key:") {
            let b64 = rest.trim();
            let kp = KeyPair::from_b64(b64)
                .map_err(|e| format!("Invalid base64 private key in kindle.keys: {e}"))?;
            return KeyPair::new(
                &kp.private_key_bytes(),
                KeyPairType::Primary,
                Some(name.to_string()),
            )
            .map_err(|e| format!("Invalid P-224 private key in kindle.keys: {e}"));
        }
    }

    // 56 hex characters -> 28 bytes.
    if let Some(bytes) = decode_hex_28(trimmed) {
        return KeyPair::new(&bytes, KeyPairType::Primary, Some(name.to_string()))
            .map_err(|e| format!("Invalid hex P-224 private key: {e}"));
    }

    // Base64 decoding to 28 bytes.
    if let Ok(kp) = KeyPair::from_b64(trimmed) {
        return KeyPair::new(
            &kp.private_key_bytes(),
            KeyPairType::Primary,
            Some(name.to_string()),
        )
        .map_err(|e| format!("Invalid base64 P-224 private key: {e}"));
    }

    Err("Key file does not contain a valid 28-byte P-224 private key (expected raw 28 bytes, 56 hex chars, base64, or kindle.keys).".into())
}

fn summarize_reports(
    reports: &[LocationReport],
    clamped_start: i64,
    clamped_end: i64,
) -> (usize, Option<i64>, Option<u8>, Option<f64>, Option<f64>, Vec<ReportSummaryItem>) {
    let mut report_count = 0usize;
    let mut last_seen_unix: Option<i64> = None;
    let mut battery_pct: Option<u8> = None;
    let mut latitude: Option<f64> = None;
    let mut longitude: Option<f64> = None;
    let mut recent_reports: Vec<ReportSummaryItem> = Vec::new();

    for report in reports {
        let ts = report.observed_at.unix_timestamp();
        if ts < clamped_start || ts > clamped_end {
            continue;
        }
        report_count += 1;
        let rep_bat = report
            .metadata
            .get("status")
            .and_then(|s| s.parse::<u8>().ok())
            .map(battery_pct_from_status);
        let (rep_lat, rep_lon) = if report.latitude.is_finite() && report.longitude.is_finite() {
            (Some(report.latitude), Some(report.longitude))
        } else {
            (None, None)
        };
        recent_reports.push(ReportSummaryItem {
            observed_at_unix: ts,
            battery_pct: rep_bat,
            latitude: rep_lat,
            longitude: rep_lon,
        });
        if last_seen_unix.is_none_or(|prev| ts >= prev) {
            last_seen_unix = Some(ts);
            if report.latitude.is_finite() && report.longitude.is_finite() {
                latitude = Some(report.latitude);
                longitude = Some(report.longitude);
            }
            if rep_bat.is_some() {
                battery_pct = rep_bat;
            }
        }
    }

    recent_reports.sort_by(|a, b| b.observed_at_unix.cmp(&a.observed_at_unix));
    recent_reports.truncate(50);

    (report_count, last_seen_unix, battery_pct, latitude, longitude, recent_reports)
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
            if matches!(login_res, LoginResult::SignedIn) {
                try_auto_save_session(&session).await;
            }
            {
                let mut guard = state.session.lock().map_err(|_| "lock poisoned")?;
                *guard = Some(session);
            }
            {
                let mut email_guard = state.email.lock().map_err(|_| "lock poisoned")?;
                *email_guard = Some(username);
            }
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
    Ok(login_state_str(session.login_state().await).into())
}

#[tauri::command]
pub async fn apple_session_info(
    state: tauri::State<'_, AppleState>,
) -> Result<AppleSessionInfoDto, String> {
    build_session_info(&state).await
}

#[tauri::command]
pub async fn apple_restore_session(
    state: tauri::State<'_, AppleState>,
    coreadi_path: Option<String>,
    machine_path: Option<String>,
    timezone: Option<String>,
    locale: Option<String>,
) -> Result<AppleSessionInfoDto, String> {
    let (coreadi, machine) = resolve_apple_paths(coreadi_path, machine_path);
    let session_path = session_json_path();

    if !Path::new(&coreadi).is_file() || !Path::new(&machine).is_file() || !session_path.is_file() {
        return build_session_info(&state).await;
    }

    let saved_blob = match std::fs::read_to_string(&session_path) {
        Ok(s) if !s.trim().is_empty() => s,
        _ => return build_session_info(&state).await,
    };

    let (session, _anisette) = open_session_with_coreadi(
        Path::new(&coreadi),
        Path::new(&machine),
        Some(&saved_blob),
        timezone.as_deref().filter(|s| !s.is_empty()),
        locale.as_deref().filter(|s| !s.is_empty()),
    )
    .map_err(|e| e.to_string())?;

    if session.login_state().await != LoginState::LoggedOut {
        let mut guard = state.session.lock().map_err(|_| "lock poisoned")?;
        *guard = Some(session);
        drop(guard);

        // Extract account email from the saved session envelope so Settings and re-auth know who is signed in.
        if let Ok(outer) = serde_json::from_str::<serde_json::Value>(&saved_blob) {
            let inner = outer
                .get("session")
                .and_then(|v| v.as_str())
                .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok());
            let email = inner
                .as_ref()
                .and_then(|j| {
                    j.get("username")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .or_else(|| {
                            j.get("info")
                                .and_then(|i| i.get("account_name"))
                                .and_then(|v| v.as_str())
                                .filter(|s| !s.trim().is_empty())
                        })
                })
                .map(|s| s.trim().to_string());
            if let Some(em) = email {
                let mut eguard = state.email.lock().map_err(|_| "lock poisoned")?;
                *eguard = Some(em);
            }
        }
    }

    build_session_info(&state).await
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
    if matches!(res, LoginResult::SignedIn) {
        try_auto_save_session(&session).await;
    }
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

    let baseline_ids = collect_beacon_store_ids(&ck).await?;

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
pub async fn fetch_device_status(
    state: tauri::State<'_, AppleState>,
    device_id: String,
    start_unix: i64,
    end_unix: i64,
) -> Result<DeviceStatusDto, String> {
    if start_unix >= end_unix {
        return Err("start_unix must be less than end_unix.".into());
    }
    let now = now_unix_secs();
    let min_allowed = now - 7 * 86_400;
    let clamped_start = start_unix.max(min_allowed).min(now);
    let clamped_end = end_unix.min(now).max(min_allowed);
    if clamped_start >= clamped_end {
        return Err("Requested time range is outside the available 7-day window.".into());
    }

    let devices = load_devices_from_disk()?;
    let device = devices
        .iter()
        .find(|d| d.id == device_id)
        .cloned()
        .ok_or_else(|| format!("Device '{device_id}' not found."))?;

    if device.mode != "bs" {
        let session_opt = state.session.lock().map_err(|_| "lock poisoned")?.as_ref().cloned();
        let logged_in = match session_opt.as_ref() {
            Some(s) => s.login_state().await == LoginState::LoggedIn,
            None => false,
        };
        if !logged_in {
            return Ok(DeviceStatusDto {
                device_id: device.id,
                source: "openhaystack".into(),
                battery_pct: device.last_battery_pct,
                report_count: 0,
                last_seen_unix: device.last_report_at_unix,
                latitude: None,
                longitude: None,
                recent_reports: Vec::new(),
                note: Some(
                    "Sign in to your Apple Account in Settings to fetch reports, or view in OpenTagViewer / go-haystack."
                        .into(),
                ),
            });
        }
        let session = session_opt.unwrap();

        let key_path = match device
            .seed_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(p) => PathBuf::from(p),
            None => {
                return Ok(DeviceStatusDto {
                    device_id: device.id,
                    source: "openhaystack".into(),
                    battery_pct: device.last_battery_pct,
                    report_count: 0,
                    last_seen_unix: device.last_report_at_unix,
                    latitude: None,
                    longitude: None,
                    recent_reports: Vec::new(),
                    note: Some(
                        "No private key file (kindle.keys or 28-byte P-224 key) recorded for this Custom Key device. View in OpenTagViewer / go-haystack."
                            .into(),
                    ),
                });
            }
        };

        if !key_path.is_file() {
            return Ok(DeviceStatusDto {
                device_id: device.id,
                source: "openhaystack".into(),
                battery_pct: device.last_battery_pct,
                report_count: 0,
                last_seen_unix: device.last_report_at_unix,
                latitude: None,
                longitude: None,
                recent_reports: Vec::new(),
                note: Some(format!(
                    "Key file not found at {}. View in OpenTagViewer / go-haystack.",
                    key_path.display()
                )),
            });
        }

        let key_pair = match parse_static_private_key(&key_path, &device.name) {
            Ok(kp) => kp,
            Err(err) => {
                return Ok(DeviceStatusDto {
                    device_id: device.id,
                    source: "openhaystack".into(),
                    battery_pct: device.last_battery_pct,
                    report_count: 0,
                    last_seen_unix: device.last_report_at_unix,
                    latitude: None,
                    longitude: None,
                    recent_reports: Vec::new(),
                    note: Some(format!("{err} View in OpenTagViewer / go-haystack.")),
                });
            }
        };

        let client = ReportClient::new(session.account()).with_max_requests(Some(6));
        let results = client
            .fetch_key_history(&[key_pair])
            .await
            .map_err(|e| e.to_string())?;
        let reports: &[LocationReport] = results
            .first()
            .map(|(_, res)| res.reports.as_slice())
            .unwrap_or(&[]);

        let (report_count, last_seen_unix, battery_pct, latitude, longitude, recent_reports) =
            summarize_reports(reports, clamped_start, clamped_end);

        if last_seen_unix.is_some() {
            if let Ok(mut list) = load_devices_from_disk() {
                if let Some(rec) = list.iter_mut().find(|d| d.id == device.id) {
                    if battery_pct.is_some() {
                        rec.last_battery_pct = battery_pct;
                    }
                    rec.last_report_at_unix = last_seen_unix;
                    let _ = save_devices_to_disk(&list);
                }
            }
        }

        let note = if report_count == 0 {
            Some("No reports found in the selected time window for this custom key.".into())
        } else {
            None
        };

        return Ok(DeviceStatusDto {
            device_id: device.id,
            source: "apple".into(),
            battery_pct: battery_pct.or(device.last_battery_pct),
            report_count,
            last_seen_unix: last_seen_unix.or(device.last_report_at_unix),
            latitude,
            longitude,
            recent_reports,
            note,
        });
    }

    let session = match state.session.lock().map_err(|_| "lock poisoned")?.as_ref().cloned() {
        Some(s) => s,
        None => return Err("Sign in to Apple in Settings to fetch device status.".into()),
    };
    if session.login_state().await != LoginState::LoggedIn {
        return Err("Sign in to Apple in Settings to fetch device status.".into());
    }

    let seed_path = match device.seed_path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => PathBuf::from(p),
        None => {
            return Ok(DeviceStatusDto {
                device_id: device.id,
                source: "unavailable".into(),
                battery_pct: device.last_battery_pct,
                report_count: 0,
                last_seen_unix: device.last_report_at_unix,
                latitude: None,
                longitude: None,
                recent_reports: Vec::new(),
                note: Some("No findmy_seed.txt path recorded for this device.".into()),
            });
        }
    };

    let (paired_at_unix, master_key_hex, skn_hex) = parse_seed_file(&seed_path)?;
    let paired_iso = unix_to_rfc3339(paired_at_unix);
    let zero_sks_hex = "00".repeat(32);
    let accessory_json = serde_json::json!({
        "type": "accessory",
        "master_key": master_key_hex,
        "skn": skn_hex,
        "sks": zero_sks_hex,
        "paired_at": paired_iso,
        "name": device.name,
        "model": null,
        "identifier": device.id,
        "alignment_date": paired_iso,
        "alignment_index": 0,
    })
    .to_string();
    let accessory = AccessoryKeys::from_json_str(&accessory_json).map_err(|e| e.to_string())?;

    // Query per-key via `fetch_key_history` (one `fetch` entry per key).
    // Grouping all rolling keys into a single `fetch_location_history` entry
    // causes Apple's `acsnservice/fetch` to return only a small recent subset.
    let start_idx = ((clamped_start - paired_at_unix) / 900 - 1).max(0) as i32;
    let end_idx = ((clamped_end - paired_at_unix) / 900).max(0) as i32;
    let keys: Vec<KeyPair> = accessory
        .keys_between(start_idx, end_idx)
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|(_, k)| k)
        .filter(|k| k.key_type() == KeyPairType::Primary)
        .collect();

    let client = ReportClient::new(session.account());
    let mut all_reports: Vec<LocationReport> = Vec::new();
    let mut seen: std::collections::HashSet<(i64, u64, u64)> = std::collections::HashSet::new();
    for chunk in keys.chunks(250) {
        let results = client
            .fetch_key_history(chunk)
            .await
            .map_err(|e| e.to_string())?;
        for (_, res) in results {
            for r in res.reports {
                let dedup = (
                    r.observed_at.unix_timestamp(),
                    r.latitude.to_bits(),
                    r.longitude.to_bits(),
                );
                if seen.insert(dedup) {
                    all_reports.push(r);
                }
            }
        }
    }

    // Extract count, latest timestamp, battery status, latest coords (for Maps buttons only), and recent list (no coords).
    let (report_count, last_seen_unix, battery_pct, latitude, longitude, recent_reports) =
        summarize_reports(&all_reports, clamped_start, clamped_end);

    if last_seen_unix.is_some() {
        if let Ok(mut list) = load_devices_from_disk() {
            if let Some(rec) = list.iter_mut().find(|d| d.id == device.id) {
                if battery_pct.is_some() {
                    rec.last_battery_pct = battery_pct;
                }
                rec.last_report_at_unix = last_seen_unix;
                let _ = save_devices_to_disk(&list);
            }
        }
    }

    let note = if report_count == 0 {
        Some("No reports found in the selected time window.".into())
    } else {
        None
    };

    Ok(DeviceStatusDto {
        device_id: device.id,
        source: "apple".into(),
        battery_pct: battery_pct.or(device.last_battery_pct),
        report_count,
        last_seen_unix: last_seen_unix.or(device.last_report_at_unix),
        latitude,
        longitude,
        recent_reports,
        note,
    })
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
    let mut email_guard = state.email.lock().map_err(|_| "lock poisoned")?;
    *email_guard = None;
    let mut rec_guard = state.recovery_devices.lock().map_err(|_| "lock poisoned")?;
    rec_guard.clear();
    Ok("Cleared in-memory Apple session.".into())
}
