use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine;
use p224::elliptic_curve::sec1::ToEncodedPoint;
use p224::SecretKey;
use rand_core::OsRng;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Write;
use std::path::Path;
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
