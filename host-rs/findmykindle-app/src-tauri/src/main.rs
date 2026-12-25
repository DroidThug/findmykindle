#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(feature = "apple-core")]
mod apple_cmd;

use findmykindle_core::ssh::KindleClient;
use findmykindle_core::{keygen, seed};
use std::path::Path;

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
fn check_kindle(host: String, port: u16, user: String, password: String) -> Result<String, String> {
    let addr = format!("{host}:{port}");
    let client = KindleClient::connect(&addr, &user, &password).map_err(|e| e.to_string())?;
    client.check_kindle().map_err(|e| e.to_string())
}

#[tauri::command]
fn apple_backend_status() -> Result<String, String> {
    #[cfg(feature = "apple-core")]
    {
        Ok("Native apple-core backend compiled in (OS token: Mac OS X).".into())
    }
    #[cfg(not(feature = "apple-core"))]
    {
        Ok("Built without --features apple-core. Use Export Seed below (or rebuild with --features apple-core).".into())
    }
}

#[tauri::command]
fn deploy_seed(
    host: String,
    port: u16,
    user: String,
    password: String,
    seed_path: String,
) -> Result<String, String> {
    let addr = format!("{host}:{port}");
    let client = KindleClient::connect(&addr, &user, &password).map_err(|e| e.to_string())?;
    client
        .upload_file(Path::new(&seed_path), "/tmp/findmy_seed.txt", 0o600)
        .map_err(|e| e.to_string())?;
    client
        .exec("mv /tmp/findmy_seed.txt /var/local/findmy_seed.txt && chmod 600 /var/local/findmy_seed.txt")
        .map_err(|e| e.to_string())?;
    Ok(format!("Uploaded seed to {addr}:/var/local/findmy_seed.txt (0600)"))
}

#[tauri::command]
fn deploy_key(
    host: String,
    port: u16,
    user: String,
    password: String,
    key_path: String,
) -> Result<String, String> {
    let addr = format!("{host}:{port}");
    let client = KindleClient::connect(&addr, &user, &password).map_err(|e| e.to_string())?;
    client
        .upload_file(Path::new(&key_path), "/mnt/us/haystack.key", 0o644)
        .map_err(|e| e.to_string())?;
    Ok(format!("Uploaded key to {addr}:/mnt/us/haystack.key"))
}

#[tauri::command]
fn deploy_kindle(
    host: String,
    port: u16,
    user: String,
    password: String,
    binary_path: String,
    kual_dir: String,
) -> Result<String, String> {
    let addr = format!("{host}:{port}");
    let client = KindleClient::connect(&addr, &user, &password).map_err(|e| e.to_string())?;
    client
        .upload_file(Path::new(&binary_path), "/mnt/us/haystack_beacon", 0o755)
        .map_err(|e| e.to_string())?;
    client
        .upload_dir(Path::new(&kual_dir), "/mnt/us/extensions/kindle_findmy")
        .map_err(|e| e.to_string())?;
    Ok(format!("Deployed haystack_beacon and KUAL extension to {addr}"))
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
                check_kindle,
                deploy_seed,
                deploy_key,
                deploy_kindle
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
                check_kindle,
                deploy_seed,
                deploy_key,
                deploy_kindle
            ])
            .run(tauri::generate_context!())
            .expect("error while running tauri application");
    }
}
