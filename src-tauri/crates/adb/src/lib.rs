//! ADB access and device tracking. Talks to the adb server over TCP; the adb
//! binary is only used to start that server.

mod client;
mod props;
mod service;
mod wire;

pub use service::{AdbConfig, AdbService};
