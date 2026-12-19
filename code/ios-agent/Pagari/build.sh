#!/usr/bin/env bash
# Pilih arsip inti untuk target, lalu bangun/uji.
# Pemakaian: ./build.sh <test|simulator|device>
set -euo pipefail
cd "$(dirname "$0")"

case "${1:-simulator}" in
test)
	../scripts/select-core.sh macos
	OPG_CORE_LIB="$PWD/lib" swift test
	;;
simulator)
	../scripts/select-core.sh simulator
	OPG_CORE_LIB="$PWD/lib" xtool dev build --triple arm64-apple-ios-simulator
	;;
device)
	../scripts/select-core.sh device
	OPG_CORE_LIB="$PWD/lib" xtool dev build
	;;
*)
	echo "Pemakaian: $0 <test|simulator|device>" >&2
	exit 2
	;;
esac
