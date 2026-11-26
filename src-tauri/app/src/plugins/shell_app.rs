use angonan_core::{AppError, AppResult, DeviceId};
use angonan_realtime::{RealtimeEndpoint, RealtimeHello};
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::async_runtime::Mutex;
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindowBuilder, Wry};
use tauri_specta::{Builder, collect_commands};

pub const NAME: &str = "shell-app";

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct ModuleInfo {
    pub name: String,
    pub enabled: bool,
}

/// Modules of this build.
pub fn modules() -> Vec<ModuleInfo> {
    [
        ("mirror", cfg!(feature = "mirror")),
        ("control", cfg!(feature = "control")),
        ("sync", cfg!(feature = "sync")),
        ("templates", cfg!(feature = "templates")),
        ("groups", cfg!(feature = "groups")),
        ("batch", cfg!(feature = "batch")),
        ("automation", cfg!(feature = "automation")),
    ]
    .into_iter()
    .map(|(name, enabled)| ModuleInfo { name: name.into(), enabled })
    .collect()
}

#[tauri::command]
#[specta::specta]
fn get_modules() -> Vec<ModuleInfo> {
    modules()
}

#[tauri::command]
#[specta::specta]
fn get_realtime_endpoint(endpoint: State<'_, RealtimeEndpoint>) -> RealtimeEndpoint {
    endpoint.inner().clone()
}

fn label(id: &DeviceId) -> String {
    // Window labels allow few characters; serials may contain any.
    let hex: String = id.as_str().bytes().map(|b| format!("{b:02x}")).collect();
    format!("control-{hex}")
}

/// Windows opened at the same time would otherwise close each other.
static OPENING: Mutex<()> = Mutex::const_new(());

/// Only one control window exists: opening a device closes the window, and so the
/// full-size video, of the one before.
// Async: creating a window from a sync command deadlocks on Windows.
#[tauri::command]
#[specta::specta]
async fn open_control_window(app: AppHandle, id: DeviceId, title: String) -> AppResult<()> {
    let _one = OPENING.lock().await;
    let label = label(&id);
    if let Some(w) = app.get_webview_window(&label) {
        let _ = w.unminimize();
        return w.set_focus().map_err(AppError::internal);
    }
    let query: String = id.as_str().bytes().map(|b| format!("%{b:02X}")).collect();
    WebviewWindowBuilder::new(&app, &label, WebviewUrl::App(format!("control?id={query}").into()))
        .title(format!("{title} - Angonan"))
        .inner_size(460.0, 900.0)
        .min_inner_size(320.0, 420.0)
        .theme(Some(tauri::Theme::Dark))
        .background_color(tauri::window::Color(0x0b, 0x15, 0x12, 0xff))
        .build()
        .map_err(AppError::internal)?;
    // Afterwards, so that a failure leaves the old window in place.
    for (l, w) in app.webview_windows() {
        if l.starts_with("control-")
            && l != label
            && let Err(e) = w.destroy()
        {
            tracing::warn!("cannot close {l}: {e}");
        }
    }
    Ok(())
}

#[tauri::command]
#[specta::specta]
async fn close_control_window(app: AppHandle, id: DeviceId) -> AppResult<()> {
    match app.get_webview_window(&label(&id)) {
        Some(w) => w.close().map_err(AppError::internal),
        None => Ok(()),
    }
}

pub fn builder() -> Builder<Wry> {
    Builder::new()
        .plugin_name(NAME)
        .commands(collect_commands![
            get_modules,
            get_realtime_endpoint,
            open_control_window,
            close_control_window
        ])
        .typ::<RealtimeHello>()
        .typ::<AppError>()
}
