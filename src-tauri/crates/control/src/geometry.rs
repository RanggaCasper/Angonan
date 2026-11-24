//! Logical display size, including rotation. Control sessions have no video,
//! so the device expects raw display pixels.

use angonan_core::ports::AdbPort;
use angonan_core::{AppError, AppResult, DeviceId, Size};
use std::time::Duration;

const ATTEMPTS: u32 = 5;
const PAUSE: Duration = Duration::from_millis(300);

/// Busy phones sometimes answer with an empty or cut-off dump, e.g. while rotating.
pub async fn fetch(adb: &dyn AdbPort, id: &DeviceId) -> AppResult<Size> {
    let mut attempt = 1;
    loop {
        let out = adb.shell(id, "dumpsys window displays").await?.text();
        if let Some(size) = parse(&out) {
            return Ok(size);
        }
        if attempt == ATTEMPTS {
            let start: String = out.chars().take(120).collect();
            let detail = format!("display size not found in {} bytes: {start}", out.len());
            return Err(AppError::ControlFailed { id: id.clone(), detail });
        }
        attempt += 1;
        tokio::time::sleep(PAUSE).await;
    }
}

/// `cur=WxH` of the default display. Other displays may be listed before it:
/// while the screen is mirrored, scrcpy's own virtual display often is.
fn parse(dump: &str) -> Option<Size> {
    let default = dump.split("mDisplayId=").skip(1).find(|section| {
        section.strip_prefix('0').is_some_and(|rest| !rest.starts_with(|c: char| c.is_ascii_digit()))
    })?;
    default.split_whitespace().find_map(|w| {
        let (a, b) = w.strip_prefix("cur=")?.split_once('x')?;
        let size = Size::new(a.parse().ok()?, b.parse().ok()?);
        (size.width > 0 && size.height > 0).then_some(size)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_rotated_size() {
        let dump = "WINDOW MANAGER DISPLAY CONTENTS (dumpsys window displays)\n\
            Display: mDisplayId=0\n    init=1080x2400 420dpi base=1080x2400 420dpi cur=2400x1080 app=2274x1080 rng=1080x1017-2274x2211\n\
            Display: mDisplayId=2\n    init=800x600 160dpi cur=800x600 app=800x600\n";
        assert_eq!(parse(dump), Some(Size::new(2400, 1080)));
    }

    /// Real order on a Xiaomi with Android 16 while its screen is mirrored.
    #[test]
    fn ignores_virtual_displays_listed_first() {
        let dump = "  Display: mDisplayId=83\n    init=862x1920 1dpi mMinSizeOfResizeableTaskDp=200 cur=862x1920 app=862x1920 rng=862x862-1920x1920\n\
            mInputMethodWindow=null  Display: mDisplayId=0 (organized)\n    init=1220x2712 480dpi mMinSizeOfResizeableTaskDp=200 cur=1220x2712 app=1220x2712 rng=1220x1220-2712x2712\n";
        assert_eq!(parse(dump), Some(Size::new(1220, 2712)));
    }

    #[test]
    fn finds_nothing_without_the_default_display() {
        assert_eq!(parse("Display: mDisplayId=83\n cur=862x1920"), None);
        assert_eq!(parse("Display: mDisplayId=0\n cur=0x0"), None);
        assert_eq!(parse("cur=1x1"), None);
        assert_eq!(parse(""), None);
    }
}
