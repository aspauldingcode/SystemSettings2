#!/usr/bin/env bash
# Start GhidraVibe analysis HTTP (127.0.0.1:8089) via the portable supervisor.
# Do not hardcode store hashes, logins, or this host's project path.
set -euo pipefail

ENSURE="${GHIDRA_VIBE_ANALYSIS_ENSURE:-}"
if [[ -z "$ENSURE" || ! -x "$ENSURE" ]]; then
  ROOT="${GHIDRA_VIBE_ROOT:-}"
  if [[ -z "$ROOT" && -d "${HOME}/GhidraVibe/scripts" ]]; then
    ROOT="${HOME}/GhidraVibe"
  fi
  for cand in \
    "${ROOT:+${ROOT}/scripts/ghidra-vibe-analysis-ensure}" \
    "$(command -v ghidra-vibe-analysis-ensure 2>/dev/null || true)"
  do
    [[ -n "$cand" && -x "$cand" ]] || continue
    ENSURE="$cand"
    break
  done
fi

if [[ -z "$ENSURE" || ! -x "$ENSURE" ]]; then
  echo "ghidra-vibe-analysis-ensure not found. Set GHIDRA_VIBE_ANALYSIS_ENSURE or GHIDRA_VIBE_ROOT." >&2
  exit 1
fi

exec "$ENSURE" "$@"
