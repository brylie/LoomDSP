# Fuzzing

A fuzzer feeds a program many random inputs and keeps those that reach new code. It finds the inputs nobody thought to write a test for. Kudelma fuzzes what it reads from other people (patches, audio files, tunings, MIDI) and the engine itself (NFR-REL-04, NFR-SEC-01).

## The targets

The targets are in `fuzz/fuzz_targets/`. Each one says what it checks at the top of its file.

| Target | What it reads | What must hold |
|---|---|---|
| `patch_loader` | Any text, as a patch file | An error or a working engine, along the path the app opens a file by: parse, settle panels, refresh linked sub-patches, install, play, save, and read the save again. Every path of its library holds the input itself, so a patch can link to itself. |
| `scala_parse` | Any bytes, as a Scala `.scl` file | An error or a tuning of 1 to 64 notes that reads the same again. |
| `flac_read` | Any bytes, as a FLAC file | An error or blocks as the header states them. No panic, hang, or large allocation. |
| `wav_read` | Any bytes, as a WAV file | The same as `flac_read`. |
| `flac_round_trip` | Any samples, written in any pieces | The FLAC writer's stream reads back the same samples, bit for bit. |
| `engine_graph` | A list of live edits: add and remove modules, plug and pull cables, plug any output into the Audio Out each session starts with, set any parameter value, send raw MIDI, commit, and play blocks of any size | No panic. No allocation or free inside `Engine::process` (it runs under `assert_no_alloc`). Every output sample is finite and within -1 to 1, as [output safety](../design/output-safety.md) promises in every mode. |
| `engine_rules` | The same edits | What `engine_graph` checks, and also: no module makes NaN or infinity from finite inputs ([ADR-0037](../adr/0037-finite-inputs-hold-at-the-largest-finite-value.md)), and the same edits played with each block cut into small pieces give the same output, bit for bit (hard rules 2 and 3). |

Not fuzzed, and why:

- **The host's audio loading** (`kudelma-host-desktop`, `audio_file`). It reads from a file path, and its decoding is private to the crate. The bytes go through the `kudelma-codecs` readers, which are fuzzed. Its own tests cover the limits it adds.
- **`kudelma-analysis`.** It reads our own renders and the reference recordings, for the review tools. A patch or the app never reaches it.
- **Preferences, recent files, recovery notes, and the style.** The app writes the first three for the player alone, and the style is built into the program. None comes from someone else.
- **A pasted group** (`kudelma-app`, `clipboard.rs`). Its text goes through `Patch::from_ron`, which `patch_loader` fuzzes. How the app then fits the group into the open patch is app code, which these targets do not build.
- **The host's MIDI input** (`kudelma-host-desktop`, `MidiInputState::receive`). It drops SysEx and messages longer than 3 bytes, keeps the held notes with masked indexes, and hands the rest to `MidiEvent::from_bytes`, which `engine_graph` fuzzes with any 0 to 3 bytes.

## Run a target

```sh
mise run fuzz patch_loader                   # 10 minutes, 2 processes
mise run fuzz engine_rules --minutes 30
mise run fuzz-deny                           # the licences of the fuzz targets' dependencies
```

`mise run fuzz` installs cargo-fuzz and a nightly compiler the first time. The nightly compiler sits beside the default one and never replaces it. The task runs `scripts/fuzz.sh`, which:

- builds with debug assertions (`cargo fuzz run -a`), so integer overflow panics and `assert_no_alloc` checks. Without `-a`, an allocation inside `Engine::process` goes unseen;
- runs at low priority, with 2 processes, so other work on the machine keeps its cores;
- lets the targets with no seed files (the engine, the FLAC round trip, Scala) use whole inputs from the start. libFuzzer otherwise grows its inputs slowly from a few bytes, and an engine session that short never makes a sound;
- seeds a new corpus from the repository: the example patches, the FLAC test files, and three small WAV files;
- keeps going after a crash, so one bug does not stop the search for the next;
- gives the audio readers little memory, so a file that makes them allocate a lot fails.

Fuzz builds need the nightly compiler for every step, but mise and mbx run the stable one ([build performance](build-performance.md)), even under `cargo +nightly`. So run every other cargo-fuzz command through `scripts/fuzz-env.sh`, which puts the nightly toolchain first, turns mbx off, and runs the command in `fuzz/`. Start it with `mise exec cargo:cargo-fuzz@0.13.2 --`, which gives it the same cargo-fuzz as `mise run fuzz`. Builds go in `fuzz/target`, or in `KUDELMA_FUZZ_TARGET` when it is set.

`fuzz/` is a workspace of its own. The main workspace never builds it, so the engine crates still build on stable and for WebAssembly, and `mise run check` stays fast.

## Where things are

- **The corpus**, the inputs that reach new code: `fuzz/corpus/<target>/`. It grows with each run, and a run starts where the last one stopped. Git ignores it.
- **What broke a rule:** `fuzz/artifacts/<target>/`, one file per input, named `crash-…`, `timeout-…`, or `oom-…`. Git ignores it too.

## Turn a crash into a test

1. Shrink the input: `mise exec cargo:cargo-fuzz@0.13.2 -- scripts/fuzz-env.sh cargo fuzz tmin -a <target> artifacts/<target>/crash-…`. The path is from `fuzz/`.
2. See it fail: `mise exec cargo:cargo-fuzz@0.13.2 -- scripts/fuzz-env.sh cargo fuzz run -a <target> artifacts/<target>/minimized-…`.
3. Fix the cause. Keep the [rules for audio code](../../CONTRIBUTING.md#rules-for-audio-code): a fix inside `process` must not allocate, lock, or print.
4. Add the input as a test that runs on stable, in `mise run check`:
   - **A patch:** copy the file into `crates/kudelma-patch/tests/malformed/`, with a `//` comment on its first line that says what it found. `tests/malformed.rs` loads every file there.
   - **A FLAC or WAV file:** a test in `crates/kudelma-codecs/tests/`, with the bytes in the test or in `tests/files/`.
   - **An engine edit list:** `mise exec cargo:cargo-fuzz@0.13.2 -- scripts/fuzz-env.sh cargo fuzz fmt -a <target> <file>` prints the steps. Write them again as code in a test of the crate that had the bug, not as the raw bytes: the bytes mean other steps once the step list changes.
5. Run the target again from its corpus, to check that nothing else breaks first.

## In CI

The [Fuzz workflow](../../.github/workflows/fuzz.yml) runs every target for 5 minutes, once a week and by hand, on Linux. It fails when a target finds an input, and keeps the input as a download. It is not part of the CI of a pull request: a nightly build of the fuzz targets would add many minutes to each one. The regression tests guard pull requests instead.
