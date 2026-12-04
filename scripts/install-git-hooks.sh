#!/usr/bin/env bash
# Install the local pre-push hook that keeps the published treemap in sync.
#
# Hooks are not versioned, so run this once per clone:
#   scripts/install-git-hooks.sh
#
# The hook:
#   1. refuses the push when docs/progress.json is stale relative to the ledgers
#      (docs/sections.json, docs/re/*.features.json, README.md), and
#   2. republishes docs/index.html + docs/progress.json to the public mirror so
#      the Pages site never lags the repository.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
HOOK="$ROOT/.git/hooks/pre-push"

if [[ ! -d "$ROOT/.git" ]]; then
  echo "not a git worktree: $ROOT" >&2
  exit 1
fi

cat > "$HOOK" <<'EOF'
#!/usr/bin/env bash
# Installed by scripts/install-git-hooks.sh — keeps the progress treemap synced.
set -uo pipefail

root="$(git rev-parse --show-toplevel)"
cd "$root" || exit 1

if ! python3 scripts/treemap_data.py --check; then
  echo "pre-push: treemap data is stale." >&2
  echo "pre-push: run 'python3 scripts/treemap_data.py' and commit docs/progress.json." >&2
  exit 1
fi

if [[ -x scripts/publish_treemap.sh ]]; then
  scripts/publish_treemap.sh --no-wait || echo "pre-push: warning: treemap publish failed" >&2
fi

exit 0
EOF

chmod +x "$HOOK"
echo "installed $HOOK"
