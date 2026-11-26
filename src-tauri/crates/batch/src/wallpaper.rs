//! Wallpapers through a small dex run by app_process as the shell user; see android/Wallpaper.java.

use crate::ops::Outcome;
use angonan_core::ports::AdbPort;
use angonan_core::{AppError, AppResult, DeviceId};
use base64::Engine;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::time::Duration;

const HELPER: &[u8] = include_bytes!("../android/wallpaper.jar");
const JAR: &str = "/data/local/tmp/angonan-wallpaper.jar";
const IMAGE: &str = "/data/local/tmp/angonan-wallpaper.png";
const TIMEOUT: Duration = Duration::from_secs(60);
const MAX_IMAGE: usize = 32 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WallpaperScreens {
    Home,
    Lock,
    Both,
}

impl WallpaperScreens {
    /// `WallpaperManager.FLAG_SYSTEM` and `FLAG_LOCK`.
    fn flags(self) -> u8 {
        match self {
            Self::Home => 1,
            Self::Lock => 2,
            Self::Both => 3,
        }
    }
}

/// One device and its picture, a PNG in base64.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WallpaperImage {
    pub device: DeviceId,
    pub png: String,
}

/// Size of a screen in portrait pixels, as its wallpaper should be drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScreenSize {
    pub device: DeviceId,
    pub width: u32,
    pub height: u32,
}

pub fn decode(image: &WallpaperImage) -> AppResult<Vec<u8>> {
    let bad = || AppError::validation("png", "PNG");
    let bytes = base64::engine::general_purpose::STANDARD.decode(&image.png).map_err(|_| bad())?;
    if bytes.len() > MAX_IMAGE || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err(bad());
    }
    Ok(bytes)
}

pub async fn apply(adb: &dyn AdbPort, id: &DeviceId, png: &[u8], screens: WallpaperScreens) -> Outcome {
    let plain = |e| (String::new(), e);
    adb.push(id, HELPER, JAR, 0o644).await.map_err(plain)?;
    adb.push(id, png, IMAGE, 0o644).await.map_err(plain)?;
    let command = format!(
        "CLASSPATH={JAR} app_process / id.angonan.Wallpaper {IMAGE} {}; r=$?; rm -f {IMAGE}; exit $r",
        screens.flags()
    );
    let out = adb.shell_within(id, &command, TIMEOUT).await.map_err(plain)?.text();
    // The exit code of app_process is lost before Android 7, so the answer decides.
    if out.lines().any(|l| l.trim() == "ok") {
        return Ok(out);
    }
    let reason = out.lines().find_map(|l| l.trim().strip_prefix("error: ")).unwrap_or("no answer").to_owned();
    Err((out, AppError::internal(reason)))
}

pub async fn screen_size(adb: &dyn AdbPort, id: &DeviceId) -> AppResult<ScreenSize> {
    let out = adb.shell_within(id, "wm size", Duration::from_secs(10)).await?.text();
    let (width, height) =
        parse_wm_size(&out).ok_or_else(|| AppError::internal(format!("wm size: {}", out.trim())))?;
    Ok(ScreenSize { device: id.clone(), width, height })
}

/// "Override size" wins over "Physical size"; landscape sizes are turned upright.
fn parse_wm_size(out: &str) -> Option<(u32, u32)> {
    let size = |prefix: &str| {
        let line = out.lines().find_map(|l| l.trim().strip_prefix(prefix))?;
        let (w, h) = line.trim().split_once('x')?;
        let (w, h): (u32, u32) = (w.parse().ok()?, h.parse().ok()?);
        (w > 0 && h > 0).then(|| (w.min(h), w.max(h)))
    };
    size("Override size:").or_else(|| size("Physical size:"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_screen_size() {
        assert_eq!(parse_wm_size("Physical size: 1080x2400\r\n"), Some((1080, 2400)));
        let both = "Physical size: 1440x3120\nOverride size: 1080x2340\n";
        assert_eq!(parse_wm_size(both), Some((1080, 2340)));
        assert_eq!(parse_wm_size("Physical size: 2560x1600"), Some((1600, 2560)));
        assert_eq!(parse_wm_size("Error: no display"), None);
    }

    #[test]
    fn accepts_only_png() {
        let image = |png: &str| WallpaperImage { device: DeviceId::new("A"), png: png.into() };
        assert_eq!(decode(&image("iVBORw0KGgoAAAA=")).unwrap()[..4], *b"\x89PNG");
        assert!(decode(&image("/9j/4AAQ")).is_err());
        assert!(decode(&image("not base64!")).is_err());
    }

    #[test]
    fn the_helper_is_a_dex_archive() {
        assert!(HELPER.starts_with(b"PK"));
    }
}
