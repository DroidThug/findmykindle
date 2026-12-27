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

/// Single report entry for status history (never contains coordinates).
#[derive(Debug, Clone, Serialize)]
pub struct ReportSummaryItem {
    pub observed_at_unix: i64,
    pub battery_pct: Option<u8>,
}

/// Summary status returned to the UI, including latest coordinates only for Maps links.
#[derive(Debug, Clone, Serialize)]
pub struct DeviceStatusDto {
    pub device_id: String,
    /// `"apple"` | `"openhaystack"` | `"unavailable"`.
    pub source: String,
    pub battery_pct: Option<u8>,
    pub report_count: usize,
    pub last_seen_unix: Option<i64>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub recent_reports: Vec<ReportSummaryItem>,
    pub note: Option<String>,
}

/// Open an Apple Maps or Google Maps URL in the OS default browser.
/// Strictly allow-lists Maps HTTPS origins so arbitrary URLs cannot be launched.
#[tauri::command]
pub fn open_maps_url(url: String) -> Result<(), String> {
    let trimmed = url.trim();
    let allowed = trimmed.starts_with("https://maps.apple.com/")
        || trimmed.starts_with("https://www.google.com/maps");
    if !allowed {
        return Err("Only Apple Maps and Google Maps links are allowed.".into());
    }
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("open").arg(trimmed).status();
    #[cfg(target_os = "windows")]
    let status = std::process::Command::new("cmd")
        .args(["/C", "start", "", trimmed])
        .status();
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let status = std::process::Command::new("xdg-open").arg(trimmed).status();

    match status {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("Could not open browser (exit {s}).")),
        Err(e) => Err(format!("Could not open browser: {e}")),
    }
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

