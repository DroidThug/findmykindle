//! CREATE-only CloudKit `RecordSaveRequest` preparation and protobuf framing for `BeaconStore`.
//!
//! Combines the building blocks from [`crate::beacon_store`] into a single locally verified
//! registration bundle ([`PreparedRegistration`]) and encodes the corresponding CloudKit
//! `RequestOperation` field-210 (`RecordSaveRequest`) payloads with `save_semantics = CREATE (2)`.
//!
//! Wire field numbers are verified against `apple-proto/proto/cloudkit.proto` and
//! `esp32-findmy-integration/host/cloud.py`:
//! - `RequestOperation.record_save_request = 210`
//! - `RecordSaveRequest.record = 1` (length-delimited `Record`)
//! - `RecordSaveRequest.merge = 2` (varint bool; `0` / `false` for fresh CREATE)
//! - `RecordSaveRequest.save_semantics = 6` (varint int32; `2` = CREATE, `3` = UPDATE)
//! - `RecordSaveRequest.zone_protection_info_tag = 7` (optional string)
//! - `RecordSaveRequest.record_protection_info_tag = 8` (optional string; omitted for CREATE)

use p256::{PublicKey as P256PublicKey, SecretKey as P256SecretKey};

use crate::beacon_store::{
    assert_no_baseline_collision, create_protection, digest_bytes, encode_cloudkit_record,
    encrypt_master_fields, encrypt_naming_fields, identity_to_seed, make_beacon_identity,
    BeaconIdentity, BeaconStoreError, RegistrationJournal,
};
use crate::seed::SeedRecord;

/// `RequestOperation` field number and `Operation.type` for `recordSave`.
pub const OPERATION_RECORD_SAVE: i32 = 210;

/// HTTP path appended to `cloudKitDatabaseGatewayUrl` for `recordSave`.
pub const PATH_RECORD_SAVE: &str = "/api/client/record/save";

/// `RecordSaveRequest.save_semantics` value for CREATE-only writes (`SaveSemantics.CREATE`).
pub const SAVE_SEMANTICS_CREATE: i32 = 2;

/// CloudKit record types written during registration.
const RECORD_TYPE_MASTER: &str = "MasterBeaconRecord";
const RECORD_TYPE_NAMING: &str = "BeaconNamingRecord";

/// Fully prepared, locally encrypted, self-verified registration bundle ready to be framed
/// and sent as CREATE-only CloudKit `RecordSaveRequest` operations.
#[derive(Debug, Clone)]
pub struct PreparedRegistration {
    pub identity: BeaconIdentity,
    pub master_record_bytes: Vec<u8>,
    pub naming_record_bytes: Vec<u8>,
    pub journal: RegistrationJournal,
    pub seed: SeedRecord,
}

/// Generate a fresh [`BeaconIdentity`] and prepare its encrypted `(MasterBeaconRecord,
/// BeaconNamingRecord)` pair, [`RegistrationJournal`], and [`SeedRecord`].
///
/// Each record receives its own fresh PCS `ShareProtection` envelope addressed to
/// `zone_recipients` (and optionally outer-signed with `signing_key`). Fails if either
/// generated record ID collides with `baseline_ids`.
pub fn prepare_registration(
    name: &str,
    emoji: &str,
    paired_at_unix: i64,
    zone_recipients: &[P256PublicKey],
    signing_key: Option<&P256SecretKey>,
    baseline_ids: &[String],
) -> Result<PreparedRegistration, BeaconStoreError> {
    let identity = make_beacon_identity(name, emoji, paired_at_unix);
    prepare_registration_for_identity(identity, zone_recipients, signing_key, baseline_ids)
}

/// Prepare a registration bundle for an already constructed [`BeaconIdentity`].
///
/// Checks `baseline_ids` before performing key generation or encryption so collisions fail fast.
pub fn prepare_registration_for_identity(
    identity: BeaconIdentity,
    zone_recipients: &[P256PublicKey],
    signing_key: Option<&P256SecretKey>,
    baseline_ids: &[String],
) -> Result<PreparedRegistration, BeaconStoreError> {
    assert_no_baseline_collision(&identity, baseline_ids)?;

    let master_protection = create_protection(zone_recipients, signing_key)?;
    let naming_protection = create_protection(zone_recipients, signing_key)?;

    let master_fields = encrypt_master_fields(&identity, &master_protection.master_key)?;
    let naming_fields = encrypt_naming_fields(&identity, &naming_protection.master_key)?;

    let master_record_bytes = encode_cloudkit_record(
        &identity.record_id,
        RECORD_TYPE_MASTER,
        &master_protection.der,
        &master_fields,
    );
    let naming_record_bytes = encode_cloudkit_record(
        &identity.naming_id,
        RECORD_TYPE_NAMING,
        &naming_protection.der,
        &naming_fields,
    );

    let journal = RegistrationJournal::new(
        &identity,
        digest_bytes(&master_record_bytes),
        digest_bytes(&naming_record_bytes),
        baseline_ids.to_vec(),
    )?;
    let seed = identity_to_seed(&identity);

    Ok(PreparedRegistration {
        identity,
        master_record_bytes,
        naming_record_bytes,
        journal,
        seed,
    })
}

