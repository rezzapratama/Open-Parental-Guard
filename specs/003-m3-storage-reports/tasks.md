---
description: "Task list untuk Penyimpanan Lokal Terenkripsi dan Laporan (M3)"
---

> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Tasks: Penyimpanan Lokal Terenkripsi dan Laporan (M3)

**Input**: Design documents from `/specs/003-m3-storage-reports/`

**Prerequisites**: plan.md, spec.md, contracts/storage-api.md, data-model.md

**Tests**: Wajib. Konstitusi menetapkan test-first untuk logika inti. Setiap tugas implementasi menulis kasus uji lebih dulu dan memastikan kasus gagal.

**Organization**: Dikelompokkan per user story agar setiap cerita dapat diuji sendiri.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Dapat berjalan paralel (berkas berbeda, tanpa dependensi).
- **[Story]**: US1, US2, US3, US4, atau US5.
- Setiap tugas menyebut path berkas.

## Path Conventions

Repositori multi-bagian: `opg-core/`, `android-agent/`, `desktop-dashboard/`.

---

## Phase 1: Setup

- [X] T001 Tambah dependensi `rusqlite` (fitur `bundled`) dan `argon2` di `opg-core/Cargo.toml`, lalu perbarui `opg-core/Cargo.lock`.
- [X] T002 Buat `opg-core/src/storage/mod.rs` dengan submodul `schema`, `records`, `crypto`, `retention`, `export`, `migrate`; daftarkan `pub mod storage;` di `opg-core/src/lib.rs`.
- [X] T003 Pastikan `cargo fmt --manifest-path opg-core/Cargo.toml --all -- --check` dan `cargo clippy --manifest-path opg-core/Cargo.toml --all-targets -- -D warnings` bersih pada kerangka.

---

## Phase 2: Foundational

**⚠️ CRITICAL**: Tidak ada user story yang boleh mulai sebelum fase ini selesai.

- [X] T004 Definisikan `RecordKind`, `RecordInput`, `Record`, `ReportCount`, `Report`, `ImportReport`, `MigrationReport`, dan `StorageError` di `opg-core/src/storage/records.rs`, dengan derive UniFFI, serde, dan `thiserror`.
- [X] T005 Definisikan DDL `records` dan `meta`, indeks, `SCHEMA_VERSION`, serta fungsi buka skema di `opg-core/src/storage/schema.rs`; tolak versi lebih baru dengan `SchemaTooNew`.
- [X] T006 Implementasikan kunci data HKDF-SHA256, nonce acak, AAD kanonik, segel dan buka AEAD di `opg-core/src/storage/crypto.rs`, lengkap dengan uji inline.
- [X] T007 Implementasikan `Storage` di `opg-core/src/storage/mod.rs`: `Mutex<Connection>`, `open`, `close`, `PRAGMA journal_mode=WAL`, `busy_timeout`, dan pemulihan mutex beracun.
- [X] T008 Implementasikan validasi `RecordInput` di `opg-core/src/storage/records.rs`: ID panjang 1-128, jenis dikenal, muatan objek JSON maksimal 64 KiB, kunci terlarang ditolak.
- [X] T009 Ekspor UniFFI untuk semua tipe dan `Storage` di `opg-core/src/lib.rs`.
- [X] T010 Lengkapi uji fondasi di `opg-core/src/storage/mod.rs`: buka basis data kosong, buka ulang, skema lebih baru ditolak, rahasia terlalu pendek ditolak, dan mutex beracun tidak panic.

**Checkpoint**: Fondasi siap.

---

## Phase 3: User Story 1 - Data sensitif tersimpan terenkripsi (P1) 🎯 MVP

**Goal**: Setiap catatan terenkripsi dan hanya terbaca dengan kunci yang benar.

**Independent Test**: Simpan contoh enam jenis data. Pindai berkas basis data untuk teks asli. Buka dengan kunci salah.

