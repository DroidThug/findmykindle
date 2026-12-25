#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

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
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            generate_keys,
            export_seed,
            check_kindle,
            deploy_kindle
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
