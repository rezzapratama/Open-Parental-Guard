# Proteksi `main` & tata kelola repo

> **Status (2026-12-13): sudah diterapkan.** Repo sudah di-rename ke `Pagari-Saja`, deskripsi/topics diperbarui, Private Vulnerability Reporting + Discussions aktif, dan proteksi branch `main` terpasang (1 approval + status check CI + blokir force-push & deletion). Dokumen ini jadi referensi tata kelola + mencatat satu jebakan yang perlu dibereskan (lihat di bawah).

## ⚠️ Perlu dibereskan: required check `build` memblokir PR dokumen

Proteksi `main` mewajibkan dua status check: **`build`** dan **`fmt · clippy · test`**.

- `fmt · clippy · test` → dari `.github/workflows/core-ci.yml` (PR ini). Jalan di **setiap** PR. ✅
- `build` → dari workflow di branch kode (`android.yml` job `build`, `rust.yml` job `build`). Keduanya punya **`paths:` filter** sehingga **tidak jalan** pada PR yang tidak menyentuh `android-agent/` atau `desktop-dashboard/` — mis. PR dokumen/infra. GitHub menganggap required check yang tak jalan sebagai *"Expected / pending"* → PR **tidak bisa merge**.

Akibatnya setiap PR dokumen akan macet menunggu `build`.

**Rekomendasi (pilih satu, perlu maintainer karena ini setelan repo):**

1. **(Disarankan)** Jadikan required hanya check yang jalan di semua PR: **`fmt · clippy · test`**. Hapus `build` dari daftar required sampai ada workflow build yang jalan tanpa path-filter di `main`.
2. Atau: tambah job "build" yang selalu lapur sukses saat path-nya tak tersentuh (pola *required-but-skipped shim*), lalu `build` aman jadi required.

Selama belum dibereskan, PR dokumen (termasuk PR #3) akan `blocked` pada `build` meski CI inti hijau.

## Setelan proteksi `main` (referensi)

**Settings → Branches / Rulesets**, target `main`:

- ✅ Require a pull request before merging — tanpa push langsung.
  - ✅ Require approvals: **1**.
  - ✅ Dismiss stale approvals saat ada commit baru.
- ✅ Require status checks to pass — **`fmt · clippy · test`** (lihat catatan `build` di atas).
  - ✅ Require branches to be up to date before merging.
- ✅ Require conversation resolution before merging.
- ✅ Block force pushes.
- ✅ Restrict deletions.
- (Opsional) Require signed commits.

## Setelan repo lain (sudah diterapkan)

- Nama repo: **`Pagari-Saja`** (nama lama auto-redirect).
- **Deskripsi + topics**: branding baru.
- **Private vulnerability reporting**: aktif (dipakai SECURITY.md & template issue).
- **Discussions**: aktif (ditautkan di `config.yml`).

## Catatan lisensi crate

Manifest Rust (`code/opg-core/Cargo.toml`, `code/opg-net/Cargo.toml`) masih `license = "MIT"`. Selaraskan ke `license = "MPL-2.0"` di branch core berikutnya (area tim core, bukan infra).
