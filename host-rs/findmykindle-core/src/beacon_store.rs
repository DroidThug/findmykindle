//! Native Rust building blocks for safe, CREATE-only Apple CloudKit `BeaconStore` registration.
//!
//! Ported from `VibeCoderLab/esp32-findmy-integration/host/{fresh_protection,zone_signing}.py`
//! on top of `os-findmy-e`'s `apple-core` crate.

use aes_kw::KekAes128;
use apple_core::cloudkit::der::{self, TAG_SEQUENCE};
use p256::ecdh::EphemeralSecret;
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::PublicKey as P256PublicKey;
use rand_core::OsRng;
use sha2::{Digest, Sha256};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BeaconStoreError {
    #[error("DER error: {0}")]
    Der(String),
    #[error("Zone key error: {0}")]
    ZoneKey(String),
    #[error("Key wrap error: {0}")]
    KeyWrap(String),
}

/// RFC 6637 parameter block matching Apple PCS (`apple_core::cloudkit::pcs`).
fn rfc6637_param() -> Vec<u8> {
    let mut out = vec![8, 0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x03, 0x01, 0x07];
    out.extend_from_slice(&[0x12, 0x03, 0x01, 0x08, 0x07]);
    out.extend_from_slice(b"Anonymous Sender    ");
    out.extend_from_slice(b"fingerprint");
    out.extend_from_slice(&[0u8; 9]);
    out
}

/// Wrap a 16-byte PCS master key for a P-256 recipient using RFC 6637 ECDH + AES-128-KW.
///
/// Mirrors `fresh_protection.py:wrap_key` (including the >= 40-octet PKCS#7 length-hiding frame).
pub fn wrap_key(recipient: &P256PublicKey, master: &[u8; 16]) -> Result<Vec<u8>, BeaconStoreError> {
    let eph = EphemeralSecret::random(&mut OsRng);
    let eph_pub = eph.public_key();
    let shared = eph.diffie_hellman(recipient);

    let mut hasher = Sha256::new();
    hasher.update(1u32.to_be_bytes());
    hasher.update(shared.raw_secret_bytes());
    hasher.update(rfc6637_param());
    let digest = hasher.finalize();
    let mut kek_bytes = [0u8; 16];
    kek_bytes.copy_from_slice(&digest[..16]);

    let checksum: u16 = master.iter().map(|&b| b as u16).sum();
    let mut framed = Vec::with_capacity(40);
    framed.push(0x01);
    framed.extend_from_slice(master);
    framed.extend_from_slice(&checksum.to_be_bytes());

    let padded_len = (((framed.len() / 8) + 1) * 8).max(40);
    let pad = (padded_len - framed.len()) as u8;
    framed.resize(padded_len, pad);

    let kek = KekAes128::from(kek_bytes);
    let mut wrapped = vec![0u8; framed.len() + 8];
    kek.wrap(&framed, &mut wrapped)
        .map_err(|e| BeaconStoreError::KeyWrap(e.to_string()))?;

    let enc = eph_pub.to_encoded_point(false);
    let x = enc.x().ok_or_else(|| BeaconStoreError::KeyWrap("missing ephemeral x".into()))?;
    let mut out = Vec::with_capacity(2 + 32 + 1 + wrapped.len());
    out.extend_from_slice(&[0x01, 0x00]);
    out.extend_from_slice(x.as_ref());
    out.push(wrapped.len() as u8);
    out.extend_from_slice(&wrapped);
    Ok(out)
}

/// Encode a single DER TLV element.
pub fn tlv(tag: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(1 + 5 + body.len());
    out.push(tag);
    out.extend_from_slice(&der::encode_length(body.len()));
    out.extend_from_slice(body);
    out
}

/// Encode a DER SEQUENCE containing `parts`.
pub fn sequence(parts: &[&[u8]]) -> Vec<u8> {
    let total: usize = parts.iter().map(|p| p.len()).sum();
    let mut body = Vec::with_capacity(total);
    for p in parts {
        body.extend_from_slice(p);
    }
    tlv(0x30, &body)
}

