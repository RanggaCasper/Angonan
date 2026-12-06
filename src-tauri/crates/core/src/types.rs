use serde::{Deserialize, Serialize};
use specta::Type;

/// ADB serial.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct DeviceId(pub String);

impl DeviceId {
    pub fn new(s: impl Into<String>) -> Self {
        Self(s.into())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for DeviceId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Point relative to the logical display (rotation already applied), 0..1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
pub struct Point01 {
    pub x: f32,
    pub y: f32,
}

impl Point01 {
    /// Pixel position, always inside the display even for out-of-range input.
    pub fn to_pixels(self, size: Size) -> (i32, i32) {
        let axis = |v: f32, len: u32| -> i32 {
            if len == 0 || !v.is_finite() {
                return 0;
            }
            ((v.clamp(0.0, 1.0) * len as f32) as i64).clamp(0, len as i64 - 1) as i32
        };
        (axis(self.x, size.width), axis(self.y, size.height))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Size {
    pub width: u32,
    pub height: u32,
}

impl Size {
    pub const fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
    pub fn is_landscape(self) -> bool {
        self.width > self.height
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DeviceState {
    Online,
    Unauthorized,
    Offline,
    /// Connected, but older than Android 6.0.
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Transport {
    Usb,
    Tcp,
    Emulator,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Battery {
    pub level: u8,
    pub charging: bool,
    /// Tenths of a degree Celsius, as `dumpsys battery` reports it.
    pub temperature: Option<i16>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    pub id: DeviceId,
    pub model: Option<String>,
    pub manufacturer: Option<String>,
    pub android_version: Option<String>,
    pub api_level: Option<u32>,
    /// Operator names of the inserted SIM cards, one per occupied slot.
    pub sims: Vec<String>,
    pub battery: Option<Battery>,
    pub state: DeviceState,
    pub transport: Transport,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeviceSnapshot {
    pub rev: u32,
    pub devices: Vec<Device>,
}

/// Published by the device tracker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DevicesChanged {
    pub rev: u32,
    pub upserted: Vec<Device>,
    pub removed: Vec<DeviceId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AdbStatus {
    pub running: bool,
    pub port: u16,
    /// Last technical error, for logs and the settings page.
    pub detail: Option<String>,
}

/// Published whenever a video session reports a new frame size (start, rotation).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoGeometryChanged {
    pub id: DeviceId,
    pub size: Size,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_points_into_the_display() {
        let s = Size::new(1080, 2400);
        assert_eq!(Point01 { x: 0.0, y: 0.0 }.to_pixels(s), (0, 0));
        assert_eq!(Point01 { x: 0.5, y: 0.5 }.to_pixels(s), (540, 1200));
        assert_eq!(Point01 { x: 1.0, y: 1.0 }.to_pixels(s), (1079, 2399));
        assert_eq!(Point01 { x: -3.0, y: 9.0 }.to_pixels(s), (0, 2399));
        assert_eq!(Point01 { x: f32::NAN, y: 0.5 }.to_pixels(s), (0, 1200));
        assert_eq!(Point01 { x: 0.5, y: 0.5 }.to_pixels(Size::new(0, 0)), (0, 0));
    }
}
