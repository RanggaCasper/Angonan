use angonan_core::AppResult;
use angonan_templates::{TemplatesService, TextTemplate};
use std::sync::Arc;
use tauri::{State, Wry};
use tauri_specta::{Builder, collect_commands};

pub const NAME: &str = "templates";

#[tauri::command]
#[specta::specta]
fn list(t: State<'_, Arc<TemplatesService>>) -> AppResult<Vec<TextTemplate>> {
    t.list()
}

#[tauri::command]
#[specta::specta]
fn save(
    t: State<'_, Arc<TemplatesService>>,
    id: Option<u32>,
    name: String,
    body: String,
) -> AppResult<Vec<TextTemplate>> {
    t.save(id, &name, &body)
}

#[tauri::command]
#[specta::specta]
fn remove(t: State<'_, Arc<TemplatesService>>, id: u32) -> AppResult<Vec<TextTemplate>> {
    t.remove(id)
}

pub fn builder() -> Builder<Wry> {
    Builder::new().plugin_name(NAME).commands(collect_commands![list, save, remove])
}
