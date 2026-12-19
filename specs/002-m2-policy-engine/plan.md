> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Implementation Plan: Mesin Kebijakan M2 dan Penegakan Android

**Branch**: `002-m2-policy-engine` | **Date**: 2026-12-15 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/002-m2-policy-engine/spec.md`

## Summary

Memindahkan seluruh keputusan kebijakan ke modul `policy` di `opg-core` (Rust). Modul ini menjadi satu-satunya tempat model aturan, validasi muatan, pencocokan domain, keputusan panggilan, pencarian kata kunci, batas waktu, dan jadwal downtime. Android memakai mesin itu lewat UniFFI dan tetap menjalankan layanan sistemnya. Dashboard desktop memakai crate yang sama untuk validasi dan menyimpan dua kategori aturan baru.

Perubahan mencakup empat bagian:

1. Mesin kebijakan murni di `opg-core/src/policy/` dengan objek stateful `PolicyEngine` untuk snapshot aturan dan kait clock-rollback.
2. Penegakan Android yang membaca keputusan mesin dan melaporkan kegagalan ke dashboard.
3. Dua field aditif pada `/rules`: `downtime` dan `always_allowed`.
4. Field aditif `enforcement_failures` pada `/status` dan tampilan status dashboard.

## Technical Context

**Language/Version**: Rust 2021 (`opg-core`, `desktop-dashboard/src-tauri`), Kotlin/Android SDK 35 (minSdk 26), TypeScript (dashboard UI).

**Primary Dependencies**: `uniffi 0.28` (sudah ada), `serde 1` dan `serde_json 1` (baru di `opg-core`), `unicode-normalization 0.1` dan `unicode-script 0.1` (baru di `opg-core` untuk paritas kata kunci), `thiserror 1` (sudah ada). Android memakai JNA yang sudah ada.

**Storage**: Aturan dashboard tetap per kategori file JSON di `data_dir`. Dua file baru: `downtime.json` dan `always-allowed.json`. Cache Android tetap di SharedPreferences `rules_cache`. Kesalahan penegakan hanya disimpan di status langsung (`SyncState.statuses`), tidak persisten.

**Testing**: `cargo test`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`; Gradle `testDebugUnitTest`; instrumented test pairing yang sudah ada; uji manual dashboard dan emulator.

**Target Platform**: Android 8+ (perangkat anak), Tauri desktop (dashboard), library `opg-core` untuk platform lain.

**Project Type**: Workspace multi-bagian: library bersama Rust, aplikasi Android, aplikasi desktop Tauri.

**Performance Goals**: Satu keputusan kebijakan selesai di bawah 5 ms pada perangkat kelas menengah. Tanpa membaca penyimpanan atau sensor di dalam mesin.

**Constraints**: Format JSON lama tetap terbaca. Urutan enam field lama pada `/rules` tidak berubah. Field baru bersifat aditif. Mesin tidak membaca jam, zona waktu, atau penyimpanan. Perubahan aturan harus atomik. Kegagalan penegakan tidak boleh mengunci perangkat. `.so` per-ABI tetap dikomit manual karena `cargo-ndk` belum terotomasi.

**Scale/Scope**: Satu keluarga aturan per perangkat. Jumlah aplikasi, domain, kata kunci, dan jadwal mengikuti data dashboard yang ada. Satu modul Rust baru, satu objek UniFFI, dua pasang perintah baca/tulis dashboard (empat perintah), dan penyesuaian kecil di layanan Android.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

Konstitusi proyek v1.0.0 berlaku di `.specify/memory/constitution.md`. Rencana ini patuh pada enam prinsip:

- **Inti Bersama, Shim Tipis**: mesin kebijakan masuk `opg-core`; Android hanya memakai shim OS.
- **Tanpa Server Developer**: tidak ada layanan jaringan baru; dashboard tetap lokal.
- **Local-First**: aturan dan status tinggal di perangkat; hanya `enforcement_failures` aditif yang dikirim ke dashboard yang sudah dipasangkan.
- **Enkripsi End-to-End**: transport yang ada dipakai; tidak ada jalur data baru.
- **Terbuka dan Dapat Diaudit**: kontrak dan data model dicatat di `specs/002-m2-policy-engine/`.
- **Test-First untuk Logika Inti**: uji paritas, batas downtime, parsing ketat, dan status menjadi bukti.

