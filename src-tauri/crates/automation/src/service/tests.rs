use super::*;
use angonan_core::ports::{BoxedDuplex, Progress, ShellOutput};
use angonan_core::{
    Device, DeviceState, InputAction, InputObserved, KeyAction, Point01, TouchPhase, Transport,
};
use angonan_storage::SqliteDatabase;
use async_trait::async_trait;
use std::path::{Path, PathBuf};
use std::time::Instant;

#[derive(Default)]
struct Phones {
    done: Mutex<Vec<(String, InputAction)>>,
    released: Mutex<Vec<String>>,
    shell: Mutex<Vec<String>>,
}

#[async_trait]
impl InputPort for Phones {
    async fn prepare(&self, id: &DeviceId) -> AppResult<()> {
        if id.as_str() == "GONE" { Err(AppError::DeviceNotFound { id: id.clone() }) } else { Ok(()) }
    }
    async fn perform(&self, id: &DeviceId, action: &InputAction) -> AppResult<()> {
        self.done.lock().unwrap().push((id.0.clone(), action.clone()));
        Ok(())
    }
    fn release(&self, id: &DeviceId) {
        self.released.lock().unwrap().push(id.0.clone());
    }
    async fn screenshot(&self, _: &DeviceId) -> AppResult<PathBuf> {
        Ok("C:/shot.png".into())
    }
}

impl DeviceDirectory for Phones {
    fn list(&self) -> Vec<Device> {
        vec![]
    }
    fn get(&self, id: &DeviceId) -> Option<Device> {
        (id.as_str() != "GONE").then(|| Device {
            id: id.clone(),
            model: Some("M".into()),
            manufacturer: None,
            android_version: Some("14".into()),
            api_level: Some(34),
            sims: Vec::new(),
            battery: None,
            state: DeviceState::Online,
            transport: Transport::Usb,
        })
    }
}

#[async_trait]
impl AdbPort for Phones {
    async fn shell(&self, _: &DeviceId, c: &str) -> AppResult<ShellOutput> {
        self.shell.lock().unwrap().push(c.into());
        let out = if c.contains("resolve-activity") { "com.app/.Main\n" } else { "hasil\n" };
        Ok(ShellOutput { output: out.into(), exit_code: if c == "false" { 1 } else { 0 } })
    }
    async fn shell_within(&self, id: &DeviceId, c: &str, _: Duration) -> AppResult<ShellOutput> {
        self.shell(id, c).await
    }
    async fn exec_out(&self, _: &DeviceId, _: &str) -> AppResult<Vec<u8>> {
        Ok(vec![])
    }
    async fn push(&self, _: &DeviceId, _: &[u8], _: &str, _: u32) -> AppResult<()> {
        Ok(())
    }
    async fn push_file(&self, _: &DeviceId, _: &Path, _: &str, _: Progress) -> AppResult<()> {
        Ok(())
    }
    async fn pull_file(&self, _: &DeviceId, _: &str, _: &Path, _: Progress) -> AppResult<()> {
        Ok(())
    }
    async fn open(&self, _: &DeviceId, _: &str) -> AppResult<BoxedDuplex> {
        Err(AppError::internal("no"))
    }
}

struct Groups;
impl GroupDirectory for Groups {
    fn members(&self, group: u32) -> AppResult<Option<Vec<DeviceId>>> {
        Ok((group == 1).then(|| vec![DeviceId::new("A"), DeviceId::new("B")]))
    }
}

struct Rig {
    svc: Arc<AutomationService>,
    phones: Arc<Phones>,
    bus: EventBus,
    db: Arc<SqliteDatabase>,
}

fn rig() -> Rig {
    let (phones, bus) = (Arc::new(Phones::default()), EventBus::new());
    let db = Arc::new(SqliteDatabase::in_memory().unwrap());
    let svc = service(&phones, &bus, &db, true);
    Rig { svc, phones, bus, db }
}

fn service(
    phones: &Arc<Phones>,
    bus: &EventBus,
    db: &Arc<SqliteDatabase>,
    groups: bool,
) -> Arc<AutomationService> {
    let ports = Ports {
        bus: bus.clone(),
        input: phones.clone(),
        adb: phones.clone(),
        directory: phones.clone(),
        groups: groups.then(|| Arc::new(Groups) as Arc<dyn GroupDirectory>),
    };
    AutomationService::new(db.clone(), ports).unwrap()
}

