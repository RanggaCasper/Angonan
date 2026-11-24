//! Scripts run in QuickJS without modules, files or network. The only way out is
//! the device API below.

use angonan_core::ports::{AdbPort, InputPort};
use angonan_core::{
    AppError, AppResult, Device, InputAction, KeyAction, KeyPhase, Point01, TouchPhase, apps,
};
use rquickjs::{CatchResultExt, Context, Function, Runtime};
use serde_json::{Value, json};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use tokio::sync::watch;

const MEMORY: usize = 64 * 1024 * 1024;
const STACK: usize = 512 * 1024;
/// A script that computes this long without calling the device is stuck.
const SILENT: Duration = Duration::from_secs(10);
const WAIT_MAX: u64 = 24 * 3600 * 1000;
const SHELL_LIMIT: Duration = Duration::from_secs(300);
const FRAME: Duration = Duration::from_millis(16);

const PRELUDE: &str = r#"
(() => {
  const call = globalThis.__call;
  delete globalThis.__call;
  const api = (name, ...args) => {
    const r = JSON.parse(call(name, JSON.stringify(args)));
    if (r.error !== undefined) throw new Error(r.error);
    return r.value;
  };
  const show = (v) => typeof v === 'string' ? v : (() => { try { return JSON.stringify(v) ?? String(v) } catch { return String(v) } })();
  const fns = {
    tap: (x, y, hold = 50) => api('tap', x, y, hold),
    swipe: (x1, y1, x2, y2, ms = 300) => api('swipe', x1, y1, x2, y2, ms),
    text: (s) => api('text', String(s)),
    key: (k) => api('key', k),
    launch: (p) => api('launch', p),
    wait: (ms) => api('wait', ms),
    screenshot: () => api('screenshot'),
    shell: (c) => api('shell', c),
    log: (...a) => api('log', a.map(show).join(' ')),
  };
  for (const [k, v] of Object.entries(fns)) Object.defineProperty(globalThis, k, { value: v });
  Object.defineProperty(globalThis, 'device', { value: Object.freeze(JSON.parse(call('device', '[]')).value) });
})();
"#;

pub struct ScriptHost {
    pub device: Device,
    pub loop_index: u32,
    pub input: Arc<dyn InputPort>,
    pub adb: Arc<dyn AdbPort>,
    pub cancelled: watch::Receiver<bool>,
    pub log: Arc<dyn Fn(String) + Send + Sync>,
}

#[derive(Debug, PartialEq)]
pub enum ScriptError {
    Cancelled,
    Failed(String),
}

/// Runs a script to its end. Blocks; call it from a blocking thread.
pub fn run(host: ScriptHost, code: &str, handle: Handle) -> Result<(), ScriptError> {
    static EPOCH: OnceLock<Instant> = OnceLock::new();
    let epoch = *EPOCH.get_or_init(Instant::now);
    let now = move || epoch.elapsed().as_millis() as u64;
    let internal = |e: rquickjs::Error| ScriptError::Failed(e.to_string());

    let cancelled = host.cancelled.clone();
    let id = host.device.id.clone();
    let input = host.input.clone();
    let last_call = Arc::new(AtomicU64::new(now()));
    let stuck = Arc::new(AtomicBool::new(false));

    let runtime = Runtime::new().map_err(internal)?;
    runtime.set_memory_limit(MEMORY);
    runtime.set_max_stack_size(STACK);
    {
        let (cancelled, last_call, stuck) = (cancelled.clone(), last_call.clone(), stuck.clone());
        runtime.set_interrupt_handler(Some(Box::new(move || {
            let silent = now().saturating_sub(last_call.load(Ordering::Relaxed)) > SILENT.as_millis() as u64;
            if silent {
                stuck.store(true, Ordering::Relaxed);
            }
            silent || *cancelled.borrow()
        })));
    }
    let context = Context::full(&runtime).map_err(internal)?;
    let host = Arc::new(host);
    let outcome = context.with(|ctx| -> Result<(), String> {
        let call = {
            let (host, last_call) = (host.clone(), last_call.clone());
            Function::new(ctx.clone(), move |name: String, args: String| -> String {
                let answer = handle.block_on(host.call(&name, &args));
                // Time spent in the device API is not computing.
                last_call.store(now(), Ordering::Relaxed);
                match answer {
                    Ok(value) => json!({ "value": value }).to_string(),
                    Err(e) => json!({ "error": e }).to_string(),
                }
            })
            .map_err(|e| e.to_string())?
        };
        ctx.globals().set("__call", call).map_err(|e| e.to_string())?;
        ctx.eval::<(), _>(PRELUDE).catch(&ctx).map_err(|e| e.to_string())?;
        let mut options = rquickjs::context::EvalOptions::default();
        options.strict = true;
        ctx.eval_with_options::<(), _>(code, options).catch(&ctx).map_err(|e| e.to_string())
    });
    // A script that ended in the middle of a gesture must not leave a finger down.
    input.release(&id);
    if *cancelled.borrow() {
        return Err(ScriptError::Cancelled);
    }
    if stuck.load(Ordering::Relaxed) {
        return Err(ScriptError::Failed(format!("no device call for {} s", SILENT.as_secs())));
    }
    outcome.map_err(|e| ScriptError::Failed(e.trim().to_owned()))
}

