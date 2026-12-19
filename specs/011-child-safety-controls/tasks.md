> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Tasks: Kontrol Keamanan Anak (011)

**Input**: Design documents from `specs/011-child-safety-controls/`

**Prerequisites**: plan.md, spec.md, research.md, data-model.md, contracts/ (core-api, filter-list, remote-session, sync-wire), quickstart.md

**Tests**: Konstitusi VI mewajibkan uji untuk logika inti. Setiap tugas logika inti menyertakan uji di `#[cfg(test)] mod tests` atau `android-agent/app/src/test/`.

**Organization**: Tugas dikelompokkan menurut user story. Setiap story berdiri sendiri dan punya kriteria uji.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Bisa paralel (berkas berbeda, tanpa dependensi pada tugas belum selesai)
- **[Story]**: US1 sampai US5
- Setiap tugas menyebut path yang tepat

## Path Conventions

- Logika inti: `opg-core/src/<modul>/`, transport: `opg-net/src/`
- Shim Android: `android-agent/app/src/main/java/org/openparentalguard/agent/`
- Dashboard: `desktop-dashboard/src/` dan `desktop-dashboard/src-tauri/src/`
- Dashboard iOS: `ios-agent/`

---

## Phase 1: Setup

**Purpose**: Memastikan baseline bersih sebelum perubahan.

- [x] T001 Jalankan gerbang baseline dan catat hasilnya: `cargo test --manifest-path opg-core/Cargo.toml`, `cargo test --manifest-path opg-net/Cargo.toml`, `./gradlew test` di `android-agent`, `npm run build` di `desktop-dashboard`. Simpan ringkasan di `memory/status.md`.
- [x] T002 Pastikan cabang `011-child-safety-controls` aktif dan `.specify/feature.json` menunjuk `specs/011-child-safety-controls` (lokal, tidak di-commit).

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Model data bersama yang dibutuhkan setiap story.

**⚠️ CRITICAL**: Tidak ada story yang bisa selesai sebelum fase ini.

- [x] T003 Tambah entitas dan varian `RecordKind` untuk `ParentDevice`, `ChildDevice`, `Pairing`, `ProtectionProfile`, `PolicyRule`, `FilterList`, `AppPolicy`, `UsageRecord`, `BlockedEvent`, `Alert`, `LocationSnapshot`, `Geofence`, `SOSEvent`, `NotificationRecord`, `CommunicationRecord`, `RemoteSession`, `ConsentRecord`, `RecoveryCode`, `DataUsageRecord`, `LocationHistory`, `KeywordRule`, `KeywordMatch`, `ChatEvidence`, dan `CallBlockRule` di `opg-core/src/storage/records.rs` dan `opg-core/src/storage/schema.rs`, dengan uji serialisasi.
- [x] T004 Tambah migrasi aditif dengan nilai bawaan aman di `opg-core/src/storage/migrate.rs`. Uji bahwa basis data versi lama tetap terbuka dan datanya utuh.
- [x] T005 Perluas jenis record, batas ukuran, dan semantik sinkronisasi di `opg-core/src/wire.rs` serta framing `opg-net/src/` sesuai `contracts/sync-wire.md`, dengan uji roundtrip dan uji batas.
- [x] T006 Tambah enum galat per domain baru (`PolicyError`, `WebFilterError`, `RemoteSessionError`, `MediaError`, `DetectError`) dengan `thiserror::Error` di modul masing-masing. Petakan galat yang menyeberang UniFFI dengan `uniffi::Error`, lalu perbarui binding di `opg-core/src/lib.rs`.
- [x] T007 Tambah record consent dan audit, lalu atur retensi bawaan 30 hari yang dapat diubah di `opg-core/src/storage/retention.rs` dan `opg-core/src/events/`, dengan uji pemangkasan retensi.

**Checkpoint**: Model data, migrasi, wire, dan retensi siap. Story dapat dimulai.

---

## Phase 3: User Story 1 - Pasang perlindungan dan saring konten (Priority: P1) 🎯 MVP

**Goal**: Pairing, kredensial orang tua, penyaringan porno/iklan, halaman blokir, dan perlindungan anti-bypass.

**Independent Test**: Pasangkan dua perangkat uji. Buka 20 domain porno uji dan 20 halaman beriklan dari 5 browser serta 5 aplikasi anak. Pastikan domain porno diblokir, iklan berkurang, konten utama tetap tampil, dan perlindungan tidak bisa dimatikan tanpa kredensial.

