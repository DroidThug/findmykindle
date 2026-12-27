//! Live CoreADI-backed Anisette loader using `apple-core`'s built-in `CoreAdiAnisette`
//! (`adi-core` Unicorn emulator over Apple's `iTunes 12.8.3` `CoreADI.framework` x86_64 slice).

use crate::apple::anisette::{CoreAdiAnisette, MachineFile};
use crate::apple::http::Http;
use crate::apple::login::LoginEndpoints;
use crate::apple::session::{LoginConfig, OpenFinderSession};
use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use thiserror::Error;

/// Platform-standard application data directory for `findmykindle`.
pub fn default_app_data_dir() -> PathBuf {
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

/// Summary of whether one-time Apple `CoreADI` and virtual machine setup are already present.
#[derive(Debug, Clone, Serialize)]
pub struct LocalAppleSetupStatus {
    pub data_dir: String,
    pub coreadi_path: String,
    pub coreadi_present: bool,
    pub machine_path: String,
    pub machine_present: bool,
}

/// Inspect the standard app data directory for `CoreADI.x86_64` and `machine.json`.
pub fn check_local_setup(data_dir: &Path) -> LocalAppleSetupStatus {
    let coreadi = data_dir.join("CoreADI.x86_64");
    let machine = data_dir.join("machine.json");
    LocalAppleSetupStatus {
        data_dir: data_dir.display().to_string(),
        coreadi_present: coreadi.is_file(),
        coreadi_path: coreadi.display().to_string(),
        machine_present: machine.is_file(),
        machine_path: machine.display().to_string(),
    }
}

fn random_uuid_v4_upper() -> String {
    use rand_core::{OsRng, RngCore};
    let mut b = [0u8; 16];
    OsRng.fill_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02X}{:02X}{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7],
        b[8], b[9], b[10], b[11], b[12], b[13], b[14], b[15]
    )
}

/// Generate a 12-character recognizable virtual Mac serial (`FINDKINDLE` + 2 random alphanumeric).
fn generate_serial() -> String {
    use rand_core::{OsRng, RngCore};
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ0123456789";
    let mut b = [0u8; 2];
    OsRng.fill_bytes(&mut b);
    format!(
        "FINDKINDLE{}{}",
        ALPHABET[(b[0] as usize) % ALPHABET.len()] as char,
        ALPHABET[(b[1] as usize) % ALPHABET.len()] as char,
    )
}

fn random_hex_16_upper() -> String {
    use rand_core::{OsRng, RngCore};
    let mut b = [0u8; 16];
    OsRng.fill_bytes(&mut b);
    hex::encode_upper(b)
}

/// Generate a fresh unprovisioned virtual machine `MachineFile` with random UUIDs
/// and the patched `Mac OS X;13.1;22C65` client info.
pub fn generate_fresh_machine() -> MachineFile {
    use rand_core::{OsRng, RngCore};
    let mut host_uuid = [0u8; 16];
    OsRng.fill_bytes(&mut host_uuid);
    MachineFile {
        host_uuid,
        identity: crate::apple::anisette::MachineIdentity {
            device_id: random_uuid_v4_upper(),
            local_user_uuid: random_hex_16_upper(),
            client_info: crate::apple_anisette::DEFAULT_MAC_CLIENT_INFO.to_string(),
            serial: Some(generate_serial()),
            routing: None,
            provisioned_at: None,
        },
        store_export: Vec::new(),
    }
}

#[derive(Debug, Error)]
pub enum CoreAdiLoaderError {
    #[error("failed to read {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("apple-core error: {0}")]
    Apple(String),
}

/// Load a live `CoreAdiAnisette` instance and its matching `LoginConfig` from:
/// - `coreadi_path`: extracted x86_64 `CoreADI` binary (e.g. from `iTunes12.8.3.dmg`)
/// - `machine_json_path`: `.machine.json` credential produced by provisioning
pub fn load_coreadi_anisette(
    coreadi_path: &Path,
    machine_json_path: &Path,
    timezone: Option<&str>,
    locale: Option<&str>,
) -> Result<(Arc<CoreAdiAnisette>, LoginConfig), CoreAdiLoaderError> {
    let image = std::fs::read(coreadi_path).map_err(|source| CoreAdiLoaderError::Io {
        path: coreadi_path.display().to_string(),
        source,
    })?;
    let machine_text =
        std::fs::read_to_string(machine_json_path).map_err(|source| CoreAdiLoaderError::Io {
            path: machine_json_path.display().to_string(),
            source,
        })?;
    let machine =
        MachineFile::parse(&machine_text).map_err(|e| CoreAdiLoaderError::Apple(e.to_string()))?;
    let login_cfg = machine
        .login_config()
        .map_err(|e| CoreAdiLoaderError::Apple(e.to_string()))?;
    let http = Http::new(std::time::Duration::from_secs(30))
        .map_err(|e| CoreAdiLoaderError::Apple(e.to_string()))?;
    let mut anisette = CoreAdiAnisette::new(&image, &machine, http)
        .map_err(|e| CoreAdiLoaderError::Apple(e.to_string()))?;
    if let (Some(tz), Some(loc)) = (timezone, locale) {
        anisette = anisette.with_host_locale(tz, loc);
    }
    Ok((Arc::new(anisette), login_cfg))
}

