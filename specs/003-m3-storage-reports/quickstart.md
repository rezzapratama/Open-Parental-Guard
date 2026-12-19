> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Quickstart: M3 penyimpanan terenkripsi dan laporan

## Prasyarat

- Rust stabil dan `opg-core` sudah dibangun: `(cd opg-core && cargo build)`.
- Android: `JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"`, NDK `android-ndk-r27c`, AVD `opg_root_api36`.
- Binding Kotlin dan `.so` tiga ABI sudah diperbarui (`T038`, `T039`).

## Inti bersama (Rust)

```bash
cd opg-core
cargo test
cargo clippy --all-targets -- -D warnings
cargo test --release a_hundred_thousand_events_stay_fast -- --ignored
```

Harapan: semua uji lulus. Uji performa 100.000 peristiwa mencatat rata-rata tambah di bawah 5 ms dan laporan 30 hari di bawah 2 detik.

## Dashboard

```bash
cd desktop-dashboard/src-tauri
cargo test
```

Lalu jalankan dashboard seperti pada quickstart M2. Setelah dibuka pertama kali, periksa direktori data aplikasi:

- `state.db` ada; berkas `rules.json`, `blocked-domains.json`, dan kawan-kawan tidak lagi dibuat.
- `storage.key` ada dengan izin `600` (Unix).
- Bila berkas JSON lama ada, isinya berpindah ke `state.db` dan berkas aslinya berganti nama menjadi `*.migrated`.
- Ubah satu aturan dari UI, tutup, buka lagi: nilainya tetap.
- Ekspor lewat perintah Tauri `export_state`, ubah aturan, impor lewat `import_state`: aturan kembali dan daftar konflik dilaporkan bila isinya berbeda.

## Android

```bash
cd android-agent
JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home" ./gradlew :app:testDebugUnitTest
```

Pada emulator (`adb -s emulator-5554`), pasang APK debug dan pairing dengan dashboard:

- `files/../no_backup/opg/state.db` ada setelah aturan pertama diterima. Gunakan `adb shell run-as org.openparentalguard.agent ls -l no_backup/opg`.
- Prefs `rules_cache` tidak lagi dipakai; isinya bermigrasi lalu dihapus.
- Unpair dari dashboard: basis data dan kunci terbungkus hilang.
- Uji instrumented Keystore: `./gradlew :app:connectedDebugAndroidTest`.

## Batas yang diketahui

- Kunci Keystore hilang setelah uninstall, factory reset, atau reset layar kunci; basis data aturan dianggap cache dan dibuat ulang.
- Uji JVM memakai `libopg_core` host, bukan Keystore asli.
- Ekspor/impor dashboard baru tersedia sebagai perintah Tauri, belum ada tombol UI.
