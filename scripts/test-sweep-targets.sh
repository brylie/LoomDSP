#!/bin/sh
# Exercise the sweep of stale build output on fake target folders, in an
# isolated temporary repository.
set -eu

scripts_dir=$(cd "$(dirname "$0")" && pwd -P)
scratch=$(mktemp -d "${TMPDIR:-/tmp}/kudelma-sweep-targets.XXXXXX")
scratch=$(cd "$scratch" && pwd -P)
holder=""
cleanup() {
    # Stop only the lock holder this test started, by its own ID.
    if [ -n "$holder" ]; then
        kill "$holder" 2>/dev/null || true
    fi
    rm -rf "$scratch"
}
trap cleanup EXIT HUP INT TERM
repo="$scratch/repo with spaces"
targets="$scratch/target root with spaces"
worktree="$scratch/worktree with spaces"
mkdir -p "$repo" "$targets"
git -C "$repo" init -q
git -C "$repo" -c user.name=Test -c user.email=test@example.invalid commit -q --allow-empty -m init
git -C "$repo" worktree add -q -b test-worktree "$worktree"
"$scripts_dir/setup-worktree-target.sh" "$targets" "$worktree" >/dev/null
key=$(printf '%s' "$worktree" | git hash-object --stdin | cut -c 1-16)
target="$targets/$key"

fail() {
    echo "$*" >&2
    exit 1
}

# Write a file, making its folders.
put() {
    mkdir -p "$(dirname "$1")"
    printf 'build output\n' > "$1"
}

# A long-lived target with every kind of folder the sweep looks at.
debug="$target/debug"
for lock in .cargo-lock .cargo-build-lock .cargo-artifact-lock; do
    put "$debug/$lock"
done
old_unit="$debug/build/foo/aaaaaaaaaaaaaaaa"
fresh_unit="$debug/build/foo/bbbbbbbbbbbbbbbb"
touched_unit="$debug/build/bar/cccccccccccccccc"
only_unit="$debug/build/gone/eeeeeeeeeeeeeeee"
old_script="$debug/build/bar-dddddddddddddddd"
old_session="$debug/incremental/foo-0abc"
fresh_session="$debug/incremental/bar-1def"
for unit in "$old_unit" "$fresh_unit" "$touched_unit" "$only_unit"; do
    put "$unit/fingerprint/lib"
    put "$unit/out/lib.rlib"
done
put "$old_script/out/generated.rs"
put "$old_script/output"
put "$debug/deps/libfoo-aaaaaaaaaaaaaaaa.rlib"
put "$debug/.fingerprint/foo-aaaaaaaaaaaaaaaa/lib"
put "$old_session/s-1-abc/query-cache.bin"
put "$old_session/s-1-abc.lock"
put "$fresh_session/s-2-def/query-cache.bin"
put "$debug/kudelma-app"
# A profile still on the layout before Cargo 1.100 keeps that layout, since
# an older Cargo would read it. Its incremental state is swept all the same.
release="$target/release"
put "$release/.cargo-lock"
put "$release/deps/libbaz-ffffffffffffffff.rlib"
put "$release/build/baz-ffffffffffffffff/output"
put "$release/incremental/baz-2abc/s-3-abc/query-cache.bin"
# Profile folders are found by their lock files, at any depth Cargo uses.
coverage_unit="$target/llvm-cov-target/debug/build/foo/9999999999999999"
put "$target/llvm-cov-target/debug/.cargo-lock"
put "$coverage_unit/fingerprint/lib"

