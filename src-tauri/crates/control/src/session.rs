use crate::protocol::{self, ControlMsg, DeviceMsg};
use angonan_core::ports::BoxedDuplex;
use angonan_core::{
    AppError, AppResult, DeviceId, InputAction, KeyAction, KeyPhase, Point01, Size, TouchPhase,
};
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::{Notify, oneshot};
use tokio::time::Instant;

/// Moves and scrolls beyond this are dropped: the device is not keeping up.
const SOFT_LIMIT: usize = 256;
/// Nothing else is ever dropped, so beyond this the session is given up.
const HARD_LIMIT: usize = 4096;
const ACK_TIMEOUT: Duration = Duration::from_secs(5);

/// One control socket. Pushing never blocks; a slow device only delays itself.
pub struct Session {
    pub id: DeviceId,
    queue: Mutex<VecDeque<ControlMsg>>,
    queued: Notify,
    size: RwLock<Size>,
    pointers: Mutex<HashMap<u32, Point01>>,
    acks: Mutex<HashMap<u64, oneshot::Sender<()>>>,
    sequence: AtomicU64,
    closed: AtomicBool,
    closing: Notify,
    leases: AtomicUsize,
    last_used: Mutex<Instant>,
}

/// Keeps a session open while held.
pub struct Lease(Arc<Session>);

impl Drop for Lease {
    fn drop(&mut self) {
        self.0.leases.fetch_sub(1, Ordering::Relaxed);
        *self.0.last_used.lock().expect("poisoned") = Instant::now();
    }
}

impl Session {
    /// `on_end` runs once, with the reason the connection ended.
    pub fn start(
        id: DeviceId,
        size: Size,
        control: BoxedDuplex,
        server: Box<dyn Send + Sync>,
        on_end: impl FnOnce(Option<String>) + Send + 'static,
    ) -> Arc<Self> {
        let session = Arc::new(Self {
            id,
            queue: Mutex::default(),
            queued: Notify::new(),
            size: RwLock::new(size),
            pointers: Mutex::default(),
            acks: Mutex::default(),
            sequence: AtomicU64::new(1),
            closed: AtomicBool::new(false),
            closing: Notify::new(),
            leases: AtomicUsize::new(0),
            last_used: Mutex::new(Instant::now()),
        });
        let s = session.clone();
        tokio::spawn(async move {
            let (mut rd, mut wr) = tokio::io::split(control);
            let writer = async {
                loop {
                    let batch = s.take();
                    if batch.is_empty() {
                        s.queued.notified().await;
                    } else {
                        wr.write_all(&batch).await?;
                    }
                }
            };
            let reader = async {
                loop {
                    if let DeviceMsg::AckClipboard(seq) = protocol::read_device_msg(&mut rd).await?
                        && let Some(tx) = s.acks.lock().expect("poisoned").remove(&seq)
                    {
                        let _ = tx.send(());
                    }
                }
            };
            let reason: Option<std::io::Error> = tokio::select! {
                r = writer => { let r: Result<(), _> = r; r.err() }
                r = reader => { let r: Result<(), _> = r; r.err() }
                _ = s.closing.notified() => None,
            };
            s.closed.store(true, Ordering::Release);
            s.acks.lock().expect("poisoned").clear();
            drop(server);
            on_end(reason.map(|e| e.to_string()));
        });
        session
    }

    fn take(&self) -> Vec<u8> {
        let mut out = Vec::new();
        for m in self.queue.lock().expect("poisoned").drain(..) {
            m.write(&mut out);
        }
        out
    }

