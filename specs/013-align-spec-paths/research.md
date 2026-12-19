# Research: Penyelarasan Spesifikasi dengan Struktur Folder Terbaru

**Feature**: `013-align-spec-paths`
**Date**: 2026-12-19

## R1. Anotasi vs penulisan ulang path historis

- **Decision**: Beri anotasi pada semua Markdown `specs/001-012` yang memuat path lama. Jangan menulis ulang path, kecuali referensi merek.
- **Rationale**: Spec lama adalah catatan keputusan. Menulis ulang path mengaburkan keadaan saat keputusan dibuat. Anotasi memberi pembaca konteks tanpa mengubah bukti.
- **Alternatives considered**:
  - Tulis ulang semua path: diff besar dan risiko kehilangan konteks.
  - Biarkan: pembaca baru menyesatkan.

## R2. Bentuk dan posisi catatan

- **Decision**: Blockquote satu baris di baris pertama setiap berkas.
- **Rationale**: Terlihat saat dirender, tidak mengubah heading, dan mudah diverifikasi dengan grep.
- **Alternatives considered**:
  - HTML comment: tersembunyi dan mudah terlewat.
  - Paragraf setelah judul: posisi tidak seragam antarberkas.

Format:

```markdown
> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.
```

Untuk `specs/012-repo-folder-reorg`, tambahkan penegasan bahwa tabel di dalamnya sengaja historis.

## R3. Lokasi dan isi peta

- **Decision**: `specs/PATH-HISTORY.md`, tracked di git.
- **Rationale**: Berada di folder yang sama dengan dokumen yang merujuknya. Tidak mencampur dengan dokumentasi produk di `docs/`.
- **Alternatives considered**:
  - `docs/`: jauh dari spec dan menambah beban audit dokumen produk.
  - Per folder spec: duplikasi 12 peta.

Kolom minimum: prefix lama, tujuan baru, status, dan catatan.

## R4. Aturan pemetaan merek

- **Decision**: Urutan pencarian target:
  1. `docs/branding/<rest>` → `docs/brand/<rest>`
  2. `branding/<rest>` → `assets/brand/<rest>`
  3. Jika tidak ada → `assets/brand/pagari-saja/final/<rest>`
  4. Jika tetap tidak ada → tandai referensi dihapus
- **Rationale**: Folder `branding/` sudah dihapus. Sebagian besar isinya duplikat `assets/brand/`. Subfolder `final/` adalah satu-satunya bagian unik yang disimpan.
- **Alternatives considered**:
  - Selalu ke `final/`: mengabaikan target yang lebih dekat.
  - Hapus semua: menghilangkan jejak aset yang masih ada.

## R5. Validasi

- **Decision**: Gabungkan empat pemeriksaan:
  1. Daftar prefix dari grep dibandingkan dengan isi `PATH-HISTORY.md`.
  2. Setiap target merek diuji dengan `test -e`.
  3. Setiap berkas berpath lama diuji memiliki tepat satu catatan.
  4. `audit-docs.py --scope full` harus 0 error.
- **Rationale**: Setiap success criterion punya bukti deterministik.
- **Alternatives considered**:
  - Inspeksi manual saja: tidak dapat diulang.

## R6. Batas lingkup

- **Decision**: Hanya `specs/` yang berubah. Tidak ada import, konfigurasi build, atau kode.
- **Rationale**: Penyelarasan path kode sudah selesai di PR #45. Fitur ini hanya merapikan dokumentasi spesifikasi.
- **Alternatives considered**:
  - Ulangi pemindahan kode: tidak ada gunanya dan menimbulkan regresi.
