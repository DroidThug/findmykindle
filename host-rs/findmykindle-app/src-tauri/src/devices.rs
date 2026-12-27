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

/// Single report entry for status history (coords are used strictly for per-row Maps links).
#[derive(Debug, Clone, Serialize)]
pub struct ReportSummaryItem {
    pub observed_at_unix: i64,
    pub battery_pct: Option<u8>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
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

fn unix_to_rfc3339_utc(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let hh = tod / 3_600;
    let mm = (tod % 3_600) / 60;
    let ss = tod % 60;
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!("{y:04}-{m:02}-{d:02}T{hh:02}:{mm:02}:{ss:02}Z")
}

/// Export a paired device's key/seed for an external viewer client (`opentagviewer`, `openhaystack`, `macless`).
#[tauri::command]
pub fn export_device_key(
    device_id: String,
    format: String,
    out_path: String,
) -> Result<String, String> {
    let out = PathBuf::from(out_path.trim());
    if out_path.trim().is_empty() {
        return Err("Output path cannot be empty.".into());
    }
    let devices = load_devices_from_disk()?;
    let device = devices
        .iter()
        .find(|d| d.id == device_id)
        .ok_or_else(|| format!("Device '{device_id}' not found."))?;
    let src_str = device
        .seed_path
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| "No key or seed file path recorded for this device.".to_string())?;
    let src_path = Path::new(src_str);
    let raw = fs::read_to_string(src_path)
        .map_err(|e| format!("Failed to read {src_str}: {e}"))?;

    match format.as_str() {
        "opentagviewer" => {
            // Expect rolling seed file: "<paired_at_unix> <master_key_56hex> <skn_64hex>"
            let line = raw
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .ok_or_else(|| format!("Seed file {src_str} is empty."))?;
            let mut parts = line.split_whitespace();
            let paired_str = parts
                .next()
                .ok_or_else(|| "This device uses a static key; export as OpenHaystack or macless-haystack instead.".to_string())?;
            let mk_hex = parts
                .next()
                .ok_or_else(|| "This device uses a static key; export as OpenHaystack or macless-haystack instead.".to_string())?;
            let skn_hex = parts
                .next()
                .ok_or_else(|| "This device uses a static key; export as OpenHaystack or macless-haystack instead.".to_string())?;
            let paired_unix: i64 = paired_str
                .parse()
                .map_err(|_| "This device does not appear to use a rolling seed file (findmy_seed.txt).".to_string())?;
            if mk_hex.len() != 56 || skn_hex.len() != 64 {
                return Err("Invalid rolling seed format (expected 28-byte master key and 32-byte skn).".into());
            }
            let paired_iso = unix_to_rfc3339_utc(paired_unix);
            let json = serde_json::json!({
                "type": "accessory",
                "master_key": mk_hex.to_ascii_lowercase(),
                "skn": skn_hex.to_ascii_lowercase(),
                "sks": "00".repeat(32),
                "paired_at": paired_iso,
                "name": device.name,
                "model": serde_json::Value::Null,
                "identifier": device.id,
                "alignment_date": paired_iso,
                "alignment_index": 0,
            });
            let body = serde_json::to_string_pretty(&json).map_err(|e| e.to_string())?;
            write_private_file(&out, format!("{body}\n").as_bytes())?;
            Ok(format!("Exported OpenTagViewer / FindMy.py accessory JSON to {}", out.display()))
        }
        "openhaystack" | "macless" => {
            // Never fall back to a sibling kindle.keys for a rolling seed device!
            let first_line = raw.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
            let mut parts = first_line.split_whitespace();
            let looks_rolling = matches!(
                (parts.next(), parts.next(), parts.next()),
                (Some(ts), Some(mk), Some(skn))
                    if ts.parse::<i64>().is_ok() && mk.len() == 56 && skn.len() == 64
            );
            if looks_rolling {
                return Err("This device uses a 15-minute rolling seed and cannot be exported as a static OpenHaystack / macless-haystack key. Export as OpenTagViewer / FindMy.py (.json) instead.".into());
            }

            // If seed_path pointed at haystack.key, look for sibling kindle.keys with the private key.
            let keys_text = if raw.to_ascii_lowercase().contains("private key:") {
                raw
            } else if let Some(parent) = src_path.parent() {
                let sibling = parent.join("kindle.keys");
                if sibling.is_file() {
                    fs::read_to_string(&sibling)
                        .map_err(|e| format!("Failed to read sibling {}: {e}", sibling.display()))?
                } else {
                    return Err("Rolling seed devices export to OpenTagViewer / FindMy.py. Static OpenHaystack / macless-haystack export requires kindle.keys.".into());
                }
            } else {
                return Err("Static export requires a kindle.keys file containing the private key.".into());
            };

            let mut priv_b64 = None;
            let mut adv_b64 = None;
            let mut hashed_b64 = None;
            for line in keys_text.lines() {
                let t = line.trim();
                let lower = t.to_ascii_lowercase();
                if lower.starts_with("private key:") {
                    priv_b64 = t.split_once(':').map(|(_, v)| v.trim().to_string());
                } else if lower.starts_with("advertisement key:") {
                    adv_b64 = t.split_once(':').map(|(_, v)| v.trim().to_string());
                } else if lower.starts_with("hashed adv key:") {
                    hashed_b64 = t.split_once(':').map(|(_, v)| v.trim().to_string());
                }
            }
            let priv_b64 = priv_b64.ok_or_else(|| "Missing 'Private key:' line in kindle.keys.".to_string())?;
            let adv_b64 = adv_b64.unwrap_or_default();
            let hashed_b64 = hashed_b64.unwrap_or_default();

            if format == "openhaystack" {
                let content = format!(
                    "Private key: {priv_b64}\nAdvertisement key: {adv_b64}\nHashed adv key: {hashed_b64}\n"
                );
                write_private_file(&out, content.as_bytes())?;
                Ok(format!("Exported OpenHaystack .keys file to {}", out.display()))
            } else {
                let arr = serde_json::json!([
                    {
                        "id": device.id,
                        "name": device.name,
                        "privateKey": priv_b64,
                        "hashedAdvKey": hashed_b64,
                        "colorComponents": [0.23, 0.51, 0.96, 1.0],
                        "icon": device.emoji,
                        "isDeployed": true
                    }
                ]);
                let body = serde_json::to_string_pretty(&arr).map_err(|e| e.to_string())?;
                write_private_file(&out, format!("{body}\n").as_bytes())?;
                Ok(format!("Exported macless-haystack / go-haystack JSON to {}", out.display()))
            }
        }
        other => Err(format!("Unsupported export format '{other}'.")),
    }
}