/// Convenience helper: create an `OpenFinderSession` wired directly to the live `CoreAdiAnisette`.
pub fn open_session_with_coreadi(
    coreadi_path: &Path,
    machine_json_path: &Path,
    saved_state: Option<&str>,
    timezone: Option<&str>,
    locale: Option<&str>,
) -> Result<(Arc<OpenFinderSession>, Arc<CoreAdiAnisette>), CoreAdiLoaderError> {
    let (anisette, login_cfg) =
        load_coreadi_anisette(coreadi_path, machine_json_path, timezone, locale)?;
    let endpoints = LoginEndpoints::default();
    let http = Http::new(std::time::Duration::from_secs(30))
        .map_err(|e| CoreAdiLoaderError::Apple(e.to_string()))?;
    let session = match saved_state {
        Some(state) => OpenFinderSession::restore(state, login_cfg, anisette.clone(), endpoints, http),
        None => OpenFinderSession::new(login_cfg, anisette.clone(), endpoints, http),
    }
    .map_err(|e| CoreAdiLoaderError::Apple(e.to_string()))?;
    Ok((Arc::new(session), anisette))
}

/// Generate a fresh virtual machine, provision it with Apple Grand Slam using `CoreADI`,
/// and write the resulting `.machine.json` to `machine_out_path` (creating parent dirs).
/// Refuses to overwrite an existing file at `machine_out_path`.
pub async fn provision_and_save_machine(
    coreadi_path: &Path,
    machine_out_path: &Path,
) -> Result<i64, CoreAdiLoaderError> {
    provision_and_save_machine_opt(coreadi_path, machine_out_path, false).await
}

/// Generate a fresh virtual machine, provision it with Apple Grand Slam using `CoreADI`,
/// and atomically write the resulting `.machine.json` to `machine_out_path` (creating parent dirs).
/// Returns an error if `machine_out_path` already exists and `overwrite` is `false`.
pub async fn provision_and_save_machine_opt(
    coreadi_path: &Path,
    machine_out_path: &Path,
    overwrite: bool,
) -> Result<i64, CoreAdiLoaderError> {
    use crate::apple::anisette::{provision_new_machine, DS_ID};
    use std::fs::OpenOptions;
    use std::io::Write;

    if machine_out_path.exists() && !overwrite {
        return Err(CoreAdiLoaderError::Apple(format!(
            "Already set up at {} — ready to sign in.",
            machine_out_path.display()
        )));
    }

    let image = std::fs::read(coreadi_path).map_err(|source| CoreAdiLoaderError::Io {
        path: coreadi_path.display().to_string(),
        source,
    })?;
    let mut machine = generate_fresh_machine();
    let http = Http::new(std::time::Duration::from_secs(30))
        .map_err(|e| CoreAdiLoaderError::Apple(e.to_string()))?;
    let anisette = Arc::new(
        CoreAdiAnisette::new(&image, &machine, http)
            .map_err(|e| CoreAdiLoaderError::Apple(e.to_string()))?,
    );

    let routing = provision_new_machine(&anisette, DS_ID)
        .await
        .map_err(|e| CoreAdiLoaderError::Apple(e.to_string()))?;
    let store_export = anisette
        .export_store()
        .map_err(|e| CoreAdiLoaderError::Apple(e.to_string()))?;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    machine.identity.routing = Some(routing);
    machine.identity.provisioned_at = Some(now);
    machine.store_export = store_export;

    let parent = machine_out_path.parent().unwrap_or_else(|| Path::new("."));
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    std::fs::create_dir_all(parent).map_err(|source| CoreAdiLoaderError::Io {
        path: parent.display().to_string(),
        source,
    })?;

    let file_name = machine_out_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("machine.json");
    let mut rnd = [0u8; 8];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut rnd);
    let tmp = parent.join(format!(".{file_name}.{}.tmp", hex::encode(rnd)));

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp).map_err(|source| CoreAdiLoaderError::Io {
        path: tmp.display().to_string(),
        source,
    })?;

    let write_res = (|| -> Result<(), CoreAdiLoaderError> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(std::fs::Permissions::from_mode(0o600))
                .map_err(|source| CoreAdiLoaderError::Io {
                    path: tmp.display().to_string(),
                    source,
                })?;
        }
        f.write_all(machine.to_json().as_bytes())
            .map_err(|source| CoreAdiLoaderError::Io {
                path: tmp.display().to_string(),
                source,
            })?;
        f.sync_all().map_err(|source| CoreAdiLoaderError::Io {
            path: tmp.display().to_string(),
            source,
        })?;
        drop(f);
        std::fs::rename(&tmp, machine_out_path).map_err(|source| CoreAdiLoaderError::Io {
            path: machine_out_path.display().to_string(),
            source,
        })?;
        Ok(())
    })();
    if write_res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    write_res?;
    Ok(routing)
}
