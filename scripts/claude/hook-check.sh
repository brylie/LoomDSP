#!/bin/sh
# Adapter between Claude Code hooks and the quality harness
# (scripts/harness.sh, docs/dev/quality-harness.md). The only file that knows
# about Claude Code: another agent needs another adapter, not new checks.
#
# Usage, from .claude/settings.json:
#   scripts/claude/hook-check.sh edit   PostToolUse, after Edit and Write
#   scripts/claude/hook-check.sh stop   Stop
#
# Claude Code sends the event as JSON on standard input. Exit code 2 sends
# standard error back to the agent, which keeps working. Warnings go back as
# JSON on standard output and never block: after an edit, as context the
# agent reads; when it stops, as a message to the person.
#
# It runs the same commands as `mise run edit-check` and `mise run
# stop-check`, but enters mise once, with `mise exec`, because each mise
# call costs most of a second on a busy machine.
#
# Each run is recorded by devtel's runner (scripts/devtel/run.sh) as a span
# named agent-edit or agent-stop, so its cost per edit and per session can be
# measured (docs/dev/devtel.md). The edit span skips devtel's tree hash
# (KUDELMA_DEVTEL_TREE=0), which would cost more than the check.
#
# It fails open: with no mise, an untrusted mise.toml, or a missing tool, it
# lets the agent go on. A check that cannot run is not a failed check; the
# commit hook and CI check again.
set -u

mode="${1:-}"
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root" || exit 0

# Enter mise once, so jq, conftest, ast-grep, and Python are on PATH.
if [ "${KUDELMA_HOOK_IN_MISE:-}" != 1 ]; then
    # Only exit code 2 blocks. Anything else from mise itself, such as an
    # untrusted mise.toml, lets the agent go on. MISE_QUIET keeps mise's own
    # notes, such as a tool install, out of what the agent reads.
    KUDELMA_HOOK_IN_MISE=1 MISE_QUIET=1 mise exec -- sh "$0" "$mode"
    [ "$?" -eq 2 ] && exit 2
    exit 0
fi
event=$(cat)
command -v jq > /dev/null 2>&1 || exit 0

field() {
    printf '%s' "$event" | jq -r "$1 // empty" 2> /dev/null
}

case "$mode" in
edit)
    file=$(field .tool_input.file_path)
    case "$file" in
    *.rs) ;;
    *) exit 0 ;;
    esac
    output=$(KUDELMA_DEVTEL_TREE=0 sh scripts/devtel/run.sh agent-edit sh scripts/harness.sh edit "$file" 2>&1)
    status=$?
    if [ "$status" -ne 0 ]; then
        printf '%s\n' "$output" >&2
        exit 2
    fi
    if [ -n "$output" ]; then
        printf '%s' "$output" | jq -Rs '{hookSpecificOutput: {hookEventName: "PostToolUse", additionalContext: .}}'
    fi
    exit 0
    ;;
stop)
    # A stop hook that always fails would trap the agent in a loop. When
    # Claude Code is already going on because of this hook, let it stop: the
    # failure is still in its context, and the commit hook and CI check again.
    [ "$(field .stop_hook_active)" = "true" ] && exit 0
    output=$(sh scripts/devtel/run.sh agent-stop sh scripts/harness.sh stop 2>&1)
    status=$?
    if [ "$status" -ne 0 ]; then
        {
            printf '%s\n\n' "$output"
            echo "A check failed. Fix the cause, then stop again. Never weaken a check to pass it."
            echo "If it cannot be fixed cleanly in this change, stop and explain why: that is a good result."
        } >&2
        exit 2
    fi
    if [ -n "$output" ]; then
        printf '%s' "$output" | jq -Rs '{systemMessage: .}'
    fi
    exit 0
    ;;
*)
    exit 0
    ;;
esac
