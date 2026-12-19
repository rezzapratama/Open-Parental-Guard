> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Tasks: Lokasi, Geofence, dan SOS

**Input**: Design documents from `specs/004-location-geofence-sos/`
**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/

**Tests**: Wajib untuk logika inti (konstitusi VI) dan untuk parsing/antrean Android serta wire dashboard.

**Organization**: Task dikelompokkan per user story agar tiap cerita dapat diuji sendiri.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Boleh paralel (berkas berbeda, tanpa dependensi)
- **[Story]**: US1, US2, US3
- Setiap task menyebut path berkas yang pasti

## Phase 1: Setup

- [X] T001 Buat kerangka modul `opg-core/src/location/` (`mod.rs`, `model.rs`) dan daftarkan `pub mod location;` di `opg-core/src/lib.rs`.

## Phase 2: Foundational (blocking)

- [X] T002 [P] Definisikan `Zone`, `LocationFix`, dan `LocationError` di `opg-core/src/location/model.rs` dengan validasi rentang dan uji unit.
- [X] T003 [P] Implementasikan `haversine_m` dan `zones_containing` di `opg-core/src/location/geo.rs` dengan uji unit.
- [X] T004 Ekspor tipe publik M5 dari `opg-core/src/location/mod.rs` dan `opg-core/src/lib.rs`; jalankan `cargo test` dan `cargo clippy` di `opg-core`.

## Phase 3: User Story 1 - Lokasi terlihat (P1) MVP

**Goal**: Orang tua melihat lokasi terakhir anak, waktu, dan status izin.
**Independent Test**: Kirim satu fix dari emulator, lihat di dashboard; cabut izin, lihat status.

- [X] T005 [P] [US1] Implementasikan `SamplingPolicy` (60 detik / 50 meter) di `opg-core/src/location/sampling.rs` dengan uji unit.
- [X] T006 [US1] Sesuaikan `android-agent/app/src/main/java/org/openparentalguard/agent/sync/LocationTracker.kt`: `minTime = 60_000`, `minDistance = 50f`, simpan waktu fix, dan tandai mock location sebagai `trusted = false`.
- [X] T007 [US1] Tambahkan izin `FOREGROUND_SERVICE_LOCATION` dan tipe layanan `location` di `android-agent/app/src/main/AndroidManifest.xml` serta `android-agent/app/src/main/java/org/openparentalguard/agent/service/SyncForegroundService.kt`.
- [X] T008 [US1] Kirim `location` dengan `trusted` dan `location_status` (`ok`/`no_permission`/`disabled`) di `android-agent/app/src/main/java/org/openparentalguard/agent/sync/SyncProtocol.kt` dan `SyncClient.kt`.
- [X] T009 [US1] Simpan sampel lokasi sebagai `RecordKind::Location` di `desktop-dashboard/src-tauri/src/sync.rs`: retensi 7 hari, `prune` eksplisit, dan cap daftar tampilan.
- [X] T010 [US1] Tampilkan lokasi terakhir, waktu, akurasi, dan status izin di `desktop-dashboard/src/main.ts`.
- [X] T011 [US1] Uji: dashboard menyimpan dan memangkas record lokasi; Android JVM menguji `trusted` dan `location_status` di body status.

## Phase 4: User Story 2 - Geofence (P2)

**Goal**: Zona bernama menghasilkan tepat satu peristiwa masuk/keluar per transisi, dievaluasi di ponsel.
**Independent Test**: Buat satu zona, kirim sampel luar-dalam-luar, lihat dua peristiwa berurutan.

