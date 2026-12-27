use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use p224::elliptic_curve::sec1::ToEncodedPoint;
use p224::SecretKey;
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum KeygenError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone)]
pub struct GeneratedKey {
    pub private_b64: String,
    pub adv_b64: String,
    pub hashed_adv_b64: String,
    pub ble_mac: String,
}

/// Generate a standalone OpenHaystack / OpenTagViewer secp224r1 keypair.
pub fn generate_keypair() -> GeneratedKey {
    let secret = SecretKey::random(&mut OsRng);
    let priv_bytes = secret.to_bytes(); // 28 bytes big-endian
    let encoded = secret.public_key().to_encoded_point(false);
    let x = encoded.x().expect("non-identity P-224 point");
    let adv_bytes: &[u8] = x.as_ref();

    let hashed = Sha256::digest(adv_bytes);
    let mac_msb = adv_bytes[0] | 0xC0;
    let ble_mac = format!(
        "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
        mac_msb, adv_bytes[1], adv_bytes[2], adv_bytes[3], adv_bytes[4], adv_bytes[5]
    );

    GeneratedKey {
        private_b64: B64.encode(priv_bytes),
        adv_b64: B64.encode(adv_bytes),
        hashed_adv_b64: B64.encode(hashed),
        ble_mac,
    }
}

/// Write `kindle.keys` (0600 on Unix) and `haystack.key` into `out_dir`.
pub fn write_key_files(key: &GeneratedKey, out_dir: &Path) -> Result<(), KeygenError> {
    fs::create_dir_all(out_dir)?;

    let keys_path = out_dir.join("kindle.keys");
    let adv_path = out_dir.join("haystack.key");

    let mut f = fs::File::create(&keys_path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&keys_path, fs::Permissions::from_mode(0o600))?;
    }
    writeln!(
        f,
        "Private key: {}\nAdvertisement key: {}\nHashed adv key: {}",
        key.private_b64, key.adv_b64, key.hashed_adv_b64
    )?;

    fs::write(&adv_path, format!("{}\n", key.adv_b64))?;
    Ok(())
}

/// Convert Unix epoch seconds to RFC3339 UTC (`YYYY-MM-DDTHH:MM:SSZ`).
fn unix_to_rfc3339(secs: i64) -> String {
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

/// Generate a local 15-minute rolling P-224 seed without Apple CloudKit registration.
pub fn generate_rolling_seed() -> crate::seed::SeedRecord {
    let mut master_key = [0u8; 28];
    let mut skn = [0u8; 32];
    OsRng.fill_bytes(&mut master_key);
    OsRng.fill_bytes(&mut skn);
    let paired_at_unix = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    crate::seed::SeedRecord {
        paired_at_unix,
        master_key_hex: hex::encode(master_key),
        skn_hex: hex::encode(skn),
    }
}

/// Write `findmy_seed.txt` (for the Kindle) and `accessory.json` (for OpenTagViewer / FindMy.py), both 0600 on Unix.
pub fn write_rolling_files(
    rec: &crate::seed::SeedRecord,
    out_dir: &Path,
    name: Option<&str>,
) -> Result<(), KeygenError> {
    fs::create_dir_all(out_dir)?;

    let seed_path = out_dir.join("findmy_seed.txt");
    let mut sf = fs::File::create(&seed_path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&seed_path, fs::Permissions::from_mode(0o600))?;
    }
    writeln!(
        sf,
        "{} {} {}",
        rec.paired_at_unix, rec.master_key_hex, rec.skn_hex
    )?;

    let paired_iso = unix_to_rfc3339(rec.paired_at_unix);
    let acc_json = serde_json::json!({
        "type": "accessory",
        "master_key": rec.master_key_hex,
        "skn": rec.skn_hex,
        "sks": "00".repeat(32),
        "paired_at": paired_iso,
        "name": name.filter(|s| !s.trim().is_empty()).unwrap_or("Kindle"),
        "model": null,
        "identifier": serde_json::Value::Null,
        "alignment_date": paired_iso,
        "alignment_index": 0,
    });
    let acc_path = out_dir.join("accessory.json");
    let mut af = fs::File::create(&acc_path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&acc_path, fs::Permissions::from_mode(0o600))?;
    }
    writeln!(af, "{}", serde_json::to_string_pretty(&acc_json).unwrap())?;
    Ok(())
}
