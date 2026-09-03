#!/usr/bin/env bash
# Build arm64e SwiftUI recursive view-dump dylib for System Settings inject.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
OUT_DIR="${1:-$ROOT/target/debug}"
mkdir -p "$OUT_DIR"
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$OUT_DIR/libss2_swiftui_dump.dylib"
OBJ="$OUT_DIR/ss2_swiftui_ctor.o"
SWIFTOBJ="$OUT_DIR/SS2SwiftUIDump.o"

MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}"
TARGET="arm64e-apple-macosx${MACOSX_DEPLOYMENT_TARGET}"

swiftc -c -parse-as-library -O -target "$TARGET" \
  -framework AppKit -framework ApplicationServices \
  -o "$SWIFTOBJ" \
  "$HERE/SS2SwiftUIDump.swift"

clang -c -arch arm64e -O2 -o "$OBJ" "$HERE/ss2_swiftui_ctor.c"

clang -arch arm64e -dynamiclib -O2 \
  -framework AppKit -framework ApplicationServices -framework Foundation \
  -o "$OUT" "$SWIFTOBJ" "$OBJ"

codesign -s - -f "$OUT" >/dev/null
file "$OUT"
echo "built $OUT"
