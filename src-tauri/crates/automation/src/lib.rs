//! Recording and replaying input, sandboxed scripts, and schedules.

mod model;
mod recorder;
mod runner;
mod schedule;
mod script;
mod service;
mod store;

pub use model::*;
pub use service::{AutomationService, Ports};