**Cakupan**: FR-001 sampai FR-018, FR-029, FR-038, FR-040, FR-042.

### Implementation

- [x] T008 [US1] Implementasikan pairing kode sekali pakai dengan kedaluwarsa 10 menit dan kepercayaan dua arah untuk beberapa perangkat anak di `opg-core/src/pairing.rs`, dengan uji kode kedaluwarsa, kode dipakai ulang, dan perangkat tak terpasang ditolak (FR-001, FR-002).
- [x] T009 [US1] Implementasikan kredensial orang tua dan kode pemulihan di `opg-core/src/session.rs` serta `opg-core/src/storage/`, dengan uji anak tidak dapat mengubah pengaturan dan pemulihan dari perangkat orang tua kedua (FR-003).
- [x] T010 [P] [US1] Sambungkan alur pairing di dashboard `desktop-dashboard/src/` dan di perangkat anak `android-agent/app/src/main/java/org/openparentalguard/agent/pairing/` lewat binding UniFFI, dengan uji JVM.
- [x] T011 [P] [US1] Tambah metadata kategori `adult` dan `ads` serta profil perlindungan bawaan di `opg-core/src/webfilter/model.rs`, `opg-core/src/webfilter/catalog.rs`, dan `opg-core/src/policy/`, dengan uji klasifikasi (FR-008, FR-009).
- [x] T012 [US1] Implementasikan impor daftar filter bertanda tangan, pemeriksaan kesegaran, dan sikap fail-closed saat daftar kosong di `opg-core/src/webfilter/filterlist.rs` sesuai `contracts/filter-list.md`, dengan uji daftar rusak ditolak dan tanpa daftar berarti blokir (FR-014, FR-015).
- [x] T013 [US1] Implementasikan intersepsi DNS/web di `android-agent/.../service/` (VpnService) yang memanggil keputusan `opg-core`, termasuk browser tertanam dan mode privat, dengan uji unit keputusan (FR-007).
- [x] T014 [US1] Buat halaman blokir Android yang menampilkan alasan kategori dan tombol permintaan pengecualian di `android-agent/.../service/` (FR-011).
- [x] T015 [US1] Implementasikan allowlist per aplikasi dan domain izin/blokir dari orang tua di `opg-core/src/policy/` dan kontrol dashboard `desktop-dashboard/src/`, dengan uji prioritas aturan (FR-009, FR-010).
- [x] T016 [US1] Implementasikan deteksi bypass (VPN lain, DNS privat, proxy, browser tersembunyi) di `opg-core/src/detect/` dan sambungkan alert di `android-agent/.../service/`, dengan uji sinyal per jenis bypass (FR-017).
- [x] T017 [US1] Tambah indikator perlindungan aplikasi, alert tamper (izin dicabut, aplikasi dihapus, perlindungan dimatikan), dan provisioning Device Owner di `android-agent/.../service/` serta dashboard (FR-004, FR-005).
- [x] T018 [US1] Pastikan kebijakan bertahan setelah reboot dan pulih tanpa kehilangan data setelah crash di `android-agent/.../service/` dengan uji pemuatan kebijakan dan `opg-core/src/storage/` (FR-038, FR-040).
- [x] T019 [US1] Buat halaman peringatan dan blokir yang accessible di `android-agent/app/src/main/java/org/openparentalguard/agent/service/` dan `android-agent/app/src/main/res/values/`: label pembaca layar, kontras memadai, dan bahasa Indonesia (FR-042), dengan uji Compose accessibility.
- [x] T020 [US1] Pastikan penyaringan tetap berjalan tanpa internet menggunakan daftar terakhir yang tersimpan di `opg-core/src/webfilter/` dan `android-agent/.../service/`, dengan uji mode offline (FR-015).
- [ ] T021 [US1] Jalankan uji integrasi dua perangkat dari Skenario 2 `quickstart.md`: 20 domain porno dan 20 halaman iklan di 5 browser serta 5 aplikasi. Catat hasil di `memory/status.md`.

**Checkpoint**: US1 berfungsi penuh. MVP dapat dirilis.

---

## Phase 4: User Story 2 - Atur aplikasi dan waktu layar (Priority: P2)

