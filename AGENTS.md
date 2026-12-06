# Agent Guide for LoomDSP

Context for AI coding agents (and new human contributors). Read this before changing code.

## What this project is

LoomDSP is an open-source modular audio environment in Rust, built for live performance. Users connect DSP modules in a graph, play it with MIDI controllers, and later export it as a plugin. Read [docs/product/vision.md](docs/product/vision.md) for goals and [docs/product/roadmap.md](docs/product/roadmap.md) for the current phase.

## Project stage: early alpha

Nothing is released yet. Until the architecture settles, expect breaking changes: module IDs, port and parameter names, the Rust API, and the patch format can all change. Prefer the clean design over a compatibility shim, a deprecated alias, or a migration.

- The patch format stays at version 1. A change may stop old patches from loading. Migrations (FR-FILE-02, ADR-0008) start with the first release.
- When a change breaks something, update every example patch, test, and reference render in the same pull request, and list the break in its description.
- The other hard rules still apply in full: real-time safety, block-size invariance, determinism, licences, portability, and clean room.

Why: the design is still being found. Keeping early mistakes compatible would freeze them before anyone depends on them.

## Commands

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
LOOM_UPDATE_REFERENCES=1 cargo test -p loom-modules --test integration reference::   # write module reference renders
LOOM_UPDATE_REFERENCES=1 cargo test -p loom-modules --test integration patches::     # write example patch reference renders
mise run reference-report              # list reference renders that are not bit-identical to this machine's render (rewrites nothing)
mise run help-pages                    # regenerate the module help pages in docs/modules (loom modules --markdown)
LOOM_UPDATE_TOKENS=1 cargo test -p loom-style the_export_is_current   # write docs/design/style-tokens.json, the token export
LOOM_UPDATE_MATCH=1 cargo test -p loom-dsp match_table   # write the shapers' match rows in crates/loom-dsp/src/shaper/match_table/rows.rs
LOOM_UPDATE_GALLERY=1 cargo test -p loom-app gallery_tests   # write the gallery's references in crates/loom-app/gallery
LOOM_GALLERY_CAPTURE=1 cargo test -p loom-app gallery_tests::capture   # the gallery's views as PNG files in four visions, in target/gallery
mise run devtel-report                 # development telemetry: where agent and check time goes, re-runs, loops (docs/dev/devtel.md)
mise run test-health -- --probe        # test suite health: CI per-test times, coverage from CI, cost per test process, load; the review-tests skill reads it
cargo run --release -p loom-cli -- check examples/patches/fm-feedback.ron
cargo run --release -p loom-cli -- render examples/patches/subtractive.ron -o /tmp/out.wav --note 60
cargo run --release -p loom-app -- examples/patches/fm-feedback.ron   # desktop app
cargo run --release -p loom-app -- --generate 300 --bench            # canvas frame-rate test
cargo run --release -p loom-app -- examples/patches/fm-feedback.ron --measure --bench-seconds 10   # frame rate as text, camera still, then exit
cargo run --release -p loom-app -- examples/patches/subtractive.ron --measure-idle --bench-seconds 10   # frames, rebuild counts, causes, and process CPU percent
cargo run --release -p loom-app -- --generate 300 --measure-idle --measure-tree --bench-seconds 10   # the same with the accessibility tree forced on: its build count
cargo run --release -p loom-app -- --generate 300 --moving --measure --bench-seconds 10   # moving faces: an LFO on every SVF's cutoff and a Spectrum on every third voice's filter, opened at the default zoom; the line counts face_draws, face_skips, face_unit_ns, and faces_simplified (the frame budget)
cargo run --release -p loom-app -- examples/patches/subtractive.ron --fake-audio --record /tmp/app.wav   # engine runs with no device; output saved until quit, across Open and New
cargo run --release -p loom-app -- examples/patches/subtractive.ron --fake-audio --record /tmp/app.wav --control-script examples/dev/check-held-note.jsonl   # middle C held 4 s, then quit
cargo run --release -p loom-cli -- analyze /tmp/app.wav --from 2 --max-peak 0.8913 --max-dc 0.001   # peak, clipping, largest step, DC; exit 1 if a check fails, 2 if it cannot measure (--json for scripts). DC is read from 1 s after --from, so start the note before --from
cargo run --release -p loom-cli -- midi-port "Loom Pad"   # virtual MIDI controller (macOS, Linux); type `on 60`, `off 60`, `wait 500`; start it before the app
cargo run --release -p loom-app -- examples/patches/subtractive.ron --preferences /tmp/stage.ron --device "MOTU" --buffer 128   # preferences file, devices for this run
cargo run --release -p loom-app -- examples/patches/subtractive.ron --fake-audio --control loom.sock   # drive the running app; then:
echo '{"cmd":"set","module":4,"param":"cutoff","value":800}' | nc -U loom.sock   # also snapshot, locate, screenshot, sample, note, key, type, press, hover, drag, undo, new, quit
echo '{"cmd":"audio","device":"BlackHole"}' | nc -U loom.sock   # real devices only, not --fake-audio; also output_safety, midi; snapshot's "audio" says if the device calls back
scripts/bundle-macos.sh                                              # LoomDSP.app, so macOS automation tools can drive the window
cargo run --release -p loom-app -- examples/patches/subtractive.ron --screenshot /tmp/canvas.png   # canvas to PNG, no window
cargo run --release -p loom-app -- examples/patches/subtractive.ron --screenshot /tmp/knob.png --zoom 2 --scale 2 --focus 4:cutoff
cargo run --release -p loom-app -- examples/patches/subtractive.ron --screenshot-window /tmp/window.png --select 4   # whole window to PNG, inspector showing module 4; no window, audio, or MIDI
cargo run --release -p loom-app -- examples/patches/subtractive.ron --dump-ui --select 4   # what the UI shows, as JSON
cargo run --release -p loom-app -- examples/patches/subtractive.ron --dump-ui --frames 4800   # run the engine first, so live values, lights, and meters show; also with --screenshot-window
cargo run --release -p loom-app -- examples/dev/test-widgets.ron --test-modules   # the `test.` modules: every panel widget, with assignments on each
cargo run --release -p loom-app -- --module loom.filter.svf --fake-audio   # the app on one module, module 1; --drive runs test signals into it
cargo run --release -p loom-app -- --module loom.filter.svf --module-sheet /tmp/svf.png   # one picture of its states (needs a GPU); --module all writes a folder
cargo run --release -p loom-app -- examples/patches/subtractive.ron --screenshot /tmp/wire.png --zoom 2 --pointer 4:resonance --wire 3:out   # also --hover-text, --pin, --depth
```

## Architecture in one page

One line per part, with a link to its full description in [docs/dev/architecture.md](docs/dev/architecture.md) or its spec. Read that before you change the part.

- **Two threads** (ADR-0001). The `Controller` owns and compiles the `Graph` on a control thread; the `Engine` only executes, on the audio thread. They talk through bounded SPSC queues, and memory is allocated and freed on the control thread ([Threads](docs/dev/architecture.md#threads)).
- **Compilation** (ADR-0002). The graph becomes a `Schedule`; feedback loops run one sample at a time, broken by `loom.time.delay1`. A new schedule swaps in at a buffer boundary and module state survives ([Life of an edit](docs/dev/architecture.md#life-of-an-edit), [live patching](docs/design/live-patching.md)).
- **Telemetry**: bounded queues to the UI that drop and count, never wait ([spec](docs/design/telemetry.md)).
- **Algorithms** (ADR-0035, `loom-dsp`): plain structs with no ports, which a module wraps ([spec](docs/design/dsp-algorithms.md)).
- **Modules**: `Module::process` over a `PortIo`, described by a static `ModuleDescriptor` ([Describing a module](docs/dev/architecture.md#describing-a-module), [Adding a module](CONTRIBUTING.md#adding-a-module)).
- **Panels** (ADR-0013), **module data** (ADR-0032), and **module faces** (ADR-0053): [panels](docs/design/panels.md), [module data](docs/design/module-data.md), [module faces](docs/design/module-faces.md).
- **Transport** (ADR-0015): one per patch, in the engine ([clock](docs/design/clock.md#engine-and-api)). **MIDI mappings**: [MIDI learn](docs/design/midi-learn.md).
- **Signals** (ADR-0007). Every cable is `f32` at the sample rate. Types are hints only. Pitch is 0.1 per octave, 0.0 = middle C. Gates are high above 0.5. Cables are never clipped ([Signals](docs/dev/architecture.md#signals)).
- **Output safety** (ADR-0019): a DC blocker, a limiter, and fades before the final clip ([spec](docs/design/output-safety.md)).
- **Patches** (ADR-0008) are RON files, loaded by `loom-patch`.
- **Style** (ADR-0054): every colour is a token in `loom-style` ([visual system](docs/design/visual-system.md#the-style-definition)).
- **UI** (ADR-0041, ADR-0010): `loom-ui` is the runtime, `loom-canvas` the patch canvas, and `loom-app` the app that runs on them ([UI layer](docs/design/ui-layer.md), [Drawing the canvas](docs/dev/architecture.md#drawing-the-canvas), [How the app handles a message](docs/dev/architecture.md#how-the-app-handles-a-message), [The accessibility tree](docs/dev/architecture.md#the-accessibility-tree)).

### Rules that are easy to miss

Each is also in the linked doc. A change that breaks one often still builds.

- Name every parameter and port index with a constant looked up from the descriptor, such as `const CUTOFF: usize = SVF.param_index("cutoff").unwrap();` (inputs end in `_IN`, outputs in `_OUT`), never a bare number. `io.split` still binds ports by position, so reorder its patterns by hand when ports move ([Adding a module](CONTRIBUTING.md#adding-a-module)).
- Use `io.is_connected(i)` to ask whether a cable exists. Use `!io.uses_default(i)` when a copy needs its own voice of an input, including alternate-source fallbacks such as a sidechain or the lane above ([polyphony](docs/design/polyphony.md)).
- **Unpatched means normalled** (ADR-0043). A module never makes its own default value in code; the switched inputs ADR-0043 lists are the only exceptions, and `tests/normals.rs` checks it. An empty Filter, Shaper, or Effect slot is a thru. Never add a hidden module to fake an absence ([explainer](docs/learn/normals.md)).
- A module whose phase input defaults to `PortDefault::OwnPhase` runs its own phase through `crates/loom-modules/src/own_phase.rs` while that input `io.uses_default`; `tests/own_phase.rs` checks it ([oscillators](docs/design/oscillators.md)). A module whose `scale` setting is Patch reads `ctx.tuning()` and `ctx.scale_at(i)`, and Own reads `ctx.own_scale(&scale)` ([scale and tuning](docs/design/scale-and-tuning.md#following-the-scale)).
- A module that smooths a continuous parameter implements `param_glide` (`tests/param_glide.rs`). A module with state implements `copy_state_from` (ADR-0022), usually with `loom_core::copy_state`.
- Test each module with the `loom-test` harness: block sizes 1, 77, and 512 against a reference WAV file ([spec](docs/design/module-test-harness.md)). Tests that compare exact output values use output safety Off and play past the fade-in.
- An algorithm useful outside a patch goes in `loom-dsp`, with tests against its theory and cited sources. Phase-driven wave shapers follow the band-limiting rules in [Two layers for band-limited shapes](docs/design/dsp-algorithms.md#two-layers-for-band-limited-shapes).
- Inside a call, read the transport's position with `TransportInfo::position_at(i)` ([clock](docs/design/clock.md#position)).
- Never write a colour, or `.size(N)`, inline in `loom-app`, `loom-canvas`, or `loom-ui`: use a style token. The literal test checks ([the literal rule](docs/design/visual-system.md#the-literal-rule)). Every button has a role ([button roles](docs/design/visual-system.md#button-roles)).
- The engine crates never depend on the UI crates ([Crates](docs/dev/architecture.md#crates)).
- Do not rebuild canvas GPU data every frame, and do not add shaders that run over the whole window for each shape ([Working on the canvas and app](CONTRIBUTING.md#working-on-the-canvas-and-app)).
- In the app, there are no nested updates: post a message for the next turn with `App::post`. A new field goes on `PatchSession` or on `App`, by how long it lives ([How the app handles a message](docs/dev/architecture.md#how-the-app-handles-a-message)).
- Test the app through the headless `Ui` harness (`ui_test.rs`) and `App::ui_snapshot()`. Set up state with `ui.app_mut()`, never by setting the app's copy of focus ([Tests](docs/dev/architecture.md#tests)).
- Tests live in their own files, never inline in a code module: unit tests for `foo.rs` go in `foo/tests.rs`. In a crate with `tests/main.rs`, a new integration test file needs `mod name;` there, or it never builds. `mise run test-placement` enforces this ([Where tests live](CONTRIBUTING.md#where-tests-live)).
- When you change how a module looks, or add one, draw its sheet (`--module-sheet`) and look at it before you ask for review ([Looking at one module](docs/dev/module-view.md)).

## Before finishing a change

Before finishing a change, add `///` doc comments to new structs, functions, and tests, then run `mise run check` once, from the start, on the exact tree you ask to have reviewed: the quick checks through prek (`prek run --all-files`: fmt, clippy, typos, file checks) and the tests of every crate the change can reach, with no coverage build. Do not also run `prek run --all-files` by hand. Its test step waits in a machine-wide queue, so one test run at a time uses every core: when another worktree holds the slot, it prints which one and since when, and the wait can take minutes, so run the check in the background ([test runs spec](docs/dev/test-runs.md), ADR-0050, ADR-0051). `mise run test` and `mise run coverage` queue too; `LOOM_TEST_QUEUE=0` skips the queue. The commit and push hooks reuse each quick check that already passed on the same tree, tools, and settings, and print `reused:` instead of running it again ([check reuse](docs/dev/check-reuse.md)). Commit with `git add -A` (or `git commit -a`) after the check, so the hook sees the same tree; `LOOM_CHECK_REUSE=0` runs every check. Push the branch to a draft pull request, read CI there, and mark the pull request ready when CI is green. CI is the coverage gate: it measures line coverage on every pull request and fails under the 80% minimum, and it runs the doc tests, the docs, the WebAssembly build, and cargo-deny. `mise run check-full` runs all of those locally, for when you want them before pushing. An instrumented coverage build costs far more CPU than the plain test run, which is why the local check leaves it to CI. The push hook runs only the quick checks. The tools come from `mise.toml`; in a new worktree, run `mise trust` and `mise install` first. Without the trust step mise refuses to read `mise.toml`, so `mise run check` and every hook that uses mise fail. CONTRIBUTING.md lists each check and the coverage gate. Never bypass the hooks with `--no-verify`; fix the cause instead.

