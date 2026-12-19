# iOS agent (M10)

Fondasi iOS untuk Pagari Saja. Belum ada aplikasi Xcode; baru inti bersama dan
binding Swift.

## Isi

- `scripts/build-core.sh`: membangun `opg-core` sebagai `staticlib` untuk perangkat
  (`aarch64-apple-ios`) dan simulator (`aarch64-apple-ios-sim`), lalu
  menghasilkan binding Swift.
- `Generated/`: `opg_core.swift`, `opg_coreFFI.h`, dan
  `opg_coreFFI.modulemap` dari `uniffi-bindgen`. Hasil build, tetapi dikomit
  agar proyek Xcode bisa langsung memakainya.

Arsip statis `libopg_core.a` (sekitar 34 MB per target) tidak dikomit. Jalankan
`./ios-agent/scripts/build-core.sh` untuk membuatnya.

## Batas Apple

- Family Controls / Screen Time (iOS 16+) membutuhkan akun Apple Developer
  Program berbayar dan entitlement yang disetujui Apple.
- Yang mungkin: shield aplikasi per kategori, jadwal dan batas waktu, laporan
  aktivitas kasar.
- Yang tidak mungkin: kamera, mikrofon, atau layar latar; lokasi latar tanpa
  MDM; membaca notifikasi; log per aplikasi yang rinci.
- Distribusi untuk keluarga lewat TestFlight atau App Store; sideload gratis
  hanya berlaku 7 hari.

## Verifikasi

`cargo build --release --target aarch64-apple-ios` dan
`aarch64-apple-ios-sim` lulus pada Xcode 27.3. Binding Swift dihasilkan dari
arsip simulator. Aplikasi dan perilaku di perangkat belum dibuat atau diuji.
