# Spike R1: jumlah VideoDecoder bersamaan

Tanggal 25 November 2026. Mesin: Ryzen 5 5600H, 13,9 GB RAM, Radeon iGPU + RTX 3050 Laptop, Windows 11.
Edge (mesin Chromium yang sama dengan WebView2), 3 Web Worker, H.264 168×360 15 fps, `OffscreenCanvas`.

| Mode | Stream | fps/ubin | Dibuang | p50 ms | p95 ms | CPU (core) | RAM MB |
|---|--:|--:|--:|--:|--:|--:|--:|
| hardware | 10 | 15,4 | 0 | 0,7 | 1,2 | 0,35 | 558 |
| hardware | 20 | 15,2 | 0 | 0,8 | 1,7 | 0,76 | 575 |
| hardware | 40 | 15,1 | 0 | 1,3 | 2,9 | 1,09 | 683 |
| hardware | 60 | 16,2 | 7 | 2,4 | **395** | 1,65 | 835 |
| software | 10 | 15,1 | 0 | 0,3 | 0,7 | 0,28 | 649 |
| software | 20 | 15,2 | 0 | 0,4 | 1,1 | 0,83 | 672 |
| software | 40 | 15,1 | 0 | 0,4 | 1,3 | 0,68 | 749 |
| software | 60 | 15,0 | 0 | 0,6 | 1,6 | 1,14 | 795 |

p50/p95 = waktu dari `decode()` sampai frame digambar. CPU/RAM = seluruh proses Edge.

**Keputusan:** thumbnail `prefer-software`, jendela penuh `no-preference`.

**Batas pengukuran:** klip sintetis berbitrate rendah (konten nyata lebih berat), satu kali
jalan per konfigurasi, hanya sisi decode (tanpa ADB/USB), dan di Edge, bukan WebView2 di
dalam Angonan. Cara mengulang: `cd spikes/webcodecs && npm i && node run.mjs`.
