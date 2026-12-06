<img src="docs/brand/angonan-logo.png" alt="Angonan" width="320">

# Angonan

**English** | [Bahasa Indonesia](README.id.md)

Mirror and bulk-control many Android phones from one Windows PC. No root needed.

- Live thumbnail grid; streams that are not visible are stopped.
- Full control window: touch, swipe, type, phone buttons, screenshots, rotation.
- Sync mode: one master phone, many targets.
- SIM card operator names are detected automatically (dual SIM included).
- Groups, labels, and aliases.
- Bulk jobs: APKs, apps, files, and shell commands.
- Marker wallpapers: a sequence number or name per phone with the Angonan logo, set without root.
- Automation: record/play macros, JavaScript scripts, a scheduler.
- Wireless connections: `adb tcpip`, Android 11+ pairing, and LAN discovery.

Architecture: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Status and performance:
[Phase 1](docs/reports/fase-1.md), [Phase 2](docs/reports/fase-2.md). The design docs and
reports are written in Indonesian.

## Download

Get the Windows installer from [Releases](https://github.com/RanggaCasper/Angonan/releases/latest).
Angonan checks for a new version at startup and once a day, and shows a notice with a link to the
download page; you can also check by hand in **Settings → Updates**. The check only reads the
public release list on GitHub.

## Building

Requirements: Windows 10/11, [Node.js](https://nodejs.org) 24.15+, pnpm 12 (`npm i -g pnpm`),
[Rust](https://rustup.rs) stable, Visual Studio 2022 Build Tools with "Desktop
development with C++".

```powershell
pnpm install
pnpm bootstrap  # download scrcpy-server + adb (SHA-256 checked), generate bindings
pnpm dev        # run with hot reload
pnpm build      # installer in src-tauri/target/release/bundle/nsis
```

| Command | Purpose |
|---|---|
| `pnpm lint` / `pnpm typecheck` | ESLint and TypeScript |
| `pnpm check:boundaries` | module boundaries, cycles, command permissions, violation fixtures |
| `pnpm test` / `pnpm test:rust` | frontend / backend unit tests |
| `pnpm test:ui` | the real app + fake phones (needs `pnpm build` and `cargo build --release -p angonan-testkit --bin fake-adb`) |
| `pnpm test:emulator` | running Android emulators |
| `pnpm gen:bindings` | regenerate TypeScript types from Rust |

`pnpm test:emulator` only touches emulators. Physical phones take part only when their serial
is named: `$env:ANGONAN_E2E_SERIALS="SERIAL1,SERIAL2"`. These tests open apps, rotate the
screen, and overwrite the clipboard.

Environment variables: `ANGONAN_ADB_PORT`, `ANGONAN_DATA_DIR` (runs a separate instance),
`ANGONAN_LOG` (e.g. `debug`). Release logs are in `%APPDATA%\id.angonan.desktop\logs`.

## Publishing a release

1. Raise `version` in `src-tauri/app/tauri.conf.json` (e.g. `0.2.0`) and commit.
2. Push a matching tag: `git tag v0.2.0 && git push origin v0.2.0`.

The [Release](.github/workflows/release.yml) workflow builds the installer and publishes it as a
GitHub release; a tag with a suffix such as `v0.3.0-beta.1` becomes a pre-release, which the
update check skips.

## Turning modules on and off

Edit [angonan.modules.json](angonan.modules.json), then rebuild. `sync` and `automation` need
`control`, and `control` needs `mirror`; other invalid combinations are rejected with a clear
message.

## Adding a module

```powershell
pnpm new:module reports            # layer + crate
pnpm new:module reports --layer    # just one of them
```

This creates a skeleton that already passes lint and tests. Then:

1. Register it in `angonan.modules.json` and `scripts/modules.mjs`.
2. Add the crate to `[workspace.dependencies]` and make it a cargo feature in `src-tauri/app/Cargo.toml`.
3. Create `src-tauri/app/src/plugins/<name>.rs` (thin commands), register it in `plugins/mod.rs`
   and `wiring.rs`. Allow the commands in `build.rs` and `capabilities/default.json`.
4. `pnpm gen:bindings`, then `pnpm lint`, `pnpm check:boundaries`, `pnpm test`.

Rules:

- Feature crates depend only on `core`. Need another module's capability? Use a trait in `core::ports`.
- Feature layers may import `core`, `ui`, and `devices` through `#layers/<name>`. Other features:
  the event bus, slots (`contribute`), or `import type`.
- New events and slots are declared by their owner through `declare module '#layers/core'`.

## Enabling USB debugging on the phone

1. **Settings → About phone**, tap **Build number** seven times.
2. **Settings → Developer options**, turn on **USB debugging**.
3. Connect with a **data** cable (not a charge-only cable).
4. The phone shows "Allow USB debugging?": check **Always allow**, then **Allow**.

Some brands need an extra permission before the phone can be touched from the PC:

| Brand | Extra setting in Developer options |
|---|---|
| Xiaomi / Redmi / POCO | **USB debugging (Security settings)**; sometimes needs a Mi account and a SIM card |
| OPPO / realme / OnePlus | **Disable permission monitoring** |
| vivo / iQOO | **USB debugging (Security settings)** if present |

## Common problems

**"Not authorized" (unauthorized).** Unlock the phone and accept the dialog. It does not appear?
Developer options → **Revoke USB debugging authorizations**, then unplug and replug the cable.

**The phone does not show up at all.**
- Try another cable; many cables are charge-only.
- Switch the phone's USB mode to "File transfer".
- Drivers: open *Device Manager*. If the phone has an exclamation mark or "ADB Interface" is
  missing, install the [Google USB Driver](https://developer.android.com/studio/run/win-usb) or
  the phone maker's driver via *Update driver → Browse → Let me pick*.

**Often "Offline" or disconnecting by itself.** This is almost always power or the cable.
- Use a **powered** USB hub. Plan for at least 0.5 A per phone (1 A is better); e.g. a 10-port
  hub needs an adapter of about 5 V/10 A.
- Avoid chaining hubs more than two levels deep and cables longer than 1 m.
- Spread hubs across several USB controllers; many PCs have only 1–2.
- Turn off *USB selective suspend* in Power Options.

**The screen shows but touch does not work.** See the extra permissions table above.

**"ADB down".** Another program may be using a different adb version. Close that program, then
Settings → **Restart ADB server** (other programs using ADB are disconnected too).

**The screen rotates back by itself after pressing rotate.** Turn off auto-rotate on the phone.

**Emoji are not typed on Android 6.** Android 6 does not support automatic pasting; the text is
already on the phone's clipboard, so long-press the input field and choose **Paste**.

## Limits

Angonan uses only official Android/ADB APIs. There are no, and will be no, features for
device-identity spoofing, location faking, or bot/anti-spam detection evasion.

## License

Angonan is free software under the [GNU General Public License v3.0](LICENSE) or any later
version. You may use, modify, and redistribute it; distributed versions, modified ones included,
must stay under the GPL and come with their source code.

## Reporting problems

Use the [issue templates](https://github.com/RanggaCasper/Angonan/issues/new/choose) for bugs and
feature requests, in English or Bahasa Indonesia.

## Third-party licenses

Angonan bundles [scrcpy](https://github.com/Genymobile/scrcpy)-server (Apache 2.0) and adb
from the Android SDK Platform-Tools. Full list: [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
