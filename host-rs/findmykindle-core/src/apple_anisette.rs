//! Anisette header adapters and `LoginConfig` builder for `apple-core`.
//!
//! Constructs `apple_core::session::LoginConfig` using Apple's required
//! `Mac OS X;13.1;22C65` client-info token (via `apple_core::gsa::DEFAULT_CLIENT_INFO`).
//! Note: `apple-core`'s `src/login/device.rs` still hardcodes `"macOS"` in
//! `DeviceIdentity::mac_13_1()` (line 38) and `releases()` (line 98, line 102);
//! `LoginConfig::device()` will fail until that upstream table accepts `"Mac OS X"`.

use std::collections::BTreeMap;

use apple_core::gsa::DEFAULT_CLIENT_INFO;
use apple_core::login::{login_anisette_headers, AnisetteSource, BoxFuture};
use apple_core::session::LoginConfig;
use apple_core::{Error as AppleError, Result as AppleResult};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Default client-info string expected by Apple GSA (`Mac OS X;13.1;22C65`).
pub const DEFAULT_MAC_CLIENT_INFO: &str = DEFAULT_CLIENT_INFO;

/// Required OS token in `X-MMe-Client-Info` since Apple GSA changed validation.
pub const REQUIRED_CLIENT_OS_TOKEN: &str = "Mac OS X;13.1;22C65";

#[derive(Debug, Error, PartialEq, Eq)]
pub enum AnisetteConfigError {
    #[error("host_uuid_hex must be exactly 32 ASCII hex characters (16 bytes)")]
    InvalidHostUuid,
    #[error("device_id must be a valid canonical UUID (8-4-4-4-12 hex)")]
    InvalidDeviceId,
    #[error("local_user_uuid must be non-empty")]
    InvalidLocalUserUuid,
    #[error("client_info must contain the required OS token '{REQUIRED_CLIENT_OS_TOKEN}'")]
    InvalidClientInfo,
}

/// Configuration needed to construct an `apple_core::session::LoginConfig`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacAnisetteConfig {
    pub local_user_uuid: String,
    pub device_id: String,
    #[serde(default)]
    pub serial: Option<String>,
    /// 32-character hex encoding of the 16-byte host UUID.
    pub host_uuid_hex: String,
    /// Optional override; defaults to [`DEFAULT_MAC_CLIENT_INFO`].
    #[serde(default = "default_client_info")]
    pub client_info: String,
}

fn default_client_info() -> String {
    DEFAULT_MAC_CLIENT_INFO.to_string()
}

impl MacAnisetteConfig {
    pub fn new(
        local_user_uuid: impl Into<String>,
        device_id: impl Into<String>,
        host_uuid_hex: impl Into<String>,
    ) -> Self {
        Self {
            local_user_uuid: local_user_uuid.into(),
            device_id: device_id.into(),
            serial: None,
            host_uuid_hex: host_uuid_hex.into(),
            client_info: default_client_info(),
        }
    }

    pub fn with_serial(mut self, serial: impl Into<String>) -> Self {
        self.serial = Some(serial.into());
        self
    }
}

/// Validates a canonical `8-4-4-4-12` ASCII hex UUID string.
pub fn is_valid_uuid(value: &str) -> bool {
    let parts: Vec<&str> = value.split('-').collect();
    if parts.len() != 5 {
        return false;
    }
    const LENS: [usize; 5] = [8, 4, 4, 4, 12];
    parts
        .iter()
        .zip(LENS)
        .all(|(part, expected)| part.len() == expected && part.chars().all(|c| c.is_ascii_hexdigit()))
}

/// Parses a 32-character hex string into a 16-byte host UUID.
pub fn parse_host_uuid(hex_str: &str) -> Result<[u8; 16], AnisetteConfigError> {
    let trimmed = hex_str.trim();
    if trimmed.len() != 32 || !trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(AnisetteConfigError::InvalidHostUuid);
    }
    let bytes = hex::decode(trimmed).map_err(|_| AnisetteConfigError::InvalidHostUuid)?;
    bytes
        .try_into()
        .map_err(|_| AnisetteConfigError::InvalidHostUuid)
}

