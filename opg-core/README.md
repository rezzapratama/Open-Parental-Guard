# opg-core

Inti bersama **Pagari Saja** (Open Parental Guard). Logika non-OS ditulis & diuji
sekali di Rust, dipakai semua platform via UniFFI (Kotlin/Swift) dan sebagai crate
langsung oleh desktop (Tauri).

## Status: M0 (scaffold)
- `crypto` — keypair X25519 per perangkat, seal/open E2E (ChaCha20-Poly1305). ✅ unit test
- `pairing` — kode pairing 6 digit acak-kriptografis. ✅ unit test
- UniFFI scaffolding aktif; binding Kotlin tergenerate dari library.

Modul berikutnya (lihat dokumen desain): transport RP0, sync CRDT, policy, storage.

## Uji
```bash
cargo test
```

## Generate binding Kotlin
```bash
cargo build
cargo run --bin uniffi-bindgen -- generate \
  --library target/debug/libopg_core.so --language kotlin --out-dir bindings/kotlin
```
(Swift: `--language swift`.)
