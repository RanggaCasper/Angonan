//! Input injection, master-target fan-out, text and screenshots.

mod events;
mod geometry;
mod handler;
mod hub;
mod protocol;
mod screenshot;
mod session;
mod sync;
mod text;

pub use events::{
    ControlLifecycle, ControlState, InputClientMsg, KeyAction, KeyPhase, SyncState, SyncTarget,
    SyncTargetStatus, TextResult, TextStatus, TouchPhase,
};
pub use handler::InputHandler;
pub use hub::ControlHub;
pub use screenshot::ScreenshotResult;
pub use sync::SyncManager;
