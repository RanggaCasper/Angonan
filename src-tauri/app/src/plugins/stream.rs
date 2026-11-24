use angonan_stream::{StreamHub, StreamState, StreamStats, VideoClientMsg};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;
use tauri::{State, Wry};
use tauri_specta::{Builder, collect_commands, collect_events};

pub const NAME: &str = "stream";

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct StreamStateChanged(pub StreamState);

#[tauri::command]
#[specta::specta]
fn stats(hub: State<'_, Arc<StreamHub>>) -> Vec<StreamStats> {
    hub.stats()
}

pub fn builder() -> Builder<Wry> {
    Builder::new()
        .plugin_name(NAME)
        .commands(collect_commands![stats])
        .events(collect_events![StreamStateChanged])
        .typ::<VideoClientMsg>()
}
