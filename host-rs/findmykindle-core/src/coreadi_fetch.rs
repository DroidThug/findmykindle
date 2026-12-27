//! Single-range (3.5 MB) fetcher and local importer for Apple's `CoreADI.x86_64` library.
//!
//! Ported from OpenTagViewer PR #292 / PR #297 (`python/exporter/macadi.py`):
//! fetches only bytes `184_678_769..188_150_364` (3,471,595 bytes) of Apple's official
//! `iTunes12.8.3.dmg` in a single HTTP `Range:` request, verifies both pinned SHA-256 hashes,
//! decompresses the gzipped `odc` cpio payload, and extracts the x86_64 Mach-O slice.

use flate2::read::GzDecoder;
use sha2::{Digest, Sha256};
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use thiserror::Error;

pub const DMG_URL: &str = "https://secure-appldnld.apple.com/itunes12/041-56365-20210413-79A5AC6D-6B0A-46EC-B399-5A381183E3BE/iTunes12.8.3.dmg";
pub const PAYLOAD_OFFSET: u64 = 184_678_769;
pub const PAYLOAD_LENGTH: usize = 3_471_595;
pub const PAYLOAD_SHA256: &str = "8a6c068c95036326eb2d2885fa60912ed0f7229d0939ae92934a70a3bb6cf025";
pub const LIBRARY_SHA256: &str = "2eafc3c79c7f41a8afbfbeaaf23ee5dab5ad5bda55ec8e54dbc0ddf1d20ce630";
pub const FRAMEWORK_PATH: &str = "System/Library/PrivateFrameworks/CoreADI.framework/Versions/A/CoreADI";
const CPU_TYPE_X86_64: u32 = 0x0100_0007;

#[derive(Debug, Error)]
pub enum CoreAdiFetchError {
    #[error("network error: {0}")]
    Network(String),
    #[error("Apple answered HTTP {0} to the range request; expected 206")]
    UnexpectedStatus(u16),
    #[error("expected {expected} bytes of installer payload, got {got}")]
    BadLength { expected: usize, got: usize },
    #[error("SHA-256 mismatch for {label}: got {got}")]
    HashMismatch { label: &'static str, got: String },
    #[error("archive error: {0}")]
    Archive(String),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

fn sha256_hex(data: &[u8]) -> String {
    hex::encode(Sha256::digest(data))
}

fn write_atomic_0600(target: &Path, bytes: &[u8]) -> Result<(), CoreAdiFetchError> {
    use std::fs::OpenOptions;
    use std::io::Write;
    let parent = target.parent().unwrap_or_else(|| Path::new("."));
    let parent = if parent.as_os_str().is_empty() {
        Path::new(".")
    } else {
        parent
    };
    std::fs::create_dir_all(parent)?;

    let file_name = target
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("coreadi");
    let mut rnd = [0u8; 8];
    rand_core::RngCore::fill_bytes(&mut rand_core::OsRng, &mut rnd);
    let tmp = parent.join(format!(".{file_name}.{}.partial", hex::encode(rnd)));

    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp)?;

    let write_res = (|| -> Result<(), CoreAdiFetchError> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            f.set_permissions(std::fs::Permissions::from_mode(0o600))?;
        }
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&tmp, target)?;
        Ok(())
    })();
    if write_res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    write_res
}

/// Extract the x86_64 slice from a Mach-O universal ("fat") binary.
pub fn extract_x86_64_slice(fat: &[u8]) -> Result<Vec<u8>, CoreAdiFetchError> {
    if fat.len() < 8 || &fat[..4] != b"\xca\xfe\xba\xbe" {
        return Err(CoreAdiFetchError::Archive("not a Mach-O universal binary".into()));
    }
    let count = u32::from_be_bytes([fat[4], fat[5], fat[6], fat[7]]) as usize;
    for i in 0..count {
        let base = 8 + 20 * i;
        if base + 20 > fat.len() {
            break;
        }
        let cpu = u32::from_be_bytes([fat[base], fat[base + 1], fat[base + 2], fat[base + 3]]);
        let off = u32::from_be_bytes([fat[base + 8], fat[base + 9], fat[base + 10], fat[base + 11]]) as usize;
        let sz = u32::from_be_bytes([fat[base + 12], fat[base + 13], fat[base + 14], fat[base + 15]]) as usize;
        if cpu == CPU_TYPE_X86_64 && off.checked_add(sz).is_some_and(|end| end <= fat.len()) {
            return Ok(fat[off..off + sz].to_vec());
        }
    }
    Err(CoreAdiFetchError::Archive("universal binary has no x86_64 slice".into()))
}

