---
description: "Task list untuk Mesin Kebijakan M2 dan Penegakan Android"
---

> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Tasks: Mesin Kebijakan M2 dan Penegakan Android

**Input**: Design documents from `/specs/002-m2-policy-engine/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Uji disertakan karena plan R12 dan gerbang CI mewajibkannya. Setiap tugas implementasi menulis kasus uji inline lebih dulu dan memastikan kasus itu gagal. Tugas uji terpisah adalah suite tambahan yang juga ditulis sebelum integrasi.

**Organization**: Tugas dikelompokkan per user story agar setiap cerita dapat diimplementasikan dan diuji sendiri.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Dapat berjalan paralel (file berbeda, tanpa dependensi).
- **[Story]**: US1, US2, US3, atau US4.
- Setiap tugas menyebut path file persis.

## Path Conventions

Repositori multi-bagian: `opg-core/`, `android-agent/`, `desktop-dashboard/`.

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Menyiapkan dependensi dan kerangka modul kebijakan.

- [x] T001 Tambah dependensi `serde`, `serde_json`, `unicode-normalization`, dan `unicode-script` di `opg-core/Cargo.toml`, lalu perbarui `opg-core/Cargo.lock`.
- [x] T002 Buat `opg-core/src/policy/mod.rs` dengan submodul `model`, `parse`, `matcher`, dan `decision`; daftarkan `pub mod policy;` di `opg-core/src/lib.rs`.
- [x] T003 Pastikan `cargo fmt --manifest-path opg-core/Cargo.toml --all -- --check` dan `cargo clippy --manifest-path opg-core/Cargo.toml --all-targets -- -D warnings` bersih pada kerangka modul.

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Tipe, parser ketat, dan objek mesin yang dipakai semua user story.

**⚠️ CRITICAL**: Tidak ada user story yang boleh mulai sebelum fase ini selesai.

- [x] T004 Definisikan record dan enum kebijakan beserta `Default` di `opg-core/src/policy/model.rs`: `FamilyRules`, `CallRules`, `Capabilities`, `DowntimeSchedule`, `Weekday`, `AppDecision`, `AppAction`, `DecisionReason`, `DomainDecision`, `CallDecision`, `CallReason`, dan `EnforcementFailure`.
- [x] T005 Definisikan `PolicyError` dengan `thiserror` dan varian `MalformedJson`, `InvalidShape`, `InvalidValue`, dan `InvalidSchedule` di `opg-core/src/policy/model.rs`.
- [x] T006 Implementasikan `validate_downtime` di `opg-core/src/policy/parse.rs`: `start_minute` dan `end_minute` 0 sampai 1439, dan `start_minute != end_minute`, lengkap dengan uji inline.
- [x] T007 Implementasikan `parse_rules_json` ketat di `opg-core/src/policy/parse.rs`: akar objek, minimal satu dari delapan kunci dikenal, tipe field benar, angka negatif atau pecahan ditolak, field hilang memakai nilai bawaan, dan kunci asing diabaikan.
- [x] T008 Implementasikan `PolicyEngine` di `opg-core/src/policy/mod.rs` dengan `Mutex<State>`, metode `new`, `replace_rules_json`, `clear`, dan `rules`; payload tidak valid tidak boleh mengubah snapshot.
- [x] T009 Ekspor UniFFI untuk semua record, enum, `PolicyError`, `parse_rules_json`, `validate_downtime`, dan `PolicyEngine` di `opg-core/src/lib.rs`.
- [x] T010 Lengkapi uji fondasi di modul `#[cfg(test)]` `opg-core/src/policy/parse.rs` dan `mod.rs`: payload lama valid, objek tanpa kunci dikenal ditolak, nilai negatif ditolak, tipe salah ditolak, jadwal tidak valid ditolak, dan aturan lama tetap utuh setelah penolakan.

**Checkpoint**: Fondasi siap. Semua user story dapat mulai.

---

## Phase 3: User Story 1 - Aturan orang tua diputuskan sama di semua platform (Priority: P1) 🎯 MVP

**Goal**: Satu mesin Rust memutuskan blokir aplikasi, batas waktu, domain, panggilan, dan kata kunci dengan perilaku sama seperti Android saat ini.

**Independent Test**: Beri satu set aturan dan masukan yang sama ke mesin. Bandingkan keputusan dengan perilaku Android lama pada semua kasus uji.

