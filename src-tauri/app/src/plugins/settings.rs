use angonan_core::{AppResult, Settings, SettingsStore};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;
use tauri::{State, Wry};
use tauri_specta::{Builder, collect_commands, collect_events};

pub const NAME: &str = "settings";

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct SettingsChanged(pub Settings);

#[tauri::command]
#[specta::specta]
fn get(store: State<'_, Arc<SettingsStore>>) -> Settings {
    store.get()
}

#[tauri::command]
#[specta::specta]
fn set(store: State<'_, Arc<SettingsStore>>, settings: Settings) -> AppResult<Settings> {
    store.set(settings)
}

pub fn builder() -> Builder<Wry> {
    Builder::new()
        .plugin_name(NAME)
        .commands(collect_commands![get, set])
        .events(collect_events![SettingsChanged])
}
