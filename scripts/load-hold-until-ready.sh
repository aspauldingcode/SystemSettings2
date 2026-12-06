#!/usr/bin/env bash
# Poll host load; emit wake sentinels for the agent. No user input required.
# READY when load1 <= factor*ncpu; otherwise periodic HOLD heartbeats.
set -euo pipefail

FACTOR="${LOAD_FACTOR:-1.5}"
HOLD_SLEEP="${HOLD_SLEEP:-120}"   # seconds between checks while high
READY_ONCE="${READY_ONCE:-1}"     # exit after first READY
PURPOSE="${LOAD_PURPOSE:-ss2-continue}"
PROMPT_READY="${LOAD_PROMPT_READY:-Recheck uptime; if still safe run scripts/wait-for-load.sh --once then continue SystemSettings2: cargo check -p system-settings -j4 if needed; next 27.2 gap from docs/AGENT-PROGRESS.md. Re-arm load-hold-until-ready.sh if load spikes again. Do not ask the user.}"
PROMPT_HOLD="${LOAD_PROMPT_HOLD:-Load still high — re-arm or keep waiting via scripts/load-hold-until-ready.sh. Do not start cargo. Do not ask the user.}"

ncpu=$(sysctl -n hw.ncpu)
limit=$(awk -v n="$ncpu" -v f="$FACTOR" 'BEGIN { printf "%.2f", n*f }')

load1() {
  uptime | awk -F'load average[s]?: ' '{
    gsub(/,/,"",$2);
    split($2,a," ");
    print a[1]+0
  }'
}

echo "LOAD_HOLD_START purpose=$PURPOSE ncpu=$ncpu limit=$limit hold_sleep=$HOLD_SLEEP"

while true; do
  l=$(load1)
  ok=$(awk -v l="$l" -v lim="$limit" 'BEGIN { print (l+0 <= lim+0) ? 1 : 0 }')
  ts=$(date -u +%Y-%m-%dT%H:%M:%SZ)
  if [[ "$ok" == "1" ]]; then
    echo "AGENT_LOAD_READY_${PURPOSE} {\"ts\":\"$ts\",\"load1\":$l,\"limit\":$limit,\"prompt\":\"$PROMPT_READY\"}"
    if [[ "$READY_ONCE" == "1" ]]; then
      exit 0
    fi
  else
    echo "AGENT_LOAD_HOLD_${PURPOSE} {\"ts\":\"$ts\",\"load1\":$l,\"limit\":$limit,\"prompt\":\"$PROMPT_HOLD\"}"
  fi
  sleep "$HOLD_SLEEP"
done
