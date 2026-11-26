//! The same task on many devices, with a concurrency limit and a result each.

mod axml;
mod bundle;
mod install;
mod ops;
mod wallpaper;

pub use wallpaper::{ScreenSize, WallpaperImage, WallpaperScreens};

use angonan_core::ports::{AdbPort, DeviceDirectory};
use angonan_core::{AppError, AppResult, DeviceId, DeviceState, EventBus};
use serde::{Deserialize, Serialize};
use specta::Type;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tokio::sync::{Semaphore, watch};
use tokio::time::Instant;

const HISTORY: usize = 50;
const OUTPUT_MAX: usize = 16 * 1024;
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);

/// Pictures of a wallpaper job by device; empty for other jobs.
type Images = HashMap<DeviceId, Vec<u8>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum JobSpec {
    /// One APK, or an archive of split APKs: `.apks`, `.xapk`, `.apkm`, `.zip`.
    InstallApk {
        path: String,
        /// Grant runtime permissions (Android 6+).
        grant: bool,
    },
    Uninstall {
        package: String,
    },
    Launch {
        package: String,
    },
    ForceStop {
        package: String,
    },
    Push {
        local: String,
        remote_dir: String,
    },
    Pull {
        remote: String,
        local_dir: String,
    },
    Shell {
        command: String,
    },
    /// A picture per device; started with `start_wallpaper`, which brings the pictures.
    Wallpaper {
        screens: WallpaperScreens,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TaskStatus {
    Queued,
    Running,
    Ok,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub device: DeviceId,
    pub status: TaskStatus,
    /// 0..100 while a file is transferred.
    pub progress: Option<u8>,
    pub output: String,
    pub error: Option<AppError>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum JobState {
    Running,
    Done,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Job {
    pub id: u32,
    pub spec: JobSpec,
    pub state: JobState,
    /// Milliseconds since 1970.
    pub started_at: f64,
    pub tasks: Vec<Task>,
}

/// A job appeared or changed state (`task` empty), or one of its tasks changed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct JobUpdate {
    pub job_id: u32,
    pub state: JobState,
    pub job: Option<Job>,
    pub task: Option<Task>,
}

#[derive(Default)]
struct Jobs {
    next: u32,
    order: VecDeque<u32>,
    jobs: BTreeMap<u32, Job>,
    cancel: HashMap<u32, watch::Sender<bool>>,
}

pub struct BatchService {
    adb: Arc<dyn AdbPort>,
    directory: Arc<dyn DeviceDirectory>,
    bus: EventBus,
    jobs: Mutex<Jobs>,
}

impl BatchService {
    pub fn new(adb: Arc<dyn AdbPort>, directory: Arc<dyn DeviceDirectory>, bus: EventBus) -> Arc<Self> {
        Arc::new(Self { adb, directory, bus, jobs: Mutex::default() })
    }

    /// Newest first.
    pub fn list(&self) -> Vec<Job> {
        let j = self.jobs.lock().expect("poisoned");
        j.order.iter().rev().filter_map(|id| j.jobs.get(id).cloned()).collect()
    }

    /// Starts a job. Devices run in the given order, at most `concurrency` at once.
    pub fn start(
        self: &Arc<Self>,
        spec: JobSpec,
        targets: Vec<DeviceId>,
        concurrency: u32,
    ) -> AppResult<Job> {
        if matches!(spec, JobSpec::Wallpaper { .. }) {
            return Err(AppError::validation("kind", "startWallpaper"));
        }
        self.launch(spec, targets, concurrency, Images::new())
    }

    /// Sets a different wallpaper on each device, in the order of `images`.
    pub fn start_wallpaper(
        self: &Arc<Self>,
        images: Vec<WallpaperImage>,
        screens: WallpaperScreens,
        concurrency: u32,
    ) -> AppResult<Job> {
        let mut pictures = Images::new();
        let mut targets = Vec::with_capacity(images.len());
        for image in &images {
            if !pictures.contains_key(&image.device) {
                pictures.insert(image.device.clone(), wallpaper::decode(image)?);
                targets.push(image.device.clone());
            }
        }
        self.launch(JobSpec::Wallpaper { screens }, targets, concurrency, pictures)
    }

    /// Screens of the devices that answered, in portrait.
    pub async fn screen_sizes(&self, ids: Vec<DeviceId>) -> Vec<ScreenSize> {
        let mut asking = tokio::task::JoinSet::new();
        for id in ids {
            let adb = self.adb.clone();
            asking.spawn(async move { wallpaper::screen_size(&*adb, &id).await });
        }
        let mut sizes = Vec::new();
        while let Some(r) = asking.join_next().await {
            match r {
                Ok(Ok(size)) => sizes.push(size),
                Ok(Err(e)) => tracing::debug!("screen size: {e}"),
                Err(e) => tracing::error!("screen size: {e}"),
            }
        }
        sizes
    }

    fn launch(
        self: &Arc<Self>,
        spec: JobSpec,
        mut targets: Vec<DeviceId>,
        concurrency: u32,
        images: Images,
    ) -> AppResult<Job> {
        ops::validate(&spec)?;
        let mut seen = std::collections::HashSet::new();
        targets.retain(|t| seen.insert(t.clone()));
        if targets.is_empty() {
            return Err(AppError::validation("targets", "empty"));
        }
        if !(1..=64).contains(&concurrency) {
            return Err(AppError::validation("concurrency", "1..64"));
        }
        let (cancel, cancelled) = watch::channel(false);
        let job = {
            let mut j = self.jobs.lock().expect("poisoned");
            j.next += 1;
            let job = Job {
                id: j.next,
                spec,
                state: JobState::Running,
                started_at: SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map_or(0.0, |d| d.as_millis() as f64),
                tasks: targets
                    .iter()
                    .map(|device| Task {
                        device: device.clone(),
                        status: TaskStatus::Queued,
                        progress: None,
                        output: String::new(),
                        error: None,
                    })
                    .collect(),
            };
            j.jobs.insert(job.id, job.clone());
            j.order.push_back(job.id);
            j.cancel.insert(job.id, cancel);
            // Only finished jobs are forgotten.
            while j.order.len() > HISTORY {
                let Some(at) = j.order.iter().position(|id| j.jobs[id].state != JobState::Running) else {
                    break;
                };
                if let Some(old) = j.order.remove(at) {
                    j.jobs.remove(&old);
                }
            }
            job
        };
        self.bus.publish(JobUpdate { job_id: job.id, state: job.state, job: Some(job.clone()), task: None });
        tokio::spawn(self.clone().run(job.clone(), concurrency as usize, cancelled, Arc::new(images)));
        Ok(job)
    }

    /// Queued devices are skipped; running ones are interrupted.
    pub fn cancel(&self, job: u32) -> AppResult<()> {
        match self.jobs.lock().expect("poisoned").cancel.get(&job) {
            Some(c) => {
                let _ = c.send(true);
                Ok(())
            }
            None => Err(AppError::validation("jobId", "not running")),
        }
    }

    async fn run(
        self: Arc<Self>,
        job: Job,
        concurrency: usize,
        cancelled: watch::Receiver<bool>,
        images: Arc<Images>,
    ) {
        let permits = Arc::new(Semaphore::new(concurrency));
        let spec = Arc::new(job.spec);
        let opened = Arc::new(bundle::Opened::default());
        let mut running = tokio::task::JoinSet::new();
        for task in job.tasks {
            let (this, permits, spec, opened, images, mut cancelled) = (
                self.clone(),
                permits.clone(),
                spec.clone(),
                opened.clone(),
                images.clone(),
                cancelled.clone(),
            );
            running.spawn(async move {
                let device = task.device;
                let result = tokio::select! {
                    biased;
                    _ = cancelled.wait_for(|c| *c) => None,
                    r = async {
                        let _permit = permits.acquire().await;
                        this.change(job.id, &device, |t| t.status = TaskStatus::Running);
                        this.one(job.id, &spec, &opened, &images, &device).await
                    } => Some(r),
                };
                this.change(job.id, &device, |t| {
                    t.progress = None;
                    match result {
                        Some(Ok(output)) => {
                            t.status = TaskStatus::Ok;
                            t.output = output;
                        }
                        Some(Err((output, e))) => {
                            t.status = TaskStatus::Failed;
                            t.output = output;
                            t.error = Some(e);
                        }
                        None => t.status = TaskStatus::Cancelled,
                    }
                });
            });
        }
        while let Some(r) = running.join_next().await {
            if let Err(e) = r {
                tracing::error!("batch task: {e}");
            }
        }
        let state = if *cancelled.borrow() { JobState::Cancelled } else { JobState::Done };
        let mut j = self.jobs.lock().expect("poisoned");
        j.cancel.remove(&job.id);
        if let Some(job) = j.jobs.get_mut(&job.id) {
            job.state = state;
        }
        drop(j);
        self.bus.publish(JobUpdate { job_id: job.id, state, job: None, task: None });
    }

    async fn one(
        &self,
        job: u32,
        spec: &JobSpec,
        opened: &bundle::Opened,
        images: &Images,
        device: &DeviceId,
    ) -> Result<String, (String, AppError)> {
        let plain = |e| (String::new(), e);
        let state = self.directory.get(device).map(|d| d.state);
        match state {
            Some(DeviceState::Online) => {}
            Some(DeviceState::Unauthorized) => {
                return Err(plain(AppError::Unauthorized { id: device.clone() }));
            }
            Some(_) => return Err(plain(AppError::DeviceOffline { id: device.clone() })),
            None => return Err(plain(AppError::DeviceNotFound { id: device.clone() })),
        }
        let progress = self.progress(job, device);
        ops::run(&self.adb, &*self.directory, spec, opened, images, device, progress)
            .await
            .map(shorten)
            .map_err(|(o, e)| (shorten(o), e))
    }

    fn progress(&self, job: u32, device: &DeviceId) -> angonan_core::ports::Progress {
        let last = Mutex::new((Instant::now() - PROGRESS_INTERVAL, 255u8));
        let (bus, device) = (self.bus.clone(), device.clone());
        Arc::new(move |done, total| {
            let percent = (done * 100).checked_div(total).unwrap_or(100).min(100) as u8;
            let mut last = last.lock().expect("poisoned");
            if last.1 == percent || (last.0.elapsed() < PROGRESS_INTERVAL && percent < 100) {
                return;
            }
            *last = (Instant::now(), percent);
            bus.publish(JobUpdate {
                job_id: job,
                state: JobState::Running,
                job: None,
                task: Some(Task {
                    device: device.clone(),
                    status: TaskStatus::Running,
                    progress: Some(percent),
                    output: String::new(),
                    error: None,
                }),
            });
        })
    }

    fn change(&self, job: u32, device: &DeviceId, f: impl FnOnce(&mut Task)) {
        let mut j = self.jobs.lock().expect("poisoned");
        let Some(job) = j.jobs.get_mut(&job) else { return };
        let Some(task) = job.tasks.iter_mut().find(|t| t.device == *device) else { return };
        f(task);
        let update = JobUpdate { job_id: job.id, state: job.state, job: None, task: Some(task.clone()) };
        // Published while locked so that updates keep their order.
        self.bus.publish(update);
    }
}

/// Keeps the beginning and the end of long output.
fn shorten(s: String) -> String {
    if s.len() <= OUTPUT_MAX {
        return s;
    }
    let cut = |at: usize| (0..=at).rev().find(|i| s.is_char_boundary(*i)).unwrap_or(0);
    let (head, tail) = (cut(OUTPUT_MAX / 2), cut(s.len() - OUTPUT_MAX / 2));
    format!("{}\n…\n{}", &s[..head], &s[tail..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortens_long_output_on_character_boundaries() {
        assert_eq!(shorten("halo".into()), "halo");
        let long = "é🙂".repeat(10_000);
        let s = shorten(long);
        assert!(s.len() < OUTPUT_MAX + 16 && s.contains('…'));
    }
}
