use crate::client::AdbClient;
use crate::health::{self, DeviceHealth};
use crate::props::{self, Props};
use crate::wire::{self, Entry};
use crate::wireless::{self, WirelessService};
use angonan_core::ports::{AdbPort, DeviceDirectory};
use angonan_core::{
    AdbStatus, AppError, AppResult, Device, DeviceId, DeviceSnapshot, DeviceState, DevicesChanged, EventBus,
};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::process::Command;
use tokio::sync::{Notify, Semaphore};

const MIN_API: u32 = 23;
const BATTERY_INTERVAL: Duration = Duration::from_secs(60);
const HEALTH_TIMEOUT: Duration = Duration::from_secs(5);
const RETRY_MAX: Duration = Duration::from_secs(5);
const PARALLEL_PROBES: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdbConfig {
    pub port: u16,
    /// adb binary used to start the server. `None`: only use a running server.
    pub binary: Option<PathBuf>,
}

#[derive(Default)]
struct Registry {
    rev: u32,
    devices: BTreeMap<DeviceId, Device>,
}

/// Tracks devices and owns the adb server connection.
pub struct AdbService {
    client: Arc<AdbClient>,
    config: Mutex<AdbConfig>,
    registry: RwLock<Registry>,
    status: RwLock<AdbStatus>,
    bus: EventBus,
    reconnect: Notify,
    probes: Semaphore,
}

impl AdbService {
    pub fn new(config: AdbConfig, bus: EventBus) -> Arc<Self> {
        Arc::new(Self {
            client: Arc::new(AdbClient::new(config.port)),
            status: RwLock::new(AdbStatus { running: false, port: config.port, detail: None }),
            config: Mutex::new(config),
            registry: RwLock::default(),
            bus,
            reconnect: Notify::new(),
            probes: Semaphore::new(PARALLEL_PROBES),
        })
    }

    pub fn port(&self) -> Arc<dyn AdbPort> {
        self.client.clone()
    }

    pub fn status(&self) -> AdbStatus {
        self.status.read().expect("poisoned").clone()
    }

    pub fn snapshot(&self) -> DeviceSnapshot {
        let r = self.registry.read().expect("poisoned");
        DeviceSnapshot { rev: r.rev, devices: r.devices.values().cloned().collect() }
    }

    /// Applies new settings; reconnects only if something changed.
    pub fn reconfigure(&self, config: AdbConfig) {
        let mut current = self.config.lock().expect("poisoned");
        if *current != config {
            self.client.set_port(config.port);
            *current = config;
            self.reconnect.notify_one();
        }
    }

