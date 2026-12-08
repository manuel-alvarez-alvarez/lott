#!/bin/sh
# Run `just check` once for each tree.
#
# The tree is the tree of the files in the worktree, with each change, as the
# next commit would hold it. A tree that passed `just check` before, in any
# worktree of this repository, runs only the commit check: the messages can
# change while the tree stays the same, as a squash does.
# `docs/guardrails.md` describes it.
set -eu

index=$(mktemp)
trap 'rm -f "$index"' EXIT
cp "$(git rev-parse --git-path index)" "$index" 2>/dev/null || :
GIT_INDEX_FILE=$index git add --all
tree=$(GIT_INDEX_FILE=$index git write-tree)
marks="$(git rev-parse --path-format=absolute --git-common-dir)/lott-checked"

if [ -e "$marks/$tree" ]; then
    echo "The tree $tree passed 'just check' before. Only the commit check runs."
    exec just commits
fi

just check
mkdir -p "$marks"
touch "$marks/$tree"
