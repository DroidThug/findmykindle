//! Dependency-free HTTP pairing client for sending `findmy_seed.txt` or `haystack.key`
//! to the Kindle's one-shot, PIN-gated pairing server (`pair_server.sh`).

use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpStream, ToSocketAddrs, UdpSocket};
use std::path::Path;
use std::thread;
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

/// Detect the local LAN IPv4 `/24` prefix without sending any packets.
pub fn local_ipv4_prefix() -> Option<[u8; 3]> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("1.1.1.1:80").ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if !ip.is_loopback() && !ip.is_unspecified() => {
            let octets = ip.octets();
            Some([octets[0], octets[1], octets[2]])
        }
        _ => None,
    }
}

/// Probe `<a.b.c>.1` through `<a.b.c>.254` on `port` concurrently in bounded chunks,
/// returning sorted IPv4 addresses that accepted a TCP connection within 200ms.
pub fn scan_pairing_subnet(port: u16) -> Vec<String> {
    if port == 0 {
        return Vec::new();
    }
    let Some(prefix) = local_ipv4_prefix() else {
        return Vec::new();
    };

    let timeout = Duration::from_millis(200);
    let mut found_hosts: Vec<u8> = Vec::new();
    let hosts: Vec<u8> = (1..=254).collect();

    for chunk in hosts.chunks(32) {
        let handles: Vec<_> = chunk
            .iter()
            .copied()
            .map(|host| {
                thread::spawn(move || {
                    let addr =
                        SocketAddr::from((Ipv4Addr::new(prefix[0], prefix[1], prefix[2], host), port));
                    if TcpStream::connect_timeout(&addr, timeout).is_ok() {
                        Some(host)
                    } else {
                        None
                    }
                })
            })
            .collect();

        for handle in handles {
            if let Ok(Some(host)) = handle.join() {
                found_hosts.push(host);
            }
        }
    }

    found_hosts.sort_unstable();
    found_hosts
        .into_iter()
        .map(|host| format!("{}.{}.{}.{}", prefix[0], prefix[1], prefix[2], host))
        .collect()
}

/// Translate a `PairError` into a clear, plain-English message for end users.
pub fn friendly_pair_error(err: &PairError) -> String {
    match err {
        PairError::InvalidAddr(_) => {
            "Please enter a valid Kindle IP address and port (for example, 192.168.1.42 and 8787)."
                .to_string()
        }
        PairError::InvalidPin => {
            "Invalid pairing PIN. Enter the 6-digit PIN shown on your Kindle.".to_string()
        }
        PairError::PayloadTooLarge { got } => {
            format!("The credential file is too large ({got} bytes; maximum is {MAX_PAYLOAD_BYTES} bytes).")
        }
        PairError::EmptyPayload => {
            "The credential file is empty. Regenerate it and try again.".to_string()
        }
        PairError::Io(io_err) => match io_err.kind() {
            ErrorKind::ConnectionRefused => {
                "Could not reach the Kindle pairing server. Tap Receive Key (Pairing Server) in KUAL and try again."
                    .to_string()
            }
            ErrorKind::TimedOut => {
                "Connection timed out — check that your Kindle and computer are on the same Wi-Fi network."
                    .to_string()
            }
            ErrorKind::ConnectionReset | ErrorKind::UnexpectedEof => {
                "The Kindle closed the connection unexpectedly. Double-check the 6-digit PIN or restart the pairing server and try again."
                    .to_string()
            }
            ErrorKind::NotFound => {
                "Could not find the credential file on this computer.".to_string()
            }
            ErrorKind::PermissionDenied => {
                "Permission denied while reading the credential file or opening the network connection."
                    .to_string()
            }
            _ => format!("Network or file error: {io_err}"),
        },
        PairError::Rejected { status, body } => match *status {
            403 => "Incorrect 6-digit pairing PIN. Check the PIN shown on your Kindle.".to_string(),
            400 => "The Kindle rejected the payload size or request format.".to_string(),
            404 => "The Kindle pairing server did not recognize this pairing endpoint.".to_string(),
            0 => "Received an invalid response from the Kindle pairing server. Double-check the 6-digit PIN, make sure the pairing server is still running, and try again.".to_string(),
            _ if !body.trim().is_empty() => {
                format!("The Kindle rejected the pairing request (HTTP {status}): {}", body.trim())
            }
            _ => format!("The Kindle rejected the pairing request (HTTP {status})."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::TcpListener;

    #[test]
    fn test_pair_upload_valid_and_invalid_pin() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = thread::spawn(move || {
            let (mut conn, _) = listener.accept().unwrap();
            let mut req = Vec::new();
            let mut buf = [0u8; 2048];
            loop {
                let n = conn.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                req.extend_from_slice(&buf[..n]);
                if req.windows(11).any(|w| w == b"paired_at=1") {
                    break;
                }
            }
            let req = String::from_utf8_lossy(&req);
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

    #[test]
    fn test_friendly_pair_error_and_scan_port_zero() {
        let pin_msg = friendly_pair_error(&PairError::InvalidPin);
        assert!(pin_msg.contains("6-digit PIN"));

        let rejected_403 = friendly_pair_error(&PairError::Rejected {
            status: 403,
            body: "forbidden".to_string(),
        });
        assert_eq!(
            rejected_403,
            "Incorrect 6-digit pairing PIN. Check the PIN shown on your Kindle."
        );

        let rejected_400 = friendly_pair_error(&PairError::Rejected {
            status: 400,
            body: "bad".to_string(),
        });
        assert_eq!(
            rejected_400,
            "The Kindle rejected the payload size or request format."
        );

        let refused = friendly_pair_error(&PairError::Io(std::io::Error::new(
            ErrorKind::ConnectionRefused,
            "refused",
        )));
        assert!(refused.contains("KUAL"));

        let timed_out = friendly_pair_error(&PairError::Io(std::io::Error::new(
            ErrorKind::TimedOut,
            "timeout",
        )));
        assert!(timed_out.contains("Wi-Fi"));

        assert!(scan_pairing_subnet(0).is_empty());
    }
}
