> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Quickstart: Metadata Notifikasi, Panggilan, dan SMS

## Prasyarat

- Dashboard sudah dipasangkan dengan emulator atau perangkat.
- `JAVA_HOME` menunjuk JBR Android Studio untuk Gradle.
- NDK `android-ndk-r27c` untuk membangun ulang `.so`.

## Bangun dan pasang

```sh
cd opg-core && cargo build --lib
cargo run -q --bin uniffi-bindgen -- generate --library target/debug/libopg_core.dylib --language kotlin --out-dir ../android-agent/app/src/main/java
# Bangun tiga ABI seperti di README opg-core, lalu:
cd ../android-agent
JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home" ./gradlew :app:assembleDebug
adb install -r app/build/outputs/apk/debug/app-debug.apk
```

## Nyalakan di dashboard

Nyalakan kapabilitas `notifications` dan (untuk log panggilan/SMS) `comms` di
kartu kapabilitas dashboard. Isi daftar blokir nomor bila ingin tanda `blocked`.

## Uji di emulator

```sh
adb shell cmd notification allow_listener org.openparentalguard.agent/org.openparentalguard.agent.service.GuardNotificationListenerService
adb shell cmd notification post -S bigtext -t 'Judul' tag 'Isi rahasia'
adb emu sms send 5551234567 'Isi rahasia'
```

## Verifikasi

- Dashboard menampilkan `package ×count` dan `(muted)` untuk notifikasi.
- Baris SMS hanya berisi nomor, jenis, waktu, dan tanda blokir.
- Tidak ada judul atau isi pesan di state dashboard maupun prefs ponsel.
- Matikan `notifications`: antrean dibersihkan dan tidak ada ringkasan baru.

## Uji otomatis

```sh
cd opg-core && cargo test && cargo clippy --all-targets -- -D warnings
cd .. && cargo test --manifest-path desktop-dashboard/src-tauri/Cargo.toml
cd android-agent && JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home" ./gradlew :app:testDebugUnitTest
```
