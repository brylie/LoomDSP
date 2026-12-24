#!/bin/sh
# Give each worktree a persistent Cargo target directory under a chosen root.
set -eu

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    echo "Usage: $0 target-root [worktree-path|--all]" >&2
    exit 2
fi
if [ ! -d "$1" ]; then
    echo "Target root does not exist: $1" >&2
    exit 1
fi
target_root=$(cd "$1" && pwd -P)

if [ "${2:-}" = --all ]; then
    git worktree list --porcelain | awk '
        BEGIN { RS = ""; FS = "\n" }
        {
            for (i = 1; i <= NF; i++) {
                if ($i == "bare" || $i ~ /^prunable( |$)/) next
            }
            path = $1
            sub(/^worktree /, "", path)
            print path
        }
    ' | (
        failed=0
        while IFS= read -r worktree_dir; do
            "$0" "$target_root" "$worktree_dir" || failed=$((failed + 1))
        done
        if [ "$failed" -gt 0 ]; then
            echo "$failed worktree(s) could not be configured" >&2
            exit 1
        fi
    )
    exit 0
fi

root=$(git -C "${2:-.}" rev-parse --show-toplevel)
root=$(cd "$root" && pwd -P)

config="$root/.cargo/config.toml"
if [ -e "$root/.cargo/config" ] || [ -L "$root/.cargo/config" ]; then
    echo "Legacy Cargo config at $root/.cargo/config would override $config" >&2
    exit 1
fi
if [ -e "$config" ]; then
    if ! grep -Fq 'Regenerate with scripts/setup-worktree-target.sh.' "$config" &&
        ! grep -Fq 'Regenerate with scripts/setup-external-target.sh.' "$config"; then
        echo "Existing Cargo config at $config was not created by this script" >&2
        exit 1
    fi
fi

# The common exclude also covers worktrees on branches without this script.
common=$(git -C "$root" rev-parse --path-format=absolute --git-common-dir)
common=$(cd "$common" && pwd -P)
mkdir -p "$common/info"
if ! grep -Fxq '/.cargo/config.toml' "$common/info/exclude" 2>/dev/null; then
    printf '%s\n' '/.cargo/config.toml' >> "$common/info/exclude"
fi

# When mr-boxington (mbx) runs the builds, it keeps each checkout's target
# itself, beside its shared compile store, within one disk budget
# (docs/dev/build-performance.md). It manages a target only when no Cargo
# config sets target-dir, so this config then sets none. KUDELMA_MBX names the
# mbx program, or is 0 for a target of the worktree's own under target-root;
# by default it is the mbx that mise installed for this checkout. Not on
# Windows, where this script writes no wrapper either.
case ${KUDELMA_UNAME:-$(uname -s)} in
    MINGW* | MSYS* | CYGWIN*) on_windows=1 ;;
    *) on_windows=0 ;;
esac
mbx=""
if [ "${KUDELMA_MBX:-}" = 0 ] || [ "$on_windows" = 1 ]; then
    :
elif [ -n "${KUDELMA_MBX:-}" ]; then
    mbx=$KUDELMA_MBX
else
    mbx=$(cd "$root" && mise which mbx 2>/dev/null || true)
fi
# Cargo also reads the config of every folder above the checkout, and the
# one in Cargo's home. A worktree inside another checkout inherits that
# checkout's target-dir. Then mbx would not manage the target, and every
# worktree there would share one, so the worktree keeps a target of its own
# until that config no longer sets target-dir.
# In each folder Cargo reads `config` when it exists and `config.toml`
# otherwise.
cargo_config() {
    if [ -f "$1/config" ]; then
        printf '%s\n' "$1/config"
    else
        printf '%s\n' "$1/config.toml"
    fi
}
sets_target_dir() {
    [ -f "$1" ] && grep -Eq '^[[:space:]]*(build\.)?target-dir[[:space:]]*=' "$1"
}
inherited=""
dir=$(dirname "$root")
while :; do
    candidate=$(cargo_config "$dir/.cargo")
    if sets_target_dir "$candidate"; then
        inherited=$candidate
        break
    fi
    [ "$dir" = / ] && break
    dir=$(dirname "$dir")
done
candidate=$(cargo_config "${CARGO_HOME:-$HOME/.cargo}")
if [ -z "$inherited" ] && sets_target_dir "$candidate"; then
    inherited=$candidate
fi
if [ -n "$mbx" ] && [ -n "$inherited" ]; then
    echo "warning: $inherited sets a target-dir that $root inherits, so mbx cannot manage its target." >&2
    owner=$(dirname "$(dirname "$inherited")")
    if [ -f "$owner/scripts/setup-worktree-target.sh" ]; then
        echo "  Run scripts/setup-worktree-target.sh \"$target_root\" in $owner. Until then this worktree keeps a target of its own." >&2
    else
        echo "  Remove the target-dir line there. Until then this worktree keeps a target of its own." >&2
    fi
    mbx=""
fi

if [ -n "$mbx" ]; then
    # One place for the store and every managed target: a folder named mbx
    # beside target-root. One budget for all of it, and a target no build
    # used for a day is emptied, whether its worktree is still there or not.
    # mbx keeps these settings in its own configuration file, for the whole
    # machine; this sets each only when it differs.
    mbx_dir="$(dirname "$target_root")/mbx"
    mbx_setting() {
        if [ "$("$mbx" settings get "$1" 2>/dev/null)" != "$2" ]; then
            "$mbx" settings set "$1" "$2" >/dev/null
        fi
    }
    mbx_setting cache_dir "$mbx_dir"
    mbx_setting gc.max_total_size "${KUDELMA_BUILD_BUDGET:-300GiB}"
    mbx_setting target.max_age "${KUDELMA_TARGET_MAX_AGE:-1d}"
