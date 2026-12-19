> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Implementation Plan: Lokasi, Geofence, dan SOS

**Branch**: `004-location-geofence-sos` | **Date**: 2026-12-16 | **Spec**: [spec.md](./spec.md)
**Input**: Feature specification from `specs/004-location-geofence-sos/spec.md`

## Summary

M5 menambah tiga hal: lokasi anak dengan izin eksplisit, evaluasi geofence di perangkat
anak, dan SOS dengan cadangan SMS. Seluruh logika non-OS ditulis sekali di modul baru
`opg-core::location`: validasi zona, jarak haversine, histeresis, transisi masuk/keluar,
kebijakan sampel 60 detik/50 meter, batas laju SOS, dan teks SMS. Android memakainya lewat
UniFFI; dashboard memakainya sebagai crate langsung.

Shim Android hanya memakai API sistem: `LocationManager` di layanan depan bertipe
`location`, `SmsManager` untuk cadangan, dan tombol SOS di `MainActivity`. Dashboard
menerima peristiwa geofence dan SOS lewat `/status`, menyimpan sampel lokasi sebagai record
`location` di penyimpanan terenkripsi M3 (retensi 7 hari sudah ditetapkan di
`opg-core/src/storage/retention.rs`), lalu menampilkannya.

## Technical Context

**Language/Version**: Rust 2021 (`opg-core`), Kotlin (`android-agent`), TypeScript + Tauri v2
(`desktop-dashboard`).

**Primary Dependencies**: `serde`/`serde_json` (sudah ada), `uniffi` (sudah ada),
`android.location.LocationManager`, `android.telephony.SmsManager`. Tidak ada dependensi
Rust baru.

**Storage**: SQLite bundled via `opg-core::Storage` (M3). Android: kunci 32 byte dibungkus
Android Keystore, basis data di `noBackupFilesDir`. Dashboard: `state.db` di direktori data
Tauri, satu record per sumber state.

**Testing**: `cargo test` di `opg-core` dan `desktop-dashboard/src-tauri`; JUnit di
`android-agent`; `cargo fmt --check` dan `cargo clippy -- -D warnings` sebagai gerbang.

**Target Platform**: Android `minSdk 26`, `targetSdk 35`, JDK 17; dashboard desktop macOS.

**Project Type**: mobile + desktop dengan inti Rust bersama.

**Performance Goals**: SC-005, tambahan konsumsi baterai di bawah 5 persen per jam. Sampel
dibatasi 60 detik atau 50 meter, tanpa wake lock tambahan di luar layanan depan.

**Constraints**: Tanpa server pihak ketiga. Tanpa koordinat di SMS atau log. Kapabilitas
lokasi tetap bawaan mati sampai orang tua menyalakannya.

**Scale/Scope**: Satu endpoint dashboard terpasang per ponsel pada M5 (penyimpanan
`host`/`port`/`token` di SharedPreferences). Fan-out ke beberapa dashboard menunggu pairing
multi-peer.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

- **I. Inti Bersama, Shim Tipis**: PASS. Geofence, kebijakan sampel, dan isi SMS di
  `opg-core::location`. Shim hanya `LocationManager`, layanan depan, dan `SmsManager`.
- **II. Tanpa Server Developer**: PASS. Jalur data adalah dashboard LAN yang sudah dipasangkan.
- **III. Local-First**: PASS. Sampel disimpan di perangkat orang tua, SMS dikirim langsung
  dari ponsel anak. Tidak ada backup cloud.
- **IV. Enkripsi End-to-End**: PASS. `/status` sudah memakai TLS pinned dan token pairing.
  Tidak ada kanal baru yang tanpa enkripsi.
- **V. Terbuka dan Dapat Diaudit**: PASS. Tidak ada log berisi koordinat, isi SMS, atau
  pesan. Format kabel didokumentasikan di `contracts/`.
- **VI. Test-First untuk Logika Inti**: PASS. Setiap fungsi `opg-core::location` punya uji
  unit; dashboard dan Android punya uji JVM untuk parsing dan antrean.

Tidak ada pelanggaran. Bagian Complexity Tracking kosong.

## Project Structure

### Documentation (this feature)

```text
specs/004-location-geofence-sos/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── sync-wire.md
│   └── sms-fallback.md
├── checklists/
│   └── requirements.md
└── tasks.md             # /speckit-tasks, bukan plan
```

### Source Code (repository root)

```text
opg-core/
└── src/
    └── location/
        ├── mod.rs        # tipe publik dan ekspor UniFFI
        ├── model.rs      # Zone, LocationFix, GeofenceEvent, SosAlert, error
        ├── geo.rs        # haversine_m, zones_containing
        ├── geofence.rs   # GeofenceEvaluator: seed diam-diam, histeresis, transisi
        ├── sampling.rs   # SamplingPolicy 60 detik / 50 meter
        └── sos.rs        # SosLimiter, teks SMS tanpa koordinat

android-agent/app/src/main/
├── AndroidManifest.xml                                  # FOREGROUND_SERVICE_LOCATION, SEND_SMS
└── java/org/openparentalguard/agent/
    ├── MainActivity.kt                                  # tombol SOS + izin SMS
    ├── service/SyncForegroundService.kt                  # tipe layanan location
    └── sync/
        ├── LocationTracker.kt                           # 60 detik / 50 meter
        ├── GeofenceStore.kt                             # state + antrean peristiwa (JSON)
        ├── SosSender.kt                                 # antrean, kirim data, cadangan SMS
        ├── RulesStore.kt                                # zona + nomor darurat dari /rules
        └── SyncProtocol.kt                              # parse zona, kirim peristiwa/SOS

desktop-dashboard/
├── src/main.ts                                        # panel SOS, nomor darurat
└── src-tauri/src/
    ├── sync.rs                                        # /rules + /status M5, simpan lokasi
    └── lib.rs                                         # perintah Tauri zona dan SOS
```

**Structure Decision**: Pertahankan struktur yang ada. Logika M5 masuk ke modul baru
`opg-core/src/location` mengikuti pola `opg-core/src/policy` (modul bersarang, model
UniFFI di `model.rs`). Dashboard tetap memakai `sync.rs` untuk state dan `lib.rs` untuk
perintah Tauri. Android tetap memakai paket `sync` untuk kode non-UI.

## Complexity Tracking

Tidak ada pelanggaran konstitusi atau penyimpangan struktur.

## Progress Tracking

### Phase Status

- [X] Phase 0: Research (`research.md`)
- [X] Phase 1: Design & Contracts (`data-model.md`, `contracts/`, `quickstart.md`)
- [ ] Phase 2: Tasks (`tasks.md`, dijalankan oleh `/speckit-tasks`)
- [ ] Phase 3: Implementation
