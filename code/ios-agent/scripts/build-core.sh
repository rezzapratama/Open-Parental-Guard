#!/usr/bin/env bash
# Bangun inti Rust untuk iOS dan macOS, lalu hasilkan binding Swift.
# Arsip .a tidak dikomit; pilih per target dengan select-core.sh.
set -euo pipefail
cd "$(dirname "$0")/../.."

rustup target add aarch64-apple-ios aarch64-apple-ios-sim >/dev/null

# macOS: uji unit Swift berjalan di host.
cargo build --manifest-path opg-core/Cargo.toml --release

# Samakan versi minimum dengan Package.swift (iOS 17).
export IPHONEOS_DEPLOYMENT_TARGET=17.0
for target in aarch64-apple-ios aarch64-apple-ios-sim; do
	cargo build --manifest-path opg-core/Cargo.toml --release --target "$target"
done

out="$(mktemp -d)"
trap 'rm -rf "$out"' EXIT
(
	cd opg-core
	cargo run --quiet --bin uniffi-bindgen -- generate \
		--library target/aarch64-apple-ios-sim/release/libopg_core.a \
		--language swift \
		--out-dir "$out"
)
cp "$out/opg_core.swift" ios-agent/Pagari/Sources/PolicyCore/
cp "$out/opg_coreFFI.h" ios-agent/Pagari/Sources/opg_coreFFI/
cp "$out/opg_coreFFI.modulemap" ios-agent/Pagari/Sources/opg_coreFFI/module.modulemap

echo "Binding Swift ditulis ke ios-agent/Pagari/Sources."
echo "Arsip statis ada di opg-core/target/<target>/release/libopg_core.a."
echo "Lalu jalankan ios-agent/scripts/select-core.sh <macos|simulator|device>."
