> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Tasks: Impor Filter List

**Input**: Design documents from `specs/010-filter-import/`
**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/, 009 `DomainMatcher`

**Tests**: Wajib untuk parser, komputasi efektif, matcher, dan perintah dashboard.

**Organization**: Task dikelompokkan per user story agar tiap cerita dapat diuji sendiri.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: dapat berjalan paralel bila berkas berbeda
- **[Story]**: US1, US2, US3
- Setiap task menyebut path berkas yang pasti

## Phase 1: Setup

- [x] T001 Tambah `pub mod filterlist;` dan ekspor tipe publik di `opg-core/src/webfilter/mod.rs`.

## Phase 2: Foundational (blocking)

- [x] T002 [P] Definisikan `FilterSubscription`, `ImportReport`, `SkippedCounts`, `ImportSample`, dan error di `opg-core/src/webfilter/filterlist.rs` dengan uji unit.
- [x] T003 [P] Pastikan `DomainMatcher` dari 009 lulus uji 200.000 entri. Catat waktu dan memori di `specs/010-filter-import/research.md`.
- [x] T004 Implementasikan parser baris: komentar, BOM, CRLF, hosts, `||domain^`, dan domain polos di `opg-core/src/webfilter/filterlist.rs`.
- [x] T005 Implementasikan klasifikasi aturan ditolak ke alasan yang ada di `contracts/filter-import.md`, termasuk `@@` sebagai `exception`, dengan uji unit per alasan.
- [x] T006 Implementasikan batas berkas, baris, dan jumlah domain di `opg-core/src/webfilter/filterlist.rs` dengan uji batas.
- [x] T007 Implementasikan `hash` isi berkas dan deteksi duplikat di `opg-core/src/webfilter/filterlist.rs`.
- [x] T008 Jalankan `cargo test` dan `cargo clippy` di `opg-core`.

## Phase 3: User Story 1 - Impor dan blokir (P1) MVP

**Goal**: Berkas diterima, disimpan, dan domainnya masuk `/rules`.
**Independent Test**: Impor `||example.com^`, aktifkan, periksa payload dan emulator.

- [x] T009 [US1] Implementasikan penyimpanan atomik `filter-<id>.json` dan pemuatan semua langganan di `desktop-dashboard/src-tauri/src/lib.rs`.
- [x] T010 [US1] Tambah perintah `preview_filter_import` dan `apply_filter_import` di `desktop-dashboard/src-tauri/src/lib.rs`.
- [x] T011 [US1] Tambah komputasi `EffectiveDomainSet` di `desktop-dashboard/src-tauri/src/sync.rs`: gabung manual, katalog, dan langganan aktif.
- [x] T012 [US1] Ubah `RulesResponse` di `desktop-dashboard/src-tauri/src/sync.rs` memakai hasil efektif terurut dan unik.
- [x] T013 [US1] Tambah uji Rust di `desktop-dashboard/src-tauri/src/sync.rs`: gabung, dedupe, langganan nonaktif, dan baris `@@` tidak membuka domain.
- [x] T014 [US1] Tambah form impor dan daftar langganan di `desktop-dashboard/index.html` dan `desktop-dashboard/src/main.ts`.
- [x] T015 [US1] Uji manual emulator: impor, aktifkan, buka domain, nonaktifkan, buka lagi.

## Phase 4: User Story 2 - Laporan tanpa pelemahan (P2)

**Goal**: Aturan tak didukung terlihat, terutama `@@`.
**Independent Test**: Impor campuran, periksa laporan dan payload.

- [x] T016 [US2] Tampilkan ringkasan laporan per alasan dan 20 contoh baris di `desktop-dashboard/src/main.ts`.
- [x] T017 [US2] Tambah uji fixture sintetis campuran: exception, cosmetic, regex, wildcard, options, path, ip, invalid, too_long, other.
- [x] T018 [US2] Tambah uji: payload sebelum dan sesudah baris `@@` identik. Tidak ada domain yang dibuka.
- [x] T019 [US2] Tambah uji: jumlah `total_lines` sama dengan diterima plus semua alasan dilewati.

## Phase 5: User Story 3 - Kelola langganan (P3)

**Goal**: Pratinjau, aktifkan, nonaktifkan, hapus, impor ulang.
**Independent Test**: Kelola dua langganan.

- [x] T020 [US3] Tambah perintah `list_filter_subscriptions`, `set_filter_subscription_enabled`, dan `delete_filter_subscription` di `desktop-dashboard/src-tauri/src/lib.rs`.
- [x] T021 [US3] Tambah pratinjau sebelum aktivasi dan dialog ganti saat `hash` sama di `desktop-dashboard/src/main.ts`.
- [x] T022 [US3] Tambah tombol aktifkan, nonaktifkan, dan hapus per langganan di `desktop-dashboard/index.html` dan `desktop-dashboard/src/main.ts`.
- [x] T023 [US3] Uji: hapus berkas, idempoten, dan langganan lain tetap utuh saat satu berkas rusak.

## Phase 6: Polish & Cross-Cutting

- [x] T024 [P] Tampilkan ukuran payload `/rules` di dashboard bila melebihi 1 MiB.
- [x] T025 [P] Benchmark 206.000 aturan sintetis bentuk AdGuard DNS. Catat waktu impor, memori, waktu per lookup, dan ukuran payload di `specs/010-filter-import/research.md`.
- [x] T026 Perbarui dokumentasi batas di `docs/` dan `memory/status.md`.
- [x] T027 Jalankan seluruh uji: `cargo test`, `cargo clippy`, uji dashboard, dan uji JVM yang ada.

## Dependencies

- 009 T002 dan T006 selesai sebelum T003.
- Fase 2 selesai sebelum semua user story.
- US1 selesai sebelum US2 dan US3.
- T025 hanya setelah US1 dan US2.

## Parallel Execution Examples

- T002 berbeda berkas dari T004.
- T009 dan T011 sama berkas `sync.rs`/`lib.rs`, jadi berurutan.
- T016 dan T017 berbeda lapisan.

## Implementation Strategy

MVP = US1. Lalu US2, lalu US3. Setiap story diakhiri ujinya sendiri. Jangan menaikkan batas sebelum T025 mencatat hasil. Jangan menambah penerapan `@@` tanpa spec baru yang membuktikan presedensi.