    /// Kills the adb server and connects again. Affects every adb client on this PC.
    pub async fn restart_server(&self) -> AppResult<AdbStatus> {
        if let Ok(mut sock) = wire::connect(self.client.port()).await {
            let _ = wire::request(&mut sock, "host:kill", None).await;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
        self.ensure_server().await?;
        self.reconnect.notify_one();
        Ok(self.status())
    }

    /// Switches a USB device to wireless and connects to it. Returns its address.
    pub async fn wireless_enable(&self, id: &DeviceId) -> AppResult<String> {
        let out = self.client.shell(id, "ip -f inet addr show").await?.text();
        let ip =
            wireless::parse_wlan_ip(&out).ok_or_else(|| AppError::adb("the device has no Wi-Fi address"))?;
        wireless::enable(self.client.port(), id, ip).await
    }

    pub async fn wireless_connect(&self, address: &str) -> AppResult<()> {
        wireless::connect(self.client.port(), address).await
    }

    pub async fn wireless_disconnect(&self, id: &DeviceId) -> AppResult<()> {
        wireless::disconnect(self.client.port(), id.as_str()).await
    }

    pub async fn wireless_pair(&self, address: &str, code: &str) -> AppResult<()> {
        wireless::pair(self.client.port(), address, code).await
    }

    /// Devices announcing themselves on the LAN.
    pub async fn wireless_services(&self) -> AppResult<Vec<WirelessService>> {
        wireless::services(self.client.port()).await
    }

    pub async fn refresh(self: &Arc<Self>, id: &DeviceId) -> AppResult<Device> {
        let known = self.get(id).ok_or_else(|| AppError::DeviceNotFound { id: id.clone() })?;
        if matches!(known.state, DeviceState::Online | DeviceState::Unsupported) {
            let out = self.client.shell(id, props::PROPS_COMMAND).await?;
            self.apply_props(id, props::parse(&out.text()));
        }
        self.get(id).ok_or_else(|| AppError::DeviceNotFound { id: id.clone() })
    }

    /// Temperatures and battery current, read on demand. Nothing polls this in the background.
    pub async fn health(&self, id: &DeviceId) -> AppResult<DeviceHealth> {
        let out = self.client.shell_within(id, health::HEALTH_COMMAND, HEALTH_TIMEOUT).await?;
        Ok(health::parse(&out.text()))
    }

    /// Runs forever: connects, tracks, reconnects with backoff.
    pub async fn run(self: Arc<Self>) {
        let mut delay = Duration::from_millis(250);
        let battery = {
            let this = self.clone();
            async move {
                loop {
                    tokio::time::sleep(BATTERY_INTERVAL).await;
                    for d in this.list().into_iter().filter(|d| d.state == DeviceState::Online) {
                        this.spawn_probe(d.id);
                    }
                }
            }
        };
        let track = async {
            loop {
                let outcome = match self.ensure_server().await {
                    Ok(()) => tokio::select! {
                        r = self.track(&mut delay) => r,
                        _ = self.reconnect.notified() => Err(AppError::adb("reconnecting")),
                    },
                    Err(e) => Err(e),
                };
                if let Err(e) = outcome {
                    tracing::warn!("adb: {e}");
                    self.apply_list(Vec::new());
                    self.set_status(false, Some(e.to_string()));
                }
                tokio::time::sleep(delay).await;
                delay = (delay * 2).min(RETRY_MAX);
            }
        };
        tokio::join!(battery, track);
    }

    async fn ensure_server(&self) -> AppResult<()> {
        let port = self.client.port();
        // Any server already listening is used as is, whatever its version.
        if wire::connect(port).await.is_ok() {
            return Ok(());
        }
        let binary = self.config.lock().expect("poisoned").binary.clone();
        let Some(binary) = binary else {
            return Err(AppError::adb(format!("no adb server on port {port}")));
        };
        let mut cmd = Command::new(&binary);
        cmd.args(["-P", &port.to_string(), "start-server"]).kill_on_drop(true);
        #[cfg(windows)]
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        let status = tokio::time::timeout(
            Duration::from_secs(20),
            cmd.stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status(),
        )
        .await
        .map_err(|_| AppError::adb("start-server timeout"))?
        .map_err(|e| AppError::adb(format!("{}: {e}", binary.display())))?;
        if !status.success() {
            return Err(AppError::adb(format!("start-server exited with {status}")));
        }
        Ok(())
    }

    async fn track(self: &Arc<Self>, delay: &mut Duration) -> AppResult<()> {
        let mut sock = wire::connect(self.client.port()).await?;
        wire::request(&mut sock, "host:track-devices-l", None).await?;
        self.set_status(true, None);
        *delay = Duration::from_millis(250);
        loop {
            let list = wire::read_block(&mut sock).await?;
            for id in self.apply_list(wire::parse_devices(&list)) {
                self.spawn_probe(id);
            }
        }
    }

    fn set_status(&self, running: bool, detail: Option<String>) {
        let next = AdbStatus { running, port: self.client.port(), detail };
        let mut current = self.status.write().expect("poisoned");
        if *current != next {
            *current = next.clone();
            drop(current);
            self.bus.publish(next);
        }
    }

    /// Replaces the device list; returns devices that just came online.
    fn apply_list(&self, entries: Vec<Entry>) -> Vec<DeviceId> {
        let mut r = self.registry.write().expect("poisoned");
        let mut upserted = Vec::new();
        let mut fresh = Vec::new();
        let seen: BTreeMap<DeviceId, Entry> =
            entries.into_iter().map(|e| (DeviceId::new(e.serial.clone()), e)).collect();
        let removed: Vec<DeviceId> = r.devices.keys().filter(|id| !seen.contains_key(id)).cloned().collect();
        for id in &removed {
            tracing::info!("device {id}: gone from adb");
            r.devices.remove(id);
            self.client.forget(id);
        }
        for (id, e) in seen {
            let state = match e.state.as_str() {
                "device" => DeviceState::Online,
                "unauthorized" | "authorizing" | "no permissions" => DeviceState::Unauthorized,
                _ => DeviceState::Offline,
            };
            let old = r.devices.get(&id);
            // "unsupported" is an online device that was already probed.
            let same = old.is_some_and(|d| {
                d.state == state || (d.state == DeviceState::Unsupported && state == DeviceState::Online)
            });
            if same {
                continue;
            }
            // Logged so that a disconnect can be told apart from a stream that died on its own.
            tracing::info!("device {id}: {:?} -> {state:?} ({})", old.map(|d| d.state), e.state);
            let transport = props::transport_of(&id);
            let mut device = old.cloned().unwrap_or(Device {
                id: id.clone(),
                model: None,
                manufacturer: None,
                android_version: None,
                api_level: None,
                sims: Vec::new(),
                battery: None,
                state,
                transport,
            });
            device.state = state;
            device.model = device.model.or(e.model);
            if state == DeviceState::Online {
                self.client.forget(&id);
                fresh.push(id.clone());
            }
            upserted.push(device.clone());
            r.devices.insert(id, device);
        }
        self.commit(r, upserted, removed);
        fresh
    }

    fn apply_props(&self, id: &DeviceId, p: Props) {
        let mut r = self.registry.write().expect("poisoned");
        let Some(device) = r.devices.get_mut(id) else { return };
        let before = device.clone();
        device.model = p.model.or(device.model.take());
        device.manufacturer = p.manufacturer.or(device.manufacturer.take());
        device.android_version = p.android_version.or(device.android_version.take());
        device.api_level = p.api_level.or(device.api_level);
        // Taken as read, so a removed card disappears.
        device.sims = p.sims;
        device.battery = p.battery.or(device.battery);
        if matches!(device.state, DeviceState::Online) && device.api_level.is_some_and(|a| a < MIN_API) {
            device.state = DeviceState::Unsupported;
        }
        if *device != before {
            let changed = device.clone();
            self.commit(r, vec![changed], Vec::new());
        }
    }

    fn commit(
        &self,
        mut r: std::sync::RwLockWriteGuard<'_, Registry>,
        upserted: Vec<Device>,
        removed: Vec<DeviceId>,
    ) {
        if upserted.is_empty() && removed.is_empty() {
            return;
        }
        r.rev = r.rev.wrapping_add(1);
        // Published while the lock is held so events keep revision order.
        self.bus.publish(DevicesChanged { rev: r.rev, upserted, removed });
    }

    fn spawn_probe(self: &Arc<Self>, id: DeviceId) {
        let this = self.clone();
        tokio::spawn(async move {
            let Ok(_permit) = this.probes.acquire().await else { return };
            // A phone that just connected may not answer immediately.
            for attempt in 1..=3u64 {
                match this.client.shell(&id, props::PROPS_COMMAND).await {
                    Ok(out) => return this.apply_props(&id, props::parse(&out.text())),
                    Err(e) => tracing::debug!("probe {id} attempt {attempt}: {e}"),
                }
                if this.get(&id).is_none_or(|d| d.state != DeviceState::Online) {
                    return;
                }
                tokio::time::sleep(Duration::from_millis(500 * attempt)).await;
            }
        });
    }
}

impl DeviceDirectory for AdbService {
    fn list(&self) -> Vec<Device> {
        self.registry.read().expect("poisoned").devices.values().cloned().collect()
    }

    fn get(&self, id: &DeviceId) -> Option<Device> {
        self.registry.read().expect("poisoned").devices.get(id).cloned()
    }
}
