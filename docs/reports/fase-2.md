# Laporan Fase 2

25 November 2026. Branch `feat/phase-2`.

## Fitur

| # | Fitur | Status | Bukti |
|---|---|---|---|
| 7 | Batch: pasang/hapus APK, buka, hentikan paksa, kirim/ambil file, shell | Jalan | Android 14 dan 6 (emulator), HP tiruan, aplikasi Windows |
| 7 | Batas konkurensi, progres, hasil per HP, pembatalan | Jalan | test integrasi |
| 8 | Rekam dan putar makro, ulang N kali, kecepatan 0,5–2× | Jalan | direkam di satu HP, diputar di HP lain |
| 9 | Skrip JS: tap, swipe, text, key, launch, wait, screenshot, shell, log | Jalan | Android 14 dan 6, aplikasi Windows |
| 9 | Editor dengan contoh dan daftar fungsi | Jalan | aplikasi Windows |
| 10 | Penjadwal sekali atau cron, ke grup atau HP tertentu | Jalan | test unit + aplikasi Windows; **belum ditunggu sampai jam aslinya** |
| 11 | `adb tcpip`, `adb pair`, pencarian mDNS | Sebagian | protokol diuji dengan server ADB tiruan; **belum diuji dengan HP Wi-Fi asli** |

### Keputusan yang perlu diketahui

- **Skrip terisolasi** di QuickJS: tanpa file, jaringan, modul, atau `setTimeout`; memori 64 MB;
  dihentikan bila menghitung 10 detik tanpa memanggil HP. `shell()` berjalan di HP, bukan di PC.
- **Jadwal hanya jalan saat Angonan terbuka.** Yang terlewat dicatat "Terlewat", tidak dikejar.
  Bila giliran sebelumnya belum selesai, giliran baru dilewati.
- **Hapus aplikasi dan shell** meminta klik konfirmasi kedua.
- Makro menyimpan koordinat 0..1, jadi bisa diputar di resolusi lain; HP yang rotasinya berbeda
  tetap akan meleset.
- Rekaman mencatat input pada HP yang direkam saja. Teks tempel ikut terekam sebagai teks.

### Belum, atau terbatas

- Ambil file hanya satu file, bukan folder. `.aab` belum didukung (perlu bundletool); APK terpisah
  (`.apks`, `.xapk`, `.apkm`, `.zip`) sudah, termasuk OBB.
- Alamat nirkabel tidak diingat setelah HP dimulai ulang; sambungkan lagi dari dialog Nirkabel.
- Riwayat batch dan otomasi hilang saat aplikasi ditutup (50 terakhir disimpan di memori).
- Tidak ada jeda acak atau fitur untuk menyamarkan otomasi (sesuai batasan).

## Test

| Tingkat | Jumlah |
|---|--:|
| Vitest (9 layer + konfigurasi modul) | 76 |
| `cargo test` (unit + integrasi HP tiruan) | 110 |
| Android emulator | 9 |
| Aplikasi di WebView2 (`e2e/ui.mjs`) | 21 |
| Pelanggaran batas modul yang harus ditolak | 13 |

## Performa

Batch dan makro memakai jalur yang sudah diukur di Fase 1 (fan-out ke 200 HP tiruan p95
3,5 ms). Putar makro memakai tenggat waktu, bukan jeda berantai: 50 langkah @20 ms selesai di
bawah 1,45 detik, jadi banyak HP tidak saling menjauh. Kecepatan pasang APK massal dan
pengiriman file di USB nyata **belum diukur**.