/// Encode a single CREATE-only CloudKit `RecordSaveRequest` message body.
///
/// Leaves `record_protection_info_tag` (field 8) unset because the record is being created.
/// Pass the zone's current `protection_info_tag` when sending over HTTP; pass `""` if unavailable
/// during local framing/testing.
pub fn encode_single_record_save_request(
    record_bytes: &[u8],
    zone_protection_info_tag: &str,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(record_bytes.len() + zone_protection_info_tag.len() + 16);
    pb_len_delim(1, record_bytes, &mut out);
    pb_varint_field(2, 0, &mut out); // merge = false (CREATE-only)
    pb_varint_field(6, SAVE_SEMANTICS_CREATE as u64, &mut out);
    if !zone_protection_info_tag.is_empty() {
        pb_len_delim(7, zone_protection_info_tag.as_bytes(), &mut out);
    }
    out
}

/// Encode CREATE-only `RequestOperation` field-210 (`record_save_request`) frames for the
/// `(MasterBeaconRecord, BeaconNamingRecord)` pair in write order (master first, then naming).
///
/// Mirrors `esp32-findmy-integration/host/cloud.py`: each record is saved with
/// `save_semantics = 2` (`CREATE`) and `merge = false`.
pub fn encode_record_save_request(
    master_record_bytes: &[u8],
    naming_record_bytes: &[u8],
) -> Vec<u8> {
    let master_save = encode_single_record_save_request(master_record_bytes, "");
    let naming_save = encode_single_record_save_request(naming_record_bytes, "");

    let mut out = Vec::with_capacity(master_save.len() + naming_save.len() + 16);
    pb_len_delim(OPERATION_RECORD_SAVE as u64, &master_save, &mut out);
    pb_len_delim(OPERATION_RECORD_SAVE as u64, &naming_save, &mut out);
    out
}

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

fn pb_len_delim(field_num: u64, payload: &[u8], out: &mut Vec<u8>) {
    encode_pb_varint((field_num << 3) | 2, out);
    encode_pb_varint(payload.len() as u64, out);
    out.extend_from_slice(payload);
}

fn pb_varint_field(field_num: u64, value: u64, out: &mut Vec<u8>) {
    encode_pb_varint(field_num << 3, out);
    encode_pb_varint(value, out);
}

/// Frame a serialized CloudKit `RequestOperation` as varint length-delimited + gzip,
/// matching `apple-core`'s `CloudKitClient::post_operation` wire encoding.
pub fn encode_delimited_gzip(request_op_bytes: &[u8]) -> Result<Vec<u8>, std::io::Error> {
    use flate2::write::GzEncoder;
    use flate2::Compression;
    use std::io::Write;

    let mut framed = Vec::with_capacity(10 + request_op_bytes.len());
    encode_pb_varint(request_op_bytes.len() as u64, &mut framed);
    framed.extend_from_slice(request_op_bytes);

    let mut enc = GzEncoder::new(Vec::new(), Compression::default());
    enc.write_all(&framed)?;
    enc.finish()
}

/// Build the full CloudKit `recordSave` endpoint URL from the container's `database_gateway_url`.
pub fn build_record_save_url(database_gateway_url: &str) -> String {
    format!("{}{}", database_gateway_url.trim_end_matches('/'), PATH_RECORD_SAVE)
}

