//! Full backend against fake phones: adb, stream, control and realtime together.

use angonan_adb::{AdbConfig, AdbService};
use angonan_control::{ControlHub, InputHandler, SyncManager, SyncTargetStatus, TextStatus};
use angonan_core::ports::{DeviceDirectory, RealtimeHandler};
use angonan_core::{DeviceId, EventBus, KeyAction, SettingsStore};
use angonan_realtime::{RealtimeEndpoint, RealtimeServer};
use angonan_storage::SqliteDatabase;
use angonan_stream::{ScrcpyServer, StreamHub, VideoHandler};
use angonan_testkit::{FakeAdb, FakeDevice, control_messages};
use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct Stack {
    fake: FakeAdb,
    adb: Arc<AdbService>,
    control: Arc<ControlHub>,
    sync: Arc<SyncManager>,
    stream: Arc<StreamHub>,
    endpoint: RealtimeEndpoint,
    _shots: tempfile::TempDir,
}

async fn stack(devices: Vec<FakeDevice>) -> Stack {
    let count = devices.len();
    let fake = FakeAdb::start(devices).await;
    let bus = EventBus::new();
    let db = Arc::new(SqliteDatabase::in_memory().unwrap());
    let settings = Arc::new(SettingsStore::load(db, bus.clone()).unwrap());
    let adb = AdbService::new(AdbConfig { port: fake.port(), binary: None }, bus.clone());
    let server = ScrcpyServer::new(adb.port(), Bytes::from_static(b"JAR"));
    let stream = StreamHub::new(server.clone(), adb.clone(), settings, bus.clone());
    let shots = tempfile::tempdir().unwrap();
    let control =
        ControlHub::new(server.clone(), adb.clone(), adb.port(), bus.clone(), shots.path().to_path_buf());
    // Fake phones count as USB; keep their screens on so tests see only their own input.
    control.set_screen_off_usb(false);
    let sync = SyncManager::new(control.clone());
    let handlers: Vec<Arc<dyn RealtimeHandler>> =
        vec![Arc::new(VideoHandler(stream.clone())), InputHandler::new(control.clone(), sync.clone())];
    let rt = RealtimeServer::bind(vec!["http://test".into()], handlers).await.unwrap();
    let endpoint = rt.endpoint();
    tokio::spawn(rt.run());
    tokio::spawn(adb.clone().run());
    tokio::spawn(server.watch_devices(bus));
    tokio::spawn(stream.clone().run());
    tokio::spawn(control.clone().run());
    tokio::spawn(sync.clone().run());
    let s = Stack { fake, adb, control, sync, stream, endpoint, _shots: shots };
    until("props", || s.adb.list().iter().filter(|d| d.battery.is_some()).count() == count).await;
    s
}

