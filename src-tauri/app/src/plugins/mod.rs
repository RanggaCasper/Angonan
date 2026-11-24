//! One Tauri plugin per module. Commands only delegate.

pub mod devices;
pub mod settings;
pub mod shell_app;

#[cfg(feature = "automation")]
pub mod automation;
#[cfg(feature = "batch")]
pub mod batch;
#[cfg(feature = "control")]
pub mod control;
#[cfg(feature = "groups")]
pub mod groups;
#[cfg(feature = "mirror")]
pub mod stream;
#[cfg(feature = "sync")]
pub mod sync;
#[cfg(feature = "templates")]
pub mod templates;

use angonan_core::EventBus;
use serde::Serialize;
use specta_typescript::Typescript;
use std::path::Path;
use tauri::plugin::TauriPlugin;
use tauri::{AppHandle, Wry};
use tauri_specta::{Builder, Event};
use tokio::sync::broadcast::error::RecvError;

/// `include_str!`-free header so generated files are recognisable and lint-free.
const HEADER: &str =
    "/* eslint-disable */\n// Dibuat otomatis oleh `pnpm gen:bindings`. Jangan diubah manual.\n";

fn plugin(name: &'static str, make: fn() -> Builder<Wry>) -> TauriPlugin<Wry> {
    let builder = make();
    tauri::plugin::Builder::new(name)
        .invoke_handler(builder.invoke_handler())
        .setup(move |app, _| {
            builder.mount_events(app);
            Ok(())
        })
        .build()
}

/// All modules compiled into this build.
pub fn all() -> Vec<TauriPlugin<Wry>> {
    let mut v = vec![
        plugin(shell_app::NAME, shell_app::builder),
        plugin(settings::NAME, settings::builder),
        plugin(devices::NAME, devices::builder),
    ];
    let _ = &mut v;
    #[cfg(feature = "mirror")]
    v.push(plugin(stream::NAME, stream::builder));
    #[cfg(feature = "control")]
    v.push(plugin(control::NAME, control::builder));
    #[cfg(feature = "sync")]
    v.push(plugin(sync::NAME, sync::builder));
    #[cfg(feature = "templates")]
    v.push(plugin(templates::NAME, templates::builder));
    #[cfg(feature = "groups")]
    v.push(plugin(groups::NAME, groups::builder));
    #[cfg(feature = "batch")]
    v.push(plugin(batch::NAME, batch::builder));
    #[cfg(feature = "automation")]
    v.push(plugin(automation::NAME, automation::builder));
    v
}

type Export = Box<dyn Fn(&Path)>;

/// Output file (relative to `layers/`) and exporter of every module.
pub fn bindings() -> Vec<(&'static str, Export)> {
    fn export(make: fn() -> Builder<Wry>) -> Export {
        Box::new(move |path| {
            make()
                .disable_serde_phases()
                .export(Typescript::default().header(HEADER), path)
                .expect("export bindings");
        })
    }
    let mut v: Vec<(&'static str, Export)> = vec![
        ("core/generated/shell-app.ts", export(shell_app::builder)),
        ("core/generated/settings.ts", export(settings::builder)),
        ("devices/generated/devices.ts", export(devices::builder)),
    ];
    let _ = &mut v;
    #[cfg(feature = "mirror")]
    v.push(("mirror/generated/stream.ts", export(stream::builder)));
    #[cfg(feature = "control")]
    v.push(("mirror/generated/control.ts", export(control::builder)));
    #[cfg(feature = "sync")]
    v.push(("sync/generated/sync.ts", export(sync::builder)));
    #[cfg(feature = "templates")]
    v.push(("sync/generated/templates.ts", export(templates::builder)));
    #[cfg(feature = "groups")]
    v.push(("groups/generated/groups.ts", export(groups::builder)));
    #[cfg(feature = "batch")]
    v.push(("batch/generated/batch.ts", export(batch::builder)));
    #[cfg(feature = "automation")]
    v.push(("automation/generated/automation.ts", export(automation::builder)));
    v
}

/// Forwards a bus event to all windows as a typed Tauri event.
pub(crate) fn forward<E, T>(app: &AppHandle, bus: &EventBus, wrap: fn(E) -> T)
where
    E: angonan_core::Event,
    T: Event + Serialize + Clone + Send + 'static,
{
    let mut rx = bus.subscribe::<E>();
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(e) => {
                    let _ = wrap(e).emit(&app);
                }
                // Revisions tell the frontend that it missed something.
                Err(RecvError::Lagged(n)) => tracing::warn!("{n} events skipped"),
                Err(RecvError::Closed) => return,
            }
        }
    });
}
