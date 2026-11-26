# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

Angonan mirrors and bulk-controls many Android phones from one Windows PC, with no root. It is
a Tauri 2 app: a Rust backend in `src-tauri/` and a Nuxt 4 (SPA, `ssr:false`) frontend split
into Nuxt layers in `layers/`. The full design is in [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md),
and per-phase status is in `docs/reports/`. Docs and UI text are in Indonesian, while code and
code comments are in English.

## Commands

Setup: `pnpm install`, then `pnpm bootstrap`. Bootstrap downloads scrcpy-server and adb from
`third_party/manifest.json`, checks their SHA-256, and generates bindings. The binaries are not
committed.

| Command | Purpose |
|---|---|
| `pnpm dev` / `pnpm build` | Tauri dev / NSIS installer (via `scripts/tauri.mjs`, which passes the enabled modules as cargo features) |
| `pnpm lint`, `pnpm typecheck` | ESLint (also enforces layer boundaries), vue-tsc |
| `pnpm check:boundaries` | crate dependency rules, cycles, command permissions, and checks that `tests/boundaries-fixtures/` are rejected |
| `pnpm test` | Vitest, run once (`layers/*/tests/**`, `scripts/tests/**`) |
| `pnpm test layers/batch/tests/batch.test.ts` | a single frontend test file (add `-t "<name>"` to filter by test name) |
| `pnpm test:rust` | `cargo test --workspace` |
| `cargo test --manifest-path src-tauri/Cargo.toml -p angonan-batch <filter>` | a single crate/test (crates are named `angonan-<dir>`) |
| `pnpm test:emulator` | `#[ignore]` tests in `src-tauri/e2e/tests/emulator.rs` against running emulators, single-threaded |
| `pnpm test:ui` | Playwright against the real built app over WebView2 with fake phones. Needs `pnpm build` and `cargo build --release -p angonan-testkit --bin fake-adb` first |
| `pnpm gen:bindings` | regenerate TS types from Rust. CI fails if `layers/**/generated` differs |
| `pnpm licenses:update` | regenerate `THIRD_PARTY_LICENSES.md`. CI checks it with `--check`, so run it after changing Rust deps |
| `node scripts/build-wallpaper-helper.mjs` | rebuild the committed `src-tauri/crates/batch/android/wallpaper.jar` after changing `Wallpaper.java` (needs JDK 11+ and `ANDROID_HOME`) |
| `pnpm new:module <name> [--layer\|--crate]` | scaffold a module (see README for the remaining manual registration steps) |

CI also runs `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings`.

Always run `pnpm test` through the script, never `vitest` directly. On Windows, Vitest loads
itself twice when the drive letter is lowercase, and `scripts/test.mjs` works around that.

**Physical phones:** `pnpm test:emulator` only touches emulators. Physical devices take part
only when they are named in `ANGONAN_E2E_SERIALS`. The tests rotate screens and overwrite the
clipboard.

Runtime env vars: `ANGONAN_ADB_PORT`, `ANGONAN_DATA_DIR` (run a separate instance),
`ANGONAN_LOG=debug`.

## Architecture

### Modules toggled from one file

[angonan.modules.json](angonan.modules.json) is the single switch for modules. Dependencies
between modules (`sync`/`automation` → `control` → `mirror`) live in `scripts/modules.mjs`, and
invalid combinations fail at build time. The frontend builds `extends` in
`app/nuxt.config.ts` from this file, and the backend turns each feature into a cargo feature
plus one Tauri plugin. `app/` is the Nuxt rootDir on purpose, because Nuxt auto-scans
`<rootDir>/layers/*` and that would make modules impossible to disable.

### Backend (`src-tauri/`)

- `crates/core` holds shared types, `AppError`, the event bus, config, and **`core::ports`
  traits** (`AdbPort`, `DeviceDirectory`, `InputPort`, `JobPort`, `Database`, …).
- Feature crates (`stream`, `control`, `groups`, `templates`, `batch`, `automation`) and
  foundation crates (`adb`, `storage`, `realtime`) **depend only on `core`**. Any cross-module
  capability goes through a port, and `app/src/wiring.rs` injects the implementation. A port
  whose module is disabled is `None`, and its callers return `AppError::ModuleDisabled`.
- Only `src-tauri/app` depends on Tauri, so every other crate tests headless on Linux.
  `app/src/plugins/<module>.rs` holds thin commands only. A new command must be allowed in
  `app/build.rs` and `capabilities/default.json`, and `check:boundaries` verifies this.
- Each plugin has its own `tauri_specta::Builder` and exports to
  `layers/<owner>/generated/`. DTOs are defined once in Rust with `specta::Type`.
- `adb` talks to the adb server over TCP directly (track-devices, shell v2, sync, forward)
  instead of spawning `adb.exe` per call. It reuses an existing server on 5037 if one is up.
- `testkit` is a fake adb server and fake scrcpy, used only as a dev-dependency. Fixtures
  live in `crates/testkit/fixtures/`.
- Each device has two scrcpy sessions: a control-only session that lives as long as the device
  is needed, and a video session that follows visibility and profile (thumb/full). scrcpy
  cannot change its bitrate, size, or fps while running, so changing any of them restarts the
  video session without breaking input. Video goes cold → starting → live → warm → cold.

### Realtime channel

Video and input do not go through `invoke`. They use a local WebSocket (`crates/realtime`,
127.0.0.1, random port, per-session token). Video frames go straight to Web Workers that decode
H.264 with WebCodecs into an `OffscreenCanvas`. Input needs guaranteed ordering, which Tauri
async commands do not provide. Sync-mode fan-out (one master, N targets) happens in Rust
(`control`), not in the frontend.

### Frontend (`layers/`)

- `core` covers the event bus, contribution slots, the Tauri client, i18n, and errors. `ui`
  holds design tokens and components. `devices` is always on.
- Feature layers import only `core`, `ui`, and `devices`, and always through
  `#layers/<name>` (the index, never internal files). They reach other features only through:
  the event bus, slots (`contribute('slot.name', …)`), or `import type`. New events and slots
  are declared by their owner via `declare module '#layers/core'`.
- Raw `invoke`/`listen` is banned outside `core` and `generated/`.
- **Nuxt auto-imports and component auto-registration are disabled** (`imports: { scan: false }`,
  `components: false`), so everything is imported explicitly. That makes boundary violations
  visible to ESLint.
- Each layer has `locales/en.json` and `locales/id.json`. Keep both in sync.

### Hard limits

Use only official Android/ADB APIs. Never add device-identity spoofing, location faking, or
bot/anti-spam detection evasion (this includes random delays meant to disguise automation).