fn ids(v: &[&str]) -> Vec<DeviceId> {
    v.iter().map(|s| DeviceId::new(*s)).collect()
}

impl Rig {
    fn actions(&self, id: &str) -> Vec<InputAction> {
        self.phones.done.lock().unwrap().iter().filter(|(d, _)| d == id).map(|(_, a)| a.clone()).collect()
    }
    async fn ended(&self, run: u32) -> Run {
        for _ in 0..1000 {
            let r = self.svc.runs().into_iter().find(|r| r.id == run).unwrap();
            if r.status != RunStatus::Running {
                return r;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("run did not end");
    }
    async fn script(&self, code: &str, targets: &[&str]) -> Run {
        let spec = RunSpec {
            source: Source::Code { code: code.into() },
            targets: ids(targets),
            loops: 1,
            speed: 1.0,
        };
        let run = self.svc.start(spec).unwrap();
        self.ended(run.id).await
    }
    fn macro_(&self, pauses: &[u32]) -> u32 {
        let steps: Vec<_> = pauses
            .iter()
            .map(|ms| MacroStep { delay_ms: *ms, action: InputAction::Nav { action: KeyAction::Home } })
            .collect();
        self.svc.store.add_macro("M", &steps).unwrap();
        self.svc.macros().unwrap().last().unwrap().id
    }
    fn schedule(&self, timing: Timing, audience: Audience, source: Source) -> ScheduleSpec {
        ScheduleSpec { name: "Pagi".into(), enabled: true, source, audience, timing, loops: 1 }
    }
}

#[tokio::test]
async fn records_saves_and_replays_on_many_devices() {
    let r = rig();
    tokio::spawn(r.svc.clone().run());
    tokio::task::yield_now().await;
    r.svc.record_start(DeviceId::new("A")).await.unwrap();
    let p = Point01 { x: 0.5, y: 0.25 };
    for phase in [TouchPhase::Down, TouchPhase::Up] {
        r.bus.publish(InputObserved {
            id: DeviceId::new("A"),
            action: InputAction::Touch { phase, pointer: 0, p },
        });
        tokio::time::sleep(Duration::from_millis(60)).await;
    }
    assert!(r.svc.record_stop(Some("  ".into())).is_err());
    assert!(r.svc.recorder_state().device.is_some(), "a bad name keeps the recording");
    r.svc.record_stop(Some("Buka".into())).unwrap();
    let m = r.svc.macros().unwrap().remove(0);
    assert_eq!((m.name.as_str(), m.steps), ("Buka", 2));

    let spec = RunSpec {
        source: Source::Macro { id: m.id },
        targets: ids(&["B", "C", "B", "GONE"]),
        loops: 3,
        speed: 2.0,
    };
    let run = r.svc.start(spec).unwrap();
    let run = r.ended(run.id).await;
    let by = |id: &str| run.devices.iter().find(|d| d.device.as_str() == id).unwrap();
    assert_eq!(run.devices.len(), 3);
    assert_eq!((by("B").status, by("B").loops_done), (RunStatus::Ok, 3));
    assert_eq!(by("GONE").status, RunStatus::Failed);
    assert_eq!(run.status, RunStatus::Failed);
    for id in ["B", "C"] {
        assert_eq!(r.actions(id).len(), 6);
    }
    r.svc.rename_macro(m.id, "Baru").unwrap();
    r.svc.remove_macro(m.id).unwrap();
    assert!(r.svc.macros().unwrap().is_empty());
}

#[tokio::test]
async fn pauses_do_not_add_up() {
    let r = rig();
    let id = r.macro_(&[20; 50]);
    let t = Instant::now();
    let spec = RunSpec { source: Source::Macro { id }, targets: ids(&["A"]), loops: 1, speed: 1.0 };
    let run = r.svc.start(spec).unwrap();
    r.ended(run.id).await;
    // 1000 ms of pauses plus 100 ms after the loop. Sleeping each pause would take ~1600 ms on Windows.
    assert!(t.elapsed() < Duration::from_millis(1450), "{:?}", t.elapsed());
}

#[tokio::test]
async fn cancelling_stops_macros_and_lifts_fingers() {
    let r = rig();
    let id = r.macro_(&[0, 60_000]);
    let spec = RunSpec { source: Source::Macro { id }, targets: ids(&["A"]), loops: 9, speed: 1.0 };
    let run = r.svc.start(spec).unwrap();
    tokio::time::sleep(Duration::from_millis(80)).await;
    r.svc.cancel(run.id).unwrap();
    assert_eq!(r.ended(run.id).await.status, RunStatus::Cancelled);
    assert!(r.phones.released.lock().unwrap().contains(&"A".to_owned()));
    assert!(r.svc.cancel(run.id).is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn scripts_can_use_the_whole_api() {
    let r = rig();
    let code = r#"
        launch('com.app');
        tap(0.5, 0.25, 1);
        swipe(0.5, 0.8, 0.5, 0.2, 60);
        text('abc');
        text('é🙂');
        key('home'); key('enter'); key(82);
        wait(5);
        const s = shell('getprop x');
        log('keluar', s.exitCode, s.output.trim(), screenshot(), { a: 1 });
        log(device.id, device.model, device.api, device.loop);
        if (shell('false').exitCode !== 1) throw new Error('exit code');
    "#;
    let run = r.script(code, &["A"]).await;
    assert_eq!(run.status, RunStatus::Ok, "{run:?}");
    let log = r.svc.run_log(run.id, &DeviceId::new("A"));
    assert_eq!(log, ["keluar 0 hasil C:/shot.png {\"a\":1}", "A M 34 1"]);
    let a = r.actions("A");
    assert!(a.contains(&InputAction::Text { text: "abc".into() }));
    assert!(a.contains(&InputAction::Paste { text: "é🙂".into() }));
    assert!(a.contains(&InputAction::Nav { action: KeyAction::Home }));
    let moves = a.iter().filter(|x| matches!(x, InputAction::Touch { phase: TouchPhase::Move, .. })).count();
    assert!(moves >= 2, "{moves}");
    assert!(r.phones.shell.lock().unwrap().iter().any(|c| c == "am start -n 'com.app/.Main'"));
}

#[tokio::test(flavor = "multi_thread")]
async fn scripts_have_no_way_out_of_the_sandbox() {
    let r = rig();
    let code = r#"
        const names = ['require', 'process', 'fetch', 'XMLHttpRequest', 'WebSocket', 'std', 'os', 'Deno', 'Bun', '__call', 'console', 'setTimeout', 'print'];
        const found = names.filter((n) => typeof globalThis[n] !== 'undefined');
        if (found.length) throw new Error('found ' + found);
        let denied = false;
        try { tap = () => 1 } catch { denied = true }
        if (!denied) throw new Error('API can be replaced');
        log('aman');
    "#;
    let run = r.script(code, &["A"]).await;
    assert_eq!(run.status, RunStatus::Ok, "{run:?}");
    let run = r.script("import('fs').then(() => log('keluar'))", &["A"]).await;
    assert!(r.svc.run_log(run.id, &DeviceId::new("A")).is_empty());
}

#[tokio::test(flavor = "multi_thread")]
async fn script_errors_are_reported_per_device() {
    let r = rig();
    for (code, want) in [
        ("tap(2, 0)", "0 to 1"),
        ("tap('x', 0)", "number"),
        ("launch('a; rm -rf /')", "package"),
        ("key('nope')", "unknown key"),
        ("let x = ;", "unexpected token"),
        ("throw new Error('gagal sendiri')", "gagal sendiri"),
        ("const a = []; for (;;) a.push(new Array(1e5).fill(1))", "memory"),
        ("const f = () => f() + 1; f()", "stack"),
    ] {
        let run = r.script(code, &["A"]).await;
        let e = run.devices[0].error.clone().unwrap_or_default();
        assert!(run.status == RunStatus::Failed && e.contains(want), "{code}: {e}");
    }
    let run = r.script("if (device.id === 'B') throw new Error('x'); log('ok')", &["A", "B"]).await;
    assert_eq!(run.devices.iter().map(|d| d.status).collect::<Vec<_>>(), [RunStatus::Ok, RunStatus::Failed]);
}

#[tokio::test(flavor = "multi_thread")]
async fn endless_scripts_can_be_cancelled() {
    let r = rig();
    for code in ["for (;;) wait(10)", "for (;;) {}", "wait(1e7)", "for (;;) { try { wait(5) } catch {} }"] {
        let spec = RunSpec {
            source: Source::Code { code: code.into() },
            targets: ids(&["A"]),
            loops: 1,
            speed: 1.0,
        };
        let run = r.svc.start(spec).unwrap();
        tokio::time::sleep(Duration::from_millis(150)).await;
        let t = Instant::now();
        r.svc.cancel(run.id).unwrap();
        assert_eq!(r.ended(run.id).await.status, RunStatus::Cancelled, "{code}");
        assert!(t.elapsed() < Duration::from_secs(2), "{code}: {:?}", t.elapsed());
    }
}

#[tokio::test]
async fn schedules_start_once_on_their_group() {
    let r = rig();
    let source = Source::Macro { id: r.macro_(&[0]) };
    let soon = now_ms() + 5_000.0;
    let spec = r.schedule(Timing::Once { at: soon }, Audience::Group { id: 1 }, source);
    r.svc.save_schedule(None, spec).unwrap();
    r.svc.tick(soon - 1.0).unwrap();
    assert!(r.svc.runs().is_empty());
    r.svc.tick(soon + 10.0).unwrap();
    r.svc.tick(soon + 1_010.0).unwrap();
    let runs = r.svc.runs();
    assert_eq!(runs.len(), 1);
    assert_eq!(runs[0].devices.len(), 2);
    let s = r.svc.schedules().unwrap().remove(0);
    assert_eq!((s.last_result, s.next_at), (Some(ScheduleResult::Started), None));
}

#[tokio::test]
async fn cron_repeats_and_skips_while_busy() {
    let r = rig();
    let source = Source::Macro { id: r.macro_(&[0, 60_000]) };
    let timing = Timing::Cron { expression: "* * * * *".into() };
    let spec = r.schedule(timing, Audience::Devices { ids: ids(&["A"]) }, source);
    r.svc.save_schedule(None, spec).unwrap();
    let start = now_ms();
    r.svc.tick(start).unwrap();
    let first = r.svc.schedules().unwrap()[0].next_at.unwrap();
    r.svc.tick(first + 100.0).unwrap();
    assert_eq!(r.svc.runs().len(), 1);
    r.svc.tick(first + 60_100.0).unwrap();
    assert_eq!(r.svc.runs().len(), 1);
    assert_eq!(r.svc.schedules().unwrap()[0].last_result, Some(ScheduleResult::Skipped));
    // The computer slept for an hour: not started late.
    r.svc.tick(first + 3_600_000.0 + 90_000.0).unwrap();
    assert_eq!(r.svc.schedules().unwrap()[0].last_result, Some(ScheduleResult::Missed));
}

#[tokio::test]
async fn one_time_schedules_missed_while_closed_do_not_start_late() {
    let r = rig();
    let source = Source::Macro { id: r.macro_(&[0]) };
    let past = now_ms() - 600_000.0;
    let spec = r.schedule(Timing::Once { at: past }, Audience::Devices { ids: ids(&["A"]) }, source);
    assert!(r.svc.save_schedule(None, spec.clone()).is_err(), "the past cannot be scheduled");
    r.svc.store.save_schedule(None, &spec).unwrap();
    let again = service(&r.phones, &r.bus, &r.db, true);
    again.tick(now_ms()).unwrap();
    assert!(again.runs().is_empty());
    assert_eq!(again.schedules().unwrap()[0].last_result, Some(ScheduleResult::Missed));
}

#[tokio::test]
async fn schedules_protect_what_they_use_and_survive_missing_groups() {
    let r = rig();
    let id = r.macro_(&[0]);
    let soon = now_ms() + 5_000.0;
    let spec = r.schedule(Timing::Once { at: soon }, Audience::Group { id: 99 }, Source::Macro { id });
    r.svc.save_schedule(None, spec.clone()).unwrap();
    assert!(r.svc.remove_macro(id).is_err());
    r.svc.tick(soon + 1.0).unwrap();
    let s = r.svc.schedules().unwrap().remove(0);
    assert_eq!(s.last_result, Some(ScheduleResult::Failed));
    r.svc.remove_schedule(s.id).unwrap();
    r.svc.remove_macro(id).unwrap();
    let bad = r.schedule(Timing::Once { at: soon }, Audience::Group { id: 1 }, Source::Macro { id: 404 });
    assert!(r.svc.save_schedule(None, bad).is_err());

    // Without the groups module only device lists work.
    let alone = service(&r.phones, &r.bus, &r.db, false);
    let id = r.macro_(&[0]);
    let spec = ScheduleSpec { source: Source::Macro { id }, ..spec };
    assert!(matches!(alone.save_schedule(None, spec), Err(AppError::ModuleDisabled { .. })));
}
