use crate::wire;
use angonan_core::ports::{AdbPort, BoxedDuplex, Progress, ShellOutput};
use angonan_core::{AppError, AppResult, DeviceId};
use async_trait::async_trait;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::time::timeout;

const SHELL_TIMEOUT: Duration = Duration::from_secs(30);
const PUSH_TIMEOUT: Duration = Duration::from_secs(120);
/// A transfer is given up when nothing moves for this long.
const STALL: Duration = Duration::from_secs(30);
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
            let mut sock = wire::open_device(self.port(), id, &format!("shell,v2,raw:{command}")).await?;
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
        let mut sock = self.send_start(id, remote, mode).await?;
        for chunk in data.chunks(SYNC_CHUNK) {
            send_chunk(&mut sock, chunk).await?;
        }
        send_done(&mut sock, remote).await
    }

    async fn send_start(&self, id: &DeviceId, remote: &str, mode: u32) -> AppResult<TcpStream> {
        let mut sock = wire::open_device(self.port(), id, "sync:").await?;
        sync_request(&mut sock, b"SEND", &format!("{remote},{}", 0o100000 | mode)).await?;
        Ok(sock)
    }
}

async fn sync_request(sock: &mut TcpStream, name: &[u8; 4], argument: &str) -> AppResult<()> {
    let mut msg = name.to_vec();
    msg.extend((argument.len() as u32).to_le_bytes());
    msg.extend(argument.as_bytes());
    sock.write_all(&msg).await.map_err(AppError::adb)
}

async fn send_chunk(sock: &mut TcpStream, chunk: &[u8]) -> AppResult<()> {
    let mut head = b"DATA".to_vec();
    head.extend((chunk.len() as u32).to_le_bytes());
    sock.write_all(&head).await.map_err(AppError::adb)?;
    sock.write_all(chunk).await.map_err(AppError::adb)
}

async fn send_done(sock: &mut TcpStream, remote: &str) -> AppResult<()> {
    let mtime =
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as u32);
    let mut done = b"DONE".to_vec();
    done.extend(mtime.to_le_bytes());
    sock.write_all(&done).await.map_err(AppError::adb)?;
    let (name, len) = sync_head(sock).await?;
    if &name == b"OKAY" {
        return Ok(());
    }
    Err(sync_failure(sock, remote, len).await)
}

async fn sync_head(sock: &mut TcpStream) -> AppResult<([u8; 4], usize)> {
    let mut head = [0u8; 8];
    sock.read_exact(&mut head).await.map_err(AppError::adb)?;
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    Ok(([head[0], head[1], head[2], head[3]], len))
}

async fn sync_failure(sock: &mut TcpStream, remote: &str, len: usize) -> AppError {
    let mut reason = vec![0; len.min(4096)];
    let _ = sock.read_exact(&mut reason).await;
    AppError::internal(format!("{remote}: {}", String::from_utf8_lossy(&reason)))
}

fn split_exit_code(raw: Vec<u8>) -> ShellOutput {
    const MARK: &[u8] = b"ANGONAN_RC=";
    let Some(at) = raw.windows(MARK.len()).rposition(|w| w == MARK) else {
        return ShellOutput { output: raw, exit_code: -1 };
    };
    let code = String::from_utf8_lossy(&raw[at + MARK.len()..]).trim().parse().unwrap_or(-1);
    ShellOutput { output: raw[..at].to_vec(), exit_code: code }
}

async fn limited<T>(limit: Duration, what: &str, f: impl Future<Output = AppResult<T>>) -> AppResult<T> {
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

    async fn shell_within(&self, id: &DeviceId, command: &str, limit: Duration) -> AppResult<ShellOutput> {
        limited(limit, "shell", self.shell_inner(id, command)).await
    }

    async fn push_file(
        &self,
        id: &DeviceId,
        local: &Path,
        remote: &str,
        progress: Progress,
    ) -> AppResult<()> {
        let file_error = |e: std::io::Error| AppError::internal(format!("{}: {e}", local.display()));
        let mut file = tokio::fs::File::open(local).await.map_err(file_error)?;
        let total = file.metadata().await.map_err(file_error)?.len();
        let mut sock = limited(STALL, "push", self.send_start(id, remote, 0o644)).await?;
        let mut buf = vec![0; SYNC_CHUNK];
        let mut done = 0u64;
        loop {
            let n = file.read(&mut buf).await.map_err(file_error)?;
            if n == 0 {
                break;
            }
            limited(STALL, "push", send_chunk(&mut sock, &buf[..n])).await?;
            done += n as u64;
            progress(done, total);
        }
        // The device may still be writing to slow storage.
        limited(PUSH_TIMEOUT, "push", send_done(&mut sock, remote)).await
    }

    async fn pull_file(
        &self,
        id: &DeviceId,
        remote: &str,
        local: &Path,
        progress: Progress,
    ) -> AppResult<()> {
        let file_error = |e: std::io::Error| AppError::internal(format!("{}: {e}", local.display()));
        let mut sock = limited(STALL, "pull", wire::open_device(self.port(), id, "sync:")).await?;
        sync_request(&mut sock, b"STAT", remote).await?;
        // mode, size, mtime
        let mut stat = [0u8; 16];
        limited(STALL, "pull", async { sock.read_exact(&mut stat).await.map_err(AppError::adb) }).await?;
        let word = |at: usize| u32::from_le_bytes([stat[at], stat[at + 1], stat[at + 2], stat[at + 3]]);
        let (mode, total) = (word(4), word(8) as u64);
        if mode == 0 {
            return Err(AppError::internal(format!("{remote}: not found")));
        }
        if mode & 0o170000 == 0o040000 {
            return Err(AppError::validation("remote", "a file, not a folder"));
        }
        sync_request(&mut sock, b"RECV", remote).await?;
        if let Some(dir) = local.parent() {
            tokio::fs::create_dir_all(dir).await.map_err(file_error)?;
        }
        let mut name = local.as_os_str().to_owned();
        name.push(".part");
        let part = std::path::PathBuf::from(name);
        let received = async {
            let mut file = tokio::fs::File::create(&part).await.map_err(file_error)?;
            let mut done = 0u64;
            loop {
                let (name, len) = limited(STALL, "pull", sync_head(&mut sock)).await?;
                match &name {
                    b"DATA" if len <= SYNC_CHUNK => {
                        let mut chunk = vec![0; len];
                        let read =
                            async { sock.read_exact(&mut chunk).await.map_err(AppError::adb).map(drop) };
                        limited(STALL, "pull", read).await?;
                        file.write_all(&chunk).await.map_err(file_error)?;
                        done += len as u64;
                        progress(done, total.max(done));
                    }
                    b"DONE" => break,
                    b"FAIL" => return Err(sync_failure(&mut sock, remote, len).await),
                    _ => return Err(AppError::internal("pull: unexpected answer")),
                }
            }
            file.flush().await.map_err(file_error)
        }
        .await;
        match received {
            Ok(()) => tokio::fs::rename(&part, local).await.map_err(file_error),
            Err(e) => {
                let _ = tokio::fs::remove_file(&part).await;
                Err(e)
            }
        }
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
