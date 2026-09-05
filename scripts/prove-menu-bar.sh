#!/usr/bin/env bash
# Round-trip Menu Bar SET keys via ss2. Restores host hide/clock.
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
  got="$("$SS2" get menu-bar "$key" | sed -n "s/^${key}=//p")"
  if [[ "$got" != "$want" ]]; then
    echo "FAIL $key: got='$got' want='$want'"
    fail=1
  else
    echo "ok   $key=$got"
  fi
}

flip() {
  local key="$1" probe="$2" restore="$3"
  echo "--- $key $probe ---"
  "$SS2" set menu-bar "$key" "$probe" >/dev/null
  assert_eq "$key" "$probe"
  "$SS2" set menu-bar "$key" "$restore" >/dev/null
  assert_eq "$key" "$restore"
}

echo "=== baseline ==="
"$SS2" get menu-bar

flip hide-menu-bar desktop-only never
flip clock-show-am-pm off on
flip clock-show-date on off
flip clock-show-day off on

echo "=== restored ==="
"$SS2" get menu-bar

if [[ "$fail" -ne 0 ]]; then
  echo "PROVE FAILED"
  exit 1
fi
echo "PROVE OK"
