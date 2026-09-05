#!/usr/bin/env bash
# Enable/disable one symbolic hotkey. Restores shortcut:52 on.
# Does not remap chords or press Restore Defaults.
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
"$SS2" get keyboard shortcut:52
assert_eq shortcut:52 on

echo "--- shortcut:52 off ---"
"$SS2" set keyboard shortcut:52 off >/dev/null
sleep 0.2
assert_eq shortcut:52 off
"$SS2" set keyboard shortcut:52 on >/dev/null
sleep 0.2
assert_eq shortcut:52 on

if [[ "$fail" -ne 0 ]]; then
  echo "PROVE FAILED"
  exit 1
fi
echo "PROVE OK"
