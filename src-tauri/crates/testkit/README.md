# angonan-testkit

Tanggung jawab: adb server dan HP tiruan untuk test serta pengukuran beban (biner fake-adb).

`fixtures/testsplit.xapk`: aplikasi uji dengan split ABI, kepadatan layar, bahasa, satu fitur,
dan OBB; tanpa kode, jadi tidak bisa dibuka.

API publik: FakeAdb, FakeDevice, Clip.

Dependensi: tidak ada; hanya boleh menjadi dev-dependency.