- [x] T011 [US1] Tulis suite paritas Rust dari kasus relevan `CallPolicyTest.kt`, `ProtocolTest.kt`, `KeywordTest.kt`, dan `EnforcementTest.kt` di modul `#[cfg(test)]` `opg-core/src/policy/matcher.rs` dan `decision.rs`; pakai stub API bila perlu dan pastikan suite gagal.
- [x] T012 [US1] Implementasikan ekstraksi host dan pencocokan domain dari `DomainMatcher.kt` di `opg-core/src/policy/matcher.rs` sampai uji domain lulus.
- [x] T013 [US1] Implementasikan pencocokan nomor panggilan dari `CallPolicy.kt` di `opg-core/src/policy/matcher.rs` sampai uji panggilan lulus.
- [x] T014 [US1] Implementasikan normalisasi dan pencocokan kata kunci dari `KeywordMatcher.kt` di `opg-core/src/policy/matcher.rs` sampai uji kata kunci lulus.
- [x] T015 [US1] Implementasikan `decide_app` untuk blokir paket dan batas waktu, serta metode `check_domain`, `should_reject_call`, dan `find_keywords` di `opg-core/src/policy/decision.rs` dan `opg-core/src/policy/mod.rs` sampai seluruh suite paritas Rust lulus.
- [x] T016 [US1] Tulis uji paritas JVM Android di `android-agent/app/src/test/java/org/openparentalguard/agent/PolicyParityTest.kt` terhadap binding mesin, lalu pastikan uji gagal sebelum adaptor ditulis.
- [x] T017 [US1] Ubah `android-agent/app/src/main/java/org/openparentalguard/agent/sync/RulesStore.kt` agar memegang `PolicyEngine` sebagai satu-satunya sumber aturan.
- [x] T018 [US1] Ubah `AppMonitorAccessibilityService.kt`, `CallGuardService.kt`, dan `SmsKeywordScanner.kt` agar memakai keputusan mesin; pindahkan sisa logika Device Owner ke `DeviceOwnerTier.kt`; hapus `CallPolicy.kt`, `DomainMatcher.kt`, `KeywordMatcher.kt`, dan `Enforcement.kt`; jalankan `PolicyParityTest`.

**Checkpoint**: US1 selesai dan dapat divalidasi sendiri sebagai MVP.

---

## Phase 4: User Story 2 - Jadwal downtime ditegakkan (Priority: P2)

**Goal**: Jadwal jam orang tua menutup aplikasi yang tidak selalu-diizinkan, termasuk rentang lewat tengah malam, tanpa terbuka oleh jam mundur.

**Independent Test**: Tetapkan jadwal, ubah jam perangkat ke dalam dan ke luar rentang, lalu buka aplikasi. Periksa keputusan mesin dan aksi penutupan.

- [x] T019 [US2] Tulis uji downtime Rust di modul `#[cfg(test)]` `opg-core/src/policy/decision.rs` dan `mod.rs`: batas mulai dan selesai, semua kombinasi hari, lewat tengah malam, irisan, selalu-diizinkan, dan latch jam mundur (SC-005); pastikan uji gagal.
- [x] T020 [US2] Implementasikan pencarian jadwal downtime di `opg-core/src/policy/decision.rs`: rentang normal, rentang lewat tengah malam dengan hari mulai, `[start, end)`, dan irisan dihitung satu blokir.
- [x] T021 [US2] Tambahkan presedensi `always_allowed` di `decide_app` pada `opg-core/src/policy/decision.rs`; selalu-diizinkan hanya mengecualikan downtime.
- [x] T022 [US2] Tambahkan latch `until_elapsed_ms` ke `State` `PolicyEngine` di `opg-core/src/policy/mod.rs`; isi saat downtime aktif, hapus saat `monotonic_ms` lewat atau aturan diganti, sampai uji latch lulus.
- [x] T023 [US2] Tulis uji kontrak desktop di `desktop-dashboard/src-tauri/src/sync.rs` dan `lib.rs`: JSON `/rules` delapan kunci berurutan, validasi jadwal, dan simpan perintah baru; pastikan uji gagal.
- [x] T024 [US2] Tambah `downtime` dan `always_allowed` ke `SyncState`, pemuatan `downtime.json` dan `always-allowed.json`, serta `RulesResponse` di `desktop-dashboard/src-tauri/src/sync.rs`.
- [x] T025 [US2] Tambah perintah `get_downtime`, `set_downtime`, `get_always_allowed`, dan `set_always_allowed` dengan validasi `opg_core::policy` di `desktop-dashboard/src-tauri/src/lib.rs`.
- [x] T026 [US2] Tambah panel dashboard untuk jam, hari, status aktif, dan daftar selalu-diizinkan di `desktop-dashboard/src/main.ts` dan `desktop-dashboard/index.html`.
- [x] T027 [US2] Tulis uji JVM Android untuk cache lama tanpa field baru dan payload downtime baru di `android-agent/app/src/test/java/org/openparentalguard/agent/ProtocolTest.kt`; pastikan uji gagal.
- [x] T028 [US2] Kirim `local_minute`, `weekday`, dan `monotonic_ms` dari `AppMonitorAccessibilityService.kt` dan `DeviceOwnerTier.kt` ke mesin, lalu tangani alasan downtime pada penutupan dan penangguhan sampai uji JVM lulus.

