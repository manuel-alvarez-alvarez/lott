#!/usr/bin/env bash
# Run one check. If it fails, state the rule and the fix.
# Usage: guard.sh <rule> <fix> <command> [argument...]
rule=$1
fix=$2
shift 2

"$@"
status=$?
if [ "$status" -ne 0 ]; then
    printf '\nCheck failed.\nRule: %s\nFix: %s\n' "$rule" "$fix" >&2
fi
exit "$status"