fn number(args: &[Value], at: usize, name: &str) -> Result<f64, String> {
    args.get(at)
        .and_then(Value::as_f64)
        .filter(|n| n.is_finite())
        .ok_or_else(|| format!("{name}: argument {} must be a number", at + 1))
}

fn unit(args: &[Value], at: usize, name: &str) -> Result<f32, String> {
    let n = number(args, at, name)?;
    if (0.0..=1.0).contains(&n) {
        Ok(n as f32)
    } else {
        Err(format!("{name}: positions go from 0 to 1, got {n}"))
    }
}

fn string<'a>(args: &'a [Value], at: usize, name: &str) -> Result<&'a str, String> {
    args.get(at).and_then(Value::as_str).ok_or_else(|| format!("{name}: argument {} must be a text", at + 1))
}

/// Android keycodes by name; numbers are used as they are.
fn keycode(name: &str) -> Option<u32> {
    Some(match name.to_ascii_lowercase().as_str() {
        "enter" => 66,
        "backspace" => 67,
        "delete" => 112,
        "tab" => 61,
        "escape" => 111,
        "space" => 62,
        "up" => 19,
        "down" => 20,
        "left" => 21,
        "right" => 22,
        "menu" => 82,
        "search" => 84,
        "wakeup" => 224,
        "sleep" => 223,
        _ => return None,
    })
}

fn nav(name: &str) -> Option<KeyAction> {
    Some(match name.to_ascii_lowercase().as_str() {
        "back" => KeyAction::Back,
        "home" => KeyAction::Home,
        "recent" => KeyAction::Recent,
        "volup" => KeyAction::VolUp,
        "voldown" => KeyAction::VolDown,
        "power" => KeyAction::Power,
        _ => return None,
    })
}

impl ScriptHost {
    async fn call(&self, name: &str, args: &str) -> Result<Value, String> {
        let args: Vec<Value> = serde_json::from_str(args).map_err(|e| e.to_string())?;
        let mut cancelled = self.cancelled.clone();
        tokio::select! {
            biased;
            _ = cancelled.wait_for(|c| *c) => Err("cancelled".into()),
            r = self.act(name, &args) => r,
        }
    }

