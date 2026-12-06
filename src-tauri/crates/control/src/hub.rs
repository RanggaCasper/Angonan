use crate::events::{ControlLifecycle, ControlState, TextResult, TextStatus};
use crate::screenshot::{self, ScreenshotResult};
use crate::session::Session;
use crate::sync::SyncManager;
use crate::{geometry, text};
use angonan_core::ports::{AdbPort, DeviceDirectory, InputPort, MirrorOptions, MirrorServerPort};
use angonan_core::{
    AppError, AppResult, Device, DeviceId, DeviceState, DevicesChanged, EventBus, InputAction, KeyAction,
    Size, Transport, VideoGeometryChanged,
};
use async_trait::async_trait;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::Instant;

const IDLE: Duration = Duration::from_secs(60);
const SWEEP: Duration = Duration::from_secs(15);
/// Input arrives much faster than a failing device can be retried.
const COOLDOWN: Duration = Duration::from_secs(3);

#[derive(Default)]
struct Slot {
    session: Option<Arc<Session>>,
    failed_at: Option<(Instant, AppError)>,
}

/// Opens control sessions on demand and closes them when idle.
pub struct ControlHub {
    mirror: Arc<dyn MirrorServerPort>,
    directory: Arc<dyn DeviceDirectory>,
    adb: Arc<dyn AdbPort>,
    bus: EventBus,
    screenshots: PathBuf,
    sessions: Mutex<HashMap<DeviceId, Arc<Session>>>,
    slots: Mutex<HashMap<DeviceId, Arc<tokio::sync::Mutex<Slot>>>>,
    /// Whether USB phones go dark while they stay mirrored.
    screen_off_usb: AtomicBool,
}

impl ControlHub {
    pub fn new(
        mirror: Arc<dyn MirrorServerPort>,
        directory: Arc<dyn DeviceDirectory>,
        adb: Arc<dyn AdbPort>,
        bus: EventBus,
        screenshots: PathBuf,
    ) -> Arc<Self> {
        Arc::new(Self {
            mirror,
            directory,
            adb,
            bus,
            screenshots,
            sessions: Mutex::default(),
            slots: Mutex::default(),
            screen_off_usb: AtomicBool::new(true),
        })
    }

    /// Turns the screen-off of USB phones on or off. Phones already connected follow at once:
    /// their screen comes back on, or a control session opens to turn it off.
    pub fn set_screen_off_usb(self: &Arc<Self>, on: bool) {
        if self.screen_off_usb.swap(on, Ordering::Relaxed) == on {
            return;
        }
        let usb = self
            .directory
            .list()
            .into_iter()
            .filter(|d| d.state == DeviceState::Online && d.transport == Transport::Usb);
        for d in usb {
            match self.existing(&d.id) {
                Some(s) => s.set_display_power(!on),
                None if on => {
                    let (this, id) = (self.clone(), d.id.clone());
                    tokio::spawn(async move {
                        let _ = this.ensure(&id).await;
                    });
                }
                None => {}
            }
        }
    }

    fn screen_off_usb(&self) -> bool {
        self.screen_off_usb.load(Ordering::Relaxed)
    }

    pub(crate) fn bus(&self) -> &EventBus {
        &self.bus
    }

    /// Follows unplugs and rotations, closes idle sessions. Runs forever.
    pub async fn run(self: Arc<Self>) {
        let mut devices = self.bus.subscribe::<DevicesChanged>();
        let mut video = self.bus.subscribe::<VideoGeometryChanged>();
        let mut sweep = tokio::time::interval(SWEEP);
        loop {
            tokio::select! {
                e = devices.recv() => match e {
                    Ok(e) => {
                        for id in &e.removed {
                            self.close(id);
                            self.slots.lock().expect("poisoned").remove(id);
                        }
                        for d in e.upserted.iter().filter(|d| d.state != DeviceState::Online) {
                            self.close(&d.id);
                        }
                        // A freshly connected USB phone turns its screen off but keeps
                        // running; opening a control session is what applies it (see `ensure`).
                        for d in e.upserted.iter().filter(|d| {
                            self.screen_off_usb()
                                && d.state == DeviceState::Online
                                && d.transport == Transport::Usb
                                && self.existing(&d.id).is_none()
                        }) {
                            let (this, id) = (self.clone(), d.id.clone());
                            tokio::spawn(async move { let _ = this.ensure(&id).await; });
                        }
                    }
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return,
                },
                e = video.recv() => match e {
                    Ok(e) => self.video_rotated(&e.id, e.size),
                    Err(RecvError::Lagged(_)) => {}
                    Err(RecvError::Closed) => return,
                },
                _ = sweep.tick() => {
                    let idle: Vec<_> = self.sessions.lock().expect("poisoned").values()
                        .filter(|s| s.idle_for() > IDLE).cloned().collect();
                    for s in idle {
                        s.close();
                    }
                }
            }
        }
    }

    /// Video frames show rotation long before the next size query would.
    fn video_rotated(self: &Arc<Self>, id: &DeviceId, video: Size) {
        let Some(s) = self.existing(id) else { return };
        let size = s.size();
        if size.is_landscape() != video.is_landscape() {
            self.resized(&s, Size::new(size.height, size.width));
        }
        let this = self.clone();
        tokio::spawn(async move { this.refresh_size(&s).await });
    }

    pub(crate) async fn refresh_size(&self, s: &Session) {
        match geometry::fetch(&*self.adb, &s.id).await {
            Ok(size) => self.resized(s, size),
            Err(e) => tracing::debug!("geometry {}: {e}", s.id),
        }
    }

