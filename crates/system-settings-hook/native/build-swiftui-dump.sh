#!/usr/bin/env bash
# Build arm64e SwiftUI recursive view-dump dylib for System Settings inject.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
OUT_DIR="${1:-$ROOT/target/debug}"
mkdir -p "$OUT_DIR"
HERE="$(cd "$(dirname "$0")" && pwd)"
OUT="$OUT_DIR/libss2_swiftui_dump.dylib"
OBJ="$OUT_DIR/ss2_swiftui_ctor.o"

MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-14.0}"
TARGET="arm64e-apple-macosx${MACOSX_DEPLOYMENT_TARGET}"

xcrun clang -c -arch arm64e -O2 \
  -mmacosx-version-min="$MACOSX_DEPLOYMENT_TARGET" \
  -o "$OBJ" "$HERE/ss2_swiftui_ctor.c"

# Let the Swift driver perform the final link. Linking the Swift object with
# clang produced an invalid arm64e Swift class metadata pointer and caused
# libobjc to PAC-trap in readClass() while mapping this image.
xcrun swiftc -parse-as-library -O -target "$TARGET" \
  -module-name SS2SwiftUIDump -emit-library \
  -framework AppKit -framework ApplicationServices -framework Foundation \
  -o "$OUT" "$HERE/SS2SwiftUIDump.swift" "$OBJ"

codesign -s - -f "$OUT" >/dev/null
file "$OUT"
echo "built $OUT"
