# Layer devices

Tanggung jawab: daftar perangkat, status, metadata, seleksi, dan grid virtual.
Isi ubin (video), lencana, toolbar, dan panel samping datang dari slot layer lain.
Ubin di luar layar tidak dirender, sehingga stream-nya berhenti.

API publik: `index.ts` (store, slot `devices.*`, event `devices:open`, drag & drop,
`registerDeviceNames`, `registerDeviceFilter`).

Dependensi: core, ui. Layer ini selalu aktif dan boleh di-import fitur lain.