/// Encode a non-negative integer as DER INTEGER (minimal big-endian with leading 0x00 if MSB set).
pub fn integer(value: u64) -> Vec<u8> {
    let be = value.to_be_bytes();
    let first_nz = be.iter().position(|&b| b != 0).unwrap_or(be.len() - 1);
    let mut body = Vec::with_capacity(9);
    if (be[first_nz] & 0x80) != 0 {
        body.push(0);
    }
    body.extend_from_slice(&be[first_nz..]);
    tlv(0x02, &body)
}

/// Encode a byte slice as DER OCTET STRING.
pub fn octets(value: &[u8]) -> Vec<u8> {
    tlv(0x04, value)
}

/// Select the unique zone identity matching the published P-256 x-coordinate reference list.
///
/// Mirrors `zone_signing.py`: refuses to guess if zero or multiple private keys match.
pub fn select_zone_identity_x(
    key_list_der: &[u8],
    available_x_coords: &[[u8; 32]],
) -> Result<[u8; 32], BeaconStoreError> {
    if key_list_der.is_empty() {
        return Err(BeaconStoreError::ZoneKey(
            "zone publishes no identity key reference; refusing to guess".into(),
        ));
    }
    let roots = der::parse_all(key_list_der).map_err(|e| BeaconStoreError::Der(e.to_string()))?;
    if roots.len() != 1 || !roots[0].is_universal(TAG_SEQUENCE) {
        return Err(BeaconStoreError::ZoneKey("unknown zone key reference format".into()));
    }

    let mut matches: Vec<[u8; 32]> = Vec::new();
    for entry in roots[0].children().map_err(|e| BeaconStoreError::Der(e.to_string()))? {
        let parts = entry.children().map_err(|e| BeaconStoreError::Der(e.to_string()))?;
        if parts.len() != 2 {
            return Err(BeaconStoreError::ZoneKey("unsupported zone key reference".into()));
        }
        let key_type = parts[0].as_int();
        let raw_x = parts[1].as_bytes();
        if key_type != 3.into() || raw_x.len() != 32 {
            return Err(BeaconStoreError::ZoneKey("unsupported zone key type or length".into()));
        }
        let mut x = [0u8; 32];
        x.copy_from_slice(raw_x);
        if available_x_coords.contains(&x) && !matches.contains(&x) {
            matches.push(x);
        }
    }

    match matches.as_slice() {
        [only] => Ok(*only),
        _ => Err(BeaconStoreError::ZoneKey(
            "no unique private key matches the published zone identity".into(),
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_select_zone_identity_unique_match() {
        let k1 = [0x11u8; 32];
        let k2 = [0x22u8; 32];
        let e1 = sequence(&[&integer(3), &octets(&k1)]);
        let e2 = sequence(&[&integer(3), &octets(&k2)]);
        let list = sequence(&[&e1, &e2]);

        let picked = select_zone_identity_x(&list, &[k2]).unwrap();
        assert_eq!(picked, k2);
        assert!(select_zone_identity_x(&list, &[k1, k2]).is_err());
        assert!(select_zone_identity_x(&list, &[[0x33u8; 32]]).is_err());
    }

    #[test]
    fn test_wrap_key_roundtrips_with_apple_core_pcs() {
        use apple_core::cloudkit::pcs::{unwrap_share_key, PcsKey};
        use p256::SecretKey;

        let secret = SecretKey::random(&mut OsRng);
        let pub_key = secret.public_key();
        let master = [0x42u8; 16];
        let wrapped = wrap_key(&pub_key, &master).unwrap();

        let priv_bytes = secret.to_bytes().to_vec();
        let pcs_key = PcsKey::from_scalar(
            apple_core::cloudkit::pcs::PcsCurve::P256,
            &priv_bytes,
        )
        .unwrap();

        let recovered = unwrap_share_key(&pcs_key, &wrapped).unwrap();
        assert_eq!(recovered.as_slice(), &master);
    }
}
