# Layer mirror

Tanggung jawab: decode H.264 (WebCodecs di Web Worker), thumbnail ubin, dan jendela
kontrol penuh beserta input.

API publik: `index.ts` (`VideoCanvas`, store, slot `mirror.*`).

Dependensi: core, ui, devices. Backend: crate `stream` dan `control`.
