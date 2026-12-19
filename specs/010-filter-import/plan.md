> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Implementation Plan: Impor Filter List

**Branch**: `010-filter-import` | **Date**: 2026-12-16 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/010-filter-import/spec.md`

## Summary

Tambahkan parser subset filter domain di `opg-core`, penyimpanan langganan di dashboard, dan kompilasi domain efektif ke payload `/rules` yang sudah ada. Matcher terkompilasi dari 009 dipakai untuk daftar besar.

## Technical Context

**Language/Version**: Rust 2021, TypeScript. Android tidak berubah di 010.

**Primary Dependencies**: `opg-core` (serde, uniffi), dashboard Tauri. Tanpa crate baru.

**Storage**: Berkas JSON per langganan di direktori aturan dashboard. Nama berkas `filter-<id>.json`.

**Testing**: `cargo test` untuk parser, matcher, dan kompilasi. Uji dashboard untuk perintah dan UI. Benchmark Rust untuk ukuran besar.

**Target Platform**: Android, Windows, macOS, Linux

**Project Type**: Inti Rust bersama, dashboard desktop

**Constraints**: Tanpa server developer. Wire agen kompatibel. Tanpa daftar pihak ketiga di repo. Batas ukuran ditegakkan.

**Scale**: 300.000 domain efektif total. 8 langganan.

## Constitution Check

- Inti bersama di Rust: parser dan matcher di `opg-core`.
- Shim tipis: tidak ada perubahan Kotlin.
- Tanpa server developer: impor lokal.
- Local-first: data di perangkat pengguna.
- Lisensi: tidak membundel GPL.

## Project Structure

### Documentation

```
specs/010-filter-import/
├── spec.md
├── research.md
├── plan.md
├── data-model.md
├── contracts/
│   └── filter-import.md
├── checklists/
│   └── requirements.md
└── tasks.md
```

### Source Code

```
opg-core/src/
├── policy/matcher.rs             # DomainMatcher (dari 009)
├── policy/mod.rs                 # snapshot matcher
└── webfilter/
    ├── filterlist.rs             # parser, ImportReport, FilterSubscription
    ├── model.rs                  # kesalahan dan batas
    └── mod.rs                    # ekspor

desktop-dashboard/
├── src/main.ts                   # UI impor, pratinjau, kelola langganan
├── index.html
└── src-tauri/src/
    ├── lib.rs                    # perintah Tauri
    └── sync.rs                   # RulesResponse: gabung domain efektif
```

## Phases

1. **Foundational**: tipe langganan, parser, laporan, uji fixture sintetis.
2. **US1**: impor, simpan, gabung ke `/rules`.
3. **US2**: laporan alasan dan penolakan `@@` tanpa membuka akses.
4. **US3**: UI pratinjau dan pengelolaan langganan.
5. **Polish**: benchmark 200.000 aturan, ukuran payload, dokumentasi batas.

## Complexity Tracking

Tidak ada pelanggaran konstitusi. Kompleksitas baru: parser subset dan penyimpanan langganan. Matcher sudah dibangun di 009.
