#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "apple-core")]
mod apple_cmd;
mod devices;

use findmykindle_core::pair::{friendly_pair_error, pair_upload_file, scan_pairing_subnet, PairKind};
use findmykindle_core::{keygen, seed};
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(serde::Serialize)]
struct AppleBackendStatus {
    enabled: bool,
    message: String,
}

#[tauri::command]
fn generate_keys(out_dir: String) -> Result<String, String> {
    let key = keygen::generate_keypair();
    keygen::write_key_files(&key, Path::new(&out_dir)).map_err(|e| e.to_string())?;
    Ok(format!(
        "Wrote {out_dir}/kindle.keys and {out_dir}/haystack.key\nBLE MAC: {}",
        key.ble_mac
    ))
}

#[tauri::command]
fn generate_rolling_keys(out_dir: String, name: Option<String>) -> Result<String, String> {
    let rec = keygen::generate_rolling_seed();
    keygen::write_rolling_files(&rec, Path::new(&out_dir), name.as_deref())
        .map_err(|e| e.to_string())?;
    Ok(format!(
        "Wrote {out_dir}/findmy_seed.txt and {out_dir}/accessory.json (paired_at={})",
        rec.paired_at_unix
    ))
}

#[tauri::command]
fn export_seed(tracker_path: String, out_path: String) -> Result<String, String> {
    let rec = seed::load_tracker_json(Path::new(&tracker_path)).map_err(|e| e.to_string())?;
    seed::write_seed_file(&rec, Path::new(&out_path)).map_err(|e| e.to_string())?;
    Ok(format!("Wrote {out_path} (paired_at={})", rec.paired_at_unix))
}

#[tauri::command]
fn apple_backend_status() -> AppleBackendStatus {
    #[cfg(feature = "apple-core")]
    {
        AppleBackendStatus {
            enabled: true,
            message: "Sign in with your Apple Account to connect your Kindle.".into(),
        }
    }
    #[cfg(not(feature = "apple-core"))]
    {
        AppleBackendStatus {
            enabled: false,
            message: "Apple Find My sign-in isn't enabled in this build. Use OpenHaystack or import an existing backup below.".into(),
        }
    }
}