# Units whose out folders hold object files, as a macOS debug build leaves
# them. Fake `nm` and `ar` stand in for the real tools, so this runs on any
# OS: `nm -ap` prints the OSO lines a fake binary holds, and `ar t` prints
# the member names a fake rlib holds, one per line.
mkdir -p "$scratch/bin"
cat > "$scratch/bin/nm" <<'TOOL'
#!/bin/sh
for file; do :; done
grep -q 'broken binary' "$file" && exit 1
grep ' OSO ' "$file" || true
TOOL
cat > "$scratch/bin/ar" <<'TOOL'
#!/bin/sh
[ "$1" = t ] && cat "$2"
TOOL
chmod +x "$scratch/bin/nm" "$scratch/bin/ar"
PATH="$scratch/bin:$PATH"
export PATH
# A test binary: the debug map names one object, older than the binary
# (hard links keep the time of the first write), and the binary's own name
# in an rlib member form, which is not a file here.
app_out="$debug/build/app/1111111111111111/out"
put "$app_out/../fingerprint/test-bin-app"
printf '0000000000000000 - 00 0001   OSO %s\n0000000000000000 - 00 0001   OSO %s\n' \
    "$app_out/app-1111111111111111.used.rcgu.o" \
    "$app_out/../../../deps/libdep.rlib(dep.member.rcgu.o)" > "$scratch/app-map"
mkdir -p "$app_out"
cp "$scratch/app-map" "$app_out/app-1111111111111111"
chmod +x "$app_out/app-1111111111111111"
put "$app_out/app-1111111111111111.used.rcgu.o"
put "$app_out/app-1111111111111111.old.rcgu.o"
ln "$app_out/app-1111111111111111.old.rcgu.o" "$app_out/app-1111111111111111.old-link.rcgu.o"
put "$app_out/app-1111111111111111.new.rcgu.o"
# An object a C build script wrote is not rustc's, so it stays.
put "$app_out/native.o"
# A library: its rlib holds one member; another object of the same crate is
# left from an earlier session.
lib_out="$debug/build/lib/2222222222222222/out"
put "$lib_out/../fingerprint/lib-lib"
mkdir -p "$lib_out"
printf 'lib-2222222222222222.member.rcgu.o\n' > "$lib_out/liblib-2222222222222222.rlib"
put "$lib_out/lib-2222222222222222.member.rcgu.o"
put "$lib_out/lib-2222222222222222.old.rcgu.o"
# A binary with no debug map (a Linux build), one whose nm fails, and a unit
# with objects but no binary or rlib: nothing there can be told apart, so
# nothing goes.
nomap_out="$debug/build/nomap/3333333333333333/out"
put "$nomap_out/../fingerprint/bin-nomap"
put "$nomap_out/nomap-3333333333333333"
chmod +x "$nomap_out/nomap-3333333333333333"
put "$nomap_out/nomap-3333333333333333.a.rcgu.o"
broken_out="$debug/build/broken/4444444444444444/out"
put "$broken_out/../fingerprint/bin-broken"
mkdir -p "$broken_out"
printf 'broken binary\n' > "$broken_out/broken-4444444444444444"
chmod +x "$broken_out/broken-4444444444444444"
put "$broken_out/broken-4444444444444444.a.rcgu.o"
# A binary whose map names objects only under another spelling of the
# folder (a moved target): none of its objects can be told apart.
elsewhere_out="$debug/build/elsewhere/6666666666666666/out"
put "$elsewhere_out/../fingerprint/bin-elsewhere"
mkdir -p "$elsewhere_out"
printf '0000000000000000 - 00 0001   OSO /moved/target/elsewhere-6666666666666666.a.rcgu.o\n' \
    > "$elsewhere_out/elsewhere-6666666666666666"
chmod +x "$elsewhere_out/elsewhere-6666666666666666"
put "$elsewhere_out/elsewhere-6666666666666666.a.rcgu.o"
lonely_out="$debug/build/lonely/5555555555555555/out"
put "$lonely_out/../fingerprint/lib-lonely"
put "$lonely_out/lonely-5555555555555555.a.rcgu.o"