Status setelah desain Phase 1: tetap lolos. Tidak ada penyimpanan atau sensor baru di mesin. Tidak ada data sensitif baru yang dikirim. Tidak ada layanan berbayar.

## Project Structure

### Documentation (this feature)

```text
specs/002-m2-policy-engine/
├── spec.md
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── policy-api.md
│   └── wire-rules-status.md
└── checklists/
    └── requirements.md
```

`tasks.md` belum dibuat. `/speckit-tasks` akan membuatnya setelah rencana ini disetujui.

### Source Code (repository root)

```text
opg-core/
├── Cargo.toml
├── Cargo.lock (diperbarui untuk dependensi baru)
└── src/
    ├── lib.rs                 # tambah modul policy dan ekspor UniFFI
    └── policy/
        ├── mod.rs             # FamilyRules, PolicyError, PolicyEngine
        ├── model.rs           # record, enum, jadwal, validasi
        ├── parse.rs           # parse_rules_json, aturan ketat
        ├── matcher.rs         # domain, panggilan, kata kunci
        └── decision.rs        # keputusan aplikasi, downtime, latch jam

desktop-dashboard/
└── src-tauri/src/
    ├── sync.rs                # field baru SyncState, RulesResponse, status
    └── lib.rs                 # perintah get/set downtime dan always_allowed

desktop-dashboard/
└── src/main.ts                # tipe status dan tampilan kegagalan

android-agent/app/src/
├── main/java/org/openparentalguard/agent/
│   ├── sync/
│   │   ├── RulesStore.kt            # pemegang PolicyEngine
│   │   ├── SyncProtocol.kt          # statusBody dengan failures; parser lama jadi tipis
│   │   ├── SyncClient.kt            # applyRules lewat mesin; push status saat aturan ditolak
│   │   └── DeviceOwnerTier.kt       # laporan kegagalan suspend
│   └── service/
│       ├── CallGuardService.kt      # keputusan mesin
│       └── AppMonitorAccessibilityService.kt  # keputusan mesin dan laporan gagal
├── main/java/uniffi/opg_core/opg_core.kt   # binding hasil generate ulang
└── test/java/org/openparentalguard/agent/
    └── PolicyParityTest.kt          # paritas dengan perilaku lama (atau perluas tes ada)
```

**Structure Decision**: Mesin kebijakan menjadi modul `opg-core/src/policy/`. Alasan: `opg-core` sudah menjadi crate bersama untuk Android dan desktop. Modul baru tidak membuat crate atau lapisan baru. Logika murni lama di Android (`CallPolicy`, `DomainMatcher`, `KeywordMatcher`, `Enforcement`) dipindahkan ke mesin. Kelas Kotlin lama dihapus setelah semua pemanggil pindah. Dashboard memakai tipe jadwal dari `opg_core::policy` agar validasi hanya ada di satu tempat. Penegakan OS tetap di Android karena bergantung pada layanan sistem.

## Complexity Tracking

| Pelanggaran | Mengapa perlu | Alternatif yang ditolak |
|---|---|---|
| Dua dependensi Unicode baru di `opg-core` | Normalisasi NFD, lepas tanda aksen, dan deteksi aksara tanpa spasi wajib sama dengan Android | Menulis tabel aksara sendiri; rawan selisih dan lebih besar daripada dependensi |
| Objek stateful `PolicyEngine` | Snapshot aturan atomik dan latch jam mundur butuh state dalam memori | Fungsi murni tanpa state; pemanggil harus menyimpan latch sendiri sehingga aturan tersebar lagi |
| `serde` dan `serde_json` di `opg-core` | Validasi muatan ketat harus satu sumber untuk Android dan desktop | Parser terpisah di Kotlin dan Rust; melanggar FR-001 dan FR-011 |
| Dua field baru di `/rules` dan satu di `/status` | Fitur downtime, selalu-diizinkan, dan laporan kegagalan wajib | Payload baru terpisah; menambah endpoint dan versi protokol |

Tidak ada pelanggaran lain.
