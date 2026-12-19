> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Tasks: Filter Web dan Riwayat Domain

**Input**: Design documents from `specs/005-web-filter-domain-history/`
**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Wajib untuk logika inti (konstitusi VI) dan untuk parsing/antrean Android serta wire dashboard.

**Organization**: Task dikelompokkan per user story agar tiap cerita dapat diuji sendiri.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Boleh paralel (berkas berbeda, tanpa dependensi)
- **[Story]**: US1, US2, US3
- Setiap task menyebut path berkas yang pasti

## Phase 1: Setup

- [X] T001 Buat kerangka `opg-core/src/webfilter/` (`mod.rs`, `model.rs`) dan daftarkan `pub mod webfilter;` di `opg-core/src/lib.rs`.

## Phase 2: Foundational (blocking)

- [X] T002 [P] Definisikan `WebVisit`, `WebStatus`, dan `WebFilterError` di `opg-core/src/webfilter/model.rs` dengan validasi dan uji unit.
- [X] T003 [P] Implementasikan `normalize_domain` dan `is_blocked` (memakai `policy::matcher::check_domain`) di `opg-core/src/webfilter/domain.rs` dengan uji unit.
- [X] T004 [P] Implementasikan `parse_question` dan `nxdomain` di `opg-core/src/webfilter/dns.rs` dengan uji unit (paket valid, nama terkompresi, paket rusak).
- [X] T005 Ekspor tipe publik M6 dari `opg-core/src/webfilter/mod.rs` dan `opg-core/src/lib.rs`; jalankan `cargo test` dan `cargo clippy` di `opg-core`.

## Phase 3: User Story 1 - Domain terblokir (P1) MVP

**Goal**: Domain pada daftar blokir (dan subdomainnya) tidak dapat dimuat.
**Independent Test**: `ping -c1 example.com` gagal saat diblokir; `example.org` berhasil.

- [X] T006 [P] [US1] Tambah `web` ke `Capabilities` di `opg-core/src/policy/model.rs`, `desktop-dashboard/src-tauri/src/sync.rs`, dan `android-agent/.../SyncProtocol.kt` beserta parse dan uji.
- [X] T007 [US1] Buat `android-agent/.../service/WebFilterService.kt` (VpnService DNS-only, upstream `protect`, loop baca/tulis) dan daftarkan `BIND_VPN_SERVICE` di `AndroidManifest.xml`.
- [X] T008 [US1] Tambah tombol consent VPN di `MainActivity.kt` (`VpnService.prepare`) dan mulai/hentikan layanan dari `SyncClient.kt` sesuai kapabilitas.
- [X] T009 [US1] Kirim `web` di `/rules`, tambah toggle di dashboard (`main.ts`), dan buang lalu lintas web saat kapabilitas mati (`drop_unconsented`).
- [X] T010 [US1] Laporkan `web_status` di `/status` (`SyncProtocol.kt`, `sync.rs`) dan tampilkan di kartu perangkat dashboard.
- [X] T011 [US1] Uji: core NXDOMAIN dan pencocokan; dashboard kapabilitas/status; Android JVM parse kapabilitas baru.

## Phase 4: User Story 2 - Riwayat domain (P2)

**Goal**: Riwayat domain tampil, hanya nama domain, dapat dimatikan dan dihapus.
**Independent Test**: Buka tiga domain, lihat di dashboard, matikan riwayat, tidak ada entri baru.

- [X] T012 [P] [US2] Implementasikan agregasi antrean (maksimal 500 domain, buang yang terlama) di `opg-core/src/webfilter/history.rs` dengan uji unit.
- [X] T013 [US2] Buat `android-agent/.../sync/DomainHistoryStore.kt` (JSON prefs) dan catat kunjungan dari `WebFilterService.kt` hanya bila `web_history` aktif.
- [X] T014 [US2] Kirim `domain_visits` di `/status` dan simpan di `sync.rs` sebagai `RecordKind::Domain`: dedupe `domain:{token}:{domain}`, prune 30 hari.
- [X] T015 [US2] Tambah perintah Tauri `list_domain_history` dan `clear_domain_history` di `lib.rs`, bagian riwayat di `index.html`/`main.ts`, dan hapus domain di `forget_device_logs`.
- [X] T016 [US2] Tambah `web_history` ke kapabilitas (tiga tipe), parse Kotlin, toggle dashboard, dan aturan `drop_unconsented`.
- [X] T017 [US2] Uji: dashboard menyimpan sekali per agregat, menghapus per token, unpair membersihkan; Android JVM antrean bolak-balik.

## Phase 5: User Story 3 - Status filter (P3)

**Goal**: Dashboard menyatakan aktif, consent dicabut, dijeda, atau mati.
**Independent Test**: Cabut consent VPN, status berubah; aktifkan lagi, pulih.

- [X] T018 [US3] Buat `WebFilterState.kt` dengan nilai `active`, `consent_revoked`, `paused_other_vpn`, `off` dari `prepare`/`establish`, dan kirim dari `SyncClient.kt`.
- [X] T019 [US3] Tampilkan status itu di `main.ts` dan uji pemetaannya di dashboard.
- [X] T020 [US3] Pastikan receiver `BOOT_COMPLETED` memulai ulang filter saat consent ada; uji manual reboot emulator.

## Phase 6: Polish & Cross-Cutting

- [X] T021 Regenerasi binding Kotlin ke `android-agent/app/src/main/java/uniffi/opg_core/opg_core.kt` dan tiga `libopg_core.so` sesuai `opg-core/README.md`.
- [X] T022 Jalankan gerbang penuh (`cargo fmt`/`clippy`/`test`, Gradle JVM) dan skenario `quickstart.md` di emulator (ping blokir, riwayat, cabut consent).
- [X] T023 Catat sisa manual (baterai perangkat fisik), jalankan `graphify update .`, dan tulis handoff.

## Dependencies

- US1 sebelum US2 dan US3.
- T021 setelah semua perubahan Rust dan Kotlin.
- T022 dan T023 setelah semua story.

## Parallel Execution Examples

- T002, T003, dan T004 bersama.
- T006 dan T012 bersama setelah fondasi.

## Implementation Strategy

MVP = US1. Lalu US2, lalu US3. Tiap story diakhiri ujinya sendiri sebelum lanjut.
