> Catatan historis: path non-merek adalah keadaan sebelum pemindahan. Referensi merek sudah dipetakan ke lokasi baru. Peta lama → baru: specs/PATH-HISTORY.md.

# Data Model: Repositori Rapi dan Modular (012)

**Status**: selesai untuk perencanaan
**Tanggal**: 2026-12-18
**Commit acuan**: `32be033` (pemindahan) dan `32be033^` (kondisi sebelum)

Fitur ini tidak menambah tabel, skema storage, atau format wire. Model di bawah ini
memodelkan artefak repositori. Sumber kebenaran setiap path adalah git.

## Entitas

### PetaPemindahan

Pasangan path asal dan path tujuan untuk satu berkas.

| Kolom                 | Tipe                          | Wajib | Aturan validasi                                                            |
|-----------------------|-------------------------------|-------|----------------------------------------------------------------------------|
| `path_asal`           | string (path relatif repo)    | ya    | Ada di `32be033^`. Tidak ada lagi di `HEAD`.                               |
| `path_tujuan`         | string (path relatif repo)    | ya    | Ada di `HEAD`. Berada di satu folder tanggung jawab.                       |
| `kemiripan`           | bilangan bulat 0-100          | ya    | Nilai dari `git show -M`. 100 berarti isi identik.                         |
| `baris_peta`          | bilangan bulat                | ya    | Menunjuk satu baris tabel "Move Mapping" di `spec.md` (baris 100 sampai 111).|

Aturan:

- INV-1: `path_tujuan` unik untuk seluruh peta.
- INV-2: Folder tujuan `path_tujuan` sama dengan folder tujuan pada `baris_peta`.
- INV-3: `path_tujuan` di `docs/brand/` selalu berekstensi `.md`.
- INV-4: `path_tujuan` di `assets/brand/` tidak pernah berekstensi `.md`.
- INV-5: Isi berkas dengan `kemiripan` 100 tidak berubah. Isi berkas dengan `kemiripan`
  di bawah 100 berubah hanya pada komentar pemakaian.

Status keadaan berkas: `lama` (ada di `32be033^`) lalu `baru` (ada di `32be033` dan
sesudahnya). Tidak ada peralihan status lain. Tidak ada pemindahan lanjutan yang direncanakan.

### FolderTanggungJawab

Folder dengan satu peran. Isi folder dibatasi oleh aturan isi.

| Folder                                      | Peran                        | Aturan isi                                              | Berkas tercommit di `HEAD` |
|---------------------------------------------|------------------------------|---------------------------------------------------------|----------------------------|
| `docs/brand/pagari-saja/`                   | Dokumentasi merek            | Hanya `.md`                                             | 2                          |
| `assets/brand/pagari-saja/`                 | Aset merek final             | Hanya `.svg`, `.png`, `.ico`, `.html`, `.webmanifest`, `.jsonld.example` | 36       |
| `scripts/diagnostics/`                      | Skrip diagnostik perangkat   | Hanya `.sh`                                             | 2                          |
| `scripts/brand/`                            | Alat audit aset merek        | Hanya `.py`                                             | 2                          |
| `ios-agent/scripts/`                        | Skrip bantuan build iOS      | Hanya `.sh`                                             | 2                          |
| `opg-core/`, `opg-net/`                     | Kode Rust Inti dan tes       | `.rs`, `Cargo.toml`, `Cargo.lock`, `README.md`, `.gitignore`, data uji | tidak berubah |
| `opg-cli/`                                  | CLI diagnostik Rust Inti     | `.rs`, `Cargo.toml`, `Cargo.lock`                       | 3 (terlacak sejak 2026-12-18, D-1) |

Aturan:

- INV-6: Satu folder hanya memiliki satu peran dari tabel di atas.
- INV-7: Sebuah berkas hanya tinggal di folder yang perannya cocok dengan jenis berkas.

### DaftarReferensi

Path di dokumen, konfigurasi, atau kode yang menunjuk berkas yang berpindah.

| Kolom          | Tipe            | Wajib | Aturan validasi                                                       |
|----------------|-----------------|-------|-----------------------------------------------------------------------|
| `berkas`       | string (path)   | ya    | Berkas tercommit yang memuat referensi.                               |
| `baris`        | bilangan bulat  | ya    | Nomor baris referensi.                                                |
| `path_baru`    | string          | ya    | Path setelah `32be033`.                                               |
| `basis`        | `repo` atau `cwd` | ya  | `repo`: path relatif akar repo. `cwd`: path relatif direktori kerja yang dinyatakan di dokumen. |

