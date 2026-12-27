use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use serde::Deserialize;
use std::fs;
use std::io::Write;
use std::path::Path;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SeedError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("Base64 decode error: {0}")]
    Base64(#[from] base64::DecodeError),
    #[error("Invalid key length: expected {expected} bytes, got {got}")]
    Length { expected: usize, got: usize },
}

#[derive(Debug, Deserialize)]
struct TrackerJson {
    master_key: String,
    skn: String,
    paired_at: String,
}

#[derive(Debug, Clone)]
pub struct SeedRecord {
    pub paired_at_unix: i64,
    pub master_key_hex: String,
    pub skn_hex: String,
}

/// Parse an RFC3339 / ISO-8601 UTC timestamp like `2026-12-25T12:18:39+00:00` into Unix seconds.
fn parse_unix_ts(s: &str) -> Option<i64> {
    let trimmed = s.strip_suffix('Z').or_else(|| s.strip_suffix("+00:00"))?;
    let (date, time) = trimmed.split_once('T')?;
    let mut d = date.split('-');
    let y: i64 = d.next()?.parse().ok()?;
    let m: i64 = d.next()?.parse().ok()?;
    let day: i64 = d.next()?.parse().ok()?;
    let mut t = time.split(':');
    let hh: i64 = t.next()?.parse().ok()?;
    let mm: i64 = t.next()?.parse().ok()?;
    let ss: i64 = t.next()?.split('.').next()?.parse().ok()?;

    // Howard Hinnant days-from-civil algorithm
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = y_adj.div_euclid(400);
    let yoe = y_adj - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hh * 3600 + mm * 60 + ss)
}

fn decode_bytes(s: &str, expected: usize) -> Result<Vec<u8>, SeedError> {
    let trimmed = s.trim();
    if trimmed.len() == expected * 2 {
        if let Ok(b) = hex::decode(trimmed) {
            if b.len() == expected {
                return Ok(b);
            }
        }
    }
    let b = B64.decode(trimmed)?;
    if b.len() != expected {
        return Err(SeedError::Length { expected, got: b.len() });
    }
    Ok(b)
}

/// Load `tracker.private.json` produced by `FindMy.py` / `esp32-findmy-integration`.
pub fn load_tracker_json(path: &Path) -> Result<SeedRecord, SeedError> {
    let raw = fs::read_to_string(path)?;
    let parsed: TrackerJson = serde_json::from_str(&raw)?;
    let mk = decode_bytes(&parsed.master_key, 28)?;
    let skn = decode_bytes(&parsed.skn, 32)?;
    let paired_at_unix = parse_unix_ts(parsed.paired_at.trim()).unwrap_or(0);
    Ok(SeedRecord {
        paired_at_unix,
        master_key_hex: hex::encode(mk),
        skn_hex: hex::encode(skn),
    })
}

/// Write `findmy_seed.txt` (`<paired_at_unix> <master_key_hex> <skn_hex>`) with 0600 perms on Unix.
pub fn write_seed_file(seed: &SeedRecord, out_path: &Path) -> Result<(), SeedError> {
    if let Some(parent) = out_path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let mut f = fs::File::create(out_path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(out_path, fs::Permissions::from_mode(0o600))?;
    }
    writeln!(f, "{} {} {}", seed.paired_at_unix, seed.master_key_hex, seed.skn_hex)?;
    Ok(())
}
