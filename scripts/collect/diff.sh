#!/bin/sh
# Collector: what this branch changes, as JSON for the footprint and
# protected-files policies (policy/footprint.rego, policy/protected.rego,
# docs/dev/quality-harness.md). Compares the working tree, committed or not,
# with the commit the branch started from. Untracked files count as added.
#
# Usage: scripts/collect/diff.sh
# KUDELMA_HARNESS_BASE names the base commit. It defaults to the merge base with
# origin/main; CI sets it to the pull request's base.
#
# Output:
#   {"diff": {"base": "<sha>", "files": [
#       {"path": "crates/a/src/lib.rs", "added": 3, "deleted": 1, "binary": false}]}}
set -eu

# KUDELMA_HARNESS_ROOT runs it on another folder (scripts/test-collectors.sh).
root=${KUDELMA_HARNESS_ROOT:-$(cd "$(dirname "$0")/../.." && pwd)}
cd "$root"
base=${KUDELMA_HARNESS_BASE:-$(git merge-base HEAD origin/main 2>/dev/null || git rev-parse HEAD)}
base=$(git rev-parse "$base")

{
    # A binary file shows "-" for both counts.
    git diff --numstat --no-renames "$base"
    git ls-files --others --exclude-standard | while read -r file; do
        if grep -Iq . "$file" 2>/dev/null || [ ! -s "$file" ]; then
            printf '%s\t0\t%s\n' "$(wc -l < "$file" | tr -d ' ')" "$file"
        else
            printf -- '-\t-\t%s\n' "$file"
        fi
    done
} | jq -R -n --arg base "$base" '
  [inputs | split("\t") | {
      path: .[2],
      added: (if .[0] == "-" then 0 else (.[0] | tonumber) end),
      deleted: (if .[1] == "-" then 0 else (.[1] | tonumber) end),
      binary: (.[0] == "-")
  }]
  | {diff: {base: $base, files: .}}
'
