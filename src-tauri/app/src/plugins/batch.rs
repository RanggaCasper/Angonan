use angonan_batch::{BatchService, Job, JobSpec};
use angonan_core::{AppResult, DeviceId};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;
use tauri::{State, Wry};
use tauri_specta::{Builder, collect_commands, collect_events};

pub const NAME: &str = "batch";

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct JobUpdated(pub angonan_batch::JobUpdate);

#[tauri::command]
#[specta::specta]
fn list(b: State<'_, Arc<BatchService>>) -> Vec<Job> {
    b.list()
}

// Async so that spawned work runs inside the Tokio runtime.
#[tauri::command]
#[specta::specta]
async fn start(
    b: State<'_, Arc<BatchService>>,
    spec: JobSpec,
    targets: Vec<DeviceId>,
    concurrency: u32,
) -> AppResult<Job> {
    b.inner().start(spec, targets, concurrency)
}

#[tauri::command]
#[specta::specta]
fn cancel(b: State<'_, Arc<BatchService>>, job_id: u32) -> AppResult<()> {
    b.cancel(job_id)
}

pub fn builder() -> Builder<Wry> {
    Builder::new()
        .plugin_name(NAME)
        .commands(collect_commands![list, start, cancel])
        .events(collect_events![JobUpdated])
}
