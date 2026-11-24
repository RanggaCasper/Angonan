use crate::model::*;
use crate::recorder::Recorder;
use crate::runner::{Program, Runner, now_ms};
use crate::schedule;
use crate::store::Store;
use angonan_core::ports::{AdbPort, Database, DeviceDirectory, GroupDirectory, InputPort};
use angonan_core::{AppError, AppResult, DeviceId, EventBus};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

const TICK: Duration = Duration::from_secs(1);

/// Capabilities owned by other modules.
#[derive(Clone)]
pub struct Ports {
    pub bus: EventBus,
    pub input: Arc<dyn InputPort>,
    pub adb: Arc<dyn AdbPort>,
    pub directory: Arc<dyn DeviceDirectory>,
    /// `None` when the groups module is disabled.
    pub groups: Option<Arc<dyn GroupDirectory>>,
}

#[derive(Default)]
struct Planned {
    /// Next start per schedule.
    next: HashMap<u32, Option<f64>>,
    /// Last run started by a schedule.
    runs: HashMap<u32, u32>,
}

pub struct AutomationService {
    ports: Ports,
    store: Store,
    recorder: Recorder,
    runner: Arc<Runner>,
    planned: Mutex<Planned>,
}

impl AutomationService {
    pub fn new(db: Arc<dyn Database>, ports: Ports) -> AppResult<Arc<Self>> {
        let this = Arc::new(Self {
            store: Store::new(db)?,
            recorder: Recorder::new(ports.bus.clone()),
            runner: Runner::new(ports.clone()),
            ports,
            planned: Mutex::default(),
        });
        this.handle_missed(now_ms())?;
        Ok(this)
    }

