#!/usr/bin/env bash
# Wait until 1-minute load average is safe relative to hw.ncpu.
# Exit 0 when safe; 1 on timeout; 2 on bad args.
#
# Usage:
#   scripts/wait-for-load.sh
#   scripts/wait-for-load.sh --factor 1.5 --max-min 45
#   scripts/wait-for-load.sh --once   # check only, no sleep

set -euo pipefail

FACTOR=1.5
MAX_MIN=45
ONCE=0
START_SLEEP=30
MAX_SLEEP=300

while [[ $# -gt 0 ]]; do
  case "$1" in
    --factor) FACTOR="$2"; shift 2 ;;
    --max-min) MAX_MIN="$2"; shift 2 ;;
    --once) ONCE=1; shift ;;
    -h|--help)
      sed -n '1,12p' "$0"
      exit 0
      ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done

ncpu=$(sysctl -n hw.ncpu)
# awk for float compare
safe_limit=$(awk -v n="$ncpu" -v f="$FACTOR" 'BEGIN { printf "%.2f", n * f }')

load1() {
  # macOS: "load averages: x y z" or "load average: x, y, z"
  uptime | awk -F'load average[s]?: ' '{
    gsub(/,/,"",$2);
    split($2,a," ");
    print a[1]+0
  }'
}

deadline=$(( $(date +%s) + MAX_MIN * 60 ))
sleep_s=$START_SLEEP

while true; do
  l=$(load1)
  ok=$(awk -v l="$l" -v lim="$safe_limit" 'BEGIN { print (l <= lim) ? 1 : 0 }')
  echo "wait-for-load: load1=$l limit=$safe_limit (ncpu=$ncpu x $FACTOR) ok=$ok"
  if [[ "$ok" == "1" ]]; then
    exit 0
  fi
  if [[ "$ONCE" == "1" ]]; then
    exit 1
  fi
  now=$(date +%s)
  if (( now >= deadline )); then
    echo "wait-for-load: timed out after ${MAX_MIN}m (still load1=$l)" >&2
    exit 1
  fi
  # do not overrun deadline
  remain=$(( deadline - now ))
  if (( sleep_s > remain )); then
    sleep_s=$remain
  fi
  echo "wait-for-load: sleeping ${sleep_s}s"
  sleep "$sleep_s"
  # backoff
  sleep_s=$(( sleep_s * 3 / 2 ))
  if (( sleep_s > MAX_SLEEP )); then
    sleep_s=$MAX_SLEEP
  fi
done
