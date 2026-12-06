//! Fake adb server with fake phones. Speaks the adb smart-socket protocol and
//! the scrcpy 5.0.1 server protocol, so every crate can be tested without hardware.
//! Never a dependency of production code.

mod clip;

pub use clip::{Clip, Packet};

use std::collections::{BTreeMap, HashMap};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Notify, watch};

#[derive(Debug, Clone)]
pub struct FakeDevice {
    pub serial: String,
    /// adb state: device | unauthorized | offline
    pub state: String,
    pub model: String,
    pub android: String,
    pub api: u32,
    pub size: (u32, u32),
    pub shell_v2: bool,
    /// As `ro.product.cpu.abilist` prints them.
    pub abis: String,
    /// Accept control sockets but never read them.
    pub stuck: bool,
}

impl FakeDevice {
    pub fn new(serial: &str) -> Self {
        Self {
            serial: serial.into(),
            state: "device".into(),
            model: "Fake Phone".into(),
            android: "14".into(),
            api: 34,
            size: (1080, 2400),
            shell_v2: true,
            abis: "arm64-v8a,armeabi-v7a".into(),
            stuck: false,
        }
    }
}

#[derive(Debug, Default, Clone)]
pub struct Recorded {
    /// Files that can be pulled.
    pub files: HashMap<String, Vec<u8>>,
    pub shell: Vec<String>,
    pub pushed: HashMap<String, Vec<u8>>,
    /// Bytes received on control sockets of control-only sessions.
    pub control: Vec<u8>,
    /// Bytes received on control sockets of video sessions.
    pub video_control: Vec<u8>,
    pub video_starts: usize,
    pub video_running: usize,
    pub control_starts: usize,
}

struct Listener {
    device: String,
    video: bool,
    control: bool,
    max_size: u32,
    fps: u32,
    accepted: usize,
    stop: Arc<Notify>,
    reset: Arc<Notify>,
}

struct State {
    devices: BTreeMap<String, FakeDevice>,
    recorded: HashMap<String, Recorded>,
    sockets: HashMap<String, Listener>,
}

