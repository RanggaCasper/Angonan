use crate::protocol::{self, Packet, RESET_VIDEO};
use crate::wire::{self, FrameKind, ProfileKind, VideoClientMsg};
use angonan_core::ports::{
    DeviceDirectory, MirrorConnection, MirrorOptions, MirrorServerPort, RealtimeConn,
    RealtimeHandler, RealtimeOut,
};
use angonan_core::{
    AppError, AppResult, DeviceId, DeviceState, DevicesChanged, EventBus, SettingsChanged,
    SettingsStore, Size, VideoGeometryChanged, VideoProfile,
};
use async_trait::async_trait;
use bytes::Bytes;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::{Notify, Semaphore, mpsc};
use tokio::time::{Instant, sleep_until};

const RESET_INTERVAL: Duration = Duration::from_secs(1);
const BACKOFF_MAX: Duration = Duration::from_secs(15);
/// Larger than any configured limit; permits above the limit are never used.
const MAX_STARTS: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StreamLifecycle {
    Cold,
    Starting,
    Live,
    Warm,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StreamState {
    pub id: DeviceId,
    pub state: StreamLifecycle,
    pub reason: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StreamStats {
    pub id: DeviceId,
    pub state: StreamLifecycle,
    pub size: Option<Size>,
    pub fps: f32,
    pub kbps: f32,
    pub subscribers: u32,
    pub dropped: u32,
}

struct Subscriber {
    profile: ProfileKind,
    handle: u16,
    tx: mpsc::Sender<RealtimeOut>,
    /// Skip deltas until the next keyframe.
    need_key: bool,
}

struct Meter {
    since: Instant,
    frames: u32,
    bytes: usize,
    fps: f32,
    kbps: f32,
}

impl Meter {
    fn new() -> Self {
        Self { since: Instant::now(), frames: 0, bytes: 0, fps: 0.0, kbps: 0.0 }
    }
    fn add(&mut self, bytes: usize) {
        self.frames += 1;
        self.bytes += bytes;
        let dt = self.since.elapsed().as_secs_f32();
        if dt >= 1.0 {
            self.fps = self.frames as f32 / dt;
            self.kbps = self.bytes as f32 * 8.0 / 1000.0 / dt;
            (self.since, self.frames, self.bytes) = (Instant::now(), 0, 0);
        }
    }
}

struct Inner {
    subs: HashMap<u64, Subscriber>,
    state: StreamLifecycle,
    size: Option<Size>,
    config: Option<Bytes>,
    dropped: u32,
    meter: Meter,
    running: bool,
}

struct Entry {
    id: DeviceId,
    inner: Mutex<Inner>,
    /// Subscribers or settings changed.
    demand: Notify,
    /// Someone needs a keyframe.
    reset: Notify,
}

/// Distributes one video session per device to any number of subscribers.
pub struct StreamHub {
    mirror: Arc<dyn MirrorServerPort>,
    directory: Arc<dyn DeviceDirectory>,
    settings: Arc<SettingsStore>,
    bus: EventBus,
    entries: Mutex<HashMap<DeviceId, Arc<Entry>>>,
    starts: Semaphore,
    start_limit: Mutex<usize>,
    next_sub: AtomicU64,
}

impl StreamHub {
    pub fn new(
        mirror: Arc<dyn MirrorServerPort>,
        directory: Arc<dyn DeviceDirectory>,
        settings: Arc<SettingsStore>,
        bus: EventBus,
    ) -> Arc<Self> {
        let limit = settings.get().performance.max_concurrent_starts as usize;
        Arc::new(Self {
            mirror,
            directory,
            settings,
            bus,
            entries: Mutex::default(),
            starts: Semaphore::new(limit.min(MAX_STARTS)),
            start_limit: Mutex::new(limit.min(MAX_STARTS)),
            next_sub: AtomicU64::new(1),
        })
    }

    /// Reacts to settings changes. Runs forever.
    pub async fn run(self: Arc<Self>) {
        let mut rx = self.bus.subscribe::<SettingsChanged>();
        loop {
            match rx.recv().await {
                Ok(_) | Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => {
                    self.apply_start_limit();
                    for e in self.entries.lock().expect("poisoned").values() {
                        e.demand.notify_one();
                    }
                }
                Err(_) => return,
            }
        }
    }

    fn apply_start_limit(&self) {
        let want = (self.settings.get().performance.max_concurrent_starts as usize).min(MAX_STARTS);
        let mut have = self.start_limit.lock().expect("poisoned");
        if want > *have {
            self.starts.add_permits(want - *have);
            *have = want;
        } else {
            *have -= self.starts.forget_permits(*have - want);
        }
    }

    pub fn stats(&self) -> Vec<StreamStats> {
        let entries: Vec<_> = self.entries.lock().expect("poisoned").values().cloned().collect();
        let mut out: Vec<_> = entries
            .iter()
            .map(|e| {
                let i = e.inner.lock().expect("poisoned");
                StreamStats {
                    id: e.id.clone(),
                    state: i.state,
                    size: i.size,
                    fps: i.meter.fps,
                    kbps: i.meter.kbps,
                    subscribers: i.subs.len() as u32,
                    dropped: i.dropped,
                }
            })
            .collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }

    fn entry(&self, id: &DeviceId) -> Arc<Entry> {
        self.entries
            .lock()
            .expect("poisoned")
            .entry(id.clone())
            .or_insert_with(|| {
                Arc::new(Entry {
                    id: id.clone(),
                    inner: Mutex::new(Inner {
                        subs: HashMap::new(),
                        state: StreamLifecycle::Cold,
                        size: None,
                        config: None,
                        dropped: 0,
                        meter: Meter::new(),
                        running: false,
                    }),
                    demand: Notify::new(),
                    reset: Notify::new(),
                })
            })
            .clone()
    }

    /// Adds a subscriber; dropping the returned value removes it.
    pub fn subscribe(
        self: &Arc<Self>,
        id: &DeviceId,
        handle: u16,
        profile: ProfileKind,
        tx: mpsc::Sender<RealtimeOut>,
    ) -> Subscription {
        let entry = self.entry(id);
        let key = self.next_sub.fetch_add(1, Ordering::Relaxed);
        let start = {
            let mut i = entry.inner.lock().expect("poisoned");
            let mut sub = Subscriber { profile, handle, tx, need_key: true };
            // Known from the session's first packet on, whatever the state says.
            replay_header(&mut sub, i.size, i.config.as_ref());
            i.subs.insert(key, sub);
            !std::mem::replace(&mut i.running, true)
        };
        if start {
            tokio::spawn(self.clone().drive(entry.clone()));
        } else {
            entry.demand.notify_one();
            entry.reset.notify_one();
        }
        Subscription { entry, key }
    }

    fn desired(&self, entry: &Entry) -> Option<VideoProfile> {
        let i = entry.inner.lock().expect("poisoned");
        let kind = i.subs.values().map(|s| s.profile).max()?;
        let p = self.settings.get().performance;
        Some(match kind {
            ProfileKind::Thumb => p.thumb,
            ProfileKind::Full => p.full,
        })
    }

    fn set_state(&self, entry: &Entry, state: StreamLifecycle, reason: Option<String>) {
        let mut i = entry.inner.lock().expect("poisoned");
        if i.state != state || reason.is_some() {
            i.state = state;
            if state != StreamLifecycle::Live && state != StreamLifecycle::Warm {
                i.meter = Meter::new();
            }
            drop(i);
            self.bus.publish(StreamState { id: entry.id.clone(), state, reason });
        }
    }

    fn wake(&self, entry: &Entry) {
        let warm = entry.inner.lock().expect("poisoned").state == StreamLifecycle::Warm;
        if warm {
            self.set_state(entry, StreamLifecycle::Live, None);
        }
    }

    /// Owns the session of one device while anybody wants video from it.
    async fn drive(self: Arc<Self>, entry: Arc<Entry>) {
        let mut backoff = Duration::from_secs(1);
        let mut devices = self.bus.subscribe::<DevicesChanged>();
        loop {
            let Some(profile) = self.desired(&entry) else {
                let mut i = entry.inner.lock().expect("poisoned");
                // A subscriber may have arrived since `desired`.
                if i.subs.is_empty() {
                    i.running = false;
                    (i.size, i.config) = (None, None);
                    drop(i);
                    self.set_state(&entry, StreamLifecycle::Cold, None);
                    return;
                }
                continue;
            };
            let online =
                self.directory.get(&entry.id).is_some_and(|d| d.state == DeviceState::Online);
            if !online {
                self.set_state(&entry, StreamLifecycle::Cold, None);
                tokio::select! {
                    _ = devices.recv() => {}
                    _ = entry.demand.notified() => {}
                }
                continue;
            }
            match self.session(&entry, profile, &mut backoff).await {
                Ok(()) => {}
                Err(e) => {
                    let reason = e.to_string();
                    tracing::warn!("stream {}: {reason}", entry.id);
                    self.set_state(&entry, StreamLifecycle::Error, Some(reason));
                    let until = Instant::now() + backoff;
                    backoff = (backoff * 2).min(BACKOFF_MAX);
                    while self.desired(&entry).is_some() && Instant::now() < until {
                        tokio::select! {
                            _ = sleep_until(until) => {}
                            _ = entry.demand.notified() => {}
                        }
                    }
                }
            }
        }
    }

    /// One server run. `Ok` means it was stopped on purpose.
    async fn session(
        &self,
        entry: &Entry,
        profile: VideoProfile,
        backoff: &mut Duration,
    ) -> AppResult<()> {
        {
            // Headers of the previous session must not reach new subscribers.
            let mut i = entry.inner.lock().expect("poisoned");
            (i.size, i.config) = (None, None);
        }
        self.set_state(entry, StreamLifecycle::Starting, None);
        let failed = |e: &dyn std::fmt::Display| AppError::StreamFailed {
            id: entry.id.clone(),
            detail: e.to_string(),
        };
        let conn = {
            let _permit = self.starts.acquire().await.map_err(AppError::internal)?;
            if self.desired(entry).is_none() {
                return Ok(());
            }
            self.mirror
                .start(&entry.id, MirrorOptions { video: Some(profile), power_on: false })
                .await?
        };
        let MirrorConnection { video, mut control, server: _server } = conn;
        let mut video = video.ok_or_else(|| failed(&"no video socket"))?;
        tokio::time::timeout(Duration::from_secs(10), protocol::read_codec(&mut video))
            .await
            .map_err(|_| failed(&"no video within 10 s"))?
            .map_err(|e| failed(&e))?;

        // The reader is a task of its own because read_packet is not cancel safe.
        let (tx, mut packets) = mpsc::channel(64);
        let reader = tokio::spawn(async move {
            loop {
                let p = protocol::read_packet(&mut video).await;
                let stop = p.is_err();
                if tx.send(p).await.is_err() || stop {
                    return;
                }
            }
        });
        let _reader = AbortOnDrop(reader);

        let warm_for = || Duration::from_secs(self.settings.get().performance.warm_seconds as u64);
        let mut stop_at: Option<Instant> = None;
        let mut last_reset = Instant::now();
        let mut reset_at: Option<Instant> = None;
        loop {
            tokio::select! {
                p = packets.recv() => match p {
                    Some(Ok(p)) => {
                        if matches!(p, Packet::Frame { .. }) {
                            *backoff = Duration::from_secs(1);
                        }
                        if self.deliver(entry, p, stop_at.is_some()) && reset_at.is_none() {
                            reset_at = Some(last_reset + RESET_INTERVAL);
                        }
                    }
                    Some(Err(e)) => return Err(failed(&e)),
                    None => return Err(failed(&"video ended")),
                },
                _ = entry.demand.notified() => match self.desired(entry) {
                    Some(p) if p == profile => {
                        stop_at = None;
                        self.wake(entry);
                    }
                    // Upgrades apply now; downgrades wait in case the user comes back.
                    Some(p) if p.max_size >= profile.max_size => return Ok(()),
                    Some(_) => {
                        stop_at.get_or_insert_with(|| Instant::now() + warm_for());
                    }
                    None => {
                        stop_at.get_or_insert_with(|| Instant::now() + warm_for());
                        self.set_state(entry, StreamLifecycle::Warm, None);
                    }
                },
                _ = entry.reset.notified() => {
                    reset_at.get_or_insert(last_reset + RESET_INTERVAL);
                }
                _ = sleep_until(reset_at.unwrap_or_else(Instant::now)), if reset_at.is_some() => {
                    reset_at = None;
                    last_reset = Instant::now();
                    control.write_all(&RESET_VIDEO).await.map_err(|e| failed(&e))?;
                }
                _ = sleep_until(stop_at.unwrap_or_else(Instant::now)), if stop_at.is_some() => {
                    return Ok(());
                }
            }
        }
    }

    /// Sends a packet to all subscribers. Returns true if one needs a keyframe.
    fn deliver(&self, entry: &Entry, packet: Packet, stopping: bool) -> bool {
        let mut i = entry.inner.lock().expect("poisoned");
        let (kind, pts, data) = match packet {
            Packet::Session(size) => {
                i.size = Some(size);
                i.config = None;
                for s in i.subs.values_mut() {
                    s.need_key = true;
                    send(s, FrameKind::Session, 0, &session_payload(size));
                }
                drop(i);
                self.bus.publish(VideoGeometryChanged { id: entry.id.clone(), size });
                return false;
            }
            Packet::Config(data) => {
                i.config = Some(data.clone());
                (FrameKind::Config, 0, data)
            }
            Packet::Frame { pts, key, data } => {
                i.meter.add(data.len());
                (if key { FrameKind::Key } else { FrameKind::Delta }, pts, data)
            }
        };
        let mut lost = false;
        let mut dropped = 0;
        for s in i.subs.values_mut() {
            match kind {
                FrameKind::Delta if s.need_key => {
                    lost = true;
                    continue;
                }
                FrameKind::Key => s.need_key = false,
                _ => {}
            }
            if !send(s, kind, pts, &data) {
                s.need_key = true;
                lost = true;
                dropped += 1;
            }
        }
        i.dropped = i.dropped.wrapping_add(dropped);
        let became_live = matches!(kind, FrameKind::Key | FrameKind::Delta)
            && i.state == StreamLifecycle::Starting
            && !stopping;
        drop(i);
        if became_live {
            self.set_state(entry, StreamLifecycle::Live, None);
        }
        lost
    }
}

struct AbortOnDrop(tokio::task::JoinHandle<()>);
impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        self.0.abort();
    }
}

