#!/bin/sh
# Collector: every lint suppression in the Rust code under crates/, as JSON
# for the suppressions policy (policy/suppressions.rego,
# docs/dev/quality-harness.md). A suppression is an `#[expect(..)]` or
# `#[allow(..)]` attribute, inner or outer, also inside `cfg_attr` and inside
# a macro's body, where a parser sees only tokens. So it reads the text, with
# jq, and needs no build.
#
# Usage: scripts/collect/suppressions.sh [--only] [FILE...]
# With files, it reads every Rust file of each crate they belong to, because
# the count is per crate. With none, every crate. With --only, it reads just
# the files given and marks the result `"scope": "files"`, so the policy
# checks each suppression but not the crate's count: the edit hook uses it,
# because counting kudelma-core costs seconds on every edit.
#
# Output:
#   {"suppressions": {"crates": {"kudelma-core": [
#       {"file": "crates/kudelma-core/src/a.rs", "line": 12, "kind": "expect",
#        "lints": ["dead_code"], "reason": "why"}]}}}
set -eu

# KUDELMA_HARNESS_ROOT runs it on another folder (scripts/test-collectors.sh).
root=${KUDELMA_HARNESS_ROOT:-$(cd "$(dirname "$0")/../.." && pwd)}
cd "$root"

scope=crates
if [ "${1:-}" = --only ]; then
    shift
    scope=files
fi

if [ "$scope" = files ]; then
    crates=""
elif [ "$#" -gt 0 ]; then
    for file in "$@"; do
        file=${file#"$root"/}
        case "$file" in
        crates/*/*) printf '%s\n' "$file" | cut -d/ -f1-2 ;;
        esac
    done | sort -u > "${TMPDIR:-/tmp}/kudelma-suppressions.$$"
    crates=$(cat "${TMPDIR:-/tmp}/kudelma-suppressions.$$")
    rm -f "${TMPDIR:-/tmp}/kudelma-suppressions.$$"
    if [ -z "$crates" ]; then
        echo '{"suppressions": {"crates": {}}}'
        exit 0
    fi
else
    crates=crates
fi

# Only files that name `expect(` or `allow(` as a word, not as `.expect(`:
# grep is much faster than jq's regex, which then reads far fewer files.
# The Rust files to read: the files given (--only), or every file of the
# crates.
rust_files() {
    if [ "$scope" = files ]; then
        for file in "$@"; do
            file=${file#"$root"/}
            case "$file" in
            *.rs) [ -f "$file" ] && printf '%s\n' "$file" ;;
            esac
        done
    else
        # shellcheck disable=SC2086 # one crate folder per word
        git ls-files --cached --others --exclude-standard -- $(printf '%s/*.rs ' $crates) | while read -r f; do
            [ -f "$f" ] && printf '%s\n' "$f"
        done
    fi
}
files=$(rust_files "$@" | xargs grep -lE '(^|[^.[:alnum:]_])(expect|allow)[[:space:]]*\(' 2> /dev/null || true)
if [ -z "$files" ]; then
    printf '{"suppressions": {"crates": {}, "scope": "%s"}}\n' "$scope"
    exit 0
fi

# shellcheck disable=SC2086 # one path per word; paths have no spaces
jq -n -R --arg scope "$scope" '
  # Every file as one string, read line by line in one process.
  reduce inputs as $line ({}; .[input_filename] += $line + "\n")
  | to_entries
  | map(.key as $file | .value as $text
      | [$text | match("#!?\\[\\s*(?:cfg_attr\\s*\\((?:[^()\\[\\]]|\\((?:[^()]|\\([^()]*\\))*\\))*?,\\s*)?(expect|allow)\\s*\\(((?:[^()\"]|\"(?:[^\"\\\\]|\\\\.)*\")*)\\)"; "g")]
      | map(
          (.captures[1].string) as $body
          | {
              file: $file,
              line: (($text[0:.offset] | [scan("\n")] | length) + 1),
              kind: .captures[0].string,
              lints: ($body | gsub("reason\\s*=\\s*\"(?:[^\"\\\\]|\\\\.)*\""; "") | split(",")
                      | map(gsub("^\\s+|\\s+$"; "")) | map(select(. != ""))),
              reason: (($body | capture("reason\\s*=\\s*\"(?<r>(?:[^\"\\\\]|\\\\.)*)\"").r) // null)
            }))
  | add // []
  | group_by(.file | split("/")[1])
  | map({key: (.[0].file | split("/")[1]), value: .})
  | from_entries
  | {suppressions: {crates: ., scope: $scope}}
' $files
