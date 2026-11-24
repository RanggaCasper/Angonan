use angonan_adb::AdbService;
use angonan_core::{AdbStatus, AppResult, Device, DeviceId, DeviceSnapshot};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;
use tauri::{State, Wry};
use tauri_specta::{Builder, collect_commands, collect_events};

pub const NAME: &str = "devices";

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct DeviceListChanged(pub angonan_core::DevicesChanged);

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct AdbStatusChanged(pub AdbStatus);

#[tauri::command]
#[specta::specta]
fn list(adb: State<'_, Arc<AdbService>>) -> DeviceSnapshot {
    adb.snapshot()
}

#[tauri::command]
#[specta::specta]
async fn refresh(adb: State<'_, Arc<AdbService>>, id: DeviceId) -> AppResult<Device> {
    adb.inner().refresh(&id).await
}

#[tauri::command]
#[specta::specta]
fn adb_status(adb: State<'_, Arc<AdbService>>) -> AdbStatus {
    adb.status()
}

#[tauri::command]
#[specta::specta]
async fn restart_adb(adb: State<'_, Arc<AdbService>>) -> AppResult<AdbStatus> {
    adb.restart_server().await
}

pub fn builder() -> Builder<Wry> {
    Builder::new()
        .plugin_name(NAME)
        .commands(collect_commands![list, refresh, adb_status, restart_adb])
        .events(collect_events![DeviceListChanged, AdbStatusChanged])
}