    fn resized(&self, s: &Session, size: Size) {
        if s.set_size(size) {
            s.release_all();
            self.publish(&s.id, ControlLifecycle::Ready, None);
        }
    }

    fn publish(&self, id: &DeviceId, state: ControlLifecycle, reason: Option<String>) {
        self.bus.publish(ControlState { id: id.clone(), state, reason });
    }

    pub(crate) fn device(&self, id: &DeviceId) -> Option<Device> {
        self.directory.get(id)
    }

    pub(crate) fn existing(&self, id: &DeviceId) -> Option<Arc<Session>> {
        self.sessions.lock().expect("poisoned").get(id).filter(|s| !s.is_closed()).cloned()
    }

    pub fn close(&self, id: &DeviceId) {
        if let Some(s) = self.existing(id) {
            s.close();
        }
    }

    pub(crate) async fn ensure(self: &Arc<Self>, id: &DeviceId) -> AppResult<Arc<Session>> {
        if let Some(s) = self.existing(id) {
            return Ok(s);
        }
        let device = self.device(id).ok_or_else(|| AppError::DeviceNotFound { id: id.clone() })?;
        match device.state {
            DeviceState::Online => {}
            DeviceState::Unauthorized => return Err(AppError::Unauthorized { id: id.clone() }),
            DeviceState::Offline => return Err(AppError::DeviceOffline { id: id.clone() }),
            DeviceState::Unsupported => {
                return Err(AppError::Unsupported { feature: "control".into(), min_api: 23 });
            }
        }
        let slot = self.slots.lock().expect("poisoned").entry(id.clone()).or_default().clone();
        let mut slot = slot.lock().await;
        if let Some(s) = slot.session.as_ref().filter(|s| !s.is_closed()) {
            return Ok(s.clone());
        }
        if let Some((at, e)) = &slot.failed_at
            && at.elapsed() < COOLDOWN
        {
            return Err(e.clone());
        }
        self.publish(id, ControlLifecycle::Connecting, None);
        match self.open(id).await {
            Ok(s) => {
                *slot = Slot { session: Some(s.clone()), failed_at: None };
                // USB phones go dark while they stay mirrored and controllable;
                // wireless ones keep their screen on. Re-applied on every reopen.
                if device.transport == Transport::Usb && self.screen_off_usb() {
                    s.set_display_power(false);
                }
                self.publish(id, ControlLifecycle::Ready, None);
                Ok(s)
            }
            Err(e) => {
                tracing::warn!("control {id}: {e}");
                *slot = Slot { session: None, failed_at: Some((Instant::now(), e.clone())) };
                self.publish(id, ControlLifecycle::Failed, Some(e.to_string()));
                Err(e)
            }
        }
    }

    async fn open(self: &Arc<Self>, id: &DeviceId) -> AppResult<Arc<Session>> {
        let (size, conn) = tokio::try_join!(
            geometry::fetch(&*self.adb, id),
            self.mirror.start(id, MirrorOptions { video: None, power_on: true }),
        )?;
        let (this, key) = (self.clone(), id.clone());
        let s = Session::start(id.clone(), size, conn.control, conn.server, move |reason| {
            let mut sessions = this.sessions.lock().expect("poisoned");
            // A newer session may already have taken the place.
            if sessions.get(&key).is_some_and(|s| s.is_closed()) {
                sessions.remove(&key);
            }
            drop(sessions);
            let state = if reason.is_some() { ControlLifecycle::Failed } else { ControlLifecycle::Closed };
            this.publish(&key, state, reason);
        });
        self.sessions.lock().expect("poisoned").insert(id.clone(), s.clone());
        Ok(s)
    }

    pub async fn type_text(
        self: &Arc<Self>,
        targets: Vec<DeviceId>,
        body: String,
    ) -> AppResult<Vec<TextResult>> {
        text::send(self, targets, body).await
    }

    pub async fn screenshot(&self, id: &DeviceId) -> AppResult<ScreenshotResult> {
        screenshot::take(&*self.adb, id, &self.screenshots).await
    }

    /// Navigation keys follow the same path as touches, including fan-out.
    pub async fn key_action(
        self: &Arc<Self>,
        sync: &SyncManager,
        id: &DeviceId,
        action: KeyAction,
    ) -> AppResult<()> {
        self.ensure(id).await?;
        sync.dispatch(id, &InputAction::Nav { action });
        Ok(())
    }

    pub async fn rotate(self: &Arc<Self>, sync: &SyncManager, id: &DeviceId) -> AppResult<()> {
        let s = self.ensure(id).await?;
        sync.dispatch(id, &InputAction::Rotate);
        let this = self.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(800)).await;
            this.refresh_size(&s).await;
        });
        Ok(())
    }
}

/// Handle for modules that perform input without an operator.
pub struct InputDriver(pub Arc<ControlHub>);

#[async_trait]
impl InputPort for InputDriver {
    async fn prepare(&self, id: &DeviceId) -> AppResult<()> {
        self.0.ensure(id).await.map(drop)
    }

    async fn perform(&self, id: &DeviceId, action: &InputAction) -> AppResult<()> {
        if let InputAction::Paste { text } = action {
            return match text::one(&self.0, id, text).await? {
                TextStatus::Sent => Ok(()),
                _ => Err(AppError::Unsupported { feature: "paste".into(), min_api: 24 }),
            };
        }
        self.0.ensure(id).await?.input(action);
        Ok(())
    }

    fn release(&self, id: &DeviceId) {
        if let Some(s) = self.0.existing(id) {
            s.release_all();
        }
    }

    async fn screenshot(&self, id: &DeviceId) -> AppResult<PathBuf> {
        ControlHub::screenshot(&self.0, id).await.map(|s| s.path.into())
    }
}
