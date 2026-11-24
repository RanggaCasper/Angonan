use angonan_core::{AppError, AppResult, DeviceId, InputAction};
use serde::{Deserialize, Serialize};
use specta::Type;

pub const NAME_MAX: usize = 80;
pub const CODE_MAX: usize = 200_000;
pub const LOOPS_MAX: u32 = 10_000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MacroStep {
    /// Pause before the action.
    pub delay_ms: u32,
    pub action: InputAction,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MacroInfo {
    pub id: u32,
    pub name: String,
    pub steps: u32,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Script {
    pub id: u32,
    pub name: String,
    pub code: String,
}

/// What to run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Source {
    Macro {
        id: u32,
    },
    Script {
        id: u32,
    },
    /// Unsaved script from the editor.
    Code {
        code: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunSpec {
    pub source: Source,
    pub targets: Vec<DeviceId>,
    pub loops: u32,
    /// Macro playback speed; 1 is as recorded.
    pub speed: f32,
}

impl RunSpec {
    pub fn validate(&self) -> AppResult<()> {
        if self.targets.is_empty() {
            return Err(AppError::validation("targets", "empty"));
        }
        if !(1..=LOOPS_MAX).contains(&self.loops) {
            return Err(AppError::validation("loops", &format!("1..{LOOPS_MAX}")));
        }
        if !(0.25..=4.0).contains(&self.speed) {
            return Err(AppError::validation("speed", "0.25..4"));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RunStatus {
    Running,
    Ok,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeviceRun {
    pub device: DeviceId,
    pub status: RunStatus,
    pub loops_done: u32,
    pub error: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: u32,
    pub name: String,
    pub loops: u32,
    /// `Failed` when any device failed.
    pub status: RunStatus,
    pub started_at: f64,
    pub devices: Vec<DeviceRun>,
}

/// A run appeared or ended (`device` empty), or one device changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RunUpdate {
    pub run_id: u32,
    pub status: RunStatus,
    pub run: Option<Run>,
    pub device: Option<DeviceRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub run_id: u32,
    pub device: DeviceId,
    pub line: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecorderState {
    pub device: Option<DeviceId>,
    pub steps: u32,
    pub duration_ms: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Timing {
    /// Milliseconds since 1970.
    Once { at: f64 },
    /// Five-field cron expression in local time.
    Cron { expression: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Audience {
    Group { id: u32 },
    Devices { ids: Vec<DeviceId> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScheduleSpec {
    pub name: String,
    pub enabled: bool,
    pub source: Source,
    pub audience: Audience,
    pub timing: Timing,
    pub loops: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ScheduleResult {
    Started,
    /// Angonan was not running at that time.
    Missed,
    /// The previous run had not finished.
    Skipped,
    /// Nothing to run on, or the macro, script or group is gone.
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Schedule {
    pub id: u32,
    pub spec: ScheduleSpec,
    pub next_at: Option<f64>,
    pub last_at: Option<f64>,
    pub last_result: Option<ScheduleResult>,
}

/// The stored macros, scripts or schedules changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct LibraryChanged {}

pub(crate) fn check_name(name: &str) -> AppResult<String> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > NAME_MAX {
        return Err(AppError::validation("name", &format!("1..{NAME_MAX}")));
    }
    Ok(name.to_owned())
}

pub(crate) fn duration(steps: &[MacroStep]) -> u32 {
    steps.iter().fold(0u32, |sum, s| sum.saturating_add(s.delay_ms))
}
