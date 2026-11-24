//! Traits through which modules reach capabilities owned by other modules.
//! Implementations are injected by the `app` crate.

use crate::{AppResult, Device, DeviceId, InputAction, VideoProfile};
use async_trait::async_trait;
use bytes::Bytes;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc;

pub trait Duplex: AsyncRead + AsyncWrite + Send + Unpin {}
impl<T: AsyncRead + AsyncWrite + Send + Unpin> Duplex for T {}
pub type BoxedDuplex = Box<dyn Duplex>;

/// Current view of connected devices.
pub trait DeviceDirectory: Send + Sync {
    fn list(&self) -> Vec<Device>;
    fn get(&self, id: &DeviceId) -> Option<Device>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellOutput {
    /// stdout and stderr, interleaved.
    pub output: Vec<u8>,
    pub exit_code: i32,
}

impl ShellOutput {
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.output).into_owned()
    }
}

/// Called with bytes done and bytes in total.
pub type Progress = Arc<dyn Fn(u64, u64) + Send + Sync>;

#[async_trait]
pub trait AdbPort: Send + Sync {
    async fn shell(&self, id: &DeviceId, command: &str) -> AppResult<ShellOutput>;
    /// Like `shell`, for commands that take long.
    async fn shell_within(&self, id: &DeviceId, command: &str, limit: Duration) -> AppResult<ShellOutput>;
    /// Binary-safe output without a PTY (`exec:`).
    async fn exec_out(&self, id: &DeviceId, command: &str) -> AppResult<Vec<u8>>;
    async fn push(&self, id: &DeviceId, data: &[u8], remote: &str, mode: u32) -> AppResult<()>;
    async fn push_file(&self, id: &DeviceId, local: &Path, remote: &str, progress: Progress)
    -> AppResult<()>;
    /// Writes to `local` only after everything arrived.
    async fn pull_file(&self, id: &DeviceId, remote: &str, local: &Path, progress: Progress)
    -> AppResult<()>;
    /// Raw device service, e.g. `localabstract:name` or `shell:cmd`.
    async fn open(&self, id: &DeviceId, service: &str) -> AppResult<BoxedDuplex>;
}

/// What to start on the device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MirrorOptions {
    pub video: Option<VideoProfile>,
    pub power_on: bool,
}

pub struct MirrorConnection {
    pub video: Option<BoxedDuplex>,
    pub control: BoxedDuplex,
    /// Keeps the server process alive; dropping it stops the server.
    pub server: Box<dyn Send + Sync>,
}

/// Starts the on-device mirroring server.
#[async_trait]
pub trait MirrorServerPort: Send + Sync {
    async fn start(&self, id: &DeviceId, options: MirrorOptions) -> AppResult<MirrorConnection>;
}

/// Performs input on one device.
#[async_trait]
pub trait InputPort: Send + Sync {
    /// Makes sure input can be given without delay.
    async fn prepare(&self, id: &DeviceId) -> AppResult<()>;
    async fn perform(&self, id: &DeviceId, action: &InputAction) -> AppResult<()>;
    /// Lifts every finger.
    fn release(&self, id: &DeviceId);
    async fn screenshot(&self, id: &DeviceId) -> AppResult<PathBuf>;
}

/// Members of groups.
pub trait GroupDirectory: Send + Sync {
    /// `None` when the group does not exist.
    fn members(&self, group: u32) -> AppResult<Option<Vec<DeviceId>>>;
}

#[derive(Debug, Clone, PartialEq)]
pub enum SqlValue {
    Null,
    Int(i64),
    Real(f64),
    Text(String),
}

impl SqlValue {
    pub fn as_text(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s),
            _ => None,
        }
    }
    pub fn as_int(&self) -> Option<i64> {
        match self {
            Self::Int(i) => Some(*i),
            _ => None,
        }
    }
}

impl From<String> for SqlValue {
    fn from(s: String) -> Self {
        Self::Text(s)
    }
}
impl From<&str> for SqlValue {
    fn from(s: &str) -> Self {
        Self::Text(s.into())
    }
}
impl From<i64> for SqlValue {
    fn from(i: i64) -> Self {
        Self::Int(i)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Migration {
    pub version: u32,
    pub sql: &'static str,
}

/// Minimal SQL access. Each module owns tables prefixed with its namespace.
pub trait Database: Send + Sync {
    fn migrate(&self, namespace: &str, migrations: &[Migration]) -> AppResult<()>;
    fn execute(&self, sql: &str, params: &[SqlValue]) -> AppResult<usize>;
    fn query(&self, sql: &str, params: &[SqlValue]) -> AppResult<Vec<Vec<SqlValue>>>;
    /// All statements or none.
    fn transaction(&self, statements: &[(&str, Vec<SqlValue>)]) -> AppResult<()>;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RealtimeOut {
    Binary(Bytes),
    Text(String),
}

/// One authenticated realtime client connection.
pub struct RealtimeConn {
    pub incoming: mpsc::Receiver<String>,
    pub outgoing: mpsc::Sender<RealtimeOut>,
}

/// Serves one role on the local realtime socket.
#[async_trait]
pub trait RealtimeHandler: Send + Sync {
    fn role(&self) -> &'static str;
    /// Returns when `conn.incoming` ends.
    async fn serve(&self, conn: RealtimeConn);
}
