# Agent Guide for Kudelma

Rules for AI coding agents (and new human contributors), with links to the docs that hold the details. Read this before changing code.

## What this project is

Kudelma is an open-source modular audio environment in Rust, built for live performance. Users connect DSP modules in a graph, play it with MIDI controllers, and later export it as a plugin. Read [docs/product/vision.md](docs/product/vision.md) for goals and [docs/product/roadmap.md](docs/product/roadmap.md) for the current phase.

## Project stage: before 1.0

Kudelma is in its 0.x releases, a beta (ADR-0097). Players try it and give feedback, and big refactors may still happen. Module IDs, port and parameter names, the Rust API, and the patch format can still change before 1.0.0. Prefer the clean design over a compatibility shim or a deprecated alias.

- We try to keep patches opening in later 0.x releases. Write a migration (FR-FILE-02, ADR-0008) when it is cheap. When it is not, list the break in the pull request description, with how to move a patch by hand, so it reaches the release notes.
- When a change breaks something, update every example patch, test, and reference render in the same pull request.
- The other hard rules still apply in full. From 1.0.0, patches open in every later release, and IDs and names never change.

Why: the design is still being found, and feedback from 0.x players shapes it. Freezing it before 1.0 would keep early mistakes.

## Commands

```sh
mise run check                         # the local check, before you ask for review
cargo run --release -p kudelma-app -- patch-library/patches/fm-feedback.ron   # desktop app
```

