#!/usr/bin/env bash
# Salin arsip inti untuk target build ke ios-agent/Pagari/lib/libopg_core.a.
# SwiftPM hanya punya satu jalur linker, sedangkan arsip beda per platform.
set -euo pipefail
cd "$(dirname "$0")/../.."

case "${1:-}" in
macos) src=opg-core/target/release/libopg_core.a ;;
simulator) src=opg-core/target/aarch64-apple-ios-sim/release/libopg_core.a ;;
device) src=opg-core/target/aarch64-apple-ios/release/libopg_core.a ;;
*)
	echo "Pemakaian: $0 <macos|simulator|device>" >&2
	exit 2
	;;
esac

[ -f "$src" ] || {
	echo "Arsip belum ada: $src. Jalankan ios-agent/scripts/build-core.sh dulu." >&2
	exit 1
}

mkdir -p ios-agent/Pagari/lib
cp "$src" ios-agent/Pagari/lib/libopg_core.a
echo "libopg_core.a <- $src"
