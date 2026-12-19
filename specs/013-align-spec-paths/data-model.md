# Data Model: Penyelarasan Spesifikasi dengan Struktur Folder Terbaru

**Feature**: `013-align-spec-paths`
**Date**: 2026-12-19

## Entitas

### PathHistoryEntry

Satu baris peta di `specs/PATH-HISTORY.md`.

| Atribut | Tipe | Aturan |
|---|---|---|
| `prefix_lama` | Teks | Unik. Diakhiri garis miring. Contoh: `opg-core/`. |
| `tujuan_baru` | Teks | Path relatif repo. Boleh lebih dari satu bila ada fallback. |
| `status` | Enum | `dipindah` atau `dihapus`. |
| `keterangan` | Teks | Alasan singkat. Contoh: modul kode, konteks agen, aset merek. |

Validasi:
- Setiap prefix hasil pencarian punya tepat satu entri.
- Tidak ada entri tanpa kemunculan di spec.
- `status: dihapus` wajib punya alasan.

### HistoricalNote

Penanda di baris pertama satu berkas spec.

| Atribut | Tipe | Aturan |
|---|---|---|
| `teks` | Teks | Satu baris. Menyebut "historis" dan menunjuk peta. |
| `peta` | Teks | `specs/PATH-HISTORY.md`. |
| `berkas` | Path | Satu berkas Markdown di `specs/001-012`. |

Validasi:
- Tepat satu catatan per berkas yang memuat path lama.
- Tidak ada catatan pada berkas tanpa path lama.
- Catatan tidak mengubah heading atau isi lain.

### SpecDocument

Satu berkas Markdown di `specs/001-012`.

| Atribut | Tipe | Aturan |
|---|---|---|
| `path` | Path | Relatif repo. |
| `old_path_refs` | Daftar | Semua kemunculan prefix lama. |
| `brand_refs` | Daftar | Referensi yang mengandung `branding/`. |
| `has_note` | Boolean | Harus `true` bila `old_path_refs` tidak kosong. |

### BrandReference

Satu kemunculan path merek.

| Atribut | Tipe | Aturan |
|---|---|---|
| `sumber` | Path | Berkas asal. |
| `target_asli` | Teks | Teks sebelum diganti. |
| `target_baru` | Teks | Hasil pemetaan. |
| `status` | Enum | `diganti` atau `ditandai dihapus`. |

Validasi:
- `status: diganti` wajib lolos `test -e`.
- `status: ditandai dihapus` wajib tidak menulis tautan palsu.

## Relasi

```text
SpecDocument 1 ── 0..1 HistoricalNote
SpecDocument 1 ── * BrandReference
BrandReference * ── 1 PathHistoryEntry   (khusus prefix merek)
PathHistoryEntry 1 ── * SpecDocument      (rujukan)
```

## Transisi Status

```text
SpecDocument:  tanpa catatan → bercatatan
BrandReference: belum dipetakan → diganti | ditandai dihapus
PATH-HISTORY:   draf → terverifikasi
```

## Skala

- 42 `SpecDocument`
- 576 referensi path
- 12 `PathHistoryEntry`
- 47 `BrandReference`
