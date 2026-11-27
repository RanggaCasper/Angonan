use tauri_build::{Attributes, DefaultPermissionRule, InlinedPlugin};

/// Plugin name and commands. `scripts/check-boundaries.mjs` keeps this in step with the code.
const PLUGINS: &[(&str, &[&str])] = &[
    ("shell-app", &["get_modules", "get_realtime_endpoint", "open_control_window", "close_control_window"]),
    ("settings", &["get", "set"]),
    (
        "devices",
        &[
            "list",
            "refresh",
            "health",
            "adb_status",
            "restart_adb",
            "wireless_enable",
            "wireless_connect",
            "wireless_disconnect",
            "wireless_pair",
            "wireless_services",
        ],
    ),
    ("batch", &["list", "start", "start_wallpaper", "screen_sizes", "cancel"]),
    (
        "automation",
        &[
            "recorder_state",
            "record_start",
            "record_stop",
            "macros",
            "rename_macro",
            "remove_macro",
            "scripts",
            "save_script",
            "remove_script",
            "runs",
            "run_log",
            "start_run",
            "cancel_run",
            "schedules",
            "save_schedule",
            "remove_schedule",
        ],
    ),
    ("stream", &["stats"]),
    ("control", &["key_action", "rotate", "screenshot", "type_text"]),
    ("sync", &["start", "update_targets", "stop", "state", "type_text"]),
    ("templates", &["list", "save", "remove"]),
    (
        "groups",
        &[
            "snapshot",
            "create",
            "rename",
            "remove",
            "reorder",
            "assign",
            "unassign",
            "set_alias",
            "set_labels",
        ],
    ),
];

fn main() {
    let mut attributes = Attributes::new();
    for (name, commands) in PLUGINS {
        attributes = attributes.plugin(
            name,
            InlinedPlugin::new()
                .commands(commands)
                .default_permission(DefaultPermissionRule::AllowAllCommands),
        );
    }
    tauri_build::try_build(attributes).expect("tauri build");
}
