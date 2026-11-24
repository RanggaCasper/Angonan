//! ADB access and device tracking. Talks to the adb server over TCP; the adb
//! binary is only used to start that server.

mod client;
mod props;
mod service;
mod wire;
mod wireless;

pub use service::{AdbConfig, AdbService};
pub use wireless::{WirelessKind, WirelessService};
