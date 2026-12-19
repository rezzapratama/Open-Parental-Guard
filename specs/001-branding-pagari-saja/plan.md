> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.

# Implementation Plan: Branding Pagari Saja

**Branch**: `001-branding-pagari-saja` | **Date**: 2026-12-15 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `/specs/001-branding-pagari-saja/spec.md`

## Summary

Membuat identitas simbol Pagari Saja: simbol Pagar Tumbuh, palet Taman, ikon web, OG image, dan panduan merek. Hanya simbol; wordmark belum termasuk. Semua aset statis dan bebas domain, kecuali metadata yang butuh `SITE_URL`.

## Technical Context

**Language/Version**: SVG 1.1, HTML, Markdown, JSON.

**Primary Dependencies**: Tidak ada dependensi runtime. Skrip Python dari skill `logo-design` hanya untuk render dan audit.

**Storage**: File statis di repositori.

**Testing**: Audit SVG, render 16/32/512 px, cek komponen via PIL, hitung kontras WCAG, pindai rahasia dengan grep.

**Target Platform**: Browser, GitHub, dokumen.

**Project Type**: Single project, kumpulan aset.

**Performance Goals**: SVG di bawah 2 KB per file. Ikon PNG memakai ukuran standar web.

**Constraints**: 16 px memakai satu warna. Tanpa gradien. Domain belum tersedia.

**Scale/Scope**: 1 simbol, 4 warna di dalam tanda, 27 file aset.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

`.specify/memory/constitution.md` masih template kosong. Tidak ada prinsip formal yang dilanggar. Prinsip README sejalan: gratis, terbuka, tanpa server berbayar, dan tidak mengandalkan kerahasiaan.

## Project Structure

### Documentation (this feature)

```text
specs/001-branding-pagari-saja/
├── spec.md
├── plan.md
├── research.md
├── quickstart.md
└── tasks.md
```

### Source Code (repository root)

```text
docs/brand/pagari-saja/
├── panduan-merek.md
└── kontras-wcag.md

assets/brand/pagari-saja/
├── pagari-saja-symbol.svg
├── pagari-saja-symbol-small.svg
├── pagari-saja-symbol-reversed.svg
├── color/
│   ├── pagari-saja-symbol-taman.svg
│   ├── app-icon-taman.svg
│   └── maskable-taman.svg
├── lockups/
│   └── kombinasi/
└── web/
    ├── favicon.ico
    ├── favicon.svg
    ├── apple-touch-icon.png
    ├── icon-192.png
    ├── icon-512.png
    ├── maskable-512.png
    ├── site.webmanifest
    ├── og-taman.png
    ├── head-snippet-relative.html
    ├── head-seo-snippet.html
    └── organization.jsonld.example
```

**Structure Decision**: Panduan merek berada di `docs/brand/`, aset final berada di `assets/brand/`, dan spesifikasi berada di `specs/` sesuai konvensi Spec Kit.

## Complexity Tracking

| Pelanggaran | Mengapa perlu | Alternatif yang ditolak |
|---|---|---|
| Empat warna di dalam tanda | Permintaan pengguna agar simbol lebih colorful | Dua warna; tetap tersedia sebagai potongan satu warna untuk 16 px |
| Ikon web ganda (mono dan warna) | Favicon kecil butuh kontras; app icon butuh warna | Satu varian saja; gagal di salah satu ukuran |