else
key=$(printf '%s' "$root" | git hash-object --stdin | cut -c 1-16)
target="$target_root/$key"
escaped_target=$(printf '%s' "$target" | sed 's/\\/\\\\/g; s/"/\\"/g')
marker="$target/.kudelma-worktree-target"
expected_marker=$(printf 'Kudelma worktree target v1\n%s\n%s' "$root" "$common")

if [ -L "$target" ] || { [ -e "$target" ] && [ ! -d "$target" ]; }; then
    echo "Target is not a plain directory: $target" >&2
    exit 1
fi
if [ -d "$target" ]; then
    if [ -L "$marker" ]; then
        echo "Target marker is a symlink: $marker" >&2
        exit 1
    fi
    if [ -e "$marker" ]; then
        if [ ! -f "$marker" ] || [ "$(cat "$marker")" != "$expected_marker" ]; then
            echo "Target belongs to another worktree or repository: $target" >&2
            exit 1
        fi
    else
        # An old target is adoptable only when its generated config already
        # points to this exact directory. A hash-shaped name is not proof.
        # The config may hold more settings than the target, from a newer
        # version of this script (jobs, the wrapper).
        if [ ! -f "$config" ] || {
            [ "$(head -n 1 "$config")" != '# Local to this worktree. Regenerate with scripts/setup-worktree-target.sh.' ] &&
                [ "$(head -n 1 "$config")" != '# Local to this worktree. Regenerate with scripts/setup-external-target.sh.' ];
        } || [ "$(sed -n 2p "$config")" != '[build]' ] ||
            ! grep -Fxq "target-dir = \"$escaped_target\"" "$config"; then
            echo "Unmarked target cannot be adopted: $target" >&2
            exit 1
        fi
    fi
fi

mkdir -p "$target" "$root/.cargo"
if [ ! -e "$marker" ]; then
    printf '%s\n' "$expected_marker" > "$marker"
fi
fi
# Half the cores, rounded up, so several agents building on one machine
# leave each other room. `mise run check` runs the tests on as many
# threads. KUDELMA_BUILD_JOBS overrides it.
cores=$(getconf _NPROCESSORS_ONLN 2>/dev/null || echo 2)
jobs=${KUDELMA_BUILD_JOBS:-$(((cores + 1) / 2))}

# Every worktree compiles through sccache, one cache for the machine
# (scripts/rustc-wrapper.sh). Only when this checkout has the wrapper, so a
# worktree on an older branch never points Cargo at a missing file, and not
# on Windows, where Cargo cannot run a shell script as its wrapper. This
# script runs there under Git Bash, MSYS2, or Cygwin, whose `uname -s`
# starts with MINGW, MSYS, or CYGWIN. Under WSL, Cargo is a Linux program,
# so the wrapper works. KUDELMA_UNAME stands in for `uname -s` in the tests.
wrapper=""
sccache=""
macos=0
case ${KUDELMA_UNAME:-$(uname -s)} in
    MINGW* | MSYS* | CYGWIN*) windows=1 ;;
    Darwin) windows=0 macos=1 ;;
    *) windows=0 ;;
esac
if [ "$windows" = 0 ] && [ -f "$root/scripts/rustc-wrapper.sh" ]; then
    wrapper=$(printf '%s' "$root/scripts/rustc-wrapper.sh" | sed 's/\\/\\\\/g; s/"/\\"/g')
    sccache=$(cd "$root" && mise which sccache 2>/dev/null || true)
fi

mkdir -p "$root/.cargo"
{
    echo '# Local to this worktree. Regenerate with scripts/setup-worktree-target.sh.'
    echo '[build]'
    if [ -n "$mbx" ]; then
        # A comment, so the external-drive hook that looks for this line
        # finds the worktree set up. Cargo reads no target-dir from it.
        printf '# mbx manages the target, so there is no target-dir = "%s/" here.\n' "$(printf '%s' "$target_root" | sed 's/\\/\\\\/g; s/"/\\"/g')"
    else
        printf 'target-dir = "%s"\n' "$escaped_target"
    fi
    printf 'jobs = %s\n' "$jobs"
    if [ -n "$wrapper" ]; then
        printf 'rustc-wrapper = "%s"\n' "$wrapper"
    fi
    if [ -n "$sccache" ]; then
        echo
        echo '[env]'
        echo '# The sccache mise installed. If mise upgrades it, run this script again.'
        printf 'KUDELMA_SCCACHE = "%s"\n' "$(printf '%s' "$sccache" | sed 's/\\/\\\\/g; s/"/\\"/g')"
    fi
    if [ "$macos" = 1 ]; then
        # On macOS, debug info is "unpacked" by default: it stays in object
        # files beside each binary, and every incremental rebuild leaves a
        # new set without removing the old one, about 110 MB per rebuild of
        # kudelma-app's tests. "packed" gathers it into a .dSYM at each link,
        # and no object files are left. The .dSYM costs about 3 s more per
        # link of a large test binary with line tables, and far more with
        # full debug info, so both lines go together, also on branches older
        # than Cargo.toml's line tables. CARGO_PROFILE_DEV_DEBUG=true still
        # gives full debug info. Not in Cargo.toml, where it would also
        # change Linux builds.
        echo
        echo '[profile.dev]'
        echo 'debug = "line-tables-only"'
        echo 'split-debuginfo = "packed"'
    fi
} > "$config"

if [ -n "$mbx" ]; then
    echo "mbx manages the Cargo target for $root (store: $mbx_dir)"
else
    echo "Cargo target for $root: $target"
fi
