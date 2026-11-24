use crate::model::{MacroStep, RecorderState, duration};
use angonan_core::{AppError, AppResult, DeviceId, EventBus, InputAction, InputObserved, TouchPhase};
use std::collections::BTreeMap;
use std::sync::Mutex;
use tokio::sync::broadcast::error::RecvError;
use tokio::time::{Duration, Instant};

const MAX_STEPS: usize = 20_000;
const REPORT: Duration = Duration::from_millis(500);

struct Active {
    device: DeviceId,
    last: Option<Instant>,
    reported: Instant,
    steps: Vec<MacroStep>,
}

/// Collects what an operator does on one device.
pub struct Recorder {
    bus: EventBus,
    active: Mutex<Option<Active>>,
}

impl Recorder {
    pub fn new(bus: EventBus) -> Self {
        Self { bus, active: Mutex::new(None) }
    }

    /// Runs forever.
    pub async fn run(&self) {
        let mut rx = self.bus.subscribe::<InputObserved>();
        loop {
            match rx.recv().await {
                Ok(e) => self.observe(&e),
                Err(RecvError::Lagged(n)) => tracing::warn!("recorder missed {n} inputs"),
                Err(RecvError::Closed) => return,
            }
        }
    }

    pub fn state(&self) -> RecorderState {
        match &*self.active.lock().expect("poisoned") {
            None => RecorderState::default(),
            Some(a) => RecorderState {
                device: Some(a.device.clone()),
                steps: a.steps.len() as u32,
                duration_ms: duration(&a.steps),
            },
        }
    }

    pub fn start(&self, device: DeviceId) -> AppResult<RecorderState> {
        {
            let mut active = self.active.lock().expect("poisoned");
            if active.is_some() {
                return Err(AppError::validation("recorder", "already recording"));
            }
            *active = Some(Active { device, last: None, reported: Instant::now(), steps: Vec::new() });
        }
        Ok(self.report())
    }

    /// Ends the recording; unfinished gestures are completed.
    pub fn stop(&self) -> AppResult<Vec<MacroStep>> {
        let active = self.active.lock().expect("poisoned").take();
        self.report();
        let active = active.ok_or_else(|| AppError::validation("recorder", "not recording"))?;
        Ok(close_gestures(active.steps))
    }

    fn report(&self) -> RecorderState {
        let state = self.state();
        self.bus.publish(state.clone());
        state
    }

    fn observe(&self, e: &InputObserved) {
        let mut active = self.active.lock().expect("poisoned");
        let Some(a) = active.as_mut().filter(|a| a.device == e.id && a.steps.len() < MAX_STEPS) else {
            return;
        };
        let now = Instant::now();
        let delay_ms =
            a.last.map_or(0, |last| u32::try_from(now.duration_since(last).as_millis()).unwrap_or(u32::MAX));
        a.last = Some(now);
        a.steps.push(MacroStep { delay_ms, action: e.action.clone() });
        let due = a.reported.elapsed() >= REPORT;
        if due {
            a.reported = now;
        }
        drop(active);
        if due {
            self.report();
        }
    }
}

fn close_gestures(mut steps: Vec<MacroStep>) -> Vec<MacroStep> {
    let mut down = BTreeMap::new();
    for s in &steps {
        if let InputAction::Touch { phase, pointer, p } = s.action {
            match phase {
                TouchPhase::Up | TouchPhase::Cancel => drop(down.remove(&pointer)),
                _ => drop(down.insert(pointer, p)),
            }
        }
    }
    for (pointer, p) in down {
        let action = InputAction::Touch { phase: TouchPhase::Up, pointer, p };
        steps.push(MacroStep { delay_ms: 30, action });
    }
    steps
}

#[cfg(test)]
mod tests {
    use super::*;
    use angonan_core::Point01;

    fn touch(phase: TouchPhase, x: f32) -> InputAction {
        InputAction::Touch { phase, pointer: 0, p: Point01 { x, y: 0.5 } }
    }

    #[tokio::test(start_paused = true)]
    async fn keeps_pauses_and_ignores_other_devices() {
        let bus = EventBus::new();
        let r = std::sync::Arc::new(Recorder::new(bus.clone()));
        let r2 = r.clone();
        tokio::spawn(async move { r2.run().await });
        tokio::task::yield_now().await;
        let say = |id: &str, action| bus.publish(InputObserved { id: DeviceId::new(id), action });
        say("A", touch(TouchPhase::Down, 0.1)); // not recording yet
        tokio::time::sleep(Duration::from_millis(5)).await;
        r.start(DeviceId::new("A")).unwrap();
        assert!(r.start(DeviceId::new("B")).is_err());
        tokio::time::sleep(Duration::from_secs(9)).await;
        say("A", touch(TouchPhase::Down, 0.2));
        say("B", touch(TouchPhase::Down, 0.9));
        tokio::time::sleep(Duration::from_millis(250)).await;
        say("A", touch(TouchPhase::Move, 0.3));
        tokio::time::sleep(Duration::from_millis(10)).await;
        assert_eq!(r.state().steps, 2);
        let steps = r.stop().unwrap();
        // The wait before the first action is not part of the macro.
        assert_eq!(steps[0].delay_ms, 0);
        assert!((249..=252).contains(&steps[1].delay_ms), "{}", steps[1].delay_ms);
        // The finger that was still down is lifted.
        assert_eq!(steps[2].action, touch(TouchPhase::Up, 0.3));
        assert!(r.stop().is_err());
        assert_eq!(r.state(), RecorderState::default());
    }
}
