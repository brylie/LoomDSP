# Kudelma Documentation

This folder holds the guides, product requirements, and architecture decisions for Kudelma.

Kudelma is in early alpha. See the [roadmap](product/roadmap.md) for the current phases and planned work.

## Guides

| Document | For | Purpose |
|---|---|---|
| [Getting started](guide/getting-started.md) | Musicians and testers | Run the desktop app, play a patch, and patch while it plays |
| [Architecture](dev/architecture.md) | Developers | How the crates, threads, compiler, and canvas fit together, and where to start |
| [Design guidelines](dev/design-guidelines.md) | Developers, designers, and agents | How a module or a view should look and move, in short rules with links to their specifications |
| [Looking at one module](dev/module-view.md) | Developers | Open one module alone, or draw all its states in one picture |
| [Compare acoustic instruments offline](dev/acoustic-review.md) | Developers and musicians | Play dry voices and mixes, compare local WAVs and measure a stroke |
| [Commands](dev/commands.md) | Developers and agents | Every command for checks, tests, reference files, reports, and the app |
| [macOS signing](dev/macos-signing.md) | Maintainers | Make the Developer ID certificate and notary profile once, then sign, notarise, and check a macOS build |
| [Reading code](dev/reading-code.md) | Developers and agents | Find, outline, then read only the lines you need, with ast-grep |
| [How work becomes pull requests](dev/pull-requests.md) | Developers and agents | One pull request per feature, when to split, why to avoid stacks, and how to save CI runs |
| [Review and process skills](dev/review-skills.md) | Developers and agents | The skills agents load to review a change or use a working tool, and when |
| [Contributing](../CONTRIBUTING.md) | Developers | Build, test, hooks, CI, and pull requests |
| [Releasing](dev/releasing.md) | Maintainer | Cut a release candidate, check it, promote it, pull a bad one, and set the signing secrets |
| [Module help pages](modules/README.md) | Everyone | One page per built-in module: ports, parameters, ranges, and notes |
| [Learn](learn/README.md) | Everyone | The theory behind Kudelma: phase, cycles, triggers, and why things work the way they do |

## Kinds of documents

Each kind of document has one job, so readers know what to trust and writers know where things go.

