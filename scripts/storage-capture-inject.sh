#!/usr/bin/env bash
# Capture latest inject SwiftUI dump after opening General → Storage.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
DEST="$ROOT/artifacts/storage/stm-inject-swiftui.txt"
DUMP_DIR="$ROOT/artifacts/view-dumps"
mkdir -p "$ROOT/artifacts/storage"
latest=""
for f in $(ls -t "$DUMP_DIR"/storage-*-swiftui.txt 2>/dev/null); do
  if rg -q 'id=CategoryRow-' "$f" 2>/dev/null; then
    latest="$f"
    break
  fi
done
if [[ -z "$latest" ]]; then
  latest="$(ls -t "$DUMP_DIR"/storage-*-swiftui.txt 2>/dev/null | head -1 || true)"
fi
if [[ -z "$latest" ]]; then
  echo "no storage-*-swiftui.txt in $DUMP_DIR — inject Settings first" >&2
  exit 1
fi
if ! rg -q 'id=CategoryRow-' "$latest" 2>/dev/null; then
  echo "warn: $latest has no CategoryRow-* (STM still sizing?) — archive anyway" >&2
fi
{
  echo "# Captured $(date -u +%Y-%m-%dT%H:%MZ) from $latest"
  echo "# Live Settings Storage pane — host AX; STM-backed rows (CategoryRow-*)."
  cat "$latest"
} >"$DEST"
echo "wrote $DEST"