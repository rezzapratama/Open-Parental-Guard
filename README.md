<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi-reversed.svg">
    <img src="assets/brand/pagari-saja/lockups/kombinasi/pagari-saja-lockup-kombinasi.svg" alt="Pagari Saja" width="640">
  </picture>
</p>

# Pagari Saja

**Kontrol orang tua (parental control) gratis, open source, tanpa server berbayar.**
Berjalan di Android dan desktop (Windows/macOS/Linux); agen iOS awal tersedia. Antarmuka utama bahasa Indonesia.

[![Lisensi: MPL-2.0](https://img.shields.io/badge/lisensi-MPL--2.0-brightgreen.svg)](LICENSE)
[![Core CI](https://github.com/rezzapratama/Pagari-Saja/actions/workflows/core-ci.yml/badge.svg)](../../actions/workflows/core-ci.yml)

> **Status:** pra-rilis / aktif dibangun. Belum untuk produksi. Lihat [Status & keterbatasan](#status--keterbatasan).

---

## Tujuan

Memberi orang tua alat pemantauan dan pembatasan perangkat anak yang **100% gratis** — tanpa langganan, tanpa fitur berbayar, dan **tanpa server milik developer**. Satu-satunya biaya yang mungkin timbul adalah hal di luar proyek ini: akun Apple/Google Play (bila nanti rilis ke store) dan kuota internet pengguna.

## Prinsip inti

- **Tanpa server (RP0).** Antarperangkat terhubung langsung: LAN (mDNS) lebih dulu, lalu P2P terenkripsi end-to-end. Tidak ada biaya server karena tidak ada server developer.
- **Local-first.** Semua data (lokasi, riwayat, laporan, obrolan) hanya tersimpan di perangkat pengguna. Tidak ada backup otomatis ke cloud.
- **Terenkripsi end-to-end.** Kunci dibuat saat *pairing* dan tidak pernah keluar dari perangkat.
- **Terbuka.** Kode sumber bisa dibaca siapa pun. Keamanan bertumpu pada desain yang benar (proteksi konfigurasi/PIN, proses, transparansi data), bukan pada kerahasiaan kode.

## Arsitektur ringkas

```
Inti bersama (Rust)
  opg-core · opg-net
    │  crypto E2E · pairing · transport RP0 · policy · storage
    │
    ├─ UniFFI ──────► Android (Kotlin) ──► shim native: Accessibility, VPN, DeviceOwner
    │                 iOS (Swift) ──────► agen awal: pairing, aturan, evaluasi lokal
    ├─ link Rust ───► Desktop (Tauri) ───► Windows · macOS · Linux
    └─ link Rust ───► opg-cli (Rust)
```

- **Inti ditulis sekali dalam Rust** (`opg-core`, `opg-net`) dan dibagikan ke semua platform. Android memakai **UniFFI**. Desktop dan CLI menaut crate Rust langsung. Logika yang sensitif (kripto, protokol) hidup di sini.
- **Shim native tipis** hanya untuk API sistem per-OS (AccessibilityService, UsageStats, VpnService, DeviceOwner di Android).
- **Dashboard orang tua** memakai **Tauri** (satu basis kode untuk Windows/macOS/Linux).
- **iOS** agen awal ada di `code/ios-agent/`: pairing, Keychain, tarik aturan, dan evaluasi lokal lewat UniFFI. Penegakan aplikasi menunggu entitlement Family Controls dari Apple.

Detail keputusan arsitektur ada di [`docs/`](docs/) dan dokumen spesifikasi proyek.

## Status & keterbatasan

Yang sudah ada:

| Modul | Status |
|---|---|
| Inti kripto E2E (X25519 + XChaCha20-Poly1305, HKDF) | selesai, teruji |
| Pairing (SPAKE2, kode 6 digit, lockout) | selesai, teruji |
| Transport LAN (TCP + framing, mDNS) | inti selesai; multicast live belum diuji |
| Dashboard desktop (Tauri) | tertaut ke `opg-core` dan `opg-net` |
| Android agent | sedang berjalan |
| iOS agent | agen awal: pairing, tarik aturan, evaluasi lokal; penegakan menunggu Family Controls |
| Fitur produk (M5 lokasi/SOS, M6 filter web, ringkasan notifikasi) | dasar ada, belum lengkap |
| CLI `opg-cli` | `info`, `pair-code`, `keygen` |

**Keterbatasan yang diketahui:**

- **iOS** paling terbatas: banyak kemampuan dibatasi oleh aturan Apple (Family Controls), bukan oleh biaya. Fitur yang tidak mungkin di suatu platform dicatat terbuka di *Matriks Kesetaraan Fitur* beserta alasannya.
- **Android 12+**: titik privasi kamera/mik dan indikator cast dipaksa OS dan tidak bisa ditekan aplikasi biasa.
- Transport saat ini **LAN-only**; jalur WAN (WebRTC/Nostr/Tor) dan lapisan opsional Tailscale menyusul.

## Membangun

> Bagian build aplikasi penuh masih eksperimental. Yang stabil dan teruji saat ini adalah **inti Rust**.

### Inti Rust (stabil)

Butuh [Rust stable](https://rustup.rs). Dari akar repo:

```bash
cargo test  --manifest-path code/opg-core/Cargo.toml
cargo test  --manifest-path code/opg-net/Cargo.toml
cargo clippy --manifest-path code/opg-core/Cargo.toml --all-targets -- -D warnings
cargo fmt   --manifest-path code/opg-core/Cargo.toml --all -- --check
```

### Android (eksperimental)

Butuh Android Studio + NDK. `.so` dibangun lewat Gradle + `cargo-ndk` dari `opg-core`. Belum terverifikasi end-to-end di repo ini.

### Desktop / Tauri (eksperimental)

Butuh toolchain Tauri (lihat [tauri.app](https://tauri.app/start/prerequisites/)). Dashboard menaut `opg-core` dan `opg-net`; build penuh masih eksperimental.

### CLI

```bash
cargo run --manifest-path code/opg-cli/Cargo.toml -- info
cargo run --manifest-path code/opg-cli/Cargo.toml -- pair-code
cargo run --manifest-path code/opg-cli/Cargo.toml -- keygen
```

## Kontribusi

Baca **[CONTRIBUTING.md](CONTRIBUTING.md)** dan **[CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)**. Mulai dari issue berlabel [`good-first-issue`](https://github.com/rezzapratama/Pagari-Saja/issues?q=is%3Aissue+is%3Aopen+label%3Agood-first-issue).

## Keamanan

Menemukan celah? **Jangan buka issue publik.** Ikuti alur pelaporan privat di **[SECURITY.md](SECURITY.md)**.

## Lisensi

[Mozilla Public License 2.0](LICENSE) — copyleft tingkat-file, menjaga inti tetap terbuka dan tetap kompatibel dengan distribusi App Store.
