#!/bin/sh
# Every cleanup of worktree targets in one run, for a weekly job:
#
#   1. prune the marked targets of removed worktrees,
#   2. sweep stale folders and unused object files out of live targets,
#   3. empty the live targets no build used for --idle-days days (8).
#
# Eight days: worktrees are kept for reuse long after their last build,
# and a target rebuilds from the sccache cache in minutes.
#
# Usage: scripts/clean-targets.sh target-root [--days N] [--idle-days N] [--delete]
#
# Without --delete it only lists what it would remove, with sizes. Run it
# inside a checkout of the repository, like scripts/worktree-targets.sh,
# which does the work and whose checks all apply: it never removes a busy,
# unmarked, or unrelated target, or a worktree's own files.
#
# A scheduled job should run the scripts of the newest main, not those of
# the checkout it runs in, which may be weeks behind and lack a flag
# (CONTRIBUTING.md, "Targets", shows a launchd job that does this).
set -eu

usage() {
    echo "Usage: $0 target-root [--days N] [--idle-days N] [--delete]" >&2
    exit 2
}

[ "$#" -ge 1 ] || usage
root=$1
shift
days=14
idle_days=8
delete=0
while [ "$#" -gt 0 ]; do
    case $1 in
        --days | --idle-days)
            [ "$#" -ge 2 ] || usage
            if [ "$1" = --days ]; then days=$2; else idle_days=$2; fi
            shift
            ;;
        --delete) delete=1 ;;
        *) usage ;;
    esac
    shift
done
scripts_dir=$(cd "$(dirname "$0")" && pwd -P)

date
status=0
if [ "$delete" = 1 ]; then
    sh "$scripts_dir/worktree-targets.sh" "$root" --prune || status=$?
    sh "$scripts_dir/worktree-targets.sh" "$root" --sweep --days "$days" \
        --idle-days "$idle_days" --delete || status=$?
else
    # The plain listing is the dry run of --prune.
    sh "$scripts_dir/worktree-targets.sh" "$root" || status=$?
    sh "$scripts_dir/worktree-targets.sh" "$root" --sweep --days "$days" \
        --idle-days "$idle_days" || status=$?
fi
df -h "$root" | tail -n 1
exit "$status"