#[cfg(target_os = "macos")]
fn escape_applescript_str(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

#[cfg(target_os = "windows")]
fn escape_ps_single_quoted(s: &str) -> String {
    s.replace('\'', "''")
}

/// Open a native OS file chooser dialog (zero extra dependencies).
/// Returns `Ok(None)` if the user cancels.
#[tauri::command]
pub fn pick_file(title: String, filter_ext: Option<String>) -> Result<Option<String>, String> {
    let ext = filter_ext
        .map(|s| s.trim().trim_start_matches('.').to_string())
        .filter(|s| !s.is_empty());

    #[cfg(target_os = "macos")]
    {
        let escaped_title = escape_applescript_str(&title);
        let type_clause = match ext.as_deref() {
            Some(e) => format!(" of type {{\"{}\"}}", escape_applescript_str(e)),
            None => String::new(),
        };
        let script = format!("POSIX path of (choose file with prompt \"{escaped_title}\"{type_clause})");
        let output = std::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .map_err(|e| format!("Failed to run osascript: {e}"))?;
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Ok(if path.is_empty() { None } else { Some(path) });
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("-128") {
            return Ok(None);
        }
        Err(format!("File picker failed: {}", stderr.trim()))
    }

    #[cfg(target_os = "windows")]
    {
        let escaped_title = escape_ps_single_quoted(&title);
        let filter = match ext.as_deref() {
            Some(e) => {
                let ee = escape_ps_single_quoted(e);
                format!("{ee} files (*.{ee})|*.{ee}|All files (*.*)|*.*")
            }
            None => "All files (*.*)|*.*".to_string(),
        };
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.OpenFileDialog; \
             $d.Title = '{escaped_title}'; \
             $d.Filter = '{filter}'; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}"
        );
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .map_err(|e| format!("Failed to run PowerShell: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("File picker failed: {}", stderr.trim()));
        }
        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(if path.is_empty() { None } else { Some(path) })
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let mut zenity = std::process::Command::new("zenity");
        zenity.args(["--file-selection", &format!("--title={title}")]);
        if let Some(ref e) = ext {
            zenity.arg(format!("--file-filter=*.{e}"));
        }
        match zenity.output() {
            Ok(output) => {
                if output.status.success() {
                    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    Ok(if path.is_empty() { None } else { Some(path) })
                } else if output.status.code() == Some(1) {
                    Ok(None)
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    Err(format!("File picker failed: {}", stderr.trim()))
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                let mut kdialog = std::process::Command::new("kdialog");
                kdialog.arg("--getopenfilename");
                kdialog.arg(".");
                if let Some(ref e) = ext {
                    kdialog.arg(format!("*.{e}"));
                }
                kdialog.args(["--title", &title]);
                let output = kdialog
                    .output()
                    .map_err(|e| format!("Neither zenity nor kdialog is available: {e}"))?;
                if output.status.success() {
                    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    Ok(if path.is_empty() { None } else { Some(path) })
                } else if output.status.code() == Some(1) {
                    Ok(None)
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    Err(format!("File picker failed: {}", stderr.trim()))
                }
            }
            Err(err) => Err(format!("Failed to run zenity: {err}")),
        }
    }
}

/// Open a native OS save file dialog (zero extra dependencies).
/// Returns `Ok(None)` if the user cancels.
#[tauri::command]
pub fn pick_save_file(title: String, default_name: String) -> Result<Option<String>, String> {
    #[cfg(target_os = "macos")]
    {
        let escaped_title = escape_applescript_str(&title);
        let escaped_name = escape_applescript_str(&default_name);
        let script = format!(
            "POSIX path of (choose file name with prompt \"{escaped_title}\" default name \"{escaped_name}\")"
        );
        let output = std::process::Command::new("osascript")
            .args(["-e", &script])
            .output()
            .map_err(|e| format!("Failed to run osascript: {e}"))?;
        if output.status.success() {
            let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
            return Ok(if path.is_empty() { None } else { Some(path) });
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("-128") {
            return Ok(None);
        }
        Err(format!("Save dialog failed: {}", stderr.trim()))
    }

    #[cfg(target_os = "windows")]
    {
        let escaped_title = escape_ps_single_quoted(&title);
        let escaped_name = escape_ps_single_quoted(&default_name);
        let script = format!(
            "Add-Type -AssemblyName System.Windows.Forms; \
             $d = New-Object System.Windows.Forms.SaveFileDialog; \
             $d.Title = '{escaped_title}'; \
             $d.FileName = '{escaped_name}'; \
             if ($d.ShowDialog() -eq 'OK') {{ Write-Output $d.FileName }}"
        );
        let output = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .map_err(|e| format!("Failed to run PowerShell: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(format!("Save dialog failed: {}", stderr.trim()));
        }
        let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
        Ok(if path.is_empty() { None } else { Some(path) })
    }

    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    {
        let mut zenity = std::process::Command::new("zenity");
        zenity.args([
            "--file-selection",
            "--save",
            "--confirm-overwrite",
            &format!("--title={title}"),
            &format!("--filename={default_name}"),
        ]);
        match zenity.output() {
            Ok(output) => {
                if output.status.success() {
                    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    Ok(if path.is_empty() { None } else { Some(path) })
                } else if output.status.code() == Some(1) {
                    Ok(None)
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    Err(format!("Save dialog failed: {}", stderr.trim()))
                }
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                let output = std::process::Command::new("kdialog")
                    .args(["--getsavefilename", &default_name, "--title", &title])
                    .output()
                    .map_err(|e| format!("Neither zenity nor kdialog is available: {e}"))?;
                if output.status.success() {
                    let path = String::from_utf8_lossy(&output.stdout).trim().to_string();
                    Ok(if path.is_empty() { None } else { Some(path) })
                } else if output.status.code() == Some(1) {
                    Ok(None)
                } else {
                    let stderr = String::from_utf8_lossy(&output.stderr);
                    Err(format!("Save dialog failed: {}", stderr.trim()))
                }
            }
            Err(err) => Err(format!("Failed to run zenity: {err}")),
        }
    }
}

/// Export `devices.json` atomically (`0600` on Unix) to `dest_path`.
#[tauri::command]
pub fn export_devices_backup(dest_path: String) -> Result<String, String> {
    let dest = dest_path.trim();
    if dest.is_empty() {
        return Err("Destination path must not be empty.".into());
    }
    let devices = load_devices_from_disk()?;
    let json = serde_json::to_vec_pretty(&devices)
        .map_err(|e| format!("Failed to serialize devices: {e}"))?;
    write_private_file(Path::new(dest), &json)?;
    Ok(format!("Exported {} device(s) to {dest}", devices.len()))
}

/// Import a `devices.json` backup, validate records, upsert by `id`, and save atomically (`0600`).
#[tauri::command]
pub fn import_devices_backup(src_path: String) -> Result<Vec<DeviceRecord>, String> {
    let src = src_path.trim();
    if src.is_empty() {
        return Err("Source path must not be empty.".into());
    }
    let raw = fs::read_to_string(src)
        .map_err(|e| format!("Failed to read backup file {src}: {e}"))?;
    let imported: Vec<DeviceRecord> = serde_json::from_str(&raw)
        .map_err(|e| format!("Failed to parse backup file {src}: {e}"))?;
    for rec in &imported {
        if rec.id.trim().is_empty() {
            return Err("Backup contains a device with an empty id.".into());
        }
        if rec.mode != "oh" && rec.mode != "bs" {
            return Err(format!(
                "Backup contains device '{}' with invalid mode '{}' (expected 'oh' or 'bs').",
                rec.id, rec.mode
            ));
        }
    }
    let mut devices = load_devices_from_disk()?;
    for rec in imported {
        if let Some(existing) = devices.iter_mut().find(|d| d.id == rec.id) {
            *existing = rec;
        } else {
            devices.push(rec);
        }
    }
    save_devices_to_disk(&devices)?;
    Ok(devices)
}
