# LoomDSP Documentation

This folder holds the guides, product requirements, and architecture decisions for LoomDSP.

LoomDSP is in early alpha. See the [roadmap](product/roadmap.md) for the current phases and planned work.

## Guides

| Document | For | Purpose |
|---|---|---|
| [Getting started](guide/getting-started.md) | Musicians and testers | Run the desktop app, play a patch, and patch while it plays |
| [Architecture](dev/architecture.md) | Developers | How the crates, threads, compiler, and canvas fit together, and where to start |
| [Looking at one module](dev/module-view.md) | Developers | Open one module alone, or draw all its states in one picture |
| [Commands](dev/commands.md) | Developers and agents | Every command for checks, tests, reference files, reports, and the app |
| [Reading code](dev/reading-code.md) | Developers and agents | Find, outline, then read only the lines you need, with ast-grep |
| [Contributing](../CONTRIBUTING.md) | Developers | Build, test, hooks, CI, and pull requests |
| [Module help pages](modules/README.md) | Everyone | One page per built-in module: ports, parameters, ranges, and notes |
| [Learn](learn/README.md) | Everyone | The theory behind LoomDSP: phase, cycles, triggers, and why things work the way they do |

## Kinds of documents

Each kind of document has one job, so readers know what to trust and writers know where things go.

| Kind | Where | Holds | Changes |
|---|---|---|---|
| **Decision (ADR)** | [`adr/`](adr/README.md) | One decision: context, options, the choice, consequences. | Frozen once accepted. A changed decision gets a new ADR that [refines or supersedes](adr/README.md#when-a-new-adr-changes-an-old-one) the old one. |
| **Specification** | [`design/`](design/README.md) | How a feature works: behaviour, rules, acceptance criteria, out of scope, open points. | Written before the code ([spec first](design/README.md#spec-first)). Living: updated with the code it describes. |
| **Product** | [`product/`](product/vision.md) | Vision, personas and use cases, requirements, roadmap, open questions. | Living. |
| **Guide** | `guide/`, `dev/` | How to use LoomDSP, or how to work on it. | Living. |
| **Explainer** | [`learn/`](learn/README.md) | The theory behind a feature: what the signal is, why the obvious approach fails, how other modular systems do it. | Living: updated with the behaviour it explains. |
| **Benchmark** | [`benchmarks/`](benchmarks/) | Measurements on a stated machine and date. | Add new results; keep old ones for comparison. |
| **Research** | [`research/`](research/2026-10-prior-art-survey.md) | What we learned from other products and sources, on a stated date. Non-normative: evidence, not decisions. | Frozen. Write a new snapshot instead of updating an old one. |

Why decisions are kept apart from specifications: a decision record explains *why* the code is the way it is, and stays useful only if it does not move. Details such as ports, parameters, and examples change as features are built. Keeping them in an ADR would mean either editing a "frozen" record or writing a new ADR for every small change.

## Product

| Document | Purpose |
|---|---|
| [Vision](product/vision.md) | Why LoomDSP exists, goals, non-goals, and success measures |
| [Personas and use cases](product/personas-and-use-cases.md) | Who we build for and what they need to do |
| [Functional requirements](product/requirements.md) | What the system must do, with IDs and priorities |
| [Non-functional requirements](product/non-functional-requirements.md) | Performance, real-time safety, portability, quality |
| [Roadmap](product/roadmap.md) | Phases, scope per phase, and exit criteria |
| [Open questions](product/open-questions.md) | Unresolved decisions and known risks |
| [Module catalogue](product/module-catalogue.md) | Every planned module type, trait, and role, with stable IDs, phases, and requirements |
| [Theory catalogue](product/theory-catalogue.md) | The music theory modules share in `loom-theory`, with stable IDs, from built to idea |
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
| [Wavetable aliasing, 2026-12-04](research/2026-12-wavetable-aliasing.md) | Aliasing and the loss in the top band, measured for each level spacing and length, behind ADR-0065 |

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
