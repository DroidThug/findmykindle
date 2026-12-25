//! Native Rust building blocks for safe, CREATE-only Apple CloudKit `BeaconStore` registration.
//!
//! Ported from `VibeCoderLab/esp32-findmy-integration/host/{fresh_protection,zone_signing}.py`
//! on top of `os-findmy-e`'s `apple-core` crate.

use apple_core::cloudkit::der::{self, TAG_SEQUENCE};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BeaconStoreError {
    #[error("DER error: {0}")]
    Der(String),
    #[error("Zone key error: {0}")]
    ZoneKey(String),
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
}
