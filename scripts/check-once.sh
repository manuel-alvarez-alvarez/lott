#!/bin/sh
# Run `just check` once for each tree.
#
# A clean tree that passed `just check` before, in any worktree of this
# repository, runs only the commit check: the messages can change while the
# tree stays the same, as a squash does. `docs/guardrails.md` describes it.
set -eu

if [ -n "$(git status --porcelain)" ]; then
    echo "The worktree has changes, so each check runs."
    exec just check
fi

tree=$(git rev-parse 'HEAD^{tree}')
marks="$(git rev-parse --path-format=absolute --git-common-dir)/lott-checked"

if [ -e "$marks/$tree" ]; then
    echo "The tree $tree passed 'just check' before. Only the commit check runs."
    exec just commits
fi

just check
mkdir -p "$marks"
touch "$marks/$tree"
