#!/usr/bin/env bash
# Install the local pre-push hook that keeps the published treemap honest.
#
# Hooks are not versioned, so run this once per clone:
#   scripts/install-git-hooks.sh
#
# GitHub Pages deploys from main / docs, so a push publishes the site by itself.
# The hook only refuses a push whose docs/progress.json no longer matches the
# ledgers, so the live page can never describe stale data.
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

exit 0
EOF

chmod +x "$HOOK"
echo "installed $HOOK"