- [X] T011 [US1] Tulis uji `opg-core/src/storage/mod.rs`: roundtrip enak jenis, ciphertext di disk tidak memuat teks asli, kunci salah menghasilkan `KeyInvalid`, dan catatan rusak tidak mengembalikan hasil sebagian; pastikan uji gagal.
- [X] T012 [US1] Tulis uji AAD di `opg-core/src/storage/crypto.rs`: tukar ID, jenis, perangkat, dan waktu antar catatan harus gagal didekripsi.
- [X] T013 [US1] Implementasikan `append` dan `query` di `opg-core/src/storage/mod.rs` dengan transaksi, urutan `occurred_at_ms DESC, id ASC`, dan batas `limit`.
- [X] T014 [US1] Implementasikan `update`, `delete`, `delete_kind`, dan `delete_all` di `opg-core/src/storage/mod.rs`.
- [X] T015 [US1] Implementasikan `report` di `opg-core/src/storage/mod.rs`: hitung per jenis pada rentang `[from, to)`.
- [X] T016 [US1] Tambahkan uji batas di `opg-core/src/storage/mod.rs`: rentang kosong, satu catatan, `limit` 1 dan 1000, duplikat ID, dan waktu masa depan lebih dari 24 jam.
- [X] T017 [US1] Jalankan `cargo test --manifest-path opg-core/Cargo.toml` sampai seluruh uji US1 lulus.

**Checkpoint**: US1 selesai dan dapat divalidasi sendiri.

---

## Phase 4: User Story 2 - Dashboard memakai inti yang sama (P1)

**Goal**: Dashboard membaca dan menulis lewat `opg-core`, bukan JSON.

**Independent Test**: Tulis lewat dashboard, baca ulang, hentikan proses, lalu buka lagi.

- [X] T018 [US2] Tulis uji integrasi di `desktop-dashboard/src-tauri/tests/storage_integration.rs`: tulis catatan lewat `Storage`, baca ulang setelah buka ulang, dan pastikan tidak ada berkas JSON state yang ditulis; pastikan uji gagal.
- [X] T019 [US2] Tambah `Storage` ke state dashboard di `desktop-dashboard/src-tauri/src/sync.rs` dan buka dari `load_or_init`.
- [X] T020 [US2] Ganti baca/tulis berkas JSON state di `desktop-dashboard/src-tauri/src/sync.rs` dengan API `Storage` untuk model aturan, zona, comms, kata kunci, dan laporan.
- [X] T021 [US2] Tambah perintah Tauri baca/tulis daftar catatan dan rentang waktu di `desktop-dashboard/src-tauri/src/lib.rs`.
- [X] T022 [US2] Jalankan `cargo test --manifest-path desktop-dashboard/src-tauri/Cargo.toml` sampai uji integrasi US2 lulus.

**Checkpoint**: US2 selesai. Satu sumber kebenaran data.

---

## Phase 5: User Story 3 - Retensi menghapus data lama (P2)

**Goal**: Catatan lama terhapus, catatan di dalam retensi tetap.

**Independent Test**: Sisipkan catatan tepat di bawah dan di atas batas retensi, jalankan prune dua kali.

- [X] T023 [US3] Tulis uji retensi di `opg-core/src/storage/retention.rs`: batas tepat, satu milidetik di bawah, satu di atas, retensi lokasi 7 hari, konfigurasi tidak valid, dan prune idempoten; pastikan uji gagal.
- [X] T024 [US3] Implementasikan retensi per jenis dan `set_retention_days` di `opg-core/src/storage/retention.rs` dan `mod.rs`; simpan konfigurasi di tabel `meta`.
- [X] T025 [US3] Implementasikan `prune(now_ms)` dengan transaksi dan perkalian saturating; kembalikan jumlah baris terhapus.
- [X] T026 [US3] Tambah uji bahwa `prune` tidak menyentuh `meta`, material pairing, atau berkas ekspor di `opg-core/src/storage/retention.rs`.
- [X] T027 [US3] Jalankan pemangkasan saat `open` dan uji bahwa basis data lama menyusut tanpa kehilangan catatan yang sah.

**Checkpoint**: US3 selesai.

---

## Phase 6: User Story 5 - Migrasi dari data lama (P2)

**Goal**: JSON lama pindah tanpa kehilangan, dan migrasi ulang tidak menggandakan.

**Independent Test**: Siapkan direktori berisi semua berkas sumber. Migrasi dua kali. Bandingkan jumlah dan isi.

