# Proteksi `main` & tata kelola repo

> **Status (2026-12-13): sudah diterapkan.** Repo sudah di-rename ke `Pagari-Saja`, deskripsi/topics diperbarui, Private Vulnerability Reporting + Discussions aktif, dan proteksi branch `main` terpasang (1 approval + status check CI + blokir force-push & deletion). Dokumen ini jadi referensi tata kelola + mencatat satu jebakan yang perlu dibereskan (lihat di bawah).

## ✅ Deadlock `build` sudah dibereskan (shim required-but-skipped)

**Riwayat jebakan.** `build` dulu berasal dari `android.yml`/`rust.yml` (keduanya job bernama `build` + **`paths:` filter**). Pada PR yang tak menyentuh `android-agent/`/`desktop-dashboard/`, workflow itu **tidak jalan** → required check `build` menggantung *"Expected/pending"* → PR tak bisa merge. Karena itu `build` sempat dihapus dari required checks.

**Solusi (opsi 2 — shim).** Ditambah `.github/workflows/build-gate.yml`: job **`build`** yang **selalu** jalan di tiap PR & push ke `main`, **tanpa path-filter**, dan langsung lapor sukses (gerbang no-op). Build platform nyata dipindah ke nama unik supaya konteks `build` tak bentrok:

- `android.yml` → job **`android-build`** (tetap path-filtered, non-blocking).
- `rust.yml` → job **`desktop-build`** (tetap path-filtered, non-blocking).

Dengan begitu konteks `build` hanya dimiliki shim dan selalu hijau di semua PR.

**Aksi maintainer (Rezza) — setelan repo, tak bisa dari CI/thread:** tambahkan kembali **`build`** ke daftar *required status checks* `main` (di samping `fmt · clippy · test`). Setelah itu `build` aman sebagai required karena shim menjaminnya selalu terlapor.

### Gerbang keamanan baru (opsional dijadikan required)

`.github/workflows/security.yml` (selalu jalan, tanpa path-filter):

- `secret-scan (gitleaks)` — menolak rahasia ketanam; aturan di `.gitleaks.toml`, mirror lokal di `.pre-commit-config.yaml`.
- `supply-chain (deny · sbom)` — `cargo-deny` (kebijakan `deny.toml`; DB advisory RustSec sama seperti cargo-audit, mencakup advisories+bans+licenses+sources) + SBOM CycloneDX sebagai artefak.

Boleh dijadikan required nanti setelah terbukti stabil di beberapa PR (nama check: `secret-scan (gitleaks)` dan `supply-chain (deny · sbom)`).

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

Manifest Rust (`opg-core/Cargo.toml`, `opg-net/Cargo.toml`) masih `license = "MIT"`. Selaraskan ke `license = "MPL-2.0"` di branch core berikutnya (area tim core, bukan infra).
