#!/bin/sh
# The quality harness: collectors write JSON, and Conftest runs the Rego
# policies in policy/ over it (docs/dev/quality-harness.md). Nothing here
# builds: the build is the machine's bottleneck, and several agents share it.
# Clippy and the tests run in `mise run check`, the commit hook, and CI.
#
# Usage:
#   scripts/harness.sh edit FILE      after an agent edits FILE (cheap)
#   scripts/harness.sh stop           when an agent stops: the branch's changes
#   scripts/harness.sh ci             every file, for CI and `mise run policy`
#   scripts/harness.sh pr             a pull request's title and size (PR_* variables)
#   scripts/harness.sh labels         the label changes the title asks for
#   scripts/harness.sh verify         the policies' own tests
#   scripts/harness.sh report         how many files are under each warn level
#   scripts/harness.sh tighten        lower both baselines to today's numbers
#   scripts/harness.sh init KIND [--force]   write a baseline (sizes|suppressions)
#
# Exit 0 when every policy passes, 1 when one denies. Warnings print and
# never fail. This script knows nothing about any one agent: an adapter,
# such as scripts/claude/hook-check.sh, turns its result into what the agent
# reads. In CI (CI set), messages are GitHub annotations.
#
# KUDELMA_HARNESS_BASE names the commit a branch started from. It defaults to
# the merge base with origin/main.
set -u

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root" || exit 1
mode="${1:-}"
[ "$#" -gt 0 ] && shift
scratch=$(mktemp -d "${TMPDIR:-/tmp}/kudelma-harness.XXXXXX")
trap 'rm -rf "$scratch"' EXIT HUP INT TERM

# Merges the collectors' JSON files into one input document.
merge() {
    jq -s 'add' "$@" > "$scratch/input.json"
}

# Runs the policies of the given namespaces on the input, and prints each
# failure and warning as one paragraph. Returns 1 on a failure.
policies() {
    namespaces=""
    for ns in "$@"; do namespaces="$namespaces --namespace $ns"; done
    # shellcheck disable=SC2086 # one flag per word
    conftest test --no-color --policy policy --data .config/harness $namespaces \
        --output json "$scratch/input.json" > "$scratch/result.json" 2> "$scratch/error.txt"
    code=$?
    if [ "$code" -gt 1 ] || ! jq -e . "$scratch/result.json" > /dev/null 2>&1; then
        echo "harness: conftest could not run:" >&2
        cat "$scratch/error.txt" >&2
        return 1
    fi
    if [ -n "${CI:-}" ]; then
        jq -r '.[] | (.failures // [] | .[] | "::error title=\(.metadata.query // "policy")::\(.msg)"),
                     (.warnings // [] | .[] | "::warning title=policy::\(.msg)")' "$scratch/result.json"
    else
        jq -r '[.[] | .failures // [] | .[].msg] | if length > 0 then "Failed:\n" + (map("- " + .) | join("\n")) + "\n" else empty end' "$scratch/result.json"
        jq -r '[.[] | .warnings // [] | .[].msg] | if length > 0 then "Warnings (these never fail; refactor as part of your change if it allows, and say so in the pull request if it does not):\n" + (map("- " + .) | join("\n")) else empty end' "$scratch/result.json"
    fi
    [ "$code" -eq 0 ]
}

# The Rust files this branch changed, committed or not, that still exist.
changed_rust() {
    base=${KUDELMA_HARNESS_BASE:-$(git merge-base HEAD origin/main 2>/dev/null || git rev-parse HEAD)}
    {
        git diff --name-only "$base" -- 'crates/*.rs'
        git ls-files --others --exclude-standard -- 'crates/*.rs'
    } | sort -u | while read -r f; do [ -f "$f" ] && printf '%s\n' "$f"; done
}

# A rule's value, evaluated by OPA on the full input.
evaluate() {
    opa eval --format raw --data policy --data .config/harness --input "$scratch/input.json" "$1"
}

# Writes a baseline file: one entry per line, sorted, so parallel branches
# merge cleanly.
write_baseline() {
    jq --sort-keys --arg key "$2" '{($key): .}' > "$1.new" && mv "$1.new" "$1"
}

case "$mode" in
edit)
    file="${1:-}"
    case "$file" in
    *.rs) ;;
    *) exit 0 ;;
    esac
    [ -f "$file" ] || exit 0
    status=0
    # Format it in place, as `cargo fmt` would. rustfmt also formats the
    # file's child modules. A parse error means the edit left the file
    # broken, which the agent should hear now.
    if ! out=$(rustfmt --edition 2024 "$file" 2>&1); then
        printf 'rustfmt could not parse %s:\n%s\n\n' "$file" "$out"
        status=1
    fi
    # The names rules (ADR-0080), on this file only.
    if ! out=$(ast-grep scan "$file" 2>&1); then
        printf '%s\n\n' "$out"
        status=1
    fi
    sh scripts/collect/sizes.sh "$file" > "$scratch/sizes.json" || exit 1
    # Only this file: the crate's count waits for the stop hook and CI.
    sh scripts/collect/suppressions.sh --only "$file" > "$scratch/suppressions.json" || exit 1
    merge "$scratch/sizes.json" "$scratch/suppressions.json"
    policies sizes suppressions || status=1
    exit "$status"
    ;;
