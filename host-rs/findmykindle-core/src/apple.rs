//! Optional integration with `os-findmy-e`'s native Rust `apple-core` crate.
//!
//! Enable with:
//! `cargo build --features apple-core`

pub use apple_core::{
    anisette, cloudkit, gsa, http, keychain, login, reports, session, Error as AppleError,
    Result as AppleResult,
};

/// Re-export the patched default client-info string expected by Apple's GSA edge.
pub fn expected_os_token() -> &'static str {
    "Mac OS X"
}