- [X] T012 [P] [US2] Implementasikan `GeofenceEvaluator` di `opg-core/src/location/geofence.rs`: seed diam-diam, histeresis 25 meter, transisi per zona, state JSON, dan uji unit (termasuk zona bertumpuk dan zona dihapus).
- [X] T013 [US2] Kirim `zones` di `/rules` (`RulesResponse` di `desktop-dashboard/src-tauri/src/sync.rs`) dan parse di `android-agent/.../SyncProtocol.kt` serta cache di `RulesStore.kt`.
- [X] T014 [US2] Buat `android-agent/.../sync/GeofenceStore.kt` untuk state dan antrean peristiwa di SharedPreferences, mengikuti pola `KeywordAlerts.kt`.
- [X] T015 [US2] Evaluasi fix di `SyncClient.kt`, masukkan `geofence_events` ke body status, dan hapus antrean setelah push diterima.
- [X] T016 [US2] Terima `geofence_events` di `handle_status` (`sync.rs`), dedupe dengan kunci `(token, zone, entered, time)` dan cap, lalu pakai fallback evaluasi lama hanya bila kunci tidak ada.
- [X] T017 [US2] Uji: core histeresis dan seed; dashboard dedupe dan fallback agen lama; Android JVM parse zona dan round-trip state.

## Phase 5: User Story 3 - SOS (P3)

**Goal**: SOS sampai ke dashboard lewat data, atau SMS ke nomor darurat, dengan batas laju.
**Independent Test**: Tekan SOS dengan dashboard hidup, lalu dengan data mati dan nomor darurat terisi.

- [X] T018 [P] [US3] Implementasikan `SosLimiter` dan `sms_text` di `opg-core/src/location/sos.rs` dengan uji unit: tanpa koordinat dan maksimal 70 karakter.
- [X] T019 [US3] Tambahkan state `emergency_contact` di `sync.rs`, kirim di `/rules`, dan perintah Tauri `set_emergency_contact` di `desktop-dashboard/src-tauri/src/lib.rs`.
- [X] T020 [US3] Terima `sos` di `handle_status` (`sync.rs`), dedupe per `id`, simpan `sos-alerts.json` (maks 50), dan tambahkan perintah `dismiss_sos`.
- [X] T021 [US3] Tampilkan banner SOS dan input nomor darurat di `desktop-dashboard/src/main.ts`.
- [X] T022 [US3] Buat `android-agent/.../sync/SosSender.kt` dengan antrean JSON persisten, batas 60 detik, push data, dan cadangan `SmsManager`.
- [X] T023 [US3] Tambahkan izin `SEND_SMS` di manifest, tombol SOS dan permintaan izin runtime di `MainActivity.kt`, serta percobaan ulang di `SyncClient.kt`.
- [X] T024 [US3] Uji: core limiter dan teks SMS; dashboard dedupe SOS; Android JVM antrean gagal dipertahankan dan SOS ganda dibatasi.

## Phase 6: Polish & Cross-Cutting

- [X] T025 Regenerasi binding Kotlin ke `android-agent/app/src/main/java/uniffi/opg_core/opg_core.kt` dan tiga `libopg_core.so` sesuai `opg-core/README.md`.
- [X] T026 Jalankan gerbang penuh: `cargo fmt`/`clippy`/`test` untuk `opg-core` dan dashboard, Gradle JVM, dan uji instrumented di emulator.
- [X] T027 Jalankan skenario `quickstart.md` yang bisa otomatis, catat sisa manual, jalankan `graphify update .`, dan tulis handoff.

## Dependencies

- US1 sebelum US2: geofence memakai fix dan antrean status.
- US1 fix terakhir dipakai US3 untuk lokasi opsional pada SOS.
- T025 setelah semua perubahan Rust dan Kotlin selesai.
- T026 dan T027 setelah semua story.

## Parallel Execution Examples

- T002 dan T003 bersama.
- T005 (core), T006-T008 (Android), T009-T010 (dashboard) setelah T004.
- T012 dan T018 bersama setelah tipe inti ada.

## Implementation Strategy

MVP = US1 (P1). Lalu US2, lalu US3. Tiap story diakhiri dengan ujinya sendiri sebelum lanjut.
