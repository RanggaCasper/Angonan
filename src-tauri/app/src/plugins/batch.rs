use angonan_batch::{BatchService, Job, JobSpec, ScreenSize, WallpaperImage, WallpaperScreens};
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

/// Sets a picture per device, made by the wallpaper page.
#[tauri::command]
#[specta::specta]
async fn start_wallpaper(
    b: State<'_, Arc<BatchService>>,
    images: Vec<WallpaperImage>,
    screens: WallpaperScreens,
    concurrency: u32,
) -> AppResult<Job> {
    b.inner().start_wallpaper(images, screens, concurrency)
}

/// Devices that do not answer are left out.
#[tauri::command]
#[specta::specta]
async fn screen_sizes(b: State<'_, Arc<BatchService>>, ids: Vec<DeviceId>) -> AppResult<Vec<ScreenSize>> {
    Ok(b.screen_sizes(ids).await)
}

#[tauri::command]
#[specta::specta]
fn cancel(b: State<'_, Arc<BatchService>>, job_id: u32) -> AppResult<()> {
    b.cancel(job_id)
}

pub fn builder() -> Builder<Wry> {
    Builder::new()
        .plugin_name(NAME)
        .commands(collect_commands![list, start, start_wallpaper, screen_sizes, cancel])
        .events(collect_events![JobUpdated])
}
