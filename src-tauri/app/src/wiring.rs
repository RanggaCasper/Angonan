use crate::plugins;
use angonan_adb::{AdbConfig, AdbService};
use angonan_core::ports::{Database, RealtimeHandler};
use angonan_core::{AppError, AppResult, EventBus, Settings, SettingsChanged, SettingsStore};
use angonan_realtime::RealtimeServer;
use angonan_storage::SqliteDatabase;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::async_runtime::{block_on, spawn};
use tauri::{App, AppHandle, Manager};

/// Overrides for tests and for running several isolated copies.
const ENV_DATA_DIR: &str = "ANGONAN_DATA_DIR";
const ENV_ADB_PORT: &str = "ANGONAN_ADB_PORT";

pub fn run() {
    let mut builder =
        tauri::Builder::default().plugin(tauri_plugin_dialog::init()).plugin(tauri_plugin_opener::init());
    for p in plugins::all() {
        builder = builder.plugin(p);
    }
    builder
        .setup(|app| Ok(block_on(setup(app))?))
        .on_window_event(|window, event| {
            // Control windows are useless without the main window.
            if window.label() == "main" && matches!(event, tauri::WindowEvent::Destroyed) {
                window.app_handle().exit(0);
            }
        })
        .run(tauri::generate_context!())
        .expect("failed to start Angonan");
}

struct Paths {
    data: PathBuf,
    bin: PathBuf,
    #[cfg_attr(not(feature = "control"), allow(dead_code))]
    screenshots: PathBuf,
}

fn paths(app: &App) -> AppResult<Paths> {
    let p = app.path();
    let data = match std::env::var_os(ENV_DATA_DIR) {
        Some(d) => PathBuf::from(d),
        None => p.app_data_dir().map_err(AppError::internal)?,
    };
    Ok(Paths {
        bin: p.resource_dir().map_err(AppError::internal)?.join("bin"),
        screenshots: p.picture_dir().unwrap_or_else(|_| data.clone()).join("Angonan"),
        data,
    })
}

fn adb_config(settings: &Settings, bin: &Path) -> AdbConfig {
    let bundled = bin.join(if cfg!(windows) { "adb.exe" } else { "adb" });
    let port = std::env::var(ENV_ADB_PORT).ok().and_then(|p| p.parse().ok());
    AdbConfig {
        port: port.unwrap_or(settings.adb.port),
        binary: Some(settings.adb.path.as_ref().map_or(bundled, PathBuf::from)),
    }
}

fn start_logging(dir: &Path) -> Option<tracing_appender::non_blocking::WorkerGuard> {
    use tracing_subscriber::EnvFilter;
    let filter = EnvFilter::try_from_env("ANGONAN_LOG").unwrap_or_else(|_| EnvFilter::new("info"));
    if cfg!(debug_assertions) {
        let _ = tracing_subscriber::fmt().with_env_filter(filter).try_init();
        return None;
    }
    let file = tracing_appender::rolling::Builder::new()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix("angonan")
        .filename_suffix("log")
        .max_log_files(7)
        .build(dir.join("logs"))
        .ok()?;
    let (writer, guard) = tracing_appender::non_blocking(file);
    let _ = tracing_subscriber::fmt().with_env_filter(filter).with_ansi(false).with_writer(writer).try_init();
    Some(guard)
}

