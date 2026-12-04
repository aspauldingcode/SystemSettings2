#!/usr/bin/env bash
# Verify the progress-map data and (re)build GitHub Pages for this repository.
#
# Pages deploys straight from `main` / `docs` (Settings → Pages → Deploy from a
# branch), so a normal push already publishes the treemap. This script exists to
# (a) prove docs/progress.json matches the ledgers and (b) rebuild + verify the
# site without an empty commit.
#
# Usage:
#   scripts/publish_treemap.sh            # verify, trigger a build, wait for 200
#   scripts/publish_treemap.sh --check    # only verify docs/progress.json
#   scripts/publish_treemap.sh --no-wait  # verify and trigger, do not wait
#
# Env:
#   REPO        default aspauldingcode/SystemSettings2
#   PAGES_URL   default https://aspauldingcode.github.io/SystemSettings2/
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO="${REPO:-aspauldingcode/SystemSettings2}"
PAGES_URL="${PAGES_URL:-https://aspauldingcode.github.io/SystemSettings2/}"

WAIT=1
for arg in "$@"; do
  case "$arg" in
    --check)
      exec python3 "$ROOT/scripts/treemap_data.py" --check
      ;;
    --no-wait) WAIT=0 ;;
    *) echo "unknown argument: $arg" >&2; exit 2 ;;
  esac
done

cd "$ROOT"

python3 scripts/treemap_data.py --check

if ! command -v gh >/dev/null 2>&1; then
  echo "gh CLI is required to trigger the Pages build" >&2
  exit 1
fi

gh api -X POST "repos/${REPO}/pages/builds" >/dev/null
echo "triggered Pages build for ${REPO} (docs/)"

[[ "$WAIT" == "1" ]] || exit 0

for _ in $(seq 1 40); do
  status="$(gh api "repos/${REPO}/pages/builds/latest" --jq '.status' 2>/dev/null || true)"
  [[ "$status" == "built" ]] && break
  sleep 3
done

for _ in $(seq 1 20); do
  code="$(curl -s -o /dev/null -w '%{http_code}' "$PAGES_URL" || true)"
  [[ "$code" == "200" ]] && { echo "live: ${PAGES_URL} (HTTP ${code})"; exit 0; }
  sleep 3
done

echo "warning: ${PAGES_URL} did not answer 200 yet; the Pages build may still be running" >&2
exit 0
