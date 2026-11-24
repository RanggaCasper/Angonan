use crate::model::*;
use crate::script::{self, ScriptError, ScriptHost};
use crate::service::Ports;
use angonan_core::{AppError, AppResult, DeviceId, DeviceState};
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::watch;
use tokio::time::Instant;

const HISTORY: usize = 50;
const LOG_LINES: usize = 500;

/// What a device executes, loaded once per run.
#[derive(Clone)]
pub enum Program {
    Macro(Arc<Vec<MacroStep>>),
    Script(Arc<str>),
}

#[derive(Default)]
struct Runs {
    next: u32,
    order: VecDeque<u32>,
    runs: BTreeMap<u32, Run>,
    cancel: HashMap<u32, watch::Sender<bool>>,
    logs: HashMap<(u32, DeviceId), VecDeque<String>>,
}

pub struct Runner {
    ports: Ports,
    runs: Mutex<Runs>,
}

pub fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_millis() as f64)
}

impl Runner {
    pub fn new(ports: Ports) -> Arc<Self> {
        Arc::new(Self { ports, runs: Mutex::default() })
    }

    /// Newest first.
    pub fn list(&self) -> Vec<Run> {
        let r = self.runs.lock().expect("poisoned");
        r.order.iter().rev().filter_map(|id| r.runs.get(id).cloned()).collect()
    }

    pub fn is_running(&self, run: u32) -> bool {
        self.runs.lock().expect("poisoned").cancel.contains_key(&run)
    }

    pub fn log(&self, run: u32, device: &DeviceId) -> Vec<String> {
        let r = self.runs.lock().expect("poisoned");
        r.logs.get(&(run, device.clone())).map(|l| l.iter().cloned().collect()).unwrap_or_default()
    }

    pub fn cancel(&self, run: u32) -> AppResult<()> {
        match self.runs.lock().expect("poisoned").cancel.get(&run) {
            Some(c) => {
                let _ = c.send(true);
                Ok(())
            }
            None => Err(AppError::validation("runId", "not running")),
        }
    }

    pub fn start(self: &Arc<Self>, name: String, program: Program, spec: &RunSpec) -> Run {
        let mut seen = std::collections::HashSet::new();
        let targets: Vec<_> = spec.targets.iter().filter(|t| seen.insert((*t).clone())).cloned().collect();
        let (cancel, cancelled) = watch::channel(false);
        let run = {
            let mut r = self.runs.lock().expect("poisoned");
            r.next += 1;
            let run = Run {
                id: r.next,
                name,
                loops: spec.loops,
                status: RunStatus::Running,
                started_at: now_ms(),
                devices: targets
                    .iter()
                    .map(|d| DeviceRun {
                        device: d.clone(),
                        status: RunStatus::Running,
                        loops_done: 0,
                        error: None,
                    })
                    .collect(),
            };
            r.runs.insert(run.id, run.clone());
            r.order.push_back(run.id);
            r.cancel.insert(run.id, cancel);
            while r.order.len() > HISTORY {
                let Some(at) = r.order.iter().position(|id| r.runs[id].status != RunStatus::Running) else {
                    break;
                };
                if let Some(old) = r.order.remove(at) {
                    r.runs.remove(&old);
                    r.logs.retain(|(id, _), _| *id != old);
                }
            }
            run
        };
        self.ports.bus.publish(RunUpdate {
            run_id: run.id,
            status: run.status,
            run: Some(run.clone()),
            device: None,
        });
        tokio::spawn(self.clone().drive(run.clone(), program, spec.speed, cancelled));
        run
    }