Aturan:

- INV-8: `path_baru` dengan basis `repo` wajib ada di `HEAD`.
- INV-9: `path_baru` dengan basis `cwd` wajib ada relatif terhadap direktori kerja yang dinyatakan.

Berkas berikut memuat referensi yang diperbarui `32be033` (12 berkas):

`.gitignore`, `.specify/memory/constitution.md`, `README.md`, `docs/decisions.md`,
`ios-agent/Pagari/Package.swift`, `ios-agent/Pagari/README.md`, `ios-agent/Pagari/build.sh`,
`ios-agent/README.md`, `specs/001-branding-pagari-saja/plan.md`,
`specs/001-branding-pagari-saja/quickstart.md`, `specs/001-branding-pagari-saja/spec.md`,
`specs/001-branding-pagari-saja/tasks.md`.

## Peta pemindahan per berkas

Tabel di bawah ini adalah isi lengkap entitas PetaPemindahan. Sumber: `git show --name-status -M --format= 32be033`.
Jumlah: 44 berkas. 38 berkas identik. 6 berkas berubah hanya pada komentar pemakaian.

| #  | Path asal | Path tujuan | Kemiripan | Baris peta `spec.md` |
|----|-----------|-------------|-----------|----------------------|
| 1 | `assets/brand/pagari-saja/color/app-icon-taman.svg` | `assets/brand/pagari-saja/color/app-icon-taman.svg` | 100 | baris 103 |
| 2 | `assets/brand/pagari-saja/color/maskable-taman.svg` | `assets/brand/pagari-saja/color/maskable-taman.svg` | 100 | baris 103 |
| 3 | `assets/brand/pagari-saja/color/pagari-saja-symbol-taman.svg` | `assets/brand/pagari-saja/color/pagari-saja-symbol-taman.svg` | 100 | baris 103 |
| 4 | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi-1280.png` | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi-1280.png` | 100 | baris 104 |
| 5 | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi-1920.png` | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi-1920.png` | 100 | baris 104 |
| 6 | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi-640.png` | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi-640.png` | 100 | baris 104 |
| 7 | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi-mono.svg` | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi-mono.svg` | 100 | baris 104 |
| 8 | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi-reversed.svg` | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi-reversed.svg` | 100 | baris 104 |
| 9 | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi.svg` | `assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi.svg` | 100 | baris 104 |
| 10 | `assets/brand/pagari-saja/lockups/pagari-saja-lockup-riang.svg` | `assets/brand/pagari-saja/lockups/pagari-saja-lockup-riang.svg` | 100 | baris 104 |
| 11 | `assets/brand/pagari-saja/lockups/preview-riang.png` | `assets/brand/pagari-saja/lockups/preview-riang.png` | 100 | baris 104 |
| 12 | `assets/brand/pagari-saja/pagari-saja-symbol-reversed.svg` | `assets/brand/pagari-saja/pagari-saja-symbol-reversed.svg` | 100 | baris 102 |
| 13 | `assets/brand/pagari-saja/pagari-saja-symbol-small.svg` | `assets/brand/pagari-saja/pagari-saja-symbol-small.svg` | 100 | baris 102 |
| 14 | `assets/brand/pagari-saja/pagari-saja-symbol.svg` | `assets/brand/pagari-saja/pagari-saja-symbol.svg` | 100 | baris 102 |
| 15 | `assets/brand/pagari-saja/web/apple-touch-icon.png` | `assets/brand/pagari-saja/web/apple-touch-icon.png` | 100 | baris 105 |
| 16 | `assets/brand/pagari-saja/web/favicon-16.png` | `assets/brand/pagari-saja/web/favicon-16.png` | 100 | baris 105 |
| 17 | `assets/brand/pagari-saja/web/favicon-32.png` | `assets/brand/pagari-saja/web/favicon-32.png` | 100 | baris 105 |
| 18 | `assets/brand/pagari-saja/web/favicon-48.png` | `assets/brand/pagari-saja/web/favicon-48.png` | 100 | baris 105 |
| 19 | `assets/brand/pagari-saja/web/favicon.ico` | `assets/brand/pagari-saja/web/favicon.ico` | 100 | baris 105 |
| 20 | `assets/brand/pagari-saja/web/favicon.svg` | `assets/brand/pagari-saja/web/favicon.svg` | 100 | baris 105 |
| 21 | `assets/brand/pagari-saja/web/head-seo-snippet.html` | `assets/brand/pagari-saja/web/head-seo-snippet.html` | 100 | baris 105 |
| 22 | `assets/brand/pagari-saja/web/head-snippet-relative.html` | `assets/brand/pagari-saja/web/head-snippet-relative.html` | 100 | baris 105 |
| 23 | `assets/brand/pagari-saja/web/icon-192.png` | `assets/brand/pagari-saja/web/icon-192.png` | 100 | baris 105 |
| 24 | `assets/brand/pagari-saja/web/icon-512.png` | `assets/brand/pagari-saja/web/icon-512.png` | 100 | baris 105 |
| 25 | `assets/brand/pagari-saja/web/maskable-512.png` | `assets/brand/pagari-saja/web/maskable-512.png` | 100 | baris 105 |
| 26 | `assets/brand/pagari-saja/web/og-kombinasi.png` | `assets/brand/pagari-saja/web/og-kombinasi.png` | 100 | baris 105 |
| 27 | `assets/brand/pagari-saja/web/og-kombinasi.svg` | `assets/brand/pagari-saja/web/og-kombinasi.svg` | 100 | baris 105 |
| 28 | `assets/brand/pagari-saja/web/og-taman.png` | `assets/brand/pagari-saja/web/og-taman.png` | 100 | baris 105 |
| 29 | `assets/brand/pagari-saja/web/og-taman.svg` | `assets/brand/pagari-saja/web/og-taman.svg` | 100 | baris 105 |
| 30 | `assets/brand/pagari-saja/web/organization.jsonld.example` | `assets/brand/pagari-saja/web/organization.jsonld.example` | 100 | baris 105 |
| 31 | `assets/brand/pagari-saja/web/pagari-saja-app-icon.svg` | `assets/brand/pagari-saja/web/pagari-saja-app-icon.svg` | 100 | baris 105 |
| 32 | `assets/brand/pagari-saja/web/pagari-saja-black.svg` | `assets/brand/pagari-saja/web/pagari-saja-black.svg` | 100 | baris 105 |
| 33 | `assets/brand/pagari-saja/web/pagari-saja-mono-1f6b45.svg` | `assets/brand/pagari-saja/web/pagari-saja-mono-1f6b45.svg` | 100 | baris 105 |
| 34 | `assets/brand/pagari-saja/web/pagari-saja-square.svg` | `assets/brand/pagari-saja/web/pagari-saja-square.svg` | 100 | baris 105 |
| 35 | `assets/brand/pagari-saja/web/pagari-saja-white.svg` | `assets/brand/pagari-saja/web/pagari-saja-white.svg` | 100 | baris 105 |
| 36 | `assets/brand/pagari-saja/web/site.webmanifest` | `assets/brand/pagari-saja/web/site.webmanifest` | 100 | baris 105 |
| 37 | `docs/brand/pagari-saja/kontras-wcag.md` | `docs/brand/pagari-saja/kontras-wcag.md` | 100 | baris 101 |
| 38 | `docs/brand/pagari-saja/panduan-merek.md` | `docs/brand/pagari-saja/panduan-merek.md` | 054 | baris 100 |
| 39 | `ios-agent/build-core.sh` | `ios-agent/scripts/build-core.sh` | 091 | baris 110 |
| 40 | `ios-agent/select-core.sh` | `ios-agent/scripts/select-core.sh` | 084 | baris 111 |
| 41 | `scripts/svg_audit.py` | `scripts/brand/svg_audit.py` | 098 | baris 108 |
| 42 | `scripts/svglib.py` | `scripts/brand/svglib.py` | 100 | baris 109 |
| 43 | `scripts/measure-battery.sh` | `scripts/diagnostics/measure-battery.sh` | 093 | baris 106 |
| 44 | `scripts/measure-failover.sh` | `scripts/diagnostics/measure-failover.sh` | 093 | baris 107 |

Validasi peta: 44 dari 44 baris punya `baris_peta`. 0 baris tanpa pasangan baris peta.
Regenerasi tabel: jalankan `git show --name-status -M --format= 32be033` dan cocokkan jumlah barisnya dengan tabel ini.
