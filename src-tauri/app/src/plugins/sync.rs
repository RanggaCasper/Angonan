use angonan_control::{ControlHub, SyncManager, SyncState, TextResult};
use angonan_core::{AppResult, DeviceId};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;
use tauri::{State, Wry};
use tauri_specta::{Builder, collect_commands, collect_events};

pub const NAME: &str = "sync";

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct SyncChanged(pub SyncState);

// Async so that spawned work runs inside the Tokio runtime.
#[tauri::command]
#[specta::specta]
async fn start(
    sync: State<'_, Arc<SyncManager>>,
    master: DeviceId,
    targets: Vec<DeviceId>,
) -> AppResult<SyncState> {
    sync.inner().start(master, targets)
}

#[tauri::command]
#[specta::specta]
async fn update_targets(
    sync: State<'_, Arc<SyncManager>>,
    targets: Vec<DeviceId>,
) -> AppResult<SyncState> {
    sync.inner().update_targets(targets)
}

#[tauri::command]
#[specta::specta]
async fn stop(sync: State<'_, Arc<SyncManager>>) -> AppResult<SyncState> {
    Ok(sync.stop())
}

#[tauri::command]
#[specta::specta]
fn state(sync: State<'_, Arc<SyncManager>>) -> SyncState {
    sync.state()
}

#[tauri::command]
#[specta::specta]
async fn type_text(
    hub: State<'_, Arc<ControlHub>>,
    targets: Vec<DeviceId>,
    text: String,
) -> AppResult<Vec<TextResult>> {
    hub.inner().type_text(targets, text).await
}

pub fn builder() -> Builder<Wry> {
    Builder::new()
        .plugin_name(NAME)
        .commands(collect_commands![start, update_targets, stop, state, type_text])
        .events(collect_events![SyncChanged])
}
