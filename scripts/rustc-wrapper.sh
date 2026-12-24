#!/bin/sh
# Runs rustc through sccache, the compile cache that every worktree on this
# machine shares, so a new worktree reuses the dependency builds of the
# others. Cargo calls it as `rustc-wrapper` with rustc's path and arguments
# (scripts/setup-worktree-target.sh writes it into the worktree's Cargo
# config, with KUDELMA_SCCACHE set to the sccache that mise installed).
#
# A missing sccache never breaks a build: the wrapper runs rustc itself.
# That happens when mise has upgraded sccache since the setup ran; run the
# setup script again to use the new one.
#
# sccache does not cache incremental builds, so it caches the dependencies
# and release builds, not the workspace's own crates in a debug build.
#
# It also refuses a build that borrowed this checkout's Cargo config. Cargo
# reads config from the parent folders too, so a worktree under
# .claude/worktrees/ that never ran the setup script uses the main
# checkout's config: its target folder and this wrapper. Two trees in one
# target folder build the same units under the same names, with source paths
# relative to the workspace, so Cargo judges one tree's build fresh for the
# other by file times alone. A test binary then runs without the tree's new
# modules, and an error in them never fails the build. Cargo sets
# CARGO_MANIFEST_DIR for every crate it compiles; a crate under this
# checkout's .claude/worktrees/ means the build came through the wrong
# config. A worktree with its own config runs its own copy of this script,
# whose checkout is that worktree, so it is never refused.

root=$(cd "$(dirname "$0")/.." && pwd -P)
case "${CARGO_MANIFEST_DIR:-}" in
"$root/.claude/worktrees/"*)
    rest=${CARGO_MANIFEST_DIR#"$root/.claude/worktrees/"}
    worktree="$root/.claude/worktrees/${rest%%/*}"
    target_root=$(sed -n 's/^target-dir = "\(.*\)\/[^/]*"$/\1/p' "$root/.cargo/config.toml" 2>/dev/null | head -n 1)
    [ -n "$target_root" ] || target_root=/path/to/target-root
    cat >&2 <<MSG
error: this worktree has no Cargo config of its own:
    $worktree
So it builds with the main checkout's config, in the main checkout's target
folder. There another tree's build can pass as fresh, and new modules and
tests are silently left out.

Set this worktree up, then build again:

    cd "$worktree"
    mise trust && mise install
    scripts/setup-worktree-target.sh "$target_root"

MSG
    exit 1
    ;;
esac

# When mr-boxington (mbx) runs the build, Cargo hands this script mbx's own
# compiler shim (MBX_WRAP_EXISTING_WRAPPER in mise.toml), which caches and
# schedules the compile itself, so sccache stays out of the way
# (docs/dev/build-performance.md).
case "${1:-}" in
*/mbx-rustc) exec "$@" ;;
esac

if [ -n "${KUDELMA_SCCACHE:-}" ] && [ -x "$KUDELMA_SCCACHE" ]; then
    exec "$KUDELMA_SCCACHE" "$@"
fi
if command -v sccache > /dev/null 2>&1; then
    exec sccache "$@"
fi
exec "$@"
