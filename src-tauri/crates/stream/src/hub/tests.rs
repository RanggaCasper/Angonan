use super::*;
use angonan_core::ports::{Database, Migration, SqlValue};
use angonan_core::{Device, Transport};
use std::sync::atomic::AtomicUsize;
use tokio::io::{AsyncReadExt, DuplexStream};

struct MemDb;
impl Database for MemDb {
    fn migrate(&self, _: &str, _: &[Migration]) -> AppResult<()> {
        Ok(())
    }
    fn execute(&self, _: &str, _: &[SqlValue]) -> AppResult<usize> {
        Ok(1)
    }
    fn query(&self, _: &str, _: &[SqlValue]) -> AppResult<Vec<Vec<SqlValue>>> {
        Ok(vec![])
    }
    fn transaction(&self, _: &[(&str, Vec<SqlValue>)]) -> AppResult<()> {
        Ok(())
    }
}

struct Phones;
impl DeviceDirectory for Phones {
    fn list(&self) -> Vec<Device> {
        vec![]
    }
    fn get(&self, id: &DeviceId) -> Option<Device> {
        Some(Device {
            id: id.clone(),
            model: None,
            manufacturer: None,
            android_version: None,
            api_level: None,
            sims: Vec::new(),
            battery: None,
            state: DeviceState::Online,
            transport: Transport::Usb,
        })
    }
}

/// One started server as seen from the device.
struct Session {
    options: MirrorOptions,
    video: DuplexStream,
    control: DuplexStream,
    alive: Arc<()>,
}

impl Session {
    async fn header(&mut self) {
        self.video.write_all(b"h264").await.unwrap();
        self.video.write_all(&[0x80, 0, 0, 0, 0, 0, 0, 90, 0, 0, 0, 200]).await.unwrap();
        self.packet(1 << 62, &[7]).await;
    }
    async fn packet(&mut self, flags: u64, data: &[u8]) {
        self.video.write_all(&flags.to_be_bytes()).await.unwrap();
        self.video.write_all(&(data.len() as u32).to_be_bytes()).await.unwrap();
        self.video.write_all(data).await.unwrap();
    }
    async fn key(&mut self, n: u8) {
        self.packet(1 << 61, &[n]).await;
    }
    async fn delta(&mut self, n: u8) {
        self.packet(0, &[n]).await;
    }
    fn stopped(&self) -> bool {
        Arc::strong_count(&self.alive) == 1
    }
}

struct Servers {
    started: mpsc::UnboundedSender<Session>,
    fail_first: AtomicUsize,
}

#[async_trait]
impl MirrorServerPort for Servers {
    async fn start(&self, id: &DeviceId, options: MirrorOptions) -> AppResult<MirrorConnection> {
        if self.fail_first.load(Ordering::Relaxed) > 0 {
            self.fail_first.fetch_sub(1, Ordering::Relaxed);
            return Err(AppError::StreamFailed { id: id.clone(), detail: "boom".into() });
        }
        let (video, video_dev) = tokio::io::duplex(64 * 1024);
        let (control, control_dev) = tokio::io::duplex(1024);
        let alive = Arc::new(());
        let s = Session { options, video: video_dev, control: control_dev, alive: alive.clone() };
        let _ = self.started.send(s);
        Ok(MirrorConnection {
            video: Some(Box::new(video)),
            control: Box::new(control),
            server: Box::new(alive),
        })
    }
}

struct Rig {
    hub: Arc<StreamHub>,
    sessions: mpsc::UnboundedReceiver<Session>,
    settings: Arc<SettingsStore>,
    bus: EventBus,
}

async fn rig(fail_first: usize) -> Rig {
    let bus = EventBus::new();
    let (started, sessions) = mpsc::unbounded_channel();
    let settings = Arc::new(SettingsStore::load(Arc::new(MemDb), bus.clone()).unwrap());
    let mirror = Arc::new(Servers { started, fail_first: AtomicUsize::new(fail_first) });
    let hub = StreamHub::new(mirror, Arc::new(Phones), settings.clone(), bus.clone());
    tokio::spawn(hub.clone().run());
    tokio::task::yield_now().await; // let it subscribe
    Rig { hub, sessions, settings, bus }
}

