> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Quickstart: Validasi Mesin Kebijakan M2

Panduan ini membuktikan spec 002 bekerja ujung ke ujung. Rincian bentuk data ada di [data-model.md](./data-model.md). Rincian API ada di [contracts/policy-api.md](./contracts/policy-api.md) dan [contracts/wire-rules-status.md](./contracts/wire-rules-status.md).

## Prasyarat

- Rust toolchain stabil dengan `cargo`, `clippy`, dan `rustfmt`.
- JDK 17 untuk tugas Gradle. JBR bawaan Android Studio adalah JDK 25; `lint` gagal saat teardown di JDK 25.
- Android SDK 35, NDK r27c, dan emulator `Medium_Phone_API_37.0`.
- Dashboard desktop: `npm install` di `desktop-dashboard/`.
- Alat binding: `uniffi-bindgen` dan build NDK manual sesuai `opg-core/README.md`.

## 1. Gerbang Rust

```bash
cargo fmt --manifest-path opg-core/Cargo.toml --all -- --check
cargo clippy --manifest-path opg-core/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path opg-core/Cargo.toml
cargo test --manifest-path desktop-dashboard/src-tauri/Cargo.toml
```

Hasil yang diharapkan:

- Semua lulus tanpa peringatan.
- Uji `opg-core` mencakup paritas perilaku lama (SC-001), batas downtime mulai/selesai dan lewat tengah malam pada semua kombinasi hari (SC-005), latch jam mundur, parsing ketat yang mempertahankan aturan lama (SC-004), dan presedensi blokir, batas waktu, downtime, selalu-diizinkan.
- Uji desktop mengunci JSON `/rules` dengan delapan kunci berurutan dan penerimaan payload status lama tanpa `enforcement_failures`.

## 1a. Pengukuran SC-002

```bash
cargo test --manifest-path opg-core/Cargo.toml decide_app_stays_under_five_ms -- --nocapture
```

Uji ini memanggil `decide_app` 2.000 kali dengan aturan campuran (blokir, batas waktu, downtime, selalu-diizinkan), lalu menghitung rata-rata. Hasil 2026-12-15: 743 ns per keputusan, jauh di bawah batas 5 ms. Angka bergantung mesin; ambang uji menolak regresi besar.

## 2. Binding Kotlin dan `.so`

```bash
cd opg-core
cargo run --bin uniffi-bindgen -- generate \
  --library target/debug/libopg_core.so --language kotlin --out-dir bindings/kotlin
```

Salin `bindings/kotlin/uniffi/opg_core/opg_core.kt` ke `android-agent/app/src/main/java/uniffi/opg_core/opg_core.kt`. Bangun `libopg_core.so` untuk `armeabi-v7a`, `arm64-v8a`, dan `x86_64`, lalu taruh di `android-agent/app/src/main/jniLibs/<abi>/`.

Hasil yang diharapkan:

- Binding Kotlin memuat kelas `PolicyEngine`, record, enum, dan `PolicyError`.
- Aplikasi Android memuat `.so` tanpa `UnsatisfiedLinkError`.

Batasan: otomasi `cargo-ndk` belum ada, jadi tiga `.so` dibangun dan dikomit manual. Jalankan langkah ini lagi setiap simbol UniFFI berubah.

## 3. Uji JVM Android

```bash
cd android-agent
./gradlew :app:testDebugUnitTest
```

Hasil yang diharapkan:

- Uji paritas kebijakan lulus.
- Payload cache lama tanpa `downtime` dan `always_allowed` tetap dimuat.
- Payload bertipe salah ditolak dan aturan lama di `PolicyEngine` tidak berubah.
- `statusBody` mengirim `enforcement_failures` terurut menurut `code` lalu `package`.

## 4. Uji Instrumented

```bash
cd android-agent
./gradlew :app:connectedDebugAndroidTest
```

Jalankan dengan emulator hidup. Hasil yang diharapkan: uji pairing dan uji dlopen `libopg_core.so` per-ABI lulus.

## 5. Skenario Manual Dashboard dan Emulator

Jalankan dashboard:

```bash
cd desktop-dashboard
npm run tauri dev
```

Pairing emulator dengan kode di dashboard, lalu lakukan skenario berikut.

1. **Tulis jadwal.** Tambah jadwal downtime 21.00-06.30 di panel dashboard. Periksa `downtime.json` di `data_dir` dan `/rules` dari perangkat. Respons harus memuat delapan kunci dengan urutan `blocked_packages` sampai `always_allowed`.
2. **Blokir downtime.** Setel jadwal yang mencakup waktu perangkat sekarang. Buka aplikasi biasa. Aplikasi harus ditutup atau ditangguhkan dengan alasan downtime.
3. **Selalu-diizinkan.** Tambah aplikasi tadi ke daftar selalu-diizinkan. Aplikasi harus terbuka selama tidak ada blokir eksplisit atau batas waktu.
4. **Blokir eksplisit menang.** Tambah aplikasi yang sama ke daftar blokir. Aplikasi harus tetap ditutup walau ada di daftar selalu-diizinkan.
5. **Batas waktu.** Beri batas 0 menit. Aplikasi harus langsung ditutup dengan alasan batas waktu.
6. **Payload rusak.** Jalankan uji otomatis `RulesStoreTest` dan `ProtocolTest`. Aturan baik terakhir harus tetap berlaku, dashboard harus menampilkan `rules_rejected`, dan perangkat harus tetap dapat dipakai. Skenario manual memerlukan pemasok payload rusak; sampai ada, uji otomatis menjadi bukti.
7. **Jam mundur.** Saat downtime aktif, majukan jam emulator lalu mundurkan. Blokir downtime harus tetap berlaku sampai latch habis. Setelah proses agen dimatikan, latch hilang dan jadwal lokal dinilai ulang; ini batas yang diketahui.
8. **Accessibility mati.** Matikan layanan aksesibilitas. Dashboard harus menampilkan `accessibility_off`. Perangkat harus tetap dapat dipakai dan aplikasi berbatas waktu tetap ditangguhkan bila Device Owner aktif.
9. **Panggilan.** Dengan `allowed_only = true`, panggilan dari nomor tersembunyi harus ditolak. Nomor di daftar blokir harus selalu ditolak.
10. **Luring.** Putuskan jaringan setelah satu sinkronisasi berhasil. Aturan harus tetap berlaku setelah proses agen dimulai ulang dari cache.

## 6. Pemetaan ke Kriteria Sukses

| Kriteria | Bukti |
|---|---|
| SC-001 | Uji paritas Rust dan JVM |
| SC-002 | Uji mesin murni tanpa I/O; ukur bila ragu |
| SC-003 | Skenario 1 dan 2 tanpa restart |
| SC-004 | Skenario 6 dan uji parse ketat |
| SC-005 | Uji tepi jadwal Rust dan skenario 2 |
| SC-006 | Skenario 8 dan 9 |

## 7. Checklist Selesai

- [ ] Semua gerbang Rust lulus.
- [ ] Binding Kotlin dan tiga `.so` dibangun ulang serta dikomit.
- [ ] Uji JVM dan instrumented lulus.
- [ ] Sepuluh skenario manual dilakukan atau dicatat bila perangkat tidak tersedia.
- [ ] Tidak ada regresi pada format JSON lama.