    async fn drive(
        self: Arc<Self>,
        run: Run,
        program: Program,
        speed: f32,
        cancelled: watch::Receiver<bool>,
    ) {
        let mut tasks = tokio::task::JoinSet::new();
        for d in &run.devices {
            let (this, device, program, mut cancelled) =
                (self.clone(), d.device.clone(), program.clone(), cancelled.clone());
            let loops = run.loops;
            let run_id = run.id;
            tasks.spawn(async move {
                let result = match program {
                    // The script thread notices the cancellation itself.
                    Program::Script(code) => this.scripted(run_id, &device, code, loops, cancelled).await,
                    Program::Macro(steps) => tokio::select! {
                        biased;
                        _ = cancelled.wait_for(|c| *c) => Err(ScriptError::Cancelled),
                        r = this.replay(run_id, &device, &steps, loops, speed) => {
                            r.map_err(|e| ScriptError::Failed(e.to_string()))
                        }
                    },
                };
                this.ports.input.release(&device);
                this.change(run_id, &device, |d| match result {
                    Ok(()) => d.status = RunStatus::Ok,
                    Err(ScriptError::Cancelled) => d.status = RunStatus::Cancelled,
                    Err(ScriptError::Failed(e)) => {
                        d.status = RunStatus::Failed;
                        d.error = Some(e);
                    }
                });
            });
        }
        while let Some(r) = tasks.join_next().await {
            if let Err(e) = r {
                tracing::error!("run {}: {e}", run.id);
            }
        }
        let mut r = self.runs.lock().expect("poisoned");
        r.cancel.remove(&run.id);
        let status = match r.runs.get_mut(&run.id) {
            None => return,
            Some(run) => {
                let has = |s| run.devices.iter().any(|d| d.status == s);
                run.status = if has(RunStatus::Cancelled) {
                    RunStatus::Cancelled
                } else if has(RunStatus::Failed) || has(RunStatus::Running) {
                    RunStatus::Failed
                } else {
                    RunStatus::Ok
                };
                run.status
            }
        };
        drop(r);
        self.ports.bus.publish(RunUpdate { run_id: run.id, status, run: None, device: None });
    }

    async fn replay(
        &self,
        run: u32,
        device: &DeviceId,
        steps: &[MacroStep],
        loops: u32,
        speed: f32,
    ) -> AppResult<()> {
        self.ports.input.prepare(device).await?;
        for n in 1..=loops {
            // Deadlines instead of sleeps: small delays must not add up and
            // pull devices apart.
            let mut due = Instant::now();
            for s in steps {
                due += Duration::from_secs_f32(s.delay_ms as f32 / 1000.0 / speed);
                tokio::time::sleep_until(due).await;
                self.ports.input.perform(device, &s.action).await?;
            }
            self.ports.input.release(device);
            self.change(run, device, |d| d.loops_done = n);
            // Also keeps a macro without pauses from spinning.
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        Ok(())
    }

    async fn scripted(
        self: &Arc<Self>,
        run: u32,
        device: &DeviceId,
        code: Arc<str>,
        loops: u32,
        cancelled: watch::Receiver<bool>,
    ) -> Result<(), ScriptError> {
        let failed = |e: AppError| ScriptError::Failed(e.to_string());
        let info = self
            .ports
            .directory
            .get(device)
            .ok_or_else(|| failed(AppError::DeviceNotFound { id: device.clone() }))?;
        if info.state != DeviceState::Online {
            return Err(failed(AppError::DeviceOffline { id: device.clone() }));
        }
        self.ports.input.prepare(device).await.map_err(failed)?;
        for n in 1..=loops {
            let (this, d) = (self.clone(), device.clone());
            let host = ScriptHost {
                device: info.clone(),
                loop_index: n,
                input: self.ports.input.clone(),
                adb: self.ports.adb.clone(),
                cancelled: cancelled.clone(),
                log: Arc::new(move |line| this.add_log(run, &d, line)),
            };
            let (code, handle) = (code.clone(), tokio::runtime::Handle::current());
            tokio::task::spawn_blocking(move || script::run(host, &code, handle))
                .await
                .map_err(|e| ScriptError::Failed(e.to_string()))??;
            self.change(run, device, |d| d.loops_done = n);
        }
        Ok(())
    }

    fn add_log(&self, run: u32, device: &DeviceId, line: String) {
        let mut r = self.runs.lock().expect("poisoned");
        let log = r.logs.entry((run, device.clone())).or_default();
        if log.len() >= LOG_LINES {
            log.pop_front();
        }
        log.push_back(line.clone());
        drop(r);
        self.ports.bus.publish(LogLine { run_id: run, device: device.clone(), line });
    }

    fn change(&self, run: u32, device: &DeviceId, f: impl FnOnce(&mut DeviceRun)) {
        let mut r = self.runs.lock().expect("poisoned");
        let Some(run) = r.runs.get_mut(&run) else { return };
        let Some(d) = run.devices.iter_mut().find(|d| d.device == *device) else { return };
        f(d);
        let update = RunUpdate { run_id: run.id, status: run.status, run: None, device: Some(d.clone()) };
        self.ports.bus.publish(update);
    }
}
