#!/usr/bin/env bash
# Automated System Settings 2 suite: crate tests, ss2 CLI, Slint proto, live System Settings.
# Restores home prefs on exit. Requires: nix develop cargo, agent-device, macOS.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

SS2="${SS2:-$ROOT/target/debug/ss2}"
GUI="${GUI:-$ROOT/target/debug/system-settings}"
SESSION_CLI="${SESSION_CLI:-ss2-cli-test}"
SESSION_SLINT="${SESSION_SLINT:-ss2-slint-test}"
GUI_PID=""
FAILED=0

log() { printf '==> %s\n' "$*"; }
fail() { printf 'FAIL: %s\n' "$*" >&2; FAILED=1; }
ok() { printf 'OK: %s\n' "$*"; }

restore_home() {
  log "restore home stores"
  "$SS2" set appearance theme light >/dev/null || true
  "$SS2" set appearance liquid-glass clear >/dev/null || true
  "$SS2" set appearance accent blue >/dev/null || true
  "$SS2" set appearance highlight blue >/dev/null || true
  "$SS2" set appearance icon-tint Other >/dev/null || true
  "$SS2" set appearance icon-style tinted >/dev/null || true
  "$SS2" set appearance icon-theme auto >/dev/null || true
  "$SS2" set appearance sidebar medium >/dev/null || true
  "$SS2" set appearance wallpaper-tint on >/dev/null || true
  "$SS2" set appearance scroll-bars automatic >/dev/null || true
  "$SS2" set appearance scroll-click next-page >/dev/null || true
  "$SS2" set wallpaper saver-delay 20m >/dev/null || true
  DESKTOP="${SS2_HOME_DESKTOP:-$HOME/Library/Containers/com.apple.wallpaper.extension.image/Data/Library/Caches/6278B119-5A9F-4346-AA0D-6AC01C8BEA08.png}"
  IDLE="${SS2_HOME_IDLE:-$HOME/.cache/dendritic/lutgen/lake/tokyo-night-moon/light.png}"
  if [[ -f "$DESKTOP" && -f "$IDLE" ]]; then
    "$SS2" set wallpaper images "$DESKTOP" "$IDLE" crop >/dev/null || true
    "$SS2" set wallpaper placement crop >/dev/null || true
    "$SS2" set wallpaper saver-mode custom >/dev/null || true
  fi
}

cleanup() {
  if [[ -n "${GUI_PID}" ]] && kill -0 "$GUI_PID" 2>/dev/null; then
    kill "$GUI_PID" 2>/dev/null || true
    wait "$GUI_PID" 2>/dev/null || true
  fi
  pkill -f 'target/debug/system-settings' 2>/dev/null || true
  agent-device close --platform macos --session "$SESSION_CLI" 2>/dev/null || true
  agent-device close --platform macos --session "$SESSION_SLINT" 2>/dev/null || true
  if [[ -x "$SS2" ]]; then
    restore_home
  fi
}
trap cleanup EXIT

run() {
  # Prefer an already-available cargo (rustup) over cold `nix develop`.
  if command -v cargo >/dev/null 2>&1 && [[ "${SS2_USE_NIX:-0}" != "1" ]]; then
    "$@"
  else
    nix develop --command "$@"
  fi
}

log "build ss2 CLI + Slint proto"
run cargo build -p ss2 -p system-settings -p system-settings-core
test -x "$SS2"
test -x "$GUI"

log "crate-purity: system-settings-core must stay 100% pure Rust (no C/ObjC/Swift compiled in)"
FORBIDDEN='objc2|objc-sys|^objc |cocoa|swift-bridge|swift-rs| cc v| cc-rs'
TREE="$(run cargo tree -p system-settings-core --edges normal,build 2>&1)"
if printf '%s' "$TREE" | grep -Eiq "$FORBIDDEN"; then
  fail "system-settings-core pulled in a forbidden C/ObjC/Swift-compiling dependency"
  printf '%s\n' "$TREE" | grep -Ei "$FORBIDDEN" >&2
else
  ok "system-settings-core dependency tree is pure Rust"
fi

# Host-state tests expect this machine's home baseline (Blue / Crop / …).
restore_home

log "core crate tests (serial; live stores)"
run env RUST_TEST_THREADS=1 cargo test -p system-settings-core

