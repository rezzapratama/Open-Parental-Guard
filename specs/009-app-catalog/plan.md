> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Implementation Plan: Katalog Aplikasi dan Blokir per Kategori

**Branch**: `009-app-catalog` | **Date**: 2026-12-16 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/009-app-catalog/spec.md`

## Summary

Tambahkan katalog aplikasi di `opg-core`, perluas pilihan blokir menjadi domain saat `/rules` disusun, dan tampilkan katalog di dashboard. Agen Android tetap menerima `blocked_domains` yang sama. Matcher domain terkompilasi dipakai `PolicyEngine`.

## Technical Context

**Language/Version**: Rust 2021, TypeScript, Kotlin Android (tidak berubah di 009)

**Primary Dependencies**: `opg-core` (serde, uniffi), dashboard Tauri (`opg-core`, `opg-net`), tanpa dependensi baru

**Storage**: Berkas JSON dashboard di direktori aturan yang ada. Katalog bawaan tertanam sebagai aset Rust.

**Testing**: `cargo test` untuk `opg-core`, uji dashboard, uji JVM bila ada perubahan Kotlin

**Target Platform**: Android, Windows, macOS, Linux

**Project Type**: Inti Rust bersama, dashboard desktop, agen Android

**Constraints**: Tanpa server developer. Wire `/rules` kompatibel. Tanpa data GPL.

## Constitution Check

- Inti bersama di Rust: ya, katalog dan matcher di `opg-core`.
- Shim tipis: tidak ada perubahan Kotlin di 009.
- Tanpa server developer: katalog tertanam dan impor lokal.
- Local-first: ya.
- Lisensi: data ditulis sendiri, bukan salinan OAF atau AdGuard.

## Project Structure

### Documentation

```
specs/009-app-catalog/
├── spec.md
├── research.md
├── plan.md
├── data-model.md
├── contracts/
│   └── catalog-json.md
├── checklists/
│   └── requirements.md
└── tasks.md
```

### Source Code

```
opg-core/
├── src/policy/matcher.rs          # DomainMatcher suffix
├── src/policy/mod.rs              # simpan matcher terkompilasi di State
└── src/webfilter/
    ├── catalog.rs                 # AppCatalogEntry, AppCatalog, lookup, expand
    ├── catalog/default.json       # katalog bawaan
    └── mod.rs                     # ekspor tipe

desktop-dashboard/
├── src/main.ts                    # UI katalog, pilihan blokir, label riwayat
├── index.html                     # bagian katalog
└── src-tauri/src/
    ├── lib.rs                     # perintah Tauri katalog dan pilihan
    └── sync.rs                    # RulesResponse: perluas pilihan ke blocked_domains
```

## Phases

1. **Foundational**: `DomainMatcher` dan katalog inti dengan uji unit.
2. **US1**: pilihan blokir aplikasi dan perluasan ke `/rules`.
3. **US2**: kategori.
4. **US3**: aplikasi kustom, impor, ekspor.
5. **Polish**: label riwayat, ukuran payload, dokumentasi.

## Complexity Tracking

Tidak ada pelanggaran konstitusi. Kompleksitas baru: satu lapisan katalog di inti dan satu matcher terkompilasi. Keduanya dipakai ulang oleh 010.