For independent builds, run `scripts/setup-worktree-target.sh TARGET_ROOT` once in each worktree, before the first build, with an existing directory on a drive with enough free space. It gives the worktree its own stable target folder, half the cores for builds, and the machine's shared sccache. Do not set `CARGO_TARGET_DIR` or pass `--target-dir`: each new folder can use 5 GB or more. Start long builds and checks with `nice`, for example `nice -n 10 mise run check`. [CONTRIBUTING.md](CONTRIBUTING.md#build-and-test) explains the target folder and how to clean old ones up.

## Reading code

Read code in stages, so you keep only what you need in context: find the files, outline them (`ast-grep outline FILE --view expanded`), then read just the lines that answer the question. Do not guess with `grep -A 60`. [Reading code](docs/dev/reading-code.md) gives the commands and their pitfalls.

## Hard rules

1. **Real-time safety.** Nothing reachable from `Engine::process` or `Module::process` may allocate, free, lock, wait, print, or do I/O. `tests/no_alloc.rs` enforces allocation rules.
2. **Block-size invariance.** A module must give identical output whether called with 1 frame or many. Feedback loops call modules one frame at a time.
3. **Determinism.** Same patch and input give bit-identical output. Random sources must be seeded.
4. **Licences.** Only permissive dependencies (ADR-0006). Never add GPL, LGPL, or AGPL code or crates. Check `deny.toml`.
5. **Stable IDs.** Never rename a released module ID, port name, or parameter name. Patch files depend on them. Nothing is released during the early alpha, so a rename that improves the design is allowed; update every patch and test that uses the name in the same change.
6. **Engine core stays portable.** `loom-core`, `loom-dsp`, `loom-codecs`, `loom-modules`, `loom-patch`, `loom-rt`, and `loom-theory` must build for `wasm32-unknown-unknown`: no threads, files, or audio APIs there. `loom-dsp` also has no dependency that reaches users, no `unsafe`, and no allocation after `new`. `crates/loom-dsp/tests/purity.rs`, `crates/loom-dsp/tests/no_alloc.rs`, `crates/loom-dsp/clippy.toml`, and the lints in its `lib.rs` enforce this. `loom-codecs` also has no dependency that reaches users and no `unsafe`, and nothing in it may panic on any input. The wasm build cannot catch a file, process, thread, or clock call, because `std` builds them there as stubs that fail when they run, so `mise run portable` (`scripts/check-portable.sh`) looks for them in these crates' `src`. Test files (`tests.rs`, `*_tests.rs`, and files under a `tests` folder) are skipped, since test code never builds for wasm. The desktop host reads patch files and audio files (`loom-host-desktop/src/patch_file.rs`, `audio_file.rs`) and writes the audio beside a patch (`audio_folder.rs`), and the app saves patches (`loom-app/src/patch_file.rs`).
7. **`unsafe` needs a `// SAFETY:` comment** that explains why it is sound.
8. **Clean room** (ADR-0018). Design modules from first principles and published theory (textbooks, papers, standards). Do not read the source code of other audio projects, whatever their licence, except dependencies accepted under ADR-0006. Do not copy or closely paraphrase other products' manuals, and do not copy their panel layouts, control names, parameter sets, or presets. If you are asked to make a module "like" another product's, build it from its purpose and the theory, and cite your references in the pull request.

