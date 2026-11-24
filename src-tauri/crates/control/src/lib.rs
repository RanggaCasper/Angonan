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
    ControlLifecycle, ControlState, InputClientMsg, SyncState, SyncTarget, SyncTargetStatus, TextResult,
    TextStatus,
};
pub use handler::InputHandler;
pub use hub::{ControlHub, InputDriver};
pub use screenshot::ScreenshotResult;
pub use sync::SyncManager;
