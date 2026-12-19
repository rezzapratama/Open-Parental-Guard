# Implementation Plan: Penyelarasan Spesifikasi dengan Struktur Folder Terbaru

**Branch**: `013-align-spec-paths` | **Date**: 2026-12-19 | **Spec**: [spec.md](./spec.md)

**Input**: Feature specification from `specs/013-align-spec-paths/spec.md`

## Summary

Tambahkan penanda historis ke setiap Markdown di `specs/001-012` yang memuat path lama.
Sediakan satu peta `specs/PATH-HISTORY.md` dari prefix lama ke lokasi baru.
Ganti referensi merek ke target `assets/brand/` atau `docs/brand/` yang setara.
Tidak ada kode, import, atau konfigurasi build yang diubah.
Penyelarasan import dan path kode sudah selesai di PR #45.

## Technical Context

**Language/Version**: Markdown. Bash untuk verifikasi. Python 3 hanya untuk skrip audit docs-governance.

**Primary Dependencies**: `git`, `grep` atau `rg`, `test` bawaan shell, skrip `audit-docs.py` dari skill docs-governance.

**Storage**: Filesystem. Tidak ada basis data.

**Testing**: Verifikasi berbasis teks. Pencarian prefix lama, pemeriksaan keberadaan target dengan `test -e`, audit docs-governance, dan pemeriksaan diff.

**Target Platform**: Repositori dokumentasi. Perintah berjalan di macOS dan Linux.

**Project Type**: Dokumentasi dan pemeliharaan repo.

**Performance Goals**: Tidak ada target performa. Pekerjaan selesai dalam satu kali tinjauan manual.

**Constraints**: Tidak boleh mengubah `code/`, `.github/`, atau konfigurasi build. Maksimum 576 referensi path diperiksa. Hanya `specs/` yang berubah.

**Scale/Scope**: 42 berkas Markdown di `specs/001-012`, 12 prefix lama, 47 referensi merek.

**Unknowns**: Tidak ada. Tiga klarifikasi sudah dijawab di spec.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Prinsip | Dampak | Status |
|---|---|---|
| I. Inti Bersama, Shim Tipis | Tidak ada kode inti yang disentuh. | PASS |
| II. Tanpa Server Developer | Tidak ada layanan baru. | PASS |
| III. Local-First | Tidak ada data pengguna yang bergerak. | PASS |
| IV. Enkripsi End-to-End | Tidak ada jalur data atau rahasia baru. | PASS |
| V. Terbuka dan Dapat Diaudit | Keputusan dicatat di spec dan `docs/decisions.md`. | PASS |
| VI. Test-First untuk Logika Inti | Tidak ada logika inti baru. Validasi memakai audit deterministik. | PASS |
| Kompatibilitas & Versi Protokol | Tidak ada perubahan protokol. | PASS |
| Dokumentasi Sumber Kebenaran | Spec 013 menjadi sumber aturan penyelarasan. | PASS |
| XIII. Kebersihan Repositori | Hanya berkas tracked di `specs/` yang berubah. `local/` tidak disentuh. | PASS |

Tidak ada pelanggaran. Bagian Complexity Tracking tidak dipakai.

## Project Structure

### Documentation (this feature)

```text
specs/013-align-spec-paths/
├── plan.md              # Berkas ini
├── research.md          # Phase 0
├── data-model.md        # Phase 1
├── quickstart.md        # Phase 1
├── contracts/
│   └── path-history.md  # Bentuk peta dan catatan
├── checklists/
│   └── requirements.md  # Dari /speckit-specify
├── spec.md              # Dari /speckit-specify
└── tasks.md             # Phase 2, dibuat /speckit-tasks
```

### Source Code (repository root)

```text
specs/
├── PATH-HISTORY.md      # Baru. Peta prefix lama ke lokasi baru.
├── 001-branding-pagari-saja/
├── 002-m2-policy-engine/
├── ...
├── 012-repo-folder-reorg/
└── 013-align-spec-paths/
```

Tidak ada perubahan di luar `specs/`.

**Structure Decision**: Semua perubahan berada di `specs/`.
Peta bersama diletakkan di `specs/PATH-HISTORY.md` agar dekat dengan dokumen yang merujuknya.
Tidak ada kontrak kode yang berubah, sehingga `contracts/` hanya memuat bentuk dokumentasi.

## Complexity Tracking

Tidak ada pelanggaran konstitusi yang perlu dibenarkan.