# A target that is not live and one with no marker are never swept.
orphan_key=$(printf '%s' "$scratch/removed worktree" | git hash-object --stdin | cut -c 1-16)
orphan_unit="$targets/$orphan_key/debug/build/foo/aaaaaaaaaaaaaaaa"
put "$targets/$orphan_key/debug/.cargo-lock"
put "$orphan_unit/fingerprint/lib"
common=$(git -C "$repo" rev-parse --path-format=absolute --git-common-dir)
common=$(cd "$common" && pwd -P)
printf 'Kudelma worktree target v1\n%s\n%s\n' "$scratch/removed worktree" "$common" > "$targets/$orphan_key/.kudelma-worktree-target"
unknown_unit="$targets/unmarked legacy/debug/build/foo/aaaaaaaaaaaaaaaa"
put "$targets/unmarked legacy/debug/.cargo-lock"
put "$unknown_unit/fingerprint/lib"

# Age everything, folders included, then bring back what a recent build
# wrote: two whole folders, and one file in an otherwise old unit. Appending
# changes the file and leaves its folder's own time old.
find "$targets" -exec touch -t 202001010000 {} +
for fresh in "$fresh_unit" "$fresh_session" "$debug/build/app" "$debug/build/lib" \
    "$debug/build/nomap" "$debug/build/broken" "$debug/build/lonely" "$debug/build/elsewhere"; do
    find "$fresh" -exec touch {} +
done
# The objects a binary or rlib uses keep their old time; age is not the rule.
touch -t 202001010000 "$app_out/app-1111111111111111.used.rcgu.o" \
    "$lib_out/lib-2222222222222222.member.rcgu.o"
printf 'rebuilt\n' >> "$touched_unit/out/lib.rlib"

# A symlink in a build folder is never followed or removed.
mkdir "$scratch/outside"
put "$scratch/outside/keep"
touch -t 202001010000 "$scratch/outside" "$scratch/outside/keep"
ln -s "$scratch/outside" "$debug/build/linked"

swept="$old_unit
$only_unit
$old_script
$debug/deps
$debug/.fingerprint
$old_session
$release/incremental/baz-2abc
$coverage_unit"
# Object files go one by one; their out folders stay and are listed.
object_outs="$app_out
$lib_out"
unused_objects="$app_out/app-1111111111111111.old.rcgu.o
$app_out/app-1111111111111111.old-link.rcgu.o
$app_out/app-1111111111111111.new.rcgu.o
$lib_out/lib-2222222222222222.old.rcgu.o"
used_objects="$app_out/app-1111111111111111.used.rcgu.o
$app_out/app-1111111111111111
$app_out/native.o
$lib_out/lib-2222222222222222.member.rcgu.o
$lib_out/liblib-2222222222222222.rlib
$nomap_out/nomap-3333333333333333.a.rcgu.o
$broken_out/broken-4444444444444444.a.rcgu.o
$lonely_out/lonely-5555555555555555.a.rcgu.o
$elsewhere_out/elsewhere-6666666666666666.a.rcgu.o"
kept="$fresh_unit
$touched_unit
$fresh_session
$debug/kudelma-app
$release/deps
$release/build/baz-ffffffffffffffff
$orphan_unit
$unknown_unit
$scratch/outside/keep
$used_objects"

# Each path in the list exists, or none does.
all_exist() {
    printf '%s\n' "$1" | while IFS= read -r path; do
        [ -e "$path" ] || fail "missing: $path"
    done
}
none_exist() {
    printf '%s\n' "$1" | while IFS= read -r path; do
        [ ! -e "$path" ] || fail "not swept: $path"
    done
}

# The flags are checked before anything is read.
for args in "--delete" "--days 3" "--sweep --days 0" "--sweep --days x" "--prune --sweep" "--sweep --bogus" \
    "--idle-days 30" "--prune --idle-days 30" "--sweep --idle-days 0" "--sweep --idle-days x" "--sweep --idle-days"; do
    # shellcheck disable=SC2086
    if "$scripts_dir/worktree-targets.sh" "$targets" $args >/dev/null 2>&1; then
        fail "accepted: $args"
    fi
done