/// Build the HTTP header set matching `CloudKitClient::post_operation` for a gzipped
/// `POST /api/client/record/save` request.
pub fn build_record_save_headers(
    user_id: &str,
    cloudkit_token: &str,
    cloudkit_client_info: &str,
    anisette_headers: &std::collections::BTreeMap<String, String>,
) -> Vec<(String, String)> {
    let mut headers = vec![
        ("content-encoding".into(), "gzip".into()),
        (
            "content-type".into(),
            crate::apple::cloudkit::constants::PROTOBUF_CONTENT_TYPE.into(),
        ),
        ("x-cloudkit-userid".into(), user_id.into()),
        ("x-cloudkit-authtoken".into(), cloudkit_token.into()),
        (
            "x-cloudkit-containerid".into(),
            crate::apple::cloudkit::constants::SEARCHPARTY_CONTAINER.into(),
        ),
        (
            "x-cloudkit-bundleid".into(),
            crate::apple::cloudkit::constants::SEARCHPARTY_BUNDLE.into(),
        ),
        ("x-cloudkit-databasescope".into(), "PRIVATE".into()),
        ("x-cloudkit-environment".into(), "PRODUCTION".into()),
        ("x-mme-client-info".into(), cloudkit_client_info.into()),
        ("user-agent".into(), "CloudKit/1970 (19H384)".into()),
        ("accept".into(), "application/x-protobuf".into()),
        ("accept-encoding".into(), "gzip".into()),
        ("cache-control".into(), "no-transform".into()),
    ];
    for (k, v) in anisette_headers {
        headers.push((k.clone(), v.clone()));
    }
    headers
}

/// Verify after `record_sync` readback that:
/// 1. Every pre-existing baseline record ID is still intact, and
/// 2. Both newly created IDs (`MasterBeaconRecord` + `BeaconNamingRecord`) are present.
///
/// Marks `journal.status = "created_verified"` when both checks pass.
pub fn verify_registration_readback(
    journal: &mut RegistrationJournal,
    current_ids: &[String],
) -> Result<(), BeaconStoreError> {
    journal.verify_baseline_intact(current_ids)?;
    for id in &journal.ids {
        if !current_ids.iter().any(|c| c == id) {
            return Err(BeaconStoreError::ZoneKey(format!(
                "newly created record {id} missing from BeaconStore readback"
            )));
        }
    }
    journal.status = "created_verified".into();
    Ok(())
}

