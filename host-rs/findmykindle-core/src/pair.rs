//! Dependency-free HTTP pairing client for sending `findmy_seed.txt` or `haystack.key`
//! to the Kindle's one-shot, PIN-gated pairing server (`pair_server.sh`).

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::Duration;
use thiserror::Error;

pub const DEFAULT_PAIR_PORT: u16 = 8787;
const MAX_PAYLOAD_BYTES: usize = 4096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairKind {
    Seed,
    Key,
}

impl PairKind {
    pub fn endpoint(self) -> &'static str {
        match self {
            PairKind::Seed => "/seed",
            PairKind::Key => "/key",
        }
    }
}

#[derive(Debug, Error)]
pub enum PairError {
    #[error("invalid host/port: {0}")]
    InvalidAddr(String),
    #[error("invalid pairing PIN (expected 6 digits)")]
    InvalidPin,
    #[error("payload too large ({got} bytes, max {MAX_PAYLOAD_BYTES})")]
    PayloadTooLarge { got: usize },
    #[error("empty payload")]
    EmptyPayload,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("Kindle rejected pairing ({status}): {body}")]
    Rejected { status: u16, body: String },
}

/// Read a local credential file and POST it to `http://{host}:{port}/{seed|key}` with `X-Pair-PIN`.
pub fn pair_upload_file(
    host: &str,
    port: u16,
    pin: &str,
    kind: PairKind,
    file_path: &Path,
) -> Result<String, PairError> {
    let payload = std::fs::read(file_path)?;
    pair_upload_bytes(host, port, pin, kind, &payload)
}

/// POST raw credential bytes to `http://{host}:{port}/{seed|key}` with `X-Pair-PIN`.
pub fn pair_upload_bytes(
    host: &str,
    port: u16,
    pin: &str,
    kind: PairKind,
    payload: &[u8],
) -> Result<String, PairError> {
    let host = host.trim();
    if host.is_empty() || port == 0 {
        return Err(PairError::InvalidAddr(format!("{host}:{port}")));
    }
    let pin = pin.trim();
    if pin.len() != 6 || !pin.chars().all(|c| c.is_ascii_digit()) {
        return Err(PairError::InvalidPin);
    }
    if payload.is_empty() {
        return Err(PairError::EmptyPayload);
    }
    if payload.len() > MAX_PAYLOAD_BYTES {
        return Err(PairError::PayloadTooLarge { got: payload.len() });
    }

    let addr_str = format!("{host}:{port}");
    let sock_addr = addr_str
        .to_socket_addrs()
        .map_err(|e| PairError::InvalidAddr(format!("{addr_str}: {e}")))?
        .next()
        .ok_or_else(|| PairError::InvalidAddr(format!("{addr_str}: resolved to no address")))?;

    let mut stream = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(8))?;
    stream.set_read_timeout(Some(Duration::from_secs(15)))?;
    stream.set_write_timeout(Some(Duration::from_secs(15)))?;

    let header = format!(
        "POST {} HTTP/1.1\r\nHost: {host}:{port}\r\nX-Pair-PIN: {pin}\r\nContent-Type: application/octet-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        kind.endpoint(),
        payload.len()
    );
    stream.write_all(header.as_bytes())?;
    stream.write_all(payload)?;
    stream.flush()?;

    let mut resp = Vec::new();
    stream.read_to_end(&mut resp)?;
    let resp_text = String::from_utf8_lossy(&resp);
    let status_line = resp_text.lines().next().unwrap_or("");
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(0);
    let body = resp_text
        .split_once("\r\n\r\n")
        .or_else(|| resp_text.split_once("\n\n"))
        .map(|(_, b)| b.trim().to_string())
        .unwrap_or_default();

    if (200..300).contains(&status) {
        Ok(if body.is_empty() {
            format!("Paired {} with {addr_str}.", kind.endpoint())
        } else {
            body
        })
    } else {
        Err(PairError::Rejected { status, body })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn test_pair_upload_valid_and_invalid_pin() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut buf = [0u8; 2048];
            let n = conn.read(&mut buf).unwrap();
            let req = String::from_utf8_lossy(&buf[..n]);
            assert!(req.starts_with("POST /seed HTTP/1.1"));
            assert!(req.contains("X-Pair-PIN: 123456"));
            assert!(req.ends_with("paired_at=1"));
            conn.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nOK")
                .unwrap();
        });

        assert!(matches!(
            pair_upload_bytes("127.0.0.1", port, "abc", PairKind::Seed, b"x"),
            Err(PairError::InvalidPin)
        ));
        let ok = pair_upload_bytes("127.0.0.1", port, "123456", PairKind::Seed, b"paired_at=1")
            .unwrap();
        assert_eq!(ok, "OK");
        server.join().unwrap();
    }
}
