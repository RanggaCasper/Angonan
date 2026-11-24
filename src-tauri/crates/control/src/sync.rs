use crate::events::{ControlState, SyncState, SyncTarget, SyncTargetStatus};
use crate::hub::ControlHub;
use crate::session::Lease;
use angonan_core::{AppError, AppResult, DeviceId, DeviceState, DevicesChanged, InputAction, InputObserved};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::sync::Semaphore;
use tokio::sync::broadcast::error::RecvError;

const RECONNECT: Duration = Duration::from_secs(4);
const PARALLEL: usize = 16;

/// Master-target mode: what happens on the master happens on every target.
pub struct SyncManager {
    hub: Arc<ControlHub>,
    state: RwLock<SyncState>,
    leases: Mutex<HashMap<DeviceId, Lease>>,
    opening: Arc<Semaphore>,
}

impl SyncManager {
    pub fn new(hub: Arc<ControlHub>) -> Arc<Self> {
        Arc::new(Self {
            hub,
            state: RwLock::default(),
            leases: Mutex::default(),
            opening: Arc::new(Semaphore::new(PARALLEL)),
        })
    }

    /// Keeps target states current and reconnects lost ones. Runs forever.
    pub async fn run(self: Arc<Self>) {
        let mut devices = self.hub.bus().subscribe::<DevicesChanged>();
        let mut control = self.hub.bus().subscribe::<ControlState>();
        let mut tick = tokio::time::interval(RECONNECT);
        loop {
            let closed = tokio::select! {
                e = devices.recv() => matches!(e, Err(RecvError::Closed)),
                e = control.recv() => matches!(e, Err(RecvError::Closed)),
                _ = tick.tick() => { self.connect_all(true); false }
            };
            if closed {
                return;
            }
            self.update(|_| {});
        }
    }

    pub fn state(&self) -> SyncState {
        self.state.read().expect("poisoned").clone()
    }

    pub fn start(self: &Arc<Self>, master: DeviceId, targets: Vec<DeviceId>) -> AppResult<SyncState> {
        if self.hub.device(&master).is_none() {
            return Err(AppError::DeviceNotFound { id: master });
        }
        self.stop();
        let state = self.update(|s| {
            s.active = true;
            s.targets = clean(&master, targets);
            s.master = Some(master);
        });
        self.connect_all(false);
        Ok(state)
    }

    pub fn update_targets(self: &Arc<Self>, targets: Vec<DeviceId>) -> AppResult<SyncState> {
        let current = self.state();
        let Some(master) = current.master.filter(|_| current.active) else {
            return Err(AppError::validation("sync", "not active"));
        };
        let next = clean(&master, targets);
        for t in current.targets.iter().filter(|t| !next.iter().any(|n| n.id == t.id)) {
            self.release(&t.id);
        }
        let state = self.update(|s| s.targets = next);
        self.connect_all(false);
        Ok(state)
    }

    pub fn stop(&self) -> SyncState {
        let targets = self.state().targets;
        let state = self.update(|s| {
            s.active = false;
            s.master = None;
            s.targets.clear();
        });
        for t in targets {
            self.release(&t.id);
        }
        self.leases.lock().expect("poisoned").clear();
        state
    }

    /// A target leaving mid-gesture must not keep a finger on the screen.
    fn release(&self, id: &DeviceId) {
        if let Some(s) = self.hub.existing(id) {
            s.release_all();
        }
        self.leases.lock().expect("poisoned").remove(id);
    }

    /// Sends input to a device and, if it is the master, to every target.
    pub(crate) fn dispatch(&self, id: &DeviceId, event: &InputAction) {
        self.hub.bus().publish(InputObserved { id: id.clone(), action: event.clone() });
        if let Some(s) = self.hub.existing(id) {
            s.input(event);
        }
        let state = self.state.read().expect("poisoned");
        if !state.active || state.master.as_ref() != Some(id) {
            return;
        }
        for t in &state.targets {
            if let Some(s) = self.hub.existing(&t.id) {
                s.input(event);
            }
        }
    }

    /// The device itself, plus its targets while it is the master.
    pub fn audience(&self, id: &DeviceId) -> Vec<DeviceId> {
        let state = self.state();
        let mut out = vec![id.clone()];
        if state.active && state.master.as_ref() == Some(id) {
            out.extend(state.targets.into_iter().map(|t| t.id));
        }
        out
    }

    /// Lifts fingers on a device and on its targets.
    pub(crate) fn release_input(&self, id: &DeviceId) {
        if let Some(s) = self.hub.existing(id) {
            s.release_all();
        }
        let state = self.state();
        if state.active && state.master.as_ref() == Some(id) {
            for t in &state.targets {
                if let Some(s) = self.hub.existing(&t.id) {
                    s.release_all();
                }
            }
        }
    }

    fn connect_all(self: &Arc<Self>, refresh_sizes: bool) {
        let state = self.state();
        if !state.active {
            return;
        }
        for id in state.master.into_iter().chain(state.targets.into_iter().map(|t| t.id)) {
            let this = self.clone();
            tokio::spawn(async move {
                let Ok(_permit) = this.opening.clone().acquire_owned().await else { return };
                let known = this.hub.existing(&id).is_some();
                if known && !refresh_sizes {
                    this.hold(&id);
                } else if let Ok(session) = this.hub.ensure(&id).await {
                    if known {
                        this.hub.refresh_size(&session).await;
                    }
                    this.hold(&id);
                }
                this.update(|_| {});
            });
        }
    }

    fn hold(&self, id: &DeviceId) {
        let state = self.state();
        let wanted =
            state.active && (state.master.as_ref() == Some(id) || state.targets.iter().any(|t| t.id == *id));
        if let Some(s) = self.hub.existing(id).filter(|_| wanted) {
            self.leases.lock().expect("poisoned").insert(id.clone(), s.lease());
        }
    }

    /// Applies a change, recomputes target states and publishes if anything differs.
    fn update(&self, change: impl FnOnce(&mut SyncState)) -> SyncState {
        let mut state = self.state.write().expect("poisoned");
        let mut next = state.clone();
        change(&mut next);
        let master = next.master.as_ref().and_then(|m| self.hub.existing(m)).map(|s| s.size());
        for t in &mut next.targets {
            let online = self.hub.device(&t.id).is_some_and(|d| d.state == DeviceState::Online);
            t.status = match (online, self.hub.existing(&t.id), master) {
                (false, ..) => SyncTargetStatus::Offline,
                (true, None, _) => SyncTargetStatus::NoControl,
                (true, Some(s), Some(m)) if s.size().is_landscape() != m.is_landscape() => {
                    SyncTargetStatus::RotationMismatch
                }
                _ => SyncTargetStatus::Ok,
            };
        }
        if next != *state {
            next.rev = state.rev.wrapping_add(1);
            *state = next.clone();
            // Published while locked so events keep revision order.
            self.hub.bus().publish(next.clone());
        }
        next
    }
}

fn clean(master: &DeviceId, mut targets: Vec<DeviceId>) -> Vec<SyncTarget> {
    targets.sort();
    targets.dedup();
    targets
        .into_iter()
        .filter(|t| t != master)
        .map(|id| SyncTarget { id, status: SyncTargetStatus::NoControl })
        .collect()
}