/// Send a CREATE-only gzipped `RecordSaveRequest` over HTTPS to CloudKit.
///
/// Marks `journal.creation_attempted` *before* transmitting each record ID so rollback guards
/// always know which IDs may have been created remotely.
pub async fn send_record_save_create_only(
    database_gateway_url: &str,
    user_id: &str,
    cloudkit_token: &str,
    cloudkit_client_info: &str,
    anisette_headers: &std::collections::BTreeMap<String, String>,
    zone_protection_info_tag: &str,
    prepared: &mut PreparedRegistration,
) -> Result<Vec<(String, u16)>, BeaconStoreError> {
    let url = build_record_save_url(database_gateway_url);
    let hdr_pairs = build_record_save_headers(
        user_id,
        cloudkit_token,
        cloudkit_client_info,
        anisette_headers,
    );

    let client = reqwest::Client::builder()
        .https_only(true)
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| BeaconStoreError::Crypto(format!("HTTP client error: {e}")))?;

    let items: [(&str, &[u8]); 2] = [
        (&prepared.identity.record_id, &prepared.master_record_bytes),
        (&prepared.identity.naming_id, &prepared.naming_record_bytes),
    ];

    let mut statuses = Vec::with_capacity(2);
    for (rec_id, rec_bytes) in items {
        let op = encode_single_record_save_request(rec_bytes, zone_protection_info_tag);
        let body = encode_delimited_gzip(&op)
            .map_err(|e| BeaconStoreError::Crypto(format!("gzip framing error: {e}")))?;

        if !prepared.journal.creation_attempted.iter().any(|id| id == rec_id) {
            prepared.journal.creation_attempted.push(rec_id.to_string());
        }

        let mut req = client.post(&url).body(body);
        for (k, v) in &hdr_pairs {
            req = req.header(k.as_str(), v.as_str());
        }
        let resp = req
            .send()
            .await
            .map_err(|e| BeaconStoreError::Crypto(format!("record_save request failed: {e}")))?;
        let status = resp.status().as_u16();
        statuses.push((rec_id.to_string(), status));
        if !(200..300).contains(&status) {
            return Err(BeaconStoreError::Crypto(format!(
                "CloudKit record_save rejected {rec_id}: HTTP {status}"
            )));
        }
    }
    Ok(statuses)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand_core::OsRng;

    #[test]
    fn test_prepare_registration_and_save_request() {
        let zone_secret = P256SecretKey::random(&mut OsRng);
        let zone_pub = zone_secret.public_key();
        let baseline = vec!["EXISTING-1".to_string(), "EXISTING-2".to_string()];

        let mut prepared = prepare_registration(
            "Kindle",
            "📖",
            1_798_201_119,
            &[zone_pub],
            Some(&zone_secret),
            &baseline,
        )
        .unwrap();

        // Distinct, non-empty records and matching journal digests/seed.
        assert!(!prepared.master_record_bytes.is_empty());
        assert!(!prepared.naming_record_bytes.is_empty());
        assert_ne!(prepared.master_record_bytes, prepared.naming_record_bytes);
        assert_ne!(prepared.identity.record_id, prepared.identity.naming_id);
        assert_eq!(
            prepared.journal.digests[0],
            digest_bytes(&prepared.master_record_bytes)
        );
        assert_eq!(
            prepared.journal.digests[1],
            digest_bytes(&prepared.naming_record_bytes)
        );
        assert_eq!(prepared.seed.paired_at_unix, 1_798_201_119);
        assert_eq!(prepared.seed.master_key_hex.len(), 56);
        assert_eq!(prepared.seed.skn_hex.len(), 64);

        // RegistrationJournal guards.
        assert!(!prepared.journal.can_delete("EXISTING-1"));
        assert!(!prepared.journal.can_delete(&prepared.identity.record_id));
        prepared
            .journal
            .creation_attempted
            .push(prepared.identity.record_id.clone());
        assert!(prepared.journal.can_delete(&prepared.identity.record_id));
        assert!(!prepared.journal.can_delete("EXISTING-1"));

        let mut after = baseline.clone();
        after.push(prepared.identity.record_id.clone());
        assert!(prepared.journal.verify_baseline_intact(&after).is_ok());
        assert!(prepared
            .journal
            .verify_baseline_intact(&["EXISTING-1".to_string()])
            .is_err());

        // Reject baseline collision deterministically.
        let colliding_id = make_beacon_identity("Kindle", "📖", 1_798_201_119);
        let colliding_baseline = vec![colliding_id.record_id.clone()];
        assert!(prepare_registration_for_identity(
            colliding_id,
            &[zone_pub],
            Some(&zone_secret),
            &colliding_baseline,
        )
        .is_err());

        // Encode CREATE-only save request and verify outer field 210 + inner save_semantics = 2.
        let encoded = encode_record_save_request(
            &prepared.master_record_bytes,
            &prepared.naming_record_bytes,
        );
        assert!(!encoded.is_empty());

        let mut expected_tag_210 = Vec::new();
        encode_pb_varint((OPERATION_RECORD_SAVE as u64) << 3 | 2, &mut expected_tag_210);
        assert!(encoded.starts_with(&expected_tag_210));

        // Verify gzip + length-delimited wire framing round-trips.
        let gz = encode_delimited_gzip(&encoded).unwrap();
        assert!(gz.starts_with(&[0x1f, 0x8b]));
        let mut dec = flate2::read::GzDecoder::new(gz.as_slice());
        let mut out = Vec::new();
        std::io::Read::read_to_end(&mut dec, &mut out).unwrap();
        let mut prefix = Vec::new();
        encode_pb_varint(encoded.len() as u64, &mut prefix);
        assert_eq!(out[..prefix.len()], prefix[..]);
        assert_eq!(&out[prefix.len()..], encoded.as_slice());

        // Verify URL/header construction and readback verification.
        assert_eq!(
            build_record_save_url("https://p123-ckdatabasews.icloud.com/"),
            "https://p123-ckdatabasews.icloud.com/api/client/record/save"
        );
        let mut ani = std::collections::BTreeMap::new();
        ani.insert("X-Apple-I-MD".into(), "test-md".into());
        let hdrs = build_record_save_headers("user-1", "ck-tok", "client-info", &ani);
        assert!(hdrs.iter().any(|(k, v)| k == "content-encoding" && v == "gzip"));
        assert!(hdrs.iter().any(|(k, v)| k == "x-cloudkit-userid" && v == "user-1"));
        assert!(hdrs.iter().any(|(k, v)| k == "X-Apple-I-MD" && v == "test-md"));

        assert!(verify_registration_readback(&mut prepared.journal, &after).is_err());
        after.push(prepared.identity.naming_id.clone());
        assert!(verify_registration_readback(&mut prepared.journal, &after).is_ok());
        assert_eq!(prepared.journal.status, "created_verified");

        // Verify save_semantics = 2 (tag 0x30, value 0x02) and merge = false (tag 0x10, value 0x00).
        assert!(encoded.windows(2).any(|w| w == [0x10, 0x00]));
        assert!(encoded.windows(2).any(|w| w == [0x30, 0x02]));
    }
}
