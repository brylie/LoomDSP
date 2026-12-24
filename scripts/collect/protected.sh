#!/bin/sh
# Collector: the changes to the rules themselves, as JSON for the
# protected-files policy (policy/protected.rego, docs/dev/quality-harness.md).
# Whole files that are protected are found from the diff collector's list;
# this one looks inside files that are only partly rules:
#
# - lint sections: the `[lints]` and `[workspace.lints.*]` tables of every
#   changed Cargo.toml, and the crate-level lint attributes (`#![deny(..)]`,
#   `#![forbid(..)]`, `#![warn(..)]`) of every changed lib.rs or main.rs;
# - baselines: each baseline file before and after, so the policy can tell a
#   number that rose from one that fell.
#
# Usage: scripts/collect/protected.sh
# KUDELMA_HARNESS_BASE names the base commit, as for diff.sh.
#
# Output:
#   {"protected": {"lint_changes": ["Cargo.toml"],
#     "baselines": {"suppression_baseline": {"old": {..}, "new": {..}}}}}
set -eu

# KUDELMA_HARNESS_ROOT runs it on another folder (scripts/test-collectors.sh).
root=${KUDELMA_HARNESS_ROOT:-$(cd "$(dirname "$0")/../.." && pwd)}
cd "$root"
base=${KUDELMA_HARNESS_BASE:-$(git merge-base HEAD origin/main 2>/dev/null || git rev-parse HEAD)}

# The lint rules in a file's text on standard input.
lint_rules() {
    case "$1" in
    *Cargo.toml)
        awk '/^\[/ { on = ($0 ~ /^\[(workspace\.)?lints(\.|\])/) } on' ;;
    *)
        awk '/^#!\[(deny|forbid|warn|allow|expect)/ { on = 1 } on { print } on && /\)\]/ { on = 0 }' ;;
    esac
}

changed=$(git diff --name-only --no-renames "$base" -- '*Cargo.toml' '*/src/lib.rs' '*/src/main.rs')
lint_changes=$(for file in $changed; do
    old=$(git show "$base:$file" 2>/dev/null | lint_rules "$file" || true)
    new=$( { cat "$file" 2>/dev/null || true; } | lint_rules "$file")
    [ "$old" = "$new" ] || printf '%s\n' "$file"
done)

baselines='{}'
for file in .config/harness/*-baseline.json; do
    [ -f "$file" ] || continue
    old=$(git show "$base:$file" 2>/dev/null || echo '{}')
    baselines=$(jq -n --argjson acc "$baselines" --argjson old "$old" --slurpfile new "$file" '
        $acc + ($new[0] | to_entries | map({key, value: {old: ($old[.key] // {}), new: .value}}) | from_entries)')
done

printf '%s\n' "$lint_changes" | jq -R -n --argjson baselines "$baselines" '
  {protected: {lint_changes: [inputs | select(. != "")], baselines: $baselines}}'
