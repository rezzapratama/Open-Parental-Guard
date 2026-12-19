> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Quickstart: Kontrol Keamanan Anak

Panduan validasi end-to-end. Detail antarmuka ada di [contracts/](./contracts/) dan [data-model.md](./data-model.md).

## Prasyarat

- Rust toolchain stabil.
- JDK 17 dan Android SDK 35.
- Node.js dan npm untuk dashboard Tauri.
- Dua perangkat Android untuk anak dan orang tua, atau emulator + perangkat fisik.
- Perangkat anak dalam keadaan tanpa akun Google untuk provisioning Device Owner.
- Izin penggunaan data untuk uji laporan data.
- Peran Call Screening dan peran SMS bawaan tersedia untuk uji blokir panggilan/SMS.
- `adb` terpasang.

## Build dan Test

```bash
cargo fmt --check --manifest-path opg-core/Cargo.toml
cargo clippy --manifest-path opg-core/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path opg-core/Cargo.toml
cargo test --manifest-path opg-net/Cargo.toml

cd android-agent
./gradlew test
./gradlew connectedDebugAndroidTest

cd ../desktop-dashboard
npm run build
```

Hasil yang diharapkan: semua perintah lulus tanpa warning baru.

## Setup Perangkat

```bash
cd android-agent
./gradlew installDebug
adb shell dpm set-device-owner org.openparentalguard.agent/.service.GuardAdminReceiver
```

Jika perintah Device Owner gagal, reset perangkat uji lalu ulangi. Tanpa Device Owner, skenario tamper dan always-on VPN hanya diuji sebagai best-effort.

## Skenario Validasi

### 1. Pairing dan Pemulihan

1. Buka dashboard orang tua dan buat kode pairing.
2. Masukkan kode di perangkat anak.
3. Pastikan perangkat muncul dengan status `protected`.
4. Buat kode pemulihan, keluar, lalu pulihkan dengan kode itu.
5. Ulangi pemulihan dengan perangkat orang tua kedua.

Diharapkan: SC-001 dan SC-015 lulus. Pairing kedaluwarsa setelah 10 menit.

### 2. Filter Porno dan Iklan

1. Impor daftar uji sintetis dengan kategori `adult` dan `ads` lewat dashboard.
2. Buka domain uji dari 5 browser dan 5 aplikasi anak.
3. Ulangi di mode incognito dan browser tertanam.
4. Tambahkan satu domain uji ke allowlist.

Diharapkan: SC-002, SC-003, dan SC-008 lulus. Halaman blokir menampilkan kategori. Tidak ada URL lengkap di laporan.

### 3. Bypass dan Tamper

1. Nyalakan VPN lain di perangkat anak.
2. Ubah Private DNS.
3. Cabut izin notifikasi atau aksesibilitas.
4. Coba hapus aplikasi.

Diharapkan: SC-004 lulus. Orang tua menerima alert. Jika Device Owner aktif, upaya dicegah. Jika tidak, status ditandai best-effort.

### 4. Aplikasi dan Waktu Layar

1. Blokir satu aplikasi uji.
2. Set batas harian satu menit.
3. Pakai aplikasi sampai peringatan muncul.
4. Ubah jam perangkat dan ulangi.

Diharapkan: aplikasi diblokir pada batas yang benar. Pengecualian sementara bekerja.

### 5. Komunikasi dan Mode Senyap

1. Aktifkan consent mode senyap sebagai wali.
2. Kirim notifikasi uji, panggilan uji, dan SMS uji.
3. Buka riwayat metadata.
4. Minta isi pesan tanpa consent, lalu dengan consent.

Diharapkan: metadata tampil. Isi pesan tersembunyi secara bawaan. Indikator sistem operasi tetap terlihat. Audit log mencatat akses.

### 6. Sesi Remote

1. Minta sesi kamera depan, kamera belakang, mikrofon, dan layar.
2. Pastikan indikator sistem operasi tampil.
3. Biarkan sampai batas waktu.
4. Cabut izin di tengah sesi.
5. Minta sesi dengan `camera_facing` tidak valid.

