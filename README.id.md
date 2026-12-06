<img src="docs/brand/angonan-logo.png" alt="Angonan" width="320">

# Angonan

[English](README.md) | **Bahasa Indonesia**

Mirroring dan kontrol massal banyak HP Android dari satu PC Windows. Tanpa root.

- Grid thumbnail live; stream yang tidak terlihat dimatikan.
- Jendela kontrol penuh: sentuh, geser, ketik, tombol HP, screenshot, rotasi.
- Mode sinkron: satu HP master, banyak target.
- Nama operator kartu SIM terdeteksi otomatis (termasuk dual SIM).
- Grup, label, dan alias.
- Tugas massal: APK, aplikasi, file, dan perintah shell.
- Wallpaper penanda: nomor urut atau nama per HP dengan logo Angonan, dipasang tanpa root.
- Otomasi: rekam/putar makro, skrip JavaScript, penjadwal.
- Sambungan nirkabel: `adb tcpip`, pairing Android 11+, dan pencarian di LAN.

Arsitektur: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). Status dan performa:
[Fase 1](docs/reports/fase-1.md), [Fase 2](docs/reports/fase-2.md).

## Unduh

Ambil installer Windows dari [Releases](https://github.com/RanggaCasper/Angonan/releases/latest).
Angonan memeriksa versi baru saat dibuka dan sekali sehari, lalu menampilkan pemberitahuan dengan
tautan ke halaman unduhan; pemeriksaan manual ada di **Pengaturan → Pembaruan**. Pemeriksaan ini
hanya membaca daftar rilis publik di GitHub.

## Membangun

Butuh: Windows 10/11, [Node.js](https://nodejs.org) 24.15+, pnpm 12 (`npm i -g pnpm`),
[Rust](https://rustup.rs) stable, Visual Studio 2022 Build Tools dengan "Desktop
development with C++".

```powershell
pnpm install
pnpm bootstrap  # unduh scrcpy-server + adb (SHA-256 diperiksa), buat bindings
pnpm dev        # jalankan dengan hot reload
pnpm build      # installer di src-tauri/target/release/bundle/nsis
```

| Perintah | Guna |
|---|---|
| `pnpm lint` / `pnpm typecheck` | ESLint dan TypeScript |
| `pnpm check:boundaries` | batas modul, siklus, izin command, fixture pelanggaran |
| `pnpm test` / `pnpm test:rust` | test unit frontend / backend |
| `pnpm test:ui` | aplikasi asli + HP tiruan (perlu `pnpm build` dan `cargo build --release -p angonan-testkit --bin fake-adb`) |
| `pnpm test:emulator` | Android emulator yang sedang jalan |
| `pnpm gen:bindings` | buat ulang tipe TypeScript dari Rust |

`pnpm test:emulator` hanya menyentuh emulator. HP fisik ikut hanya bila serialnya disebut:
`$env:ANGONAN_E2E_SERIALS="SERIAL1,SERIAL2"`. Test ini membuka aplikasi, memutar layar,
dan menimpa clipboard.

Variabel lingkungan: `ANGONAN_ADB_PORT`, `ANGONAN_DATA_DIR` (menjalankan salinan terpisah),
`ANGONAN_LOG` (mis. `debug`). Log rilis ada di `%APPDATA%\id.angonan.desktop\logs`.

## Menerbitkan rilis

1. Naikkan `version` di `src-tauri/app/tauri.conf.json` (mis. `0.2.0`), lalu commit.
2. Push tag yang sama: `git tag v0.2.0 && git push origin v0.2.0`.

Workflow [Release](.github/workflows/release.yml) membangun installer dan menerbitkannya sebagai
rilis GitHub. Tag berakhiran seperti `v0.3.0-beta.1` menjadi pre-release dan dilewati oleh
pemeriksa pembaruan.

## Menyalakan dan mematikan modul

Ubah [angonan.modules.json](angonan.modules.json), lalu bangun ulang. `sync` dan
`automation` butuh `control`, dan `control` butuh `mirror`; kombinasi lain ditolak dengan pesan jelas.

## Menambah modul

```powershell
pnpm new:module laporan            # layer + crate
pnpm new:module laporan --layer    # salah satu saja
```

Perintah itu membuat kerangka yang sudah lolos lint dan test. Setelah itu:

1. Daftarkan di `angonan.modules.json` dan `scripts/modules.mjs`.
2. Tambahkan crate ke `[workspace.dependencies]` dan jadikan cargo feature di `src-tauri/app/Cargo.toml`.
3. Buat `src-tauri/app/src/plugins/<nama>.rs` (command tipis), daftarkan di `plugins/mod.rs`
   dan `wiring.rs`. Izinkan command di `build.rs` dan `capabilities/default.json`.
4. `pnpm gen:bindings`, lalu `pnpm lint`, `pnpm check:boundaries`, `pnpm test`.

Aturan:

- Crate fitur hanya bergantung pada `core`. Butuh kemampuan modul lain? Pakai trait di `core::ports`.
- Layer fitur boleh mengimpor `core`, `ui`, dan `devices` lewat `#layers/<nama>`. Fitur lain:
  event bus, slot (`contribute`), atau `import type`.
- Event dan slot baru dideklarasikan pemiliknya lewat `declare module '#layers/core'`.

## Mengaktifkan USB debugging di HP

1. **Pengaturan → Tentang ponsel**, ketuk **Nomor build** tujuh kali.
2. **Pengaturan → Opsi pengembang**, nyalakan **USB debugging**.
3. Sambungkan dengan kabel **data** (bukan kabel khusus isi daya).
4. Di HP muncul "Izinkan USB debugging?": centang **Selalu izinkan**, lalu **Izinkan**.

Sebagian merek membutuhkan izin tambahan agar HP bisa disentuh dari PC:

| Merek | Tambahan di Opsi pengembang |
|---|---|
| Xiaomi / Redmi / POCO | **USB debugging (Setelan keamanan)**; kadang perlu akun Mi dan kartu SIM |
| OPPO / realme / OnePlus | **Nonaktifkan pemantauan izin** |
| vivo / iQOO | **USB debugging (Setelan keamanan)** bila ada |

## Masalah umum

**"Belum diizinkan" (unauthorized).** Buka kunci HP dan setujui dialognya. Tidak muncul?
Opsi pengembang → **Cabut otorisasi USB debugging**, lalu cabut-pasang kabel.

**HP tidak muncul sama sekali.**
- Coba kabel lain; banyak kabel hanya untuk isi daya.
- Ubah mode USB di HP ke "Transfer file".
- Driver: buka *Device Manager*. Bila HP bertanda seru atau "ADB Interface" tidak ada, pasang
  [Google USB Driver](https://developer.android.com/studio/run/win-usb) atau driver dari
  pabrik HP, lewat *Update driver → Browse → Let me pick*.

**Sering "Offline" atau lepas sendiri.** Hampir selalu daya atau kabel.
- Pakai hub USB **ber-adaptor**. Rencanakan minimal 0,5 A per HP (lebih baik 1 A), mis. hub 10
  port butuh adaptor sekitar 5 V/10 A.
- Hindari hub bertingkat lebih dari dua tingkat dan kabel di atas 1 m.
- Sebar hub ke beberapa controller USB; banyak PC hanya punya 1–2.
- Matikan *USB selective suspend* di Power Options.

**Layar tampil tetapi sentuhan tidak bekerja.** Lihat tabel izin tambahan di atas.

**"ADB terputus".** Program lain mungkin memakai adb versi lain. Tutup program itu, lalu
Pengaturan → **Mulai ulang server ADB** (program lain yang memakai ADB ikut terputus).

**Layar berputar kembali sendiri setelah tombol rotasi.** Matikan rotasi otomatis di HP.

**Emoji tidak terketik di Android 6.** Android 6 tidak mendukung tempel otomatis; teks sudah
ada di clipboard HP, tekan lama di kolom isian lalu **Tempel**.

## Batasan

Angonan hanya memakai API Android/ADB resmi. Tidak ada, dan tidak akan ada, fitur pemalsuan
identitas perangkat, penyamaran lokasi, atau penghindaran deteksi bot/anti-spam.

## Lisensi

Angonan adalah perangkat lunak bebas di bawah [GNU General Public License v3.0](LICENSE) atau
versi yang lebih baru. Anda boleh memakai, mengubah, dan menyebarkannya; versi yang disebarkan,
termasuk hasil ubahan, harus tetap berlisensi GPL dan menyertakan kode sumbernya.

## Melaporkan masalah

Pakai [template issue](https://github.com/RanggaCasper/Angonan/issues/new/choose) untuk bug dan
usulan fitur, dalam bahasa Indonesia atau Inggris.

## Lisensi pihak ketiga

Angonan menyertakan [scrcpy](https://github.com/Genymobile/scrcpy)-server (Apache 2.0) dan adb
dari Android SDK Platform-Tools. Daftar lengkap: [THIRD_PARTY_LICENSES.md](THIRD_PARTY_LICENSES.md).
