//! Starting apps, used by batch jobs and by scripts.

use crate::ports::AdbPort;
use crate::{AppError, AppResult, DeviceId};

/// `cmd package resolve-activity` exists from Android 7 on.
const RESOLVE_API: u32 = 24;

pub fn check_package(p: &str) -> AppResult<()> {
    let ok = !p.is_empty()
        && p.len() <= 255
        && p.starts_with(|c: char| c.is_ascii_alphabetic())
        && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_');
    if ok { Ok(()) } else { Err(AppError::validation("package", "com.example.app")) }
}

/// Single-quoted for the device shell.
pub fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "'\\''"))
}

/// Opens an app as its launcher icon would. Errors carry the device's answer.
pub async fn launch_app(
    adb: &dyn AdbPort,
    id: &DeviceId,
    api_level: Option<u32>,
    package: &str,
) -> Result<String, (String, AppError)> {
    let plain = |e| (String::new(), e);
    check_package(package).map_err(plain)?;
    if api_level.unwrap_or(RESOLVE_API) < RESOLVE_API {
        let command = format!("monkey -p {package} -c android.intent.category.LAUNCHER 1");
        let out = adb.shell(id, &command).await.map_err(plain)?.text();
        return if out.contains("No activities found") || out.contains("Error") {
            Err((out, AppError::internal("no launcher activity")))
        } else {
            Ok(out)
        };
    }
    let command = format!(
        "cmd package resolve-activity --brief -a android.intent.action.MAIN \
         -c android.intent.category.LAUNCHER {package}"
    );
    let found = adb.shell(id, &command).await.map_err(plain)?.text();
    let Some(component) = found.lines().map(str::trim).find(|l| l.contains('/') && !l.contains(' ')) else {
        return Err((found, AppError::internal("no launcher activity")));
    };
    let out = adb.shell(id, &format!("am start -n {}", shell_quote(component))).await.map_err(plain)?;
    let text = out.text();
    if out.exit_code != 0 || text.contains("Error") {
        return Err((text, AppError::internal("am start failed")));
    }
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_dangerous_package_names() {
        for p in ["", "com.a; rm -rf /", "com.a b", "$(id)", "-x", "1a"] {
            assert!(check_package(p).is_err(), "{p}");
        }
        check_package("com.whatsapp.w4b").unwrap();
    }

    #[test]
    fn quotes_for_the_shell() {
        assert_eq!(shell_quote("a$b"), "'a$b'");
        assert_eq!(shell_quote("it's"), r"'it'\''s'");
    }
}
