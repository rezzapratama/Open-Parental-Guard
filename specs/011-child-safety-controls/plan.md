> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Implementation Plan: Kontrol Keamanan Anak

**Branch**: `011-child-safety-controls` | **Date**: 2026-12-18 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/011-child-safety-controls/spec.md`

## Summary

011 menyatukan paritas parental control, filter porno dan iklan, serta perlindungan perangkat anak Android. Pekerjaan inti memperluas `opg-core` untuk kategori filter, kebijakan aplikasi/waktu, laporan, penggunaan data, metadata komunikasi, kata kunci, blokir panggilan/SMS, dan aturan sesi. `opg-net` menangani sesi remote lewat jaringan pengguna. `android-agent` menegakkan kebijakan dengan `VpnService`, `AccessibilityService`, `UsageStatsManager`, `NetworkStatsManager`, `DevicePolicyManager`, `MediaProjection`, `CallScreeningService`, dan peran SMS bawaan. `desktop-dashboard` menjadi dashboard orang tua. Tidak ada server pengembang. Mode senyap hanya menyembunyikan indikator aplikasi; indikator sistem operasi tetap terlihat dan semua akses diaudit.

## Technical Context

**Language/Version**: Rust 2021 (`opg-core`, `opg-net`), Kotlin dengan Android SDK 35 dan JDK 17 (`android-agent`), TypeScript + Tauri v2 (`desktop-dashboard`), Swift (`ios-agent` untuk dashboard orang tua).

**Primary Dependencies**: `opg-core` (rusqlite, serde, UniFFI, crypto yang ada), `opg-net` (mdns-sd, transport yang ada), `remote/tsnetshim` untuk remote lewat jaringan pengguna, Android `VpnService`, `AccessibilityService`, `UsageStatsManager`, `NetworkStatsManager`, `DevicePolicyManager`, `NotificationListenerService`, `MediaProjection`, CameraX/Camera2, `AudioRecord`, `CallScreeningService`, `SmsManager`/peran SMS bawaan, Tauri.

**Storage**: SQLite terenkripsi di `opg-core::storage` untuk kebijakan, laporan, event, penggunaan data, riwayat lokasi, metadata komunikasi, kata kunci, bukti obrolan AI, aturan blokir panggilan/SMS, dan sesi remote. Daftar filter di `opg-core::webfilter`. Tangkapan layar bukti obrolan disimpan terenkripsi. Retensi bawaan 30 hari. Ekspor dan hapus memakai `storage/export.rs` dan `storage/retention.rs`. Tanpa cloud.

**Testing**: `cargo test`, `cargo fmt --check`, dan `cargo clippy --all-targets -- -D warnings` per crate Rust. Gradle unit test dan instrumented test untuk Android. Uji dua perangkat untuk pairing, filter, tamper, remote, geofence, SOS, data usage, dan blokir panggilan/SMS. `npm run build` untuk dashboard. Uji manual emulator untuk `VpnService`, `MediaProjection`, `CallScreeningService`, dan izin sistem.

**Target Platform**: Perangkat anak Android (`minSdk 26`, `targetSdk 35`). Dashboard orang tua di desktop (macOS, Windows, Linux), Android, dan iOS.

**Project Type**: Rust core library + Android child agent + desktop/iOS parent dashboard.

**Performance Goals**: Pairing di bawah 3 menit. Keputusan filter p95 di bawah 5 ms. Dampak baterai maksimal 5% per 24 jam. Sesi remote mulai di bawah 10 detik. Alert geofence di bawah 30 detik. SOS di bawah 2 menit termasuk jalur cadangan. Pemblokiran iklan minimal 80%. Laporan penggunaan data berbeda maksimal 5% dari penghitung OS. Lokasi real-time tampil dengan latensi maksimal 60 detik.

**Constraints**: Offline-capable. Tanpa server pengembang. Enkripsi end-to-end untuk data antarperangkat. Tanpa root. Tanpa menyembunyikan indikator sistem operasi. Tanpa rahasia atau path lokal di repo. Kompatibel dengan wire agen yang ada. Nomor darurat tidak pernah diblokir. Tangkapan layar obrolan AI hanya setelah consent. Retensi 30 hari dan dapat dihapus.

**Scale/Scope**: Satu keluarga dengan maksimal 10 perangkat. Sekitar 1 juta domain filter. Retensi 30 hari. 5 user story, 63 functional requirement, dan 21 success criteria.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Inti Bersama, Shim Tipis**: PASS. Pencocokan filter, kebijakan, hitungan waktu, laporan data usage, aturan kata kunci, keputusan blokir panggilan/SMS, retensi, dan aturan sesi berada di `opg-core`. `opg-net` menangani transport. Shim Android hanya API sistem operasi.
- **II. Tanpa Server Developer**: PASS. Remote memakai jaringan milik pengguna melalui `opg-net` dan `remote/tsnetshim`. Tidak ada relay pengembang.
- **III. Local-First**: PASS. Semua data tetap di perangkat yang dipasangkan. Ekspor dan hapus bersifat lokal.
- **IV. Enkripsi End-to-End**: PASS. Pairing SPAKE2, X25519, dan ChaCha20-Poly1305 yang ada dipakai ulang. Tangkapan layar bukti dan data sensitif disimpan terenkripsi.
- **V. Terbuka dan Dapat Diaudit**: PASS. Keputusan desain dicatat di `specs/011-child-safety-controls/` dan `docs/`.
- **VI. Test-First untuk Logika Inti**: PASS. Setiap aturan inti mendapat unit test Rust sebelum implementasi. Gerbang clippy memakai `--all-targets`.
- **VII. Tanpa Rahasia di Repositori (NON-NEGOTIABLE)**: PASS. Plan, spec, dan artefak tidak memuat kredensial, token, API key, atau path lokal sensitif.
- **VIII. Kode Rapi dan Modular**: PASS. Modul baru mengikuti batas yang ada: `opg-core::webfilter`, `policy`, `storage`, `location`, `events`, `detect`, `media`, `session`.
- **IX. Penanganan Galat Konsisten**: PASS. Galat memakai tipe error yang ada dan pesan tanpa data sensitif.
- **X. Kompatibilitas Terjaga**: PASS. Perubahan wire bersifat aditif. Record baru memakai envelope dan autentikasi yang sama.
- **XI. Arsitektur Beku Tanpa Persetujuan**: PASS. Arsitektur dasar tidak berubah. Pekerjaan memperluas modul yang ada tanpa server, akun cloud, atau perubahan batas crate.

## Project Structure

### Documentation (this feature)

```text
specs/011-child-safety-controls/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── core-api.md
│   ├── filter-list.md
│   ├── remote-session.md
│   └── sync-wire.md
├── checklists/
│   └── requirements.md
└── tasks.md             # /speckit-tasks, bukan plan
```

### Source Code (repository root)

```text
opg-core/
└── src/
    ├── policy/            # aturan aplikasi, waktu, kategori, prioritas, blokir panggilan/SMS
    ├── webfilter/         # kategori porno/iklan, daftar filter, riwayat
    ├── storage/           # record, retensi, ekspor, audit log
    ├── location/          # geofence, SOS, riwayat perjalanan
    ├── events/            # event kebijakan, metadata notifikasi, laporan
    ├── detect/            # sinyal tamper dan bypass, kata kunci
    └── media/             # bukti obrolan terenkripsi

