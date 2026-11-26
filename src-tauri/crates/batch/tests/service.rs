use angonan_adb::{AdbConfig, AdbService};
use angonan_batch::{BatchService, Job, JobSpec, JobState, JobUpdate, TaskStatus};
use angonan_core::ports::DeviceDirectory;
use angonan_core::{AppError, DeviceId, EventBus};
use angonan_testkit::{FakeAdb, FakeDevice};
use std::sync::Arc;
use std::time::Duration;

struct Rig {
    fake: FakeAdb,
    batch: Arc<BatchService>,
    bus: EventBus,
    dir: tempfile::TempDir,
}

async fn rig(devices: Vec<FakeDevice>) -> Rig {
    let count = devices.len();
    let fake = FakeAdb::start(devices).await;
    let bus = EventBus::new();
    let adb = AdbService::new(AdbConfig { port: fake.port(), binary: None }, bus.clone());
    tokio::spawn(adb.clone().run());
    for _ in 0..200 {
        if adb
            .list()
            .iter()
            .filter(|d| d.battery.is_some() || d.state != angonan_core::DeviceState::Online)
            .count()
            == count
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let batch = BatchService::new(adb.port(), adb, bus.clone());
    Rig { fake, batch, bus, dir: tempfile::tempdir().unwrap() }
}

fn ids(v: &[&str]) -> Vec<DeviceId> {
    v.iter().map(|s| DeviceId::new(*s)).collect()
}

impl Rig {
    async fn finish(&self, job: Job) -> Job {
        for _ in 0..500 {
            let j = self.batch.list().into_iter().find(|j| j.id == job.id).unwrap();
            if j.state != JobState::Running {
                return j;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("job did not end");
    }
    async fn run(&self, spec: JobSpec, targets: &[&str]) -> Job {
        let job = self.batch.start(spec, ids(targets), 4).unwrap();
        self.finish(job).await
    }
    fn file(&self, name: &str, size: usize) -> String {
        let p = self.dir.path().join(name);
        std::fs::write(&p, vec![7u8; size]).unwrap();
        p.to_string_lossy().into_owned()
    }
}

fn statuses(j: &Job) -> Vec<TaskStatus> {
    j.tasks.iter().map(|t| t.status).collect()
}

#[tokio::test]
async fn one_result_per_device_and_one_failure_does_not_stop_the_rest() {
    let mut locked = FakeDevice::new("L");
    locked.state = "unauthorized".into();
    let r = rig(vec![FakeDevice::new("A"), locked, FakeDevice::new("B")]).await;
    let j = r.run(JobSpec::Shell { command: "echo hi".into() }, &["A", "L", "GONE", "B", "A"]).await;
    assert_eq!(statuses(&j), [TaskStatus::Ok, TaskStatus::Failed, TaskStatus::Failed, TaskStatus::Ok]);
    assert!(j.tasks[0].output.contains("ran: echo hi"));
    assert!(matches!(j.tasks[1].error, Some(AppError::Unauthorized { .. })));
    assert!(matches!(j.tasks[2].error, Some(AppError::DeviceNotFound { .. })));
    assert_eq!(j.state, JobState::Done);
    let j = r.run(JobSpec::Shell { command: "false".into() }, &["A"]).await;
    assert_eq!(statuses(&j), [TaskStatus::Failed]);
}

#[tokio::test]
async fn installs_reports_reasons_and_cleans_up() {
    let mut old = FakeDevice::new("OLD");
    (old.api, old.shell_v2) = (23, false);
    let r = rig(vec![FakeDevice::new("A"), old]).await;
    let apk = r.file("my app's.apk", 200_000);
    let mut updates = r.bus.subscribe::<JobUpdate>();
    let j = r.run(JobSpec::InstallApk { path: apk, grant: true }, &["A", "OLD"]).await;
    assert_eq!(statuses(&j), [TaskStatus::Ok, TaskStatus::Ok], "{j:?}");
    for d in ["A", "OLD"] {
        let rec = r.fake.recorded(d);
        assert!(rec.shell.iter().any(|c| c.contains("pm install -r -g /data/local/tmp/angonan-")));
        assert!(rec.shell.iter().any(|c| c.contains("rm -f /data/local/tmp/angonan-")));
        assert!(!rec.shell.iter().any(|c| c.contains("app's")), "local names stay local");
        assert_eq!(rec.pushed.values().next().unwrap().len(), 200_000);
    }
    let mut best = 0;
    while let Ok(u) = updates.try_recv() {
        best = best.max(u.task.and_then(|t| t.progress).unwrap_or(0));
    }
    assert_eq!(best, 100);

    let j = r.run(JobSpec::Uninstall { package: "com.missing".into() }, &["A"]).await;
    assert!(j.tasks[0].error.as_ref().unwrap().to_string().contains("DELETE_FAILED"));
    let j = r.run(JobSpec::Uninstall { package: "com.app".into() }, &["A"]).await;
    assert_eq!(statuses(&j), [TaskStatus::Ok]);
}

const SPLITS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../testkit/fixtures/testsplit.xapk");

#[tokio::test]
async fn installs_the_splits_each_phone_needs() {
    let (mut old, mut pc, mut full) =
        (FakeDevice::new("OLD"), FakeDevice::new("PC"), FakeDevice::new("FULL"));
    (old.api, old.shell_v2, old.abis) = (23, false, "armeabi-v7a".into());
    pc.abis = "riscv64".into();
    full.model = "Full Phone".into();
    let r = rig(vec![FakeDevice::new("A"), old, pc, full]).await;
    let mut updates = r.bus.subscribe::<JobUpdate>();
    let spec = JobSpec::InstallApk { path: SPLITS.into(), grant: true };
    let j = r.run(spec, &["A", "OLD", "PC", "FULL"]).await;
    use TaskStatus::{Failed, Ok};
    assert_eq!(statuses(&j), [Ok, Ok, Failed, Failed], "{j:?}");
    let output = &j.tasks[0].output;
    for there in ["config.arm64_v8a.apk", "config.xxhdpi.apk", "config.en.apk", "feat.apk"] {
        assert!(output.contains(there), "{there}: {output}");
    }
    for not in ["armeabi", "x86", "config.hdpi", "config.xhdpi"] {
        assert!(!output.contains(not), "{not}: {output}");
    }
    assert!(j.tasks[1].output.contains("armeabi_v7a") && !j.tasks[1].output.contains("arm64"));
    assert!(j.tasks[2].error.as_ref().unwrap().to_string().contains("riscv64"));
    assert!(j.tasks[3].error.as_ref().unwrap().to_string().contains("INSUFFICIENT_STORAGE"));

    for d in ["A", "OLD"] {
        let rec = r.fake.recorded(d);
        assert!(rec.shell.iter().any(|c| c.contains("pm install-create -r -g -S ")));
        assert_eq!(rec.shell.iter().filter(|c| c.contains("pm install-write -S ")).count(), 5);
        assert!(rec.shell.iter().any(|c| c.contains("pm install-commit 77")));
        assert!(!rec.shell.iter().any(|c| c.contains("install-abandon")));
        let obb = "/sdcard/Android/obb/id.angonan.testsplit/main.1.id.angonan.testsplit.obb";
        assert_eq!(rec.pushed[obb].len(), 13_000);
    }
    let failed = r.fake.recorded("FULL");
    assert!(failed.shell.iter().any(|c| c.starts_with("rm -f ") && c.contains("pm install-abandon 77")));
    assert!(!failed.pushed.keys().any(|k| k.ends_with(".obb")));
    assert!(!r.fake.recorded("PC").shell.iter().any(|c| c.contains("install-create")));

    let mut best = 0;
    while let std::result::Result::Ok(u) = updates.try_recv() {
        best = best.max(u.task.and_then(|t| t.progress).unwrap_or(0));
    }
    assert_eq!(best, 100);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_cancelled_install_leaves_nothing_on_the_phone() {
    let mut slow = FakeDevice::new("S");
    slow.model = "Slow Phone".into();
    let r = rig(vec![slow]).await;
    let spec = JobSpec::InstallApk { path: SPLITS.into(), grant: false };
    let job = r.batch.start(spec, ids(&["S"]), 1).unwrap();
    r.fake.wait_for("S", |rec| rec.shell.iter().any(|c| c.contains("install-write"))).await;
    r.batch.cancel(job.id).unwrap();
    assert_eq!(r.finish(job).await.state, JobState::Cancelled);
    let gone = |c: &String| c.starts_with("rm -f ") && c.contains("pm install-abandon 77");
    let rec = r.fake.wait_for("S", |rec| rec.shell.iter().any(gone)).await;
    assert!(!rec.shell.iter().any(|c| c.contains("install-commit")));
}

#[tokio::test]
async fn reports_archives_that_cannot_be_read() {
    let r = rig(vec![FakeDevice::new("A"), FakeDevice::new("B")]).await;
    let path = r.file("rusak.apkm", 5000);
    let j = r.run(JobSpec::InstallApk { path, grant: false }, &["A", "B"]).await;
    assert_eq!(statuses(&j), [TaskStatus::Failed, TaskStatus::Failed]);
    assert!(j.tasks[1].error.as_ref().unwrap().to_string().contains("archive"));
    let path = r.file("app.aab", 10);
    assert!(r.batch.start(JobSpec::InstallApk { path, grant: false }, ids(&["A"]), 1).is_err());
}

#[tokio::test]
async fn launches_and_stops_apps() {
    let r = rig(vec![FakeDevice::new("A")]).await;
    let j = r.run(JobSpec::Launch { package: "com.app".into() }, &["A"]).await;
    assert_eq!(statuses(&j), [TaskStatus::Ok]);
    assert!(r.fake.recorded("A").shell.iter().any(|c| c == "am start -n 'com.app/.Main'"));
    let j = r.run(JobSpec::Launch { package: "com.missing".into() }, &["A"]).await;
    assert_eq!(statuses(&j), [TaskStatus::Failed]);
    r.run(JobSpec::ForceStop { package: "com.app".into() }, &["A"]).await;
    assert!(r.fake.recorded("A").shell.iter().any(|c| c == "am force-stop com.app"));
}

#[tokio::test]
async fn pushes_and_pulls_into_a_folder_per_device() {
    let r = rig(vec![FakeDevice::new("A"), FakeDevice::new("10.0.0.1:5555")]).await;
    let local = r.file("foto.jpg", 5000);
    let both = ["A", "10.0.0.1:5555"];
    let j = r.run(JobSpec::Push { local, remote_dir: "/sdcard/DCIM/".into() }, &both).await;
    assert_eq!(statuses(&j), [TaskStatus::Ok, TaskStatus::Ok]);
    assert!(r.fake.recorded("A").pushed.contains_key("/sdcard/DCIM/foto.jpg"));
    let local_dir = r.dir.path().to_string_lossy().into_owned();
    let j = r.run(JobSpec::Pull { remote: "/sdcard/DCIM/foto.jpg".into(), local_dir }, &both).await;
    assert_eq!(statuses(&j), [TaskStatus::Ok, TaskStatus::Ok], "{j:?}");
    assert_eq!(std::fs::read(r.dir.path().join("A/foto.jpg")).unwrap().len(), 5000);
    assert!(r.dir.path().join("10.0.0.1_5555/foto.jpg").exists());
}

#[tokio::test(flavor = "multi_thread")]
async fn respects_the_concurrency_limit_and_can_be_cancelled() {
    let names: Vec<String> = (0..12).map(|i| format!("D{i}")).collect();
    let r = rig(names.iter().map(|n| FakeDevice::new(n)).collect()).await;
    let targets: Vec<_> = names.iter().map(DeviceId::new).collect();
    let mut updates = r.bus.subscribe::<JobUpdate>();
    let job = r.batch.start(JobSpec::Shell { command: "echo slow".into() }, targets.clone(), 3).unwrap();
    let j = r.finish(job).await;
    assert!(statuses(&j).iter().all(|s| *s == TaskStatus::Ok));
    let (mut now, mut most) = (0i32, 0i32);
    while let Ok(u) = updates.try_recv() {
        match u.task.map(|t| t.status) {
            Some(TaskStatus::Running) => now += 1,
            Some(_) => now -= 1,
            None => {}
        }
        most = most.max(now);
    }
    assert_eq!(most, 3);

    let job = r.batch.start(JobSpec::Shell { command: "echo slow".into() }, targets, 2).unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    r.batch.cancel(job.id).unwrap();
    let j = r.finish(job).await;
    assert_eq!(j.state, JobState::Cancelled);
    assert!(statuses(&j).iter().filter(|s| **s == TaskStatus::Cancelled).count() >= 10);
    assert!(r.batch.cancel(j.id).is_err());
}

#[tokio::test]
async fn refuses_impossible_jobs() {
    let r = rig(vec![FakeDevice::new("A")]).await;
    let shell = || JobSpec::Shell { command: "id".into() };
    assert!(r.batch.start(shell(), vec![], 4).is_err());
    assert!(r.batch.start(shell(), ids(&["A"]), 0).is_err());
    assert!(r.batch.start(JobSpec::Launch { package: "a b".into() }, ids(&["A"]), 4).is_err());
    assert!(r.batch.list().is_empty());
}

#[tokio::test]
async fn sets_a_different_wallpaper_on_each_device() {
    use angonan_batch::{WallpaperImage, WallpaperScreens};
    let mut locked = FakeDevice::new("L");
    locked.model = "Locked Phone".into();
    let mut tablet = FakeDevice::new("T");
    tablet.size = (2560, 1600);
    let r = rig(vec![FakeDevice::new("A"), tablet, locked]).await;

    let mut sizes = r.batch.screen_sizes(ids(&["A", "T", "GONE"])).await;
    sizes.sort_by(|a, b| a.device.as_str().cmp(b.device.as_str()));
    assert_eq!(
        sizes.iter().map(|s| (s.device.as_str(), s.width, s.height)).collect::<Vec<_>>(),
        [("A", 1080, 2400), ("T", 1600, 2560)]
    );

    // "iVBORw0KGgo" is the PNG signature.
    let image = |device: &str, png: &str| WallpaperImage { device: DeviceId::new(device), png: png.into() };
    let job = r
        .batch
        .start_wallpaper(
            vec![
                image("A", "iVBORw0KGgoAAQ=="),
                image("T", "iVBORw0KGgoAAg=="),
                image("L", "iVBORw0KGgoAAw=="),
            ],
            WallpaperScreens::Lock,
            4,
        )
        .unwrap();
    let j = r.finish(job).await;
    assert_eq!(j.spec, JobSpec::Wallpaper { screens: WallpaperScreens::Lock });
    assert_eq!(statuses(&j), [TaskStatus::Ok, TaskStatus::Ok, TaskStatus::Failed]);
    assert!(j.tasks[2].error.as_ref().unwrap().to_string().contains("Permission denial"));
    for (device, last) in [("A", 1u8), ("T", 2)] {
        let rec = r.fake.recorded(device);
        assert_eq!(rec.pushed["/data/local/tmp/angonan-wallpaper.png"].last(), Some(&last));
        assert!(rec.pushed["/data/local/tmp/angonan-wallpaper.jar"].starts_with(b"PK"));
        assert!(
            rec.shell
                .iter()
                .any(|c| c.contains("id.angonan.Wallpaper /data/local/tmp/angonan-wallpaper.png 2;"))
        );
    }

    // Pictures come only with start_wallpaper, and must be PNG.
    assert!(r.batch.start(JobSpec::Wallpaper { screens: WallpaperScreens::Home }, ids(&["A"]), 4).is_err());
    assert!(r.batch.start_wallpaper(vec![image("A", "/9j/4AAQ")], WallpaperScreens::Home, 4).is_err());
    assert!(r.batch.start_wallpaper(vec![], WallpaperScreens::Home, 4).is_err());
}
