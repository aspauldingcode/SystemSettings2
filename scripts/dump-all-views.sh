#!/usr/bin/env bash
# Inject arm64e RE hook into System Settings; recursively dump every pane (view + AX).
# Also writes external AX dumps (works even if inject is blocked).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT"

DUMP_ROOT="${SS2_VIEW_DUMP_DIR:-$ROOT/artifacts/view-dumps}"
HOOK_LOG="${SS2_HOOK_LOG:-/tmp/ss2-hook.log}"
REQUEST="${SS2_VIEW_DUMP_REQUEST:-/tmp/ss2-dump.request}"
HOOK_DIR="$ROOT/target/debug"
HOOK="$HOOK_DIR/libss2_hook.dylib"
SETT="/System/Applications/System Settings.app/Contents/MacOS/System Settings"
AXDUMP="$ROOT/scripts/ss2-ax-dump.swift"

mkdir -p "$DUMP_ROOT"
rm -f "$HOOK_LOG" "$REQUEST"
: >"$HOOK_LOG"

log() { printf '==> %s\n' "$*"; }

log "build arm64e inject dylib"
bash "$ROOT/crates/system-settings-hook/native/build.sh" "$HOOK_DIR"
test -f "$HOOK"

log "quit System Settings"
# Do not leave DYLD_* exported in this shell — it poisons helpers.
unset DYLD_INSERT_LIBRARIES || true
osascript -e 'tell application "System Settings" to quit' >/dev/null 2>&1 || true
killall "System Settings" 2>/dev/null || true
sleep 0.8

log "launch System Settings with arm64e hook"
env \
  DYLD_INSERT_LIBRARIES="$HOOK" \
  SS2_HOOK_LOG="$HOOK_LOG" \
  SS2_VIEW_DUMP_DIR="$DUMP_ROOT" \
  SS2_VIEW_DUMP_REQUEST="$REQUEST" \
  "$SETT" >/tmp/ss2-settings-stdout.log 2>/tmp/ss2-settings-stderr.log &
SPID=$!
sleep 2.8

FALLBACK=0
if ! kill -0 "$SPID" 2>/dev/null; then
  log "WARN: injected launch died — stderr:"
  head -20 /tmp/ss2-settings-stderr.log >&2 || true
  FALLBACK=1
  open -a "System Settings" || true
  sleep 2
  SPID="$(pgrep -x 'System Settings' | head -1 || true)"
else
  if grep -q 'ss2-hook loaded' "$HOOK_LOG" 2>/dev/null; then
    log "hook loaded (pid=$SPID)"
  else
    log "WARN: process up but hook log empty — treating as fallback"
    FALLBACK=1
  fi
fi

ENTRIES=()
while IFS= read -r line; do
  ENTRIES+=("$line")
done < <(python3 - <<'PY'
import json
from pathlib import Path
d=json.loads(Path("docs/sections.json").read_text())
seen=set()
for s in d["sections"]:
    items=[s] + (s.get("children") or [])
    for it in items:
        u=it.get("url"); i=it.get("id")
        if not u or not i or i in seen: continue
        seen.add(i)
        print(f"{i}\t{it.get('title') or i}\t{u}")
PY
)

dump_ax_external() {
  local out="$1"
  local pid
  pid="$(pgrep -x 'System Settings' | head -1 || true)"
  if [[ -n "$pid" ]]; then
    swift "$AXDUMP" "$out" "$pid" >/dev/null 2>&1 || true
  fi
}

dump_one() {
  local id="$1" title="$2" url="$3"
  log "pane $id — $title"
  open "$url" || true
  sleep 1.5
  osascript -e 'tell application "System Settings" to activate' >/dev/null 2>&1 || true
  sleep 0.5
  if [[ "$FALLBACK" -eq 0 ]]; then
    printf '%s\n' "$id" >"$REQUEST"
    for _ in $(seq 1 48); do
      [[ ! -f "$REQUEST" ]] && break
      sleep 0.25
    done
    sleep 0.2
  fi
  dump_ax_external "$DUMP_ROOT/${id}-ax-ext.txt"
}

