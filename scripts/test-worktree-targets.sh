#!/bin/sh
# Exercise target ownership and pruning in an isolated temporary repository.
set -eu

scripts_dir=$(cd "$(dirname "$0")" && pwd -P)
scratch=$(mktemp -d "${TMPDIR:-/tmp}/kudelma-worktree-targets.XXXXXX")
scratch=$(cd "$scratch" && pwd -P)
trap 'rm -rf "$scratch"' EXIT HUP INT TERM
# The tests up to the mbx ones below are for a target of the worktree's own,
# so they turn mbx off. Cargo's home is empty, so no config of the person
# running the tests sets a target-dir.
KUDELMA_MBX=0
CARGO_HOME="$scratch/cargo home"
mkdir -p "$CARGO_HOME"
export KUDELMA_MBX CARGO_HOME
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
[ -f "$target/.kudelma-worktree-target" ]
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
# KUDELMA_BUILD_JOBS sets the jobs, and a checkout with the wrapper gets it,
# by its own path.
mkdir -p "$worktree/scripts"
: > "$worktree/scripts/rustc-wrapper.sh"
KUDELMA_BUILD_JOBS=3 "$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
grep -Fxq 'jobs = 3' "$config"
grep -Fxq "rustc-wrapper = \"$worktree/scripts/rustc-wrapper.sh\"" "$config"
# On Windows, Cargo cannot run a shell script as its wrapper, so there is
# none, though the checkout has the script.
for uname in MINGW64_NT-10.0 MSYS_NT-10.0 CYGWIN_NT-10.0; do
    KUDELMA_UNAME=$uname "$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
    if grep -q '^rustc-wrapper' "$config"; then
        echo "setup wrote a shell wrapper on $uname" >&2
        exit 1
    fi
done
rm -r "$worktree/scripts"
# Only macOS packs debug info, since there the default leaves object files
# behind on every rebuild; on Linux the setting would change the build.
KUDELMA_UNAME=Darwin "$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
grep -Fxq '[profile.dev]' "$config"
grep -Fxq 'split-debuginfo = "packed"' "$config"
grep -Fxq 'debug = "line-tables-only"' "$config"
for uname in Linux MINGW64_NT-10.0; do
    KUDELMA_UNAME=$uname "$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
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
grep -Fxq "$worktree" "$target/.kudelma-worktree-target"

# A generated config can safely adopt its own old unmarked target.
rm "$target/.kudelma-worktree-target"
"$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
[ -f "$target/.kudelma-worktree-target" ]

mkdir "$targets/unmarked legacy"
printf 'keep\n' > "$targets/unmarked legacy/build"
mkdir "$scratch/unrelated"
printf 'keep\n' > "$scratch/unrelated/build"
ln -s "$scratch/unrelated" "$targets/symlink target"
foreign_worktree="$scratch/foreign worktree"
foreign_key=$(printf '%s' "$foreign_worktree" | git hash-object --stdin | cut -c 1-16)
mkdir "$targets/$foreign_key"
printf 'Kudelma worktree target v1\n%s\n%s\n' "$foreign_worktree" "$scratch/other-repository" > "$targets/$foreign_key/.kudelma-worktree-target"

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
[ -f "$targets/$foreign_key/.kudelma-worktree-target" ]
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


# The wrapper refuses a crate under its checkout's .claude/worktrees/: that
# worktree borrowed the checkout's Cargo config. The message names the
# worktree and the setup command with the checkout's target root. A crate of
# the checkout itself, and a registry crate, compile (here: run `true`).
guard="$scratch/guard checkout"
mkdir -p "$guard/scripts" "$guard/.cargo" "$guard/.claude/worktrees/borrowed/crates/x"
cp "$scripts_dir/rustc-wrapper.sh" "$guard/scripts/"
printf '[build]\ntarget-dir = "%s/0123456789abcdef"\n' "$targets" > "$guard/.cargo/config.toml"
if out=$(KUDELMA_SCCACHE= PATH=/usr/bin:/bin CARGO_MANIFEST_DIR="$guard/.claude/worktrees/borrowed/crates/x" \
    sh "$guard/scripts/rustc-wrapper.sh" true 2>&1); then
    echo 'the wrapper compiled a crate of a worktree that borrowed the config' >&2
    exit 1
