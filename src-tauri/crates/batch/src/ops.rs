use crate::JobSpec;
use angonan_core::ports::{AdbPort, DeviceDirectory, Progress};
use angonan_core::apps::{self, check_package};
use angonan_core::{AppError, AppResult, DeviceId};
use std::path::Path;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const INSTALL_TIMEOUT: Duration = Duration::from_secs(300);
const SHELL_TIMEOUT: Duration = Duration::from_secs(300);

type Outcome = Result<String, (String, AppError)>;

pub fn validate(spec: &JobSpec) -> AppResult<()> {
    match spec {
        JobSpec::InstallApk { path, .. } => {
            let p = Path::new(path);
            let apk = p.extension().is_some_and(|e| e.eq_ignore_ascii_case("apk"));
            if apk && p.is_file() { Ok(()) } else { Err(AppError::validation("path", "*.apk")) }
        }
        JobSpec::Uninstall { package } | JobSpec::Launch { package } | JobSpec::ForceStop { package } => {
            check_package(package)
        }
        JobSpec::Push { local, remote_dir } => {
            if !Path::new(local).is_file() {
                return Err(AppError::validation("local", "file"));
            }
            check_remote("remoteDir", remote_dir)
        }
        JobSpec::Pull { remote, local_dir } => {
            if !Path::new(local_dir).is_dir() {
                return Err(AppError::validation("localDir", "folder"));
            }
            if remote.ends_with('/') {
                return Err(AppError::validation("remote", "a file, not a folder"));
            }
            check_remote("remote", remote)
        }
        JobSpec::Shell { command } => {
            if command.trim().is_empty() || command.contains('\0') {
                return Err(AppError::validation("command", "empty"));
            }
            Ok(())
        }
    }
}

fn check_remote(field: &str, p: &str) -> AppResult<()> {
    let ok = p.starts_with('/') && p.len() <= 1000 && !p.chars().any(|c| c.is_control());
    if ok { Ok(()) } else { Err(AppError::validation(field, "/sdcard/...")) }
}

pub async fn run(
    adb: &dyn AdbPort,
    directory: &dyn DeviceDirectory,
    spec: &JobSpec,
    id: &DeviceId,
    progress: Progress,
) -> Outcome {
    let plain = |e| (String::new(), e);
    match spec {
        JobSpec::InstallApk { path, grant } => install(adb, id, Path::new(path), *grant, progress).await,
        JobSpec::Uninstall { package } => {
            let out = adb
                .shell_within(id, &format!("pm uninstall {package}"), INSTALL_TIMEOUT)
                .await
                .map_err(plain)?
                .text();
            success(out)
        }
        JobSpec::Launch { package } => {
            let api = directory.get(id).and_then(|d| d.api_level);
            apps::launch_app(adb, id, api, package).await
        }
        JobSpec::ForceStop { package } => {
            shell(adb, id, &format!("am force-stop {package}"), Duration::from_secs(30)).await
        }
        JobSpec::Push { local, remote_dir } => {
            let local = Path::new(local);
            let name = local.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let remote = format!("{}/{name}", remote_dir.trim_end_matches('/'));
            adb.push_file(id, local, &remote, progress).await.map_err(plain)?;
            Ok(remote)
        }
        JobSpec::Pull { remote, local_dir } => {
            // One folder per device, otherwise they would overwrite each other.
            let name = safe_name(remote.rsplit('/').next().unwrap_or("file"));
            let local = Path::new(local_dir).join(safe_name(id.as_str())).join(name);
            adb.pull_file(id, remote, &local, progress).await.map_err(plain)?;
            Ok(local.to_string_lossy().into_owned())
        }
        JobSpec::Shell { command } => shell(adb, id, command, SHELL_TIMEOUT).await,
    }
}

async fn shell(adb: &dyn AdbPort, id: &DeviceId, command: &str, limit: Duration) -> Outcome {
    let out = adb.shell_within(id, command, limit).await.map_err(|e| (String::new(), e))?;
    let text = out.text();
    if out.exit_code == 0 {
        Ok(text)
    } else {
        Err((text, AppError::internal(format!("exit code {}", out.exit_code))))
    }
}

/// `pm` prints "Success" or "Failure [REASON]"; its exit code is not reliable before Android 7.
fn success(out: String) -> Outcome {
    if out.lines().any(|l| l.trim() == "Success") {
        return Ok(out);
    }
    let reason = out
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("Failure") || l.starts_with("Error"))
        .unwrap_or("no answer from pm")
        .to_owned();
    Err((out, AppError::internal(reason)))
}

async fn install(adb: &dyn AdbPort, id: &DeviceId, apk: &Path, grant: bool, progress: Progress) -> Outcome {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let plain = |e| (String::new(), e);
    // The name is ours, so nothing of the local file name reaches the device shell.
    let remote = format!(
        "/data/local/tmp/angonan-{}-{}.apk",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let result = async {
        adb.push_file(id, apk, &remote, progress).await.map_err(plain)?;
        let grant = if grant { " -g" } else { "" };
        let command = format!("pm install -r{grant} {remote}");
        success(adb.shell_within(id, &command, INSTALL_TIMEOUT).await.map_err(plain)?.text())
    }
    .await;
    // Also after a failure; leftovers would fill the phone.
    let _ = adb.shell(id, &format!("rm -f {remote}")).await;
    result
}

fn safe_name(s: &str) -> String {
    let name: String = s
        .chars()
        .map(|c| if c.is_control() || r#"<>:"/\|?*"#.contains(c) { '_' } else { c })
        .collect();
    let name = name.trim_matches(['.', ' ']);
    if name.is_empty() { "_".into() } else { name.to_owned() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_dangerous_input() {
        assert!(check_remote("x", "sdcard").is_err());
        assert!(check_remote("x", "/sdcard/\n").is_err());
        assert!(validate(&JobSpec::Shell { command: "  ".into() }).is_err());
        assert!(validate(&JobSpec::InstallApk { path: "C:/nope.apk".into(), grant: false }).is_err());
    }

    #[test]
    fn makes_windows_safe_names() {
        assert_eq!(safe_name("10.0.0.1:5555"), "10.0.0.1_5555");
        assert_eq!(safe_name(r"..\..\x"), "_.._x");
        assert_eq!(safe_name(".."), "_");
    }

    #[test]
    fn understands_pm() {
        assert!(success("Success\r\n".into()).is_ok());
        let (_, e) = success("Failure [INSTALL_FAILED_OLDER_SDK]\n".into()).unwrap_err();
        assert!(e.to_string().contains("OLDER_SDK"));
        assert!(success(String::new()).is_err());
    }
}
