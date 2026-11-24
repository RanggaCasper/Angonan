//! Full backend against real Android. Run with:
//! `cargo test -p angonan-e2e --test emulator -- --ignored --test-threads=1`
//!
//! Only emulators are touched. A physical phone takes part only when it is named:
//! `ANGONAN_E2E_SERIALS=serial1,serial2`. These tests open apps, rotate the screen
//! and overwrite the clipboard.
//!
//! Needs `node scripts/fetch-third-party.mjs` first.

use angonan_adb::{AdbConfig, AdbService};
use angonan_control::{ControlHub, InputHandler, SyncManager, SyncTargetStatus, TextStatus};
use angonan_core::ports::{AdbPort, DeviceDirectory, RealtimeHandler};
use angonan_core::{Device, DeviceId, DeviceState, EventBus, KeyAction, SettingsStore, Transport};
use angonan_realtime::{RealtimeEndpoint, RealtimeServer};
use angonan_storage::SqliteDatabase;
use angonan_stream::{ScrcpyServer, StreamHub, StreamLifecycle, VideoHandler};
use bytes::Bytes;
use futures_util::{FutureExt, SinkExt, StreamExt};
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;

type Ws = tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>;

struct Stack {
    adb: Arc<AdbService>,
    port: Arc<dyn AdbPort>,
    control: Arc<ControlHub>,
    sync: Arc<SyncManager>,
    stream: Arc<StreamHub>,
    endpoint: RealtimeEndpoint,
    _shots: tempfile::TempDir,
}