**Goal**: Blokir per aplikasi, batas harian, jadwal, peringatan, pengecualian sementara, dan unpair.

**Independent Test**: Tetapkan batas 30 menit untuk satu aplikasi. Pakai 25 menit → peringatan. Pakai 31 menit → aplikasi diblokir dengan halaman penjelasan. Reboot dan ubah zona waktu → hitungan tetap benar.

**Cakupan**: FR-018 sampai FR-024, FR-039, FR-043.

### Implementation

- [x] T022 [US2] Implementasikan `AppPolicy` izin/blokir per aplikasi di `opg-core/src/policy/` dan `opg-core/src/storage/`, dengan uji perubahan kebijakan berlaku untuk aplikasi baru dalam 60 detik (FR-018, FR-019).
- [x] T023 [US2] Implementasikan batas harian dan jadwal pemakaian di `opg-core/src/policy/`, dengan uji batas, jadwal lintas tengah malam, dan hari libur (FR-020).
- [x] T024 [US2] Implementasikan peringatan sebelum batas dan halaman blokir setelah batas atau jadwal berakhir di `android-agent/.../service/` dan `desktop-dashboard/src/` (FR-021, FR-022).
- [x] T025 [US2] Implementasikan pengecualian sementara oleh orang tua di `opg-core/src/policy/` dan kontrol dashboard, dengan uji pengecualian kedaluwarsa (FR-023).
- [x] T026 [US2] Buat penghitungan waktu tahan reboot, perubahan jam, dan perubahan zona waktu di `opg-core/src/policy/` dengan waktu monotonik dan uji batas jam (termasuk jam mundur) (FR-024).
- [x] T027 [US2] Cegah penghapusan aplikasi atau data tanpa kredensial orang tua (sejauh platform mengizinkan) dan implementasikan unpair berkredensial yang menghapus data lokal di `opg-core/src/session.rs` dan `android-agent/.../service/` (FR-039, FR-043).
- [x] T028 [US2] Tambah kontrol dashboard untuk daftar aplikasi, batas, jadwal, dan pengecualian di `desktop-dashboard/src/`, dengan uji komponen.

**Checkpoint**: US1 dan US2 berfungsi. Kontrol orang tua sehari-hari lengkap.

---

## Phase 5: User Story 3 - Lihat laporan dan sesuaikan aturan (Priority: P3)

**Goal**: Laporan pemakaian, jumlah blokir, alert, audit log, penggunaan data, ekspor, dan persetujuan pengecualian.

**Independent Test**: Setelah pemakaian, dashboard menampilkan pemakaian per aplikasi, blokir per kategori, dan status perangkat. Ekspor lalu hapus data. Audit log menampilkan perubahan kebijakan.

**Cakupan**: FR-010 sampai FR-012 (alur persetujuan), FR-025 sampai FR-028, FR-030, FR-031, FR-044, FR-055.

### Implementation

- [x] T029 [US3] Implementasikan agregasi pemakaian dan blokir per kategori di `opg-core/src/events/` dan `opg-core/src/storage/`. Jangan simpan URL lengkap secara bawaan (FR-025, FR-026), dengan uji tidak ada URL di record.
- [x] T030 [US3] Implementasikan persetujuan pengecualian oleh orang tua dengan kredensial dan batas waktu di `opg-core/src/policy/` dan dashboard, dengan uji pengecualian ditolak tanpa kredensial (FR-012).
- [x] T031 [US3] Implementasikan pengiriman alert cepat di jaringan lokal dan tampilan perangkat offline serta waktu sinkronisasi terakhir di `desktop-dashboard/src/` dan `android-agent/.../sync/` (FR-030, FR-031).
- [x] T032 [US3] Tampilkan audit log perubahan kebijakan yang terlihat orang tua di dashboard, dari record `opg-core/src/events/` (FR-044).
- [x] T033 [US3] Baca penggunaan data per aplikasi untuk seluler dan Wi-Fi di `android-agent/.../service/`, kirim sebagai `DataUsageRecord`, lalu tampilkan di dashboard (FR-055).
- [x] T034 [US3] Implementasikan konfigurasi retensi (bawaan 30 hari) serta ekspor dan hapus data anak di `opg-core/src/storage/` dan dashboard, dengan uji ekspor lengkap lalu hapus (FR-027, FR-028).
- [x] T035 [US3] Bangun halaman laporan dashboard: pemakaian per aplikasi, blokir per kategori, alert, dan data usage di `desktop-dashboard/src/`, dengan uji komponen.

