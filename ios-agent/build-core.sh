#!/usr/bin/env bash
# Bangun inti Rust untuk iOS lalu hasilkan binding Swift.
# Artefak .a tidak dikomit; hanya sumber Swift/header yang dihasilkan.
set -euo pipefail
cd "$(dirname "$0")/.."

rustup target add aarch64-apple-ios aarch64-apple-ios-sim >/dev/null

for target in aarch64-apple-ios aarch64-apple-ios-sim; do
	cargo build --manifest-path opg-core/Cargo.toml --release --target "$target"
done

mkdir -p ios-agent/Generated
(
	cd opg-core
	cargo run --quiet --bin uniffi-bindgen -- generate \
		--library target/aarch64-apple-ios-sim/release/libopg_core.a \
		--language swift \
		--out-dir ../ios-agent/Generated
)

echo "Binding Swift ditulis ke ios-agent/Generated."
echo "Arsip statis ada di opg-core/target/<target>/release/libopg_core.a."
