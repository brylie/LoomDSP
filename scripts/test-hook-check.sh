#!/bin/sh
# Exercise the Claude Code adapter (scripts/claude/hook-check.sh) with the
# events Claude Code sends. It runs the real harness on a small crate it
# writes under crates/ and removes again.
# Usage: scripts/test-hook-check.sh
set -eu
# CI sets the base for the real branch; the scratch repository has its own.
unset KUDELMA_HARNESS_BASE

root=$(cd "$(dirname "$0")/.." && pwd)
hook="$root/scripts/claude/hook-check.sh"
crate="crates/kudelma-hook-test-$$"
out=$(mktemp "${TMPDIR:-/tmp}/kudelma-hook.XXXXXX")
trap 'rm -rf "$root/$crate" "$out"' EXIT HUP INT TERM
export KUDELMA_DEVTEL=0 KUDELMA_CHECK_REUSE=0

# Runs the hook with an event; checks its exit code.
run() {
    code=0
    printf '%s' "$2" | sh "$hook" "$1" > "$out" 2>&1 || code=$?
    if [ "$code" -ne "$3" ]; then
        cat "$out" >&2
        echo "expected exit $3 from: $1 $2" >&2
        exit 1
    fi
}

says() {
    if ! grep -q -- "$1" "$out"; then
        cat "$out" >&2
        echo "expected the hook to say: $1" >&2
        exit 1
    fi
}

edit_event() {
    printf '{"tool_name": "Edit", "tool_input": {"file_path": "%s"}}' "$root/$1"
}

mkdir -p "$root/$crate/src"

# A file that is not Rust is left alone.
run edit "$(edit_event README.md)" 0
[ ! -s "$out" ] || { cat "$out" >&2; echo "expected no output for a Markdown file" >&2; exit 1; }

# A clean file passes quietly, and is formatted in place.
printf 'pub fn f() -> u8 {   1 }\n' > "$root/$crate/src/lib.rs"
run edit "$(edit_event "$crate/src/lib.rs")" 0
[ ! -s "$out" ] || { cat "$out" >&2; echo "expected no output for a clean file" >&2; exit 1; }
grep -q '^pub fn f() -> u8 {$' "$root/$crate/src/lib.rs" || {
    echo "expected the edit hook to format the file" >&2
    exit 1
}

# A suppression with no reason blocks, with exit code 2 and the reason why.
printf '#[allow(dead_code)]\nfn g() {}\n' > "$root/$crate/src/lib.rs"
run edit "$(edit_event "$crate/src/lib.rs")" 2
says "gives no reason"
says "How to fix"

# Code over a warning level passes, and the warning goes back as context.
{
    printf 'pub fn long() {\n'
    i=0
    while [ "$i" -lt 90 ]; do
        printf '    let _ = %s;\n' "$i"
        i=$((i + 1))
    done
    printf '}\n'
} > "$root/$crate/src/lib.rs"
run edit "$(edit_event "$crate/src/lib.rs")" 0
says '"additionalContext"'
says "over the warning level of 80"

# A stop while already going on because of the stop hook lets the agent stop.
run stop '{"stop_hook_active": true}' 0
[ ! -s "$out" ] || { cat "$out" >&2; echo "expected no output when the stop hook is already active" >&2; exit 1; }

echo "hook-check.sh: all cases pass"
