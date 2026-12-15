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

## Bangun `.so` Android manual

Otomasi `cargo-ndk` belum ada. Bangun per ABI dengan NDK, lalu salin hasilnya:

```bash
NDK="$HOME/Library/Android/sdk/android-ndk-r27c"
TC="$NDK/toolchains/llvm/prebuilt/darwin-x86_64"
CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$TC/bin/aarch64-linux-android26-clang" \
  cargo build --release --target aarch64-linux-android
# armv7-linux-androideabi -> armv7a-linux-androideabi26-clang
# x86_64-linux-android   -> x86_64-linux-android26-clang
cp target/<triple>/release/libopg_core.so \
  ../android-agent/app/src/main/jniLibs/<abi>/libopg_core.so
```

Jalankan ulang setiap simbol UniFFI berubah, bersama regenerasi binding.

## Catatan latch downtime

`PolicyEngine` menyimpan `until_elapsed_ms` saat downtime aktif. Latch membuat blokir bertahan walaupun jam lokal mundur keluar jadwal. Latch hilang saat waktu monotonik melewati batas atau aturan baru berhasil diganti.