/// Validates `MacAnisetteConfig` and builds an `apple_core::session::LoginConfig`
/// using the `Mac OS X;13.1;22C65` client-info string.
pub fn build_login_config(cfg: &MacAnisetteConfig) -> Result<LoginConfig, AnisetteConfigError> {
    let local_user_uuid = cfg.local_user_uuid.trim();
    if local_user_uuid.is_empty() {
        return Err(AnisetteConfigError::InvalidLocalUserUuid);
    }

    let device_id = cfg.device_id.trim();
    if !is_valid_uuid(device_id) {
        return Err(AnisetteConfigError::InvalidDeviceId);
    }

    let host_uuid = parse_host_uuid(&cfg.host_uuid_hex)?;

    let client_info = if cfg.client_info.trim().is_empty() {
        DEFAULT_MAC_CLIENT_INFO.to_string()
    } else {
        cfg.client_info.trim().to_string()
    };
    if !client_info.contains(REQUIRED_CLIENT_OS_TOKEN) {
        return Err(AnisetteConfigError::InvalidClientInfo);
    }

    let serial = cfg
        .serial
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    Ok(LoginConfig {
        local_user_uuid: local_user_uuid.to_string(),
        device_id: device_id.to_uppercase(),
        serial,
        client_info,
        host_uuid: host_uuid.to_vec(),
    })
}

/// Static header adapter implementing [`AnisetteSource`] for tests or pre-fetched headers.
///
/// Headers are normalized through [`login_anisette_headers`] on each call.
/// Resync requests are not supported because the headers are static.
#[derive(Debug, Clone)]
pub struct StaticAnisette {
    headers: BTreeMap<String, String>,
}

impl StaticAnisette {
    pub fn new(headers: BTreeMap<String, String>) -> Self {
        Self { headers }
    }
}

impl AnisetteSource for StaticAnisette {
    fn headers(&self) -> BoxFuture<'_, AppleResult<BTreeMap<String, String>>> {
        let result = login_anisette_headers(&self.headers);
        Box::pin(async move { result })
    }

    fn resync<'a>(&'a self, _sim: &'a str) -> BoxFuture<'a, AppleResult<()>> {
        Box::pin(async move {
            Err(AppleError::State(
                "StaticAnisette does not support machine resync".into(),
            ))
        })
    }
}

/// Callback-backed adapter implementing [`AnisetteSource`].
///
/// Invokes `provider` on each [`AnisetteSource::headers`] call and normalizes
/// the resulting map with [`login_anisette_headers`].
pub struct CallbackAnisette<F> {
    provider: F,
}

impl<F> CallbackAnisette<F>
where
    F: Fn() -> AppleResult<BTreeMap<String, String>> + Send + Sync,
{
    pub fn new(provider: F) -> Self {
        Self { provider }
    }
}