Diharapkan: SC-012 dan SC-013 lulus. Kamera yang dipilih sesuai `camera_facing`. Sesi berakhir otomatis dalam 15 menit. Tidak ada rekaman permanen. Nilai kamera tidak valid ditolak.

### 7. Lokasi, Geofence, dan SOS

1. Beri izin lokasi.
2. Buat geofence radius 100 m.
3. Simulasikan keluar area.
4. Tekan SOS dengan dan tanpa data.

Diharapkan: SC-009 lulus. Status izin yang dicabut ditampilkan jujur.

### 8. Privasi dan Bukti Jaringan

1. Jalankan tangkapan jaringan pada perangkat anak.
2. Buka domain uji yang diblokir dan diizinkan.

Diharapkan: SC-006 lulus. Tidak ada URL yang diminta keluar dari perangkat.

### 9. Retensi, Ekspor, dan Hapus

1. Buat record dengan waktu lebih dari 30 hari.
2. Jalankan retensi.
3. Ekspor data.
4. Hapus data satu anak.

Diharapkan: SC-010 lulus. Ekspor tidak memuat isi pesan mentah atau URL lengkap.

### 10. Penggunaan Data per Aplikasi

1. Pakai aplikasi uji melalui seluler dan Wi-Fi.
2. Bandingkan laporan dashboard dengan penghitung data sistem operasi.

Diharapkan: SC-016 lulus. Selisih maksimal 5%. Laporan memisahkan seluler dan Wi-Fi. Tidak ada URL atau isi yang tersimpan.

### 11. Lokasi Real-Time dan Riwayat Perjalanan

1. Aktifkan izin lokasi.
2. Lihat lokasi real-time di dashboard.
3. Berpindah lokasi dan berhenti sebentar.
4. Buka riwayat perjalanan 30 hari.
5. Hapus riwayat perjalanan.

Diharapkan: SC-017 dan SC-018 lulus. Latensi maksimal 60 detik. Indikator lokasi OS tetap tampil. Riwayat terhapus dan tidak muncul lagi.

### 12. Kata Kunci dan Bukti Obrolan AI

1. Tambah kata kunci lokal dengan aplikasi sasaran media sosial dan obrolan AI.
2. Buat teks uji yang memuat kata kunci di aplikasi sasaran.
3. Cocokkan dengan aplikasi lain yang tidak disasarkan.
4. Minta tangkapan layar obrolan AI tanpa consent, lalu dengan consent.
5. Tunggu retensi 30 hari.

Diharapkan: SC-020 dan SC-021 lulus. Hanya event kecocokan yang tersimpan. Isi pesan tidak dikirim keluar perangkat. Tangkapan layar hanya dibuat dengan consent, terenkripsi, dan terhapus setelah 30 hari.

### 13. Blokir Panggilan dan SMS

1. Tambah nomor uji ke daftar blokir.
2. Tambah nomor uji ke daftar izin.
3. Telepon dan kirim SMS dari nomor yang diblokir.
4. Panggil nomor darurat saat blokir aktif.
5. Lihat catatan upaya blokir di perangkat anak dan dashboard.

Diharapkan: SC-019 lulus. Nomor darurat selalu lolos. Daftar izin menang atas daftar blokir. Upaya blokir terlihat oleh anak dan orang tua di audit log. Bila peran sistem tidak tersedia, status tampil best-effort.

## Matriks Perangkat

| Android | Fokus |
|---|---|
| 26 | Batas minimum API |
| 30 | Foreground service lama |
| 33 | Izin notifikasi |
| 35 | Target SDK saat ini |

## Batasan Uji

- MediaProjection, kamera, mikrofon, Device Owner, Call Screening, peran SMS, NetworkStatsManager, dan SOS harus diuji di perangkat fisik.
- Emulator cukup untuk pairing, filter DNS, UI blokir, dan unit test.