**Checkpoint**: US1 sampai US3 berfungsi.

---

## Phase 6: User Story 4 - Lokasi, geofence, dan SOS (Priority: P4)

**Goal**: Lokasi terakhir, area aman, SOS, lokasi real-time, dan riwayat perjalanan 30 hari.

**Independent Test**: Aktifkan izin lokasi, buat geofence kecil, simulasi keluar → alert. Tekan SOS → lokasi dan waktu diterima. Cabut izin → dashboard menampilkan status izin hilang.

**Cakupan**: FR-032 sampai FR-036, FR-056, FR-057.

### Implementation

- [x] T036 [US4] Sambungkan izin lokasi eksplisit dan indikator sistem operasi, lalu kirim lokasi terakhir beserta waktu di `opg-core/src/location/` dan `android-agent/.../sync/` (FR-032, FR-033), dengan uji tanpa izin tidak ada lokasi.
- [x] T037 [US4] Implementasikan pembuatan geofence dan alert masuk/keluar di `opg-core/src/location/geofence.rs`, dengan uji perpindahan batas dan histeresis (FR-034).
- [x] T038 [US4] Implementasikan SOS lokal: tombol disengaja, kirim lokasi dan waktu, jalur cadangan, dan status pengiriman di `opg-core/src/location/sos.rs` serta UI anak (FR-035, FR-036), dengan uji tanpa koneksi.
- [x] T039 [US4] Implementasikan posisi real-time dengan latensi maksimal 60 detik selama izin aktif di `opg-core/src/location/sampling.rs` dan `opg-net/src/` (FR-056).
- [x] T040 [US4] Simpan riwayat perjalanan 30 hari dan sediakan penghapusan oleh orang tua di `opg-core/src/location/` dan dashboard (FR-057).
- [x] T041 [US4] Bangun peta dashboard: lokasi terakhir, status izin, geofence, dan riwayat di `desktop-dashboard/src/`, dengan uji komponen.

**Checkpoint**: US1 sampai US4 berfungsi.

---

## Phase 7: User Story 5 - Komunikasi dan akses jarak jauh (Priority: P5)

**Goal**: Metadata komunikasi, sesi remote dengan consent, mode senyap, kata kunci, bukti chat, dan blokir panggilan/SMS.

**Independent Test**: Minta sesi kamera, mikrofon, dan layar. Indikator OS tetap tampil. Sesi berakhir otomatis dan tercatat. Cabut izin → sesi berhenti. Blokir nomor spam → nomor darurat tetap lolos.

**Cakupan**: FR-004, FR-037, FR-045 sampai FR-054, FR-058 sampai FR-063.

### Implementation

- [ ] T042 [US5] Kumpulkan metadata notifikasi per aplikasi (dengan sakelar) dan metadata panggilan/SMS (nomor, waktu, durasi, jenis) di `android-agent/.../service/` dan `opg-core/src/events/`. Sembunyikan isi pesan secara bawaan. Tampilkan isi hanya setelah kredensial, lalu catat akses. Simpan lokal dan terenkripsi dengan retensi 30 hari (FR-045, FR-046, FR-047, FR-052), dengan uji akses tercatat.
- [x] T043 [US5] Implementasikan sesi remote kamera, mikrofon, dan layar dengan kredensial, batas waktu, berhenti otomatis, dan log sesi (waktu, jenis, durasi, hasil) di `opg-core/src/session.rs`, `opg-net/src/`, dan `android-agent/.../remote/` (folder baru), dengan uji sesi berakhir saat izin dicabut (FR-048, FR-049, FR-050).
- [x] T044 [US5] Tampilkan sesi aktif ke anak dalam mode normal dan pilih kamera depan/belakang selama sesi di dashboard serta `android-agent/.../remote/` (FR-051, FR-054).
- [x] T045 [US5] Implementasikan mode senyap dengan persetujuan wali yang tercatat dan dapat dicabut. Jangan sembunyikan indikator OS di `opg-core/src/storage/` dan `android-agent/.../service/`, dengan uji consent wajib (FR-004, FR-053).
- [x] T046 [US5] Implementasikan deteksi kata kunci lokal pada media sosial dan chat. Simpan hanya event kecocokan, bukan isi pesan, di `opg-core/src/detect/` dan `android-agent/.../detect/`, dengan uji isi tidak pernah keluar perangkat (FR-058, FR-060).
- [x] T047 [US5] Implementasikan tangkapan layar obrolan AI saat kata kunci cocok dan consent aktif di `opg-core/src/media/mod.rs` dan `opg-core/src/storage/`. Enkripsi bukti, batasi retensi 30 hari, dan sediakan penghapusan (FR-059), dengan uji tanpa consent tidak ada tangkapan.
- [x] T048 [US5] Implementasikan blokir panggilan/SMS dari nomor tak dikenal atau spam, pengecualian nomor darurat yang selalu lolos, dan visibilitas upaya blokir ke anak serta orang tua di `opg-core/src/policy/` dan `android-agent/.../service/CallGuardService.kt` (FR-061, FR-062, FR-063), dengan uji nomor darurat tidak pernah diblokir.

