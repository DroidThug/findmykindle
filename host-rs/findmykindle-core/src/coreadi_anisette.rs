//! Live CoreADI-backed Anisette loader using `apple-core`'s built-in `CoreAdiAnisette`
//! (`adi-core` Unicorn emulator over Apple's `iTunes 12.8.3` `CoreADI.framework` x86_64 slice).

use crate::apple::anisette::{CoreAdiAnisette, MachineFile};
use crate::apple::http::Http;
use crate::apple::login::LoginEndpoints;
use crate::apple::session::{LoginConfig, OpenFinderSession};
use std::path::Path;
use std::sync::Arc;
use thiserror::Error;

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