/// Extract a single file from an `odc` cpio archive (`070707` magic).
pub fn file_from_odc_cpio(cpio: &[u8], wanted: &str) -> Result<Vec<u8>, CoreAdiFetchError> {
    let mut pos = 0usize;
    while let Some(hdr_end) = pos.checked_add(76) {
        if hdr_end > cpio.len() {
            break;
        }
        if &cpio[pos..pos + 6] != b"070707" {
            return Err(CoreAdiFetchError::Archive(format!(
                "not an odc cpio archive at offset {pos}"
            )));
        }
        let name_size_s = std::str::from_utf8(&cpio[pos + 59..pos + 65])
            .map_err(|_| CoreAdiFetchError::Archive("invalid cpio name_size".into()))?;
        let file_size_s = std::str::from_utf8(&cpio[pos + 65..hdr_end])
            .map_err(|_| CoreAdiFetchError::Archive("invalid cpio file_size".into()))?;
        let name_size = usize::from_str_radix(name_size_s, 8)
            .map_err(|_| CoreAdiFetchError::Archive("bad octal cpio name_size".into()))?;
        let file_size = usize::from_str_radix(file_size_s, 8)
            .map_err(|_| CoreAdiFetchError::Archive("bad octal cpio file_size".into()))?;
        let data_start = hdr_end
            .checked_add(name_size)
            .ok_or_else(|| CoreAdiFetchError::Archive("cpio entry offset overflow".into()))?;
        let next_pos = data_start
            .checked_add(file_size)
            .ok_or_else(|| CoreAdiFetchError::Archive("cpio entry size overflow".into()))?;
        if data_start > cpio.len() || name_size == 0 || next_pos > cpio.len() {
            return Err(CoreAdiFetchError::Archive("truncated cpio entry".into()));
        }
        let raw_name = std::str::from_utf8(&cpio[hdr_end..data_start - 1])
            .map_err(|_| CoreAdiFetchError::Archive("non-UTF8 cpio name".into()))?;
        let name = raw_name.strip_prefix("./").unwrap_or(raw_name);
        if name == "TRAILER!!!" {
            break;
        }
        if name == wanted && file_size > 0 {
            return Ok(cpio[data_start..next_pos].to_vec());
        }
        pos = next_pos;
    }
    Err(CoreAdiFetchError::Archive(format!("{wanted} not found in installer payload")))
}

/// Verify and extract `CoreADI.x86_64` from the 3.5 MB compressed installer payload.
pub fn extract_coreadi_from_payload(payload: &[u8]) -> Result<Vec<u8>, CoreAdiFetchError> {
    let got_payload = sha256_hex(payload);
    if got_payload != PAYLOAD_SHA256 {
        return Err(CoreAdiFetchError::HashMismatch {
            label: "installer payload",
            got: got_payload,
        });
    }
    let mut dec = GzDecoder::new(payload);
    let mut cpio = Vec::new();
    dec.read_to_end(&mut cpio)?;
    let universal = file_from_odc_cpio(&cpio, FRAMEWORK_PATH)?;
    let lib = extract_x86_64_slice(&universal)?;
    let got_lib = sha256_hex(&lib);
    if got_lib != LIBRARY_SHA256 {
        return Err(CoreAdiFetchError::HashMismatch {
            label: "CoreADI.x86_64",
            got: got_lib,
        });
    }
    Ok(lib)
}

/// Verify a thin `CoreADI.x86_64` or universal `CoreADI` binary and return the verified x86_64 bytes.
pub fn verify_coreadi_binary(bytes: &[u8]) -> Result<Vec<u8>, CoreAdiFetchError> {
    let candidate = if bytes.len() >= 4 && &bytes[..4] == b"\xca\xfe\xba\xbe" {
        extract_x86_64_slice(bytes)?
    } else {
        bytes.to_vec()
    };
    let got = sha256_hex(&candidate);
    if got != LIBRARY_SHA256 {
        return Err(CoreAdiFetchError::HashMismatch {
            label: "CoreADI.x86_64",
            got,
        });
    }
    Ok(candidate)
}

/// Import `CoreADI.x86_64` locally from either a full `iTunes12.8.3.dmg` (seeking directly to the
/// 3.5 MB byte range), a universal `CoreADI`, or a thin `CoreADI.x86_64`.
pub fn import_coreadi_from_file(src: &Path, target: &Path) -> Result<usize, CoreAdiFetchError> {
    let meta = std::fs::metadata(src)?;
    let lib = if meta.len() >= PAYLOAD_OFFSET + PAYLOAD_LENGTH as u64 {
        let mut f = std::fs::File::open(src)?;
        f.seek(SeekFrom::Start(PAYLOAD_OFFSET))?;
        let mut payload = vec![0u8; PAYLOAD_LENGTH];
        f.read_exact(&mut payload)?;
        extract_coreadi_from_payload(&payload)?
    } else {
        let bytes = std::fs::read(src)?;
        verify_coreadi_binary(&bytes)?
    };
    write_atomic_0600(target, &lib)?;
    Ok(lib.len())
}

