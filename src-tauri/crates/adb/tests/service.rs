use angonan_adb::{AdbConfig, AdbService};
use angonan_core::ports::{AdbPort, DeviceDirectory};
use angonan_core::{AdbStatus, AppError, DeviceId, DeviceState, DevicesChanged, EventBus};
use angonan_testkit::{FakeAdb, FakeDevice};
use std::sync::Arc;
use std::time::Duration;

async fn started(fake: &FakeAdb) -> (Arc<AdbService>, EventBus) {
    let bus = EventBus::new();
    let svc = AdbService::new(AdbConfig { port: fake.port(), binary: None }, bus.clone());
    tokio::spawn(svc.clone().run());
    (svc, bus)
}

async fn until(what: &str, check: impl Fn() -> bool) {
    for _ in 0..250 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("timeout: {what}");
}

fn state(svc: &AdbService, id: &str) -> Option<DeviceState> {
    svc.get(&DeviceId::new(id)).map(|d| d.state)
}

#[tokio::test]
async fn tracks_connect_authorize_and_unplug() {
    let mut locked = FakeDevice::new("B");
    locked.state = "unauthorized".into();
    let fake = FakeAdb::start([FakeDevice::new("A"), locked.clone()]).await;
    let (svc, _) = started(&fake).await;

    until("props", || svc.get(&DeviceId::new("A")).is_some_and(|d| d.battery.is_some())).await;
    let a = svc.get(&DeviceId::new("A")).unwrap();
    assert_eq!(a.model.as_deref(), Some("Fake Phone"));
    assert_eq!(a.manufacturer.as_deref(), Some("FakeCorp"));
    assert_eq!(a.api_level, Some(34));
    assert_eq!(a.battery.unwrap().level, 77);
    assert_eq!(state(&svc, "B"), Some(DeviceState::Unauthorized));

    locked.state = "device".into();
    fake.put(locked);
    until("authorized", || state(&svc, "B") == Some(DeviceState::Online)).await;

    fake.remove("A");
    until("removed", || state(&svc, "A").is_none()).await;
}

#[tokio::test]
async fn android_5_is_unsupported_and_stays_so() {
    let mut old = FakeDevice::new("OLD");
    old.api = 22;
    let fake = FakeAdb::start([old]).await;
    let (svc, _) = started(&fake).await;
    until("unsupported", || state(&svc, "OLD") == Some(DeviceState::Unsupported)).await;
    fake.put(FakeDevice::new("NEW"));
    until("new", || state(&svc, "NEW") == Some(DeviceState::Online)).await;
    assert_eq!(state(&svc, "OLD"), Some(DeviceState::Unsupported));
}

#[tokio::test]
async fn revisions_have_no_gaps() {
    let fake = FakeAdb::start([]).await;
    let bus = EventBus::new();
    let mut rx = bus.subscribe::<DevicesChanged>();
    let svc = AdbService::new(AdbConfig { port: fake.port(), binary: None }, bus);
    tokio::spawn(svc.clone().run());
    for i in 0..20 {
        fake.put(FakeDevice::new(&format!("D{i}")));
    }
    until("all", || svc.list().iter().filter(|d| d.battery.is_some()).count() == 20).await;
    let mut last = 0;
    while let Ok(e) = rx.try_recv() {
        assert_eq!(e.rev, last + 1);
        last = e.rev;
    }
    assert_eq!(last, svc.snapshot().rev);
}

#[tokio::test]
async fn shell_works_with_and_without_v2() {
    let mut old = FakeDevice::new("A6");
    old.shell_v2 = false;
    old.api = 23;
    let fake = FakeAdb::start([old, FakeDevice::new("A14")]).await;
    let (svc, _) = started(&fake).await;
    let port: Arc<dyn AdbPort> = svc.port();
    for id in ["A6", "A14"] {
        let id = DeviceId::new(id);
        let ok = port.shell(&id, "echo x").await.unwrap();
        assert_eq!((ok.text().trim(), ok.exit_code), ("ran: echo x", 0));
        assert_eq!(port.shell(&id, "false").await.unwrap().exit_code, 1);
    }
}