**Checkpoint**: US2 selesai. Jadwal ditegakkan di mesin dan dapat ditulis dari dashboard.

---

## Phase 5: User Story 3 - Perubahan aturan berlaku tanpa mulai ulang (Priority: P2)

**Goal**: Aturan baru dari dashboard langsung berlaku. Payload rusak tidak mengganti aturan baik terakhir. Cache tetap dipakai saat luring.

**Independent Test**: Kirim aturan baru saat aplikasi berjalan, periksa keputusan berubah tanpa restart, lalu kirim payload rusak dan periksa aturan lama bertahan.

- [x] T029 [US3] Tulis uji JVM Android di `android-agent/app/src/test/java/org/openparentalguard/agent/RulesStoreTest.kt` untuk aturan baru berlaku tanpa restart, cache lama tetap dimuat, dan payload rusak mempertahankan aturan lama (SC-003, SC-004); pastikan uji gagal.
- [x] T030 [US3] Ubah `SyncClient.applyRules` di `android-agent/app/src/main/java/org/openparentalguard/agent/sync/SyncClient.kt` agar memanggil `replace_rules_json`, menulis cache hanya setelah sukses, dan memanggil `clear()` pada alur `unpairedByParent`.
- [x] T031 [US3] Ubah `RulesStore.kt` agar memuat cache saat proses mulai lewat parser mesin; cache rusak diabaikan dengan peringatan, sampai uji `RulesStoreTest` lulus.

**Checkpoint**: US3 selesai. Sinkronisasi dapat mengganti kebijakan secara atomik.

---

## Phase 6: User Story 4 - Aksi penegakan tetap bekerja saat gagal (Priority: P3)

**Goal**: Kegagalan penegakan tidak mengunci anak dan terlihat oleh orang tua di dashboard.

**Independent Test**: Matikan izin atau kemampuan penegakan satu per satu. Periksa aplikasi tetap dapat dipakai dan kegagalan tercatat.

- [x] T032 [US4] Tulis uji status di `desktop-dashboard/src-tauri/src/sync.rs` (payload lama tanpa field, duplikasi dibuang, batas 50) dan uji `statusBody` di `android-agent/app/src/test/java/org/openparentalguard/agent/ProtocolTest.kt`; pastikan uji gagal.
- [x] T033 [P] [US4] Tambah `enforcement_failures` ke `statusBody` di `android-agent/app/src/main/java/org/openparentalguard/agent/sync/SyncProtocol.kt`, terurut menurut `code` lalu `package`.
- [x] T034 [US4] Tambah `EnforcementFailure`, field aditif `StatusRequest` dan `DeviceStatus`, deduplikasi `(code, package)`, dan batas 50 entri di `desktop-dashboard/src-tauri/src/sync.rs`.
- [x] T035 [US4] Kembalikan paket gagal dari `DeviceOwnerTier.enforce`; catat `home_failed` dan `accessibility_off` di `AppMonitorAccessibilityService.kt`; catat `rules_rejected` di `SyncClient.kt` dan tetap push status setelah aturan ditolak.
- [x] T036 [US4] Tampilkan daftar kegagalan penegakan dari `DeviceStatus` di `describeStatus` pada `desktop-dashboard/src/main.ts`.
- [ ] T037 [US4] Lakukan uji manual di emulator: aksesibilitas mati, penangguhan Device Owner gagal, lalu tambah batas waktu dan buka aplikasi lagi tanpa pairing ulang.

