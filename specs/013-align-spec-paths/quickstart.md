# Quickstart: Validasi Penyelarasan Spec

**Feature**: `013-align-spec-paths`

Panduan ini membuktikan fitur bekerja tanpa menjalankan build kode.
Semua perintah dijalankan dari akar repo.

## Prasyarat

```bash
git status --short
grep --version
python3 --version
```

Yang dibutuhkan: `git`, `grep`, dan Python 3.
Skrip audit ada di `~/.agents/skills/docs-governance/scripts/audit-docs.py`.

## Skenario 1 - Peta mencakup semua prefix lama

```bash
grep -rhoE '(opg-core|opg-net|opg-cli|android-agent|ios-agent|desktop-dashboard|remote|scripts|memory|handoff|research|branding)/' \
  specs/001-* specs/002-* specs/003-* specs/004-* specs/005-* \
  specs/006-* specs/009-* specs/010-* specs/011-* specs/012-* \
  --include='*.md' | sort -u
```

Bandingkan hasil dengan tabel `specs/PATH-HISTORY.md`.

Hasil yang diharapkan: setiap prefix di output ada di tabel. Selisih 0. (SC-007)

## Skenario 2 - Catatan historis terpasang

```bash
for f in $(grep -rlE '(opg-core|opg-net|opg-cli|android-agent|ios-agent|desktop-dashboard|remote|scripts|memory|handoff|research|branding)/' \
  specs/001-* specs/002-* specs/003-* specs/004-* specs/005-* \
  specs/006-* specs/009-* specs/010-* specs/011-* specs/012-* \
  --include='*.md'); do
  printf '%s %s\n' "$(grep -c '^> Catatan historis:' "$f")" "$f"
done | grep -v '^1 '
```

Hasil yang diharapkan: tidak ada output. Setiap berkas punya tepat satu catatan. (FR-002, FR-013)

## Skenario 3 - Peta spec 012 tetap utuh

```bash
git diff -U0 -- specs/012-repo-folder-reorg/spec.md specs/012-repo-folder-reorg/data-model.md | grep -E '^[+-]' | grep -vE '^(\+\+\+|---)' | grep -vE '(branding/|assets/brand/|docs/brand/|Catatan historis|^[+-]$)'
```

Hasil yang diharapkan: tidak ada output. Hanya catatan dan referensi merek yang berubah. (SC-004)

## Skenario 4 - Referensi merek

```bash
grep -rn 'branding/' specs/001-* specs/002-* specs/003-* specs/004-* specs/005-* specs/006-* specs/009-* specs/010-* specs/011-* specs/012-* --include='*.md'
```

Hasil yang diharapkan: tidak ada output. (SC-002)

```bash
grep -rhoE '(assets|docs)/brand/[^ )`]+' specs/001-* specs/002-* specs/003-* specs/004-* specs/005-* specs/006-* specs/009-* specs/010-* specs/011-* specs/012-* --include='*.md' | grep -v '\*' | sort -u | while read -r p; do
  test -e "$p" || echo "HILANG: $p"
done
```

Hasil yang diharapkan: tidak ada baris `HILANG`. (SC-003)

## Skenario 5 - Audit dokumentasi

```bash
python3 ~/.agents/skills/docs-governance/scripts/audit-docs.py \
  --root /Users/mac/open-parental-guard --scope full
```

Hasil yang diharapkan: `✓ Deterministic audit passed.` (SC-006)

## Skenario 6 - Tanpa regresi kode

```bash
git diff --stat -- code .github
```

Hasil yang diharapkan: kosong. (SC-005)

## Ringkasan Bukti

| Skenario | Kriteria | Harapan |
|---|---|---|
| 1 | SC-007 | Selisih prefix 0 |
| 2 | FR-002, FR-013 | Setiap berkas 1 catatan |
| 3 | SC-004 | 012 hanya berubah pada merek |
| 4 | SC-002, SC-003 | 0 referensi lama, 0 target hilang |
| 5 | SC-006 | 0 error audit |
| 6 | SC-005 | 0 berkas kode berubah |