fn id() -> DeviceId {
    DeviceId::new("A")
}

async fn frame(rx: &mut mpsc::Receiver<RealtimeOut>) -> (u8, u16, Vec<u8>) {
    match tokio::time::timeout(Duration::from_secs(60), rx.recv()).await.unwrap().unwrap() {
        RealtimeOut::Binary(b) => (b[1], u16::from_be_bytes([b[2], b[3]]), b[12..].to_vec()),
        RealtimeOut::Text(t) => panic!("{t}"),
    }
}

fn state(hub: &StreamHub) -> StreamLifecycle {
    hub.stats()[0].state
}

async fn until(check: impl Fn() -> bool) {
    for _ in 0..1000 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    panic!("timeout");
}

#[tokio::test(start_paused = true)]
async fn forwards_headers_and_starts_on_a_keyframe() {
    let mut r = rig(0).await;
    let mut geometry = r.bus.subscribe::<VideoGeometryChanged>();
    let (tx, mut rx) = mpsc::channel(32);
    let _sub = r.hub.subscribe(&id(), 7, ProfileKind::Thumb, tx);
    let mut s = r.sessions.recv().await.unwrap();
    assert_eq!(s.options.video.unwrap().max_size, 360);
    assert!(!s.options.power_on);
    s.header().await;
    s.delta(1).await; // useless without a keyframe
    s.key(2).await;
    s.delta(3).await;
    assert_eq!(frame(&mut rx).await, (0, 7, vec![0, 0, 0, 90, 0, 0, 0, 200]));
    assert_eq!(frame(&mut rx).await, (1, 7, vec![7]));
    assert_eq!(frame(&mut rx).await, (2, 7, vec![2]));
    assert_eq!(frame(&mut rx).await, (3, 7, vec![3]));
    assert_eq!(geometry.recv().await.unwrap().size, Size::new(90, 200));
    assert_eq!(state(&r.hub), StreamLifecycle::Live);
}

