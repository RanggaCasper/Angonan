//! Device-independent input, shared by live control, recording and playback.

use crate::{DeviceId, Point01};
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

/// Positions are resolved per device when the action is performed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum InputAction {
    Touch {
        phase: TouchPhase,
        pointer: u32,
        p: Point01,
    },
    Scroll {
        p: Point01,
        dx: f32,
        dy: f32,
    },
    /// Android keycode and meta state.
    Key {
        phase: KeyPhase,
        keycode: u32,
        meta: u32,
    },
    /// Typed characters.
    Text {
        text: String,
    },
    /// Any Unicode text, through the clipboard.
    Paste {
        text: String,
    },
    Nav {
        action: KeyAction,
    },
    Rotate,
}

/// Published once for every input an operator gives to a device.
#[derive(Debug, Clone, PartialEq)]
pub struct InputObserved {
    pub id: DeviceId,
    pub action: InputAction,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_form_is_stable() {
        let a = InputAction::Touch { phase: TouchPhase::Down, pointer: 0, p: Point01 { x: 0.5, y: 0.25 } };
        let json = r#"{"kind":"touch","phase":"down","pointer":0,"p":{"x":0.5,"y":0.25}}"#;
        assert_eq!(serde_json::to_string(&a).unwrap(), json);
        assert_eq!(serde_json::from_str::<InputAction>(json).unwrap(), a);
        let nav: InputAction = serde_json::from_str(r#"{"kind":"nav","action":"volUp"}"#).unwrap();
        assert_eq!(nav, InputAction::Nav { action: KeyAction::VolUp });
    }
}
