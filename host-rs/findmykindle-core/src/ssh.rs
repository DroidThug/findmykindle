use ssh2::Session;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum SshError {
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    #[error("SSH error: {0}")]
    Ssh(#[from] ssh2::Error),
    #[error("Remote command failed with exit code {0}: {1}")]
    RemoteExit(i32, String),
}

pub struct KindleClient {
    sess: Session,
}

impl KindleClient {
    /// Connect to a jailbroken Kindle SSH server (supports passwordless Dropbear).
    pub fn connect(addr: &str, user: &str, password: &str) -> Result<Self, SshError> {
        let sock_addr: std::net::SocketAddr = addr.parse().map_err(|e| {
            std::io::Error::new(std::io::ErrorKind::InvalidInput, format!("{addr}: {e}"))
        })?;
        let tcp = TcpStream::connect_timeout(&sock_addr, Duration::from_secs(8))?;
        tcp.set_read_timeout(Some(Duration::from_secs(20)))?;
        tcp.set_write_timeout(Some(Duration::from_secs(20)))?;

        let mut sess = Session::new()?;
        sess.set_tcp_stream(tcp);
        sess.handshake()?;

        // Try agent/pubkey first only if non-empty password isn't forced; fall back to password auth.
        if sess.userauth_password(user, password).is_err() {
            let _ = sess.userauth_agent(user);
        }
        if !sess.authenticated() {
            return Err(SshError::RemoteExit(255, "SSH authentication failed".into()));
        }

        Ok(Self { sess })
    }

    pub fn exec(&self, command: &str) -> Result<String, SshError> {
        let mut ch = self.sess.channel_session()?;
        ch.exec(command)?;
        let mut out = String::new();
        ch.read_to_string(&mut out)?;
        let mut err = String::new();
        ch.stderr().read_to_string(&mut err)?;
        ch.wait_close()?;
        let code = ch.exit_status()?;
        if code != 0 {
            return Err(SshError::RemoteExit(code, format!("{out}{err}")));
        }
        Ok(out)
    }

    pub fn upload_file(&self, local: &Path, remote: &str, mode: i32) -> Result<(), SshError> {
        let data = fs::read(local)?;
        let mut remote_file = self
            .sess
            .scp_send(Path::new(remote), mode, data.len() as u64, None)?;
        remote_file.write_all(&data)?;
        remote_file.send_eof()?;
        remote_file.wait_eof()?;
        remote_file.close()?;
        remote_file.wait_close()?;
        Ok(())
    }

    pub fn upload_dir(&self, local_dir: &Path, remote_dir: &str) -> Result<(), SshError> {
        self.exec(&format!("mkdir -p '{remote_dir}'"))?;
        for entry in fs::read_dir(local_dir)? {
            let entry = entry?;
            let path = entry.path();
            let name = entry.file_name();
            let name_str = name.to_string_lossy();
            let remote_path = format!("{remote_dir}/{name_str}");
            if path.is_dir() {
                self.upload_dir(&path, &remote_path)?;
            } else {
                let mut f = File::open(&path)?;
                let mut buf = Vec::new();
                f.read_to_end(&mut buf)?;
                let mode = if name_str.ends_with(".sh") { 0o755 } else { 0o644 };
                let mut rf = self
                    .sess
                    .scp_send(Path::new(&remote_path), mode, buf.len() as u64, None)?;
                rf.write_all(&buf)?;
                rf.send_eof()?;
                rf.wait_eof()?;
                rf.close()?;
                rf.wait_close()?;
            }
        }
        Ok(())
    }

    pub fn check_kindle(&self) -> Result<String, SshError> {
        self.exec(
            "ls -la /dev/stpbt && \
             echo -n 'battery: ' && (cat /sys/class/power_supply/bd71827_bat/capacity 2>/dev/null || echo unknown) && \
             (status findmykindle 2>&1 || true)",
        )
    }
}