cd "$repo"
# The dry run lists what it would remove, with sizes, and removes nothing.
"$scripts_dir/worktree-targets.sh" "$targets" --sweep > "$scratch/dry.txt"
grep -Fq "active	" "$scratch/dry.txt" || fail 'dry run lists no active target'
grep -Fq "total	" "$scratch/dry.txt" || fail 'dry run gives no total'
if grep -Eq '^(would prune|pruned)	' "$scratch/dry.txt"; then
    fail 'sweep mode pruned or offered to prune'
fi
grep '^would sweep	' "$scratch/dry.txt" | while IFS="$(printf '\t')" read -r _ kind size path; do
    [ -n "$kind" ] && [ -n "$size" ] && [ -n "$path" ] || fail "incomplete line for $path"
done
awk -F '\t' '$1 == "would sweep" { print $4 }' "$scratch/dry.txt" | sort > "$scratch/dry-paths.txt"
printf '%s\n%s\n' "$swept" "$object_outs" | sort > "$scratch/expected-paths.txt"
cmp -s "$scratch/dry-paths.txt" "$scratch/expected-paths.txt" ||
    fail "dry run listed the wrong folders: $(diff "$scratch/expected-paths.txt" "$scratch/dry-paths.txt")"
grep -Fq "would sweep	unit	" "$scratch/dry.txt" || fail 'no unit kind'
grep -Fq "would sweep	incremental	" "$scratch/dry.txt" || fail 'no incremental kind'
grep -Fq "would sweep	old-layout	" "$scratch/dry.txt" || fail 'no old-layout kind'
grep -Fq "would sweep	objects	" "$scratch/dry.txt" || fail 'no objects kind'
all_exist "$swept"
all_exist "$unused_objects"
all_exist "$kept"

# While a build holds one of Cargo's locks, the target is skipped whole,
# even by a delete run. This holder takes the lock as Cargo does, with
# flock(2), and says when it has it.
perl -e '
    use Fcntl qw(:flock);
    open(my $lock, "<", $ARGV[0]) or die "open: $!";
    flock($lock, LOCK_EX) or die "flock: $!";
    open(my $ready, ">", $ARGV[1]) or die "ready: $!";
    close $ready;
    sleep 60;
' "$debug/.cargo-build-lock" "$scratch/held" &
holder=$!
tries=0
while [ ! -e "$scratch/held" ]; do
    tries=$((tries + 1))
    [ "$tries" -le 100 ] || fail 'the lock holder never took the lock'
    sleep 0.1
done
"$scripts_dir/worktree-targets.sh" "$targets" --sweep --delete > "$scratch/busy.txt"
grep -Fxq "busy	$target" "$scratch/busy.txt" || fail 'a held lock did not make the target busy'
if grep -q '^swept	' "$scratch/busy.txt"; then
    fail 'swept a target whose lock was held'
fi
all_exist "$swept"
"$scripts_dir/worktree-targets.sh" "$targets" --sweep > "$scratch/busy-dry.txt"
grep -Fxq "busy	$target" "$scratch/busy-dry.txt" || fail 'a dry run read a target whose lock was held'
kill "$holder"
wait "$holder" 2>/dev/null || true
holder=""

# The delete run removes exactly what the dry run listed, and nothing else.
"$scripts_dir/worktree-targets.sh" "$targets" --sweep --delete > "$scratch/delete.txt"
awk -F '\t' '$1 == "swept" { print $4 }' "$scratch/delete.txt" | sort > "$scratch/delete-paths.txt"
cmp -s "$scratch/delete-paths.txt" "$scratch/dry-paths.txt" ||
    fail "delete run removed other folders than the dry run listed: $(diff "$scratch/dry-paths.txt" "$scratch/delete-paths.txt")"
none_exist "$swept"
none_exist "$unused_objects"
all_exist "$kept"
all_exist "$object_outs"
# A crate folder left with no units goes too; one with units stays.
[ ! -e "$debug/build/gone" ] || fail 'left an empty crate folder'
[ -d "$debug/build/foo" ] || fail 'removed a crate folder that still has units'
[ -L "$debug/build/linked" ] || fail 'removed a symlink'
[ -f "$target/.kudelma-worktree-target" ] || fail 'removed the ownership marker'
for lock in .cargo-lock .cargo-build-lock .cargo-artifact-lock; do
    [ -f "$debug/$lock" ] || fail "removed $lock"
