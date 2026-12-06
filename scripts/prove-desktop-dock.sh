#!/usr/bin/env bash
# Round-trip every public desktop-dock token via ss2. Restores host.
# Does not leave Dock left/hidden or Stage Manager on.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
SS2="${SS2:-$ROOT/target/debug/ss2}"
if [[ ! -x "$SS2" ]]; then
  SS2="$(cd "$ROOT" && ~/.cargo/bin/cargo build -p ss2 --quiet && echo "$ROOT/target/debug/ss2")"
fi

fail=0
declare -A BASE=()

get_val() {
  local key="$1"
  "$SS2" get desktop-dock "$key" | sed -n "s/^${key}=//p"
}

assert_eq() {
  local key="$1" want="$2"
  local got
  got="$(get_val "$key")"
  if [[ "$got" != "$want" ]]; then
    echo "FAIL $key: got='$got' want='$want'"
    fail=1
  else
    echo "ok   $key=$got"
  fi
}

# Probe an alternate token, then restore the captured baseline (not a hardcoded host).
flip() {
  local key="$1" probe="$2"
  local restore="${BASE[$key]:-}"
  if [[ -z "$restore" ]]; then
    echo "FAIL $key: no baseline"
    fail=1
    return
  fi
  if [[ "$probe" == "$restore" ]]; then
    echo "skip $key (probe==baseline $probe)"
    return
  fi
  echo "--- $key $probe ---"
  "$SS2" set desktop-dock "$key" "$probe" >/dev/null
  assert_eq "$key" "$probe"
  "$SS2" set desktop-dock "$key" "$restore" >/dev/null
  assert_eq "$key" "$restore"
}

echo "=== baseline ==="
"$SS2" get desktop-dock
while IFS='=' read -r k v; do
  [[ -n "$k" ]] || continue
  BASE["$k"]="$v"
done < <("$SS2" get desktop-dock)

# Dock
flip size large
defaults write com.apple.dock tilesize -int 40
flip magnification small
flip orientation right
flip minimize-effect scale
flip title-bar-double-click fill
flip minimize-to-application off
flip autohide off
flip animate-opening off
flip show-process-indicators off
flip show-recents on

# Windows / MC
flip tile-margins on
flip tile-option-accelerator on
flip ask-to-keep-changes on
flip close-windows-when-quitting off
flip rearrange-spaces off
flip prefer-tabs always
flip tile-on-edge-drag off
flip tile-on-menu-bar off

# Desktop / widgets (Stage Manager *enable* is not shipped)
flip show-desktop-items off
flip show-stage-manager-items on
flip click-wallpaper stage-manager
flip show-recent-apps off
flip stage-manager-windows one-at-a-time
flip show-desktop-widgets off
flip show-stage-manager-widgets off
flip dim-widgets never

# Mission Control
flip switch-space-on-activate off
flip group-windows-by-application on
flip separate-spaces off
flip mission-control-top-drag off

# Hot Corners
flip hot-corner-top-left mission-control
flip hot-corner-top-right desktop
flip hot-corner-bottom-left apps
flip hot-corner-bottom-right quick-note

# Exact host Dock size (token small writes 32)
defaults write com.apple.dock tilesize -int 40
killall Dock 2>/dev/null || true

echo "=== restored ==="
"$SS2" get desktop-dock
echo "tilesize=$(defaults read com.apple.dock tilesize) orientation=$(defaults read com.apple.dock orientation) autohide=$(defaults read com.apple.dock autohide) stage=$(defaults read com.apple.WindowManager GloballyEnabled)"

if [[ "$fail" -ne 0 ]]; then
  echo "PROVE FAILED"
  exit 1
fi
echo "PROVE OK"
