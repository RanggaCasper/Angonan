# Laporan Fase 1

25 November 2026. Mesin: Ryzen 5 5600H (6 core/12 thread), 13,9 GB RAM, Radeon iGPU +
RTX 3050 Laptop, Windows 11. Installer: `Angonan_0.1.0_x64-setup.exe`, 9,9 MB.

## Fitur

| # | Fitur | Status | Bukti |
|---|---|---|---|
| 1 | Deteksi otomatis, model, Android, baterai, status | Jalan | emulator API 23 dan 34; HP tiruan; cabut-pasang |
| 2 | Grid thumbnail 360p, virtual, stream tak terlihat berhenti | Jalan | aplikasi rilis; proses server di Android diperiksa benar-benar mati |
| 3 | Jendela kontrol: sentuh, scroll, ketik, tombol, screenshot, rotasi | Jalan | aplikasi rilis ke Android 14 |
| 4 | Mode sinkron, koordinat 0..1, indikator jelas | Jalan | 2 emulator (API 23 dan 34); HP tiruan dengan resolusi/rotasi berbeda |
| 5 | Ketik serentak + emoji + template | Jalan, kecuali Android 6 | teks `é🙂` terbaca di kolom Android 14 |
| 6 | Grup, label, alias, seret ubin, pilih per grup | Jalan | aplikasi rilis |
| – | Modul opsional bisa dimatikan | Jalan | 6 kombinasi dibangun dan dijalankan |

### Belum, atau terbatas

- **HP fisik baru diuji sebagian** (Xiaomi 24069PC21G, Android 16, USB): daftar perangkat,
  video thumbnail dan penuh, ketuk tepat sasaran, geser, tombol Home, dan server berhenti saat
  stream ditutup. Belum: ketik serentak, rotasi (Setelan di HP ini terkunci potret), banyak HP
  sekaligus, bandwidth USB, dan hub.
- **Bug yang ditemukan di HP fisik dan sudah diperbaiki:** sentuhan bergeser ke kiri-atas,
  karena layar virtual scrcpy terdaftar sebelum layar asli di sebagian HP. Emulator tidak
  menunjukkannya; kini HP tiruan dan test emulator meniru kondisi itu.
- **Android 6:** teks non-ASCII hanya sampai clipboard dan perlu ditempel manual (batas scrcpy).
- **Rotasi** bisa berbalik sendiri bila rotasi otomatis di HP aktif (perilaku scrcpy/Android).
- **"Terkirim"** pada ketik serentak berarti clipboard HP sudah terisi dan tombol tempel sudah
  ditekan; Android tidak melaporkan apakah kolom isian menerimanya.
- Screenshot hanya ke file, belum ke clipboard. Tanpa audio.
- Installer belum ditandatangani; SmartScreen Windows akan memberi peringatan.
- Redistribusi `adb.exe` perlu tinjauan hukum sebelum rilis komersial (R6).
- macOS dan Fase 2–3 belum dikerjakan.

## Test

| Tingkat | Jumlah |
|---|--:|
| Vitest (7 layer + konfigurasi modul) | 59 |
| `cargo test` (unit + integrasi HP tiruan) | 76 |
| Android emulator API 23 + 34 | 7 |
| Aplikasi rilis di WebView2 (`e2e/ui.mjs`) | 16 |
| Kombinasi modul mati | 6 |
| Pelanggaran batas modul yang harus ditolak | 13 |

## Performa

### Sisi PC, aplikasi rilis, HP tiruan (SIMULASI)

HP tiruan mengirim H.264 asli 160×360, 15 fps, ±350 kbps lewat TCP lokal. Tidak ada USB,
hub, atau encoder HP. CPU dalam jumlah core; RAM privat seluruh proses termasuk WebView2.

| Perangkat | Jendela | Stream hidup | fps min/median | Frame dibuang | CPU | RAM MB |
|--:|---|--:|---|--:|--:|--:|
| 20 | 1360×860 | 12 | 14,8 / 15,1 | 0 | 0,26 | 712 |
| 60 | 1920×1080 | 31 | 14,8 / 14,9 | 0 | 0,67 | 823 |
| 60 | 2900×1800 | 58 | 14,8 / 14,9 | 0 | 1,01 | 879 |
| 200 | 2900×1800 | 88 | 14,8 / 14,9 | 0 | 1,22 | 983 |
| 200 | 4200×2900 | 198 | 14,8 / 15,1 | 4 | 4,36 | 1320 |

Jendela 2900×1800 dan 4200×2900 adalah viewport tiruan untuk menampilkan lebih banyak ubin
daripada yang muat di layar. Proses Rust sendiri memakai paling banyak 0,35 core.

### Latency backend (SIMULASI)

| Perangkat / terlihat | Video p50 / p95 | Fan-out ke semua HP p50 / p95 |
|---|---|---|
| 20 / 20 | 0,31 / 0,55 ms | 0,48 / 0,73 ms |
| 60 / 60 | 0,41 / 0,70 ms | 0,93 / 1,27 ms |
| 200 / 60 | 0,40 / 0,67 ms | 2,45 / 3,41 ms |
| 200 / 200 | 0,57 / 0,90 ms | 2,84 / 3,50 ms |

Video: dari HP tiruan mengirim sampai tiba di klien WebSocket. Fan-out: dari satu tombol di
master sampai target terakhir menerimanya. Decode dan gambar menambah ±1–2 ms
([spike R1](spike-r1.md)). Latency sentuh-sampai-layar berubah di HP nyata **belum diukur**.

### Android asli (emulator, tanpa GPU)

| | API 34 | API 23 |
|---|--:|--:|
| Frame kunci pertama, thumbnail | 0,5–0,7 dtk (3,5 dtk saat pertama) | 0,3–0,4 dtk |
| Frame kunci pertama, penuh | 0,5–0,6 dtk (1,8 dtk saat pertama) | 0,3–0,4 dtk |

fps emulator (±5) dibatasi render perangkat lunaknya dan tidak mewakili HP.

### Batas yang bisa disimpulkan

- PC ini sanggup menampilkan **±60 ubin bersamaan** dengan ±1 core CPU dan di bawah 1 GB RAM.
- 200 perangkat terdaftar tidak menjadi masalah bagi backend; yang menentukan adalah jumlah
  ubin **terlihat**. 198 ubin sekaligus masih 15 fps tetapi memakai 4,4 core.
- Klip uji lebih ringan daripada layar HP yang ramai. Batas nyata kemungkinan ditentukan USB:
  satu controller USB 2.0 praktis ±30 MB/dtk, sementara 60 thumbnail hanya butuh ±3 MB/dtk,
  dan satu jendela penuh ±1 MB/dtk. Angka USB ini perkiraan, bukan hasil ukur.

Mengulang: `node e2e/perf.mjs` dan
`cargo test --release -p angonan-e2e --test perf -- --ignored --nocapture` (di `src-tauri`).