fi
printf '%s\n' "$out" | grep -Fq "$guard/.claude/worktrees/borrowed"
printf '%s\n' "$out" | grep -Fq "scripts/setup-worktree-target.sh \"$targets\""
printf '%s\n' "$out" | grep -Fq 'mise trust && mise install'
KUDELMA_SCCACHE= PATH=/usr/bin:/bin CARGO_MANIFEST_DIR="$guard/crates/x" sh "$guard/scripts/rustc-wrapper.sh" true
KUDELMA_SCCACHE= PATH=/usr/bin:/bin CARGO_MANIFEST_DIR="$HOME/.cargo/registry/src/x" sh "$guard/scripts/rustc-wrapper.sh" true

# With mbx, setup leaves the target to mbx: the config sets no target-dir,
# and keeps a comment the external-drive hook looks for. It
# sets mbx's store beside the target root, one budget, and the idle age,
# each only when it differs. A stub mbx keeps the settings in a file.
stub="$scratch/mbx stub"
settings="$scratch/mbx settings"
sets="$scratch/mbx sets"
: > "$settings"
: > "$sets"
cat > "$stub" <<STUB
#!/bin/sh
[ "\$1" = settings ] || exit 2
case \$2 in
get) sed -n "s|^\$3=||p" "$settings" ;;
set)
    grep -v "^\$3=" "$settings" > "$settings.new" || true
    printf '%s=%s\n' "\$3" "\$4" >> "$settings.new"
    mv "$settings.new" "$settings"
    printf '%s\n' "\$3" >> "$sets"
    ;;
esac
STUB
chmod +x "$stub"
mbx_worktree="$scratch/mbx worktree"
cd "$repo"
git worktree add -q -b test-mbx "$mbx_worktree"
mbx_config="$mbx_worktree/.cargo/config.toml"
KUDELMA_MBX=$stub "$scripts_dir/setup-worktree-target.sh" "$targets" "$mbx_worktree" > "$scratch/mbx.txt"
grep -Fq 'mbx manages the Cargo target' "$scratch/mbx.txt"
if grep -q '^target-dir' "$mbx_config"; then
    echo 'setup set a target-dir for mbx' >&2
    exit 1
fi
grep -q '^jobs = ' "$mbx_config"
grep -Fq "target-dir = \"$targets/\"" "$mbx_config"
grep -Fxq "cache_dir=$scratch/mbx" "$settings"
grep -Fxq 'gc.max_total_size=300GiB' "$settings"
grep -Fxq 'target.max_age=1d' "$settings"
[ "$(wc -l < "$sets")" -eq 3 ]
KUDELMA_MBX=$stub "$scripts_dir/setup-worktree-target.sh" "$targets" "$mbx_worktree" >/dev/null
[ "$(wc -l < "$sets")" -eq 3 ]
KUDELMA_MBX=$stub KUDELMA_BUILD_BUDGET=100GiB "$scripts_dir/setup-worktree-target.sh" "$targets" "$mbx_worktree" >/dev/null
grep -Fxq 'gc.max_total_size=100GiB' "$settings"
# On Windows there is no mbx.
KUDELMA_MBX=$stub KUDELMA_UNAME=MINGW64_NT-10.0 "$scripts_dir/setup-worktree-target.sh" "$targets" "$mbx_worktree" >/dev/null
grep -q '^target-dir' "$mbx_config"

# A target-dir that the worktree would inherit, from a checkout above it or
# from Cargo's home, keeps mbx off, with a warning that says what to fix.
mkdir -p "$repo/.cargo"
printf '[build]\ntarget-dir = "%s/shared"\n' "$targets" > "$repo/.cargo/config.toml"
nested="$repo/.claude/worktrees/nested"
git worktree add -q -b test-nested "$nested"
KUDELMA_MBX=$stub "$scripts_dir/setup-worktree-target.sh" "$targets" "$nested" > /dev/null 2> "$scratch/nested.txt"
grep -Fq "$repo/.cargo/config.toml sets a target-dir" "$scratch/nested.txt"
grep -q '^target-dir' "$nested/.cargo/config.toml"
git worktree remove --force "$nested"
rm "$repo/.cargo/config.toml"
printf '[build]\ntarget-dir = "%s/shared"\n' "$targets" > "$CARGO_HOME/config.toml"
KUDELMA_MBX=$stub "$scripts_dir/setup-worktree-target.sh" "$targets" "$mbx_worktree" > /dev/null 2> "$scratch/home.txt"
grep -Fq 'Remove the target-dir line there' "$scratch/home.txt"
grep -q '^target-dir' "$mbx_config"
rm "$CARGO_HOME/config.toml"
KUDELMA_MBX=$stub "$scripts_dir/setup-worktree-target.sh" "$targets" "$mbx_worktree" >/dev/null
if grep -q '^target-dir' "$mbx_config"; then
    echo 'setup kept a target-dir after the inherited one went' >&2
    exit 1