- [X] T028 [US5] Tulis uji migrasi di `opg-core/src/storage/migrate.rs`: semua berkas sumber, berkas rusak dilewati, gagal di tengah tidak menghapus sumber, dan migrasi kedua menghasilkan nol; pastikan uji gagal.
- [X] T029 [US5] Implementasikan pembacaan JSON lama dan pemetaan ke `RecordInput` di `opg-core/src/storage/migrate.rs`.
- [X] T030 [US5] Implementasikan penanda `legacy_migrated_v1` dan penggantian nama sumber menjadi `*.migrated` hanya setelah transaksi sukses.
- [X] T031 [US5] Tambah laporan `MigrationReport` dengan daftar berkas yang berhasil, dilewati, dan gagal.
- [X] T032 [US5] Tambah uji idempotensi dan uji bahwa `rules_cache` Android tidak dimigrasikan.

**Checkpoint**: US5 selesai.

---

## Phase 7: User Story 4 - Ekspor dan impor manual (P3)

**Goal**: Cadangan satu berkas terenkripsi, dapat dipulihkan tanpa server.

**Independent Test**: Ekspor, kosongkan, impor, bandingkan. Impor berkas rusak dan kunci salah.

- [X] T033 [US4] Tulis uji ekspor/impor di `opg-core/src/storage/export.rs`: roundtrip, passphrase salah, berkas rusak, versi tidak didukung, impor ganda, dan konflik ID; pastikan uji gagal.
- [X] T034 [US4] Implementasikan penulisan ekspor berversi, header Argon2id, AEAD, dan rename atomik di `opg-core/src/storage/export.rs`.
- [X] T035 [US4] Implementasikan impor: validasi seluruh baris, transaksi tunggal, lewati duplikat, laporkan konflik, tanpa perubahan saat gagal.
- [X] T036 [US4] Tambah uji bahwa ekspor dan impor membuka nol koneksi jaringan.
- [X] T037 [US4] Tambah perintah dashboard untuk ekspor dan impor di `desktop-dashboard/src-tauri/src/lib.rs`.

**Checkpoint**: US4 selesai.

---

## Phase 8: Polish & Cross-Cutting Concerns

- [X] T038 Regenerasi binding Kotlin ke `android-agent/app/src/main/java/uniffi/opg_core/opg_core.kt` dengan `uniffi-bindgen`.
- [X] T039 Bangun `libopg_core.so` untuk `armeabi-v7a`, `arm64-v8a`, dan `x86_64`, lalu komit ke `android-agent/app/src/main/jniLibs/<abi>/`.
- [X] T040 [P] Tulis uji JVM Android di `android-agent/app/src/test/java/org/openparentalguard/agent/StorageTest.kt` untuk roundtrip, retensi, dan ekspor lewat binding.
- [X] T041 Migrasikan `RulesStore.kt` dan `SyncClient.kt` ke `Storage` untuk pemuatan aturan; hapus pembacaan `rules_cache`.
- [X] T042 Tambah uji performa 100.000 peristiwa di `opg-core/src/storage/mod.rs`: laporan 30 hari di bawah 2 detik dan tambah catatan di bawah 5 ms.
- [X] T043 Jalankan gerbang Rust penuh: fmt, clippy `-D warnings`, dan `cargo test` untuk `opg-core` dan desktop.
- [X] T044 Jalankan `./gradlew :app:testDebugUnitTest` dari `android-agent/`.
- [ ] T045 Jalankan seluruh skenario `specs/003-m3-storage-reports/quickstart.md` pada emulator dan dashboard.

---

## Dependencies & Execution Order

- Setup → Foundational → US1.
- US2 dan US3 dapat mulai setelah US1.
- US5 dapat mulai setelah US1; tidak menunggu US2.
- US4 dapat mulai setelah US1.
- Polish menunggu cerita yang dipilih.

### Parallel Opportunities

- T018 (desktop) dapat berjalan paralel dengan T023 (retensi) setelah US1.
- T028 (migrasi) dan T033 (ekspor) berbeda berkas dan dapat berjalan paralel.
- T040 dan T042 berbeda alat dan dapat berjalan paralel.

## Notes

- [P] hanya untuk berkas berbeda tanpa dependensi.
- Jangan mengomit `.claude/`, `.enola/`, `.specify/`, `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `graphify-out/`, `memory/`, `opg-cli/`, atau `research/`.
- Regenerasi binding dan `.so` masuk ke PR yang sama dengan perubahan Rust.