fn session_payload(size: Size) -> [u8; 8] {
    let mut b = [0u8; 8];
    b[..4].copy_from_slice(&size.width.to_be_bytes());
    b[4..].copy_from_slice(&size.height.to_be_bytes());
    b
}

fn send(s: &Subscriber, kind: FrameKind, pts: u64, payload: &[u8]) -> bool {
    s.tx.try_send(RealtimeOut::Binary(wire::encode(kind, s.handle, pts, payload))).is_ok()
}

fn replay_header(s: &mut Subscriber, size: Option<Size>, config: Option<&Bytes>) {
    if let Some(size) = size {
        send(s, FrameKind::Session, 0, &session_payload(size));
    }
    if let Some(config) = config {
        send(s, FrameKind::Config, 0, config);
    }
}

pub struct Subscription {
    entry: Arc<Entry>,
    key: u64,
}

impl Subscription {
    pub fn refresh(&self) {
        if let Some(s) = self.entry.inner.lock().expect("poisoned").subs.get_mut(&self.key) {
            s.need_key = true;
        }
        self.entry.reset.notify_one();
    }
}

impl Drop for Subscription {
    fn drop(&mut self) {
        self.entry.inner.lock().expect("poisoned").subs.remove(&self.key);
        self.entry.demand.notify_one();
    }
}

/// `video` role of the realtime socket.
pub struct VideoHandler(pub Arc<StreamHub>);

#[async_trait]
impl RealtimeHandler for VideoHandler {
    fn role(&self) -> &'static str {
        "video"
    }

    async fn serve(&self, mut conn: RealtimeConn) {
        // Subscriptions die with the connection, so a crashed window frees its streams.
        let mut subs: HashMap<u16, Subscription> = HashMap::new();
        while let Some(text) = conn.incoming.recv().await {
            match serde_json::from_str(&text) {
                Ok(VideoClientMsg::Sub { id, handle, profile }) => {
                    // Subscribe before dropping the old one to keep the stream live.
                    let next = self.0.subscribe(&id, handle, profile, conn.outgoing.clone());
                    subs.insert(handle, next);
                }
                Ok(VideoClientMsg::Unsub { handle }) => {
                    subs.remove(&handle);
                }
                Ok(VideoClientMsg::Refresh { handle }) => {
                    if let Some(s) = subs.get(&handle) {
                        s.refresh();
                    }
                }
                Err(e) => tracing::warn!("video message: {e}"),
            }
        }
    }
}

#[cfg(test)]
mod tests;
