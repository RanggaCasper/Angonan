//! Mirroring server sessions and video distribution.

mod hub;
mod protocol;
mod server;
mod wire;

pub use hub::{StreamHub, StreamLifecycle, StreamState, StreamStats, VideoHandler};
pub use server::{SCRCPY_VERSION, ScrcpyServer};
pub use wire::{FrameKind, ProfileKind, VideoClientMsg};
