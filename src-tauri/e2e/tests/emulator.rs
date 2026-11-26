//! Full backend against real Android. Run with:
//! `cargo test -p angonan-e2e --test emulator -- --ignored --test-threads=1`
//!
//! Only emulators are touched. A physical phone takes part only when it is named:
//! `ANGONAN_E2E_SERIALS=serial1,serial2`. These tests open apps, rotate the screen
//! and overwrite the clipboard.
//!
//! Needs `node scripts/fetch-third-party.mjs` first.

use angonan_adb::{AdbConfig, AdbService};
use angonan_automation::{AutomationService, Ports, RunSpec, RunStatus, Source};
use angonan_batch::{BatchService, JobSpec, JobState, TaskStatus};
use angonan_control::{ControlHub, InputDriver, InputHandler, SyncManager, SyncTargetStatus, TextStatus};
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
    batch: Arc<BatchService>,
    automation: Arc<AutomationService>,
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
    tokio::spawn(server.watch_devices(bus.clone()));
    tokio::spawn(stream.clone().run());
    tokio::spawn(control.clone().run());
    tokio::spawn(sync.clone().run());
    let batch = BatchService::new(adb.port(), adb.clone(), bus.clone());
    let automation = AutomationService::new(
        Arc::new(SqliteDatabase::in_memory().unwrap()),
        Ports {
            bus: bus.clone(),
            input: Arc::new(InputDriver(control.clone())),
            adb: adb.port(),
            directory: adb.clone(),
            groups: None,
        },
    )
    .unwrap();
    tokio::spawn(automation.clone().run());
    let s =
        Stack { batch, automation, port: adb.port(), adb, control, sync, stream, endpoint, _shots: shots };
    for _ in 0..600 {
        let d = s.online();
        if !d.is_empty() && d.iter().all(|d| d.battery.is_some()) {
            for e in d.iter().filter(|d| d.transport == Transport::Emulator) {
                // Crashes of unrelated system apps would cover what is being tested.
                let _ = s.port.shell(&e.id, "settings put global hide_error_dialogs 1").await;
            }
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

impl Stack {
    async fn job(&self, spec: JobSpec, ids: &[DeviceId]) -> angonan_batch::Job {
        let job = self.batch.start(spec, ids.to_vec(), 8).unwrap();
        for _ in 0..1200 {
            let j = self.batch.list().into_iter().find(|j| j.id == job.id).unwrap();
            if j.state != JobState::Running {
                return j;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("job did not end");
    }

    async fn all_ok(&self, spec: JobSpec, ids: &[DeviceId]) {
        let j = self.job(spec, ids).await;
        assert!(j.tasks.iter().all(|t| t.status == TaskStatus::Ok), "{j:?}");
    }

    async fn run(&self, spec: RunSpec) -> angonan_automation::Run {
        let run = self.automation.start(spec).unwrap();
        for _ in 0..1200 {
            let r = self.automation.runs().into_iter().find(|r| r.id == run.id).unwrap();
            if r.status != RunStatus::Running {
                return r;
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        panic!("run did not end");
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn batch_jobs_work_on_android() {
    let s = stack().await;
    let ids: Vec<_> = s.online().into_iter().map(|d| d.id).collect();
    let package = || "id.angonan.testapp".to_owned();
    let apk = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../crates/testkit/fixtures/testapp.apk");
    let apk = apk.to_string_lossy().into_owned();
    s.all_ok(JobSpec::InstallApk { path: apk, grant: true }, &ids).await;
    s.all_ok(JobSpec::Launch { package: package() }, &ids).await;
    for id in &ids {
        s.until(id, FOCUS, "app in front", |o| o.contains("id.angonan.testapp")).await;
        let left = s.sh(id, "ls /data/local/tmp | grep -c 'angonan-.*apk'").await;
        assert_eq!(left.trim(), "0", "{id}: APK left behind");
    }
    s.all_ok(JobSpec::ForceStop { package: package() }, &ids).await;
    for id in &ids {
        s.until(id, FOCUS, "app closed", |o| !o.contains("id.angonan.testapp")).await;
    }
    s.all_ok(JobSpec::Uninstall { package: package() }, &ids).await;
    let j = s.job(JobSpec::Uninstall { package: package() }, &ids).await;
    assert!(j.tasks.iter().all(|t| t.status == TaskStatus::Failed), "already gone: {j:?}");
    let j = s.job(JobSpec::Launch { package: package() }, &ids).await;
    assert!(j.tasks.iter().all(|t| t.status == TaskStatus::Failed), "{j:?}");

    let dir = tempfile::tempdir().unwrap();
    let data: Vec<u8> = (0..3_000_000u32).map(|i| (i * 7) as u8).collect();
    let local = dir.path().join("uji file.bin");
    std::fs::write(&local, &data).unwrap();
    let local = local.to_string_lossy().into_owned();
    s.all_ok(JobSpec::Push { local, remote_dir: "/data/local/tmp".into() }, &ids).await;
    let back = dir.path().join("kembali");
    std::fs::create_dir(&back).unwrap();
    let local_dir = back.to_string_lossy().into_owned();
    s.all_ok(JobSpec::Pull { remote: "/data/local/tmp/uji file.bin".into(), local_dir }, &ids).await;
    for id in &ids {
        assert!(std::fs::read(back.join(id.as_str()).join("uji file.bin")).unwrap() == data);
        s.sh(id, "rm '/data/local/tmp/uji file.bin'").await;
    }
    let j = s.job(JobSpec::Shell { command: "getprop ro.build.version.sdk; exit 3".into() }, &ids).await;
    assert!(j.tasks.iter().all(|t| t.status == TaskStatus::Failed && !t.output.trim().is_empty()));
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn split_apps_install_on_android() {
    let s = stack().await;
    let ids: Vec<_> = s.online().into_iter().map(|d| d.id).collect();
    let package = "id.angonan.testsplit";
    let fixtures = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../crates/testkit/fixtures");
    let path = fixtures.join("testsplit.xapk").to_string_lossy().into_owned();
    // Twice: installing over an existing app must work too.
    for grant in [true, false] {
        s.all_ok(JobSpec::InstallApk { path: path.clone(), grant }, &ids).await;
    }
    for id in &ids {
        let abi = s.sh(id, "getprop ro.product.cpu.abi").await.trim().replace('-', "_");
        let installed = s.sh(id, &format!("dumpsys package {package} | grep splits=")).await;
        for split in [format!("config.{abi}"), "config.en".into(), "extra".into()] {
            assert!(installed.contains(&split), "{id}: {split}: {installed}");
        }
        assert!(!installed.contains("config.armeabi_v7a"), "{id}: {installed}");
        assert_eq!(installed.matches("hdpi").count(), 1, "{id}: {installed}");
        let obb = format!("/sdcard/Android/obb/{package}/main.1.{package}.obb");
        assert_eq!(s.sh(id, &format!("cat {obb} | wc -c")).await.trim(), "13000", "{id}");
        assert_eq!(s.sh(id, "ls /data/local/tmp | grep -c 'angonan-.*apk'").await.trim(), "0", "{id}");
    }
    s.all_ok(JobSpec::Uninstall { package: package.into() }, &ids).await;
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn wallpapers_are_set_on_android() {
    use angonan_batch::{WallpaperImage, WallpaperScreens};
    let s = stack().await;
    let ids: Vec<_> = s.online().into_iter().map(|d| d.id).collect();
    // 4×4 magenta; the phone scales it to the whole screen.
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAIAAAAmkwkpAAAAE0lEQVR4nGP8z/CfAQaY4Cy8HABkoAIG+eETuwAAAABJRU5ErkJggg==";
    let images = ids.iter().map(|id| WallpaperImage { device: id.clone(), png: png.into() }).collect();
    let job = s.batch.start_wallpaper(images, WallpaperScreens::Home, 8).unwrap();
    let mut done = None;
    for _ in 0..600 {
        let j = s.batch.list().into_iter().find(|j| j.id == job.id).unwrap();
        if j.state != JobState::Running {
            done = Some(j);
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let j = done.expect("wallpaper job did not end");
    assert!(j.tasks.iter().all(|t| t.status == TaskStatus::Ok), "{j:?}");
    for id in &ids {
        let sizes = s.batch.screen_sizes(vec![id.clone()]).await;
        assert_eq!(sizes.len(), 1, "{id}");
        s.sh(id, "input keyevent HOME").await;
        tokio::time::sleep(Duration::from_secs(2)).await;
        // Raw screencap: a header, then RGBA rows. The middle of an empty home screen.
        let raw = s.port.exec_out(id, "screencap").await.unwrap();
        let word = |i: usize| u32::from_le_bytes(raw[i..i + 4].try_into().unwrap()) as usize;
        let (w, h) = (word(0), word(4));
        let at = raw.len() - w * h * 4 + (h * 45 / 100 * w + w / 2) * 4;
        assert_eq!(raw[at..at + 3], [255, 0, 255], "{id}");
        assert_eq!(
            s.sh(id, "ls /data/local/tmp | grep -c 'angonan-wallpaper.png'").await.trim(),
            "0",
            "{id}"
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
#[ignore]
async fn scripts_and_macros_work_on_android() {
    let s = stack().await;
    let ids: Vec<_> = s.online().into_iter().map(|d| d.id).collect();
    let code = r#"
        launch('com.android.settings');
        wait(2500);
        swipe(0.5, 0.8, 0.5, 0.3, 300);
        wait(800);
        const focus = shell('dumpsys window | grep mCurrentFocus').output;
        if (!/ettings/.test(focus)) throw new Error('not in front: ' + focus);
        log(screenshot());
        key('home');
    "#;
    let spec = |source| RunSpec { source, targets: ids.clone(), loops: 1, speed: 1.0 };
    let run = s.run(spec(Source::Code { code: code.into() })).await;
    assert_eq!(run.status, RunStatus::Ok, "{run:?}");
    for id in &ids {
        s.until(id, FOCUS, "home", |o| o.to_lowercase().contains("launcher")).await;
        let shot = s.automation.run_log(run.id, id).remove(0);
        assert!(std::fs::read(shot).unwrap().starts_with(b"\x89PNG"));
    }

    // Record on the first device, replay on all.
    let first = &ids[0];
    s.automation.record_start(first.clone()).await.unwrap();
    let mut ws = s.dial("input").await;
    for (phase, y) in [("down", 0.9), ("move", 0.5), ("move", 0.2), ("up", 0.2)] {
        let m = format!(
            r#"{{"t":"touch","id":"{first}","phase":"{phase}","pointer":0,"p":{{"x":0.5,"y":{y}}}}}"#
        );
        send(&mut ws, &m).await;
        tokio::time::sleep(Duration::from_millis(80)).await;
    }
    s.control.key_action(&s.sync, first, KeyAction::Home).await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    s.automation.record_stop(Some("uji".into())).unwrap();
    let m = s.automation.macros().unwrap().remove(0);
    assert_eq!(m.steps, 5);
    for id in &ids {
        s.sh(id, "am start -a android.settings.SETTINGS").await;
        s.until(id, FOCUS, "settings", |o| o.contains("ettings")).await;
    }
    let run = s.run(spec(Source::Macro { id: m.id })).await;
    assert_eq!(run.status, RunStatus::Ok, "{run:?}");
    for id in &ids {
        s.until(id, FOCUS, "home after macro", |o| o.to_lowercase().contains("launcher")).await;
    }
}
