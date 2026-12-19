> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Quickstart: Filter Web dan Riwayat Domain

Panduan menjalankan dan memvalidasi M6 setelah implementasi.

## Prasyarat

- Rust toolchain dan Cargo.
- JDK 17: `export JAVA_HOME="/Applications/Android Studio.app/Contents/jbr/Contents/Home"`.
- Android SDK dan emulator (`opg_root_api36`).
- Dashboard Tauri on macOS.
- NDK hanya bila membangun ulang `.so`.

## Uji otomatis

```bash
cd opg-core && cargo fmt --all -- --check && cargo clippy --all-targets -- -D warnings && cargo test
cd .. && cargo fmt --manifest-path desktop-dashboard/src-tauri/Cargo.toml --all -- --check \
  && cargo clippy --manifest-path desktop-dashboard/src-tauri/Cargo.toml --all-targets -- -D warnings \
  && cargo test --manifest-path desktop-dashboard/src-tauri/Cargo.toml
cd android-agent && ./gradlew :app:testDebugUnitTest --console=plain
```

## Skenario 1: domain terblokir (P1)

1. Jalankan dashboard, pasangkan emulator seperti quickstart M5.
2. Tambahkan `example.com` ke daftar domain blokir dashboard.
3. Nyalakan kapabilitas web di dashboard.
4. Di aplikasi anak, tekan "Turn on web filter" dan setujui dialog VPN.
5. Jalankan `adb shell ping -c1 example.com`; harus gagal resolusi.
6. Jalankan `adb shell ping -c1 example.org`; harus berhasil.
7. Tambahkan `example.org` di dashboard, tunggu satu siklus, ulangi; sekarang harus gagal.

## Skenario 2: riwayat domain (P2)

1. Nyalakan riwayat domain di dashboard.
2. Buka beberapa domain di browser emulator, termasuk satu domain dua kali.
3. Tunggu 30 detik. Pastikan daftar riwayat menampilkan domain, waktu, dan hitungan
   (bukan dua baris untuk domain yang sama).
4. Matikan riwayat, buka domain baru, tunggu. Pastikan tidak ada entri baru, tetapi
   pemblokiran tetap bekerja.
5. Tekan hapus pada satu perangkat. Pastikan entri hilang.

## Skenario 3: status filter (P3)

1. Pastikan dashboard menampilkan "active".
2. Cabut persetujuan VPN di setelan Android (VPN -> ikon gerigi -> putuskan).
3. Tunggu status berikutnya. Dashboard harus menampilkan "consent_revoked".
4. Aktifkan lagi dari aplikasi anak. Dashboard kembali "active".
5. Nyalakan VPN lain di emulator, bila tersedia. Dashboard harus menampilkan
   "paused_other_vpn".

## Pemeriksaan manual tambahan

- Ekspor penyimpanan dashboard dan cari path atau query domain; tidak boleh ada.
- Reboot emulator dengan consent masih ada: filter harus aktif tanpa membuka aplikasi.
- Baterai 1 jam hanya di perangkat fisik; emulator tidak mewakili.

## Batas yang diketahui

- DoH, QUIC, resolver IP hardcoded, dan alamat IP literal melewati filter.
- Satu VPN aktif per ponsel.
