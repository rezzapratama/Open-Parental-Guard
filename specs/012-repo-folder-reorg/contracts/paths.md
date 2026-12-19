> Catatan historis: path non-merek adalah keadaan sebelum pemindahan. Referensi merek sudah dipetakan ke lokasi baru. Peta lama → baru: specs/PATH-HISTORY.md.

# Kontrak Path: Repositori Rapi dan Modular (012)

**Status**: selesai untuk perencanaan
**Tanggal**: 2026-12-18

Kontrak ini mencatat lokasi tetap yang dipakai pembaca README, CI, skrip, dan maintainer.
Fitur ini tidak mengubah format wire, skema storage, JSON kebijakan, atau permukaan UniFFI (konstitusi X).

## CP-1: Lokasi aset dan dokumen merek

| Path                                        | Jenis          | Dijamin oleh                          | Pemakai                       |
|---------------------------------------------|----------------|---------------------------------------|-------------------------------|
| `docs/brand/pagari-saja/panduan-merek.md`   | Dokumentasi    | Konstitusi XIII, FR-004               | Maintainer                    |
| `docs/brand/pagari-saja/kontras-wcag.md`    | Dokumentasi    | Konstitusi XIII, FR-004               | Maintainer                    |
| `assets/brand/pagari-saja/*.svg`             | Aset final     | Konstitusi XIII, FR-004               | `README.md:3` dan `README.md:4` |
| `assets/brand/pagari-saja/color/`           | Aset final     | Konstitusi XIII, FR-004               | Dokumen merek                 |
| `assets/brand/pagari-saja/lockups/`         | Aset final     | Konstitusi XIII, FR-004               | Dokumen merek                 |
| `assets/brand/pagari-saja/web/`             | Aset final     | Konstitusi XIII, FR-004               | Situs web                     |

Aturan:

- `docs/brand/` hanya berisi `.md`.
- `assets/brand/` tidak berisi `.md`.
- Tautan di dalam `assets/brand/pagari-saja/web/` bersifat relatif terhadap folder `web/`.

## CP-2: Perintah skrip bantuan (dipanggil dari akar repo)

| Perintah                                              | Syarat                    | Hasil yang diharapkan                                  |
|-------------------------------------------------------|---------------------------|--------------------------------------------------------|
| `python3 scripts/brand/svg_audit.py <berkas.svg>`     | `python3`                 | Laporan audit. Kode keluar 0 jika berkas dapat diurai.  |
| `scripts/diagnostics/measure-battery.sh`              | `adb`, perangkat terhubung | Berkas CSV dan statistik baterai di direktori kerja.  |
| `scripts/diagnostics/measure-failover.sh`             | `adb`, perangkat terhubung | Berkas CSV di direktori kerja.                          |
| `./ios-agent/scripts/build-core.sh`                   | Toolchain iOS, UniFFI     | `ios-agent/Pagari/Sources/PolicyCore/opg_core.swift`   |
| `./ios-agent/scripts/select-core.sh <target>`         | Hasil dari `build-core.sh`| Pustaka statis terpilih untuk `target`.                 |

Aturan:

- Skrip `ios-agent/scripts/*.sh` mencari akar repo lewat `../..`.
- `ios-agent/Pagari/build.sh` memanggil `../scripts/select-core.sh`.
- Dokumen `ios-agent/Pagari/README.md` memakai basis direktori kerja `ios-agent/`.

## CP-3: Perintah CLI Rust Inti

| Perintah                                                     | Syarat                       | Hasil yang diharapkan                      |
|--------------------------------------------------------------|------------------------------|-------------------------------------------|
| `cargo run --manifest-path opg-cli/Cargo.toml -- info`      | `opg-cli/` terlacak          | Info protokol dan konstanta jaringan OPG.  |
| `cargo run --manifest-path opg-cli/Cargo.toml -- pair-code` | `opg-cli/` terlacak          | Kode pairing baru dari `opg-core`.         |
| `cargo run --manifest-path opg-cli/Cargo.toml -- keygen`    | `opg-cli/` terlacak          | Pasangan kunci baru dari `opg-core`.       |

Aturan:

- `opg-cli/` terlacak di repositori (keputusan D-1 di `research.md`).
- `opg-cli/target/` dan `opg-cli/.DS_Store` tetap diabaikan `.gitignore`.
- `opg-cli` ikut gerbang `core-ci.yml`.

## CP-4: Aturan isi folder

Aturan isi setiap folder tercatat di `data-model.md` pada entitas FolderTanggungJawab.

## Perubahan kontrak

- **Path yang dihentikan**: `scripts/measure-*.sh`, `scripts/svg_audit.py`, `scripts/svglib.py`, `ios-agent/build-core.sh`, `ios-agent/select-core.sh`.
- **Migrasi**: Gunakan kolom "Path tujuan" di `data-model.md`.
- **Rollback**: `git revert 32be033` mengembalikan seluruh path lama.
- **Perubahan terkompatibel**: Tidak ada. Fitur ini hanya memindahkan path eksternal.
