//! Local device registry (`devices.json`) and shared status DTOs for `findmykindle-app`.

use serde::{Deserialize, Serialize};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Persisted metadata for a paired Kindle tracker (never contains raw coordinates or Apple secrets).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceRecord {
    pub id: String,
    pub name: String,
    pub emoji: String,
    /// `"oh"` (OpenHaystack) or `"bs"` (Apple BeaconStore).
    pub mode: String,
    pub host: Option<String>,
    pub key_fingerprint: Option<String>,
    pub seed_path: Option<String>,
    pub paired_at_unix: i64,
    pub last_battery_pct: Option<u8>,
    pub last_report_at_unix: Option<i64>,
}

/// Summary status returned to the UI. Never includes raw latitude or longitude.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceStatusDto {
    pub device_id: String,
    /// `"apple"` | `"openhaystack"` | `"unavailable"`.
    pub source: String,
    pub battery_pct: Option<u8>,
    pub report_count: usize,
    pub last_seen_unix: Option<i64>,
    pub note: Option<String>,
}

/// Platform-standard application data directory for `findmykindle`.
pub fn default_data_dir() -> PathBuf {
    #[cfg(feature = "apple-core")]
    {
        findmykindle_core::coreadi_anisette::default_app_data_dir()
    }
    #[cfg(not(feature = "apple-core"))]
    {
        #[cfg(target_os = "macos")]
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join("Library/Application Support/findmykindle");
        }
        #[cfg(target_os = "windows")]
        if let Ok(appdata) = std::env::var("APPDATA") {
            return PathBuf::from(appdata).join("findmykindle");
        }
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("findmykindle");
            }
        }
        if let Ok(home) = std::env::var("HOME") {
            return PathBuf::from(home).join(".local/share/findmykindle");
        }
        PathBuf::from(".findmykindle")
    }
}

pub(crate) fn devices_json_path() -> PathBuf {
    default_data_dir().join("devices.json")
}

/// Atomically write `contents` to `path` via a sibling temp file + rename, with `0600` perms on Unix.
pub(crate) fn write_private_file(path: &Path, contents: &[u8]) -> Result<(), String> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    fs::create_dir_all(parent).map_err(|e| format!("Failed to create {}: {e}", parent.display()))?;

    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("data.json");
    let pid = std::process::id();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = parent.join(format!(".{file_name}.{pid}.{nanos}.tmp"));

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }

    let mut f = opts
        .open(&tmp)
        .map_err(|e| format!("Failed to create temp file {}: {e}", tmp.display()))?;

    let write_res = (|| -> Result<(), String> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(fs::Permissions::from_mode(0o600))
                .map_err(|e| format!("Failed to set permissions on {}: {e}", tmp.display()))?;
        }
        f.write_all(contents)
            .map_err(|e| format!("Failed to write {}: {e}", tmp.display()))?;
        f.sync_all()
            .map_err(|e| format!("Failed to sync {}: {e}", tmp.display()))?;
        drop(f);
        fs::rename(&tmp, path)
            .map_err(|e| format!("Failed to rename {} to {}: {e}", tmp.display(), path.display()))?;
        Ok(())
    })();

    if write_res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    write_res
}

pub(crate) fn load_devices_from_disk() -> Result<Vec<DeviceRecord>, String> {
    let path = devices_json_path();
    if !path.is_file() {
        return Ok(Vec::new());
    }
    let raw = fs::read_to_string(&path)
        .map_err(|e| format!("Failed to read {}: {e}", path.display()))?;
    if raw.trim().is_empty() {
        return Ok(Vec::new());
    }
    serde_json::from_str::<Vec<DeviceRecord>>(&raw)
        .map_err(|e| format!("Failed to parse {}: {e}", path.display()))
}

pub(crate) fn save_devices_to_disk(devices: &[DeviceRecord]) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(devices)
        .map_err(|e| format!("Failed to serialize devices: {e}"))?;
    write_private_file(&devices_json_path(), &json)
}

#[tauri::command]
pub fn default_data_dir_cmd() -> String {
    default_data_dir().display().to_string()
}

#[tauri::command]
pub fn list_devices() -> Result<Vec<DeviceRecord>, String> {
    load_devices_from_disk()
}

#[tauri::command]
pub fn save_device(device: DeviceRecord) -> Result<Vec<DeviceRecord>, String> {
    if device.id.trim().is_empty() {
        return Err("Device id must not be empty.".into());
    }
    if device.mode != "oh" && device.mode != "bs" {
        return Err(format!(
            "Invalid device mode '{}' (expected 'oh' or 'bs').",
            device.mode
        ));
    }
    let mut devices = load_devices_from_disk()?;
    if let Some(existing) = devices.iter_mut().find(|d| d.id == device.id) {
        *existing = device;
    } else {
        devices.push(device);
    }
    save_devices_to_disk(&devices)?;
    Ok(devices)
}

#[tauri::command]
pub fn remove_device(id: String) -> Result<Vec<DeviceRecord>, String> {
    let mut devices = load_devices_from_disk()?;
    devices.retain(|d| d.id != id);
    save_devices_to_disk(&devices)?;
    Ok(devices)
}