pub struct FakeAdb {
    addr: SocketAddr,
    state: Arc<Mutex<State>>,
    changed: watch::Sender<u32>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for FakeAdb {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl FakeAdb {
    pub async fn start(devices: impl IntoIterator<Item = FakeDevice>) -> Self {
        Self::start_on("127.0.0.1:0", devices, Clip::synthetic()).await
    }

    pub async fn start_on(addr: &str, devices: impl IntoIterator<Item = FakeDevice>, clip: Clip) -> Self {
        let listener = TcpListener::bind(addr).await.expect("bind fake adb");
        let addr = listener.local_addr().expect("addr");
        let devices = devices.into_iter().map(|d| (d.serial.clone(), d)).collect();
        let state =
            Arc::new(Mutex::new(State { devices, recorded: HashMap::new(), sockets: HashMap::new() }));
        let (changed, rx) = watch::channel(0);
        let clip = Arc::new(clip);
        let accept_state = state.clone();
        let notify = changed.clone();
        let task = tokio::spawn(async move {
            while let Ok((sock, _)) = listener.accept().await {
                let _ = sock.set_nodelay(true);
                let (state, rx, notify, clip) =
                    (accept_state.clone(), rx.clone(), notify.clone(), clip.clone());
                tokio::spawn(async move {
                    let _ = serve(sock, state, rx, notify, clip).await;
                });
            }
        });
        Self { addr, state, changed, task }
    }

    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    pub fn put(&self, device: FakeDevice) {
        self.state.lock().unwrap().devices.insert(device.serial.clone(), device);
        self.changed.send_modify(|v| *v += 1);
    }

    /// Unplugs a device: its sockets die too.
    pub fn remove(&self, serial: &str) {
        let mut s = self.state.lock().unwrap();
        s.devices.remove(serial);
        for l in s.sockets.values().filter(|l| l.device == serial) {
            l.stop.notify_waiters();
        }
        s.sockets.retain(|_, l| l.device != serial);
        drop(s);
        self.changed.send_modify(|v| *v += 1);
    }

    pub fn recorded(&self, serial: &str) -> Recorded {
        self.state.lock().unwrap().recorded.get(serial).cloned().unwrap_or_default()
    }

    /// Whether every device received at least this many control bytes.
    pub fn all_received(&self, bytes: usize) -> bool {
        let s = self.state.lock().unwrap();
        s.devices.keys().all(|d| s.recorded.get(d).is_some_and(|r| r.control.len() >= bytes))
    }

    /// Waits until `check` holds for the recorded activity of `serial`.
    pub async fn wait_for(&self, serial: &str, check: impl Fn(&Recorded) -> bool) -> Recorded {
        for _ in 0..300 {
            let r = self.recorded(serial);
            if check(&r) {
                return r;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("timeout waiting for {serial}: {:?}", self.recorded(serial));
    }
}

fn device_list(state: &Mutex<State>) -> String {
    state
        .lock()
        .unwrap()
        .devices
        .values()
        .enumerate()
        .map(|(i, d)| {
            let extra = if d.state == "device" {
                format!(" product:fake model:{} device:fake", d.model.replace(' ', "_"))
            } else {
                String::new()
            };
            format!("{:<22} {}{extra} transport_id:{}\n", d.serial, d.state, i + 1)
        })
        .collect()
}

async fn read_request(sock: &mut TcpStream) -> std::io::Result<String> {
    let mut len = [0u8; 4];
    sock.read_exact(&mut len).await?;
    let len = usize::from_str_radix(std::str::from_utf8(&len).unwrap_or("0"), 16).unwrap_or(0);
    let mut buf = vec![0; len];
    sock.read_exact(&mut buf).await?;
    Ok(String::from_utf8_lossy(&buf).into_owned())
}

async fn send_block(sock: &mut TcpStream, s: &str) -> std::io::Result<()> {
    sock.write_all(format!("{:04x}{s}", s.len()).as_bytes()).await
}

async fn fail(sock: &mut TcpStream, msg: &str) -> std::io::Result<()> {
    sock.write_all(b"FAIL").await?;
    send_block(sock, msg).await
}

async fn serve(
    mut sock: TcpStream,
    state: Arc<Mutex<State>>,
    mut changed: watch::Receiver<u32>,
    notify: watch::Sender<u32>,
    clip: Arc<Clip>,
) -> std::io::Result<()> {
    let req = read_request(&mut sock).await?;
    if req == "host:version" {
        sock.write_all(b"OKAY").await?;
        return send_block(&mut sock, "0029").await;
    }
    if let Some(address) = req.strip_prefix("host:connect:") {
        sock.write_all(b"OKAY").await?;
        let answer = if address.starts_with("10.") {
            state.lock().unwrap().devices.insert(address.to_owned(), FakeDevice::new(address));
            notify.send_modify(|v| *v += 1);
            format!("connected to {address}")
        } else {
            format!("failed to connect to {address}")
        };
        return send_block(&mut sock, &answer).await;
    }
    if let Some(address) = req.strip_prefix("host:disconnect:") {
        sock.write_all(b"OKAY").await?;
        state.lock().unwrap().devices.remove(address);
        notify.send_modify(|v| *v += 1);
        return send_block(&mut sock, &format!("disconnected {address}")).await;
    }
    if let Some(rest) = req.strip_prefix("host:pair:") {
        sock.write_all(b"OKAY").await?;
        let ok = rest.starts_with("123456:");
        let answer = if ok { "Successfully paired to x [guid=y]" } else { "Failed: Wrong password" };
        return send_block(&mut sock, answer).await;
    }
    if req == "host:mdns:services" {
        sock.write_all(b"OKAY").await?;
        return send_block(&mut sock, "adb-F1-abc\t_adb-tls-pairing._tcp\t10.0.0.7:40001\n").await;
    }
    if req == "host:track-devices-l" {
        sock.write_all(b"OKAY").await?;
        loop {
            changed.mark_unchanged();
            let list = device_list(&state);
            send_block(&mut sock, &list).await?;
            let mut b = [0u8; 1];
            tokio::select! {
                r = changed.changed() => if r.is_err() { return Ok(()) },
                _ = sock.read(&mut b) => return Ok(()),
            }
        }
    }
    if let Some(serial) = req.strip_prefix("host-serial:").and_then(|r| r.strip_suffix(":features")) {
        let v2 = state.lock().unwrap().devices.get(serial).map(|d| d.shell_v2);
        return match v2 {
            Some(v2) => {
                sock.write_all(b"OKAY").await?;
                send_block(&mut sock, if v2 { "shell_v2,cmd" } else { "cmd" }).await
            }
            None => fail(&mut sock, &format!("device '{serial}' not found")).await,
        };
    }
    let Some(serial) = req.strip_prefix("host:transport:").map(str::to_owned) else {
        return fail(&mut sock, "unknown host service").await;
    };
    let device = state.lock().unwrap().devices.get(&serial).cloned();
    let device = match device {
        None => return fail(&mut sock, &format!("device '{serial}' not found")).await,
        Some(d) if d.state == "unauthorized" => {
            return fail(&mut sock, "device unauthorized.").await;
        }
        Some(d) if d.state != "device" => return fail(&mut sock, "device offline").await,
        Some(d) => d,
    };
    sock.write_all(b"OKAY").await?;
    let service = read_request(&mut sock).await?;
    serve_device(sock, state, device, service, clip).await
}

fn record(state: &Mutex<State>, serial: &str, f: impl FnOnce(&mut Recorded)) {
    f(state.lock().unwrap().recorded.entry(serial.to_owned()).or_default());
}

fn shell_reply(d: &FakeDevice, cmd: &str) -> (String, u8) {
    if cmd.contains("ro.product.model") {
        return (
            format!(
                "{}\nFakeCorp\n{}\n{}\nTelkomsel,\nCurrent Battery Service state:\n  USB powered: true\n  status: 2\n  level: 77\n  temperature: 305\n",
                d.model, d.android, d.api
            ),
            0,
        );
    }
    if cmd.contains("dumpsys window") {
        let (w, h) = d.size;
        // Real phones list the mirroring display before their own.
        let mirror = "  Display: mDisplayId=83\n    init=862x1920 1dpi cur=862x1920 app=862x1920\n";
        let own = format!(
            "  Display: mDisplayId=0 (organized)\n    init=1080x2400 420dpi cur={w}x{h} app={w}x{h}\n"
        );
        return (format!("{mirror}{own}"), 0);
    }
    if cmd == "wm size" {
        let (w, h) = d.size;
        return (format!("Physical size: {w}x{h}\n"), 0);
    }
    if cmd.contains("id.angonan.Wallpaper") {
        // Some vendors take wallpaper rights from the shell.
        if d.model == "Locked Phone" {
            return ("error: java.lang.SecurityException: Permission denial\n".into(), 1);
        }
        return ("ok\n".into(), 0);
    }
    if cmd.starts_with("ip -f inet") {
        return ("30: wlan0: <UP>\n    inet 10.0.0.7/24 scope global wlan0\n".into(), 0);
    }
    if cmd.contains("ro.product.cpu.abilist") {
        return (format!("{}\n{}\nPhysical density: 420\n", d.abis, d.api), 0);
    }
    if cmd.contains("pm install-create") {
        return ("Success: created install session [77]\n".into(), 0);
    }
    if cmd.contains("pm install-write") {
        if d.model == "Slow Phone" {
            std::thread::sleep(Duration::from_millis(400));
        }
        return ("Success: streamed 1 bytes\n".into(), 0);
    }
    if cmd.contains("pm install-commit") && d.model == "Full Phone" {
        return ("Failure [INSTALL_FAILED_INSUFFICIENT_STORAGE]\n".into(), 1);
    }
    if cmd.contains("pm install") {
        let bad = cmd.contains("bad");
        return (if bad { "Failure [INSTALL_FAILED_INVALID_APK]\n".into() } else { "Success\n".into() }, 0);
    }
    if cmd.starts_with("pm uninstall") {
        let gone = cmd.contains("missing");
        return (
            if gone { "Failure [DELETE_FAILED_INTERNAL_ERROR]\n".into() } else { "Success\n".into() },
            0,
        );
    }
    if cmd.contains("resolve-activity") {
        let found = !cmd.contains("missing");
        return (if found { "priority=0\ncom.app/.Main\n".into() } else { "No activity found\n".into() }, 0);
    }
    if cmd.contains("slow") {
        std::thread::sleep(Duration::from_millis(400));
    }
    if cmd == "false" {
        return (String::new(), 1);
    }
    (format!("ran: {cmd}\n"), 0)
}

async fn serve_device(
    mut sock: TcpStream,
    state: Arc<Mutex<State>>,
    device: FakeDevice,
    service: String,
    clip: Arc<Clip>,
) -> std::io::Result<()> {
    let serial = device.serial.clone();
    if let Some(name) = service.strip_prefix("localabstract:") {
        return serve_scrcpy(sock, state, device, name.to_owned(), clip).await;
    }
    if let Some(cmd) = service.strip_prefix("shell:").filter(|c| c.contains("com.genymobile.scrcpy.Server")) {
        sock.write_all(b"OKAY").await?;
        let arg = |k: &str| {
            cmd.split_whitespace().find_map(|p| p.strip_prefix(&format!("{k}=")).map(str::to_owned))
        };
        let stop = Arc::new(Notify::new());
        let name = format!("scrcpy_{}", arg("scid").unwrap_or_default());
        let video = arg("video").as_deref() != Some("false");
        state.lock().unwrap().sockets.insert(
            name.clone(),
            Listener {
                device: serial.clone(),
                video,
                control: arg("control").as_deref() != Some("false"),
                max_size: arg("max_size").and_then(|v| v.parse().ok()).unwrap_or(0),
                fps: arg("max_fps").and_then(|v| v.parse().ok()).unwrap_or(30),
                accepted: 0,
                stop: stop.clone(),
                reset: Arc::new(Notify::new()),
            },
        );
        record(&state, &serial, |r| {
            r.shell.push(cmd.to_owned());
            if video { r.video_starts += 1 } else { r.control_starts += 1 }
        });
        sock.write_all(b"[server] INFO: Device: [FakeCorp] Fake\n").await?;
        let mut b = [0u8; 64];
        tokio::select! {
            _ = stop.notified() => {}
            _ = async { while matches!(sock.read(&mut b).await, Ok(n) if n > 0) {} } => {}
        }
        // Server process ended: every socket of this session dies.
        stop.notify_waiters();
        state.lock().unwrap().sockets.remove(&name);
        return Ok(());
    }
    if let Some(cmd) = service.strip_prefix("shell,v2,raw:").or(service.strip_prefix("shell,v2:")) {
        record(&state, &serial, |r| r.shell.push(cmd.to_owned()));
        let (out, rc) = shell_reply(&device, cmd);
        sock.write_all(b"OKAY").await?;
        let mut pkt = vec![1u8];
        pkt.extend((out.len() as u32).to_le_bytes());
        pkt.extend(out.as_bytes());
        pkt.extend([3, 1, 0, 0, 0, rc]);
        return sock.write_all(&pkt).await;
    }
    if let Some(cmd) = service.strip_prefix("shell:") {
        sock.write_all(b"OKAY").await?;
        let (inner, trailer) = match cmd.split_once("; echo ANGONAN_RC=$?") {
            Some((c, _)) => (c, true),
            None => (cmd, false),
        };
        record(&state, &serial, |r| r.shell.push(inner.to_owned()));
        let (out, rc) = shell_reply(&device, inner.trim_start_matches('(').trim_end_matches(')').trim());
        sock.write_all(out.as_bytes()).await?;
        if trailer {
            sock.write_all(format!("ANGONAN_RC={rc}\n").as_bytes()).await?;
        }
        return Ok(());
    }
    if let Some(cmd) = service.strip_prefix("exec:") {
        record(&state, &serial, |r| r.shell.push(cmd.to_owned()));
        sock.write_all(b"OKAY").await?;
        if cmd.starts_with("screencap") {
            return sock.write_all(b"\x89PNG\r\n\x1a\nfake").await;
        }
        return Ok(());
    }
    if service.starts_with("tcpip:") {
        sock.write_all(b"OKAY").await?;
        return sock.write_all(b"restarting in TCP mode port: 5555\n").await;
    }
    if service == "sync:" {
        sock.write_all(b"OKAY").await?;
        return serve_sync(sock, state, serial).await;
    }
    fail(&mut sock, "closed").await
}

async fn serve_sync(mut sock: TcpStream, state: Arc<Mutex<State>>, serial: String) -> std::io::Result<()> {
    let mut path = String::new();
    let mut data = Vec::new();
    loop {
        let mut head = [0u8; 8];
        sock.read_exact(&mut head).await?;
        let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
        match &head[..4] {
            b"SEND" => {
                let mut b = vec![0; len];
                sock.read_exact(&mut b).await?;
                path = String::from_utf8_lossy(&b).split(',').next().unwrap_or("").to_owned();
            }
            b"DATA" => {
                let start = data.len();
                data.resize(start + len, 0);
                sock.read_exact(&mut data[start..]).await?;
            }
            b"STAT" => {
                let mut b = vec![0; len];
                sock.read_exact(&mut b).await?;
                let file = String::from_utf8_lossy(&b).into_owned();
                let size = state
                    .lock()
                    .unwrap()
                    .recorded
                    .get(&serial)
                    .and_then(|r| r.files.get(&file).or(r.pushed.get(&file)).map(|f| f.len() as u32));
                let mut reply = b"STAT".to_vec();
                for v in [size.map_or(0, |_| 0o100644u32), size.unwrap_or(0), 0] {
                    reply.extend(v.to_le_bytes());
                }
                sock.write_all(&reply).await?;
            }
            b"RECV" => {
                let mut b = vec![0; len];
                sock.read_exact(&mut b).await?;
                let file = String::from_utf8_lossy(&b).into_owned();
                let found = state
                    .lock()
                    .unwrap()
                    .recorded
                    .get(&serial)
                    .and_then(|r| r.files.get(&file).or(r.pushed.get(&file)).cloned());
                for chunk in found.unwrap_or_default().chunks(60_000) {
                    let mut msg = b"DATA".to_vec();
                    msg.extend((chunk.len() as u32).to_le_bytes());
                    msg.extend(chunk);
                    sock.write_all(&msg).await?;
                }
                sock.write_all(b"DONE\0\0\0\0").await?;
            }
            b"DONE" => {
                record(&state, &serial, |r| {
                    r.pushed.insert(path.clone(), std::mem::take(&mut data));
                });
                sock.write_all(b"OKAY\0\0\0\0").await?;
            }
            _ => return Ok(()),
        }
    }
}

struct Running(Arc<Mutex<State>>, String);
impl Drop for Running {
    fn drop(&mut self) {
        record(&self.0, &self.1, |r| r.video_running -= 1);
    }
}

async fn serve_scrcpy(
    mut sock: TcpStream,
    state: Arc<Mutex<State>>,
    device: FakeDevice,
    name: String,
    clip: Arc<Clip>,
) -> std::io::Result<()> {
    let info = {
        let mut s = state.lock().unwrap();
        s.sockets.get_mut(&name).map(|l| {
            let n = l.accepted;
            l.accepted += 1;
            let is_video = l.video && n == 0;
            (is_video, l.video, n, l.control, l.max_size, l.fps, l.stop.clone(), l.reset.clone())
        })
    };
    let Some((is_video, session_has_video, n, _control, max_size, fps, stop, reset)) = info else {
        return fail(&mut sock, "closed").await;
    };
    sock.write_all(b"OKAY").await?;
    if n == 0 {
        sock.write_all(&[0]).await?;
    }
    let serial = device.serial.clone();
    if is_video {
        record(&state, &serial, |r| r.video_running += 1);
        let _running = Running(state.clone(), serial.clone());
        let size = scaled(device.size, max_size);
        let send = async {
            sock.write_all(b"h264").await?;
            let mut head = vec![0x80, 0, 0, 0];
            head.extend(size.0.to_be_bytes());
            head.extend(size.1.to_be_bytes());
            let mut tick = tokio::time::interval(Duration::from_micros(1_000_000 / fps.max(1) as u64));
            let mut pts = 0u64;
            let mut restart = true;
            loop {
                if std::mem::take(&mut restart) {
                    sock.write_all(&head).await?;
                }
                for p in &clip.packets {
                    if !p.config {
                        tokio::select! {
                            _ = tick.tick() => {}
                            _ = reset.notified() => {
                                restart = true;
                                break;
                            }
                        }
                        // Wall clock, so that tests can measure latency.
                        pts = std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .map_or(0, |d| d.as_micros() as u64);
                    }
                    let flags = match (p.config, p.key) {
                        (true, _) => 1u64 << 62,
                        (_, true) => pts | (1 << 61),
                        _ => pts,
                    };
                    let mut pkt = Vec::with_capacity(12 + p.data.len());
                    pkt.extend(flags.to_be_bytes());
                    pkt.extend((p.data.len() as u32).to_be_bytes());
                    pkt.extend(&p.data);
                    sock.write_all(&pkt).await?;
                }
            }
        };
        tokio::select! {
            r = send => { let _: std::io::Result<()> = r; }
            _ = stop.notified() => {}
        }
        return Ok(());
    }
    if device.stuck {
        stop.notified().await;
        return Ok(());
    }
    let mut buf = vec![0u8; 4096];
    let mut pending: Vec<u8> = Vec::new();
    loop {
        let got = tokio::select! {
            r = sock.read(&mut buf) => r?,
            _ = stop.notified() => return Ok(()),
        };
        if got == 0 {
            return Ok(());
        }
        record(&state, &serial, |r| {
            let target = if session_has_video { &mut r.video_control } else { &mut r.control };
            target.extend(&buf[..got]);
        });
        // Acknowledge SET_CLIPBOARD like the real server does.
        pending.extend(&buf[..got]);
        while let Some(len) = message_len(&pending) {
            if pending[0] == 17 {
                reset.notify_one();
            }
            if pending[0] == 9 {
                let mut ack = vec![1u8];
                ack.extend(&pending[1..9]);
                sock.write_all(&ack).await?;
            }
            pending.drain(..len);
        }
    }
}

/// Length of the first complete control message in `b`.
fn message_len(b: &[u8]) -> Option<usize> {
    let be32 = |at: usize| -> Option<usize> {
        Some(u32::from_be_bytes(b.get(at..at + 4)?.try_into().ok()?) as usize)
    };
    let len = match *b.first()? {
        0 => 14,
        1 => 5 + be32(1)?,
        2 => 32,
        3 => 21,
        4 | 8 | 10 => 2,
        9 => 14 + be32(10)?,
        _ => 1,
    };
    (b.len() >= len).then_some(len)
}

/// Splits recorded control bytes into messages.
pub fn control_messages(mut b: &[u8]) -> Vec<Vec<u8>> {
    let mut out = Vec::new();
    while let Some(len) = message_len(b) {
        out.push(b[..len].to_vec());
        b = &b[len..];
    }
    out
}

fn scaled((w, h): (u32, u32), max: u32) -> (u32, u32) {
    let long = w.max(h);
    if max == 0 || long <= max {
        return (w, h);
    }
    ((w * max / long) & !7, (h * max / long) & !7)
}