**Checkpoint**: Seluruh story berfungsi.

---

## Phase 8: Polish & Cross-Cutting Concerns

**Purpose**: Hardening, privasi, performa, dan dokumentasi.

- [ ] T049 [P] Uji anggaran baterai dan kinerja (FR-041) pada perangkat uji. Catat hasil di `memory/status.md`.
- [x] T050 [P] Uji kebocoran privasi pada `opg-net/src/` dan `opg-core/src/webfilter/`: tidak ada URL, isi pesan, atau data lokasi yang keluar perangkat. Periksa tangkapan jaringan untuk FR-013, FR-026, FR-029, FR-037, dan FR-060.
- [ ] T051 Jalankan seluruh Skenario 1 sampai 12 di `specs/011-child-safety-controls/quickstart.md` pada dua perangkat.
- [x] T052 [P] Perbarui dokumentasi rilis dan `memory/status.md`. Catat batasan platform (Device Owner, Call Screening, Family Controls) dan hasil akhir.

---

## Dependencies & Execution Order

### Phase Dependencies

- **Phase 1 (Setup)**: Tanpa dependensi. Selesaikan dulu.
- **Phase 2 (Foundational)**: Menunggu Phase 1. Memblokir semua story.
- **Phase 3 (US1)**: Menunggu Phase 2.
- **Phase 4 (US2)**: Menunggu Phase 2. Bisa jalan paralel dengan US1, tetapi berbagi `policy/` dan `storage/` sehingga sebaiknya setelah US1 untuk menghindari konflik berkas.
- **Phase 5 (US3)**: Menunggu US1 dan US2 untuk data laporan yang lengkap.
- **Phase 6 (US4)**: Menunggu Phase 2. Mandiri dari US2 dan US3.
- **Phase 7 (US5)**: Menunggu US1 untuk sesi dan kredensial.
- **Phase 8 (Polish)**: Menunggu semua story.

### Within Each Story

- Model lalu layanan lalu UI lalu integrasi.
- Tugas pada berkas yang sama dijalankan berurutan.

### Parallel Opportunities

- T010 dan T011 bisa paralel setelah T008 dan T009.
- T049 dan T050 bisa paralel setelah semua story.
- T052 bisa paralel dengan T051.

---

## Parallel Example

```bash
# Setelah Phase 2:
Task: "T010 [US1] Pairing UI dashboard + Android"
Task: "T011 [US1] Kategori adult/ads di webfilter"

# Setelah semua story:
Task: "T049 Uji anggaran baterai"
Task: "T050 Uji kebocoran privasi"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Selesaikan Phase 1 dan Phase 2.
2. Selesaikan US1 (T008 sampai T021).
3. **STOP dan VALIDASI**: uji dua perangkat Skenario 2 `quickstart.md`.

### Incremental Delivery

1. US1 → rilis perlindungan dasar.
2. US2 → kontrol waktu layar.
3. US3 → laporan.
4. US4 → lokasi dan SOS.
5. US5 → komunikasi dan remote access.
6. Polish.

---

## Notes

- Jangan jalankan `cargo` bersamaan dengan uji JVM (lihat `memory/FACTS.md`).
- Device Owner hanya bisa diuji pada perangkat uji tanpa akun Google.
- Sesi remote dan mode senyap wajib menampilkan indikator sistem operasi. Jangan pernah mencoba menyembunyikannya.
- Jangan tambah dependensi baru tanpa alasan lifecycle yang jelas.
