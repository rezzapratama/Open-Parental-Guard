# Rekomendasi proteksi `main` & setelan repo

Beberapa setelan di bawah **tidak bisa diterapkan otomatis dari sesi otomatis** (proxy menolak penulisan setelan repo), jadi ini ditulis sebagai rekomendasi untuk dijalankan **maintainer** lewat UI GitHub.

## 1. Proteksi branch `main` (branch protection / ruleset)

**Settings → Branches → Add branch ruleset** (atau *Branch protection rules*), target `main`:

- ✅ **Require a pull request before merging** — tidak ada push langsung ke `main`.
  - ✅ Require approvals: **1** (minimal).
  - ✅ Dismiss stale approvals saat ada commit baru.
- ✅ **Require status checks to pass before merging**
  - Wajib: **`fmt · clippy · test`** (job dari workflow *Core CI*).
  - ✅ Require branches to be up to date before merging.
- ✅ **Require conversation resolution before merging.**
- ✅ **Block force pushes.**
- ✅ **Restrict deletions** (cegah hapus `main` tak sengaja).
- (Opsional) Require signed commits — bila tim nyaman mengelola kunci GPG/SSH.

> Catatan: status check `fmt · clippy · test` baru muncul sebagai pilihan **setelah** workflow pernah berjalan sekali di repo (setelah PR infra ini ter-merge/ter-push).

## 2. Setelan repositori (perlu maintainer)

Semua ini adalah *repository settings write* yang diblokir untuk otomatisasi:

### a. Rename repo → `pagari-saja`
**Settings → General → Repository name** → ubah `Open-Parental-Guard` menjadi **`pagari-saja`** → *Rename*.
GitHub otomatis membuat redirect dari nama lama, jadi remote/klon lama tetap jalan. Setelah rename, perbarui `origin` lokal bila perlu:
```bash
git remote set-url origin https://github.com/rezzapratama/pagari-saja.git
```

### b. Deskripsi & topics
**Settings / halaman repo (ikon gear di kanan atas "About")**:
- **Deskripsi:** `Kontrol orang tua gratis & open source — tanpa server, local-first, privasi utama. Android, iOS, desktop.`
- **Topics (saran):** `parental-control`, `open-source`, `local-first`, `privacy`, `end-to-end-encryption`, `rust`, `uniffi`, `tauri`, `android`, `indonesia`, `serverless`, `self-hosted`
  - Hapus topik lama yang terlalu generik (cluster `parental-controls-*`) bila mau fokus.

### c. Aktifkan fitur keamanan & komunitas
- **Settings → Code security → Private vulnerability reporting: Enable** (dipakai di SECURITY.md & template issue).
- **Settings → General → Features → Discussions: Enable** (ditautkan di template issue `config.yml`).
- Pastikan **Issues** aktif.

### d. Lisensi di manifest crate
Manifest Rust (`opg-core/Cargo.toml`, `opg-net/Cargo.toml`) masih `license = "MIT"`. Selaraskan ke `license = "MPL-2.0"` saat branch core berikutnya (area tim core, bukan infra).

## Kenapa tidak diterapkan di sini

Sesi otomatis ini dibatasi: API GitHub menolak penulisan setelan repo (`"Repository settings writes are not permitted through this proxy"`) dan proteksi branch. Pembuatan **label** dan semua **file** (via PR) tetap bisa dan sudah dikerjakan.