| Kind | Where | Holds | Changes |
|---|---|---|---|
| **Decision (ADR)** | [`adr/`](adr/README.md) | One decision: context, options, the choice, consequences. | Frozen once accepted. A changed decision gets a new ADR that [refines or supersedes](adr/README.md#when-a-new-adr-changes-an-old-one) the old one. |
| **Specification** | [`design/`](design/README.md) | How a feature works: behaviour, rules, acceptance criteria, out of scope, open points. | Written before the code ([spec first](design/README.md#spec-first)). Living: updated with the code it describes. |
| **Product** | [`product/`](product/vision.md) | Vision, design philosophy, personas and use cases, requirements, roadmap, open questions. | Living. |
| **Guide** | `guide/`, `dev/` | How to use Kudelma, or how to work on it. | Living. |
| **Explainer** | [`learn/`](learn/README.md) | The theory behind a feature: what the signal is, why the obvious approach fails, how other modular systems do it. | Living: updated with the behaviour it explains. |
| **Benchmark** | [`benchmarks/`](benchmarks/) | Measurements on a stated machine and date. | Add new results; keep old ones for comparison. |
| **Research** | [`research/`](research/2026-10-prior-art-survey.md) | What we learned from other products and sources, on a stated date. Non-normative: evidence, not decisions. | Frozen. Write a new snapshot instead of updating an old one. |

Why decisions are kept apart from specifications: a decision record explains *why* the code is the way it is, and stays useful only if it does not move. Details such as ports, parameters, and examples change as features are built. Keeping them in an ADR would mean either editing a "frozen" record or writing a new ADR for every small change.

## Product

| Document | Purpose |
|---|---|
| [Vision](product/vision.md) | Why Kudelma exists, goals, non-goals, and success measures |
| [Design philosophy](product/philosophy.md) | The leanings behind the design, such as living systems and creativity by constraint, and how they trade off |
| [Personas and use cases](product/personas-and-use-cases.md) | Who we build for and what they need to do |
| [Functional requirements](product/requirements.md) | What the system must do, with IDs and priorities |
| [Non-functional requirements](product/non-functional-requirements.md) | Performance, real-time safety, portability, quality |
| [Roadmap](product/roadmap.md) | Phases, scope per phase, and exit criteria |
| [Open questions](product/open-questions.md) | Unresolved decisions and known risks |
| [Module catalogue](product/module-catalogue.md) | Every planned module type, trait, and role, with stable IDs, phases, and requirements |
| [Instrument catalogue](product/instrument-catalogue.md) | The acoustic instruments to play, in families, with their techniques and the order to build them |
| [Instrument progress](product/instrument-progress.md) | Where each acoustic instrument stands: built, compared with a recording, refined, or accepted by ear |
| [Theory catalogue](product/theory-catalogue.md) | The music theory modules share in `kudelma-theory`, with stable IDs, from built to idea |
| [Glossary](product/glossary.md) | Shared vocabulary |

## Architecture

| Document | Purpose |
|---|---|
| [ADR index](adr/README.md) | Architecture Decision Records and how to write them |
| [Design specifications](design/README.md) | Living specifications of features, linked to their ADRs |

## Research

| Document | Purpose |
|---|---|
| [Prior-art survey, 2026-10](research/2026-10-prior-art-survey.md) | Modules in 15 modular environments, as evidence for the module catalogue |
| [Desktop play test, 2026-11-19](research/2026-11-19-desktop-playtest.md) | Three playable examples, repeatable UX checks, and backlog follow-ups |
| [Desktop UX audit and design language, 2026-11-19](research/2026-11-19-release-polish.md) | Release priorities, window captures, module shapes, live polyphonic envelope study, and checks with musicians |
| [UI redesign canvas, 2026-11-27](research/2026-11-ui-redesign.md) | A design canvas for module anatomy, faces, and signal colours, its two reviews, and the colours measured on the real tile |
| [VCV collections against our catalogue, 2026-11-28](research/2026-11-vcv-collections-survey.md) | Eleven VCV Rack collections sorted into kinds of module, mapped to the catalogue, with 22 gaps |
| [Living systems brainstorm, 2026-11-28](research/2026-11-living-systems-brainstorm.md) | Module ideas from physics, chaos, geometry, biology, and number theory, sorted by mechanism, with candidate traits |
| [Automation lane conventions, 2026-12-08](research/2026-12-08-automation-lane-conventions.md) | What DAW players expect from automation lanes, and which conventions the Automation dock keeps or leaves, behind ADR-0077 |
| [Built-in copies in the module library, 2026-12-12](research/2026-12-12-built-in-copies-audit.md) | Which modules hold their job more than once, by the test in ADR-0081, and which of them Brylie decides on |
| [Tape processing, 2026-12-12](research/2026-12-12-tape-processing.md) | Published theory of tape saturation, loss, head bump, wow and flutter, and noise, and what tape effects commonly offer, behind the Tape module and the shared tape DSP |
| [Spike recovery, the bell near Nyquist, and make-up gain, 2026-12-12](research/2026-12-12-spike-recovery-and-bell.md) | How long Dynamics and the All-Pass stay affected after a huge spike and the fixes, a matched bell on the EQ's own filter, and a draft for automatic make-up gain |
| [Wavetable aliasing, 2026-12-04](research/2026-12-wavetable-aliasing.md) | Aliasing and the loss in the top band, measured for each level spacing and length, behind ADR-0065 |
| [Physical modelling of acoustic instruments, 2026-12-15](research/2026-12-15-physical-modelling.md) | Which models cover which acoustic instruments, what prototypes of them cost, and what playing techniques need, with no recorded audio |
| [What the instrument lab found, 2026-12-15](research/2026-12-15-instrument-lab-findings.md) | Tuning, attack, level, and cost of the nine instruments in the lab, and what to work on first |
| [Struck bars and bells, 2026-12-15](research/2026-12-15-struck-bars-and-bells.md) | Marimba, xylophone, vibraphone, glockenspiel, tubular bells, singing bowl, kalimba, and celesta in the lab: the recipe, the measurements, and published numbers beside them |
| [Plucked strings, 2026-12-15](research/2026-12-15-plucked-strings.md) | Nylon and steel guitar, harp, lute, koto, and kora in the lab: the recipe, the measurements, and published numbers beside them |
| [Drums, 2026-12-15](research/2026-12-15-drums.md) | Timpani, tom, bass drum, snare, frame drum, and hand drum in the lab: the recipe, the measurements, and published numbers beside them |
| [Shaken and scraped instruments, 2026-12-15](research/2026-12-15-shaken-and-scraped.md) | Maracas, shaker, tambourine, sleigh bells, and güiro in the lab: the recipe, the measurements, and how little was published to compare with |
| [Shaken instruments, thought again from the parts, 2026-12-18](research/2026-12-18-shaken-rethought.md) | Why the shaker, tambourine, and sleigh bells did not sound like the instruments: what a jingle, a pellet bell, and peas in a gourd do, what was published, a first sketch of loose bodies with tones of their own, and what it may cost |
| [The loose parts in the engine, 2026-12-19](research/2026-12-19-shaken-loose-parts-in-the-engine.md) | The maracas, tambourine, and sleigh bells as loose parts in the engine: what differs from the sketch, the limits, and a comparison with the baseline of the listening review |
| [The güiro, taken out before 0.1, 2026-12-24](research/2026-12-24-guiro-taken-out.md) | How the first güiro worked, why it buzzed, and what to try when scraped instruments come back |
| [The viola, 2026-12-16](research/2026-12-16-viola.md) | One good long note in the lab: the bow's weight, length, and arm, friction that lags, and the measurements |
| [Viola techniques, 2026-12-16](research/2026-12-16-viola-techniques.md) | Joined, hammered, bounced, trembling, harmonic, and plucked notes in the lab, the mute and the hair's noise, and the measurements |
| [The string family, 2026-12-16](research/2026-12-16-string-family.md) | Violin, viola, cello, and double bass from one model: what sets them apart, the friction's lag, and the measurements |
| [String sections, 2026-12-16](research/2026-12-16-string-sections.md) | Two to twelve players who differ a little: how, the cost, and why mirrored pairs fail |
| [Erhu, viola da gamba, and fiddle, 2026-12-16](research/2026-12-16-erhu-viol-fiddle.md) | The bow's model outside the violin family, with sources for names, tunings, and techniques |
| [Growls, plucks, and accents, 2026-12-17](research/2026-12-17-growls-plucks-and-accents.md) | What changed after the first listening: a growl that keeps its note, real pizzicato and staccato, a high harmonic, and shakers whose accents differ in tone |
| [Acoustic instruments under the hands, 2026-12-19](research/2026-12-19-acoustic-instrument-listening-review.md) | Listening to 31 solo voices and six sections, tracing lost notes and testing how to improve touch, resonance and the first sound |
| [Acoustic references for listening and measurement, 2026-12-19](research/2026-12-19-acoustic-reference-plan.md) | [Source inventory](research/2026-12-19-acoustic-reference-inventory.csv), permissions, gestures to record and ways to compare a model with a player |
| [Acoustic instrument coverage, 2026-12-20](research/2026-12-20-acoustic-instrument-coverage.md) | Source and playable-voice inventories, family gaps and a plan for convincing instruments without a sample-library dependency |
| [Measuring an instrument in motion, 2026-12-19](research/2026-12-19-measuring-instruments-in-motion.md) | What the review measures past the waveform, how each of the 37 voices answers six velocities, and what to measure next |
| [Playing a path through timbres, 2026-12-19](research/2026-12-19-playing-a-path-through-timbres.md) | A proposal for turning a path between sounds into a playable gesture |
| [First player test plan, 2026-12-19](research/2026-12-19-first-player-test-plan.md) | A small test with three musicians and one VoiceOver user: goals, tasks, scripts, consent, a recording sheet, and what blocks installing the test build on another Mac |
| [Can a scorecard judge a voice?, 2026-12-22](research/2026-12-22-can-a-scorecard-judge-a-voice.md) | Two failed tests of a score for acoustic voices against recordings, why real instruments scored no better, and which readings of the offline review to use instead |
| [Do the modules tell their story?, 2026-12-24](research/2026-12-24-do-modules-tell-their-story.md) | All 157 modules judged by their pictures: what each shows, what can be dragged, whether it belongs, and names to settle before 0.1 |

## Benchmarks

| Document | Purpose |
|---|---|
| [Phase 0 engine](benchmarks/p0-engine.md) | Feedback loop cost, example patch cost, live and offline stress results |
| [Phase 0 UI spikes](benchmarks/p0-ui-spikes.md) | Two GUI toolkits and a node-editor crate, measured on the reference laptop |
| [Phase 1 canvas](benchmarks/p1-canvas.md) | Our own canvas: how to measure it, and the results |
| [Phase 1 modulation](benchmarks/p1-modulation.md) | Cost of a modulated filter cutoff, and of 1 to 16 assignments on one parameter |
| [Mono engine cost after stereo, 2026-11-01](benchmarks/2026-11-01-stereo-mono.md) | The mono add chain before and after the stereo work |
| [Dynamics outputs, 2026-11-04](benchmarks/2026-11-04-dynamics-outputs.md) | Dynamics taking its outputs once per call instead of once per sample (#616) |
| [Sub-patch modes, 2026-11-09](benchmarks/2026-11-09-sub-patch-modes.md) | A select, a layer, and a stack of 8 voices against one voice |
| [Polysynth, 2026-11-15](benchmarks/2026-11-15-polysynth.md) | The 8-voice polysynth as a share of real time, shipped and with the Quietest `level` loop (NFR-PERF-01) |
| [Layered polysynth, 2026-11-16](benchmarks/2026-11-16-polysynth-large.md) | The second reference patch, a layered 8-voice synth of 96 modules and 553 module runs per block, as a share of real time (NFR-PERF-01) |
| [Browser and matrix value change, 2026-11-29](benchmarks/2026-11-29-browser-matrix-value-change.md) | One value change with the module browser over 1,000 entries and a full modulation matrix, with memory and the browser's first build (ui-layer.md, phase 3) |
| [Per-sample costs, 2026-12-03](benchmarks/2026-12-03-engine-per-sample-costs.md) | The cheaper logarithmic mapping on modulated parameters, holding a finite result, and the typed state keys (#387, #634, #452) |
| [Local test run, 2026-12-15](benchmarks/2026-12-15-local-test-run.md) | A full test run before and after optimising the UI and third-party crates in test builds, with build times and queue waits |

## How to read requirement IDs

Each requirement has an ID such as `FR-GRAPH-03` or `NFR-RT-01`.

- `FR` means functional requirement. `NFR` means non-functional requirement.
- The middle part is the area (for example `GRAPH`, `UI`, `WAM`).
- IDs are stable. If a requirement is dropped, mark it **Withdrawn** instead of reusing the ID. This keeps links from issues and commits valid.

Priorities use MoSCoW:

- **Must**: the phase fails without it.
- **Should**: important, but the phase can ship without it.
- **Could**: nice to have if time allows.
- **Won't (now)**: explicitly out of scope for this version.