#[tokio::test(start_paused = true)]
async fn one_session_serves_many_and_late_joiners_get_a_reset() {
    let mut r = rig(0).await;
    let (tx1, mut rx1) = mpsc::channel(32);
    let _a = r.hub.subscribe(&id(), 1, ProfileKind::Thumb, tx1);
    let mut s = r.sessions.recv().await.unwrap();
    s.header().await;
    s.key(1).await;
    for _ in 0..3 {
        frame(&mut rx1).await;
    }
    let (tx2, mut rx2) = mpsc::channel(32);
    let _b = r.hub.subscribe(&id(), 2, ProfileKind::Thumb, tx2);
    assert_eq!(frame(&mut rx2).await.0, 0);
    assert_eq!(frame(&mut rx2).await, (1, 2, vec![7]));
    assert_eq!(s.control.read_u8().await.unwrap(), 17);
    s.key(5).await;
    assert_eq!(frame(&mut rx2).await, (2, 2, vec![5]));
    assert_eq!(frame(&mut rx1).await, (2, 1, vec![5]));
    assert!(r.sessions.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn hidden_streams_go_warm_then_cold() {
    let mut r = rig(0).await;
    let (tx, mut rx) = mpsc::channel(32);
    let sub = r.hub.subscribe(&id(), 1, ProfileKind::Thumb, tx.clone());
    let mut s = r.sessions.recv().await.unwrap();
    s.header().await;
    s.key(1).await;
    for _ in 0..3 {
        frame(&mut rx).await;
    }
    drop(sub);
    until(|| state(&r.hub) == StreamLifecycle::Warm).await;
    assert!(!s.stopped());

    // Back in view before the timeout: same session.
    let sub = r.hub.subscribe(&id(), 1, ProfileKind::Thumb, tx);
    until(|| state(&r.hub) == StreamLifecycle::Live).await;
    tokio::time::sleep(Duration::from_secs(30)).await;
    assert!(!s.stopped());

    drop(sub);
    until(|| state(&r.hub) == StreamLifecycle::Warm).await;
    tokio::time::sleep(Duration::from_secs(6)).await;
    until(|| state(&r.hub) == StreamLifecycle::Cold).await;
    until(|| s.stopped()).await;
    assert!(r.sessions.try_recv().is_err());
}

#[tokio::test(start_paused = true)]
async fn full_profile_upgrades_at_once_and_downgrades_late() {
    let mut r = rig(0).await;
    let (tx, _rx) = mpsc::channel(256);
    let _thumb = r.hub.subscribe(&id(), 1, ProfileKind::Thumb, tx.clone());
    let mut s1 = r.sessions.recv().await.unwrap();
    s1.header().await;
    let full = r.hub.subscribe(&id(), 2, ProfileKind::Full, tx);
    let mut s2 = r.sessions.recv().await.unwrap();
    assert_eq!(s2.options.video.unwrap().max_size, 1920);
    s2.header().await;
    until(|| s1.stopped()).await;
    drop(full);
    tokio::time::sleep(Duration::from_secs(2)).await;
    assert!(!s2.stopped());
    let s3 = r.sessions.recv().await.unwrap();
    assert_eq!(s3.options.video.unwrap().max_size, 360);
}

#[tokio::test(start_paused = true)]
async fn retries_after_errors_and_lost_sockets() {
    let mut r = rig(2).await;
    let mut states = r.bus.subscribe::<StreamState>();
    let (tx, _rx) = mpsc::channel(32);
    let _sub = r.hub.subscribe(&id(), 1, ProfileKind::Thumb, tx);
    let mut s = r.sessions.recv().await.unwrap();
    s.header().await;
    drop(s);
    let _again = r.sessions.recv().await.unwrap();
    let mut errors = 0;
    while let Ok(e) = states.try_recv() {
        if e.state == StreamLifecycle::Error {
            assert!(e.reason.is_some());
            errors += 1;
        }
    }
    assert_eq!(errors, 3);
}

#[tokio::test(start_paused = true)]
async fn a_slow_client_loses_frames_until_the_next_keyframe() {
    let mut r = rig(0).await;
    let (tx, mut rx) = mpsc::channel(4);
    let _sub = r.hub.subscribe(&id(), 1, ProfileKind::Thumb, tx);
    let mut s = r.sessions.recv().await.unwrap();
    s.header().await;
    s.key(1).await;
    for n in 2..20 {
        s.delta(n).await;
    }
    assert_eq!(s.control.read_u8().await.unwrap(), 17);
    for expected in [0u8, 1, 2, 3] {
        assert_eq!(frame(&mut rx).await.0, expected);
    }
    s.delta(20).await;
    s.key(21).await;
    assert_eq!(frame(&mut rx).await, (2, 1, vec![21]));
    assert!(r.hub.stats()[0].dropped > 0);
}

#[tokio::test(start_paused = true)]
async fn settings_changes_restart_running_sessions() {
    let mut r = rig(0).await;
    let (tx, _rx) = mpsc::channel(32);
    let _sub = r.hub.subscribe(&id(), 1, ProfileKind::Thumb, tx);
    let mut s = r.sessions.recv().await.unwrap();
    s.header().await;
    let mut next = r.settings.get();
    next.performance.thumb.max_fps = 24;
    r.settings.set(next).unwrap();
    let s2 = r.sessions.recv().await.unwrap();
    assert_eq!(s2.options.video.unwrap().max_fps, 24);
}

#[tokio::test(start_paused = true)]
async fn closing_the_connection_frees_its_streams() {
    let mut r = rig(0).await;
    let (in_tx, incoming) = mpsc::channel(8);
    let (outgoing, _out) = mpsc::channel(64);
    let h = VideoHandler(r.hub.clone());
    let task = tokio::spawn(async move { h.serve(RealtimeConn { incoming, outgoing }).await });
    in_tx.send(r#"{"t":"sub","id":"A","handle":1,"profile":"thumb"}"#.into()).await.unwrap();
    in_tx.send("garbage".into()).await.unwrap();
    let mut s = r.sessions.recv().await.unwrap();
    s.header().await;
    drop(in_tx);
    task.await.unwrap();
    until(|| s.stopped()).await;
    assert_eq!(r.hub.stats()[0].subscribers, 0);
}
