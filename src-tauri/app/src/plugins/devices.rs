use angonan_adb::{AdbService, DeviceHealth, WirelessService};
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
async fn health(adb: State<'_, Arc<AdbService>>, id: DeviceId) -> AppResult<DeviceHealth> {
    adb.health(&id).await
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

#[tauri::command]
#[specta::specta]
async fn wireless_enable(adb: State<'_, Arc<AdbService>>, id: DeviceId) -> AppResult<String> {
    adb.wireless_enable(&id).await
}

#[tauri::command]
#[specta::specta]
async fn wireless_connect(adb: State<'_, Arc<AdbService>>, address: String) -> AppResult<()> {
    adb.wireless_connect(&address).await
}

#[tauri::command]
#[specta::specta]
async fn wireless_disconnect(adb: State<'_, Arc<AdbService>>, id: DeviceId) -> AppResult<()> {
    adb.wireless_disconnect(&id).await
}

#[tauri::command]
#[specta::specta]
async fn wireless_pair(adb: State<'_, Arc<AdbService>>, address: String, code: String) -> AppResult<()> {
    adb.wireless_pair(&address, &code).await
}

#[tauri::command]
#[specta::specta]
async fn wireless_services(adb: State<'_, Arc<AdbService>>) -> AppResult<Vec<WirelessService>> {
    adb.wireless_services().await
}

pub fn builder() -> Builder<Wry> {
    Builder::new()
        .plugin_name(NAME)
        .commands(collect_commands![
            list,
            refresh,
            health,
            adb_status,
            restart_adb,
            wireless_enable,
            wireless_connect,
            wireless_disconnect,
            wireless_pair,
            wireless_services
        ])
        .events(collect_events![DeviceListChanged, AdbStatusChanged])
}