    pub fn lease(self: &Arc<Self>) -> Lease {
        self.leases.fetch_add(1, Ordering::Relaxed);
        Lease(self.clone())
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    pub fn idle_for(&self) -> Duration {
        if self.leases.load(Ordering::Relaxed) > 0 {
            return Duration::ZERO;
        }
        self.last_used.lock().expect("poisoned").elapsed()
    }

    pub fn close(&self) {
        self.closing.notify_one();
    }

    pub fn size(&self) -> Size {
        *self.size.read().expect("poisoned")
    }

    /// Returns whether the size changed.
    pub fn set_size(&self, size: Size) -> bool {
        let mut s = self.size.write().expect("poisoned");
        std::mem::replace(&mut *s, size) != size
    }

    pub fn input(&self, event: &InputAction) {
        let size = self.size();
        match event {
            InputAction::Touch { phase, pointer, p } => self.touch(*phase, *pointer, *p, size),
            InputAction::Scroll { p, dx, dy } => {
                let (x, y) = p.to_pixels(size);
                self.push(ControlMsg::Scroll { x, y, screen: size, dx: *dx, dy: *dy });
            }
            InputAction::Key { phase, keycode, meta } => self.push(ControlMsg::Key {
                action: if *phase == KeyPhase::Down { protocol::ACTION_DOWN } else { protocol::ACTION_UP },
                keycode: *keycode,
                repeat: 0,
                meta: *meta,
            }),
            InputAction::Text { text } => {
                for c in protocol::chunks(text, protocol::TEXT_MAX) {
                    self.push(ControlMsg::Text(c.to_owned()));
                }
            }
            InputAction::Nav { action } => self.action(*action),
            InputAction::Rotate => self.push(ControlMsg::Rotate),
            // Needs the Android version and an acknowledgement; see text.rs.
            InputAction::Paste { .. } => {}
        }
    }

    fn action(&self, action: KeyAction) {
        let keycode = match action {
            KeyAction::Back => {
                for action in [protocol::ACTION_DOWN, protocol::ACTION_UP] {
                    self.push(ControlMsg::BackOrScreenOn { action });
                }
                return;
            }
            KeyAction::Home => protocol::KEYCODE_HOME,
            KeyAction::Recent => protocol::KEYCODE_APP_SWITCH,
            KeyAction::VolUp => protocol::KEYCODE_VOLUME_UP,
            KeyAction::VolDown => protocol::KEYCODE_VOLUME_DOWN,
            KeyAction::Power => protocol::KEYCODE_POWER,
        };
        for action in [protocol::ACTION_DOWN, protocol::ACTION_UP] {
            self.push(ControlMsg::Key { action, keycode, repeat: 0, meta: 0 });
        }
    }

    fn touch(&self, phase: TouchPhase, pointer: u32, p: Point01, screen: Size) {
        let (action, pressure) = {
            let mut down = self.pointers.lock().expect("poisoned");
            match phase {
                TouchPhase::Down => {
                    down.insert(pointer, p);
                    (protocol::ACTION_DOWN, 1.0)
                }
                // A move or up without a down would confuse the device.
                TouchPhase::Move => match down.get_mut(&pointer) {
                    Some(last) => {
                        *last = p;
                        (protocol::ACTION_MOVE, 1.0)
                    }
                    None => return,
                },
                TouchPhase::Up | TouchPhase::Cancel => {
                    if down.remove(&pointer).is_none() {
                        return;
                    }
                    (protocol::ACTION_UP, 0.0)
                }
            }
        };
        let (x, y) = p.to_pixels(screen);
        self.push(ControlMsg::Touch { action, pointer: pointer as u64, x, y, screen, pressure });
    }

    /// Lifts every finger, e.g. when a gesture loses its source.
    pub fn release_all(&self) {
        let down: Vec<_> = self.pointers.lock().expect("poisoned").iter().map(|(k, v)| (*k, *v)).collect();
        for (pointer, p) in down {
            self.touch(TouchPhase::Cancel, pointer, p, self.size());
        }
    }

    /// Turns the device display off or on while the session keeps running, so
    /// a USB phone can go dark yet stay mirrored and controllable. The device
    /// itself never sleeps; `cleanup=false` leaves it as set when scrcpy ends.
    pub fn set_display_power(&self, on: bool) {
        self.push(ControlMsg::SetDisplayPower { on });
    }

    /// Sets the clipboard and waits until the device confirms it.
    pub async fn set_clipboard(&self, text: &str, paste: bool) -> AppResult<()> {
        let failed = |detail: &str| AppError::ControlFailed { id: self.id.clone(), detail: detail.into() };
        if self.is_closed() {
            return Err(failed("session closed"));
        }
        let sequence = self.sequence.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.acks.lock().expect("poisoned").insert(sequence, tx);
        self.push(ControlMsg::SetClipboard { sequence, paste, text: text.to_owned() });
        let result = tokio::time::timeout(ACK_TIMEOUT, rx).await;
        self.acks.lock().expect("poisoned").remove(&sequence);
        match result {
            Ok(Ok(())) => Ok(()),
            Ok(Err(_)) => Err(failed("session closed")),
            Err(_) => Err(failed("clipboard was not confirmed")),
        }
    }

    fn push(&self, msg: ControlMsg) {
        let mut q = self.queue.lock().expect("poisoned");
        if let ControlMsg::Touch { action: protocol::ACTION_MOVE, pointer, .. } = &msg {
            // Only the latest position of an unsent move matters.
            if let Some(ControlMsg::Touch { action: protocol::ACTION_MOVE, pointer: last, .. }) = q.back()
                && last == pointer
            {
                q.pop_back();
            } else if q.len() >= SOFT_LIMIT {
                return;
            }
        }
        if matches!(msg, ControlMsg::Scroll { .. }) && q.len() >= SOFT_LIMIT {
            return;
        }
        if q.len() >= HARD_LIMIT {
            drop(q);
            self.close();
            return;
        }
        q.push_back(msg);
        drop(q);
        *self.last_used.lock().expect("poisoned") = Instant::now();
        self.queued.notify_one();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::AsyncReadExt;

    fn touch(phase: TouchPhase, x: f32) -> InputAction {
        InputAction::Touch { phase, pointer: 0, p: Point01 { x: x / 128.0, y: 0.5 } }
    }

    fn session() -> (Arc<Session>, tokio::io::DuplexStream, oneshot::Receiver<Option<String>>) {
        let (host, device) = tokio::io::duplex(1024);
        let (tx, rx) = oneshot::channel();
        let s =
            Session::start(DeviceId::new("A"), Size::new(128, 200), Box::new(host), Box::new(()), move |r| {
                let _ = tx.send(r);
            });
        (s, device, rx)
    }

    async fn read_touch(d: &mut tokio::io::DuplexStream) -> (u8, u32) {
        let mut b = [0u8; 32];
        d.read_exact(&mut b).await.unwrap();
        assert_eq!(b[0], 2);
        (b[1], u32::from_be_bytes(b[10..14].try_into().unwrap()))
    }

    #[tokio::test]
    async fn merges_pending_moves_but_never_down_or_up() {
        let (s, mut d, _end) = session();
        // Nothing is written until the task runs, so all of this is queued.
        s.input(&touch(TouchPhase::Down, 10.0));
        for i in 2..60 {
            s.input(&touch(TouchPhase::Move, i as f32));
        }
        s.input(&touch(TouchPhase::Up, 60.0));
        assert_eq!(read_touch(&mut d).await, (0, 10));
        assert_eq!(read_touch(&mut d).await, (2, 59));
        assert_eq!(read_touch(&mut d).await, (1, 60));
    }

    #[tokio::test]
    async fn ignores_moves_without_down_and_releases_fingers() {
        let (s, mut d, _end) = session();
        s.input(&touch(TouchPhase::Move, 0.5));
        s.input(&touch(TouchPhase::Up, 0.5));
        s.input(&touch(TouchPhase::Down, 20.0));
        s.release_all();
        s.release_all();
        s.input(&touch(TouchPhase::Down, 30.0));
        assert_eq!(read_touch(&mut d).await, (0, 20));
        assert_eq!(read_touch(&mut d).await, (1, 20));
        assert_eq!(read_touch(&mut d).await, (0, 30));
    }

    #[tokio::test]
    async fn clipboard_waits_for_the_matching_ack() {
        let (s, mut d, _end) = session();
        let s2 = s.clone();
        let task = tokio::spawn(async move { s2.set_clipboard("hé🙂", true).await });
        let mut head = [0u8; 14];
        d.read_exact(&mut head).await.unwrap();
        assert_eq!((head[0], head[9]), (9, 1));
        let mut text = vec![0; u32::from_be_bytes(head[10..14].try_into().unwrap()) as usize];
        d.read_exact(&mut text).await.unwrap();
        assert_eq!(text, "hé🙂".as_bytes());
        let mut ack = vec![1u8];
        ack.extend(&head[1..9]);
        d.write_all(&ack).await.unwrap();
        task.await.unwrap().unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn unconfirmed_clipboard_is_an_error() {
        let (s, _d, _end) = session();
        assert!(matches!(s.set_clipboard("x", true).await, Err(AppError::ControlFailed { .. })));
    }

    #[tokio::test]
    async fn a_stuck_device_is_given_up_not_waited_for() {
        let (s, _d, end) = session();
        for _ in 0..HARD_LIMIT + 10 {
            s.input(&InputAction::Nav { action: KeyAction::Home });
        }
        end.await.unwrap();
        assert!(s.is_closed());
    }

    #[tokio::test]
    async fn reports_a_lost_socket() {
        let (s, d, end) = session();
        drop(d);
        assert!(end.await.unwrap().is_some());
        assert!(s.is_closed());
        assert!(s.set_clipboard("x", false).await.is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn leases_keep_a_session_from_idling() {
        let (s, _d, _end) = session();
        let lease = s.lease();
        tokio::time::advance(Duration::from_secs(600)).await;
        assert_eq!(s.idle_for(), Duration::ZERO);
        drop(lease);
        tokio::time::advance(Duration::from_secs(5)).await;
        assert!(s.idle_for() >= Duration::from_secs(5));
    }
}
