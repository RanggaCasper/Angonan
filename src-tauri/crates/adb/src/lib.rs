//! ADB access and device tracking. Talks to the adb server over TCP; the adb
//! binary is only used to start that server.

mod client;
mod health;
mod props;
mod service;
mod wire;
mod wireless;

pub use health::{Charger, DeviceHealth};
pub use service::{AdbConfig, AdbService};
pub use wireless::{WirelessKind, WirelessService};