done

# A second sweep finds nothing left.
"$scripts_dir/worktree-targets.sh" "$targets" --sweep > "$scratch/again.txt"
if grep -q '^would sweep	' "$scratch/again.txt"; then
    fail 'a second sweep still found stale folders'
fi
grep -Fxq "total	0K	$target" "$scratch/again.txt" || fail 'a second sweep gave a total above zero'

# A longer age keeps what a shorter one would take.
put "$old_unit/fingerprint/lib"
touch -t 202001010000 "$old_unit" "$old_unit/fingerprint" "$old_unit/fingerprint/lib"
"$scripts_dir/worktree-targets.sh" "$targets" --sweep --days 100000 > "$scratch/long.txt"
if grep -q '^would sweep	' "$scratch/long.txt"; then
    fail '--days did not set the age'
fi

# An idle target: its worktree still exists, but no build wrote to it for
# longer than --idle-days. It is emptied whole, except its marker, and the
# worktree is never touched.
idle_worktree="$scratch/idle worktree"
git -C "$repo" worktree add -q -b idle-worktree "$idle_worktree"
"$scripts_dir/setup-worktree-target.sh" "$targets" "$idle_worktree" >/dev/null
idle_key=$(printf '%s' "$idle_worktree" | git hash-object --stdin | cut -c 1-16)
idle_target="$targets/$idle_key"
put "$idle_target/debug/.cargo-lock"
put "$idle_target/debug/build/foo/aaaaaaaaaaaaaaaa/out/libfoo.rlib"
put "$idle_target/CACHEDIR.TAG"
put "$idle_worktree/src/keep.rs"
find "$idle_target" -exec touch -t 202001010000 {} +
# An empty target, with only its marker, has nothing to clean.
empty_worktree="$scratch/empty worktree"
git -C "$repo" worktree add -q -b empty-worktree "$empty_worktree"
"$scripts_dir/setup-worktree-target.sh" "$targets" "$empty_worktree" >/dev/null
empty_target="$targets/$(printf '%s' "$empty_worktree" | git hash-object --stdin | cut -c 1-16)"
touch -t 202001010000 "$empty_target" "$empty_target/.kudelma-worktree-target"

# Without --idle-days nothing is cleaned; the target is only swept.
"$scripts_dir/worktree-targets.sh" "$targets" --sweep > "$scratch/no-idle.txt"
if grep -q 'clean' "$scratch/no-idle.txt"; then
    fail 'cleaned a target without --idle-days'
fi
"$scripts_dir/worktree-targets.sh" "$targets" --sweep --idle-days 30 > "$scratch/idle-dry.txt"
grep -q "^would clean	[^	]*	$idle_target\$" "$scratch/idle-dry.txt" || fail 'dry run does not list the idle target'
[ "$(grep -c '^would clean	' "$scratch/idle-dry.txt")" = 1 ] || fail 'listed a busy or empty target as idle'
[ -f "$idle_target/debug/build/foo/aaaaaaaaaaaaaaaa/out/libfoo.rlib" ] || fail 'a dry run cleaned'
# A longer idle time keeps it.
"$scripts_dir/worktree-targets.sh" "$targets" --sweep --idle-days 100000 > "$scratch/idle-long.txt"
if grep -q 'clean' "$scratch/idle-long.txt"; then
    fail '--idle-days did not set the idle time'
fi

# While a build holds its lock, the idle target is busy and kept.
perl -e '
    use Fcntl qw(:flock);
    open(my $lock, "<", $ARGV[0]) or die "open: $!";
    flock($lock, LOCK_EX) or die "flock: $!";
    open(my $ready, ">", $ARGV[1]) or die "ready: $!";
    close $ready;
    sleep 60;