for line in "${ENTRIES[@]}"; do
  IFS=$'\t' read -r id title url <<<"$line"
  dump_one "$id" "$title" "$url" || true
done

log "General hosted children drill"
open "x-apple.systempreferences:com.apple.systempreferences.GeneralSettings"
sleep 1.2
agent-device close --platform macos --session ss2-dump 2>/dev/null || true
agent-device open "System Settings" --platform macos --session ss2-dump >/dev/null 2>&1 || true

CHILDREN=(
  About
  "Software Update"
  Storage
  "AppleCare & Warranty"
  "AirDrop & Continuity"
  "AutoFill & Passwords"
  "Date & Time"
  "Language & Region"
  "Login Items & Extensions"
  Sharing
  "Startup Disk"
  "Time Machine"
  "Device Management"
  "Transfer or Reset"
)

for child in "${CHILDREN[@]}"; do
  safe="$(echo "$child" | tr '[:upper:]' '[:lower:]' | sed 's/[^a-z0-9]/-/g' | sed 's/--*/-/g' | sed 's/^-//;s/-$//')"
  log "general/$safe"
  open "x-apple.systempreferences:com.apple.systempreferences.GeneralSettings"
  sleep 0.9
  agent-device find "$child" click --platform macos --session ss2-dump --first >/dev/null 2>&1 || true
  sleep 1.1
  if [[ "$FALLBACK" -eq 0 ]]; then
    printf 'general-%s\n' "$safe" >"$REQUEST"
    for _ in $(seq 1 48); do
      [[ ! -f "$REQUEST" ]] && break
      sleep 0.25
    done
  fi
  dump_ax_external "$DUMP_ROOT/general-${safe}-ax-ext.txt"
  agent-device snapshot -i --force-full --platform macos --session ss2-dump \
    >"$DUMP_ROOT/general-${safe}-ax.txt" 2>/dev/null || true
  agent-device find Back click --platform macos --session ss2-dump --first >/dev/null 2>&1 || true
  sleep 0.45
done
agent-device close --platform macos --session ss2-dump 2>/dev/null || true

log "summarize → docs/re/views"
mkdir -p "$ROOT/docs/re/views"
python3 - <<'PY'
import re
from pathlib import Path
root = Path("artifacts/view-dumps")
out = Path("docs/re/views")
out.mkdir(parents=True, exist_ok=True)
files = sorted(root.glob("*.txt"))
index = ["# Recursive view dumps", "", f"Source: `{root}/`", "", f"Files: **{len(files)}**", ""]
for p in files:
    text = p.read_text(errors="replace")
    labels = []
    if "label=\"" in text:
        labels = sorted(set(re.findall(r'label="([^"]+)"', text)))
    if not labels:
        labels = sorted(set(re.findall(r'\[(?:button|text|axpopupbutton|axoutlinerow).*?\] "([^"]+)"', text)))
    if not labels:
        labels = sorted(set(re.findall(r'(?:title|button|text|popup)=([^\n]+)', text)))
    if not labels:
        labels = sorted(set(re.findall(r' title=([^\n]+)', text)))
    (out / f"{p.stem}.md").write_text(
        f"# {p.stem}\n\nArtifact: `{p}`\n\n## Labels / controls ({len(labels)})\n\n"
        + "\n".join(f"- {x}" for x in labels[:800])
        + ("\n\n…truncated…\n" if len(labels) > 800 else "\n"),
        encoding="utf-8",
    )
    index.append(f"- [{p.stem}](./{p.stem}.md) — {len(labels)} labels")
Path("docs/re/views/README.md").write_text("\n".join(index) + "\n", encoding="utf-8")
print(f"wrote docs/re/views/README.md ({len(files)} dumps)")
PY

log "hook log"
tail -n 40 "$HOOK_LOG" || true
log "dumps: $(ls -1 "$DUMP_ROOT" 2>/dev/null | wc -l | tr -d ' ')"
log "DONE fallback=$FALLBACK"
