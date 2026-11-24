use angonan_core::{AppError, DeviceId, Point01};
use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TouchPhase {
    Down,
    Move,
    Up,
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum KeyPhase {
    Down,
    Up,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum KeyAction {
    Back,
    Home,
    Recent,
    VolUp,
    VolDown,
    Power,
}

/// Messages of the `input` role on the realtime socket.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "t", rename_all = "camelCase")]
pub enum InputClientMsg {
    /// Prepares the session and keeps it open while this connection lives.
    Open {
        id: DeviceId,
    },
    Touch {
        id: DeviceId,
        phase: TouchPhase,
        pointer: u32,
        p: Point01,
    },
    Scroll {
        id: DeviceId,
        p: Point01,
        dx: f32,
        dy: f32,
    },
    /// Android keycode and meta state.
    Key {
        id: DeviceId,
        phase: KeyPhase,
        keycode: u32,
        meta: u32,
    },
    Text {
        id: DeviceId,
        text: String,
    },
}

impl InputClientMsg {
    /// No event means the message only opens the session.
    pub(crate) fn split(self) -> (DeviceId, Option<InputEvent>) {
        match self {
            Self::Open { id } => (id, None),
            Self::Touch { id, phase, pointer, p } => (id, Some(InputEvent::Touch { phase, pointer, p })),
            Self::Scroll { id, p, dx, dy } => (id, Some(InputEvent::Scroll { p, dx, dy })),
            Self::Key { id, phase, keycode, meta } => (id, Some(InputEvent::Key { phase, keycode, meta })),
            Self::Text { id, text } => (id, Some(InputEvent::Text(text))),
        }
    }
}

/// Device-independent input; positions are resolved per device.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum InputEvent {
    Touch { phase: TouchPhase, pointer: u32, p: Point01 },
    Scroll { p: Point01, dx: f32, dy: f32 },
    Key { phase: KeyPhase, keycode: u32, meta: u32 },
    Text(String),
    Action(KeyAction),
    Rotate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ControlLifecycle {
    Closed,
    Connecting,
    Ready,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ControlState {
    pub id: DeviceId,
    pub state: ControlLifecycle,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SyncTargetStatus {
    Ok,
    /// Portrait versus landscape; normalised positions will not match.
    RotationMismatch,
    NoControl,
    Offline,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SyncTarget {
    pub id: DeviceId,
    pub status: SyncTargetStatus,
}

/// Also the event published on every change.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SyncState {
    pub rev: u32,
    pub active: bool,
    pub master: Option<DeviceId>,
    pub targets: Vec<SyncTarget>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TextStatus {
    /// Delivered to the device; whether a field received it is unknown.
    Sent,
    /// Android 6: clipboard is set, the operator has to paste.
    ManualPaste,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TextResult {
    pub id: DeviceId,
    pub status: TextStatus,
    pub error: Option<AppError>,
}