    async fn act(&self, name: &str, args: &[Value]) -> Result<Value, String> {
        let id = &self.device.id;
        let text = |e: AppError| e.to_string();
        match name {
            "tap" => {
                let p = Point01 { x: unit(args, 0, name)?, y: unit(args, 1, name)? };
                let hold = number(args, 2, name)?.clamp(0.0, 60_000.0) as u64;
                self.touch(TouchPhase::Down, p).await.map_err(text)?;
                tokio::time::sleep(Duration::from_millis(hold)).await;
                self.touch(TouchPhase::Up, p).await.map_err(text)?;
                Ok(Value::Null)
            }
            "swipe" => {
                let a = Point01 { x: unit(args, 0, name)?, y: unit(args, 1, name)? };
                let b = Point01 { x: unit(args, 2, name)?, y: unit(args, 3, name)? };
                let ms = number(args, 4, name)?.clamp(16.0, 60_000.0);
                self.swipe(a, b, Duration::from_millis(ms as u64)).await.map_err(text)?;
                Ok(Value::Null)
            }
            "text" => {
                let s = string(args, 0, name)?.to_owned();
                if !s.is_empty() {
                    let action = if s.is_ascii() {
                        InputAction::Text { text: s }
                    } else {
                        InputAction::Paste { text: s }
                    };
                    self.input.perform(id, &action).await.map_err(text)?;
                }
                Ok(Value::Null)
            }
            "key" => self.key(args).await,
            "launch" => {
                let package = string(args, 0, name)?;
                apps::launch_app(&*self.adb, id, self.device.api_level, package)
                    .await
                    .map_err(|(out, e)| format!("launch: {e} {}", out.trim()))?;
                Ok(Value::Null)
            }
            "wait" => {
                let ms = number(args, 0, name)?;
                if ms < 0.0 || ms > WAIT_MAX as f64 {
                    return Err("wait: 0 to 86400000 ms".into());
                }
                tokio::time::sleep(Duration::from_millis(ms as u64)).await;
                Ok(Value::Null)
            }
            "screenshot" => {
                let path = self.input.screenshot(id).await.map_err(text)?;
                Ok(json!(path.to_string_lossy()))
            }
            "shell" => {
                let out =
                    self.adb.shell_within(id, string(args, 0, name)?, SHELL_LIMIT).await.map_err(text)?;
                Ok(json!({ "output": out.text(), "exitCode": out.exit_code }))
            }
            "log" => {
                (self.log)(string(args, 0, name)?.chars().take(2000).collect());
                Ok(Value::Null)
            }
            "device" => Ok(json!({
                "id": id,
                "model": self.device.model,
                "android": self.device.android_version,
                "api": self.device.api_level,
                "battery": self.device.battery.map(|b| b.level),
                "loop": self.loop_index,
            })),
            _ => Err(format!("unknown function {name}")),
        }
    }

    async fn key(&self, args: &[Value]) -> Result<Value, String> {
        let id = &self.device.id;
        let text = |e: AppError| e.to_string();
        let code = match args.first() {
            Some(Value::Number(n)) => n.as_u64().filter(|n| *n < 1000).map(|n| n as u32),
            Some(Value::String(s)) => {
                if let Some(action) = nav(s) {
                    self.input.perform(id, &InputAction::Nav { action }).await.map_err(text)?;
                    return Ok(Value::Null);
                }
                keycode(s)
            }
            _ => None,
        };
        let keycode = code.ok_or("key: unknown key")?;
        for phase in [KeyPhase::Down, KeyPhase::Up] {
            self.input.perform(id, &InputAction::Key { phase, keycode, meta: 0 }).await.map_err(text)?;
        }
        Ok(Value::Null)
    }

    async fn touch(&self, phase: TouchPhase, p: Point01) -> AppResult<()> {
        self.input.perform(&self.device.id, &InputAction::Touch { phase, pointer: 0, p }).await
    }

    async fn swipe(&self, a: Point01, b: Point01, total: Duration) -> AppResult<()> {
        self.touch(TouchPhase::Down, a).await?;
        let start = tokio::time::Instant::now();
        loop {
            tokio::time::sleep(FRAME).await;
            let t = (start.elapsed().as_secs_f32() / total.as_secs_f32()).min(1.0);
            let p = Point01 { x: a.x + (b.x - a.x) * t, y: a.y + (b.y - a.y) * t };
            self.touch(TouchPhase::Move, p).await?;
            if t >= 1.0 {
                break;
            }
        }
        self.touch(TouchPhase::Up, b).await
    }
}