async fn until(what: &str, check: impl Fn() -> bool) {
    for _ in 0..500 {
        if check() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("timeout: {what}");
}

async fn dial(e: &RealtimeEndpoint, role: &str) -> Ws {
    let mut req = e.url.as_str().into_client_request().unwrap();
    req.headers_mut().insert("origin", "http://test".parse().unwrap());
    let mut ws = tokio_tungstenite::connect_async(req).await.unwrap().0;
    send(&mut ws, &format!(r#"{{"token":"{}","role":"{role}"}}"#, e.token)).await;
    ws
}

async fn send(ws: &mut Ws, s: &str) {
    ws.send(Message::Text(s.to_owned().into())).await.unwrap();
}

fn id(s: &str) -> DeviceId {
    DeviceId::new(s)
}

fn ids(v: &[&str]) -> Vec<DeviceId> {
    v.iter().map(|s| id(s)).collect()
}

/// (action, x, y, screen width) of every touch message.
fn touches(raw: &[u8]) -> Vec<(u8, i32, i32, u16)> {
    control_messages(raw)
        .iter()
        .filter(|m| m[0] == 2)
        .map(|m| {
            let i = |at: usize| i32::from_be_bytes(m[at..at + 4].try_into().unwrap());
            (m[1], i(10), i(14), u16::from_be_bytes([m[18], m[19]]))
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn video_reaches_the_client_and_stops_with_it() {
    let s = stack(vec![FakeDevice::new("A")]).await;
    let mut ws = dial(&s.endpoint, "video").await;
    send(&mut ws, r#"{"t":"sub","id":"A","handle":5,"profile":"thumb"}"#).await;
    let mut kinds = Vec::new();
    while kinds.len() < 20 {
        let m = tokio::time::timeout(Duration::from_secs(10), ws.next()).await.unwrap().unwrap().unwrap();
        if let Message::Binary(b) = m {
            assert_eq!((b[0], u16::from_be_bytes([b[2], b[3]])), (1, 5));
            if b[1] == 0 {
                assert_eq!(&b[12..], [0, 0, 0, 160, 0, 0, 1, 104]); // 160x360
            }
            kinds.push(b[1]);
        }
    }
    assert_eq!(&kinds[..4], [0, 1, 2, 3]);
    assert_eq!(s.fake.recorded("A").pushed.len(), 1);
    ws.close(None).await.unwrap();
    s.fake.wait_for("A", |r| r.video_running == 0).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn touches_fan_out_with_each_targets_own_pixels() {
    let mut small = FakeDevice::new("B");
    small.size = (720, 1600);
    let mut turned = FakeDevice::new("C");
    turned.size = (2400, 1080);
    let s = stack(vec![FakeDevice::new("A"), small, turned, FakeDevice::new("X")]).await;
    s.sync.start(id("A"), ids(&["B", "C", "A", "B"])).unwrap();
    until("targets", || {
        s.sync.state().targets.iter().map(|t| t.status).collect::<Vec<_>>()
            == [SyncTargetStatus::Ok, SyncTargetStatus::RotationMismatch]
    })
    .await;

    let mut ws = dial(&s.endpoint, "input").await;
    for (phase, y) in [("down", 0.25), ("move", 0.5), ("up", 0.5)] {
        send(
            &mut ws,
            &format!(r#"{{"t":"touch","id":"A","phase":"{phase}","pointer":0,"p":{{"x":0.5,"y":{y}}}}}"#),
        )
        .await;
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let a = s.fake.wait_for("A", |r| touches(&r.control).len() == 3).await;
    let b = s.fake.wait_for("B", |r| touches(&r.control).len() == 3).await;
    let c = s.fake.wait_for("C", |r| touches(&r.control).len() == 3).await;
    assert_eq!(touches(&a.control), [(0, 540, 600, 1080), (2, 540, 1200, 1080), (1, 540, 1200, 1080)]);
    assert_eq!(touches(&b.control), [(0, 360, 400, 720), (2, 360, 800, 720), (1, 360, 800, 720)]);
    assert_eq!(touches(&c.control)[0], (0, 1200, 270, 2400));
    assert!(s.fake.recorded("X").control.is_empty());

    // Input on a target is not repeated anywhere.
    send(&mut ws, r#"{"t":"text","id":"B","text":"x"}"#).await;
    s.fake.wait_for("B", |r| control_messages(&r.control).iter().any(|m| m[0] == 1)).await;
    assert!(!control_messages(&s.fake.recorded("A").control).iter().any(|m| m[0] == 1));

    // Navigation keys follow the master too.
    s.control.key_action(&s.sync, &id("A"), KeyAction::Home).await.unwrap();
    s.fake.wait_for("C", |r| control_messages(&r.control).iter().filter(|m| m[0] == 0).count() == 2).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn usb_screens_go_dark_and_come_back_with_the_setting() {
    let s = stack(vec![FakeDevice::new("U"), FakeDevice::new("10.0.0.3:5555")]).await;
    let power = |r: &angonan_testkit::Recorded| -> Vec<u8> {
        control_messages(&r.control).iter().filter(|m| m[0] == 10).map(|m| m[1]).collect()
    };
    s.control.set_screen_off_usb(true);
    s.fake.wait_for("U", |r| power(r) == [0]).await;
    s.control.set_screen_off_usb(false);
    s.fake.wait_for("U", |r| power(r) == [0, 1]).await;
    assert!(s.fake.recorded("10.0.0.3:5555").control.is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn stopping_sync_or_closing_the_window_lifts_fingers() {
    let s = stack(vec![FakeDevice::new("A"), FakeDevice::new("B")]).await;
    s.sync.start(id("A"), ids(&["B"])).unwrap();
    until("ready", || s.sync.state().targets[0].status == SyncTargetStatus::Ok).await;
    let down = r#"{"t":"touch","id":"A","phase":"down","pointer":0,"p":{"x":0.5,"y":0.5}}"#;

    let mut ws = dial(&s.endpoint, "input").await;
    send(&mut ws, down).await;
    s.fake.wait_for("B", |r| touches(&r.control).len() == 1).await;
    s.sync.stop();
    let b = s.fake.wait_for("B", |r| touches(&r.control).len() == 2).await;
    assert_eq!(touches(&b.control)[1].0, 1);

    s.sync.start(id("A"), ids(&["B"])).unwrap();
    until("ready", || s.sync.state().targets[0].status == SyncTargetStatus::Ok).await;
    ws.close(None).await.unwrap();
    s.fake.wait_for("A", |r| touches(&r.control).last().is_some_and(|t| t.0 == 1)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stuck_target_does_not_delay_the_others() {
    let mut stuck = FakeDevice::new("S");
    stuck.stuck = true;
    let s = stack(vec![FakeDevice::new("A"), FakeDevice::new("B"), stuck]).await;
    s.sync.start(id("A"), ids(&["B", "S"])).unwrap();
    until("ready", || s.sync.state().targets.iter().all(|t| t.status == SyncTargetStatus::Ok)).await;
    let mut ws = dial(&s.endpoint, "input").await;
    for _ in 0..3000 {
        send(&mut ws, r#"{"t":"key","id":"A","phase":"down","keycode":3,"meta":0}"#).await;
    }
    s.fake.wait_for("B", |r| r.control.len() == 3000 * 14).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn text_goes_to_every_target_with_a_result_each() {
    let mut old = FakeDevice::new("OLD");
    (old.api, old.shell_v2) = (23, false);
    let s = stack(vec![FakeDevice::new("A"), old]).await;
    let r = s.control.type_text(ids(&["A", "OLD", "GONE"]), "Halo 🙂".into()).await.unwrap();
    assert_eq!(
        r.iter().map(|r| r.status).collect::<Vec<_>>(),
        [TextStatus::Sent, TextStatus::ManualPaste, TextStatus::Failed]
    );
    let a = s.fake.recorded("A");
    let m = control_messages(&a.control);
    assert_eq!((m[0][0], m[0][9]), (9, 1));
    assert_eq!(&m[0][14..], "Halo 🙂".as_bytes());

    let r = s.control.type_text(ids(&["OLD"]), "ascii".into()).await.unwrap();
    assert_eq!(r[0].status, TextStatus::Sent);
    s.fake.wait_for("OLD", |r| control_messages(&r.control).iter().any(|m| m[0] == 1)).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn restarting_video_does_not_touch_the_control_session() {
    let s = stack(vec![FakeDevice::new("A")]).await;
    let mut input = dial(&s.endpoint, "input").await;
    send(&mut input, r#"{"t":"text","id":"A","text":"1"}"#).await;
    let mut video = dial(&s.endpoint, "video").await;
    send(&mut video, r#"{"t":"sub","id":"A","handle":1,"profile":"thumb"}"#).await;
    s.fake.wait_for("A", |r| r.video_running == 1).await;
    send(&mut video, r#"{"t":"sub","id":"A","handle":1,"profile":"full"}"#).await;
    s.fake.wait_for("A", |r| r.video_starts == 2 && r.video_running == 1).await;
    send(&mut input, r#"{"t":"text","id":"A","text":"2"}"#).await;
    let r = s.fake.wait_for("A", |r| control_messages(&r.control).len() == 2).await;
    assert_eq!(r.control_starts, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn targets_recover_after_replugging() {
    let s = stack(vec![FakeDevice::new("A"), FakeDevice::new("B")]).await;
    s.sync.start(id("A"), ids(&["B"])).unwrap();
    until("ready", || s.sync.state().targets[0].status == SyncTargetStatus::Ok).await;
    s.fake.remove("B");
    until("offline", || s.sync.state().targets[0].status == SyncTargetStatus::Offline).await;
    s.fake.put(FakeDevice::new("B"));
    until("recovered", || s.sync.state().targets[0].status == SyncTargetStatus::Ok).await;
    s.control.key_action(&s.sync, &id("A"), KeyAction::Back).await.unwrap();
    s.fake.wait_for("B", |r| control_messages(&r.control).iter().filter(|m| m[0] == 4).count() == 2).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn screenshots_are_saved_as_png() {
    let s = stack(vec![FakeDevice::new("10.0.0.2:5555")]).await;
    let shot = s.control.screenshot(&id("10.0.0.2:5555")).await.unwrap();
    assert!(std::fs::read(&shot.path).unwrap().starts_with(b"\x89PNG"));
}

#[tokio::test(flavor = "multi_thread")]
async fn two_hundred_devices_stream_and_sync() {
    let names: Vec<String> = (0..200).map(|i| format!("D{i:03}")).collect();
    let s = stack(names.iter().map(|n| FakeDevice::new(n)).collect()).await;
    let mut ws = dial(&s.endpoint, "video").await;
    for (h, n) in names.iter().take(60).enumerate() {
        send(&mut ws, &format!(r#"{{"t":"sub","id":"{n}","handle":{h},"profile":"thumb"}}"#)).await;
    }
    let mut seen = std::collections::HashSet::new();
    let all = async {
        while seen.len() < 60 {
            if let Some(Ok(Message::Binary(b))) = ws.next().await
                && b[1] == 2
            {
                seen.insert(b[3]);
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(60), all).await.unwrap();
    assert_eq!(s.stream.stats().len(), 60);

    s.sync.start(id("D000"), names.iter().map(|n| id(n)).collect()).unwrap();
    for _ in 0..3000 {
        if s.sync.state().targets.iter().all(|t| t.status == SyncTargetStatus::Ok) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let t = std::time::Instant::now();
    s.control.key_action(&s.sync, &id("D000"), KeyAction::Home).await.unwrap();
    for n in &names {
        s.fake.wait_for(n, |r| control_messages(&r.control).len() == 2).await;
    }
    println!("fan-out to 200 fake devices observed within {:?}", t.elapsed());
}
