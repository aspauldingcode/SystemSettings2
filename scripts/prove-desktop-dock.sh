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
assert_eq() {
  local key="$1" want="$2"
  local got
  got="$("$SS2" get desktop-dock "$key" | sed -n "s/^${key}=//p")"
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
  "$SS2" set desktop-dock "$key" "$probe" >/dev/null
  assert_eq "$key" "$probe"
  "$SS2" set desktop-dock "$key" "$restore" >/dev/null
  assert_eq "$key" "$restore"
}

echo "=== baseline ==="
"$SS2" get desktop-dock

# Dock
flip size large small
defaults write com.apple.dock tilesize -int 40
flip magnification small off
flip orientation right bottom
flip minimize-effect scale genie
flip title-bar-double-click fill zoom
flip minimize-to-application off on
flip autohide on off
flip animate-opening off on
flip show-process-indicators off on
flip show-recents on off

# Windows / MC already proven + new
flip tile-margins on off
flip tile-option-accelerator on off
flip ask-to-keep-changes on off
flip close-windows-when-quitting off on
flip rearrange-spaces off on
flip prefer-tabs always in-full-screen
flip tile-on-edge-drag off on
flip tile-on-menu-bar off on

# Desktop / widgets (Stage Manager *enable* is not shipped)
flip show-desktop-items off on
flip show-stage-manager-items on off
flip click-wallpaper stage-manager always
flip show-recent-apps off on
flip stage-manager-windows one-at-a-time all-at-once
flip show-desktop-widgets off on
flip show-stage-manager-widgets off on
flip dim-widgets never automatic

# Mission Control
flip switch-space-on-activate off on
flip group-windows-by-application on off
flip separate-spaces off on
flip mission-control-top-drag off on

# Hot Corners
flip hot-corner-top-left mission-control off
flip hot-corner-top-right desktop off
flip hot-corner-bottom-left apps off
flip hot-corner-bottom-right quick-note off

# Exact host Dock size (token small writes 32)
defaults write com.apple.dock tilesize -int 40
killall Dock 2>/dev/null || true
defaults delete -g NSCloseAlwaysConfirmsChanges 2>/dev/null || true
defaults delete -g NSQuitAlwaysKeepsWindows 2>/dev/null || true
defaults delete -g AppleSpacesSwitchOnActivate 2>/dev/null || true
defaults delete com.apple.dock mru-spaces 2>/dev/null || true
defaults delete com.apple.dock expose-group-apps 2>/dev/null || true
defaults delete com.apple.WindowManager GloballyEnabled 2>/dev/null || true
defaults write com.apple.WindowManager GloballyEnabled -bool false

echo "=== restored ==="
"$SS2" get desktop-dock
echo "tilesize=$(defaults read com.apple.dock tilesize) orientation=$(defaults read com.apple.dock orientation) autohide=$(defaults read com.apple.dock autohide) stage=$(defaults read com.apple.WindowManager GloballyEnabled)"

if [[ "$fail" -ne 0 ]]; then
  echo "PROVE FAILED"
  exit 1
fi
echo "PROVE OK"