Every other command (tests, reference files, help pages, reports, the command-line tool, and driving the app) is in [docs/dev/commands.md](docs/dev/commands.md). Setup, the hooks, and what CI checks are in [CONTRIBUTING.md](CONTRIBUTING.md#build-and-test).

## Architecture in one page

One line per part. Read its full description in [docs/dev/architecture.md](docs/dev/architecture.md) or its spec before you change the part.

- **Two threads** (ADR-0001): the controller compiles the graph on a control thread, and the engine only runs it, on the audio thread ([Threads](docs/dev/architecture.md#threads)).
- **Compilation** (ADR-0002). The graph becomes a `Schedule`; feedback loops run one sample at a time, broken by a one-sample delay. A new schedule swaps in at a buffer boundary and module state survives ([Life of an edit](docs/dev/architecture.md#life-of-an-edit), [live patching](docs/design/live-patching.md)).
- **Telemetry**: bounded queues to the UI that drop and count, never wait ([spec](docs/design/telemetry.md)).
- **Algorithms** (ADR-0035): plain DSP code with no ports, which a module wraps ([spec](docs/design/dsp-algorithms.md)).
- **Modules**: [Describing a module](docs/dev/architecture.md#describing-a-module), [Adding a module](CONTRIBUTING.md#adding-a-module).
- **Panels** (ADR-0013), **module data** (ADR-0032), and **module faces** (ADR-0053): [panels](docs/design/panels.md), [module data](docs/design/module-data.md), [module faces](docs/design/module-faces.md).
- **Transport** (ADR-0015), one per patch ([clock](docs/design/clock.md)). **MIDI mappings**: [MIDI learn](docs/design/midi-learn.md).
- **Signals** (ADR-0007): every cable carries the same kind of number, and types are hints only ([Signals](docs/dev/architecture.md#signals)).
- **Output safety** (ADR-0019): [spec](docs/design/output-safety.md).
- **Patches** (ADR-0008): RON files ([files](docs/design/files.md)).
- **Style** (ADR-0054): every colour and size is a token ([visual system](docs/design/visual-system.md#the-style-definition)).
- **UI** (ADR-0041): [UI layer](docs/design/ui-layer.md), [How the app handles a message](docs/dev/architecture.md#how-the-app-handles-a-message), [The accessibility tree](docs/dev/architecture.md#the-accessibility-tree).

### Rules that are easy to miss

A change that breaks one of these often still builds. Each link gives the details and the test that checks it.

- Name every parameter and port index with a constant looked up from the descriptor, never a bare number. Port bindings by position still need reordering by hand when ports move ([Adding a module](CONTRIBUTING.md#adding-a-module), step 6).
- "Is a cable connected?" and "does this copy need its own voice of the input?" are different questions with different calls. A sidechain or the lane above asks the second ([Adding a module](CONTRIBUTING.md#adding-a-module), step 5, [polyphony](docs/design/polyphony.md)).
- **Unpatched means normalled** (ADR-0043). A module never makes its own default value in code, and never adds a hidden module to fake an absence ([explainer](docs/learn/normals.md), [Adding a module](CONTRIBUTING.md#adding-a-module), step 5).
- A module with an own phase runs it through the shared code, and a module that follows the scale reads it from the context ([Adding a module](CONTRIBUTING.md#adding-a-module), steps 5 and 7).
- A module that smooths a parameter reports its glide, and a module with state hands it over on a swap (ADR-0022, [Adding a module](CONTRIBUTING.md#adding-a-module), step 9).
- Test each module with the module test harness against a reference render ([spec](docs/design/module-test-harness.md), [Adding a module](CONTRIBUTING.md#adding-a-module), step 9).
- An algorithm useful outside a patch goes in `kudelma-dsp`, with tests against its theory and cited sources ([dsp algorithms](docs/design/dsp-algorithms.md)).
- Read the transport's position per frame, never by adding a step yourself ([clock](docs/design/clock.md#position)).
- Never write a colour or a size inline in the UI crates: use a style token ([the literal rule](docs/design/visual-system.md#the-literal-rule)). Every button has a role ([button roles](docs/design/visual-system.md#button-roles)).
- The engine crates never depend on the UI crates ([Crates](docs/dev/architecture.md#crates)).
- Do not rebuild canvas GPU data every frame, and do not add shaders that run over the whole window for each shape ([Working on the canvas and app](CONTRIBUTING.md#working-on-the-canvas-and-app)).
- In the app, there are no nested updates, and a new field goes where its lifetime says ([How the app handles a message](docs/dev/architecture.md#how-the-app-handles-a-message)).
- Test the app through its headless harness, never by setting the app's copy of focus ([Tests](docs/dev/architecture.md#tests)).
- Tests live in their own files, never inline in a code module, and a new integration test file must be declared or it never builds ([Where tests live](CONTRIBUTING.md#where-tests-live)).
- When you change how a module looks, or add one, draw its sheet and look at it before you ask for review ([Looking at one module](docs/dev/module-view.md)).

## Before finishing a change

- Add `///` doc comments to new structs, functions, and tests.
- Run `mise run check` once, from the start, on the exact tree you ask to have reviewed, in the background and with `nice`. It runs the quick checks and the tests the change can reach, and waits for the machine-wide test queue ([test runs](docs/dev/test-runs.md)). Do not also run `prek run --all-files` by hand.
- The local check builds no coverage: CI is the coverage gate ([Coverage gate](CONTRIBUTING.md#coverage-gate)). Agents do not run `mise run coverage` or `mise run check-full`.
- Commit with `git add -A` after the check, so the hooks reuse its passes ([check reuse](docs/dev/check-reuse.md)). Never bypass the hooks with `--no-verify`; fix the cause instead.
- When the check passes, push and open the pull request as ready for review, so CodeRabbit reviews it while CI runs. One feature per pull request; avoid stacks ([how work becomes pull requests](docs/dev/pull-requests.md)).
- In a new worktree, run `mise trust`, `mise install`, and `scripts/setup-worktree-target.sh` first ([Build and test](CONTRIBUTING.md#build-and-test)).

## Reading code

Read code in stages, so you keep only what you need in context: find the files, outline them, then read just the lines that answer the question. Do not guess with `grep -A 60`. [Reading code](docs/dev/reading-code.md) gives the commands.

## Hard rules

1. **Real-time safety.** Nothing reachable from `Engine::process` or `Module::process` may allocate, free, lock, wait, print, or do I/O ([Rules for audio code](CONTRIBUTING.md#rules-for-audio-code)).
2. **Block-size invariance.** A module must give identical output whether called with 1 frame or many. Feedback loops call modules one frame at a time.
3. **Determinism.** Same patch and input give bit-identical output. Random sources must be seeded.
4. **Licences.** Only permissive dependencies (ADR-0006). Never add GPL, LGPL, or AGPL code or crates. Check `deny.toml`.
5. **Stable IDs.** Never rename a released module ID, port name, or parameter name. Patch files depend on them. Before 1.0.0 a rename that improves the design is allowed; update every patch and test that uses the name in the same change, and list it as a break (see Project stage).
6. **Engine core stays portable.** The engine crates must build for WebAssembly: no threads, files, clocks, or audio APIs. `kudelma-dsp` and `kudelma-codecs` have stricter rules still ([portable crates](docs/dev/architecture.md#portable-crates), [Crates](docs/dev/architecture.md#crates)).
7. **`unsafe` needs a `// SAFETY:` comment** that explains why it is sound.
8. **Clean room** (ADR-0018). Design modules from first principles and published theory (textbooks, papers, standards). Do not read the source code of other audio projects, whatever their licence, except dependencies accepted under ADR-0006. Do not copy or closely paraphrase other products' manuals, panel layouts, control names, parameter sets, or presets. If you are asked to make a module "like" another product's, build it from its purpose and the theory. Cite your references in the pull request ([Adding a module](CONTRIBUTING.md#adding-a-module)).

## Spec first

Before writing code for a feature, read its specification in `docs/design/` (the issue links it).

- Build only what the spec says, from sections marked **Agreed**. Do not build what it lists as out of scope.
- If the spec does not answer a question about behaviour (a gesture, a default, what the user sees), do not guess. Ask, or propose a spec change first.
- If the code shows the spec is wrong, update the spec in the same pull request and say so in the description.
- Check every acceptance criterion: as a test where possible, otherwise as a manual check listed in the pull request.
- If the issue and the spec disagree, the spec wins. Say so in the pull request.

No spec is needed for bug fixes, refactoring, tests, or changes that do not change behaviour.

Why: a gap in the spec gets filled with a guess, and a well-built guess is costly to undo ([spec first](docs/design/README.md#spec-first)).

## Prior art

Other tools (Bitwig Grid, VCV Rack, Eurorack modules, Reaktor) inspire Kudelma, but we do not copy them.

- Design from our own use cases, requirements, and module catalogue, not from another product's module list.
- Use our own words and names. Never copy text, module lists, parameter sets, or UI from another product or its documentation.
- Name another tool only to explain an idea or a convention, for example "like a range switch on a Eurorack module" or "1 V per octave".

Why: working through another product's catalogue makes it the outline of our design, and its selection, names, and wording slip in even by accident. Kudelma should be original, both legally and in what it offers.

## Where documentation goes

Each kind of document has one job ([kinds of documents](docs/README.md#kinds-of-documents)):

- A **decision** goes in an ADR in `docs/adr/`. An ADR merges into `main` only once it is decided, never as Proposed. Once accepted, do not rewrite it; write a new ADR that supersedes it.
- **How a feature works** goes in a specification in `docs/design/`. Update it in the same change as the code.
- **Who needs it and why** goes in use cases and requirements in `docs/product/` ([requirements](docs/product/requirements.md)). **Tasks** go in GitHub issues.
- **Which modules to build** goes in the [module catalogue](docs/product/module-catalogue.md). A new module starts from its catalogue entry; add the entry first if there is none.
- **What we learned from other products** goes in a dated research snapshot in `docs/research/`. Only research snapshots, ADR "Prior art" sections, and explainers name other products' modules.
- **The theory behind it** goes in an explainer in `docs/learn/`. Write or update one whenever a feature rests on an idea a newcomer would not know ([docs/learn/README.md](docs/learn/README.md)).
- **How the code works** goes in [docs/dev/architecture.md](docs/dev/architecture.md), and workflow and commands in [CONTRIBUTING.md](CONTRIBUTING.md) and `docs/dev/`. This file keeps only rules and links.

Why: decisions stay trustworthy only if they do not move, while details must be free to change.

## Writing style

Docs and comments use short, direct sentences and plain words, because many readers use English as a second language. Explain the reason behind a rule. Specifications are written in the simple present tense, as the design is now, with no plan steps, phases, or history notes ([writing a spec](docs/design/README.md#write-what-is-in-the-present-tense)). Do not use em dashes. Avoid filler words such as "delve", "journey", "landscape", "realm", and "embark".
