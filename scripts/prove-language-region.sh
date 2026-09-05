#!/usr/bin/env bash
# Language & Region user-plist leftovers. Restores US / Fahrenheit / Sunday / Live Text on.
# Does not mutate Preferred Languages or Region.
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
  got="$("$SS2" get language-region "$key" | sed -n "s/^${key}=//p")"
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
  "$SS2" set language-region "$key" "$probe" >/dev/null
  assert_eq "$key" "$probe"
  "$SS2" set language-region "$key" "$restore" >/dev/null
  assert_eq "$key" "$restore"
}

echo "=== baseline ==="
"$SS2" get language-region
assert_eq temperature fahrenheit
assert_eq measurement us
assert_eq first-day-of-week sunday
assert_eq live-text on
assert_eq date-format m-d-yy
assert_eq number-format comma-dot

flip temperature celsius fahrenheit
flip measurement metric us
flip first-day-of-week monday sunday
flip live-text off on
flip date-format d-m-yy m-d-yy
flip number-format dot-comma comma-dot

if "$SS2" set language-region languages en-GB >/dev/null 2>&1; then
  echo "FAIL languages SET must stay GET"
  fail=1
fi

echo "=== restored ==="
"$SS2" get language-region

if [[ "$fail" -ne 0 ]]; then
  echo "PROVE FAILED"
  exit 1
fi
echo "PROVE OK"
