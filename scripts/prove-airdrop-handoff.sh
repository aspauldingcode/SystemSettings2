#!/usr/bin/env bash
# Handoff SET round-trip. AirDrop mode / widgets / AirPlay stay GET.
# Restores Handoff on. Does not leave widgets or AirPlay off.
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
  got="$("$SS2" get airdrop-handoff "$key" | sed -n "s/^${key}=//p")"
  if [[ "$got" != "$want" ]]; then
    echo "FAIL $key: got='$got' want='$want'"
    fail=1
  else
    echo "ok   $key=$got"
  fi
}

echo "=== baseline ==="
"$SS2" get airdrop-handoff
assert_eq discoverable off
assert_eq iphone-widgets on
assert_eq airplay-receiver on

if "$SS2" set airdrop-handoff discoverable everyone >/dev/null 2>&1; then
  echo "FAIL discoverable SET must stay GET"
  fail=1
  "$SS2" set airdrop-handoff handoff on >/dev/null || true
fi

echo "--- handoff off ---"
"$SS2" set airdrop-handoff handoff off >/dev/null
assert_eq handoff off
"$SS2" set airdrop-handoff handoff on >/dev/null
assert_eq handoff on

assert_eq discoverable off
assert_eq iphone-widgets on
assert_eq airplay-receiver on

echo "=== restored ==="
"$SS2" get airdrop-handoff

if [[ "$fail" -ne 0 ]]; then
  echo "PROVE FAILED"
  exit 1
fi
echo "PROVE OK"
