#!/bin/sh
# Inspect per-worktree Cargo targets, explicitly prune confirmed orphans, and
# sweep stale build output out of live targets. With --idle-days, a live
# target that no build touched for that many days is emptied whole.
set -eu

usage() {
    echo "Usage: $0 target-root [--prune | --sweep [--days N] [--idle-days N] [--delete]]" >&2
    exit 2
}

[ "$#" -ge 1 ] || usage
mode=list
days=14
idle_days=""
delete=0
root_arg=$1
shift
while [ "$#" -gt 0 ]; do
    case $1 in
        --prune) [ "$mode" = list ] || usage; mode=prune ;;
        --sweep) [ "$mode" = list ] || usage; mode=sweep ;;
        --days)
            [ "$#" -ge 2 ] || usage
            days=$2
            shift
            ;;
        --idle-days)
            [ "$#" -ge 2 ] || usage
            idle_days=$2
            shift
            ;;
        --delete) delete=1 ;;
        *) usage ;;
    esac
    shift
done
if [ "$mode" != sweep ] && { [ "$delete" = 1 ] || [ "$days" != 14 ] || [ -n "$idle_days" ]; }; then
    usage
fi
for count in "$days" ${idle_days:+"$idle_days"}; do
    case $count in
        '' | *[!0-9]* | 0)
            echo "Days must be a whole number above 0: $count" >&2
            exit 2
            ;;
    esac
done
set -- "$root_arg"
if [ ! -d "$1" ]; then
    echo "Target root does not exist: $1" >&2
    exit 1
fi
# A folder that exists but cannot be listed would look empty, and the run
# would end with nothing done and no error. On macOS this is what a job
# started by launchd meets when it has no access to an external drive.
if ! find "$1" -mindepth 1 -maxdepth 1 -print >/dev/null; then
    echo "Cannot read the target root: $1" >&2
    exit 1
fi
scripts_dir=$(cd "$(dirname "$0")" && pwd -P)
target_root=$(cd "$1" && pwd -P)
common=$(git rev-parse --path-format=absolute --git-common-dir)
common=$(cd "$common" && pwd -P)

# A target is live while the Cargo config of its worktree, or of any
# registered worktree (one that was moved), still names it. A worktree still
# on disk whose config names another target, or none because mbx manages
# it, leaves this one unused: it is an orphan, though its worktree is there.
# A config that cannot be read, or a worktree list that cannot be had,
# counts as live, so a doubt never deletes.
is_live() {
    candidate=$1
    candidate_target=$2
    # Each target-dir the worktree's own config sets, in either file name
    # and in either TOML form. A value this cannot read, or a relative one,
    # prints an empty line, which counts as naming this target.
    names_target() {
        for config in "$1/.cargo/config" "$1/.cargo/config.toml"; do
            if [ -e "$config" ] && [ ! -r "$config" ]; then
                return 0
            fi
            [ -f "$config" ] || continue
            if perl -ne '
                next unless /^\s*(?:build\.)?target-dir\s*=\s*(.*?)\s*$/;
                my $v = $1;
                if ($v =~ /^"((?:[^"\\]|\\.)*)"\s*(?:#.*)?$/) {
                    (my $s = $1) =~ s/\\(.)/$1/g;
                    print $s =~ m{^(?:/|[A-Za-z]:[\\/])} ? "$s\n" : "\n";
                } elsif ($v =~ /^\x27([^\x27]*)\x27\s*(?:#.*)?$/) {
                    my $s = $1;
                    print $s =~ m{^(?:/|[A-Za-z]:[\\/])} ? "$s\n" : "\n";
                } else {
                    print "\n";
                }
            ' "$config" | grep -Fxq -e "$candidate_target" -e ''; then
                return 0
            fi
        done
        return 1
    }
    if names_target "$candidate"; then
        return 0
    fi
    if ! registered=$(git worktree list --porcelain); then
        return 0
    fi
    [ -n "$registered" ] || return 0
    printf '%s\n' "$registered" | awk '/^worktree / { sub(/^worktree /, ""); print }' | (
        while IFS= read -r path; do
            if names_target "$path"; then
                exit 0
            fi
        done
        exit 1
    )
}