**Checkpoint**: US4 selesai. Kegagalan aman dan terlihat.

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Binding, artefak native, gerbang penuh, dan validasi quickstart.

- [x] T038 Regenerasi binding Kotlin ke `android-agent/app/src/main/java/uniffi/opg_core/opg_core.kt` dengan `uniffi-bindgen` sesuai `opg-core/README.md`.
- [x] T039 Bangun `libopg_core.so` untuk `armeabi-v7a`, `arm64-v8a`, dan `x86_64`, lalu komit ke `android-agent/app/src/main/jniLibs/<abi>/`.
- [x] T040 Jalankan gerbang Rust penuh: fmt, clippy `-D warnings`, dan `cargo test` untuk `opg-core` dan `desktop-dashboard/src-tauri`.
- [x] T041 [P] Ukur SC-002 dengan uji batas waktu atau benchmark ringan pada `decide_app`; catat hasil dan metode di `quickstart.md`.
- [x] T042 [P] Jalankan `./gradlew :app:testDebugUnitTest` dari `android-agent/`.
- [x] T043 Jalankan `./gradlew :app:connectedDebugAndroidTest` pada emulator `Medium_Phone_API_37.0`.
- [ ] T044 Jalankan seluruh skenario manual di `specs/002-m2-policy-engine/quickstart.md` pada dashboard dan emulator.
- [x] T045 Perbarui `opg-core/README.md` untuk batas build `.so` manual dan catatan latch, lalu periksa advisory dependensi baru dengan `cargo audit`.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: Tanpa dependensi.
- **Foundational (Phase 2)**: Tergantung Setup; memblokir semua user story.
- **User Stories (Phase 3+)**: Mulai setelah Foundational. Urutan disarankan US1 → US2 → US3 → US4.
- **Polish (Phase 7)**: Tergantung semua user story yang dipilih.

### User Story Dependencies

- **US1 (P1)**: Tanpa dependensi setelah Foundational. MVP.
- **US2 (P2)**: Dapat mulai setelah Foundational; integrasi `decide_app` memakai hasil US1.
- **US3 (P2)**: Dapat mulai setelah Foundational; tidak tergantung US2.
- **US4 (P3)**: Dapat mulai setelah Foundational; laporan `rules_rejected` berhubungan dengan US3.

### Within Each User Story

- Tugas uji dikerjakan lebih dulu dan harus gagal sebelum implementasi.
- Model dan parser sebelum keputusan.
- Matcher sebelum `decide_app`.
- Setiap cerita selesai sebelum pindah prioritas.

### Parallel Opportunities

- T024 (desktop) dapat berjalan paralel dengan T019-T022 (mesin downtime) setelah US1.
- T033 (Android) dan T034 (desktop) berbeda bagian repo dan dapat berjalan paralel.
- T041 dan T042 berbeda alat dan dapat berjalan paralel. T043 berjalan setelah T042.

---

## Parallel Example: User Story 2

```bash
# Mesin downtime sementara dashboard menyiapkan penyimpanan:
Task: "T019 Tulis uji downtime Rust di opg-core/src/policy/decision.rs"
Task: "T024 Tambah downtime dan always_allowed ke desktop-dashboard/src-tauri/src/sync.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1)

1. Selesaikan Phase 1 dan Phase 2.
2. Selesaikan US1.
3. Jalankan uji paritas Rust dan JVM.
4. Hentikan dan validasi sebelum menambah fitur baru.

### Incremental Delivery

1. Setup + Foundational → fondasi siap.
2. US1 → paritas tercapai.
3. US2 → downtime dan dashboard.
4. US3 → sinkronisasi atomik.
5. US4 → laporan kegagalan.
6. Polish → binding, `.so`, dan validasi penuh.

---

## Notes

- [P] hanya berlaku untuk file berbeda tanpa dependensi.
- Jangan mengomit `.claude/`, `.enola/`, `.specify/`, `AGENTS.md`, `CLAUDE.md`, `GEMINI.md`, `graphify-out/`, `memory/`, `opg-cli/`, atau `research/`.
- Regenerasi binding dan `.so` masuk ke PR yang sama dengan perubahan Rust.
- Commit setelah setiap grup logis.