async fn setup(app: &mut App) -> AppResult<()> {
    let paths = paths(app)?;
    if let Some(guard) = start_logging(&paths.data) {
        app.manage(guard);
    }
    let handle = app.handle().clone();
    let bus = EventBus::new();
    app.manage(bus.clone());

    let db: Arc<dyn Database> = Arc::new(SqliteDatabase::open(&paths.data.join("angonan.db"))?);
    let settings = Arc::new(SettingsStore::load(db.clone(), bus.clone())?);
    let adb = AdbService::new(adb_config(&settings.get(), &paths.bin), bus.clone());

    #[allow(unused_mut)]
    let mut handlers: Vec<Arc<dyn RealtimeHandler>> = Vec::new();

    #[cfg(feature = "mirror")]
    #[cfg_attr(not(feature = "control"), allow(unused_variables))]
    let mirror_server = {
        use angonan_stream::{ScrcpyServer, StreamHub, StreamState, VideoHandler};
        let jar = std::fs::read(paths.bin.join("scrcpy-server.jar"))
            .map_err(|e| AppError::internal(format!("scrcpy-server.jar: {e}")))?;
        let server = ScrcpyServer::new(adb.port(), jar.into());
        let hub = StreamHub::new(server.clone(), adb.clone(), settings.clone(), bus.clone());
        handlers.push(Arc::new(VideoHandler(hub.clone())));
        spawn(server.clone().watch_devices(bus.clone()));
        spawn(hub.clone().run());
        plugins::forward::<StreamState, _>(&handle, &bus, plugins::stream::StreamStateChanged);
        app.manage(hub);
        server
    };

    #[cfg(feature = "groups")]
    let groups = {
        let groups = Arc::new(angonan_groups::GroupsService::new(db.clone(), bus.clone())?);
        plugins::forward::<angonan_groups::GroupsChanged, _>(&handle, &bus, plugins::groups::GroupsUpdated);
        app.manage(groups.clone());
        groups
    };

    #[cfg(feature = "control")]
    {
        use angonan_control::{ControlHub, ControlState, InputHandler, SyncManager};
        let hub = ControlHub::new(
            mirror_server.clone(),
            adb.clone(),
            adb.port(),
            bus.clone(),
            paths.screenshots.clone(),
        );
        hub.set_screen_off_usb(settings.get().screen_off_usb);
        {
            let (hub, mut rx) = (hub.clone(), bus.subscribe::<SettingsChanged>());
            spawn(async move {
                use tokio::sync::broadcast::error::RecvError;
                loop {
                    match rx.recv().await {
                        Ok(SettingsChanged(s)) => hub.set_screen_off_usb(s.screen_off_usb),
                        Err(RecvError::Lagged(_)) => {}
                        Err(RecvError::Closed) => return,
                    }
                }
            });
        }
        let sync = SyncManager::new(hub.clone());
        handlers.push(InputHandler::new(hub.clone(), sync.clone()));
        spawn(hub.clone().run());
        spawn(sync.clone().run());
        plugins::forward::<ControlState, _>(&handle, &bus, plugins::control::ControlStateChanged);
        #[cfg(feature = "sync")]
        plugins::forward::<angonan_control::SyncState, _>(&handle, &bus, plugins::sync::SyncChanged);
        #[cfg(feature = "automation")]
        {
            use angonan_automation::{AutomationService, Ports};
            use plugins::automation as p;
            let automation = AutomationService::new(
                db.clone(),
                Ports {
                    bus: bus.clone(),
                    input: Arc::new(angonan_control::InputDriver(hub.clone())),
                    adb: adb.port(),
                    directory: adb.clone(),
                    #[cfg(feature = "groups")]
                    groups: Some(groups.clone()),
                    #[cfg(not(feature = "groups"))]
                    groups: None,
                },
            )?;
            spawn(automation.clone().run());
            plugins::forward::<angonan_automation::RunUpdate, _>(&handle, &bus, p::RunUpdated);
            plugins::forward::<angonan_automation::LogLine, _>(&handle, &bus, p::ScriptLogged);
            plugins::forward::<angonan_automation::RecorderState, _>(&handle, &bus, p::RecorderChanged);
            plugins::forward::<angonan_automation::LibraryChanged, _>(&handle, &bus, p::LibraryUpdated);
            app.manage(automation);
        }
        app.manage(hub);
        app.manage(sync);
    }

    #[cfg(feature = "batch")]
    {
        let batch = angonan_batch::BatchService::new(adb.port(), adb.clone(), bus.clone());
        plugins::forward::<angonan_batch::JobUpdate, _>(&handle, &bus, plugins::batch::JobUpdated);
        app.manage(batch);
    }

    #[cfg(feature = "templates")]
    app.manage(Arc::new(angonan_templates::TemplatesService::new(db.clone())?));

    let realtime = RealtimeServer::bind(origins(&handle), handlers).await?;
    app.manage(realtime.endpoint());
    spawn(realtime.run());

    plugins::forward::<angonan_core::DevicesChanged, _>(&handle, &bus, plugins::devices::DeviceListChanged);
    plugins::forward::<angonan_core::AdbStatus, _>(&handle, &bus, plugins::devices::AdbStatusChanged);
    plugins::forward::<SettingsChanged, _>(&handle, &bus, |e| plugins::settings::SettingsChanged(e.0));

    let (adb2, bin, mut changes) = (adb.clone(), paths.bin, bus.subscribe::<SettingsChanged>());
    spawn(async move {
        while let Ok(SettingsChanged(s)) = changes.recv().await {
            adb2.reconfigure(adb_config(&s, &bin));
        }
    });
    spawn(adb.clone().run());
    app.manage(adb);
    app.manage(settings);
    Ok(())
}

/// Pages that may use the realtime socket.
fn origins(app: &AppHandle) -> Vec<String> {
    let mut v: Vec<String> =
        ["http://tauri.localhost", "https://tauri.localhost", "tauri://localhost"].map(String::from).into();
    if cfg!(debug_assertions)
        && let Some(url) = &app.config().build.dev_url
    {
        v.push(url.origin().ascii_serialization());
    }
    v
}
