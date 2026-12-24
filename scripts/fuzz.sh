#!/bin/sh
# Runs one fuzz target for a while, gently (docs/dev/fuzzing.md).
#
#   scripts/fuzz.sh <target> [minutes] [jobs]
#
# The first run of a target seeds its corpus from the repository: the example
# patches, the FLAC test files, and three small WAV files. The corpus is in
# fuzz/corpus/<target>, and each input that breaks a rule is saved in
# fuzz/artifacts/<target>. Both folders are ignored by Git.
#
# It builds with debug assertions (`-a`), which also checks integer overflow and
# turns on `assert_no_alloc`: without them, an allocation inside
# `Engine::process` goes unseen.
#
# It runs at low priority, with `jobs` processes (2 by default), so other
# builds and tests on the machine keep their cores. It goes on after a crash,
# so one bug does not stop the search for the next.
set -eu

if [ "$#" -lt 1 ] || [ "$#" -gt 3 ]; then
    echo "Usage: $0 target [minutes] [jobs]" >&2
    exit 2
fi
target=$1
minutes=${2:-10}
jobs=${3:-2}
root=$(cd "$(dirname "$0")/.." && pwd -P)
corpus="$root/fuzz/corpus/$target"

# Seeds a new corpus, so the fuzzer starts from real files. The seeds are
# made in a folder beside it and moved in place only when all of them are
# there, so a seeding that fails is done again on the next run.
if [ ! -d "$corpus" ]; then
    seeds="$corpus.seeding"
    rm -rf "$seeds"
    mkdir -p "$seeds"
    case $target in
        patch_loader)
            cp "$root"/patch-library/patches/*.ron "$seeds"/
            cp "$root"/crates/kudelma-patch/tests/malformed/* "$seeds"/
            # No example links a library item, so make linked copies of those
            # with sub-patches: the library of the target serves any path.
            for patch in "$root"/patch-library/patches/*.ron; do
                if grep -q 'SubPatch(' "$patch"; then
                    sed 's/SubPatch(/SubPatch(library: Some("linked.ron"), /' "$patch" \
                        >"$seeds/linked-$(basename "$patch")"
                fi
            done
            ;;
        flac_read)
            cp "$root"/crates/kudelma-codecs/tests/files/*.flac "$seeds"/
            ;;
        wav_read)
            python3 "$root/scripts/fuzz_wav_seeds.py" "$seeds"
            ;;
    esac
    mv "$seeds" "$corpus"
fi

# Target-specific options. A patch fuzzer learns the format faster from its
# words. Readers of audio must stay small whatever a file claims.
case $target in
    patch_loader) extra="-dict=$root/fuzz/patch.dict -max_len=16384" ;;
    flac_read | wav_read) extra="-max_len=65536 -malloc_limit_mb=256" ;;
    # Room for a whole input from the start. libFuzzer otherwise grows its
    # inputs from a few bytes, slowly, and a target with no seed files stays
    # small: an engine session too short to make a sound, a stream of a few
    # samples, a file of a few notes.
    engine_graph | engine_rules | flac_round_trip | scala_parse) extra="-max_len=1024 -len_control=0" ;;
    *) extra="" ;;
esac

# Through fuzz-env.sh, which builds with the nightly compiler, in fuzz/.
# shellcheck disable=SC2086 # $extra holds several options.
exec nice -n 15 "$root/scripts/fuzz-env.sh" cargo fuzz run -a "$target" "$corpus" -- \
    -fork="$jobs" -ignore_crashes=1 -ignore_timeouts=1 -ignore_ooms=1 \
    -timeout=10 -rss_limit_mb=2048 -max_total_time=$((minutes * 60)) $extra
