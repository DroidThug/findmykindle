#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "apple-core")]
mod apple_cmd;

use findmykindle_core::pair::{pair_upload_file, PairKind};
use findmykindle_core::{keygen, seed};
use std::path::{Path, PathBuf};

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
            message: "Sign in with your Apple ID to connect your Kindle.".into(),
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
        pair_upload_file(&host, port, &pin, pair_kind, &path).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| e.to_string())?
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
                apple_cmd::apple_2fa_methods,
                apple_cmd::apple_2fa_request,
                apple_cmd::apple_2fa_submit,
                apple_cmd::apple_beacon_register,
                apple_cmd::apple_save_state,
                apple_cmd::apple_logout,
                generate_keys,
                export_seed,
                pair_kindle
            ])
            .run(tauri::generate_context!())
            .expect("error while running tauri application");
    }
    #[cfg(not(feature = "apple-core"))]
    {
        tauri::Builder::default()
            .invoke_handler(tauri::generate_handler![
                apple_backend_status,
                generate_keys,
                export_seed,
                pair_kindle
            ])
            .run(tauri::generate_context!())
            .expect("error while running tauri application");
    }
}
