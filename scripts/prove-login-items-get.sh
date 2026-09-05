#!/usr/bin/env bash
# Login Items GET-only. Does not add/remove items or flip background agents.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SS2="${SS2:-$ROOT/target/debug/ss2}"
if [[ ! -x "$SS2" ]]; then
  SS2="$(cd "$ROOT" && ~/.cargo/bin/cargo build -p ss2 --quiet && echo "$ROOT/target/debug/ss2")"
fi

fail=0
got="$("$SS2" get login-items)"
echo "$got"

open_at="$(printf '%s\n' "$got" | sed -n 's/^open-at-login=//p')"
if [[ "$open_at" != *Beeper* ]]; then
  echo "FAIL open-at-login missing Beeper: $open_at"
  fail=1
else
  echo "ok   open-at-login=$open_at"
fi

background="$(printf '%s\n' "$got" | sed -n 's/^background=//p')"
if ! [[ "$background" =~ ^[0-9]+$ ]] || [[ "$background" -lt 1 ]]; then
  echo "FAIL background count: $background"
  fail=1
else
  echo "ok   background=$background"
fi

items="$(printf '%s\n' "$got" | sed -n 's/^items=//p')"
if ! [[ "$items" =~ ^[0-9]+$ ]] || [[ "$items" -lt 1 ]]; then
  echo "FAIL items count: $items"
  fail=1
else
  echo "ok   items=$items"
fi

if "$SS2" set login-items open-at-login run >/dev/null 2>&1; then
  echo "FAIL login-items SET must stay GET"
  fail=1
fi

if [[ "$fail" -ne 0 ]]; then
  echo "PROVE FAILED"
  exit 1
fi
echo "PROVE OK"
