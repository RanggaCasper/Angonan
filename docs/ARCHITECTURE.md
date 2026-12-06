# Angonan: Arsitektur

Disetujui 25 November 2026 (K1–K6 sesuai usulan); Fase 1 dibangun mengikuti dokumen ini.

**Perubahan saat pembangunan:**

| Rencana | Yang dibangun | Alasan |
|---|---|---|
| Server WebSocket di `stream` | crate fondasi `realtime` | dipakai bersama `stream` (video) dan `control` (input) |
| Port `DisplayGeometry` | event bus `VideoGeometryChanged` + `dumpsys` | lebih sederhana, tanpa trait baru |
| `control` membuka server sendiri | port `MirrorServerPort`, dipenuhi `stream` | `control` butuh modul `mirror` |
| Command `stream.setVisible`/`setProfile` | pesan WebSocket `sub`/`unsub` | langganan mati bersama koneksi; jendela yang crash tidak meninggalkan stream |
| Pesan input langsung `touch` | ditambah `open` | gestur pertama tidak menumpuk saat sesi baru dibuka |
| `devices:adbStatus`, `x:changed` | `plugin:<modul>:<nama>` dari tauri-specta | nama event dibuat otomatis |
| `AppError` | ditambah `controlFailed` | |
| @nuxtjs/i18n | vue-i18n langsung di `layers/core` | routing per bahasa tidak diperlukan |
| Auto-import Nuxt sebagian | mati sepenuhnya | test tidak butuh lingkungan Nuxt |
| `xtask` (Rust) | skrip Node di `scripts/` | tanpa kompilasi tambahan |
| Screenshot ke file atau clipboard | file saja (`Gambar/Angonan`) | clipboard menyusul |
| `settings.patch` | `settings.set` | satu objek utuh divalidasi backend |

