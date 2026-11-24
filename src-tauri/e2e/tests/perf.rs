//! Backend latency against fake phones (simulation; no USB, no real encoders):
//! `cargo test --release -p angonan-e2e --test perf -- --ignored --nocapture`

use angonan_adb::{AdbConfig, AdbService};
use angonan_control::{ControlHub, InputHandler, SyncManager, SyncTargetStatus};
use angonan_core::ports::{DeviceDirectory, RealtimeHandler};
use angonan_core::{DeviceId, EventBus, SettingsStore};
use angonan_realtime::RealtimeServer;
use angonan_storage::SqliteDatabase;
use angonan_stream::{ScrcpyServer, StreamHub, VideoHandler};
use angonan_testkit::{Clip, FakeAdb, FakeDevice};
use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

fn now_us() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_micros() as u64
}

fn percentiles(mut v: Vec<f64>) -> (f64, f64, f64) {
    v.sort_by(f64::total_cmp);
    let at = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
    (at(0.5), at(0.95), at(1.0))
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn latency() {
    for (devices, visible) in [(20usize, 20usize), (60, 60), (200, 60), (200, 200)] {
        run(devices, visible).await;
    }
}

async fn run(devices: usize, visible: usize) {
    let names: Vec<String> = (0..devices).map(|i| format!("D{i:03}")).collect();
    let clip = Clip::from_annexb(include_bytes!("../../crates/testkit/fixtures/thumb.h264"));
    let fake = FakeAdb::start_on("127.0.0.1:0", names.iter().map(|n| FakeDevice::new(n)), clip).await;
    let bus = EventBus::new();
    let db = Arc::new(SqliteDatabase::in_memory().unwrap());
    let settings = Arc::new(SettingsStore::load(db, bus.clone()).unwrap());
    let adb = AdbService::new(AdbConfig { port: fake.port(), binary: None }, bus.clone());
    let server = ScrcpyServer::new(adb.port(), Bytes::from_static(b"JAR"));
    let stream = StreamHub::new(server.clone(), adb.clone(), settings, bus.clone());
    let control = ControlHub::new(server.clone(), adb.clone(), adb.port(), bus.clone(), std::env::temp_dir());
    let sync = SyncManager::new(control.clone());
    let handlers: Vec<Arc<dyn RealtimeHandler>> =
        vec![Arc::new(VideoHandler(stream.clone())), InputHandler::new(control.clone(), sync.clone())];
    let rt = RealtimeServer::bind(vec!["http://test".into()], handlers).await.unwrap();
    let endpoint = rt.endpoint();
    let mut tasks = vec![
        tokio::spawn(rt.run()),
        tokio::spawn(adb.clone().run()),
        tokio::spawn(stream.clone().run()),
        tokio::spawn(control.clone().run()),
        tokio::spawn(sync.clone().run()),
    ];
    let dial = |role: &'static str| {
        let e = endpoint.clone();
        async move {
            let mut req = e.url.as_str().into_client_request().unwrap();
            req.headers_mut().insert("origin", "http://test".parse().unwrap());
            let mut ws = tokio_tungstenite::connect_async(req).await.unwrap().0;
            let hello = format!(r#"{{"token":"{}","role":"{role}"}}"#, e.token);
            ws.send(Message::Text(hello.into())).await.unwrap();
            ws
        }
    };
    while adb.list().iter().filter(|d| d.battery.is_some()).count() < devices {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // Video: three sockets, like three decoder workers.
    let started = Instant::now();
    let mut readers = Vec::new();
    for w in 0..3usize {
        let mut ws = dial("video").await;
        for (h, n) in names.iter().take(visible).enumerate().filter(|(h, _)| h % 3 == w) {
            let sub = format!(r#"{{"t":"sub","id":"{n}","handle":{h},"profile":"thumb"}}"#);
            ws.send(Message::Text(sub.into())).await.unwrap();
        }
        readers.push(tokio::spawn(async move {
            let mut first = std::collections::HashMap::new();
            let mut lat = Vec::new();
            let end = Instant::now() + Duration::from_secs(14);
            while let Ok(Some(Ok(m))) = tokio::time::timeout_at(end.into(), ws.next()).await {
                let Message::Binary(b) = m else { continue };
                if b[1] < 2 {
                    continue;
                }
                first.entry(u16::from_be_bytes([b[2], b[3]])).or_insert_with(|| started.elapsed());
                // Skip the start phase.
                if started.elapsed() > Duration::from_secs(6) {
                    let pts = u64::from_be_bytes(b[4..12].try_into().unwrap());
                    lat.push(now_us().saturating_sub(pts) as f64 / 1000.0);
                }
            }
            (first, lat)
        }));
    }
    let (mut all_first, mut lat) = (Vec::new(), Vec::new());
    for r in readers {
        let (f, l) = r.await.unwrap();
        all_first.extend(f.into_values().map(|d| d.as_secs_f64()));
        lat.extend(l);
    }
    let fps = lat.len() as f64 / 8.0 / visible as f64;
    let (p50, p95, max) = percentiles(lat);
    let slowest = all_first.iter().cloned().fold(0.0, f64::max);
    println!(
        "{devices} devices, {visible} visible: {}/{visible} started, last after {slowest:.1} s; {fps:.1} fps each; \
         video p50 {p50:.2} ms p95 {p95:.2} ms max {max:.0} ms",
        all_first.len()
    );

    // Fan-out: from the input socket to the last fake phone.
    sync.start(DeviceId::new("D000"), names.iter().map(DeviceId::new).collect()).unwrap();
    while !sync.state().targets.iter().all(|t| t.status == SyncTargetStatus::Ok) {
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    let mut ws = dial("input").await;
    let mut fan = Vec::new();
    for round in 1..=30usize {
        let t = Instant::now();
        let key = r#"{"t":"key","id":"D000","phase":"down","keycode":3,"meta":0}"#;
        ws.send(Message::Text(key.into())).await.unwrap();
        while !fake.all_received(round * 14) {
            // Sleeping would measure the 15.6 ms Windows timer instead.
            tokio::task::yield_now().await;
        }
        fan.push(t.elapsed().as_secs_f64() * 1000.0);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let (p50, p95, max) = percentiles(fan);
    println!("  fan-out to all {devices}: p50 {p50:.2} ms p95 {p95:.2} ms max {max:.1} ms");
    tasks.drain(..).for_each(|t| t.abort());
}
