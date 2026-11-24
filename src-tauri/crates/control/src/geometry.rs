//! Logical display size, including rotation. Control sessions have no video,
//! so the device expects raw display pixels.

use angonan_core::ports::AdbPort;
use angonan_core::{AppError, AppResult, DeviceId, Size};

pub async fn fetch(adb: &dyn AdbPort, id: &DeviceId) -> AppResult<Size> {
    let out = adb.shell(id, "dumpsys window displays").await?.text();
    parse(&out).ok_or_else(|| AppError::ControlFailed {
        id: id.clone(),
        detail: "display size not found".into(),
    })
}

/// First `cur=WxH`, which belongs to the default display.
fn parse(dump: &str) -> Option<Size> {
    dump.split_whitespace().find_map(|w| {
        let (a, b) = w.strip_prefix("cur=")?.split_once('x')?;
        let size = Size::new(a.parse().ok()?, b.parse().ok()?);
        (size.width > 0 && size.height > 0).then_some(size)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_current_size_of_the_first_display() {
        let dump = "WINDOW MANAGER DISPLAY CONTENTS (dumpsys window displays)\n\
            Display: mDisplayId=0\n    init=1080x2400 420dpi base=1080x2400 420dpi cur=2400x1080 app=2274x1080 rng=1080x1017-2274x2211\n\
            Display: mDisplayId=2\n    init=800x600 160dpi cur=800x600 app=800x600\n";
        assert_eq!(parse(dump), Some(Size::new(2400, 1080)));
        assert_eq!(parse("cur=0x0 nothing"), None);
        assert_eq!(parse(""), None);
    }
}
