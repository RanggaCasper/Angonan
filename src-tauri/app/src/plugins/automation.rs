use angonan_automation::{
    AutomationService, MacroInfo, RecorderState, Run, RunSpec, Schedule, ScheduleSpec, Script,
};
use angonan_core::{AppResult, DeviceId};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::sync::Arc;
use tauri::{State, Wry};
use tauri_specta::{Builder, collect_commands, collect_events};

pub const NAME: &str = "automation";

type Automation<'a> = State<'a, Arc<AutomationService>>;

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct RunUpdated(pub angonan_automation::RunUpdate);

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct ScriptLogged(pub angonan_automation::LogLine);

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct RecorderChanged(pub RecorderState);

#[derive(Debug, Clone, Serialize, Deserialize, Type, tauri_specta::Event)]
pub struct LibraryUpdated(pub angonan_automation::LibraryChanged);

#[tauri::command]
#[specta::specta]
fn recorder_state(a: Automation<'_>) -> RecorderState {
    a.recorder_state()
}

#[tauri::command]
#[specta::specta]
async fn record_start(a: Automation<'_>, id: DeviceId) -> AppResult<RecorderState> {
    a.record_start(id).await
}

/// Without a name the recording is discarded.
#[tauri::command]
#[specta::specta]
fn record_stop(a: Automation<'_>, name: Option<String>) -> AppResult<()> {
    a.record_stop(name)
}

#[tauri::command]
#[specta::specta]
fn macros(a: Automation<'_>) -> AppResult<Vec<MacroInfo>> {
    a.macros()
}

#[tauri::command]
#[specta::specta]
fn rename_macro(a: Automation<'_>, macro_id: u32, name: String) -> AppResult<()> {
    a.rename_macro(macro_id, &name)
}

#[tauri::command]
#[specta::specta]
fn remove_macro(a: Automation<'_>, macro_id: u32) -> AppResult<()> {
    a.remove_macro(macro_id)
}

#[tauri::command]
#[specta::specta]
fn scripts(a: Automation<'_>) -> AppResult<Vec<Script>> {
    a.scripts()
}

/// Returns the id.
#[tauri::command]
#[specta::specta]
fn save_script(a: Automation<'_>, script_id: Option<u32>, name: String, code: String) -> AppResult<u32> {
    a.save_script(script_id, &name, &code)
}

#[tauri::command]
#[specta::specta]
fn remove_script(a: Automation<'_>, script_id: u32) -> AppResult<()> {
    a.remove_script(script_id)
}

#[tauri::command]
#[specta::specta]
fn runs(a: Automation<'_>) -> Vec<Run> {
    a.runs()
}

#[tauri::command]
#[specta::specta]
fn run_log(a: Automation<'_>, run_id: u32, id: DeviceId) -> Vec<String> {
    a.run_log(run_id, &id)
}

// Async so that spawned work runs inside the Tokio runtime.
#[tauri::command]
#[specta::specta]
async fn start_run(a: Automation<'_>, spec: RunSpec) -> AppResult<Run> {
    a.start(spec)
}

#[tauri::command]
#[specta::specta]
fn cancel_run(a: Automation<'_>, run_id: u32) -> AppResult<()> {
    a.cancel(run_id)
}

#[tauri::command]
#[specta::specta]
fn schedules(a: Automation<'_>) -> AppResult<Vec<Schedule>> {
    a.schedules()
}

#[tauri::command]
#[specta::specta]
fn save_schedule(a: Automation<'_>, schedule_id: Option<u32>, spec: ScheduleSpec) -> AppResult<()> {
    a.save_schedule(schedule_id, spec)
}

#[tauri::command]
#[specta::specta]
fn remove_schedule(a: Automation<'_>, schedule_id: u32) -> AppResult<()> {
    a.remove_schedule(schedule_id)
}

pub fn builder() -> Builder<Wry> {
    Builder::new()
        .plugin_name(NAME)
        .commands(collect_commands![
            recorder_state,
            record_start,
            record_stop,
            macros,
            rename_macro,
            remove_macro,
            scripts,
            save_script,
            remove_script,
            runs,
            run_log,
            start_run,
            cancel_run,
            schedules,
            save_schedule,
            remove_schedule
        ])
        .events(collect_events![RunUpdated, ScriptLogged, RecorderChanged, LibraryUpdated])
}
