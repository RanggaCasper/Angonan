# angonan-batch

Tanggung jawab: satu tugas ke banyak perangkat (APK, aplikasi, file, shell) dengan batas
konkurensi, progres, dan hasil per perangkat.

Wallpaper: `android/Wallpaper.java` dijalankan lewat `app_process` sebagai user shell, yang punya
izin SET_WALLPAPER sejak Android 6, jadi tidak ada aplikasi yang dipasang. `android/wallpaper.jar`
ikut di-commit; setelah mengubah Java-nya, jalankan `node scripts/build-wallpaper-helper.mjs`
(butuh JDK 11+ dan Android SDK).

API publik: BatchService, JobSpec, Job, JobUpdate, WallpaperImage, WallpaperScreens, ScreenSize.

Dependensi: core.
