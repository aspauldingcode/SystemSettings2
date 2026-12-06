#!/usr/bin/env bash
# Watch a System Settings / ExtensionKit pid. Log when it dies.
# Usage:
#   scripts/ss2-watch-pid.sh <pid> [label]
#   scripts/ss2-watch-pid.sh --appex SecurityPrivacyExtension [label]
#
# Prints one line on exit (also appends artifacts/re-errors.log):
#   Extension process `Privacy & Security(69188)` exited.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
LOG_DIR="${SS2_RE_LOG_DIR:-$ROOT/artifacts}"
LOG_FILE="${SS2_RE_ERROR_LOG:-$LOG_DIR/re-errors.log}"
mkdir -p "$LOG_DIR"

label=""
pid=""

if [[ "${1:-}" == "--appex" ]]; then
  pat="${2:?appex name pattern}"
  label="${3:-$pat}"
  pid="$(pgrep -n -f "${pat}.appex/Contents/MacOS" 2>/dev/null || true)"
  if [[ -z "$pid" ]]; then
    pid="$(pgrep -n -f "$pat" 2>/dev/null || true)"
  fi
  if [[ -z "$pid" ]]; then
    echo "ss2-watch-pid: no process matching $pat" >&2
    exit 2
  fi
elif [[ $# -ge 1 ]]; then
  pid="${1:?pid}"
  label="${2:-pid}"
else
  echo "usage: $0 <pid> [label] | $0 --appex <pattern> [label]" >&2
  exit 2
fi

# Friendly Settings labels for known appexes
case "$label" in
  *SecurityPrivacy*|*PrivacySecurity*|Privacy)
    label="Privacy & Security"
    ;;
  *Wallpaper*)
    label="Wallpaper"
    ;;
  *Appearance*)
    label="Appearance"
    ;;
  *Passwords*)
    label="Passwords"
    ;;
  *Lock*Screen*|LockScreen)
    label="Lock Screen"
    ;;
esac

if ! kill -0 "$pid" 2>/dev/null; then
  msg="Extension process \`${label}(${pid})\` exited. (already dead at watch start)"
  printf '%s\n' "$msg" | tee -a "$LOG_FILE" >&2
  exit 1
fi

echo "ss2-watch-pid: watching ${label}(${pid}) → $LOG_FILE" >&2
while kill -0 "$pid" 2>/dev/null; do
  sleep 0.5
done

# Best-effort exit reason from system log (last ~30s)
reason=""
if command -v log >/dev/null 2>&1; then
  reason="$(
    log show --last 30s --style compact 2>/dev/null \
      | rg -i "pid ${pid}|${label}|EXC_|crash|terminated|jetsam|SIGKILL|SIGSEGV" \
      | tail -3 \
      | tr '\n' ' ' \
      || true
  )"
fi

ts="$(date -u +%Y-%m-%dT%H:%M:%SZ)"
msg="Extension process \`${label}(${pid})\` exited."
printf '%s %s\n' "$ts" "$msg" | tee -a "$LOG_FILE" >&2
if [[ -n "$reason" ]]; then
  printf '%s   last-log: %s\n' "$ts" "$reason" | tee -a "$LOG_FILE" >&2
fi
exit 1