Isi: [1 Versi](#1-versi-yang-dikunci) · [2 Modul](#2-diagram-modul-dan-arah-dependensi) · [3 Folder](#3-struktur-folder) · [4 Kontrak](#4-kontrak-frontendbackend) · [5 Alur data](#5-alur-data-penting) · [6 Penegakan batas](#6-penegakan-batas-modul) · [7 Test & CI](#7-test-dan-ci) · [8 Urutan kerja](#8-urutan-kerja-fase-1) · [9 Risiko](#9-risiko) · [10 Keputusan](#10-keputusan-yang-perlu-dikonfirmasi)

---

## 1. Versi yang dikunci

Diperiksa di npm, crates.io, dan GitHub pada tanggal di atas.

| Komponen | Versi | Catatan |
|---|---|---|
| Tauri / CLI | 2.12.x | |
| Nuxt | 4.7.0 | butuh Node ≥ 24.15; mesin ini 24.21 |
| Vue / Pinia / @pinia/nuxt | 3.5.x / 4.1 / 1.0 | |
| TypeScript | **6.0.3**, bukan 7.0 | `typescript-eslint` baru mendukung `<6.1`; tanpa itu lint batas modul tidak jalan |
| vue-i18n | 11.4 | `id` default, `en` lengkap |
| Vitest / @nuxt/test-utils | 5.1 / 4.4 | |
| ESLint + eslint-plugin-boundaries | 10 + 7.4 | |
| tauri-specta | `=2.0.0-rc.29` | masih RC, jadi dikunci persis; lihat §4.1 |
| rusqlite (bundled) | 0.43 | |
| rquickjs | 0.14 | Fase 2 |
| scrcpy-server | **5.0.1** | minSdk 21, mencakup Android 6.0 |
| platform-tools | 37.0.x | versi persis dan SHA-256 dikunci di `third_party/manifest.json` |

Protokol scrcpy bersifat internal dan boleh berubah di setiap rilis. Semua detail
wire ada di satu tempat (`stream::protocol` dan `control::protocol`), diuji dengan
byte fixture, dan versi server selalu dikunci bersama kode.

---

## 2. Diagram modul dan arah dependensi

Panah berarti "bergantung pada".

### 2.1 Backend (crate)

```mermaid
flowchart TB
  app["app (Tauri)<br/>merangkai modul, command tipis"]

  subgraph fitur["Fitur: tidak saling kenal"]
    stream
    control
    groups["groups (usulan)"]
    templates["templates (usulan)"]
    batch["batch (F2)"]
    automation["automation (F2)"]
    api["api (F3)"]
  end

  subgraph fondasi["Fondasi: selalu aktif"]
    adb
    storage
    realtime
  end

  core["core<br/>tipe, error, event bus, config, ports (trait)"]

  app --> fitur
  app --> fondasi
  stream --> core
  control --> core
  groups --> core
  templates --> core
  batch --> core
  automation --> core
  api --> core
  adb --> core
  storage --> core
  realtime --> core
```

**Crate fitur dan fondasi hanya bergantung pada `core`.** Kemampuan lintas modul
lewat trait di `core::ports`; implementasinya disuntikkan oleh `app`.

| Port | Dipenuhi oleh | Dipakai oleh |
|---|---|---|
| `DeviceDirectory`: daftar dan status perangkat | adb | stream, control, batch, automation, api |
| `AdbPort`: shell, exec, push/pull file, layanan mentah | adb | stream, control, batch |
| `Database`: koneksi dan registrasi migrasi | storage | groups, templates, automation |
| `MirrorServerPort`: menyalakan scrcpy-server | stream | stream, control |
| `RealtimeHandler`: melayani satu peran WebSocket | stream, control | realtime |
| `InputPort`: tap, swipe, key, teks | control | automation, api |
| `JobPort`: kirim dan pantau job | batch | automation, api |

- Trait `core::ports` hanya memakai tipe umum (`DeviceId`, `Point01`, byte), jadi
  `core` tidak mengenal modul fitur.
- `storage` hanya menyediakan koneksi dan pelaksana migrasi. SQL migrasi dan query
  dimiliki modul fiturnya (namespace tabel `groups_*`, `templates_*`, dan seterusnya).
- Port yang tidak tersedia (modul mati) bernilai `None`. Pemakainya mengembalikan
  `AppError::ModuleDisabled`, bukan panic.
- Kecuali `app`, tidak ada crate yang bergantung pada Tauri, sehingga semuanya bisa
  dites headless, termasuk di runner Linux.

### 2.2 Frontend (Nuxt Layer)

```mermaid
flowchart TB
  shell["app (shell)<br/>layout, navigasi, registrasi layer"]

  subgraph fitur["Layer fitur"]
    mirror
    sync
    groups
    batch["batch (F2)"]
    automation["automation (F2)"]
    settings
  end

  devices["devices<br/>fitur dasar, selalu aktif"]
  ui
  core

  shell --> fitur
  shell --> devices
  fitur --> devices
  fitur --> ui
  fitur --> core
  devices --> ui
  devices --> core
  ui --> core
```

Antar layer fitur **tidak ada import runtime**. Tiga cara berhubungan:

1. **Event bus** (`core`). Setiap layer mendaftarkan tipe event-nya lewat declaration
   merging ke `interface AppEvents`, jadi bertipe tanpa `core` mengenal fitur.
2. **Slot kontribusi** (`core`): `contribute('device.tile.badge', …)`. Nama slot
   ditentukan pemilik titik ekstensi. Contoh: `sync` menyumbang toggle ke toolbar
   kontrol; jika `sync` mati, slot kosong dan `mirror` tetap jalan.
3. **`import type`** dari `#layers/<nama>`. Hilang saat kompilasi.

`devices` satu-satunya layer fitur yang boleh di-import runtime, karena tanpa daftar
perangkat tidak ada layer lain yang berguna.

### 2.3 Mematikan modul

Satu sumber: `angonan.modules.json`.

```json
{ "mirror": true, "control": true, "sync": true, "templates": true, "groups": true, "batch": false, "automation": false, "api": false }
```

- Ketergantungan antar modul dicatat di manifest tiap modul (`sync` butuh `control`;
  `templates` opsional). Kombinasi tidak sah ditolak saat build dengan pesan jelas.
- `mirror` mengaktifkan crate `stream`; `sync` mengaktifkan plugin sync di atas `control`.
- Frontend: `app/nuxt.config.ts` menyusun `extends` dari file ini.
- Backend: setiap fitur adalah cargo feature dan satu plugin Tauri. Skrip build
  meneruskan daftar yang sama ke `--features`.
- `app.getModules()` mengembalikan modul aktif; jika frontend dan backend berbeda,
  yang tampil adalah peringatan, bukan error.
- CI membangun semua modul aktif, dan setiap modul opsional mati satu per satu.

---

## 3. Struktur folder

```
Angonan/
├─ angonan.modules.json
├─ package.json  pnpm-workspace.yaml  eslint.config.mjs  vitest.workspace.ts
├─ README.md  README.id.md  LICENSE  THIRD_PARTY_LICENSES.md
├─ .github/workflows/ci.yml
├─ docs/
│  ├─ ARCHITECTURE.md
│  ├─ adr/                     keputusan arsitektur
│  └─ reports/                 laporan akhir fase (fitur + performa terukur)
├─ app/                        rootDir Nuxt (lihat catatan 1)
│  ├─ nuxt.config.ts           ssr:false, extends dari angonan.modules.json
│  └─ src/  app.vue  layouts/  pages/
├─ layers/
│  ├─ core/
│  │  ├─ nuxt.config.ts  package.json  index.ts  README.md
│  │  ├─ src/  bus/  contributions/  tauri/  i18n/  errors/  util/
│  │  ├─ generated/            bindings modul `app` (otomatis)
│  │  └─ tests/
│  ├─ ui/
│  │  ├─ index.ts  README.md
│  │  ├─ assets/tokens.css  assets/fonts/     font dibundel, tanpa CDN
│  │  ├─ components/           Button Badge DeviceTile Dialog Toast Toggle …
│  │  └─ tests/
│  ├─ devices/   index.ts README.md components/ composables/ stores/ pages/ locales/ generated/ tests/
│  ├─ mirror/    + workers/decoder.worker.ts   pages/control/[id].vue
│  ├─ sync/      (pola sama)
│  ├─ groups/    (pola sama)
│  ├─ settings/  (pola sama)
│  ├─ batch/  automation/      Fase 2
├─ src-tauri/
│  ├─ Cargo.toml               workspace
│  ├─ crates/
│  │  ├─ core/       src/{lib,types,error,bus,config}.rs  src/ports/
│  │  ├─ adb/        src/{lib,wire,tracker,server_pool,props}.rs  tests/  README.md
│  │  ├─ storage/  realtime/
│  │  ├─ stream/     src/{lib,protocol,session,policy,hub,ws}.rs
│  │  ├─ control/    src/{lib,protocol,session,fanout,text,geometry}.rs
│  │  ├─ groups/     src/{lib,repo}.rs  migrations/
│  │  ├─ templates/  src/{lib,repo}.rs  migrations/
│  │  ├─ testkit/    adb server tiruan + scrcpy tiruan (dev-dependency saja)
│  │  ├─ batch/  automation/   Fase 2
│  │  └─ api/                  Fase 3
│  ├─ app/
│  │  ├─ tauri.conf.json  capabilities/  build.rs
│  │  └─ src/  main.rs  wiring.rs  plugins/<modul>.rs  bin/gen_bindings.rs
│  └─ e2e/                     integrasi: HP tiruan, emulator, latency
├─ scripts/                    modules, tauri, check-boundaries, fetch-third-party, licenses, new-module
├─ tests/boundaries-fixtures/  pelanggaran yang harus ditolak
├─ third_party/                manifest.json (URL+SHA-256); biner tidak masuk git
└─ e2e/                        aplikasi asli lewat WebView2: ui, smoke, perf
```

**Catatan 1: kenapa `app/` adalah rootDir Nuxt.** Nuxt memindai `<rootDir>/layers/*`
otomatis dan tidak menyediakan opsi mematikannya (terverifikasi di `@nuxt/kit` 4.7.0,
`loadNuxtConfig`). Bila rootDir adalah akar repo, modul tidak bisa dinonaktifkan. Dengan
rootDir `app/`, hanya layer di `extends` yang dimuat.

**Catatan 2: auto-import dimatikan.** Auto-import Nuxt membuat composable, store, dan
komponen semua layer tersedia global tanpa `import`, sehingga pelanggaran batas tidak
terlihat oleh ESLint. Setiap layer memakai `imports: { scan: false }` dan
`components: false`; semua pemakaian di-import eksplisit dari `#layers/<nama>`.
Auto-import bawaan Vue/Nuxt juga dimatikan.

---

## 4. Kontrak frontend–backend

### 4.1 Cara pembuatan tipe

- DTO ditulis sekali di crate pemiliknya (`derive(Serialize, Deserialize, specta::Type)`).
- Setiap modul menjadi satu plugin Tauri dengan `tauri_specta::Builder` sendiri
  (`plugin_name`), dan diekspor ke `layers/<modul>/generated/bindings.ts`. Dengan begitu
  `layers/core` tidak menampung tipe milik fitur.
- CI menjalankan `pnpm gen:bindings` lalu `git diff --exit-code`.
- Pemetaan plugin ke layer pemilik bindings: `app`→core, `devices`→devices,
  `stream` dan `control`→mirror, `sync` dan `templates`→sync, `groups`→groups,
  `settings`→settings.
- **Kenapa tauri-specta, bukan ts-rs:** ts-rs hanya menghasilkan tipe data; signature
  command dan nama event harus ditulis ulang manual, yang melanggar aturan 5.

### 4.2 Tipe bersama (`core`)

```rust
struct DeviceId(String);             // serial ADB
struct Point01 { x: f32, y: f32 }    // 0..1 terhadap layar logis (sudah termasuk rotasi)

#[serde(tag = "code")]
enum AppError {
  DeviceNotFound { id }, DeviceOffline { id }, Unauthorized { id },
  AdbUnavailable { detail }, StreamFailed { id, detail },
  Unsupported { feature, min_api }, ModuleDisabled { module },
  Validation { field, reason }, Storage { detail }, Internal { detail },
}
```

Frontend menerjemahkan `code` ke i18n; `detail` hanya untuk log.

### 4.3 Command Fase 1

Semua mengembalikan `Result<T, AppError>`.

| Plugin | Command | Input → Output |
|---|---|---|
| shell-app | `getModules` | → `ModuleInfo[]` |
| shell-app | `getRealtimeEndpoint` | → `{ url, token }` (WebSocket lokal, §4.5) |
| shell-app | `openControlWindow` / `closeControlWindow` | `DeviceId` → `()` |
| devices | `list` | → `DeviceSnapshot { rev, devices: Device[] }` |
| devices | `refresh` | `DeviceId` → `Device` |
| devices | `adbStatus` / `restartAdb` | → `AdbStatus` |
| stream | `stats` | → `StreamStats[]` |
| control | `keyAction` | `{ id, action: Back \| Home \| Recent \| VolUp \| VolDown \| Power }` |
| control | `rotate` | `DeviceId` |
| control | `screenshot` | `DeviceId` → `ScreenshotResult` (PNG via `screencap -p`) |
| control | `typeText` | `{ id, text }`: ikut ke target bila `id` master |
| sync | `start` | `{ master, targets }` → `SyncState` |
| sync | `updateTargets` / `stop` / `state` | → `SyncState` |
| sync | `typeText` | `{ targets, text }` → `TextResult[]` (per perangkat) |
| templates | `list` / `save` / `remove` | `TextTemplate` |
| groups | `list` / `create` / `rename` / `remove` / `reorder` | `Group` |
| groups | `assign` / `unassign` | `{ groupId, ids }` |
| groups | `setAlias` / `setLabels` | `{ id, … }` |
| settings | `get` / `set` | `Settings` |

```ts
// dihasilkan otomatis; contoh bentuknya
type Device = {
  id: string; model: string | null; manufacturer: string | null
  androidVersion: string | null; apiLevel: number | null
  battery: { level: number; charging: boolean } | null
  state: 'online' | 'unauthorized' | 'offline' | 'unsupported'   // unsupported = API < 23
  transport: 'usb' | 'tcp' | 'emulator'
}
type SyncState = {
  rev: number; active: boolean; master: string | null
  targets: { id: string; status: 'ok' | 'rotationMismatch' | 'noControl' | 'offline' }[]
}
```

### 4.4 Event Fase 1

| Event | Payload | Kapan |
|---|---|---|
| `devices:changed` | `{ rev, upserted, removed }` | perangkat tersambung/lepas/berubah |
| `devices:adbStatus` | `AdbStatus` | adb server mati/hidup |
| `stream:state` | `{ id, state: starting \| live \| warm \| cold \| error, reason? }` | transisi sesi |
| `control:state` | `{ id, state }` | sesi kontrol siap/putus |
| `sync:changed` | `SyncState` | setiap perubahan sinkron |
| `groups:changed` | `{ rev }` | grup, label, atau alias berubah |
| `settings:changed` | `Settings` | |

State asli ada di Rust. Setiap jendela punya Pinia sendiri yang hanya proyeksi:
ambil snapshot, lalu terapkan event; bila `rev` melompat, ambil snapshot ulang.

### 4.5 Kanal realtime (WebSocket lokal)

Video dan input tidak lewat `invoke`:

- Video perlu tiba di **Web Worker**, tempat decode dan `OffscreenCanvas`. IPC Tauri
  hanya ada di thread utama; WebSocket bisa dipakai langsung di Worker.
- Input perlu **urutan terjamin**. Command async Tauri tidak menjaminnya.

Keamanan: bind `127.0.0.1` port acak, token acak per sesi aplikasi di pesan pertama,
cek header `Origin`, CSP dibatasi ke port tersebut.

```
Biner server → klien (big-endian), satu koneksi per worker
  u8  versi = 1
  u8  jenis : 0 session | 1 config | 2 keyframe | 3 delta
  u16 handle perangkat
  u64 pts (µs)
  …   session: u32 lebar, u32 tinggi │ lainnya: H.264 Annex B
```

Pesan JSON klien (`VideoClientMsg` dan `InputClientMsg`, tipenya juga diekspor specta):

```ts
// pesan pertama: { token, role: 'video' | 'input' }
| { t: 'sub'; id: string; handle: number; profile: 'thumb' | 'full' }
| { t: 'unsub' | 'refresh'; handle: number }
| { t: 'open'; id: string }
| { t: 'touch'; id: string; phase: 'down' | 'move' | 'up' | 'cancel'; pointer: number; p: Point01 }
| { t: 'scroll'; id: string; p: Point01; dx: number; dy: number }
| { t: 'key'; id: string; phase: 'down' | 'up'; keycode: number; meta: number }
| { t: 'text'; id: string; text: string }
```

Antrian video per klien dibatasi. Bila penuh, frame dibuang sampai keyframe berikutnya
(dan backend meminta keyframe dengan `RESET_VIDEO`), sehingga latency tidak menumpuk.

---

## 5. Alur data penting

### 5.1 Dua sesi scrcpy per perangkat

| Sesi | Opsi server | Umur |
|---|---|---|
| Kontrol | `video=false audio=false control=true` | selama perangkat online dan dibutuhkan |
| Video | `video=true audio=false control=true` | mengikuti visibilitas dan profil |

scrcpy 5.0.1 **tidak punya pesan pause dan tidak bisa mengubah bitrate/resolusi/fps saat
berjalan** (terverifikasi dari `ControlMessage.java`); mengubahnya berarti restart sesi.
Dengan sesi kontrol terpisah, restart video tidak memutus input atau mode sinkron, dan
target yang tidak tampak di layar tetap bisa dikendalikan tanpa memakai encoder-nya.

Di sesi tanpa video, server memakai **koordinat mentah layar** (terverifikasi dari
`Controller.java`), jadi `control` menghitung piksel dari `Point01` × geometri layar.
Geometri diambil dari session packet bila video hidup, atau dari `dumpsys` (saat mulai
sinkron, lalu berkala) bila video mati. Control channel di sesi video hanya untuk
`RESET_VIDEO`.

### 5.2 Siklus hidup video

```mermaid
stateDiagram-v2
  [*] --> cold
  cold --> starting: tampak
  starting --> live: frame pertama
  live --> warm: tak tampak
  warm --> live: tampak lagi (RESET_VIDEO)
  warm --> cold: tak tampak lebih dari 5 dtk, server dihentikan
  live --> starting: ganti profil
  starting --> error: gagal
  live --> error: soket putus
  error --> starting: coba lagi (backoff)
```

- `warm`: server tetap jalan, Rust membuang frame. Menghindari restart saat scroll.
- `cold`: proses server dihentikan; tanpa beban encoder dan USB.
- `thumb`: 360p, 15 fps, 400 kbps. `full`: 1080p, 60 fps, 8 Mbps. Bisa diatur.
- Start sesi dibatasi (default 8 bersamaan) agar USB tidak tersedak saat aplikasi dibuka.
- Saat `full` terbuka, ubin grid menampilkan frame dari sesi yang sama, sehingga encoder
  HP tidak bekerja dua kali.

### 5.3 Mode sinkron

```mermaid
sequenceDiagram
  participant W as Jendela master
  participant I as WS input
  participant C as control (fan-out)
  participant T as Target 1..N
  W->>I: touch Point01
  I->>C: event (id = master)
  C->>C: id = master dan sync aktif?
  par master
    C->>T: piksel sesuai layar master
  and setiap target
    C->>T: piksel sesuai layar target
  end
```

Fan-out di Rust, bukan di frontend, agar satu pesan cukup untuk N perangkat dan `mirror`
tidak perlu mengenal `sync`. Tiap target punya antrian sendiri; target lambat tidak
menahan yang lain. `move` boleh digabung, `down` dan `up` tidak pernah dibuang. Bila
target terlepas atau sinkron dihentikan di tengah gestur, backend mengirim `cancel`.

### 5.4 Ketik serentak (backend saja; tombolnya sudah dihapus dari UI)

- Android ≥ 7: `SET_CLIPBOARD` + `paste=true`, tunggu ack. Mendukung emoji/Unicode.
- **Android 6: scrcpy tidak menekan tombol paste** (di source: hanya API ≥ 24). ASCII
  dikirim dengan `INJECT_TEXT` (dipecah per 300 byte). Teks non-ASCII: clipboard diisi,
  lalu hasil perangkat itu "perlu tempel manual". Tidak dianggap berhasil.
- `ack` berarti clipboard sudah diisi, bukan bukti teks masuk ke kolom input; UI
  menampilkannya sebagai "terkirim".

### 5.5 ADB

- `adb` bicara langsung ke adb server lewat TCP (`host:track-devices-l`, `shell,v2`,
  `sync:`, `forward`). Proses `adb.exe` hanya untuk menyalakan server. Dengan 200
  perangkat ini menghindari ratusan proses, dan tidak memicu "server version doesn't
  match, killing" bila Android Studio juga terbuka.
- Bila port 5037 sudah aktif, server itu dipakai. Bila tidak, server dari bundel dinyalakan.
- `ServerPool` sejak Fase 1 berisi satu server, tetapi API-nya memakai
  `(server, serial)`, sehingga multi-server Fase 3 tidak mengubah API modul lain.

### 5.6 Decode

Sekumpulan Web Worker (default 2–4) memegang banyak `VideoDecoder`. Canvas dipindah
lewat `OffscreenCanvas`, konfigurasi `optimizeForLatency: true`, Annex B tanpa
`description`. Grid memakai virtualisasi `@tanstack/vue-virtual`; ubin yang
tidak dirender berhenti berlangganan. Codec di luar H.264 tidak dipakai.

---

## 6. Penegakan batas modul

| Aturan | Alat | Gagal di |
|---|---|---|
| Layer hanya import `#layers/x` (index), bukan file internal | `boundaries/*` + `no-restricted-imports` | lint |
| Fitur tidak import runtime fitur lain (kecuali `devices`) | `boundaries` dengan jenis import | lint |
| `core` tidak import fitur; `ui` tidak import `devices`/fitur | `boundaries` | lint |
| Tidak ada siklus | `dependency-cruiser` | CI |
| Tidak ada `invoke`/`listen` mentah di luar `core` dan `generated/` | `no-restricted-imports` | lint |
| Crate fitur/fondasi hanya bergantung pada `core` (dev: `testkit`, fondasi) | `scripts/check-boundaries.mjs` (cargo metadata) | CI |
| Hanya `app` bergantung pada `tauri` | `scripts/check-boundaries.mjs` | CI |
| Command di bindings = izin di `build.rs` | `scripts/check-boundaries.mjs` | CI |
| Internal crate tidak bocor | modul privat, ekspor hanya di `lib.rs` | kompilasi |
| Setiap modul punya README, index/lib, dan test | `scripts/check-boundaries.mjs` | CI |

Aturan ini juga dites: `tests/boundaries-fixtures/` berisi pelanggaran yang disengaja,
dan CI memastikan masing-masing **ditolak**.

---

## 7. Test dan CI

| Tingkat | Isi |
|---|---|
| Unit layer (Vitest) | store, composable, komponen; klien Tauri di-mock |
| Unit crate (`cargo test`) | parser wire ADB, protokol scrcpy (byte fixture), fan-out, kebijakan stream, migrasi |
| Integrasi tiruan (`testkit`) | adb server dan scrcpy tiruan memutar H.264 rekaman untuk 1–200 perangkat; mengukur sisi PC |
| Integrasi emulator (`e2e/`) | deteksi, stream, tap, ketik Unicode, sinkron 2 perangkat, cabut-pasang |
| Performa | skrip pengukuran menghasilkan `docs/reports/fase-N.md` |

CI (GitHub Actions): `lint` → `boundaries` → `bindings-diff` → `test-ts` + `test-rust`
→ `modules-matrix` → `build-windows`. Job `e2e-emulator` di runner Linux (KVM), API
34; crate backend bebas Tauri sehingga bisa jalan di sana.

Yang **tidak** bisa dibuktikan emulator: bandwidth USB, kualitas hub, encoder bawaan HP,
dan perangkat lepas karena kurang daya. Angka testkit akan ditandai "simulasi".

---

## 8. Urutan kerja Fase 1

| # | Tahap | Selesai bila |
|---|---|---|
| 0 | Kerangka repo, pnpm/cargo workspace, CI, fixture pelanggaran batas | CI hijau, pelanggaran ditolak |
| 1 | **Spike** WebCodecs di WebView2 (§9 R1) | angka jumlah decoder, CPU, latency |
| 2 | Rust `core`, `storage`, `testkit`; layer `core`, `ui` | bindings otomatis, komponen dasar |
| 3 | `adb` + layer `devices` | daftar perangkat hidup, cabut-pasang benar |
| 4 | `stream` + layer `mirror` (grid) | grid live, jeda/lanjut saat scroll |
| 5 | `control` + jendela kontrol penuh | semua input, screenshot, rotasi |
| 6 | Sinkron + ketik serentak + `templates` | 1 master → N target di emulator |
| 7 | `groups` + `settings` | seret ke grup, alias, label |
| 8 | E2E, ukur performa, README, atribusi lisensi, installer | laporan `docs/reports/fase-1.md` |

Spike ada di depan karena hasilnya menentukan desain grid.

---

## 9. Risiko

| # | Risiko | Penanganan |
|---|---|---|
| R1 | Batas `VideoDecoder` hardware bersamaan di WebView2/Windows tidak terdokumentasi | **Selesai**: 60 stream berjalan; thumbnail software, jendela penuh hardware ([spike](reports/spike-r1.md)) |
| R2 | Restart sesi untuk ganti profil menimbulkan jeda | Tahan frame terakhir di canvas sampai keyframe sesi baru tiba; ukur jedanya |
| R3 | Beberapa HP gagal menjalankan dua encoder atau menolak 360p | Satu sesi video per perangkat (§5.2); coba ukuran lain, lalu status `error` yang jelas |
| R4 | tauri-specta masih RC | Versi dikunci; pemakaiannya terisolasi di `app/plugins` dan `gen_bindings` |
| R5 | Sebagian HP (mis. Xiaomi) memblokir injeksi input tanpa "USB debugging (Security settings)" | Deteksi error, tampilkan panduan per merek |
| R6 | Lisensi membundel `adb.exe`: kode adb Apache-2.0, tetapi ketentuan SDK Google membatasi redistribusi paket SDK | Hanya `adb.exe` + 2 DLL + NOTICE; **perlu tinjauan hukum sebelum rilis komersial**. Alternatif: unduh dari Google saat pertama dijalankan |
| R7 | Path dengan spasi/titik (nama pengguna mesin ini termasuk) | Proses selalu dijalankan dengan argumen array, dan ada test khusus |
| R8 | Mac belum tersedia untuk validasi | Crate netral platform; WKWebView divalidasi di fase macOS |

Fitur di luar cakupan sesuai batasan: pemalsuan identitas perangkat atau lokasi, dan
penghindaran deteksi bot/anti-spam. API script Fase 2 tidak menyediakan fungsi untuk itu.

---

## 10. Keputusan (K1–K6 disetujui, K7 belum dijawab)

| # | Pertanyaan | Usulan |
|---|---|---|
| K1 | Tambah crate `groups` dan `templates` (di luar daftar spesifikasi)? | Ya. Tanpanya, logika ini terpaksa masuk `storage` atau `app`, melanggar aturan 1 |
| K2 | `devices` (FE) serta `adb`, `storage` (BE) selalu aktif, sebagai pengecualian aturan 4? | Ya |
| K3 | Jendela kontrol penuh = jendela native terpisah per HP? | Ya, satu saja: membuka HP lain menutup jendela sebelumnya; tiap jendela WebView2 memakan RAM |
| K4 | `adb.exe` dibundel atau diunduh saat pertama jalan? | Dibundel sesuai spesifikasi, dengan catatan R6 |
| K5 | TypeScript 6.0.3 dan tauri-specta RC? | Ya |
| K6 | CI di GitHub Actions, paket manager pnpm? | Ya |
| K7 | HP fisik apa yang tersedia untuk uji (jumlah, merek, versi Android)? | Minimal 5 HP dan 1 hub ber-daya agar laporan performa bermakna |
