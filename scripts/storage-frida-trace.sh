#!/usr/bin/env bash
# Attach Frida to Storage.appex + StorageManagementService while Storage pane is open.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SCRIPT="$ROOT/crates/system-settings-hook/native/trace-storage-stm.js"
LOG="${SS2_FRIDA_LOG:-/tmp/ss2-frida-storage.log}"
FRIDA="${FRIDA:-frida}"

if ! command -v "$FRIDA" >/dev/null; then
  if command -v nix >/dev/null; then
    exec nix shell nixpkgs#frida-tools --command bash "$0" "$@"
  fi
  echo "frida not found; install frida-tools or use nix develop" >&2
  exit 1
fi

: >"$LOG"
osascript -e 'tell application "System Settings" to quit' 2>/dev/null || true
sleep 1
open "x-apple.systempreferences:com.apple.settings.Storage" 2>/dev/null &
APPEX=""
for _ in $(seq 1 40); do
  APPEX=$(pgrep -f '/Extensions/Storage.appex/' | head -1 || true)
  [[ -n "$APPEX" ]] && break
  sleep 0.25
done
SVC=""
for _ in $(seq 1 30); do
  SVC=$(pgrep -f 'PlugIns/StorageManagementService$' | head -1 || true)
  [[ -n "$SVC" ]] && break
  sleep 0.25
done

echo "log=$LOG" >&2
if [[ -z "$APPEX" ]]; then
  echo "Storage.appex never appeared" >&2
  exit 1
fi
echo "attach appex=$APPEX svc=${SVC:-none}" >&2
"$FRIDA" -p "$APPEX" -l "$SCRIPT" -q >>"$LOG" 2>&1 &
FA=$!
if [[ -n "$SVC" ]]; then
  "$FRIDA" -p "$SVC" -l "$SCRIPT" -q >>"$LOG" 2>&1 &
  FB=$!
fi
echo "waiting 90s for STM callbacks…" >&2
sleep 90
kill "$FA" ${FB:-} 2>/dev/null || true
wait 2>/dev/null || true
echo "--- trace tail ---" >&2
tail -80 "$LOG"