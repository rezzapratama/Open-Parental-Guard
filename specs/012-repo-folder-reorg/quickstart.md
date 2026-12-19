> Catatan historis: path non-merek adalah keadaan sebelum pemindahan. Referensi merek sudah dipetakan ke lokasi baru. Peta lama → baru: specs/PATH-HISTORY.md.

# Quickstart: Validasi Repositori Rapi dan Modular (012)

**Tanggal**: 2026-12-18

Panduan ini membuktikan spec 012 dari akhir ke akhir. Jalankan semua perintah dari akar repo.
Rujukan entitas: `data-model.md`. Rujukan kontrak path: `contracts/paths.md`.

## Prasyarat

- `git`, `cargo` (Rust stabil), `bash`, `python3`.
- Working tree bersih: `git status --short` tidak mencetak apa pun.
- Jangan jalankan `cargo` dan uji JVM pada saat yang bersamaan (lihat `memory/FACTS.md`).

## Skenario 1: Struktur folder (FR-002, FR-003, FR-004; SC-002)

```bash
git ls-files docs/brand | grep -v '\.md$'
git ls-files assets | grep -vE '\.(svg|png|ico|html|webmanifest|example)$'
ls scripts
ls ios-agent
```

Hasil yang diharapkan:

- Dua perintah pertama tidak mencetak apa pun.
- `ls scripts` mencetak `brand` dan `diagnostics`.
- `ls ios-agent` mencetak `README.md`, `Pagari`, dan `scripts`.

## Skenario 2: Peta pemindahan (FR-006; SC-001)

```bash
grep -cE '^\| [0-9]+ \|' specs/012-repo-folder-reorg/data-model.md
git show --name-status -M --format= 32be033 | grep -c '^R'
```

Hasil yang diharapkan: kedua perintah mencetak `44`.

## Skenario 3: Referensi ke path lama (FR-007; SC-004)

```bash
git grep -nE 'docs/branding|scripts/(measure-|svg_audit|svglib)|ios-agent/(build-core|select-core)\.sh' -- ':!specs/012-repo-folder-reorg' ':!docs/decisions.md'
```

Hasil yang diharapkan: tidak ada keluaran. `specs/012-repo-folder-reorg/` memuat kolom sumber yang historis. `docs/decisions.md` memuat alasan perubahan yang historis.

## Skenario 4: Gerbang Rust Inti (FR-008, FR-009, FR-010; SC-003)

```bash
cargo fmt --manifest-path opg-core/Cargo.toml --all -- --check
cargo clippy --manifest-path opg-core/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path opg-core/Cargo.toml
cargo fmt --manifest-path opg-net/Cargo.toml --all -- --check
cargo clippy --manifest-path opg-net/Cargo.toml --all-targets -- -D warnings
cargo test --manifest-path opg-net/Cargo.toml
```

Hasil yang diharapkan:

- `cargo fmt --check` tidak mencetak perbedaan.
- `cargo clippy` mencetak `Finished` tanpa galat. Peringatan `unused build dependency` di manifest `opg-core` sudah ada sebelum spec 012.
- `opg-core`: 208 uji lulus, 0 gagal, 4 diabaikan.
- `opg-net`: 12 uji lulus, 0 gagal, 1 diabaikan.

Gerbang Android dan desktop tidak bergantung pada berkas yang berpindah. Jalankan gerbang itu hanya jika perubahan lain menyentuhnya.

## Skenario 5: Skrip bantuan (FR-009)

```bash
for f in scripts/diagnostics/*.sh ios-agent/scripts/*.sh ios-agent/Pagari/build.sh; do bash -n "$f"; done
python3 scripts/brand/svg_audit.py --help
python3 scripts/brand/svg_audit.py assets/brand/pagari-saja/*.svg
```

Hasil yang diharapkan:

- `bash -n` tidak mencetak apa pun untuk lima skrip.
- `--help` mencetak pemakaian `scripts/brand/svg_audit.py`.
- Audit ikon akar berakhir dengan kode keluar 0. Temuan audit berupa saran.

Build iOS lengkap (`./ios-agent/scripts/build-core.sh`) memerlukan toolchain iOS dan UniFFI. Jalankan build itu secara terpisah. Hasil yang diharapkan: `ios-agent/Pagari/Sources/PolicyCore/opg_core.swift` terbentuk kembali.

## Skenario 6: Kebersihan repositori (FR-005; SC-005)

```bash
git ls-files | grep -E '\.DS_Store$|local\.properties$|/node_modules/|/target/|/dist/'
git check-ignore -v .DS_Store android-agent/local.properties opg-core/target/x
git status --short
```

Hasil yang diharapkan: perintah pertama tidak mencetak apa pun. Perintah kedua mencetak tiga aturan pengabaian. Perintah ketiga hanya menunjukkan perubahan yang disengaja.

## Skenario 7: CLI Rust Inti (keputusan D-1)

```bash
git grep -n 'opg-cli/Cargo.toml' -- README.md
git ls-files opg-cli
cargo run -q --manifest-path opg-cli/Cargo.toml -- --help
```

Hasil yang diharapkan: README memuat tiga perintah CLI. Tiga berkas terlacak (`Cargo.lock`, `Cargo.toml`, `src/main.rs`). Bantuan mencetak perintah `info`, `pair-code`, dan `keygen`.
