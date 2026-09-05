#!/usr/bin/env bash
# Modifier Keys GET (IOHID pairs empty = identity). No writes — hidutil set does not persist.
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
  got="$("$SS2" get keyboard "$key" | sed -n "s/^${key}=//p")"
  if [[ "$got" != "$want" ]]; then
    echo "FAIL $key: got='$got' want='$want'"
    fail=1
  else
    echo "ok   $key=$got"
  fi
}

echo "=== modifier GET identity ==="
assert_eq modifier-caps-lock caps-lock
assert_eq modifier-control control
assert_eq modifier-option option
assert_eq modifier-command command
assert_eq modifier-globe globe

if "$SS2" set keyboard modifier-caps-lock control >/dev/null 2>&1; then
  echo "FAIL modifier SET must stay GET"
  hidutil property --set '{"HIDKeyboardModifierMappingPairs":[]}' >/dev/null || true
  fail=1
fi

if [[ "$fail" -ne 0 ]]; then
  echo "PROVE FAILED"
  exit 1
fi
echo "PROVE OK"
