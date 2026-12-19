> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Tasks: Katalog Aplikasi dan Blokir per Kategori

**Input**: Design documents from `specs/009-app-catalog/`
**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Wajib untuk logika inti (konstitusi VI) dan untuk perintah dashboard.

**Organization**: Task dikelompokkan per user story agar tiap cerita dapat diuji sendiri.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: dapat berjalan paralel bila berkas berbeda
- **[Story]**: US1, US2, US3
- Setiap task menyebut path berkas yang pasti

## Phase 1: Setup

- [x] T001 Tambah `pub mod catalog;` dan ekspor tipe publik di `opg-core/src/webfilter/mod.rs`.

## Phase 2: Foundational (blocking)

- [x] T002 [P] Implementasikan `DomainMatcher` (host dan sufiks label, tanpa alokasi per entri) di `opg-core/src/policy/matcher.rs` dengan uji unit: subdomain cocok, `notexample.com` tidak cocok, domain terpanjang menang.
- [x] T003 [P] Definisikan `AppCategory`, `AppCatalogEntry`, `AppCatalog`, `AppSelection`, `DomainMatch`, dan error validasi di `opg-core/src/webfilter/catalog.rs` dengan uji unit.
- [x] T004 [P] Buat `opg-core/src/webfilter/catalog/default.json` berisi minimal 20 aplikasi kurasi sendiri dan muat dengan `include_str!`.
- [x] T005 Implementasikan parse, validasi batas, normalisasi domain, `lookup(host)`, dan `expand(selection)` di `opg-core/src/webfilter/catalog.rs` dengan uji unit termasuk domain tumpang tindih dan ID duplikat.
- [x] T006 Simpan `DomainMatcher` terkompilasi di `State` `opg-core/src/policy/mod.rs`. Bangun ulang pada `replace_rules_json` dan `clear`. Ubah `check_domain` memakai matcher tanpa kloning daftar.
- [x] T007 Jalankan `cargo test` dan `cargo clippy` di `opg-core`.

## Phase 3: User Story 1 - Blokir satu aplikasi (P1) MVP

**Goal**: Pilihan aplikasi menjadi domain di `/rules`.
**Independent Test**: Blokir TikTok, periksa `/rules`, buka domain di emulator.

- [x] T008 [P] [US1] Tambah perintah Tauri `list_apps` dan `get_app_selection` di `desktop-dashboard/src-tauri/src/lib.rs`.
- [x] T009 [US1] Tambah perintah `set_app_selection` dengan simpan atomik ke `app-selection.json` di `desktop-dashboard/src-tauri/src/sync.rs`.
- [x] T010 [US1] Perluas `RulesResponse` di `desktop-dashboard/src-tauri/src/sync.rs` memakai `AppCatalog::expand` dan gabungkan dengan `blocked_domains`. Urutkan dan buang duplikat.
- [x] T011 [US1] Tambah bagian katalog di `desktop-dashboard/index.html` dan `desktop-dashboard/src/main.ts`: daftar aplikasi, toggle blokir, jumlah domain, dan peringatan ID tidak dikenal.
- [x] T012 [US1] Tambah uji Rust di `desktop-dashboard/src-tauri/src/sync.rs` untuk perluasan, dedupe, ID tidak dikenal, dan payload lama tanpa kunci katalog tetap diterima.
- [ ] T013 [US1] Uji manual emulator: blokir TikTok, segarkan aturan, buka `www.tiktok.com` dan `example.org`.

## Phase 4: User Story 2 - Blokir satu kategori (P2)

**Goal**: Kategori memperluas ke semua aplikasi anggotanya.
**Independent Test**: Blokir `games`, periksa payload.

- [x] T014 [US2] Tambah `blocked_categories` ke `AppSelection` di `opg-core/src/webfilter/catalog.rs` dan perluasan gabungan aplikasi dan kategori dengan uji unit.
- [x] T015 [US2] Tambah toggle kategori di `desktop-dashboard/src/main.ts` dan `desktop-dashboard/index.html`, termasuk daftar anggota kategori.
- [x] T016 [US2] Tambah uji dashboard: kategori plus aplikasi tidak menghasilkan domain duplikat, dan perubahan katalog mengubah hasil.

## Phase 5: User Story 3 - Aplikasi kustom dan impor (P3)

**Goal**: Pengguna menambah aplikasi sendiri dan memindahkan katalog.
**Independent Test**: Tambah dua domain, ekspor, impor.

- [x] T017 [P] [US3] Tambah perintah `save_custom_app` dan `delete_custom_app` di `desktop-dashboard/src-tauri/src/lib.rs` dengan berkas `custom-apps.json`.
- [x] T018 [US3] Tambah perintah `export_app_catalog` dan `import_app_catalog` di `desktop-dashboard/src-tauri/src/lib.rs`. Import memakai parse ketat, mengganti katalog kustom, mempertahankan katalog bawaan, dan menulis atomik hanya bila valid.
- [x] T019 [US3] Tambah form aplikasi kustom, tombol ekspor, impor, dan pratinjau domain di `desktop-dashboard/index.html` dan `desktop-dashboard/src/main.ts`.
- [x] T020 [US3] Uji: berkas rusak tidak mengubah katalog, duplikat ID ditolak, batas 2 MiB ditegakkan.

## Phase 6: Polish & Cross-Cutting

- [x] T021 [P] Tampilkan label aplikasi dan kategori pada riwayat domain di `desktop-dashboard/src/main.ts`.
- [x] T022 [P] Ukur ukuran JSON `/rules` dan waktu 10.000 pemeriksaan domain. Catat di `specs/009-app-catalog/research.md`.
- [x] T023 Perbarui dokumentasi pengguna di `docs/` bila ada istilah baru. Catatan status lokal (`memory/status.md`) tidak masuk PR.
- [x] T024 Jalankan seluruh uji: `cargo test`, `cargo clippy`, uji dashboard, dan uji JVM yang ada.

## Dependencies

- Fase 2 selesai sebelum semua user story.
- US1 selesai sebelum US2 dan US3 secara fungsional, walau kodenya terpisah.
- T006 dibutuhkan 010.

## Parallel Execution Examples

- T002 dan T003 berbeda berkas.
- T008 dan T009 berbeda berkas, tetapi T010 bergantung pada keduanya.
- T017 dan T018 sama berkas `lib.rs`, jadi berurutan.

## Implementation Strategy

MVP = US1. Lanjut US2, lalu US3. Setiap story diakhiri ujinya sendiri.
