#!/usr/bin/env bash
# 24-hour time user-plist round-trip. Restores 12-hour. Does not touch timezone.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SS2="${SS2:-$ROOT/target/debug/ss2}"
if [[ ! -x "$SS2" ]]; then
  SS2="$(cd "$ROOT" && ~/.cargo/bin/cargo build -p ss2 --quiet && echo "$ROOT/target/debug/ss2")"
fi

fail=0
assert_eq() {
  local key="$1" want="$2"
  local got
  got="$("$SS2" get date-time "$key" | sed -n "s/^${key}=//p")"
  if [[ "$got" != "$want" ]]; then
    echo "FAIL $key: got='$got' want='$want'"
    fail=1
  else
    echo "ok   $key=$got"
  fi
}

echo "=== baseline ==="
"$SS2" get date-time
assert_eq 24-hour-time off

echo "--- 24-hour-time on ---"
"$SS2" set date-time 24-hour-time on >/dev/null
assert_eq 24-hour-time on
"$SS2" set date-time 24-hour-time off >/dev/null
assert_eq 24-hour-time off

if "$SS2" set date-time timezone America/New_York >/dev/null 2>&1; then
  echo "FAIL timezone SET must stay GET"
  fail=1
fi

if [[ "$fail" -ne 0 ]]; then
  echo "PROVE FAILED"
  exit 1
fi
echo "PROVE OK"
