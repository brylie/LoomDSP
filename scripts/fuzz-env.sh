#!/bin/sh
# Runs a command with the nightly compiler that cargo-fuzz needs
# (docs/dev/fuzzing.md), for example:
#
#   mise exec cargo:cargo-fuzz@0.13.2 -- \
#       scripts/fuzz-env.sh cargo fuzz tmin -a engine_graph artifacts/engine_graph/crash-...
#
# mise pins the stable compiler in RUSTUP_TOOLCHAIN and its shims, and mbx's
# compiler shim runs it too, so `cargo +nightly` alone still builds with
# stable. This puts the nightly toolchain's own folder first and turns mbx
# off. KUDELMA_FUZZ_TARGET puts the builds in another folder, for example on a
# larger disk; by default they go in fuzz/target. The command runs in fuzz/,
# so its paths are from there.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd -P)
nightly_bin=$(dirname "$(rustup which --toolchain nightly cargo)")
export PATH="$nightly_bin:$PATH" RUSTUP_TOOLCHAIN=nightly MBX_DISABLE=1
if [ -n "${KUDELMA_FUZZ_TARGET:-}" ]; then
    export CARGO_TARGET_DIR="$KUDELMA_FUZZ_TARGET"
fi
cd "$root/fuzz"
exec "$@"