/// Download only the 3.5 MB `CoreADI` payload via a single HTTP `Range:` request from Apple,
/// verify both pinned SHA-256 hashes, and atomically write `CoreADI.x86_64` to `target`.
pub async fn ensure_coreadi(target: &Path, url: &str) -> Result<bool, CoreAdiFetchError> {
    if target.is_file() {
        if let Ok(existing) = std::fs::read(target) {
            if sha256_hex(&existing) == LIBRARY_SHA256 {
                return Ok(false);
            }
        }
    }

    let range_header = format!("bytes={}-{}", PAYLOAD_OFFSET, PAYLOAD_OFFSET + PAYLOAD_LENGTH as u64 - 1);
    let client = reqwest::Client::builder()
        .https_only(true)
        .timeout(std::time::Duration::from_secs(60))
        .build()
        .map_err(|e| CoreAdiFetchError::Network(e.to_string()))?;

    let mut resp = client
        .get(url)
        .header("Range", range_header)
        .send()
        .await
        .map_err(|e| CoreAdiFetchError::Network(e.to_string()))?;

    let status = resp.status().as_u16();
    if status != 206 {
        return Err(CoreAdiFetchError::UnexpectedStatus(status));
    }

    let max_bytes = PAYLOAD_LENGTH.saturating_add(1);
    let mut payload = Vec::with_capacity(PAYLOAD_LENGTH);
    while let Some(chunk) = resp
        .chunk()
        .await
        .map_err(|e| CoreAdiFetchError::Network(e.to_string()))?
    {
        let remaining = max_bytes.saturating_sub(payload.len());
        if chunk.len() > remaining {
            payload.extend_from_slice(&chunk[..remaining]);
            return Err(CoreAdiFetchError::BadLength {
                expected: PAYLOAD_LENGTH,
                got: max_bytes,
            });
        }
        payload.extend_from_slice(&chunk);
        if payload.len() >= max_bytes {
            return Err(CoreAdiFetchError::BadLength {
                expected: PAYLOAD_LENGTH,
                got: payload.len(),
            });
        }
    }
    if payload.len() != PAYLOAD_LENGTH {
        return Err(CoreAdiFetchError::BadLength {
            expected: PAYLOAD_LENGTH,
            got: payload.len(),
        });
    }

    let lib = extract_coreadi_from_payload(&payload)?;
    write_atomic_0600(target, &lib)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_odc_entry(name: &str, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let name_nul = name.len() + 1;
        // 070707 + dev(6) ino(6) mode(6) uid(6) gid(6) nlink(6) rdev(6) mtime(11) namesize(6) filesize(11)
        let hdr = format!(
            "07070700000000000010064400000000000000000100000000000000000{:06o}{:011o}",
            name_nul,
            data.len()
        );
        assert_eq!(hdr.len(), 76);
        out.extend_from_slice(hdr.as_bytes());
        out.extend_from_slice(name.as_bytes());
        out.push(0);
        out.extend_from_slice(data);
        out
    }

    #[test]
    fn test_odc_cpio_and_fat_slice_and_hash_rejection() {
        let mut cpio = Vec::new();
        cpio.extend_from_slice(&make_odc_entry(FRAMEWORK_PATH, b"hello-adi"));
        cpio.extend_from_slice(&make_odc_entry("TRAILER!!!", &[]));
        let found = file_from_odc_cpio(&cpio, FRAMEWORK_PATH).unwrap();
        assert_eq!(found, b"hello-adi");

        // Build a minimal fat Mach-O with one x86_64 slice.
        let slice_data = b"x86_64-payload";
        let mut fat = Vec::new();
        fat.extend_from_slice(b"\xca\xfe\xba\xbe");
        fat.extend_from_slice(&1u32.to_be_bytes());
        fat.extend_from_slice(&CPU_TYPE_X86_64.to_be_bytes());
        fat.extend_from_slice(&3u32.to_be_bytes());
        fat.extend_from_slice(&28u32.to_be_bytes());
        fat.extend_from_slice(&(slice_data.len() as u32).to_be_bytes());
        fat.extend_from_slice(&0u32.to_be_bytes());
        fat.extend_from_slice(slice_data);
        assert_eq!(extract_x86_64_slice(&fat).unwrap(), slice_data);

        // Wrong hashes must be rejected.
        assert!(extract_coreadi_from_payload(b"wrong").is_err());
        assert!(verify_coreadi_binary(b"wrong").is_err());
    }
}