owned_target() {
    entry=$1
    [ -d "$entry" ] && [ ! -L "$entry" ] || return 1
    marker="$entry/.kudelma-worktree-target"
    [ -f "$marker" ] && [ ! -L "$marker" ] || return 1
    magic=$(sed -n '1p' "$marker")
    worktree=$(sed -n '2p' "$marker")
    owner=$(sed -n '3p' "$marker")
    [ "$magic" = 'Kudelma worktree target v1' ] &&
        [ "$owner" = "$common" ] &&
        [ -n "$worktree" ] &&
        [ "$(printf '%s' "$worktree" | git hash-object --stdin | cut -c 1-16)" = "${entry##*/}" ] &&
        [ "$(wc -l < "$marker" | tr -d ' ')" = 3 ]
}

# Cargo holds an flock(2) on these files while it builds. Take each one,
# exclusive and without waiting, then run the command while holding them all,
# so no build starts or runs in the target until the command ends. A build
# that starts meanwhile waits ("Blocking waiting for file lock"). Exit 75
# means a lock is taken, so a build is running. perl ships with macOS and the
# common Linux systems and has flock built in; macOS has no flock command.
with_cargo_locks() {
    locks=$1
    shift
    printf '%s\n' "$locks" | perl -e '
        use Fcntl qw(:flock);
        my @held;
        while (my $file = <STDIN>) {
            chomp $file;
            next if $file eq "";
            open(my $lock, "<", $file) or exit 75;
            flock($lock, LOCK_EX | LOCK_NB) or exit 75;
            push @held, $lock;
        }
        # system, not exec: the handles close on exec, which would drop
        # the locks.
        my $status = system(@ARGV);
        exit($status == -1 ? 126 : ($status & 127) ? 128 + ($status & 127) : $status >> 8);
    ' "$@"
}

cargo_locks() {
    find "$1" -maxdepth 4 \
        \( -name build -o -name deps -o -name incremental -o -name .fingerprint \) -prune -o \
        -type f \( -name .cargo-lock -o -name .cargo-build-lock -o -name .cargo-artifact-lock \) \
        -print
}

# True when no file in the target changed in
# the last $idle_days days, so no build used it in that time. It reads the
# age of files only: the sweep's own removals change folder times. A
# target that holds only its marker has nothing to clean.
idle() {
    [ -n "$idle_days" ] &&
        [ -n "$(find "$1" -mindepth 1 -maxdepth 1 ! -name .kudelma-worktree-target -print | head -n 1)" ] &&
        [ -z "$(find "$1" -type f -mtime "-$idle_days" -print 2>/dev/null | head -n 1)" ]
}

# Empty one idle live target under Cargo's locks, as `cargo clean` would,
# but keep its ownership marker, so it stays this repository's and the
# worktree builds into it again with no setup. The worktree itself is
# never touched.
clean_idle() {
    entry=$1
    status=0
    if [ "$delete" = 1 ]; then
        with_cargo_locks "$(cargo_locks "$entry")" \
            find "$entry" -mindepth 1 -maxdepth 1 ! -name .kudelma-worktree-target \
            -exec rm -rf {} + || status=$?
        verb=cleaned
    else
        with_cargo_locks "$(cargo_locks "$entry")" true || status=$?
        verb='would clean'
    fi
    case $status in
        0) printf '%s\t%s\t%s\n' "$verb" "$size" "$entry" ;;
        75) printf 'busy\t%s\n' "$entry" ;;
        *)
            printf 'clean failed\t%s\n' "$entry"
            return 1
            ;;
    esac
}

