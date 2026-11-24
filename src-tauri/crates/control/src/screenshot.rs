use angonan_core::ports::AdbPort;
use angonan_core::{AppError, AppResult, DeviceId};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScreenshotResult {
    pub path: String,
}

pub async fn take(adb: &dyn AdbPort, id: &DeviceId, dir: &Path) -> AppResult<ScreenshotResult> {
    let raw = adb.exec_out(id, "screencap -p").await?;
    let png = png_start(&raw).ok_or_else(|| AppError::ControlFailed {
        id: id.clone(),
        detail: format!("screencap returned {} bytes that are not a PNG", raw.len()),
    })?;
    tokio::fs::create_dir_all(dir).await.map_err(AppError::internal)?;
    let millis = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let path = dir.join(format!("{}-{millis}.png", safe_name(id.as_str())));
    tokio::fs::write(&path, png).await.map_err(AppError::internal)?;
    Ok(ScreenshotResult { path: path.to_string_lossy().into_owned() })
}

/// Some devices print warnings before the image.
fn png_start(raw: &[u8]) -> Option<&[u8]> {
    const MAGIC: &[u8] = b"\x89PNG\r\n\x1a\n";
    raw.windows(MAGIC.len()).position(|w| w == MAGIC).map(|i| &raw[i..])
}

/// Serials may contain characters that Windows forbids in file names.
fn safe_name(serial: &str) -> String {
    serial.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_png_and_makes_safe_names() {
        assert_eq!(png_start(b"warning\n\x89PNG\r\n\x1a\nrest"), Some(b"\x89PNG\r\n\x1a\nrest".as_slice()));
        assert_eq!(png_start(b"error: closed"), None);
        assert_eq!(safe_name("192.168.1.2:5555"), "192_168_1_2_5555");
        assert_eq!(safe_name("..\\..\\x"), "______x");
    }
}