    /// Records and starts schedules. Runs forever.
    pub async fn run(self: Arc<Self>) {
        let ticks = async {
            let mut tick = tokio::time::interval(TICK);
            tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                tick.tick().await;
                if let Err(e) = self.tick(now_ms()) {
                    tracing::error!("schedule: {e}");
                }
            }
        };
        tokio::join!(self.recorder.run(), ticks);
    }

    fn changed(&self) {
        self.ports.bus.publish(LibraryChanged {});
    }

    // Recording

    pub fn recorder_state(&self) -> RecorderState {
        self.recorder.state()
    }

    pub async fn record_start(&self, device: DeviceId) -> AppResult<RecorderState> {
        self.ports.input.prepare(&device).await?;
        self.recorder.start(device)
    }

    /// Saves what was recorded under a name; without one it is discarded.
    pub fn record_stop(&self, name: Option<String>) -> AppResult<()> {
        // A bad name must not lose the recording.
        let name = name.map(|n| check_name(&n)).transpose()?;
        let steps = self.recorder.stop()?;
        if let Some(name) = name {
            if steps.is_empty() {
                return Err(AppError::validation("recording", "empty"));
            }
            self.store.add_macro(&name, &steps)?;
            self.changed();
        }
        Ok(())
    }

    // Library

    pub fn macros(&self) -> AppResult<Vec<MacroInfo>> {
        self.store.macros()
    }

    pub fn rename_macro(&self, id: u32, name: &str) -> AppResult<()> {
        self.store.rename_macro(id, name)?;
        self.changed();
        Ok(())
    }

    pub fn remove_macro(&self, id: u32) -> AppResult<()> {
        self.refuse_if_scheduled(&Source::Macro { id })?;
        self.store.remove_macro(id)?;
        self.changed();
        Ok(())
    }

    pub fn scripts(&self) -> AppResult<Vec<Script>> {
        self.store.scripts()
    }

    pub fn save_script(&self, id: Option<u32>, name: &str, code: &str) -> AppResult<u32> {
        let id = self.store.save_script(id, name, code)?;
        self.changed();
        Ok(id)
    }

    pub fn remove_script(&self, id: u32) -> AppResult<()> {
        self.refuse_if_scheduled(&Source::Script { id })?;
        self.store.remove_script(id)?;
        self.changed();
        Ok(())
    }

    fn refuse_if_scheduled(&self, source: &Source) -> AppResult<()> {
        match self.store.schedules()?.into_iter().find(|s| s.spec.source == *source) {
            Some(s) => Err(AppError::validation("schedule", &s.spec.name)),
            None => Ok(()),
        }
    }

    // Runs

    pub fn runs(&self) -> Vec<Run> {
        self.runner.list()
    }

    pub fn run_log(&self, run: u32, device: &DeviceId) -> Vec<String> {
        self.runner.log(run, device)
    }

    pub fn cancel(&self, run: u32) -> AppResult<()> {
        self.runner.cancel(run)
    }

    pub fn start(&self, spec: RunSpec) -> AppResult<Run> {
        spec.validate()?;
        let (name, program) = self.load(&spec.source)?;
        Ok(self.runner.start(name, program, &spec))
    }

    fn load(&self, source: &Source) -> AppResult<(String, Program)> {
        Ok(match source {
            Source::Macro { id } => {
                let (name, steps) = self.store.macro_steps(*id)?;
                (name, Program::Macro(Arc::new(steps)))
            }
            Source::Script { id } => {
                let s = self.store.script(*id)?;
                (s.name, Program::Script(s.code.into()))
            }
            Source::Code { code } => {
                if code.len() > CODE_MAX {
                    return Err(AppError::validation("code", &format!("0..{CODE_MAX} bytes")));
                }
                ("Uji coba skrip".into(), Program::Script(code.as_str().into()))
            }
        })
    }

    // Schedules

    pub fn schedules(&self) -> AppResult<Vec<Schedule>> {
        let now = now_ms();
        let mut list = self.store.schedules()?;
        for s in &mut list {
            s.next_at = schedule::next(&s.spec, now, s.last_result.is_some());
        }
        Ok(list)
    }

    pub fn save_schedule(&self, id: Option<u32>, spec: ScheduleSpec) -> AppResult<()> {
        schedule::validate(&spec)?;
        self.load(&spec.source)?;
        if let Timing::Once { at } = spec.timing
            && spec.enabled
            && at <= now_ms()
        {
            return Err(AppError::validation("at", "future"));
        }
        if matches!(spec.audience, Audience::Group { .. }) && self.ports.groups.is_none() {
            return Err(AppError::ModuleDisabled { module: "groups".into() });
        }
        match id {
            None => self.store.save_schedule(None, &spec)?,
            // A changed schedule is a new one: what happened before does not count.
            Some(old) => {
                self.store.save_schedule(Some(old), &spec)?;
                self.store.forget_result(old)?;
                self.planned.lock().expect("poisoned").next.remove(&old);
            }
        }
        self.changed();
        Ok(())
    }

    pub fn remove_schedule(&self, id: u32) -> AppResult<()> {
        self.store.remove_schedule(id)?;
        self.planned.lock().expect("poisoned").next.remove(&id);
        self.changed();
        Ok(())
    }

    fn handle_missed(&self, now: f64) -> AppResult<()> {
        for s in self.store.schedules()? {
            if let Timing::Once { at } = s.spec.timing
                && s.spec.enabled
                && s.last_result.is_none()
                && now - at > schedule::GRACE_MS
            {
                self.store.note_schedule(s.id, at, ScheduleResult::Missed)?;
            }
        }
        Ok(())
    }

    pub(crate) fn tick(&self, now: f64) -> AppResult<()> {
        let mut any = false;
        for s in self.store.schedules()? {
            let due = {
                let mut p = self.planned.lock().expect("poisoned");
                let next = p
                    .next
                    .entry(s.id)
                    .or_insert_with(|| schedule::next(&s.spec, now, s.last_result.is_some()));
                let due = next.filter(|t| *t <= now);
                if due.is_some() {
                    let once = matches!(s.spec.timing, Timing::Once { .. });
                    *next = if once { None } else { schedule::next(&s.spec, now, true) };
                }
                due
            };
            let Some(due) = due else { continue };
            any = true;
            let result = if now - due > schedule::GRACE_MS {
                // The computer slept through it.
                ScheduleResult::Missed
            } else {
                self.fire(&s)
            };
            self.store.note_schedule(s.id, due, result)?;
        }
        if any {
            self.changed();
        }
        Ok(())
    }

    fn fire(&self, s: &Schedule) -> ScheduleResult {
        let busy = self.planned.lock().expect("poisoned").runs.get(&s.id).copied();
        if busy.is_some_and(|run| self.runner.is_running(run)) {
            return ScheduleResult::Skipped;
        }
        let started = self.audience(&s.spec.audience).and_then(|targets| {
            self.start(RunSpec { source: s.spec.source.clone(), targets, loops: s.spec.loops, speed: 1.0 })
        });
        match started {
            Ok(run) => {
                self.planned.lock().expect("poisoned").runs.insert(s.id, run.id);
                ScheduleResult::Started
            }
            Err(e) => {
                tracing::warn!("schedule {}: {e}", s.spec.name);
                ScheduleResult::Failed
            }
        }
    }

    fn audience(&self, a: &Audience) -> AppResult<Vec<DeviceId>> {
        match a {
            Audience::Devices { ids } => Ok(ids.clone()),
            Audience::Group { id } => {
                let groups =
                    self.ports.groups.as_ref().ok_or(AppError::ModuleDisabled { module: "groups".into() })?;
                groups.members(*id)?.ok_or_else(|| AppError::validation("groupId", "unknown"))
            }
        }
    }
}

#[cfg(test)]
mod tests;