stop)
    base=${KUDELMA_HARNESS_BASE:-$(git merge-base HEAD origin/main 2>/dev/null || git rev-parse HEAD)}
    # Nothing changed on this branch: nothing to check.
    if git diff --quiet "$base" && [ -z "$(git ls-files --others --exclude-standard)" ]; then
        exit 0
    fi
    # The tree as it stands, committed or not. When the last stop passed on
    # this same tree, with the same base, there is nothing new to check: an
    # agent's turn often ends with no edit since the last one.
    stamp="$(git rev-parse --git-path kudelma-harness-stop)"
    index="$scratch/index"
    cp "$(git rev-parse --git-path index)" "$index" 2>/dev/null || true
    tree=$(GIT_INDEX_FILE="$index" git add -A > /dev/null 2>&1 && GIT_INDEX_FILE="$index" git write-tree)
    key="$base $tree $(cat .config/harness/limits.yaml policy/*.rego scripts/collect/*.sh | git hash-object --stdin)"
    if [ -n "$tree" ] && [ "$(cat "$stamp" 2>/dev/null)" = "$key" ]; then
        exit 0
    fi
    status=0
    # The quick checks with mise tasks (fmt, names, typos, and so on) are left
    # to the commit hook, which runs them on what is committed. This runs only
    # the policies, which nothing else runs before CI.
    changed=$(changed_rust)
    # shellcheck disable=SC2086 # one path per word; paths have no spaces
    {
        if [ -n "$changed" ]; then
            sh scripts/collect/sizes.sh $changed > "$scratch/sizes.json"
            sh scripts/collect/suppressions.sh $changed > "$scratch/suppressions.json"
        else
            echo '{"sizes": {"files": {}}}' > "$scratch/sizes.json"
            echo '{"suppressions": {"crates": {}}}' > "$scratch/suppressions.json"
        fi
        sh scripts/collect/diff.sh > "$scratch/diff.json"
        sh scripts/collect/crates.sh > "$scratch/crates.json"
        sh scripts/collect/protected.sh > "$scratch/protected.json"
    } || exit 1
    merge "$scratch"/sizes.json "$scratch"/suppressions.json "$scratch"/diff.json "$scratch"/crates.json "$scratch"/protected.json
    policies sizes suppressions footprint layering protected || status=1
    # Remember a pass, so the next stop on the same tree is free.
    if [ "$status" -eq 0 ] && [ -n "$tree" ]; then
        printf '%s\n' "$key" > "$stamp"
    fi
    exit "$status"
    ;;
ci)
    {
        sh scripts/collect/sizes.sh > "$scratch/sizes.json"
        sh scripts/collect/suppressions.sh > "$scratch/suppressions.json"
        sh scripts/collect/diff.sh > "$scratch/diff.json"
        sh scripts/collect/crates.sh > "$scratch/crates.json"
        sh scripts/collect/protected.sh > "$scratch/protected.json"
    } || exit 1
    merge "$scratch"/sizes.json "$scratch"/suppressions.json "$scratch"/diff.json "$scratch"/crates.json "$scratch"/protected.json
    # The size of a pull request is checked by `pr`, which sees its labels.
    policies sizes suppressions layering protected
    ;;
pr)
    # The pull request job (.github/workflows/pull-request.yml): its title,
    # and its size with its labels. scripts/collect/pr.sh lists the PR_*
    # variables.
    {
        sh scripts/collect/pr.sh > "$scratch/pr.json"
        sh scripts/collect/diff.sh > "$scratch/diff.json"
    } || exit 1
    merge "$scratch"/pr.json "$scratch"/diff.json
    policies title footprint
    ;;
labels)
    # One line per change: "add LABEL" or "remove LABEL". The pull request
    # job applies them, so the release notes group by type
    # (.github/release.yml).
    sh scripts/collect/pr.sh > "$scratch/input.json" || exit 1
    evaluate 'data.title.managed' > "$scratch/managed.json" || exit 1
    evaluate 'data.title.labels' > "$scratch/wanted.json" || echo '[]' > "$scratch/wanted.json"
    jq -r --slurpfile wanted "$scratch/wanted.json" --slurpfile managed "$scratch/managed.json" \
        '(.pr.labels // []) as $have
         | ($wanted[0] - $have | map("add " + .)) + ($managed[0] - $wanted[0] | map(select(. as $l | $have | index($l))) | map("remove " + .))
         | .[]' "$scratch/input.json"
    ;;
verify)
    conftest verify --no-color --policy policy
    ;;
report)
    sh scripts/collect/sizes.sh > "$scratch/sizes.json" || exit 1
    merge "$scratch/sizes.json"
    evaluate 'data.sizes.report'
    ;;
tighten)
    sh scripts/collect/sizes.sh > "$scratch/sizes.json" || exit 1
    sh scripts/collect/suppressions.sh > "$scratch/suppressions.json" || exit 1
    merge "$scratch/sizes.json" "$scratch/suppressions.json"
    evaluate 'data.sizes.next_baseline' | write_baseline .config/harness/size-baseline.json size_baseline
    evaluate 'data.suppressions.next_baseline' | write_baseline .config/harness/suppression-baseline.json suppression_baseline
    ;;
init)
    kind="${1:-}"
    file=.config/harness/${kind%s}-baseline.json
    case "$kind" in
    sizes | suppressions) ;;
    *)
        echo "Usage: scripts/harness.sh init sizes|suppressions [--force]" >&2
        exit 2
        ;;
    esac
    if [ -f "$file" ] && [ "${2:-}" != "--force" ]; then
        echo "harness: $file exists. \`tighten\` lowers it; only a person raises it." >&2
        exit 1
    fi
    sh "scripts/collect/$kind.sh" > "$scratch/$kind.json" || exit 1
    merge "$scratch/$kind.json"
    # A first baseline: the policies read an empty one.
    [ -f "$file" ] || echo "{\"${kind%s}_baseline\": {}}" > "$file"
    evaluate "data.$kind.init_baseline" | write_baseline "$file" "${kind%s}_baseline"
    ;;
*)
    sed -n '2,20p' "$0" >&2
    exit 2
    ;;
esac
