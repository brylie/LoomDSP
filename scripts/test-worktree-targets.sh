#!/bin/sh
# Exercise target ownership and pruning in an isolated temporary repository.
set -eu

scripts_dir=$(cd "$(dirname "$0")" && pwd -P)
scratch=$(mktemp -d "${TMPDIR:-/tmp}/loom-worktree-targets.XXXXXX")
scratch=$(cd "$scratch" && pwd -P)
trap 'rm -rf "$scratch"' EXIT HUP INT TERM
repo="$scratch/repo with spaces"
targets="$scratch/target root with spaces"
worktree="$scratch/worktree with spaces"
mkdir -p "$repo" "$targets"
git -C "$repo" init -q
git -C "$repo" -c user.name=Test -c user.email=test@example.invalid commit -q --allow-empty -m init
git -C "$repo" worktree add -q -b test-worktree "$worktree"

key=$(printf '%s' "$worktree" | git hash-object --stdin | cut -c 1-16)
target="$targets/$key"
"$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
[ -f "$target/.loomdsp-worktree-target" ]
config="$worktree/.cargo/config.toml"

# Builds use half the cores, rounded up.
cores=$(getconf _NPROCESSORS_ONLN)
grep -Fxq "jobs = $(((cores + 1) / 2))" "$config"
# A checkout with no wrapper script gets no wrapper, so Cargo never runs a
# missing file.
if grep -q '^rustc-wrapper' "$config"; then
    echo 'setup wrote a wrapper the checkout does not have' >&2
    exit 1
fi
# LOOM_BUILD_JOBS sets the jobs, and a checkout with the wrapper gets it,
# by its own path.
mkdir -p "$worktree/scripts"
: > "$worktree/scripts/rustc-wrapper.sh"
LOOM_BUILD_JOBS=3 "$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
grep -Fxq 'jobs = 3' "$config"
grep -Fxq "rustc-wrapper = \"$worktree/scripts/rustc-wrapper.sh\"" "$config"
# On Windows, Cargo cannot run a shell script as its wrapper, so there is
# none, though the checkout has the script.
for uname in MINGW64_NT-10.0 MSYS_NT-10.0 CYGWIN_NT-10.0; do
    LOOM_UNAME=$uname "$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
    if grep -q '^rustc-wrapper' "$config"; then
        echo "setup wrote a shell wrapper on $uname" >&2
        exit 1
    fi
done
rm -r "$worktree/scripts"
# Only macOS packs debug info, since there the default leaves object files
# behind on every rebuild; on Linux the setting would change the build.
LOOM_UNAME=Darwin "$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
grep -Fxq '[profile.dev]' "$config"
grep -Fxq 'split-debuginfo = "packed"' "$config"
grep -Fxq 'debug = "line-tables-only"' "$config"
for uname in Linux MINGW64_NT-10.0; do
    LOOM_UNAME=$uname "$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
    if grep -q 'split-debuginfo' "$config"; then
        echo "setup packed debug info on $uname" >&2
        exit 1
    fi
done

# A symlink to the same managed directory must still be rejected by setup.
mv "$target" "$scratch/real target"
ln -s "$scratch/real target" "$target"
if "$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null 2>&1; then
    echo 'setup accepted a symlinked target' >&2
    exit 1
fi
rm "$target"
mv "$scratch/real target" "$target"
grep -Fxq "$worktree" "$target/.loomdsp-worktree-target"

# A generated config can safely adopt its own old unmarked target.
rm "$target/.loomdsp-worktree-target"
"$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
[ -f "$target/.loomdsp-worktree-target" ]

mkdir "$targets/unmarked legacy"
printf 'keep\n' > "$targets/unmarked legacy/build"
mkdir "$scratch/unrelated"
printf 'keep\n' > "$scratch/unrelated/build"
ln -s "$scratch/unrelated" "$targets/symlink target"
foreign_worktree="$scratch/foreign worktree"
foreign_key=$(printf '%s' "$foreign_worktree" | git hash-object --stdin | cut -c 1-16)
mkdir "$targets/$foreign_key"
printf 'LoomDSP worktree target v1\n%s\n%s\n' "$foreign_worktree" "$scratch/other-repository" > "$targets/$foreign_key/.loomdsp-worktree-target"

cd "$repo"
"$scripts_dir/worktree-targets.sh" "$targets" > "$scratch/live.txt"
grep -Fq "active	" "$scratch/live.txt"
grep -Fq "$target" "$scratch/live.txt"
grep -Fq "unknown	" "$scratch/live.txt"
grep -Fq "$targets/unmarked legacy" "$scratch/live.txt"
grep -Fq "$targets/symlink target" "$scratch/live.txt"
[ -d "$target" ]
"$scripts_dir/worktree-targets.sh" "$targets" --prune > "$scratch/active-prune.txt"
[ -d "$target" ]
[ -f "$targets/unmarked legacy/build" ]
[ -f "$scratch/unrelated/build" ]

moved_worktree="$scratch/moved worktree with spaces"
git worktree move "$worktree" "$moved_worktree"
"$scripts_dir/worktree-targets.sh" "$targets" --prune > "$scratch/moved-prune.txt"
grep -Fq "active	" "$scratch/moved-prune.txt"
[ -d "$target" ]

git worktree remove --force "$moved_worktree"
"$scripts_dir/worktree-targets.sh" "$targets" > "$scratch/dry-run.txt"
grep -Fq "orphan	" "$scratch/dry-run.txt"
grep -Fq "would prune	$target" "$scratch/dry-run.txt"
[ -d "$target" ]

# A prune cut off partway left a renamed half; the dry run names it, and
# the next prune finishes it. A look-alike that is a symlink or has no
# hex key is not touched.
half="$targets/.deleting-0123456789abcdef"
mkdir -p "$half/debug"
printf 'half\n' > "$half/debug/left"
mkdir "$targets/.deleting-not-a-key"
ln -s "$scratch/unrelated" "$targets/.deleting-fedcba9876543210"
"$scripts_dir/worktree-targets.sh" "$targets" > "$scratch/dry-run.txt"
grep -Fq "would finish	$half" "$scratch/dry-run.txt"
[ -d "$half" ]
"$scripts_dir/worktree-targets.sh" "$targets" --prune > "$scratch/prune.txt"
grep -Fq "pruned	$target" "$scratch/prune.txt"
grep -Fq "finished	$half" "$scratch/prune.txt"
[ ! -e "$target" ]
[ ! -e "$half" ]
[ ! -e "$targets/.deleting-$key" ]
[ -d "$targets/.deleting-not-a-key" ]
[ -L "$targets/.deleting-fedcba9876543210" ]
[ -f "$targets/unmarked legacy/build" ]
[ -f "$scratch/unrelated/build" ]
[ -f "$targets/$foreign_key/.loomdsp-worktree-target" ]
[ -L "$targets/symlink target" ]

# A target root that exists but cannot be read is an error, not an empty
# root, so a job without access to the drive does not end as a success.
# Root reads any folder, so the check means nothing there.
if [ "$(id -u)" != 0 ]; then
    mkdir "$scratch/unreadable root"
    chmod 000 "$scratch/unreadable root"
    if "$scripts_dir/worktree-targets.sh" "$scratch/unreadable root" > "$scratch/unreadable.txt" 2>&1; then
        chmod 700 "$scratch/unreadable root"
        echo 'an unreadable target root passed' >&2
        exit 1
    fi
    chmod 700 "$scratch/unreadable root"
    grep -Fq 'Cannot read the target root' "$scratch/unreadable.txt"
fi

printf 'worktree target tests passed\n'