#[tauri::command]
async fn pair_kindle(
    host: String,
    port: u16,
    pin: String,
    kind: String,
    file_path: String,
) -> Result<String, String> {
    let pair_kind = match kind.as_str() {
        "seed" => PairKind::Seed,
        "key" => PairKind::Key,
        other => return Err(format!("Unknown credential kind '{other}' (expected 'seed' or 'key')")),
    };
    let path = PathBuf::from(file_path);
    tauri::async_runtime::spawn_blocking(move || {
        pair_upload_file(&host, port, &pin, pair_kind, &path).map_err(|e| friendly_pair_error(&e))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
async fn scan_kindle_pairing(port: u16) -> Result<Vec<String>, String> {
    tauri::async_runtime::spawn_blocking(move || scan_pairing_subnet(port))
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn reveal_in_finder(path: String) -> Result<(), String> {
    let trimmed = path.trim();
    if trimmed.is_empty() {
        return Err("Path is empty.".into());
    }
    let canon = PathBuf::from(trimmed)
        .canonicalize()
        .map_err(|e| format!("Path does not exist or cannot be accessed: {e}"))?;

    #[cfg(target_os = "macos")]
    let res = Command::new("open").arg("-R").arg(&canon).spawn();
    #[cfg(target_os = "windows")]
    let res = Command::new("explorer")
        .arg(format!("/select,{}", canon.display()))
        .spawn();
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    let res = Command::new("xdg-open")
        .arg(canon.parent().unwrap_or(&canon))
        .spawn();

    res.map(|_| ())
        .map_err(|e| format!("Failed to launch file manager: {e}"))
}

#[tauri::command]
fn close_app(window: tauri::Window) {
    let _ = window.close();
}

#[cfg(not(feature = "apple-core"))]
#[derive(serde::Serialize)]
struct AppleSessionInfoDto {
    state: String,
    email: Option<String>,
    machine_serial: Option<String>,
    saved_state_present: bool,
}

#[cfg(not(feature = "apple-core"))]
#[tauri::command]
fn apple_session_info() -> AppleSessionInfoDto {
    let saved_state_present = devices::default_data_dir().join("session.json").is_file();
    AppleSessionInfoDto {
        state: "logged_out".into(),
        email: None,
        machine_serial: None,
        saved_state_present,
    }
}

#[cfg(not(feature = "apple-core"))]
#[tauri::command]
fn apple_restore_session() -> AppleSessionInfoDto {
    apple_session_info()
}

#[cfg(not(feature = "apple-core"))]
#[tauri::command]
fn fetch_device_status(
    device_id: String,
    start_unix: i64,
    end_unix: i64,
) -> Result<devices::DeviceStatusDto, String> {
    if start_unix >= end_unix {
        return Err("start_unix must be less than end_unix.".into());
    }
    let list = devices::load_devices_from_disk()?;
    let device = list
        .into_iter()
        .find(|d| d.id == device_id)
        .ok_or_else(|| format!("Device '{device_id}' not found."))?;
    if device.mode != "bs" {
        Ok(devices::DeviceStatusDto {
            device_id: device.id,
            source: "openhaystack".into(),
            battery_pct: device.last_battery_pct,
            report_count: 0,
            last_seen_unix: device.last_report_at_unix,
            latitude: None,
            longitude: None,
            recent_reports: Vec::new(),
            note: Some(
                "Custom Key devices don't have a built-in report source yet. View location in OpenTagViewer, go-haystack, or OpenHaystack."
                    .into(),
            ),
        })
    } else {
        Err("Apple Find My sign-in isn't enabled in this build.".into())
    }
}

fn main() {
    #[cfg(feature = "apple-core")]
    {
        tauri::Builder::default()
            .manage(apple_cmd::AppleState::default())
            .invoke_handler(tauri::generate_handler![
                apple_backend_status,
                apple_cmd::apple_local_setup_status,
                apple_cmd::apple_fetch_coreadi,
                apple_cmd::apple_import_coreadi,
                apple_cmd::apple_provision_machine,
                apple_cmd::apple_login,
                apple_cmd::apple_session_state,
                apple_cmd::apple_session_info,
                apple_cmd::apple_restore_session,
                apple_cmd::apple_2fa_methods,
                apple_cmd::apple_2fa_request,
                apple_cmd::apple_2fa_submit,
                apple_cmd::apple_beacon_register,
                apple_cmd::apple_recovery_devices,
                apple_cmd::apple_beacon_register_live,
                apple_cmd::fetch_device_status,
                apple_cmd::apple_save_state,
                apple_cmd::apple_logout,
                devices::default_data_dir_cmd,
                devices::list_devices,
                devices::save_device,
                devices::remove_device,
                devices::open_maps_url,
                devices::pick_file,
                devices::pick_save_file,
                devices::export_devices_backup,
                devices::import_devices_backup,
                devices::export_device_key,
                generate_keys,
                generate_rolling_keys,
                export_seed,
                pair_kindle,
                scan_kindle_pairing,
                reveal_in_finder,
                close_app
            ])
            .run(tauri::generate_context!())
            .expect("error while running tauri application");
    }
    #[cfg(not(feature = "apple-core"))]
    {
        tauri::Builder::default()
            .invoke_handler(tauri::generate_handler![
                apple_backend_status,
                apple_session_info,
                apple_restore_session,
                fetch_device_status,
                devices::default_data_dir_cmd,
                devices::list_devices,
                devices::save_device,
                devices::remove_device,
                devices::open_maps_url,
                devices::pick_file,
                devices::pick_save_file,
                devices::export_devices_backup,
                devices::import_devices_backup,
                devices::export_device_key,
                generate_keys,
                generate_rolling_keys,
                export_seed,
                pair_kindle,
                scan_kindle_pairing,
                reveal_in_finder,
                close_app
            ])
            .run(tauri::generate_context!())
            .expect("error while running tauri application");
    }
}