async fn stack() -> Stack {
    let bin = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../third_party/bin");
    let jar = std::fs::read(bin.join("scrcpy-server.jar")).expect("run scripts/fetch-third-party.mjs");
    let adb_bin = bin.join(if cfg!(windows) { "adb.exe" } else { "adb" });
    let port = std::env::var("ANGONAN_E2E_ADB_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(5037);
    let bus = EventBus::new();
    let db = Arc::new(SqliteDatabase::in_memory().unwrap());
    let settings = Arc::new(SettingsStore::load(db, bus.clone()).unwrap());
    let adb = AdbService::new(AdbConfig { port, binary: Some(adb_bin) }, bus.clone());
    let server = ScrcpyServer::new(adb.port(), Bytes::from(jar));
    let stream = StreamHub::new(server.clone(), adb.clone(), settings, bus.clone());
    let shots = tempfile::tempdir().unwrap();
    let control = ControlHub::new(server.clone(), adb.clone(), adb.port(), bus.clone(), shots.path().into());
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
    let s = Stack { port: adb.port(), adb, control, sync, stream, endpoint, _shots: shots };
    for _ in 0..600 {
        let d = s.online();
        if !d.is_empty() && d.iter().all(|d| d.battery.is_some()) {
            return s;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("no online device: {:?}", s.adb.snapshot());
}

impl Stack {
    fn online(&self) -> Vec<Device> {
        let named = std::env::var("ANGONAN_E2E_SERIALS").unwrap_or_default();
        let named: Vec<_> = named.split(',').filter(|s| !s.is_empty()).collect();
        self.adb
            .list()
            .into_iter()
            .filter(|d| d.state == DeviceState::Online)
            .filter(|d| {
                if named.is_empty() {
                    d.transport == Transport::Emulator
                } else {
                    named.contains(&d.id.as_str())
                }
            })
            .collect()
    }
    async fn sh(&self, id: &DeviceId, cmd: &str) -> String {
        self.port.shell(id, cmd).await.unwrap().text()
    }
    async fn until(&self, id: &DeviceId, cmd: &str, what: &str, ok: impl Fn(&str) -> bool) -> String {
        let mut last = String::new();
        for _ in 0..60 {
            last = self.sh(id, cmd).await;
            if ok(&last) {
                return last;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        panic!("{id}: timeout: {what}; last: {last}");
    }
    async fn dial(&self, role: &str) -> Ws {
        let mut req = self.endpoint.url.as_str().into_client_request().unwrap();
        req.headers_mut().insert("origin", "http://test".parse().unwrap());
        let mut ws = tokio_tungstenite::connect_async(req).await.unwrap().0;
        send(&mut ws, &format!(r#"{{"token":"{}","role":"{role}"}}"#, self.endpoint.token)).await;
        ws
    }
}

/// The dump is removed first: a failed `uiautomator dump` must not look like an old screen.
const DUMP: &str = "rm -f /data/local/tmp/a.xml; uiautomator dump /data/local/tmp/a.xml >/dev/null 2>&1; cat /data/local/tmp/a.xml";

/// Centre in pixels of the first node whose XML contains `needle`.
fn find(dump: &str, needle: &str) -> Option<(f32, f32)> {
    let bounds = |node: &str| -> Option<[f32; 4]> {
        let b = node.split("bounds=\"").nth(1)?.split('"').next()?;
        let n: Vec<f32> = b.split(['[', ']', ',']).filter_map(|v| v.parse().ok()).collect();
        n.try_into().ok()
    };
    let mut nodes = dump.split("<node ").skip(1);
    let b = bounds(nodes.find(|n| n.contains(needle))?)?;
    Some(((b[0] + b[2]) / 2.0, (b[1] + b[3]) / 2.0))
}

impl Stack {
    /// Taps through the same socket the app uses.
    async fn tap(&self, ws: &mut Ws, id: &DeviceId, (x, y): (f32, f32)) {
        // Dialogs and bars make the dump root smaller than the display.
        let cur = self.sh(id, SIZE).await;
        let (w, h) = cur.trim().split_once('x').unwrap();
        let (x, y) = (x / w.parse::<f32>().unwrap(), y / h.parse::<f32>().unwrap());
        for phase in ["down", "up"] {
            send(
                ws,
                &format!(
                    r#"{{"t":"touch","id":"{id}","phase":"{phase}","pointer":0,"p":{{"x":{x},"y":{y}}}}}"#
                ),
            )
            .await;
            tokio::time::sleep(Duration::from_millis(60)).await;
        }
        tokio::time::sleep(Duration::from_millis(1500)).await;
    }
}

async fn send(ws: &mut Ws, s: &str) {
    ws.send(Message::Text(s.to_owned().into())).await.unwrap();
}

const SIZE: &str =
    "dumpsys window displays | grep -A1 'mDisplayId=0' | grep -o 'cur=[0-9x]*' | head -1 | cut -c5-";
const FOCUS: &str = "dumpsys window | grep mCurrentFocus";

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn lists_devices_with_details() {
    let s = stack().await;
    for d in s.online() {
        println!("{d:?}");
        assert!(d.model.is_some() && d.android_version.is_some());
        assert!(d.api_level.unwrap() >= 23);
        assert_eq!(s.port.shell(&d.id, "echo hi; false").await.unwrap().exit_code, 1);
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn streams_h264_in_both_profiles() {
    let s = stack().await;
    for d in s.online() {
        let mut ws = s.dial("video").await;
        for (profile, long) in [("thumb", 360u32), ("full", 1920)] {
            let t = Instant::now();
            send(&mut ws, &format!(r#"{{"t":"sub","id":"{}","handle":1,"profile":"{profile}"}}"#, d.id))
                .await;
            let (mut session, mut config, mut key) = (None, false, false);
            let got = tokio::time::timeout(Duration::from_secs(30), async {
                while let Some(Ok(m)) = ws.next().await {
                    let Message::Binary(b) = m else { continue };
                    match b[1] {
                        0 => {
                            let w = u32::from_be_bytes(b[12..16].try_into().unwrap());
                            let h = u32::from_be_bytes(b[16..20].try_into().unwrap());
                            // Ignore what is left of the previous profile.
                            let matches = (w.max(h) <= 360) == (long == 360);
                            session = matches.then_some((w, h));
                            (config, key) = (false, false);
                        }
                        1 => {
                            assert_eq!(&b[12..16], [0, 0, 0, 1], "Annex B");
                            config = true;
                        }
                        2 => key = true,
                        _ => {}
                    }
                    if session.is_some() && config && key {
                        return;
                    }
                }
            })
            .await;
            assert!(got.is_ok(), "{} {profile}: no video: {:?}", d.id, s.stream.stats());
            let (w, h) = session.unwrap();
            assert!(w.max(h) <= long);
            println!(
                "{} API {:?} {profile}: {w}x{h}, first keyframe after {:?}",
                d.id,
                d.api_level,
                t.elapsed()
            );
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn hidden_streams_stop_the_server_on_the_device() {
    let s = stack().await;
    let d = s.online().remove(0);
    let running =
        "cat /proc/*/cmdline 2>/dev/null | tr '\\0' ' ' | grep -o 'com.genymobile.scrcpy.[S]erver 5' | wc -l";
    let others = s.sh(&d.id, running).await;
    let mut ws = s.dial("video").await;
    send(&mut ws, &format!(r#"{{"t":"sub","id":"{}","handle":1,"profile":"thumb"}}"#, d.id)).await;
    for _ in 0..200 {
        if s.stream.stats().iter().any(|x| x.state == StreamLifecycle::Live) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_ne!(s.sh(&d.id, running).await, others);
    send(&mut ws, r#"{"t":"unsub","handle":1}"#).await;
    tokio::time::sleep(Duration::from_secs(8)).await;
    assert_eq!(s.stream.stats()[0].state, StreamLifecycle::Cold);
    assert_eq!(s.sh(&d.id, running).await, others, "server still running");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn touch_swipe_and_keys_act_on_the_device() {
    let s = stack().await;
    for d in s.online() {
        let id = &d.id;
        s.sh(id, "am force-stop com.android.settings; am start -a android.settings.SETTINGS").await;
        s.until(id, FOCUS, "settings open", |o| o.contains("ettings")).await;
        tokio::time::sleep(Duration::from_secs(2)).await;

        // As in the app, the screen is mirrored meanwhile. On some phones scrcpy's virtual
        // display is then listed before the real one, which once scaled every touch.
        let mut video = s.dial("video").await;
        send(&mut video, &format!(r#"{{"t":"sub","id":"{id}","handle":1,"profile":"full"}}"#)).await;
        let drain = tokio::spawn(async move { while let Some(Ok(_)) = video.next().await {} });
        tokio::time::sleep(Duration::from_secs(3)).await;
        let mut ws = s.dial("input").await;
        send(&mut ws, &format!(r#"{{"t":"open","id":"{id}"}}"#)).await;
        tokio::time::sleep(Duration::from_secs(3)).await;
        let before = s.until(id, DUMP, "dump", |o| o.contains("<node")).await;
        let touch = |phase: &str, y: f32| {
            format!(r#"{{"t":"touch","id":"{id}","phase":"{phase}","pointer":0,"p":{{"x":0.5,"y":{y}}}}}"#)
        };
        send(&mut ws, &touch("down", 0.8)).await;
        for i in 1..=10 {
            send(&mut ws, &touch("move", 0.8 - 0.05 * i as f32)).await;
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        send(&mut ws, &touch("up", 0.3)).await;
        let mut after =
            s.until(id, DUMP, "swipe changes the screen", |o| o.contains("<node") && o != before).await;
        // The list keeps gliding; positions are only valid once it rests.
        loop {
            tokio::time::sleep(Duration::from_secs(1)).await;
            let again = s.until(id, DUMP, "dump", |o| o.contains("<node")).await;
            let resting = again == after;
            after = again;
            if resting {
                break;
            }
        }

        // A tap on a row opens the page of that row, not of one above it.
        let cur = s.sh(id, SIZE).await;
        let height: f32 = cur.trim().split_once('x').unwrap().1.parse().unwrap();
        let (title, at) = after
            .split("<node ")
            .filter(|n| n.contains(":id/title\""))
            .filter_map(|n| {
                let title = n.split("text=\"").nth(1)?.split('"').next()?.to_owned();
                Some((title, find(&format!("<node {n}"), ":id/title\"")?))
            })
            .filter(|(t, (_, y))| !t.is_empty() && (0.3..0.85).contains(&(y / height)))
            .last()
            .expect("a settings row");
        s.tap(&mut ws, id, at).await;
        let page = s.until(id, DUMP, "page opens", |o| o.contains("<node") && o != after).await;
        let words: Vec<_> = title.split([' ', '&']).filter(|w| w.len() > 3).collect();
        println!("{id}: tapped \"{title}\" at {at:?} of {}", cur.trim());
        assert!(
            page.contains(&title) || words.iter().any(|w| page.contains(w)),
            "tapped \"{title}\" but another page opened: {page}"
        );
        drain.abort();
        s.control.key_action(&s.sync, id, KeyAction::Home).await.unwrap();
        s.until(id, FOCUS, "home", |o| o.to_lowercase().contains("launcher")).await;
        println!("{id} API {:?}: swipe and Home ok", d.api_level);
    }
}

/// Somebody may be using the phone: never tap or type into another app.
async fn in_front(s: &Stack, id: &DeviceId, app: &str) {
    let focus = s.sh(id, FOCUS).await;
    assert!(focus.contains(app), "{id}: {app} is not in front: {focus}");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn unicode_text_arrives_in_a_field() {
    let s = stack().await;
    for d in s.online() {
        let id = &d.id;
        // A phone may ask where to keep contacts, which is its owner's choice:
        // phones use the search field of Settings instead.
        let phone = d.transport != Transport::Emulator;
        let app = if phone { "ettings" } else { "ontact" };
        if phone {
            s.sh(id, "am force-stop com.android.settings; am start -a android.settings.SETTINGS").await;
        } else {
            s.sh(id, "am start -a android.intent.action.INSERT -t vnd.android.cursor.dir/contact").await;
        }
        tokio::time::sleep(Duration::from_secs(6)).await;
        let mut ws = s.dial("input").await;
        in_front(&s, id, app).await;
        let screen = s.until(id, DUMP, "editor", |o| o.contains("<node")).await;
        let first = if phone { "android:id/input\"" } else { "text=\"KEEP LOCAL\"" };
        // First run on Android 6 asks where to keep contacts.
        if let Some(at) = find(&screen, first).or(find(&screen, "text=\"Keep local\"")) {
            s.tap(&mut ws, id, at).await;
        }
        let screen =
            s.until(id, DUMP, "field", |o| find(o, "class=\"android.widget.EditText\"").is_some()).await;
        in_front(&s, id, app).await;
        s.tap(&mut ws, id, find(&screen, "class=\"android.widget.EditText\"").unwrap()).await;
        in_front(&s, id, app).await;
        let api = d.api_level.unwrap();
        let text = if api >= 24 { "Halo 🙂 dunia é" } else { "Halo dunia" };
        let r = s.control.type_text(vec![id.clone()], text.into()).await.unwrap();
        println!("{id} API {api}: {r:?}");
        assert_eq!(r[0].status, TextStatus::Sent);
        // uiautomator writes supplementary characters as entities.
        let want = if api >= 24 { "dunia é" } else { "Halo dunia" };
        let o = s.until(id, DUMP, "text in field", |o| o.contains("Halo") && o.contains(want)).await;
        assert!(api < 24 || o.contains("🙂") || o.contains("&#128578;"), "emoji missing");
        if api < 24 {
            let r = s.control.type_text(vec![id.clone()], "é🙂".into()).await.unwrap();
            assert_eq!(r[0].status, TextStatus::ManualPaste);
        }
        s.sh(id, "am force-stop com.android.contacts; am force-stop com.google.android.contacts").await;
        s.control.key_action(&s.sync, id, KeyAction::Home).await.unwrap();
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn sync_fans_out_to_other_devices() {
    let s = stack().await;
    let all = s.online();
    if all.len() < 2 {
        println!("skipped: needs two devices");
        return;
    }
    for d in &all {
        s.sh(&d.id, "am force-stop com.android.settings; am start -a android.settings.SETTINGS").await;
        s.until(&d.id, FOCUS, "settings", |o| o.contains("ettings")).await;
    }
    let ids: Vec<_> = all.iter().map(|d| d.id.clone()).collect();
    s.sync.start(ids[0].clone(), ids.clone()).unwrap();
    for _ in 0..300 {
        if s.sync.state().targets.iter().all(|t| t.status == SyncTargetStatus::Ok) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    println!("{:?}", s.sync.state());
    s.control.key_action(&s.sync, &ids[0], KeyAction::Home).await.unwrap();
    for id in &ids {
        s.until(id, FOCUS, "home", |o| o.to_lowercase().contains("launcher")).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn screenshot_and_rotation() {
    let s = stack().await;
    for d in s.online() {
        let shot = s.control.screenshot(&d.id).await.unwrap();
        let png = std::fs::read(&shot.path).unwrap();
        assert!(png.starts_with(b"\x89PNG") && png.len() > 1000, "{} bytes", png.len());
        s.sh(&d.id, "am force-stop com.android.settings; am start -a android.settings.SETTINGS").await;
        s.until(&d.id, FOCUS, "settings", |o| o.contains("ettings")).await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        let keep = s
            .sh(&d.id, "settings get system accelerometer_rotation; settings get system user_rotation")
            .await;
        let keep: Vec<_> = keep.split_whitespace().map(str::to_owned).collect();
        let outcome = AssertUnwindSafe(async {
            // With auto-rotate on, Android 6 turns back to the sensor orientation at once.
            s.sh(&d.id, "settings put system accelerometer_rotation 0").await;
            tokio::time::sleep(Duration::from_secs(1)).await;
            let before = s.sh(&d.id, SIZE).await;
            s.control.rotate(&s.sync, &d.id).await.unwrap();
            s.until(&d.id, SIZE, "rotated", |o| o != before).await;
            s.control.rotate(&s.sync, &d.id).await.unwrap();
            s.until(&d.id, SIZE, "rotated back", |o| o == before).await;
        })
        .catch_unwind()
        .await;
        s.sh(
            &d.id,
            &format!(
                "settings put system user_rotation {}; settings put system accelerometer_rotation {}",
                keep[1], keep[0]
            ),
        )
        .await;
        s.control.key_action(&s.sync, &d.id, KeyAction::Home).await.unwrap();
        outcome.expect("rotation");
        println!("{}: screenshot {} bytes, rotation ok", d.id, png.len());
    }
}