fi

# Crack 1: a worktree still on disk whose config no longer names its old
# target (here mbx took over) leaves that target an orphan, and a prune
# empties it. A build that still holds Cargo's lock there keeps it.
mbx_key=$(printf '%s' "$mbx_worktree" | git hash-object --stdin | cut -c 1-16)
old_target="$targets/$mbx_key"
[ -f "$old_target/.kudelma-worktree-target" ]
[ -d "$mbx_worktree" ]
"$scripts_dir/worktree-targets.sh" "$targets" > "$scratch/unused.txt"
grep -Fq "would prune	$old_target" "$scratch/unused.txt"
mkdir -p "$old_target/debug"
: > "$old_target/debug/.cargo-lock"
perl -e 'use Fcntl qw(:flock); open(my $l, "<", $ARGV[0]) or die; flock($l, LOCK_EX) or die; print "held\n"; $| = 1; sleep 60' \
    "$old_target/debug/.cargo-lock" > "$scratch/held.txt" &
holder=$!
while [ ! -s "$scratch/held.txt" ]; do sleep 0.1; done
"$scripts_dir/worktree-targets.sh" "$targets" --prune > "$scratch/busy.txt"
kill "$holder"
wait "$holder" 2>/dev/null || true
grep -Fq "busy	$old_target" "$scratch/busy.txt"
[ -d "$old_target" ]
"$scripts_dir/worktree-targets.sh" "$targets" --prune > "$scratch/unused-prune.txt"
grep -Fq "pruned	$old_target" "$scratch/unused-prune.txt"
[ ! -e "$old_target" ]
[ -d "$mbx_worktree" ]

# Cargo reads `.cargo/config` too, before `config.toml`. One in Cargo's
# home that sets target-dir keeps mbx off as well.
printf '[build]\ntarget-dir = "%s/shared"\n' "$targets" > "$CARGO_HOME/config"
KUDELMA_MBX=$stub "$scripts_dir/setup-worktree-target.sh" "$targets" "$mbx_worktree" > /dev/null 2> "$scratch/legacy-name.txt"
grep -Fq "$CARGO_HOME/config sets a target-dir" "$scratch/legacy-name.txt"
rm "$CARGO_HOME/config"

# A target stays in use whatever form its config gives the line: a comment
# after it, the dotted key, or the old file name. A value that cannot be
# read, or a relative one, keeps it too, since a doubt never deletes.
kept="$scratch/kept worktree"
git worktree add -q -b test-kept "$kept"
"$scripts_dir/setup-worktree-target.sh" "$targets" "$kept" >/dev/null
kept_key=$(printf '%s' "$kept" | git hash-object --stdin | cut -c 1-16)
kept_target="$targets/$kept_key"
kept_config="$kept/.cargo/config.toml"
check_kept() {
    "$scripts_dir/worktree-targets.sh" "$targets" > "$scratch/kept.txt"
    if ! grep -Fq "	$kept_target	$kept" "$scratch/kept.txt" || grep -Fq "would prune	$kept_target" "$scratch/kept.txt"; then
        echo "a target in use counted as unused: $1" >&2
        exit 1
    fi
}
check_kept 'as setup writes it'
sed "s|^target-dir = .*|target-dir = \"$kept_target\" # kept|" "$kept_config" > "$kept_config.new"
mv "$kept_config.new" "$kept_config"
check_kept 'with a comment'
printf 'build.target-dir = "%s"\n' "$kept_target" > "$kept_config"
check_kept 'as a dotted key'
mv "$kept_config" "$kept/.cargo/config"
check_kept 'in .cargo/config'
printf '[build]\ntarget-dir = "target"\n' > "$kept/.cargo/config"
check_kept 'relative'
printf '[build]\ntarget-dir = { odd = 1 }\n' > "$kept/.cargo/config"
check_kept 'unreadable value'
rm "$kept/.cargo/config"
"$scripts_dir/worktree-targets.sh" "$targets" > "$scratch/kept.txt"
grep -Fq "would prune	$kept_target" "$scratch/kept.txt"
printf 'worktree target tests passed\n'