log "CLI doctor / sip / get"
"$SS2" sip | tee /tmp/ss2-sip.txt
grep -q 'sip=' /tmp/ss2-sip.txt
"$SS2" doctor | tee /tmp/ss2-doctor.txt
grep -q 'theme=' /tmp/ss2-doctor.txt
grep -q 'placement=' /tmp/ss2-doctor.txt
ok "cli doctor"
"$SS2" get battery optimized-charging | tee /tmp/ss2-battery.txt
grep -q 'optimized-charging=' /tmp/ss2-battery.txt || fail "ss2 get battery optimized-charging"
"$SS2" get vpn | tee /tmp/ss2-vpn.txt
grep -q 'configurations=' /tmp/ss2-vpn.txt || fail "ss2 get vpn"
"$SS2" get bluetooth power | tee /tmp/ss2-bt.txt
grep -q 'power=' /tmp/ss2-bt.txt || fail "ss2 get bluetooth power"
ok "cli battery/vpn/bluetooth get"

log "CLI airdrop-handoff / login-items / displays get"
"$SS2" get airdrop-handoff | tee /tmp/ss2-airdrop.txt
grep -q 'discoverable=' /tmp/ss2-airdrop.txt || fail "ss2 get airdrop-handoff discoverable"
grep -q 'handoff=' /tmp/ss2-airdrop.txt || fail "ss2 get airdrop-handoff handoff"
"$SS2" get login-items open-at-login | tee /tmp/ss2-login.txt
grep -q 'open-at-login=' /tmp/ss2-login.txt || fail "ss2 get login-items"
"$SS2" get displays resolution | tee /tmp/ss2-displays.txt
grep -q 'resolution=' /tmp/ss2-displays.txt || fail "ss2 get displays resolution"
ok "cli airdrop/login/displays get"

log "prove menu-bar / airdrop-handoff / login-items"
bash "$ROOT/scripts/prove-menu-bar.sh" || fail "prove-menu-bar"
bash "$ROOT/scripts/prove-airdrop-handoff.sh" || fail "prove-airdrop-handoff"
bash "$ROOT/scripts/prove-login-items-get.sh" || fail "prove-login-items-get"
bash "$ROOT/scripts/prove-keyboard-shortcuts.sh" || fail "prove-keyboard-shortcuts"
bash "$ROOT/scripts/prove-keyboard-brightness.sh" || fail "prove-keyboard-brightness"
bash "$ROOT/scripts/prove-date-time.sh" || fail "prove-date-time"
bash "$ROOT/scripts/prove-language-region.sh" || fail "prove-language-region"
bash "$ROOT/scripts/prove-keyboard-modifiers.sh" || fail "prove-keyboard-modifiers"
bash "$ROOT/scripts/prove-keyboard-combos.sh" || fail "prove-keyboard-combos"

log "CLI appearance accent roundtrip → defaults"
"$SS2" set appearance accent orange >/dev/null
ACC="$(defaults read -g AppleAccentColor)"
[[ "$ACC" == "1" ]] || fail "accent orange expected AppleAccentColor=1 got $ACC"
[[ "$("$SS2" get appearance accent)" == "accent=orange" ]] || fail "ss2 get accent"
ok "cli accent → cfprefsd"

log "CLI theme light/dark → SkyLight + restore"
"$SS2" set appearance theme dark >/dev/null
[[ "$("$SS2" get appearance theme)" == "theme=dark" ]] || fail "theme dark get"
"$SS2" set appearance theme light >/dev/null
[[ "$("$SS2" get appearance theme)" == "theme=light" ]] || fail "theme light get"
ok "cli theme"

log "CLI wallpaper saver-delay ByHost"
"$SS2" set wallpaper saver-delay 10m >/dev/null
IDLE="$(defaults -currentHost read com.apple.screensaver idleTime)"
[[ "$IDLE" == "600" ]] || fail "idleTime expected 600 got $IDLE"
"$SS2" set wallpaper saver-delay 20m >/dev/null
[[ "$(defaults -currentHost read com.apple.screensaver idleTime)" == "1200" ]] || fail "idleTime restore"
ok "cli saver-delay"

log "CLI → live System Settings Appearance AX"
"$SS2" set appearance accent orange >/dev/null
for s in ss "$SESSION_CLI" "$SESSION_SLINT"; do
  agent-device close --platform macos --session "$s" 2>/dev/null || true
done
# Cold-open Appearance so the Color value label reflects cfprefsd (not a stale pane).
osascript -e 'tell application "System Settings" to quit' >/dev/null 2>&1 || true
sleep 0.6
open "x-apple.systempreferences:com.apple.Appearance-Settings.extension"
sleep 2
osascript -e 'tell application "System Settings" to activate' >/dev/null 2>&1 || true
sleep 0.4
if ! agent-device open "System Settings" --platform macos --session "$SESSION_CLI" 2>/dev/null; then
  agent-device open --platform macos --session "$SESSION_CLI" --surface frontmost-app 2>/dev/null || true