impl<F> AnisetteSource for CallbackAnisette<F>
where
    F: Fn() -> AppleResult<BTreeMap<String, String>> + Send + Sync,
{
    fn headers(&self) -> BoxFuture<'_, AppleResult<BTreeMap<String, String>>> {
        let result = (self.provider)().and_then(|raw| login_anisette_headers(&raw));
        Box::pin(async move { result })
    }

    fn resync<'a>(&'a self, _sim: &'a str) -> BoxFuture<'a, AppleResult<()>> {
        Box::pin(async move {
            Err(AppleError::State(
                "CallbackAnisette does not support machine resync".into(),
            ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::future::Future;
    use std::pin::Pin;
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

    fn sample_raw_headers() -> BTreeMap<String, String> {
        let mut h = BTreeMap::new();
        h.insert("X-Apple-I-Client-Time".into(), "2026-12-25T17:00:00Z".into());
        h.insert("X-Apple-I-TimeZone".into(), "UTC".into());
        h.insert("X-Apple-Locale".into(), "en_US".into());
        h.insert("X-Apple-I-MD".into(), "b3Rw".into());
        h.insert("X-Apple-I-MD-LU".into(), "bHU=".into());
        h.insert("X-Apple-I-MD-M".into(), "bWlk".into());
        h.insert("X-Apple-I-MD-RINFO".into(), "17106176".into());
        h.insert(
            "X-Mme-Device-Id".into(),
            "11111111-2222-3333-4444-555555555555".into(),
        );
        h.insert("X-Apple-I-SRL-NO".into(), "C02ABCDEF123".into());
        h.insert("X-MMe-Client-Info".into(), DEFAULT_MAC_CLIENT_INFO.into());
        h
    }

    fn poll_ready<F: Future>(fut: F) -> F::Output {
        fn clone(_: *const ()) -> RawWaker {
            noop_raw_waker()
        }
        fn noop(_: *const ()) {}
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, noop, noop, noop);
        fn noop_raw_waker() -> RawWaker {
            RawWaker::new(std::ptr::null(), &VTABLE)
        }
        let waker = unsafe { Waker::from_raw(noop_raw_waker()) };
        let mut cx = Context::from_waker(&waker);
        let mut pinned: Pin<Box<F>> = Box::pin(fut);
        match pinned.as_mut().poll(&mut cx) {
            Poll::Ready(val) => val,
            Poll::Pending => panic!("expected immediately ready future"),
        }
    }

    #[test]
    fn build_login_config_valid() {
        let cfg = MacAnisetteConfig::new(
            "local-user-uuid-123",
            "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee",
            "00112233445566778899aabbccddeeff",
        )
        .with_serial("C02SERIAL001");

        let login = build_login_config(&cfg).expect("valid config");
        assert_eq!(login.local_user_uuid, "local-user-uuid-123");
        assert_eq!(login.device_id, "AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE");
        assert_eq!(login.serial.as_deref(), Some("C02SERIAL001"));
        assert!(login.client_info.contains("Mac OS X;13.1;22C65"));
        assert_eq!(login.host_uuid.len(), 16);
        assert_eq!(login.host_uuid[0], 0x00);
        assert_eq!(login.host_uuid[15], 0xff);
    }

    #[test]
    fn build_login_config_rejects_invalid_fields() {
        let bad_uuid = MacAnisetteConfig::new("lu", "not-a-uuid", "00112233445566778899aabbccddeeff");
        assert_eq!(
            build_login_config(&bad_uuid).unwrap_err(),
            AnisetteConfigError::InvalidDeviceId
        );

        let bad_host = MacAnisetteConfig::new(
            "lu",
            "11111111-2222-3333-4444-555555555555",
            "short",
        );
        assert_eq!(
            build_login_config(&bad_host).unwrap_err(),
            AnisetteConfigError::InvalidHostUuid
        );

        let empty_lu = MacAnisetteConfig::new(
            "   ",
            "11111111-2222-3333-4444-555555555555",
            "00112233445566778899aabbccddeeff",
        );
        assert_eq!(
            build_login_config(&empty_lu).unwrap_err(),
            AnisetteConfigError::InvalidLocalUserUuid
        );

        let mut legacy_os = MacAnisetteConfig::new(
            "lu",
            "11111111-2222-3333-4444-555555555555",
            "00112233445566778899aabbccddeeff",
        );
        legacy_os.client_info =
            "<MacBookPro13,2> <macOS;13.1;22C65> <com.apple.AuthKit/1 (com.apple.akd/1.0)>".into();
        assert_eq!(
            build_login_config(&legacy_os).unwrap_err(),
            AnisetteConfigError::InvalidClientInfo
        );
    }

    #[test]
    fn static_anisette_maps_login_headers() {
        let mut raw = sample_raw_headers();
        raw.insert(
            "X-Mme-Device-Id".into(),
            "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee".into(),
        );
        let src = StaticAnisette::new(raw);
        let mapped = poll_ready(src.headers()).expect("mapped headers");

        assert_eq!(mapped.get("loc").map(String::as_str), Some("en_US"));
        assert_eq!(
            mapped.get("X-Mme-Device-Id").map(String::as_str),
            Some("AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE")
        );
        assert_eq!(
            mapped.get("X-Apple-I-SRL-NO").map(String::as_str),
            Some("C02ABCDEF123")
        );
        assert!(
            !mapped.contains_key("X-MMe-Client-Info"),
            "login_anisette_headers must omit X-MMe-Client-Info"
        );
    }

    #[test]
    fn callback_anisette_maps_login_headers() {
        let src = CallbackAnisette::new(|| Ok(sample_raw_headers()));
        let mapped = poll_ready(src.headers()).expect("mapped headers");

        assert_eq!(mapped.get("X-Apple-I-MD").map(String::as_str), Some("b3Rw"));
        assert_eq!(mapped.get("loc").map(String::as_str), Some("en_US"));
        assert!(!mapped.contains_key("X-MMe-Client-Info"));
    }

    #[test]
    fn static_and_callback_resync_return_error() {
        let s = StaticAnisette::new(sample_raw_headers());
        assert!(poll_ready(s.resync("AAAA")).is_err());

        let c = CallbackAnisette::new(|| Ok(sample_raw_headers()));
        assert!(poll_ready(c.resync("AAAA")).is_err());
    }
}
