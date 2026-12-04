#!/usr/bin/env bash
# Publish the reverse-engineering treemap to GitHub Pages.
#
# The treemap lives in this (private) repository but is served from a small
# public mirror repository, because GitHub Pages is unavailable for private
# repositories on the current plan. The mirror contains only generated
# artifacts: index.html, progress.json and a README. It is overwritten on
# every publish (single snapshot commit), so it never accumulates history.
#
# Usage:
#   scripts/publish_treemap.sh            # verify data is current, publish, wait for Pages
#   scripts/publish_treemap.sh --check    # only verify docs/progress.json is current
#   scripts/publish_treemap.sh --no-wait  # publish without waiting for the Pages build
#
# Env:
#   PUBLIC_REPO   default aspauldingcode/systemsettings2-progress
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PUBLIC_REPO="${PUBLIC_REPO:-aspauldingcode/systemsettings2-progress}"
PAGES_URL="${PAGES_URL:-https://aspauldingcode.github.io/systemsettings2-progress/}"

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
  echo "gh CLI is required to publish the treemap" >&2
  exit 1
fi
gh auth setup-git >/dev/null

TMP="$(mktemp -d "${TMPDIR:-/tmp}/ss2-treemap.XXXXXX")"
trap 'rm -rf "$TMP"' EXIT

cp docs/index.html docs/progress.json "$TMP"/
cat > "$TMP/README.md" <<'EOF'
# System Settings 2 — reverse-engineering treemap

Generated artifact. Do not edit by hand.

`index.html` + `progress.json` are published from the private
`aspauldingcode/SystemSettings2` repository by `scripts/publish_treemap.sh`.
Every file here is regenerated from the repository's ledgers:

* `docs/sections.json` — section catalog, waves, Golden Gate tracking
* `docs/re/<section>.features.json` — per-section feature inventory and state
* `README.md` — PS-xx replacement-acceptance ledger

Live page: https://aspauldingcode.github.io/systemsettings2-progress/
EOF

SOURCE_SHA="$(git -C "$ROOT" rev-parse --short HEAD)"
SOURCE_DATE="$(git -C "$ROOT" show -s --format=%cI HEAD)"

git -C "$TMP" init -q -b main
git -C "$TMP" add -A
git -C "$TMP" \
  -c user.name="System Settings 2" \
  -c user.email="aspauldingcode@users.noreply.github.com" \
  commit -q -m "treemap: snapshot from ${SOURCE_SHA} at ${SOURCE_DATE}"
git -C "$TMP" remote add origin "https://github.com/${PUBLIC_REPO}.git"
git -C "$TMP" push -q --force origin main

echo "published ${PAGES_URL} from ${SOURCE_SHA}"

[[ "$WAIT" == "1" ]] || exit 0

# Wait for the Pages build triggered by the push, then confirm the page serves.
for _ in $(seq 1 40); do
  status="$(gh api "repos/${PUBLIC_REPO}/pages/builds/latest" --jq '.status' 2>/dev/null || true)"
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
