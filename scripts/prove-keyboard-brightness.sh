#!/usr/bin/env bash
# Keyboard backlight slider via KeyboardBrightnessClient. Restores low.
# Does not change display brightness.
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

echo "=== baseline ==="
"$SS2" get keyboard keyboard-brightness

echo "--- keyboard-brightness medium ---"
"$SS2" set keyboard keyboard-brightness medium >/dev/null
assert_eq keyboard-brightness medium
"$SS2" set keyboard keyboard-brightness low >/dev/null
assert_eq keyboard-brightness low

if [[ "$fail" -ne 0 ]]; then
  echo "PROVE FAILED"
  exit 1
fi
echo "PROVE OK"
