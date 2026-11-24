//! Shared types, errors, event bus, configuration and the port traits that
//! feature crates use to reach each other. `core` knows no feature crate.

pub mod apps;
mod bus;
mod config;
mod error;
mod input;
pub mod ports;
mod types;

pub use bus::{Event, EventBus};
pub use config::{AdbSettings, PerformanceSettings, Settings, SettingsChanged, SettingsStore, VideoProfile};
pub use error::{AppError, AppResult};
pub use input::{InputAction, InputObserved, KeyAction, KeyPhase, TouchPhase};
pub use types::*;
