use angonan_core::{AppResult, DeviceId};
use angonan_groups::{GroupsService, GroupsSnapshot};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;
use tauri::{State, Wry};
use tauri_specta::{Builder, collect_commands, collect_events};

pub const NAME: &str = "groups";

type Groups<'a> = State<'a, Arc<GroupsService>>;

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct GroupsUpdated(pub angonan_groups::GroupsChanged);

#[tauri::command]
#[specta::specta]
fn snapshot(g: Groups<'_>) -> AppResult<GroupsSnapshot> {
    g.snapshot()
}

#[tauri::command]
#[specta::specta]
fn create(g: Groups<'_>, name: String) -> AppResult<GroupsSnapshot> {
    g.create(&name)
}

#[tauri::command]
#[specta::specta]
fn rename(g: Groups<'_>, group_id: u32, name: String) -> AppResult<GroupsSnapshot> {
    g.rename(group_id, &name)
}

#[tauri::command]
#[specta::specta]
fn remove(g: Groups<'_>, group_id: u32) -> AppResult<GroupsSnapshot> {
    g.remove(group_id)
}

#[tauri::command]
#[specta::specta]
fn reorder(g: Groups<'_>, group_ids: Vec<u32>) -> AppResult<GroupsSnapshot> {
    g.reorder(&group_ids)
}

#[tauri::command]
#[specta::specta]
fn assign(g: Groups<'_>, group_id: u32, ids: Vec<DeviceId>) -> AppResult<GroupsSnapshot> {
    g.assign(group_id, &ids)
}

#[tauri::command]
#[specta::specta]
fn unassign(g: Groups<'_>, group_id: u32, ids: Vec<DeviceId>) -> AppResult<GroupsSnapshot> {
    g.unassign(group_id, &ids)
}

#[tauri::command]
#[specta::specta]
fn set_alias(g: Groups<'_>, id: DeviceId, alias: String) -> AppResult<GroupsSnapshot> {
    g.set_alias(&id, &alias)
}

#[tauri::command]
#[specta::specta]
fn set_labels(g: Groups<'_>, id: DeviceId, labels: Vec<String>) -> AppResult<GroupsSnapshot> {
    g.set_labels(&id, &labels)
}

pub fn builder() -> Builder<Wry> {
    Builder::new()
        .plugin_name(NAME)
        .commands(collect_commands![
            snapshot, create, rename, remove, reorder, assign, unassign, set_alias, set_labels
        ])
        .events(collect_events![GroupsUpdated])
}
