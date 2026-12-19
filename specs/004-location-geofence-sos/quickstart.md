> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Quickstart: Lokasi, Geofence, dan SOS

Panduan menjalankan dan memvalidasi M5 setelah implementasi.

## Prasyarat

- Rust toolchain dan Cargo.
- JDK 17: `export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"`.
- Android SDK dan emulator (`opg_root_api36` dipakai di M2/M3).
- Dashboard Tauri on macOS.
- NDK `~/Library/Android/sdk/android-ndk-r27c` hanya bila membangun ulang `.so`.

## Uji otomatis

```bash
# Inti bersama
cd opg-core && cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test

# Dashboard
cd .. && cargo fmt --manifest-path desktop-dashboard/src-tauri/Cargo.toml --all -- --check \
  && cargo clippy --manifest-path desktop-dashboard/src-tauri/Cargo.toml --all-targets -- -D warnings \
  && cargo test --manifest-path desktop-dashboard/src-tauri/Cargo.toml

# Android JVM
cd android-agent && ./gradlew :app:testDebugUnitTest --console=plain
```

## Skenario 1: lokasi terlihat (P1)

1. Jalankan dashboard: `cd desktop-dashboard && npm run tauri dev`.
2. Pasang APK di emulator, pasangkan perangkat.
3. Nyalakan kapabilitas lokasi di dashboard.
4. Set lokasi emulator: `adb emu geo fix 106.8 -6.2`.
5. Pastikan dashboard menampilkan lokasi, akurasi, dan waktu.
6. Cabut izin: `adb shell pm revoke org.openparentalguard.agent android.permission.ACCESS_FINE_LOCATION`.
7. Pastikan dashboard menampilkan status izin dicabut dan tidak ada sampel baru.

## Skenario 2: geofence (P2)

1. Tambah zona "Sekolah" di dashboard dengan pusat -6.2, 106.8, radius 300.
2. Set lokasi jauh: `adb emu geo fix 107.5 -6.9`. Tunggu satu push status.
3. Set lokasi di dalam: `adb emu geo fix 106.8 -6.2`.
4. Pastikan tepat satu peristiwa `enter` di riwayat dashboard.
5. Set lokasi di luar lebih dari radius + 25 meter.
6. Pastikan tepat satu peristiwa `exit`.
7. Ulangi sampel di sekitar batas radius; tidak boleh ada pasangan enter/exit beruntun.

## Skenario 3: SOS (P3)

1. Buka aplikasi anak, tekan tombol SOS.
2. Dengan dashboard hidup, pastikan banner SOS tampil berisi nama perangkat dan waktu.
3. Tekan lagi dalam 60 detik; tidak ada banner baru.
4. Matikan jaringan data (mode pesawat dengan Wi-Fi mati), atur nomor darurat di dashboard,
   tekan SOS sesudah 60 detik. Periksa SMS di aplikasi pesan emulator.
5. Kosongkan nomor darurat dan matikan data; tekan SOS. Pastikan status gagal jelas dan
   antrean tetap ada (`adb shell run-as org.openparentalguard.agent ...` atau log tanpa
   koordinat).

## Pemeriksaan manual tambahan

- Layar kunci: indikator layanan depan lokasi terlihat saat kapabilitas lokasi aktif.
- Baterai: `adb shell dumpsys batterystats` sesudah 1 jam; tambahan di bawah 5 persen.
- Tanpa koordinat di log: `adb logcat | grep -iE 'location|sos'` tidak memuat angka koordinat.
- Dashboard: ekspor/impor state tetap membawa `zones`, `geofence_events`, `sos-alerts`.

## Batas yang diketahui

- Presence geofence tidak bertahan setelah proses Android dimatikan; sampel pertama
  berikutnya hanya mengisi state.
- Satu endpoint dashboard per ponsel pada M5.