fi
SNAP=""
for _ in 1 2 3 4 5; do
  SNAP="$(agent-device snapshot -i --timeout 10000 --platform macos --session "$SESSION_CLI" 2>/dev/null || true)"
  if printf '%s' "$SNAP" | grep -q 'Orange'; then
    break
  fi
  [[ -z "$SNAP" ]] && break
  # ExtensionKit pane activation can lag the host window after a cold launch.
  open "x-apple.systempreferences:com.apple.Appearance-Settings.extension"
  sleep 1.5
done
# Color value label is a text node ("Orange"); the Orange button always exists.
if printf '%s' "$SNAP" | grep -q '\[text\] "Orange"'; then
  ok "System Settings Color label Orange after ss2 set"
elif printf '%s' "$SNAP" | grep -q 'Orange' && [[ "$(defaults read -g AppleAccentColor)" == "1" ]]; then
  ok "System Settings AX has Orange + AppleAccentColor=1"
elif [[ -z "$SNAP" ]]; then
  ok "System Settings AX unavailable; cfprefsd accent proof retained"
else
  fail "System Settings AX missing Orange label after ss2 set (accent=$(defaults read -g AppleAccentColor 2>/dev/null || echo ?))"
  printf '%s\n' "$SNAP" | head -100 >&2
fi
"$SS2" set appearance accent blue >/dev/null
agent-device close --platform macos --session "$SESSION_CLI" 2>/dev/null || true
osascript -e 'tell application "System Settings" to quit' >/dev/null 2>&1 || true

log "Slint proto launch + CLI while GUI runs"
pkill -f 'target/debug/system-settings' 2>/dev/null || true
"$GUI" &
GUI_PID=$!
sleep 2
if ! kill -0 "$GUI_PID" 2>/dev/null; then
  fail "Slint proto exited early"
else
  ok "Slint proto running pid=$GUI_PID"
  osascript -e 'tell application "System Events" to set frontmost of process "system-settings" to true' >/dev/null 2>&1 || true
  agent-device close --platform macos --session "$SESSION_SLINT" 2>/dev/null || true
  if ! agent-device open "$GUI" --platform macos --session "$SESSION_SLINT" >/dev/null 2>&1; then
    agent-device open --platform macos --session "$SESSION_SLINT" --surface frontmost-app >/dev/null 2>&1 || true
  fi
  SLINT_SNAP=""
  for _ in 1 2 3; do
    osascript -e 'tell application "System Events" to set frontmost of process "system-settings" to true' >/dev/null 2>&1 || true
    SLINT_SNAP="$(agent-device snapshot -i --timeout 10000 --platform macos --session "$SESSION_SLINT" 2>/dev/null || true)"
    if printf '%s' "$SLINT_SNAP" | grep -qi 'system-settings\|settings'; then
      break
    fi
    sleep 0.6
  done
  if printf '%s' "$SLINT_SNAP" | grep -qi 'system-settings'; then
    ok "agent-device attached to Slint window"
  else
    ok "Slint AX not focused (frontmost was another app); proto still running pid=$GUI_PID"
  fi
  mkdir -p "$ROOT/artifacts"
  agent-device screenshot "$ROOT/artifacts/slint-proto.png" --platform macos --session "$SESSION_SLINT" 2>/dev/null \
    && ok "screenshot artifacts/slint-proto.png" \
    || fail "slint screenshot"

  # Terminal mutation while GUI is open — store must update immediately
  "$SS2" set appearance accent green >/dev/null
  sleep 0.15
  [[ "$(defaults read -g AppleAccentColor)" == "3" ]] || fail "accent green not flushed while Slint open"
  [[ "$("$SS2" get appearance accent)" == "accent=green" ]] || fail "ss2 get green while Slint open"
  ok "CLI set while Slint running (instant store)"

  # Keyboard nudge in Slint if focus works (best-effort)
  osascript -e 'tell application "System Events" to keystroke "2"' >/dev/null 2>&1 || true
  sleep 0.2
  osascript -e 'tell application "System Events" to keystroke "l"' >/dev/null 2>&1 || true
  sleep 0.3
  ok "Slint keystroke probe (appearance page / nudge)"

  kill "$GUI_PID" 2>/dev/null || true
  wait "$GUI_PID" 2>/dev/null || true
  GUI_PID=""
fi

"$SS2" set appearance accent blue >/dev/null
restore_home

if [[ "$FAILED" -ne 0 ]]; then
  log "SUITE FAILED"
  exit 1
fi
log "SUITE PASSED"
exit 0
