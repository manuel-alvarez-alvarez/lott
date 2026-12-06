#!/usr/bin/env bash
# Check each commit that is on this branch and not on the base branch `main`.
set -euo pipefail

fail() {
    printf '\nCheck failed.\nRule: %s\nFix: %s\n' "$1" "$2" >&2
    exit 1
}

bases=()
for ref in refs/heads/main refs/remotes/origin/main; do
    if git rev-parse --quiet --verify "$ref" >/dev/null; then
        bases+=("$ref")
    fi
done
if [ "${#bases[@]}" -eq 0 ]; then
    fail "The commit check needs the base branch main." "Run 'git fetch origin main'."
fi

commits=$(git rev-list --no-merges --reverse HEAD --not "${bases[@]}") ||
    fail "The commit check needs the history of the branch." "Fetch the full history."

failed=0
for commit in $commits; do
    if ! output=$(git log -1 --format=%B "$commit" | committed --config committed.toml --commit-file - 2>&1); then
        git log -1 --format='Commit %h: %s' "$commit" >&2
        printf '%s\n' "$output" >&2
        failed=1
    fi
done
if [ "$failed" -ne 0 ]; then
    fail "Each commit message follows Conventional Commits: 'type(scope): subject'." \
        "Reword each commit in the list with 'git commit --amend' or 'git rebase -i'. Use a type such as feat, fix, docs or build."
fi
