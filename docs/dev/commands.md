# Commands

Every command for working on LoomDSP, in one place. [AGENTS.md](../../AGENTS.md#commands) keeps the ones used every day. The tools come from `mise.toml`; in a new worktree, run `mise trust` and `mise install` first ([CONTRIBUTING.md](../../CONTRIBUTING.md#build-and-test)).

## Checks and tests

`mise run check` is the check to run before you ask for a review ([test runs](test-runs.md), [check reuse](check-reuse.md)).

```sh
mise run check                         # the local check: the quick checks through prek (the hooks then reuse their passes), the tests the change can reach (no coverage)
mise run check -- --all                # the same with every test (or LOOM_TEST_ALL=1); `python3 scripts/test_run.py --explain` says what would run
mise run check-full                    # everything CI runs, coverage included (tasks in mise.toml; `mise tasks` lists them)
mise run coverage                      # tests with line coverage; fails under 80%, as CI does on every pull request
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all
cargo deny check                       # licences and advisories
typos                                  # spelling
cargo bench -p loom-modules
```

## Reference files

Each writes files that a test compares with. Look at what changed before you commit it.

```sh
LOOM_UPDATE_REFERENCES=1 cargo test -p loom-modules --test integration reference::   # write module reference renders
LOOM_UPDATE_REFERENCES=1 cargo test -p loom-modules --test integration patches::     # write example patch reference renders
mise run reference-report              # list reference renders that are not bit-identical to this machine's render (rewrites nothing)
mise run help-pages                    # regenerate the module help pages in docs/modules (loom modules --markdown)
mise run all-modules-patch             # write examples/dev/all-modules.ron (not committed) from the registry, one row per set
sh scripts/adr-index.sh fix             # write the ADR index table in docs/adr/README.md from the ADR files
sh scripts/catalogue-summary.sh fix     # write the module catalogue's summary from its category files
LOOM_UPDATE_TOKENS=1 cargo test -p loom-style the_export_is_current   # write docs/design/style-tokens.json, the token export
LOOM_UPDATE_MATCH=1 cargo test -p loom-dsp match_table   # write the shapers' match rows in crates/loom-dsp/src/shaper/match_table/rows.rs
LOOM_UPDATE_GALLERY=1 cargo test -p loom-app gallery_tests   # write the gallery's references in crates/loom-app/gallery
LOOM_GALLERY_CAPTURE=1 cargo test -p loom-app gallery_tests::capture   # the gallery's views as PNG files in four visions, in target/gallery
```

## Reports

What the tools measured: [development telemetry](devtel.md), and the test suite's health.

```sh
mise run devtel-report                 # development telemetry: where agent and check time goes, re-runs, loops (docs/dev/devtel.md)
mise run devtel-ci-import              # read new CI runs from GitHub into it (needs gh)
mise run devtel-ci-report              # how long CI takes: runs, jobs, steps, weekly trend, slowest tests (--days, --branch)
mise run test-health -- --probe        # test suite health: CI per-test times, coverage from CI, cost per test process, load; the review-tests skill reads it
```

## The command-line tool

`loom` checks, renders, and measures patches, plays a virtual MIDI controller, and builds the patch library's data.

```sh
cargo run --release -p loom-cli -- check patch-library/patches/fm-feedback.ron
cargo run --release -p loom-cli -- render patch-library/patches/subtractive.ron -o /tmp/out.wav --note 60
cargo run --release -p loom-cli -- analyze /tmp/app.wav --from 2 --max-peak 0.8913 --max-dc 0.001   # peak, clipping, largest step, DC; exit 1 if a check fails, 2 if it cannot measure (--json for scripts). DC is read from 1 s after --from, so start the note before --from
cargo run --release -p loom-cli -- analyze /tmp/hour.wav --max-silence 10 --silence-below -60   # fail if every channel stays below -60 dBFS for more than 10 s
cargo run --release -p loom-cli -- midi-port "Loom Pad"   # virtual MIDI controller (macOS, Linux); type `on 60`, `off 60`, `wait 500`; start it before the app
cargo run --release -p loom-cli -- library build patch-library/patches -o /tmp/library --built 2026-12-14T10:00:00Z   # check the library patches and write the patch library's index, detail files, patch copies, and pictures (patch-library.md)
cargo run --release -p loom-cli -- picture patch-library/patches/fm-feedback.ron -o /tmp/picture.svg   # draw a patch's modules and cables as an SVG, and print its description in words
```

The website, with the patch library's pages, is an Astro project in `site/`. [site/README.md](../../site/README.md) gives the commands to preview and build it.

## Acoustic listening tests

Use the [offline review guide](acoustic-review.md) for a tour of the instruments, local WAV comparisons, the study of one setting across pitches, and the E5 body probe. Each run writes a private page with audio into a new folder outside Git.

```sh
cargo run --release -p loom-cli -- review demo -o "$(mktemp -d)/demo"     # made-up tones to listen to and compare
cargo run --release -p loom-cli -- review compare a.wav b.wav -o DIR      # two to six WAV files
cargo run --release -p loom-cli -- review tour -o DIR                     # every acoustic instrument and library patch, each control, and each recording in LOOM_REFERENCES against its voice
cargo run --release -p loom-lab -- drive -o DIR                           # one violin E5 through three body settings
cargo run --release -p loom-lab -- fit --gesture -o DIR                   # the fixed study of the violin and the marimba against the listed recordings
cargo run --release -p loom-lab -- map STUDY -o DIR                       # the sound map of a finished fit, read again
cargo run --release -p loom-lab -- references                             # which listed recordings the folder in LOOM_REFERENCES holds; fetches nothing ([the shared folder](acoustic-review.md#the-shared-folder-of-recordings))
```

## The instrument lab

Plays, shows, and measures one sound algorithm without the app ([instrument lab](../design/instrument-lab.md)).

```sh
mise run lab                                                  # the live page at http://localhost:8799: play it with the mouse, the letter keys, or a MIDI keyboard
cargo run --release -p loom-lab -- list                       # each instrument, its source, and its controls
cargo run --release -p loom-lab -- render crates/loom-lab/scenes/*.scene -o /tmp/lab   # each scene as .wav, .png, .csv, and .json
cargo run --release -p loom-lab -- measure /tmp/lab/string-quartet.wav --from 0 --to 0.5 --step 0.01 -o /tmp/attack   # a closer look at one part; also measures a recording
cargo run --release -p loom-lab -- render crates/loom-lab/scenes/string-quartet.scene -o /tmp/lab96 --rate 96000   # the same at another sample rate
cargo run --release -p loom-lab -- sweep reed breath --hz 220 # pitch, level, brightness, and onset at each value of one control
cargo run --release -p loom-lab -- report --save /tmp/before.json   # tuning, loudness, other sample rates, random controls, and cost of every instrument; after a change, --against /tmp/before.json says what changed
```

An agent reads the printed summary first, then the `.png` for the whole shape, then the `.csv` for values over time. The `.json` is for scripts.

## Measuring the app

Frame rate, rebuilds, and CPU load ([M1 canvas benchmarks](../benchmarks/p1-canvas.md), [frame meter](../design/frame-meter.md)).

```sh
cargo run --release -p loom-app -- --generate 300 --bench            # canvas frame-rate test
cargo run --release -p loom-app -- patch-library/patches/fm-feedback.ron --measure --bench-seconds 10   # frame rate as text, camera still, then exit
cargo run --release -p loom-app -- patch-library/patches/subtractive.ron --measure-idle --bench-seconds 10   # frames, rebuild counts, causes, and process CPU percent
cargo run --release -p loom-app -- --generate 300 --measure-idle --measure-tree --bench-seconds 10   # the same with the accessibility tree forced on: its build count
cargo run --release -p loom-app -- --generate 300 --moving --measure --bench-seconds 10   # moving faces: an LFO on every SVF's cutoff and a Spectrum on every third voice's filter, opened at the default zoom; the line counts face_draws, face_skips, face_unit_ns, and faces_simplified (the frame budget)
```

## Driving the app

Run the app with no audio device, record what it plays, and drive it from a script or a socket ([control channel](../design/control-channel.md), [audio QA](../design/audio-qa.md)).

```sh
cargo run --release -p loom-app -- patch-library/patches/fm-feedback.ron   # desktop app
cargo run --release -p loom-app -- patch-library/patches/subtractive.ron --fake-audio --record /tmp/app.wav   # engine runs with no device; output saved until quit, across Open and New
cargo run --release -p loom-app -- patch-library/patches/subtractive.ron --fake-audio --record /tmp/app.wav --control-script examples/dev/check-held-note.jsonl   # middle C held 4 s, then quit
cargo run --release -p loom-app -- patch-library/patches/subtractive.ron --preferences /tmp/stage.ron --device "MOTU" --buffer 128   # preferences file, devices for this run
cargo run --release -p loom-app -- patch-library/patches/subtractive.ron --fake-audio --control loom.sock   # drive the running app; then:
echo '{"cmd":"set","module":4,"param":"cutoff","value":800}' | nc -U loom.sock   # also snapshot, locate, screenshot, sample, note, key, type, press, hover, drag, undo, new, quit
echo '{"cmd":"audio","device":"BlackHole"}' | nc -U loom.sock   # real devices only, not --fake-audio; also output_safety, midi; snapshot's "audio" says if the device calls back
scripts/bundle-macos.sh                                              # LoomDSP.app, so macOS automation tools can drive the window
scripts/package-release.sh macos arm64                               # the release zip in dist/; signs and notarises when LOOM_SIGN_IDENTITY and LOOM_NOTARY_PROFILE are set
scripts/sign-macos.sh path/to/LoomDSP.app                            # Developer ID, hardened runtime, notarise, staple; steps in docs/dev/macos-signing.md
cargo run --release -p loom-app -- --module loom.filter.multimode --fake-audio   # the app on one module, module 1; --drive runs test signals into it
```

## Looking at the app

Pictures and JSON of what the app shows, with no window ([looking at one module](module-view.md)).

```sh
cargo run --release -p loom-app -- patch-library/patches/subtractive.ron --screenshot /tmp/canvas.png   # canvas to PNG, no window
cargo run --release -p loom-app -- patch-library/patches/subtractive.ron --screenshot /tmp/knob.png --zoom 2 --scale 2 --focus 4:cutoff
cargo run --release -p loom-app -- patch-library/patches/subtractive.ron --screenshot-window /tmp/window.png --select 4   # whole window to PNG, inspector showing module 4; no window, audio, or MIDI
cargo run --release -p loom-app -- patch-library/patches/subtractive.ron --dump-ui --select 4   # what the UI shows, as JSON
cargo run --release -p loom-app -- patch-library/patches/subtractive.ron --dump-ui --frames 4800   # run the engine first, so live values, lights, and meters show; also with --screenshot-window
cargo run --release -p loom-app -- examples/dev/test-widgets.ron --test-modules   # the `test.` modules: every panel widget, with assignments on each
cargo run --release -p loom-app -- --module loom.filter.multimode --module-sheet /tmp/svf.png   # one picture of its states (needs a GPU); --module all writes a folder
cargo run --release -p loom-app -- patch-library/patches/subtractive.ron --screenshot /tmp/wire.png --zoom 2 --pointer 4:resonance --wire 3:out   # also --hover-text, --pin, --depth
```
