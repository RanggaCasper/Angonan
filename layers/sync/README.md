# Layer sync

Tanggung jawab: mode master–target, ketik serentak, template teks. Fan-out input
terjadi di backend (crate `control`), bukan di sini.

API publik: `index.ts` (store, tipe). Dependensi runtime: core, ui, devices.
Slot `mirror.*` dipakai lewat tipe saja. Backend: plugin `sync` dan `templates`.
