# Layer core

Tanggung jawab: event bus bertipe, slot kontribusi, klien Tauri dan realtime, i18n,
error, proyeksi state berevisi, serta pengaturan.

API publik: `index.ts`. Layer lain menambah event/slot lewat declaration merging ke
`AppEvents` dan `AppSlots`.

Dependensi: tidak ada layer lain. Dilarang mengenal layer fitur.
`generated/` dibuat oleh `pnpm gen:bindings`.
