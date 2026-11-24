use crate::wire;
use angonan_core::ports::{AdbPort, BoxedDuplex, ShellOutput};
use angonan_core::{AppError, AppResult, DeviceId};
use async_trait::async_trait;
use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::time::timeout;

const SHELL_TIMEOUT: Duration = Duration::from_secs(30);
const PUSH_TIMEOUT: Duration = Duration::from_secs(120);
const SYNC_CHUNK: usize = 64 * 1024;

/// Device services on one adb server.
pub struct AdbClient {
    port: AtomicU16,
    shell_v2: Mutex<HashMap<DeviceId, bool>>,
}

impl AdbClient {
    pub fn new(port: u16) -> Self {
        Self { port: AtomicU16::new(port), shell_v2: Mutex::default() }
    }

    pub fn port(&self) -> u16 {
        self.port.load(Ordering::Relaxed)
    }

    pub fn set_port(&self, port: u16) {
        self.port.store(port, Ordering::Relaxed);
        self.shell_v2.lock().expect("poisoned").clear();
    }

    pub fn forget(&self, id: &DeviceId) {
        self.shell_v2.lock().expect("poisoned").remove(id);
    }

    /// Android 6 has no `shell,v2`, so exit codes need another route there.
    async fn has_shell_v2(&self, id: &DeviceId) -> AppResult<bool> {
        if let Some(v) = self.shell_v2.lock().expect("poisoned").get(id) {
            return Ok(*v);
        }
        let mut sock = wire::connect(self.port()).await?;
        wire::request(&mut sock, &format!("host-serial:{id}:features"), Some(id)).await?;
        let v2 = wire::read_block(&mut sock).await?.split(',').any(|f| f == "shell_v2");
        self.shell_v2.lock().expect("poisoned").insert(id.clone(), v2);
        Ok(v2)
    }

    async fn shell_inner(&self, id: &DeviceId, command: &str) -> AppResult<ShellOutput> {
        if self.has_shell_v2(id).await? {
            let mut sock =
                wire::open_device(self.port(), id, &format!("shell,v2,raw:{command}")).await?;
            let mut output = Vec::new();
            loop {
                let mut head = [0u8; 5];
                sock.read_exact(&mut head).await.map_err(AppError::adb)?;
                let len = u32::from_le_bytes([head[1], head[2], head[3], head[4]]) as usize;
                let mut body = vec![0; len];
                sock.read_exact(&mut body).await.map_err(AppError::adb)?;
                match head[0] {
                    1 | 2 => output.extend(body),
                    3 => {
                        let exit_code = body.first().copied().unwrap_or(0) as i32;
                        return Ok(ShellOutput { output, exit_code });
                    }
                    _ => {}
                }
            }
        }
        let service = format!("shell:({command}); echo ANGONAN_RC=$?");
        let mut sock = wire::open_device(self.port(), id, &service).await?;
        let mut raw = Vec::new();
        sock.read_to_end(&mut raw).await.map_err(AppError::adb)?;
        Ok(split_exit_code(raw))
    }

    async fn push_inner(&self, id: &DeviceId, data: &[u8], remote: &str, mode: u32) -> AppResult<()> {
        let mut sock = wire::open_device(self.port(), id, "sync:").await?;
        let send = format!("{remote},{}", 0o100000 | mode);
        let mut msg = b"SEND".to_vec();
        msg.extend((send.len() as u32).to_le_bytes());
        msg.extend(send.as_bytes());
        sock.write_all(&msg).await.map_err(AppError::adb)?;
        for chunk in data.chunks(SYNC_CHUNK) {
            let mut head = b"DATA".to_vec();
            head.extend((chunk.len() as u32).to_le_bytes());
            sock.write_all(&head).await.map_err(AppError::adb)?;
            sock.write_all(chunk).await.map_err(AppError::adb)?;
        }
        let mtime = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() as u32);
        let mut done = b"DONE".to_vec();
        done.extend(mtime.to_le_bytes());
        sock.write_all(&done).await.map_err(AppError::adb)?;
        let mut head = [0u8; 8];
        sock.read_exact(&mut head).await.map_err(AppError::adb)?;
        if &head[..4] == b"OKAY" {
            return Ok(());
        }
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]).min(4096) as usize;
        let mut reason = vec![0; len];
        let _ = sock.read_exact(&mut reason).await;
        Err(AppError::internal(format!("push {remote}: {}", String::from_utf8_lossy(&reason))))
    }
}

fn split_exit_code(raw: Vec<u8>) -> ShellOutput {
    const MARK: &[u8] = b"ANGONAN_RC=";
    let Some(at) = raw.windows(MARK.len()).rposition(|w| w == MARK) else {
        return ShellOutput { output: raw, exit_code: -1 };
    };
    let code = String::from_utf8_lossy(&raw[at + MARK.len()..]).trim().parse().unwrap_or(-1);
    ShellOutput { output: raw[..at].to_vec(), exit_code: code }
}

async fn limited<T>(
    limit: Duration,
    what: &str,
    f: impl Future<Output = AppResult<T>>,
) -> AppResult<T> {
    timeout(limit, f).await.unwrap_or_else(|_| Err(AppError::internal(format!("{what}: timeout"))))
}

#[async_trait]
impl AdbPort for AdbClient {
    async fn shell(&self, id: &DeviceId, command: &str) -> AppResult<ShellOutput> {
        limited(SHELL_TIMEOUT, "shell", self.shell_inner(id, command)).await
    }

    async fn exec_out(&self, id: &DeviceId, command: &str) -> AppResult<Vec<u8>> {
        limited(SHELL_TIMEOUT, "exec", async {
            let mut sock = wire::open_device(self.port(), id, &format!("exec:{command}")).await?;
            let mut out = Vec::new();
            sock.read_to_end(&mut out).await.map_err(AppError::adb)?;
            Ok(out)
        })
        .await
    }

    async fn push(&self, id: &DeviceId, data: &[u8], remote: &str, mode: u32) -> AppResult<()> {
        limited(PUSH_TIMEOUT, "push", self.push_inner(id, data, remote, mode)).await
    }

    async fn open(&self, id: &DeviceId, service: &str) -> AppResult<BoxedDuplex> {
        let sock = wire::open_device(self.port(), id, service).await?;
        Ok(Box::new(sock))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_the_legacy_exit_code() {
        let o = split_exit_code(b"hello\r\nANGONAN_RC=7\r\n".to_vec());
        assert_eq!((o.output.as_slice(), o.exit_code), (b"hello\r\n".as_slice(), 7));
        assert_eq!(split_exit_code(b"cut".to_vec()).exit_code, -1);
    }
}