#[tokio::test]
async fn pushes_files_larger_than_one_chunk() {
    let fake = FakeAdb::start([FakeDevice::new("A")]).await;
    let (svc, _) = started(&fake).await;
    let data: Vec<u8> = (0..200_000u32).map(|i| i as u8).collect();
    svc.port().push(&DeviceId::new("A"), &data, "/data/local/tmp/x y.jar", 0o644).await.unwrap();
    assert_eq!(fake.recorded("A").pushed["/data/local/tmp/x y.jar"], data);
}

#[tokio::test]
async fn errors_are_classified() {
    let mut locked = FakeDevice::new("L");
    locked.state = "unauthorized".into();
    let fake = FakeAdb::start([locked]).await;
    let (svc, _) = started(&fake).await;
    let (l, x) = (DeviceId::new("L"), DeviceId::new("X"));
    assert_eq!(svc.port().exec_out(&l, "id").await, Err(AppError::Unauthorized { id: l.clone() }));
    assert_eq!(svc.port().shell(&x, "id").await, Err(AppError::DeviceNotFound { id: x.clone() }));
    assert_eq!(svc.refresh(&x).await, Err(AppError::DeviceNotFound { id: x }));
}

#[tokio::test]
async fn recovers_when_the_server_comes_back() {
    let fake = FakeAdb::start([FakeDevice::new("A")]).await;
    let bus = EventBus::new();
    let mut status = bus.subscribe::<AdbStatus>();
    let svc = AdbService::new(AdbConfig { port: 1, binary: None }, bus);
    tokio::spawn(svc.clone().run());
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert!(!svc.status().running);
    svc.reconfigure(AdbConfig { port: fake.port(), binary: None });
    until("online", || state(&svc, "A") == Some(DeviceState::Online)).await;
    assert!(svc.status().running);
    let mut saw_running = false;
    while let Ok(s) = status.try_recv() {
        saw_running |= s.running;
    }
    assert!(saw_running);
}

#[tokio::test]
async fn transfers_files_with_progress_and_never_leaves_half_a_file() {
    let fake = FakeAdb::start([FakeDevice::new("A")]).await;
    let (svc, _) = started(&fake).await;
    let dir = tempfile::tempdir().unwrap();
    let (src, dst) = (dir.path().join("a b.bin"), dir.path().join("out/c.bin"));
    let data: Vec<u8> = (0..300_000u32).map(|i| i as u8).collect();
    std::fs::write(&src, &data).unwrap();
    let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
    let log = seen.clone();
    let progress: angonan_core::ports::Progress = Arc::new(move |d, t| log.lock().unwrap().push((d, t)));
    let id = DeviceId::new("A");
    svc.port().push_file(&id, &src, "/sdcard/x.bin", progress.clone()).await.unwrap();
    assert_eq!(seen.lock().unwrap().last(), Some(&(300_000, 300_000)));
    svc.port().pull_file(&id, "/sdcard/x.bin", &dst, progress.clone()).await.unwrap();
    assert_eq!(std::fs::read(&dst).unwrap(), data);

    let missing = dir.path().join("none.bin");
    assert!(svc.port().pull_file(&id, "/sdcard/none", &missing, progress.clone()).await.is_err());
    assert!(!missing.exists() && !dir.path().join("none.bin.part").exists());
    assert!(svc.port().push_file(&id, &missing, "/sdcard/y", progress).await.is_err());
}

#[tokio::test]
async fn pairs_connects_and_switches_to_wireless() {
    let fake = FakeAdb::start([FakeDevice::new("USB1")]).await;
    let (svc, _) = started(&fake).await;
    until("usb", || state(&svc, "USB1") == Some(DeviceState::Online)).await;
    svc.wireless_pair("10.0.0.7:40001", "123456").await.unwrap();
    assert!(svc.wireless_pair("10.0.0.7:40001", "999999").await.is_err());
    assert!(svc.wireless_pair("10.0.0.7:40001", "12ab56").await.is_err());
    assert_eq!(svc.wireless_services().await.unwrap()[0].address, "10.0.0.7:40001");
    assert!(svc.wireless_connect("192.168.9.9").await.is_err());
    let address = svc.wireless_enable(&DeviceId::new("USB1")).await.unwrap();
    assert_eq!(address, "10.0.0.7:5555");
    until("wireless", || state(&svc, "10.0.0.7:5555") == Some(DeviceState::Online)).await;
    svc.wireless_disconnect(&DeviceId::new("10.0.0.7:5555")).await.unwrap();
    until("gone", || state(&svc, "10.0.0.7:5555").is_none()).await;
}
