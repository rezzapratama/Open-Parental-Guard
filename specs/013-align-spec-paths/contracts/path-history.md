# Contract: Peta Path dan Catatan Historis

**Feature**: `013-align-spec-paths`
**Version**: 1

## 1. `specs/PATH-HISTORY.md`

Berkas tracked. Memuat tabel berikut.

```markdown
# Path History

Peta path sebelum dan sesudah pemindahan struktur repo 2026-12-19.
Dokumen di `specs/001-012` adalah catatan historis.

| Prefix lama | Tujuan baru | Status | Keterangan |
|---|---|---|---|
| `opg-core/` | `code/opg-core/` | dipindah | Modul Rust inti |
| `opg-net/` | `code/opg-net/` | dipindah | Transport Rust |
| `opg-cli/` | `code/opg-cli/` | dipindah | CLI Rust |
| `android-agent/` | `code/android-agent/` | dipindah | Aplikasi Android |
| `ios-agent/` | `code/ios-agent/` | dipindah | Aplikasi iOS |
| `desktop-dashboard/` | `code/desktop-dashboard/` | dipindah | Dashboard desktop |
| `remote/` | `code/remote/` | dipindah | Shim remote |
| `scripts/` | `code/scripts/` | dipindah | Skrip bantuan |
| `memory/` | `local/ai/memory/` | dipindah | Ingatan agen. Lokal. |
| `handoff/` | `local/ai/handoff/` | dipindah | Serah terima. Lokal. |
| `research/` | `local/notes/research/` | dipindah | Riset. Lokal. |
| `branding/` | `assets/brand/` atau `docs/brand/` | dipindah | Aset merek. Lihat aturan 3. |
```

Aturan:
- Satu prefix hanya muncul satu kali.
- Semua prefix yang ditemukan di `specs/001-012` wajib ada.
- Status hanya `dipindah` atau `dihapus`.

## 2. Format Catatan Historis

Berkas reguler:

```markdown
> Catatan historis: path di dokumen ini adalah keadaan sebelum pemindahan. Peta lama → baru: specs/PATH-HISTORY.md.
```

Berkas di `specs/012-repo-folder-reorg`:

```markdown
> Catatan historis: path non-merek adalah keadaan sebelum pemindahan. Referensi merek sudah dipetakan ke lokasi baru. Peta lama → baru: specs/PATH-HISTORY.md.
```

Ketentuan:
- Tepat satu baris.
- Baris pertama konten. Setelah frontmatter YAML bila ada.
- Bukan tautan Markdown. Path ditulis sebagai kode.
- Tidak ada teks lain yang diubah.

## 3. Pemetaan Merek

Urutan pencarian:

0. Referensi dengan `*` dihapus. Jika berada di baris tabel, hapus baris itu.
1. `docs/branding/<rest>` → `docs/brand/<rest>`
2. `branding/<rest>` → `assets/brand/<rest>`
3. Jika tidak ada → `assets/brand/pagari-saja/final/<rest>`
4. Jika tetap tidak ada → tulis `[dihapus: branding/<rest>]`

Contoh:

| Asal | Target | Alasan |
|---|---|---|
| `docs/branding/pagari-saja/panduan-merek.md` | `docs/brand/pagari-saja/panduan-merek.md` | Dokumentasi merek |
| `branding/pagari-saja/web/favicon.svg` | `assets/brand/pagari-saja/web/favicon.svg` | Aset setara ada |
| `branding/pagari-saja/final/web/og.png` | `assets/brand/pagari-saja/final/web/og.png` | Hanya ada di final |

Target wajib lolos `test -e` sebelum ditulis.

## 4. Kontrak Verifikasi

```bash
# 1. Semua prefix lama tercakup peta
grep -rhoE '(opg-core|opg-net|opg-cli|android-agent|ios-agent|desktop-dashboard|remote|scripts|memory|handoff|research|branding)/' \
  specs/001-* specs/002-* specs/003-* specs/004-* specs/005-* \
  specs/006-* specs/009-* specs/010-* specs/011-* specs/012-* \
  --include='*.md' | sort -u

# 2. Target merek ada
test -e assets/brand/pagari-saja/web/favicon.svg

# 3. Catatan tepat satu per berkas
grep -c '^> Catatan historis:' specs/012-repo-folder-reorg/spec.md

# 3b. 012 hanya berubah pada merek dan catatan
git diff -U0 -- specs/012-repo-folder-reorg/spec.md specs/012-repo-folder-reorg/data-model.md | grep -E '^[+-]' | grep -vE '^(\+\+\+|---)' | grep -vE '(branding/|assets/brand/|docs/brand/|Catatan historis|^[+-]$)'

# 4. Audit dokumentasi
python3 ~/.agents/skills/docs-governance/scripts/audit-docs.py \
  --root /Users/mac/open-parental-guard --scope full

# 5. Tidak ada kode berubah
git diff --stat -- code .github
```

Hasil yang diharapkan:
- Perintah 1 hanya menampilkan prefix yang ada di peta.
- Perintah 2 keluar 0.
- Perintah 3 menampilkan `1`.
- Perintah 4 berakhir tanpa error.
- Perintah 5 kosong.
