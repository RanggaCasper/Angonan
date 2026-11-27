use angonan_core::ports::{AdbPort, BoxedDuplex, MirrorConnection, MirrorOptions, MirrorServerPort};
use angonan_core::{AppError, AppResult, DeviceId, DevicesChanged, EventBus};
use async_trait::async_trait;
use bytes::Bytes;
use rand::Rng;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::sync::watch;
use tokio::time::{Instant, sleep, timeout};

/// Must match the server file exactly; the protocol changes between versions.
pub const SCRCPY_VERSION: &str = "5.0.1";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const POLL: Duration = Duration::from_millis(100);

/// Pushes and starts scrcpy-server on devices.
pub struct ScrcpyServer {
    adb: Arc<dyn AdbPort>,
    jar: Bytes,
    remote: String,
    /// Per device: whether the jar is there. The async lock serialises pushes.
    pushed: Mutex<HashMap<DeviceId, Arc<tokio::sync::Mutex<bool>>>>,
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);
impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl ScrcpyServer {
    pub fn new(adb: Arc<dyn AdbPort>, jar: Bytes) -> Arc<Self> {
        Arc::new(Self {
            adb,
            jar,
            remote: format!("/data/local/tmp/angonan-server-{SCRCPY_VERSION}.jar"),
            pushed: Mutex::default(),
        })
    }

    /// Forgets unplugged devices: their /data/local/tmp may differ next time.
    pub async fn watch_devices(self: Arc<Self>, bus: EventBus) {
        let mut rx = bus.subscribe::<DevicesChanged>();
        loop {
            match rx.recv().await {
                Ok(e) => {
                    let mut pushed = self.pushed.lock().expect("poisoned");
                    for id in &e.removed {
                        pushed.remove(id);
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    self.pushed.lock().expect("poisoned").clear();
                }
                Err(_) => return,
            }
        }
    }

    async fn ensure_pushed(&self, id: &DeviceId) -> AppResult<()> {
        let slot = self.pushed.lock().expect("poisoned").entry(id.clone()).or_default().clone();
        let mut done = slot.lock().await;
        if !*done {
            self.adb.push(id, &self.jar, &self.remote, 0o644).await?;
            *done = true;
        }
        Ok(())
    }

    fn command(&self, scid: u32, options: &MirrorOptions) -> String {
        let mut cmd = format!(
            "CLASSPATH={} app_process / com.genymobile.scrcpy.Server {SCRCPY_VERSION} \
             scid={scid:08x} log_level=info audio=false control=true tunnel_forward=true \
             send_device_meta=false cleanup=false clipboard_autosync=false power_on={}",
            self.remote, options.power_on
        );
        match &options.video {
            Some(v) => cmd.push_str(&format!(
                " video_codec=h264 max_size={} max_fps={} video_bit_rate={}",
                v.max_size, v.max_fps, v.bit_rate
            )),
            None => cmd.push_str(" video=false"),
        }
        cmd
    }

    async fn connect(
        &self,
        id: &DeviceId,
        socket: &str,
        ended: &mut watch::Receiver<Option<String>>,
        first: bool,
    ) -> AppResult<BoxedDuplex> {
        let deadline = Instant::now() + CONNECT_TIMEOUT;
        let failed = |detail: String| AppError::StreamFailed { id: id.clone(), detail };
        loop {
            if let Some(log) = ended.borrow().clone() {
                return Err(failed(format!("server exited: {log}")));
            }
            match self.adb.open(id, &format!("localabstract:{socket}")).await {
                Ok(mut sock) if first => {
                    // Reading the dummy byte proves something accepted the socket.
                    let mut dummy = [0u8; 1];
                    if let Ok(Ok(_)) = timeout(Duration::from_secs(5), sock.read_exact(&mut dummy)).await {
                        return Ok(sock);
                    }
                }
                Ok(sock) => return Ok(sock),
                Err(
                    e @ (AppError::DeviceNotFound { .. }
                    | AppError::DeviceOffline { .. }
                    | AppError::Unauthorized { .. }),
                ) => return Err(e),
                Err(_) => {}
            }
            if Instant::now() >= deadline {
                return Err(failed("server did not open its socket".into()));
            }
            sleep(POLL).await;
        }
    }
}

/// Drains the server log so the shell never blocks; reports why it ended.
fn watch_log(mut shell: BoxedDuplex, id: DeviceId, ended: watch::Sender<Option<String>>) -> AbortOnDrop {
    AbortOnDrop(tokio::spawn(async move {
        let mut tail = String::new();
        let mut buf = [0u8; 1024];
        loop {
            match shell.read(&mut buf).await {
                Ok(n) if n > 0 => {
                    let text = String::from_utf8_lossy(&buf[..n]);
                    tracing::debug!("{id}: {}", text.trim_end());
                    tail.push_str(&text);
                    if tail.len() > 2000 {
                        let cut = tail
                            .char_indices()
                            .map(|(i, _)| i)
                            .find(|i| *i >= tail.len() - 1000)
                            .unwrap_or(0);
                        tail.drain(..cut);
                    }
                }
                _ => break,
            }
        }
        // Only reached when the server or its adb socket ends; a stop on purpose aborts this task.
        // The tail tells a crash on the phone (Java exception) apart from a dropped adb link (empty).
        let last: String =
            tail.trim().chars().rev().take(600).collect::<Vec<_>>().into_iter().rev().collect();
        tracing::info!("{id}: scrcpy server ended: {}", if last.is_empty() { "<no output>" } else { &last });
        let _ = ended.send(Some(tail.trim().to_owned()));
    }))
}

#[async_trait]
impl MirrorServerPort for ScrcpyServer {
    async fn start(&self, id: &DeviceId, options: MirrorOptions) -> AppResult<MirrorConnection> {
        self.ensure_pushed(id).await?;
        let scid: u32 = rand::rng().random_range(1..0x7fff_ffff);
        let socket = format!("scrcpy_{scid:08x}");
        let shell = self.adb.open(id, &format!("shell:{}", self.command(scid, &options))).await?;
        let (ended_tx, mut ended) = watch::channel(None);
        let guard = watch_log(shell, id.clone(), ended_tx);
        let connected = async {
            let first = self.connect(id, &socket, &mut ended, true).await?;
            if options.video.is_some() {
                let control = self.connect(id, &socket, &mut ended, false).await?;
                Ok((Some(first), control))
            } else {
                Ok((None, first))
            }
        }
        .await;
        match connected {
            Ok((video, control)) => Ok(MirrorConnection { video, control, server: Box::new(guard) }),
            Err(e) => {
                // The jar may have been deleted from the device; push again next time.
                self.pushed.lock().expect("poisoned").remove(id);
                Err(e)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use angonan_core::VideoProfile;
    use angonan_core::ports::{Progress, ShellOutput};
    use std::path::Path;

    struct NoAdb;
    #[async_trait]
    impl AdbPort for NoAdb {
        async fn shell(&self, _: &DeviceId, _: &str) -> AppResult<ShellOutput> {
            Err(AppError::internal("no"))
        }
        async fn shell_within(&self, _: &DeviceId, _: &str, _: Duration) -> AppResult<ShellOutput> {
            Err(AppError::internal("no"))
        }
        async fn push_file(&self, _: &DeviceId, _: &Path, _: &str, _: Progress) -> AppResult<()> {
            Err(AppError::internal("no"))
        }
        async fn pull_file(&self, _: &DeviceId, _: &str, _: &Path, _: Progress) -> AppResult<()> {
            Err(AppError::internal("no"))
        }
        async fn exec_out(&self, _: &DeviceId, _: &str) -> AppResult<Vec<u8>> {
            Err(AppError::internal("no"))
        }
        async fn push(&self, _: &DeviceId, _: &[u8], _: &str, _: u32) -> AppResult<()> {
            Ok(())
        }
        async fn open(&self, _: &DeviceId, service: &str) -> AppResult<BoxedDuplex> {
            if service.starts_with("shell:") {
                return Ok(Box::new(std::io::Cursor::new(b"ERROR: boom\n".to_vec())));
            }
            Err(AppError::internal("closed"))
        }
    }

    #[test]
    fn builds_server_commands() {
        let s = ScrcpyServer::new(Arc::new(NoAdb), Bytes::new());
        let video = s.command(
            0x2a,
            &MirrorOptions {
                video: Some(VideoProfile { max_size: 360, max_fps: 15, bit_rate: 400_000 }),
                power_on: false,
            },
        );
        assert!(video.contains("Server 5.0.1 scid=0000002a"));
        assert!(video.contains("max_size=360 max_fps=15 video_bit_rate=400000"));
        assert!(video.contains("audio=false") && video.contains("power_on=false"));
        let control = s.command(1, &MirrorOptions { video: None, power_on: true });
        assert!(control.contains("video=false") && control.contains("power_on=true"));
    }

    #[tokio::test]
    async fn reports_the_server_log_when_it_exits_early() {
        let s = ScrcpyServer::new(Arc::new(NoAdb), Bytes::new());
        let e =
            s.start(&DeviceId::new("A"), MirrorOptions { video: None, power_on: false }).await.err().unwrap();
        assert!(e.to_string().contains("ERROR: boom"), "{e}");
    }
}