# Sweep one live target under Cargo's locks. A sweep never removes the
# target itself, only stale folders and unused object files inside it, and
# only folders nothing changed in for $days days, so a build that starts
# later loses nothing it made recently. An idle target is cleaned instead.
sweep() {
    entry=$1
    if [ "$delete" = 1 ]; then
        sweep_mode=delete
    else
        sweep_mode=list
    fi
    # Recheck just before reading or removing anything, as prune does.
    owned_target "$entry" && is_live "$worktree" "$entry" || return 0
    if idle "$entry"; then
        clean_idle "$entry"
        return
    fi
    status=0
    if [ "$sweep_mode" = delete ]; then
        with_cargo_locks "$(cargo_locks "$entry")" \
            sh "$scripts_dir/sweep-target.sh" "$entry" "$days" delete || status=$?
    else
        # A dry run only reads, so it checks that no build is running and
        # lets go of the locks before measuring, which can take minutes on
        # a large target. Holding them that long would stall a build.
        with_cargo_locks "$(cargo_locks "$entry")" true || status=$?
        if [ "$status" = 0 ]; then
            sh "$scripts_dir/sweep-target.sh" "$entry" "$days" list || status=$?
        fi
    fi
    case $status in
        0) ;;
        75) printf 'busy\t%s\n' "$entry" ;;
        *)
            printf 'sweep failed\t%s\n' "$entry"
            return 1
            ;;
    esac
}

# A target an earlier prune renamed and did not finish removing: a plain
# folder named .deleting- and a target's 16-digit key. Only a prune makes
# these, after its checks passed, so the next prune removes the rest.
unfinished() {
    name=${1##*/}
    key=${name#.deleting-}
    [ "$name" != "$key" ] && [ "${#key}" -eq 16 ] && [ -d "$1" ] && [ ! -L "$1" ] || return 1
    case $key in
        *[!0-9a-f]*) return 1 ;;
    esac
}

# One failed sweep does not stop the others; the exit status reports it.
find "$target_root" -mindepth 1 -maxdepth 1 -print | {
    failed=0
    while IFS= read -r entry; do
        size=$(du -sh "$entry" 2>/dev/null | awk '{ print $1 }')
        if unfinished "$entry"; then
            printf 'unfinished\t%s\t%s\n' "$size" "$entry"
            if [ "$mode" = prune ]; then
                rm -rf "$entry"
                printf 'finished\t%s\n' "$entry"
            elif [ "$mode" = list ]; then
                printf 'would finish\t%s\n' "$entry"
            fi
        elif owned_target "$entry"; then
            if is_live "$worktree" "$entry"; then
                printf 'active\t%s\t%s\t%s\n' "$size" "$entry" "$worktree"
                if [ "$mode" = sweep ]; then
                    sweep "$entry" || failed=1
                fi
            else
                printf 'orphan\t%s\t%s\t%s\n' "$size" "$entry" "$worktree"
                if [ "$mode" = prune ]; then
                    # Recheck immediately before deletion. Never follow a target
                    # directory symlink or remove a target still in use.
                    if owned_target "$entry" && ! is_live "$worktree" "$entry"; then
                        # Rename first, so a prune cut off halfway leaves a
                        # folder that says what it is, and the next prune
                        # finishes it, instead of an unmarked half that
                        # shows as unknown.
                        doomed="$target_root/.deleting-${entry##*/}"
                        if [ -d "$doomed" ] && [ ! -L "$doomed" ]; then
                            rm -rf "$doomed"
                        fi
                        # Under Cargo's locks, so a build still running
                        # there, started before its config changed, keeps
                        # its target.
                        status=0
                        with_cargo_locks "$(cargo_locks "$entry")" mv "$entry" "$doomed" || status=$?
                        if [ "$status" = 0 ]; then
                            rm -rf "$doomed"
                            printf 'pruned\t%s\n' "$entry"
                        elif [ "$status" = 75 ]; then
                            printf 'busy\t%s\n' "$entry"
                        else
                            failed=1
                        fi
                    fi
                elif [ "$mode" = list ]; then
                    printf 'would prune\t%s\n' "$entry"
                fi
            fi
        else
            printf 'unknown\t%s\t%s\n' "$size" "$entry"
        fi
    done
    exit "$failed"
}
