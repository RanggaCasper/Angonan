use angonan_control::{
    ControlHub, ControlState, InputClientMsg, ScreenshotResult, SyncManager, TextResult,
};
use angonan_core::{AppResult, DeviceId, EventBus, InputAction, InputObserved, KeyAction};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;
use tauri::{State, Wry};
use tauri_specta::{Builder, collect_commands, collect_events};

pub const NAME: &str = "control";

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct ControlStateChanged(pub ControlState);

#[tauri::command]
#[specta::specta]
async fn key_action(
    hub: State<'_, Arc<ControlHub>>,
    sync: State<'_, Arc<SyncManager>>,
    id: DeviceId,
    action: KeyAction,
) -> AppResult<()> {
    hub.inner().key_action(&sync, &id, action).await
}

#[tauri::command]
#[specta::specta]
async fn rotate(
    hub: State<'_, Arc<ControlHub>>,
    sync: State<'_, Arc<SyncManager>>,
    id: DeviceId,
) -> AppResult<()> {
    hub.inner().rotate(&sync, &id).await
}

#[tauri::command]
#[specta::specta]
async fn screenshot(hub: State<'_, Arc<ControlHub>>, id: DeviceId) -> AppResult<ScreenshotResult> {
    hub.screenshot(&id).await
}

/// Pastes text; reaches all targets when the device is the sync master.
#[tauri::command]
#[specta::specta]
async fn type_text(
    hub: State<'_, Arc<ControlHub>>,
    sync: State<'_, Arc<SyncManager>>,
    bus: State<'_, EventBus>,
    id: DeviceId,
    text: String,
) -> AppResult<Vec<TextResult>> {
    bus.publish(InputObserved { id: id.clone(), action: InputAction::Paste { text: text.clone() } });
    hub.inner().type_text(sync.audience(&id), text).await
}

pub fn builder() -> Builder<Wry> {
    Builder::new()
        .plugin_name(NAME)
        .commands(collect_commands![key_action, rotate, screenshot, type_text])
        .events(collect_events![ControlStateChanged])
        .typ::<InputClientMsg>()
}