' "$idle_target/debug/.cargo-lock" "$scratch/idle-held" &
holder=$!
tries=0
while [ ! -e "$scratch/idle-held" ]; do
    tries=$((tries + 1))
    [ "$tries" -le 100 ] || fail 'the lock holder never took the lock'
    sleep 0.1
done
"$scripts_dir/worktree-targets.sh" "$targets" --sweep --idle-days 30 --delete > "$scratch/idle-busy.txt"
grep -Fxq "busy	$idle_target" "$scratch/idle-busy.txt" || fail 'a held lock did not make the idle target busy'
[ -f "$idle_target/debug/build/foo/aaaaaaaaaaaaaaaa/out/libfoo.rlib" ] || fail 'cleaned a target whose lock was held'
kill "$holder"
wait "$holder" 2>/dev/null || true
holder=""

"$scripts_dir/worktree-targets.sh" "$targets" --sweep --idle-days 30 --delete > "$scratch/idle-delete.txt"
grep -q "^cleaned	[^	]*	$idle_target\$" "$scratch/idle-delete.txt" || fail 'the idle target was not cleaned'
[ "$(ls -A "$idle_target")" = .kudelma-worktree-target ] || fail "the clean left: $(ls -A "$idle_target")"
[ -f "$idle_worktree/src/keep.rs" ] || fail 'the clean touched the worktree'
[ -f "$empty_target/.kudelma-worktree-target" ] || fail 'removed the empty target marker'
all_exist "$kept"
# The cleaned target is still this repository's, and live.
"$scripts_dir/worktree-targets.sh" "$targets" > "$scratch/after-clean.txt"
grep -Fq "active	" "$scratch/after-clean.txt" || fail 'no active target after the clean'
grep -q "^active	[^	]*	$idle_target	" "$scratch/after-clean.txt" || fail 'the cleaned target is no longer active'

# The weekly job runs the prune, the sweep, and the idle clean in one go,
# and its dry run removes nothing.
for args in "" "--delete --bogus" "--idle-days" "--days 0"; do
    # shellcheck disable=SC2086
    if [ -z "$args" ]; then
        if sh "$scripts_dir/clean-targets.sh" >/dev/null 2>&1; then
            fail 'the job accepted no target root'
        fi
    elif sh "$scripts_dir/clean-targets.sh" "$targets" $args >/dev/null 2>&1; then
        fail "the job accepted: $args"
    fi
done
put "$idle_target/debug/build/foo/aaaaaaaaaaaaaaaa/out/libfoo.rlib"
find "$idle_target" -exec touch -t 202001010000 {} +
git worktree remove --force "$empty_worktree"
sh "$scripts_dir/clean-targets.sh" "$targets" > "$scratch/job-dry.txt"
grep -Fxq "would prune	$empty_target" "$scratch/job-dry.txt" || fail 'the job dry run lists no prune'
grep -q "^would clean	[^	]*	$idle_target\$" "$scratch/job-dry.txt" || fail 'the job dry run lists no idle clean'
grep -q '^total	' "$scratch/job-dry.txt" || fail 'the job dry run gives no sweep total'
[ -d "$empty_target" ] || fail 'the job dry run pruned'
[ -f "$idle_target/debug/build/foo/aaaaaaaaaaaaaaaa/out/libfoo.rlib" ] || fail 'the job dry run cleaned'
sh "$scripts_dir/clean-targets.sh" "$targets" --idle-days 30 --delete > "$scratch/job.txt"
grep -Fxq "pruned	$empty_target" "$scratch/job.txt" || fail 'the job did not prune'
grep -q "^cleaned	[^	]*	$idle_target\$" "$scratch/job.txt" || fail 'the job did not clean'
# Its prune also takes the marked target of the removed worktree made at the
# top; everything else that was kept stays.
grep -Fxq "pruned	$targets/$orphan_key" "$scratch/job.txt" || fail 'the job did not prune the orphan'
all_exist "$(printf '%s\n' "$kept" | grep -Fvx "$orphan_unit")"

printf 'sweep target tests passed\n'
