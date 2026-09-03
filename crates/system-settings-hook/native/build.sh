#!/usr/bin/env bash
# Build arm64e inject dylib (System Settings is arm64e; Rust cdylib is arm64-only).
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/../../.." && pwd)"
OUT_DIR="${1:-$ROOT/target/debug}"
mkdir -p "$OUT_DIR"
SRC="$(cd "$(dirname "$0")" && pwd)/ss2_hook.m"
OUT="$OUT_DIR/libss2_hook.dylib"
clang -arch arm64e -dynamiclib -fobjc-arc -O2 \
  -framework AppKit -framework ApplicationServices -framework CoreFoundation -framework Foundation \
  -o "$OUT" "$SRC"
codesign -s - -f "$OUT" >/dev/null
file "$OUT"
echo "built $OUT"