## Spec first

Before writing code for a feature, read its specification in `docs/design/` (the issue links it).

- Build only what the spec says, from sections marked **Agreed**. Do not build what it lists as out of scope.
- If the spec does not answer a question about behaviour (a gesture, a default, what the user sees), do not guess. Ask, or propose a spec change first.
- If the code shows the spec is wrong, update the spec in the same pull request and say so in the description.
- Check every acceptance criterion: as a test where possible, otherwise as a manual check listed in the pull request.
- If the issue and the spec disagree, the spec wins. Say so in the pull request.
- No spec is needed for bug fixes, refactoring, tests, or changes that do not change behaviour.

Why: a gap in the spec gets filled with a guess, and a well-built guess is costly to undo. See [docs/design/README.md](docs/design/README.md#spec-first).

## Prior art

Other tools (Bitwig Grid, VCV Rack, Eurorack modules, Reaktor) inspire LoomDSP, but we do not copy them.

- Design from our own use cases, requirements, and module catalogue, not from another product's module list.
- Use our own words and names. Never copy text, module lists, parameter sets, or UI from another product or its documentation.
- Name another tool only to explain an idea or a convention, for example "like a range switch on a Eurorack module" or "1 V per octave".

Why: working through another product's catalogue makes it the outline of our design, and its selection, names, and wording slip in even by accident. LoomDSP should be original, both legally and in what it offers.

## Where documentation goes

- A **decision** (with its options and reasons) goes in an ADR. Keep it to the decision. An ADR merges into `main` only once it is decided (Accepted, Deferred, Rejected, or Superseded), never as Proposed: a Proposed ADR on `main` blocks the work that depends on it with nobody deciding. Once accepted, do not rewrite it; write a new ADR that supersedes it.
- **How a feature works** (modules, ports, rules, examples) goes in a specification in `docs/design/`, linked from the ADR. Update it in the same change as the code.
- **Who needs it and why** goes in use cases and requirements in `docs/product/`. **Tasks** go in GitHub issues.
- **Which modules to build** goes in the [module catalogue](docs/product/module-catalogue.md): one entry per module type, with a stable `MT-` ID. A new module starts from its catalogue entry. If it has none, add the entry first.
- **What we learned from other products** goes in a dated research snapshot in `docs/research/`. Only research snapshots, ADR "Prior art" sections, and explainers name other products' modules. Catalogue entries, specifications, descriptors, and help text use our own words (ADR-0018).
- **The theory behind it** (what the signal is, why the obvious approach fails, how Eurorack, VCV Rack, or Bitwig Grid do it) goes in an explainer in `docs/learn/`. Write or update one whenever a feature rests on an idea a newcomer would not know, or an edge case took real thought to settle. Link it from the spec and from the code. See [docs/learn/README.md](docs/learn/README.md).

Why: decisions stay trustworthy only if they do not move, while details must be free to change. Explainers exist because LoomDSP is also a way to learn modular sound design (product principle 11): the reasons behind our choices are part of what we ship. See [docs/README.md](docs/README.md).

## Writing style

Docs and comments use short, direct sentences and plain words, because many readers use English as a second language. Explain the reason behind a rule. Specifications are written in the simple present tense, as the design is now, with no plan steps, phases, or history notes ([writing a spec](docs/design/README.md#write-what-is-in-the-present-tense)). Do not use em dashes. Avoid filler words such as "delve", "journey", "landscape", "realm", and "embark".

## Where things are

- Requirements with IDs: `docs/product/requirements.md`, `docs/product/non-functional-requirements.md`
- Planned module types, traits, and roles: `docs/product/module-catalogue.md`
- Research snapshots (evidence, not decisions): `docs/research/`
- Decisions: `docs/adr/` (one decision per ADR; frozen once accepted)
- Specifications: `docs/design/` (living; update with the code they describe)
- Benchmarks: `docs/benchmarks/`
- Example patches: `examples/patches/`
