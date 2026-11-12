#!/usr/bin/env bash
# Runs a command in a detached git worktree of one commit, then removes the
# worktree. A signoff or a release then vouches for the commit itself, not for
# a live checkout that an agent may edit while the build runs (ADR 0171).
# Usage: scripts/at-commit.sh SHA COMMAND [ARG...]
# The command runs from the worktree's root.
set -euo pipefail

[ $# -ge 2 ] || {
    echo "usage: at-commit.sh SHA COMMAND [ARG...]" >&2
    exit 2
}
sha=$1
shift
root=$(git rev-parse --show-toplevel)
tree=$(mktemp -d "${TMPDIR:-/tmp}/concierge-at-commit.XXXXXX")
cleanup() {
    git -C "$root" worktree remove --force "$tree" 2>/dev/null || rm -rf "$tree"
    git -C "$root" worktree prune
}
trap cleanup EXIT
git -C "$root" worktree add --quiet --detach "$tree" "$sha"
cd "$tree"
"$@"
