//! Native Rust building blocks for safe, CREATE-only Apple CloudKit `BeaconStore` registration.
//!
//! Ported from `VibeCoderLab/esp32-findmy-integration/host/{fresh_protection,zone_signing}.py`
//! on top of `os-findmy-e`'s `apple-core` crate.

use aes_gcm::aead::generic_array::typenum::U12;
use aes_gcm::aead::{AeadInPlace, KeyInit};
use aes_gcm::{AesGcm, Nonce};
use aes_kw::KekAes128;
use apple_core::cloudkit::der::{self, TAG_SEQUENCE};
use apple_core::cloudkit::pcs::{
    self, FieldContext, ObjectSignature, PcsSignature, ShareProtection, SignatureData,
    ENCRYPTION_VERSION, GCM_IV_LENGTH, GCM_TAG_LENGTH,
};
use hmac::{Hmac, Mac};
use p256::ecdh::EphemeralSecret;
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{DerSignature, SigningKey};
use p256::elliptic_curve::sec1::ToEncodedPoint;
use p256::{PublicKey as P256PublicKey, SecretKey as P256SecretKey};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use thiserror::Error;

type Aes128Gcm12 = AesGcm<aes_gcm::aes::Aes128, U12, U12>;
type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Error)]
pub enum BeaconStoreError {
    #[error("DER error: {0}")]
    Der(String),
    #[error("Zone key error: {0}")]
    ZoneKey(String),
    #[error("Key wrap error: {0}")]
    KeyWrap(String),
    #[error("Crypto error: {0}")]
    Crypto(String),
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

/// Encrypt a CloudKit field value using Apple PCS AES-128-GCM (12-byte tag before ciphertext).
pub fn encrypt_field(
    plaintext: &[u8],
    master_key: &[u8; 16],
    context: &FieldContext,
) -> Result<Vec<u8>, BeaconStoreError> {
    let key_id = pcs::compute_key_id(master_key);
    let truncated = &key_id[..4];
    let header = [
        ENCRYPTION_VERSION,
        truncated[0],
        truncated[1],
        2,
        truncated[2],
        truncated[3],
    ];
    let mut iv = [0u8; GCM_IV_LENGTH];
    OsRng.fill_bytes(&mut iv);

    let enc_key = pcs::derive_encryption_key(master_key);
    let cipher = Aes128Gcm12::new_from_slice(&enc_key)
        .map_err(|e| BeaconStoreError::Crypto(e.to_string()))?;

    let mut aad = Vec::with_capacity(header.len() + 64);
    aad.extend_from_slice(&header);
    aad.extend_from_slice(&context.as_bytes());

    let mut buf = plaintext.to_vec();
    let tag = cipher
        .encrypt_in_place_detached(Nonce::from_slice(&iv), &aad, &mut buf)
        .map_err(|e| BeaconStoreError::Crypto(e.to_string()))?;

    let mut out = Vec::with_capacity(header.len() + GCM_IV_LENGTH + GCM_TAG_LENGTH + buf.len());
    out.extend_from_slice(&header);
    out.extend_from_slice(&iv);
    out.extend_from_slice(tag.as_slice());
    out.extend_from_slice(&buf);
    Ok(out)
}

fn signature_der(key_id: &[u8], digest_alg: u64, sig_bytes: &[u8]) -> Vec<u8> {
    sequence(&[&octets(key_id), &integer(digest_alg), &octets(sig_bytes)])
}

fn object_der(roll_count: u64, outer_sign_key_type: u64, pub_type: u64, pub_bytes: &[u8], inner_sig: &[u8]) -> Vec<u8> {
    let pub_ref = sequence(&[&integer(pub_type), &octets(pub_bytes)]);
    let sig_d = signature_der(&[], 1, inner_sig);
    sequence(&[&integer(roll_count), &integer(outer_sign_key_type), &pub_ref, &sig_d])
}

/// Output of `create_protection`: fresh DER envelope + its 16-byte record master key.
pub struct FreshProtection {
    pub der: Vec<u8>,
    pub master_key: [u8; 16],
}

/// Create a fresh, self-verified PCS `ShareProtection` envelope addressed to `zone_recipients`.
///
/// Mirrors `fresh_protection.py:create_protection`: no accessory record or key is reused.
pub fn create_protection(
    zone_recipients: &[P256PublicKey],
    signing_key: Option<&P256SecretKey>,
) -> Result<FreshProtection, BeaconStoreError> {
    if zone_recipients.is_empty() {
        return Err(BeaconStoreError::ZoneKey("no BeaconStore zone recipients provided".into()));
    }

    let mut master = [0u8; 16];
    OsRng.fill_bytes(&mut master);

    let mut entries: Vec<Vec<u8>> = Vec::with_capacity(zone_recipients.len());
    for recipient in zone_recipients {
        let enc = recipient.to_encoded_point(false);
        let x = enc.x().ok_or_else(|| BeaconStoreError::ZoneKey("invalid recipient point".into()))?;
        let wrapped = wrap_key(recipient, &master)?;
        entries.push(sequence(&[
            &sequence(&[&integer(3), &octets(x.as_ref())]),
            &octets(&wrapped),
            &integer(0),
        ]));
    }
    entries.sort();
    let mut entries_concat = Vec::new();
    for e in &entries {
        entries_concat.extend_from_slice(e);
    }
    let keyset = sequence(&[&integer(0), &tlv(0x31, &entries_concat)]);

    // Empty metadata: SEQUENCE { [1] SEQUENCE { INTEGER 0, OCTET STRING "" } }
    let empty_meta = sequence(&[&tlv(0xa1, &sequence(&[&integer(0), &octets(&[])]))]);
    let meta = encrypt_field(&empty_meta, &master, &FieldContext::none())?;

    let inner_scalar = pcs::derive_master_ec_scalar(&master)
        .map_err(|e| BeaconStoreError::Crypto(e.to_string()))?;
    let mut inner_be = inner_scalar.to_bytes_be();
    if inner_be.len() < 32 {
        let mut padded = vec![0u8; 32 - inner_be.len()];
        padded.extend_from_slice(&inner_be);
        inner_be = padded;
    }
    let signer_secret = P256SecretKey::from_slice(&inner_be)
        .map_err(|e| BeaconStoreError::Crypto(e.to_string()))?;
    let signer_pub = signer_secret.public_key().to_encoded_point(false).as_bytes().to_vec();
    let signer_key = SigningKey::from(&signer_secret);

    let outer_type = if signing_key.is_some() { 3u64 } else { 0u64 };
    let truncated_key_id = pcs::compute_key_id(&master)[..4].to_vec();
    let draft = ShareProtection {
        keys: vec![],
        meta: meta.clone(),
        signature_data: SignatureData { version: 5u32.into(), data: vec![] },
        hmac: vec![],
        truncated_key_id: truncated_key_id.clone(),
        signature: None,
        attributes: vec![],
        keyset_der: keyset.clone(),
        signature_data_der: vec![],
    };
    let obj_draft = ObjectSignature {
        roll_count: 0u32.into(),
        outer_sign_key_type: outer_type.into(),
        public_key_type: 1u32.into(),
        public_key: signer_pub.clone(),
        signature: PcsSignature { key_id: vec![], digest: 1u32.into(), signature: vec![] },
        symm_key_count: None,
        signature2: None,
        ec_key_list_der: vec![],
        attributes_der: vec![],
    };
    let msg = pcs::build_signed_data(&draft, &obj_draft)
        .map_err(|e| BeaconStoreError::Crypto(e.to_string()))?;
    let inner_sig: DerSignature = signer_key.sign(&msg);
    let obj_bytes = object_der(0, outer_type, 1, &signer_pub, inner_sig.as_bytes());
    let sig_data_der = sequence(&[&integer(5), &octets(&obj_bytes)]);

    let hmac_key = pcs::derive_hmac_key(&master);
    let mut mac = <HmacSha256 as Mac>::new_from_slice(&hmac_key)
        .map_err(|e| BeaconStoreError::Crypto(e.to_string()))?;
    mac.update(&keyset);
    mac.update(&meta);
    mac.update(&obj_bytes);
    let mac_bytes = mac.finalize().into_bytes();

    let outer = if let Some(sk) = signing_key {
        let outer_signer = SigningKey::from(sk);
        let outer_sig: DerSignature = outer_signer.sign(&msg);
        let outer_enc = sk.public_key().to_encoded_point(false);
        let outer_x = outer_enc.x().ok_or_else(|| BeaconStoreError::ZoneKey("invalid signer key".into()))?;
        tlv(0xa3, &signature_der(outer_x.as_ref(), 1, outer_sig.as_bytes()))
    } else {
        vec![]
    };

    let body = sequence(&[
        &keyset,
        &tlv(0xa0, &octets(&meta)),
        &tlv(0xa1, &sig_data_der),
        &octets(&mac_bytes),
        &tlv(0xa2, &octets(&truncated_key_id)),
        &outer,
    ]);
    let encoded = tlv(0x61, &body);

    // Self-verify before returning so invalid envelopes can never leave the host.
    let parsed = ShareProtection::from_der(&encoded)
        .map_err(|e| BeaconStoreError::Der(e.to_string()))?;
    if !pcs::verify_protection_hmac(&parsed, &master) {
        return Err(BeaconStoreError::Crypto("local HMAC self-verification failed".into()));
    }
    if let Some(reason) = pcs::describe_protection_signature(&parsed, &master) {
        return Err(BeaconStoreError::Crypto(format!("local signature self-verification failed: {reason}")));
    }

    Ok(FreshProtection { der: encoded, master_key: master })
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

/// Select the unique P-256 zone signing key from `parent_private_keys` matching
/// `ec_key_list_der`. Refuses to guess if zero or multiple private keys match.
pub fn select_zone_signing_key(
    ec_key_list_der: &[u8],
    parent_private_keys: &[pcs::PcsKey],
) -> Result<P256SecretKey, BeaconStoreError> {
    let mut pairs: Vec<([u8; 32], P256SecretKey)> = Vec::new();
    for k in parent_private_keys {
        if !matches!(k.curve, pcs::PcsCurve::P256) {
            continue;
        }
        let scalar = pcs::PcsKey::fixed(&k.d, 32);
        let sk = match P256SecretKey::from_slice(&scalar) {
            Ok(s) => s,
            Err(_) => continue,
        };
        let enc = sk.public_key().to_encoded_point(false);
        if let Some(xb) = enc.x() {
            let mut x = [0u8; 32];
            x.copy_from_slice(xb.as_ref());
            pairs.push((x, sk));
        }
    }
    let xs: Vec<[u8; 32]> = pairs.iter().map(|(x, _)| *x).collect();
    let chosen_x = select_zone_identity_x(ec_key_list_der, &xs)?;
    pairs
        .into_iter()
        .find(|(x, _)| *x == chosen_x)
        .map(|(_, sk)| sk)
        .ok_or_else(|| BeaconStoreError::ZoneKey("matched zone signing key disappeared".into()))
}

/// Generated identity for a new `MasterBeaconRecord` + `BeaconNamingRecord` pair.
#[derive(Debug, Clone)]
pub struct BeaconIdentity {
    pub record_id: String,
    pub naming_id: String,
    pub name: String,
    pub emoji: String,
    pub private_scalar: [u8; 28],
    pub public_uncompressed: Vec<u8>,
    pub skn: [u8; 32],
    pub sks: [u8; 32],
    pub paired_at_unix: i64,
    pub stable_identifier: String,
}

fn random_uuid_v4_upper() -> String {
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

/// Generate a fresh `BeaconIdentity` (P-224 keypair + `skn`/`sks` + UUIDs) matching `records.py:make_identity`.
pub fn make_beacon_identity(name: &str, emoji: &str, paired_at_unix: i64) -> BeaconIdentity {
    use p224::elliptic_curve::sec1::ToEncodedPoint as _;
    let secret = p224::SecretKey::random(&mut OsRng);
    let mut private_scalar = [0u8; 28];
    private_scalar.copy_from_slice(&secret.to_bytes());
    let public_uncompressed = secret.public_key().to_encoded_point(false).as_bytes().to_vec();

    let mut skn = [0u8; 32];
    let mut sks = [0u8; 32];
    OsRng.fill_bytes(&mut skn);
    OsRng.fill_bytes(&mut sks);

    let record_id = random_uuid_v4_upper();
    let naming_id = random_uuid_v4_upper();
    let hex_id: String = record_id.chars().filter(|c| *c != '-').collect();
    let stable_identifier = format!("2001~#{}~#{}", &hex_id[..16], &hex_id[20..]);

    BeaconIdentity {
        record_id,
        naming_id,
        name: name.to_string(),
        emoji: emoji.to_string(),
        private_scalar,
        public_uncompressed,
        skn,
        sks,
        paired_at_unix,
        stable_identifier,
    }
}

/// Convert a `BeaconIdentity` into the `SeedRecord` format written to `/var/local/findmy_seed.txt`.
pub fn identity_to_seed(id: &BeaconIdentity) -> crate::seed::SeedRecord {
    crate::seed::SeedRecord {
        paired_at_unix: id.paired_at_unix,
        master_key_hex: hex::encode(id.private_scalar),
        skn_hex: hex::encode(id.skn),
    }
}

/// Encrypted field entry ready to be serialized into a CloudKit `Record`.
#[derive(Debug, Clone)]
pub struct EncryptedRecordField {
    pub name: String,
    pub value_type: i32,
    pub ciphertext: Vec<u8>,
}

/// Safety check ensuring newly generated record IDs never collide with `baseline_ids`.
pub fn assert_no_baseline_collision(
    id: &BeaconIdentity,
    baseline_ids: &[String],
) -> Result<(), BeaconStoreError> {
    if baseline_ids.iter().any(|b| b == &id.record_id || b == &id.naming_id) {
        return Err(BeaconStoreError::ZoneKey(
            "generated record ID collides with existing BeaconStore record".into(),
        ));
    }
    Ok(())
}

/// Apple epoch offset: 2001-01-01T00:00:00Z in Unix seconds.
const APPLE_EPOCH_UNIX: i64 = 978_307_200;

fn encode_pb_varint(mut v: u64, out: &mut Vec<u8>) {
    loop {
        let byte = (v & 0x7f) as u8;
        v >>= 7;
        if v == 0 {
            out.push(byte);
            break;
        }
        out.push(byte | 0x80);
    }
}

fn encode_ck_string(s: &str) -> Vec<u8> {
    // Verified against FindMy.py cloudkit_pb2 EncryptedValue.string_value = field 6 (tag 0x32)
    let mut v = Vec::with_capacity(2 + s.len());
    v.push(0x32);
    encode_pb_varint(s.len() as u64, &mut v);
    v.extend_from_slice(s.as_bytes());
    v
}

fn encode_ck_bytes(b: &[u8]) -> Vec<u8> {
    // Verified against FindMy.py build_plaintext(ENCRYPTED_BYTES_TYPE, b): raw bytes, no wrapper.
    b.to_vec()
}

fn encode_ck_int64(n: i64) -> Vec<u8> {
    // Verified against FindMy.py cloudkit_pb2 EncryptedValue.int64_value = field 3 (tag 0x18)
    let mut v = Vec::with_capacity(11);
    v.push(0x18);
    encode_pb_varint(n as u64, &mut v);
    v
}

fn encode_ck_date(unix_ts: i64) -> Vec<u8> {
    // Verified against FindMy.py cloudkit_pb2 EncryptedValue.date_value = field 5 (tag 0x2a),
    // nested Date.time = field 1 double (tag 0x09).
    let secs = (unix_ts - APPLE_EPOCH_UNIX) as f64;
    let mut v = Vec::with_capacity(11);
    v.push(0x2a);
    v.push(9);
    v.push(0x09);
    v.extend_from_slice(&secs.to_le_bytes());
    v
}

/// Encrypt all `MasterBeaconRecord` fields matching `records.py:make_identity`.
pub fn encrypt_master_fields(
    id: &BeaconIdentity,
    master_key: &[u8; 16],
) -> Result<Vec<EncryptedRecordField>, BeaconStoreError> {
    let mut priv_blob = Vec::with_capacity(id.public_uncompressed.len() + 28);
    priv_blob.extend_from_slice(&id.public_uncompressed);
    priv_blob.extend_from_slice(&id.private_scalar);

    // Verified against FindMy.py cloudkit.constants.ValueType:
    // 2 = DATE_TYPE, 3 = STRING_TYPE, 7 = INT64_TYPE, 20 = ENCRYPTED_BYTES_TYPE
    let specs: [(&str, i32, Vec<u8>); 12] = [
        ("privateKey", 20, encode_ck_bytes(&priv_blob)),
        ("publicKey", 20, encode_ck_bytes(&id.public_uncompressed)),
        ("sharedSecret", 20, encode_ck_bytes(&id.skn)),
        ("sharedSecret2", 20, encode_ck_bytes(&id.sks)),
        ("pairingDate", 2, encode_ck_date(id.paired_at_unix)),
        ("model", 3, encode_ck_string("Kindle")),
        ("systemVersion", 3, encode_ck_string("1.0")),
        ("vendorId", 7, encode_ck_int64(76)),
        ("productId", 7, encode_ck_int64(21760)),
        ("stableIdentifier", 3, encode_ck_string(&id.stable_identifier)),
        ("isZeus", 7, encode_ck_int64(0)),
        ("batteryLevel", 7, encode_ck_int64(100)),
    ];

    let mut out = Vec::with_capacity(specs.len());
    for (fname, value_type, pt) in specs {
        let ctx = FieldContext {
            zone_name: "BeaconStore".into(),
            record_name: id.record_id.clone(),
            field_name: fname.into(),
        };
        let ciphertext = encrypt_field(&pt, master_key, &ctx)?;
        out.push(EncryptedRecordField {
            name: fname.into(),
            value_type,
            ciphertext,
        });
    }
    Ok(out)
}

/// Encrypt the core `BeaconNamingRecord` fields (`name`, `emoji`, `associatedBeacon`, `roleId`).
pub fn encrypt_naming_fields(
    id: &BeaconIdentity,
    master_key: &[u8; 16],
) -> Result<Vec<EncryptedRecordField>, BeaconStoreError> {
    let specs: [(&str, i32, Vec<u8>); 4] = [
        ("name", 3, encode_ck_string(&id.name)),
        ("emoji", 3, encode_ck_string(&id.emoji)),
        ("associatedBeacon", 3, encode_ck_string(&id.record_id)),
        ("roleId", 7, encode_ck_int64(999)),
    ];
    let mut out = Vec::with_capacity(specs.len());
    for (fname, value_type, pt) in specs {
        let ctx = FieldContext {
            zone_name: "BeaconStore".into(),
            record_name: id.naming_id.clone(),
            field_name: fname.into(),
        };
        let ct = encrypt_field(&pt, master_key, &ctx)?;
        out.push(EncryptedRecordField {
            name: fname.into(),
            value_type,
            ciphertext: ct,
        });
    }
    Ok(out)
}

/// Compute a SHA-256 hex digest over serialized record bytes for journal verification.
pub fn digest_bytes(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

/// Encode a length-delimited protobuf field (`field_num << 3 | 2`).
fn pb_len_delim(field_num: u64, payload: &[u8], out: &mut Vec<u8>) {
    encode_pb_varint((field_num << 3) | 2, out);
    encode_pb_varint(payload.len() as u64, out);
    out.extend_from_slice(payload);
}

/// Encode a varint protobuf field (`field_num << 3 | 0`).
fn pb_varint_field(field_num: u64, value: u64, out: &mut Vec<u8>) {
    encode_pb_varint(field_num << 3, out);
    encode_pb_varint(value, out);
}

/// Serialize a complete CloudKit `Record` (`zone = BeaconStore`) to protobuf wire bytes.
///
/// Field numbers match Apple's `cloudkit.proto` `Record`, `RecordIdentifier`, `RecordType`,
/// `RecordField`, `RecordFieldValue`, and `ProtectionInfo`.
pub fn encode_cloudkit_record(
    record_name: &str,
    record_type: &str,
    protection_info_der: &[u8],
    fields: &[EncryptedRecordField],
) -> Vec<u8> {
    encode_cloudkit_record_in_zone(record_name, record_type, protection_info_der, fields, None)
}

/// Serialize a CloudKit `Record` in `BeaconStore`, including `value.type = RECORD_ZONE (6)`,
/// `owner_identifier` (`cloudKitUserId`, `USER = 7`), and `environment = PRODUCTION (1)` when
/// `zone_owner_user_id` is supplied (matching `records.py` / `zone_retrieve`).
pub fn encode_cloudkit_record_in_zone(
    record_name: &str,
    record_type: &str,
    protection_info_der: &[u8],
    fields: &[EncryptedRecordField],
    zone_owner_user_id: Option<&str>,
) -> Vec<u8> {
    // Identifier { value: string (1), type: int (2) = 1 (RECORD) }
    let mut rec_val = Vec::new();
    pb_len_delim(1, record_name.as_bytes(), &mut rec_val);
    pb_varint_field(2, 1, &mut rec_val);

    let mut zone_val = Vec::new();
    pb_len_delim(1, b"BeaconStore", &mut zone_val);
    if zone_owner_user_id.is_some() {
        pb_varint_field(2, 6, &mut zone_val); // Identifier.Type.RECORD_ZONE = 6
    }
    let mut zone_id = Vec::new();
    pb_len_delim(1, &zone_val, &mut zone_id);
    if let Some(owner) = zone_owner_user_id {
        let mut owner_id = Vec::new();
        pb_len_delim(1, owner.as_bytes(), &mut owner_id);
        pb_varint_field(2, 7, &mut owner_id); // Identifier.Type.USER = 7
        pb_len_delim(2, &owner_id, &mut zone_id);
        pb_varint_field(3, 1, &mut zone_id); // ContainerEnvironment.PRODUCTION = 1
    }

    let mut rec_id = Vec::new();
    pb_len_delim(1, &rec_val, &mut rec_id);
    pb_len_delim(2, &zone_id, &mut rec_id);

    let mut rtype = Vec::new();
    pb_len_delim(1, record_type.as_bytes(), &mut rtype);

    let mut pinfo = Vec::new();
    pb_len_delim(1, protection_info_der, &mut pinfo);

    let mut record = Vec::new();
    pb_len_delim(2, &rec_id, &mut record);
    pb_len_delim(3, &rtype, &mut record);
    for f in fields {
        let mut f_ident = Vec::new();
        pb_len_delim(1, f.name.as_bytes(), &mut f_ident);

        let mut f_val = Vec::new();
        pb_varint_field(1, f.value_type as u64, &mut f_val);
        pb_len_delim(2, &f.ciphertext, &mut f_val);
        pb_varint_field(13, 1, &mut f_val); // is_encrypted = true

        let mut field = Vec::new();
        pb_len_delim(1, &f_ident, &mut field);
        pb_len_delim(2, &f_val, &mut field);
        pb_len_delim(7, &field, &mut record);
    }
    pb_len_delim(13, &pinfo, &mut record);
    record
}

/// Safe registration journal mirroring `esp32-findmy-integration/host/cloud.py`.
///
/// Tracks strictly our own newly created `(MasterBeaconRecord, BeaconNamingRecord)` pair
/// alongside `baseline_ids` so pre-existing iCloud items can never be overwritten or deleted.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct RegistrationJournal {
    pub ids: [String; 2],
    pub digests: [String; 2],
    pub baseline_ids: Vec<String>,
    pub creation_attempted: Vec<String>,
    pub status: String,
}

impl RegistrationJournal {
    pub fn new(
        id: &BeaconIdentity,
        master_digest: String,
        naming_digest: String,
        baseline_ids: Vec<String>,
    ) -> Result<Self, BeaconStoreError> {
        assert_no_baseline_collision(id, &baseline_ids)?;
        Ok(Self {
            ids: [id.record_id.clone(), id.naming_id.clone()],
            digests: [master_digest, naming_digest],
            baseline_ids,
            creation_attempted: Vec::new(),
            status: "prepared".into(),
        })
    }

    /// Guard before deleting a record: only our own `creation_attempted` IDs are ever eligible.
    pub fn can_delete(&self, record_id: &str) -> bool {
        !self.baseline_ids.iter().any(|b| b == record_id)
            && self.ids.iter().any(|i| i == record_id)
            && self.creation_attempted.iter().any(|c| c == record_id)
    }

    /// Verify that every pre-existing record ID is still present after a CREATE.
    pub fn verify_baseline_intact(&self, current_ids: &[String]) -> Result<(), BeaconStoreError> {
        for base in &self.baseline_ids {
            if !current_ids.iter().any(|c| c == base) {
                return Err(BeaconStoreError::ZoneKey(format!(
                    "baseline record {base} disappeared during registration"
                )));
            }
        }
        Ok(())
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

    #[test]
    fn test_create_protection_self_verifies_and_decrypts_meta() {
        use apple_core::cloudkit::pcs::{
            decrypt_field, describe_protection_signature, unwrap_protection,
            verify_protection_hmac, FieldContext, PcsCurve, PcsKey, ShareProtection,
        };
        use p256::SecretKey;

        let zone_secret = SecretKey::random(&mut OsRng);
        let zone_pub = zone_secret.public_key();
        let fp = create_protection(&[zone_pub], Some(&zone_secret)).unwrap();

        let parsed = ShareProtection::from_der(&fp.der).unwrap();
        assert!(verify_protection_hmac(&parsed, &fp.master_key));
        assert!(describe_protection_signature(&parsed, &fp.master_key).is_none());

        let pcs_key = PcsKey::from_scalar(PcsCurve::P256, &zone_secret.to_bytes()).unwrap();
        let unwrapped = unwrap_protection(&parsed, &[pcs_key]).unwrap();
        assert_eq!(unwrapped.master_key.as_slice(), &fp.master_key);

        let meta_pt = decrypt_field(&parsed.meta, &unwrapped, &FieldContext::none(), true).unwrap();
        let expected = sequence(&[&tlv(0xa1, &sequence(&[&integer(0), &octets(&[])]))]);
        assert_eq!(meta_pt, expected);
    }

    #[test]
    fn test_identity_naming_fields_and_collision_guard() {
        use apple_core::cloudkit::pcs::{decrypt_field, FieldContext, UnwrappedProtection};

        let id = make_beacon_identity("Kindle", "📖", 1_798_201_119);
        assert_eq!(id.record_id.len(), 36);
        assert_eq!(id.public_uncompressed.len(), 57);
        assert!(assert_no_baseline_collision(&id, &["OTHER-ID".into()]).is_ok());
        assert!(assert_no_baseline_collision(&id, &[id.record_id.clone()]).is_err());

        let seed = identity_to_seed(&id);
        assert_eq!(seed.master_key_hex.len(), 56);
        assert_eq!(seed.skn_hex.len(), 64);

        let master_key = [0x55u8; 16];
        let naming_fields = encrypt_naming_fields(&id, &master_key).unwrap();
        assert_eq!(naming_fields.len(), 4);

        let master_fields = encrypt_master_fields(&id, &master_key).unwrap();
        assert_eq!(master_fields.len(), 12);

        let unwrapped = UnwrappedProtection::bare(master_key.to_vec());
        for f in &naming_fields {
            let ctx = FieldContext {
                zone_name: "BeaconStore".into(),
                record_name: id.naming_id.clone(),
                field_name: f.name.clone(),
            };
            let pt = decrypt_field(&f.ciphertext, &unwrapped, &ctx, true).unwrap();
            assert!(!pt.is_empty());
        }
        for f in &master_fields {
            let ctx = FieldContext {
                zone_name: "BeaconStore".into(),
                record_name: id.record_id.clone(),
                field_name: f.name.clone(),
            };
            let pt = decrypt_field(&f.ciphertext, &unwrapped, &ctx, true).unwrap();
            assert!(!pt.is_empty());
        }
    }

    #[test]
    fn test_registration_journal_guards() {
        let id = make_beacon_identity("Kindle", "📖", 1_798_201_119);
        let base = vec!["EXISTING-1".to_string(), "EXISTING-2".to_string()];
        let mut j = RegistrationJournal::new(
            &id,
            digest_bytes(b"master"),
            digest_bytes(b"naming"),
            base.clone(),
        )
        .unwrap();

        assert!(!j.can_delete("EXISTING-1"));
        assert!(!j.can_delete(&id.record_id));
        j.creation_attempted.push(id.record_id.clone());
        assert!(j.can_delete(&id.record_id));
        assert!(!j.can_delete("EXISTING-1"));

        let mut after = base.clone();
        after.push(id.record_id.clone());
        assert!(j.verify_baseline_intact(&after).is_ok());
        assert!(j.verify_baseline_intact(&["EXISTING-1".into()]).is_err());

        let fields = encrypt_naming_fields(&id, &[0x77u8; 16]).unwrap();
        let pb = encode_cloudkit_record(&id.naming_id, "BeaconNamingRecord", b"pinfo", &fields);
        assert!(pb.windows(b"BeaconStore".len()).any(|w| w == b"BeaconStore"));
        assert!(pb.windows(b"BeaconNamingRecord".len()).any(|w| w == b"BeaconNamingRecord"));
        assert!(pb.windows(id.naming_id.len()).any(|w| w == id.naming_id.as_bytes()));
    }

    #[test]
    fn test_wire_bytes_match_findmy_py() {
        assert_eq!(hex::encode(encode_ck_string("Kindle")), "32064b696e646c65");
        assert_eq!(hex::encode(encode_ck_bytes(&[0xaa, 0xbb, 0xcc])), "aabbcc");
        assert_eq!(hex::encode(encode_ck_int64(76)), "184c");
        assert_eq!(hex::encode(encode_ck_date(1_798_243_200)), "2a0909000000809d6fc841");

        let fields = [EncryptedRecordField {
            name: "model".into(),
            value_type: 3,
            ciphertext: vec![0xde, 0xad],
        }];
        let pb = encode_cloudkit_record("REC1", "MasterBeaconRecord", &[0x61, 0x00], &fields);
        assert_eq!(
            hex::encode(pb),
            "121b0a080a04524543311001120f0a0d0a0b426561636f6e53746f72651a140a124d6173746572426561636f6e5265636f72643a130a070a056d6f64656c120808031202dead68016a040a026100"
        );
    }
}