opg-net/
└── src/                   # transport, pairing, media, sesi remote

android-agent/app/src/main/java/org/openparentalguard/agent/
├── service/               # VPN, accessibility, admin, call screening, notifikasi, sync
├── detect/                # klasifikasi gambar
├── pairing/               # pairing E2E
├── sync/                  # aturan, consent, remote, lokasi, SOS, laporan
└── remote/                # kamera, mikrofon, layar (folder baru)

desktop-dashboard/
├── src/                   # dashboard orang tua
└── src-tauri/src/         # perintah Tauri dan sinkronisasi

ios-agent/                 # dashboard orang tua iOS
remote/tsnetshim/          # transport jaringan pengguna
```

**Structure Decision**: Struktur multi-proyek yang sudah ada dipertahankan. Logika lintas platform masuk ke `opg-core` dan `opg-net`. Penegakan khusus Android masuk ke `android-agent`. Dashboard orang tua tetap di `desktop-dashboard` dan `ios-agent`.

### Klasifikasi Bagian Kode

| Bagian | Status | Pekerjaan |
|--------|--------|-----------|
| `opg-core::policy` (model, parse, matcher, decision) | Dipertahankan | Tambah tipe aturan untuk blokir panggilan/SMS dan pengecualian nomor darurat. |
| `opg-core::webfilter` (model, catalog, filterlist, dns, history) | Dipertahankan | Tambah metadata kategori dan penegakan daftar yang ada. |
| `opg-core::storage` (records, schema, crypto, export, retention, migrate) | Dirapikan ulang | Tambah `RecordKind` baru dan migrasi aditif. Pertahankan enkripsi dan retensi. |
| `opg-core::location` (model, geofence, sos) | Dipertahankan | Tambah model riwayat perjalanan dan titik real-time. |
| `opg-core::events` (metadata notifikasi/SMS) | Dipertahankan | Tambah record penggunaan data dan laporan kata kunci tanpa isi pesan. |
| `opg-core::media` | Dipertahankan | Simpan bukti obrolan terenkripsi dengan retensi 30 hari. |
| `opg-core::session` | Dipertahankan | Tambah `camera_facing` dan validasi durasi. |
| `opg-net` (discovery, mdns, tcp, media) | Dipertahankan | Sambungkan streaming kamera depan/belakang dan stream lokasi real-time. |
| `android-agent/service/CallGuardService.kt` | Dirapikan ulang | Tambah keputusan blokir dari `opg-core`, pengecualian darurat, dan audit. |
| `android-agent/service/WebFilterService.kt`, `AppMonitorAccessibilityService.kt`, `SyncForegroundService.kt`, `GuardNotificationListenerService.kt` | Dipertahankan | Sambungkan record dan laporan baru. |
| `android-agent/sync/SmsKeywordScanner.kt`, `KeywordAlerts.kt` | Dirapikan ulang | Tambah deteksi media sosial/chat, pemicu tangkapan layar obrolan AI, dan retensi. |
| `android-agent/sync/UsageStatsReader.kt`, `UsageLedger.kt`, `CommsReader.kt` | Dipertahankan | Tambah pembaca penggunaan data seluler/Wi-Fi per aplikasi. |
| `android-agent/sync/RemoteNode.kt`, `RemoteSupervisor.kt` | Dipertahankan | Tambah pilihan kamera dan session record. |
| `android-agent/remote/` (kamera, mikrofon, layar) | Dibangun dari awal | Implementasi sesi remote dengan indikator OS, batas waktu, dan audit. |
| `android-agent/sync/LocationTracker.kt`, `SosSender.kt` | Dipertahankan | Tambah riwayat perjalanan 30 hari dan frekuensi real-time. |
| `desktop-dashboard` | Dirapikan ulang | Tambah tampilan penggunaan data, lokasi real-time, riwayat perjalanan, kata kunci, bukti chat, dan aturan blokir panggilan/SMS. |

## Phases

- **Phase 0**: Selesaikan research untuk penegakan filter, bypass, Device Owner, remote, mode senyap, privasi komunikasi, penggunaan data, riwayat lokasi, deteksi kata kunci, dan blokir panggilan/SMS.
- **Phase 1**: Perluas model filter, kebijakan, dan record di `opg-core`, termasuk kategori iklan/porno, aturan aplikasi/waktu, penggunaan data, riwayat perjalanan, kata kunci, bukti chat, dan aturan blokir panggilan/SMS.
- **Phase 2**: Tegakkan filter dan waktu layar di Android. Tambahkan halaman blokir dan deteksi bypass.
- **Phase 3**: Tambahkan laporan, penggunaan data, audit log, metadata komunikasi, status perangkat, dan deteksi kata kunci lokal.
- **Phase 4**: Sambungkan geofence, SOS, lokasi real-time, dan riwayat perjalanan ke dashboard dengan modul lokasi yang ada.
- **Phase 5**: Tambahkan sesi remote dengan pilihan kamera depan/belakang, mode senyap dengan consent, tangkapan layar obrolan AI dengan consent, pemulihan kredensial, dan blokir panggilan/SMS dengan pengecualian darurat.
- **Phase 6**: Hardening, uji dua perangkat, uji kebocoran, uji darurat, dan dokumentasi rilis.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Mode senyap menyembunyikan indikator aplikasi | Wali memintanya. Indikator sistem operasi tetap terlihat dan setiap akses diaudit. | Indikator penuh ditolak oleh pengguna. Menyembunyikan indikator OS juga tidak diizinkan dan tidak mungkin secara sah. |
| Paritas penuh mencakup metadata komunikasi, blokir panggilan/SMS, dan sesi remote | Diminta eksplisit oleh pengguna untuk v1. | Cakupan core yang lebih sempit ditolak saat klarifikasi. |
| Remote membutuhkan jaringan pengguna di luar LAN | Konstitusi melarang server pengembang. | Relay cloud pengembang melanggar Prinsip II. |
| Tangkapan layar obrolan AI disimpan terenkripsi | Fitur memicu bukti visual dari kecocokan kata kunci. | Menyimpan teks pesan mentah menambah risiko privasi. Tangkapan layar dibatasi consent dan retensi 30 hari. |
| Pembacaan penggunaan data dan blokir panggilan/SMS memakai API sistem khusus | Paritas penuh memerlukannya. | Tanpa API ini laporan data dan blokir tidak akurat. Pengecualian darurat dan visibilitas anak wajib. |
