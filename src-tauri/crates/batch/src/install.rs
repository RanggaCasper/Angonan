//! Installing apps: one APK, or the splits of an archive in one session.

use crate::bundle::{self, Opened, Profile};
use crate::ops::{INSTALL_TIMEOUT, Outcome, success};
use angonan_core::ports::{AdbPort, Progress};
use angonan_core::{AppError, DeviceId};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

fn plain(e: AppError) -> (String, AppError) {
    (String::new(), e)
}

/// Removes our traces from the phone, also when the job is cancelled.
struct Traces {
    adb: Arc<dyn AdbPort>,
    id: DeviceId,
    remote: String,
    session: Option<u32>,
    done: bool,
}

impl Traces {
    fn new(adb: &Arc<dyn AdbPort>, id: &DeviceId) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(1);
        // The name is ours, so nothing of the local file name reaches the device shell.
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let remote = format!("/data/local/tmp/angonan-{}-{n}.apk", std::process::id());
        Self { adb: adb.clone(), id: id.clone(), remote, session: None, done: false }
    }

    fn command(&self) -> String {
        let abandon = self.session.map(|s| format!("; pm install-abandon {s}")).unwrap_or_default();
        format!("rm -f {}{abandon}", self.remote)
    }

    async fn remove(mut self) {
        let _ = self.adb.shell(&self.id, &self.command()).await;
        self.done = true;
    }
}

impl Drop for Traces {
    fn drop(&mut self) {
        let Ok(runtime) = tokio::runtime::Handle::try_current() else { return };
        if !self.done {
            let (adb, id, command) = (self.adb.clone(), self.id.clone(), self.command());
            runtime.spawn(async move { adb.shell(&id, &command).await });
        }
    }
}

pub async fn install(
    adb: &Arc<dyn AdbPort>,
    id: &DeviceId,
    file: &Path,
    grant: bool,
    opened: &Opened,
    progress: Progress,
) -> Outcome {
    let mut traces = Traces::new(adb, id);
    let result = if bundle::is_apk(file) {
        install_one(&traces, file, grant, progress).await
    } else {
        install_archive(&mut traces, file, grant, opened, progress).await
    };
    // Also after a failure; leftovers would fill the phone.
    traces.remove().await;
    result
}

async fn install_one(t: &Traces, apk: &Path, grant: bool, progress: Progress) -> Outcome {
    t.adb.push_file(&t.id, apk, &t.remote, progress).await.map_err(plain)?;
    let grant = if grant { " -g" } else { "" };
    let command = format!("pm install -r{grant} {}", t.remote);
    success(t.adb.shell_within(&t.id, &command, INSTALL_TIMEOUT).await.map_err(plain)?.text())
}

async fn install_archive(
    t: &mut Traces,
    archive: &Path,
    grant: bool,
    opened: &Opened,
    progress: Progress,
) -> Outcome {
    let bundle = opened.get(archive).await.map_err(plain)?;
    let phone = t.adb.shell(&t.id, bundle::PROFILE_COMMAND).await.map_err(plain)?;
    let apks = bundle::select(&bundle.apks, &Profile::parse(&phone.text())).map_err(plain)?;

    let size = |p: &Path| {
        let local = |e| plain(AppError::internal(format!("{}: {e}", p.display())));
        std::fs::metadata(p).map(|m| m.len()).map_err(local)
    };
    let mut sizes = Vec::new();
    for a in &apks {
        sizes.push(size(&a.path)?);
    }
    let apk_bytes: u64 = sizes.iter().sum();
    let mut total = apk_bytes;
    for o in &bundle.obbs {
        total += size(&o.path)?;
    }
    // One progress over all files.
    let part = |before: u64| -> Progress {
        let progress = progress.clone();
        Arc::new(move |done, _| progress(before + done, total))
    };

    if let [only] = apks[..] {
        install_one(t, &only.path, grant, part(0)).await?;
    } else {
        let grant = if grant { " -g" } else { "" };
        let command = format!("pm install-create -r{grant} -S {apk_bytes}");
        let out = t.adb.shell_within(&t.id, &command, INSTALL_TIMEOUT).await.map_err(plain)?.text();
        let Some(session) = session_of(&out) else {
            return Err((out, AppError::internal("pm gave no install session")));
        };
        t.session = Some(session);
        let mut before = 0;
        for (i, (apk, size)) in apks.iter().zip(&sizes).enumerate() {
            t.adb.push_file(&t.id, &apk.path, &t.remote, part(before)).await.map_err(plain)?;
            before += size;
            // Through a pipe: newer Android may not read the file itself.
            let command =
                format!("cat {0} | pm install-write -S {size} {session} {i}.apk - ; rm -f {0}", t.remote);
            let out = t.adb.shell_within(&t.id, &command, INSTALL_TIMEOUT).await.map_err(plain)?.text();
            if !out.lines().any(|l| l.trim().starts_with("Success")) {
                let e = AppError::internal(format!("{}: {}", apk.name, out.trim()));
                return Err((out, e));
            }
        }
        let command = format!("pm install-commit {session}");
        success(t.adb.shell_within(&t.id, &command, INSTALL_TIMEOUT).await.map_err(plain)?.text())?;
        t.session = None;
    }

    let mut report: Vec<&str> = apks.iter().map(|a| a.name.as_str()).collect();
    let mut before = apk_bytes;
    for obb in &bundle.obbs {
        let folder = format!("/sdcard/Android/obb/{}", bundle.package);
        let _ = t.adb.shell(&t.id, &format!("mkdir -p {folder}")).await;
        let remote = format!("{folder}/{}", obb.name);
        let pushed = t.adb.push_file(&t.id, &obb.path, &remote, part(before)).await;
        pushed.map_err(|e| ("App installed, but its OBB file could not be sent.".into(), e))?;
        before += size(&obb.path)?;
        report.push(&obb.name);
    }
    Ok(format!("{}\nSuccess", report.join("\n")))
}

/// From "Success: created install session [123]".
fn session_of(out: &str) -> Option<u32> {
    out.lines().find(|l| l.trim().starts_with("Success"))?.split_once('[')?.1.split_once(']')?.0.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_session() {
        assert_eq!(session_of("Success: created install session [1714]\r\n"), Some(1714));
        assert_eq!(session_of("Success: created install session [1; reboot]"), None);
        assert_eq!(session_of("Error: java.lang.SecurityException"), None);
    }
}
