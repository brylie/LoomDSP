# Review and process skills

A skill is a short set of instructions an agent loads for one kind of work. This page lists the skills we plan, so none is forgotten, and the rules for adding them.

- A **review skill** is a checklist for reviewing a change from one point of view.
- A **process skill** reminds an agent when to use one of our working tools, and how.

## Where skills live

Each skill is a folder in `.agents/skills/<name>/`, with its instructions in `SKILL.md`. `.claude/skills/<name>` is a relative symbolic link to that folder, so Claude Code finds it too:

```sh
git mv .claude/skills/NAME .agents/skills/NAME   # or create .agents/skills/NAME
ln -s ../../.agents/skills/NAME .claude/skills/NAME
```

*Why:* other coding agents may use the skills as well as Claude Code. So a skill is written for any agent. The parts only Claude Code can use, such as slash commands, Foundry, and its sub-agents, go under a heading "In Claude Code", so another agent can skip them. Both folders are the same depth, so a link inside a skill (`../../../docs/...`) works from either path. A script inside a skill is run by its `.agents/skills/` path.

The vendored `rust-skills` is a third-party skill: the formatting, spelling, and ADR checks skip it. Every other skill is ours and is checked.

## Rules for every skill

- **Short, and it points to the docs.** A skill is about a page: a checklist and links. The rules themselves live in the specs, explainers, and CONTRIBUTING.md. A skill never copies a rule out of them. *Why:* a copied rule goes stale the day the doc changes.
- **It runs only when it applies.** A review skill names the paths that trigger it, and says "out of scope" for any other change. A process skill names the moments it is for. *Why:* a skill with nothing to do still costs time and tokens.
- **A review skill starts by gating nothing.** In Claude Code, the Foundry oversight agent runs it through `foundry:reviewer` and records its verdict under its own perspective name. Foundry shows an extra perspective but does not count it toward approval. Only after it has proved useful over several batches may the maintainer add it to the `reviewers` setting, which makes it required.
- **One at a time.** Add the next skill only after the one before has proved itself. *Why:* each skill's first runs show what its checklist misses, and that lesson shapes the next one.
- **Clean room** ([ADR-0018](../adr/0018-clean-room-module-development.md)). No skill asks anyone to read another audio project's source code. Skills are committed to the repository, so they hold no private notes.
- **The same output for reviews.** A verdict of ready, revise, or rethink, then numbered findings, each with `path:line`, a severity, and the concrete failure.

## Review skills

The skills already in use are `practitioner-review`, `review-architecture`, `review-ci`, `review-dsp`, `review-modules` (a design audit of the module collection), `review-tests`, `speed-up-tests`, and `ux-review`. The table lists the review skills still to come, and review-dsp, the first of them.

| Skill | Status | Triggers on |
|---|---|---|
| [DSP and real-time](#dsp-and-real-time) | Drafted | `crates/kudelma-dsp`, `crates/kudelma-rt`, module `process` code, the engine, patches that form a signal path |
| [Acoustic analysis and physical modelling](#acoustic-analysis-and-physical-modelling) | Planned | `crates/kudelma-lab`, `crates/kudelma-analysis`, the instruments, the acoustic review |
| [Design paradigm](#design-paradigm) | Planned | The UI crates and the style tokens |
| [Musical patches and music theory](#musical-patches-and-music-theory) | Planned | Example patches, `crates/kudelma-theory`, the theory modules |
| [Clean room and licences](#clean-room-and-licences) | Planned | Every pull request |

### DSP and real-time

- **Status:** Drafted: [`.agents/skills/review-dsp/SKILL.md`](../../.agents/skills/review-dsp/SKILL.md). In Claude Code it runs as the extra Foundry perspective `dsp`.
- **Scope:** whether the signal is right and safe on the audio thread. Fit with published theory, aliasing, numeric range and non-finite values, smoothing and glide, block-size invariance, determinism, the real-time rules, state handover, portability, tests that catch a named mutation, and departures from usual DSP practice, and whether the change's claims in its docs hold.
- **Triggers on:** `crates/kudelma-dsp`, `crates/kudelma-rt`, `process`, `tick`, `reset`, `copy_state_from`, and `param_glide` code in `crates/kudelma-modules`, the engine and compiler in `crates/kudelma-core`, and example and built-in patches that form a signal path.
- **Points to:** [Rules for audio code](../../CONTRIBUTING.md#rules-for-audio-code), [Adding a module](../../CONTRIBUTING.md#adding-a-module), [DSP algorithms](../design/dsp-algorithms.md), [module test harness](../design/module-test-harness.md), [live patching](../design/live-patching.md), [explainers](../learn/README.md).

### Acoustic analysis and physical modelling

- **Status:** Planned.
- **Scope:** whether a measurement can be trusted, and whether a model of a real instrument is tested and credited. Units and sample rates are stated and converted once. A missing or unreadable recording fails loudly, never as a silent zero. Tests would fail on a plausible mutation of the model or the measurement. Every reference recording is openly licensed, credited, and recorded with its terms.
- **Triggers on:** `crates/kudelma-lab`, `crates/kudelma-analysis`, the instruments (`crates/kudelma-modules/src/acoustic` and their algorithms in `crates/kudelma-dsp`), and [`docs/dev/acoustic-review.md`](acoustic-review.md). The DSP review still runs on the algorithms; this one adds the measurement and the recordings.
- **Points to:** [acoustic review](acoustic-review.md), [instrument lab](../design/instrument-lab.md), [physical instruments](../design/physical-instruments.md), the [instrument catalogue](../product/instrument-catalogue.md).

### Design paradigm

- **Status:** Planned.
- **Scope:** whether a change to the app follows Kudelma's own design paradigm. Calm controls with shared measures. A switch for on and off, a two-way box for two equal names, a select list for three or more. Sunk wells for what you read, raised controls for what you touch. Pinned badges. Style tokens, never a literal colour or size. And flow first: what the player sees at a glance beats what they must read. It reads the code and the tokens.
- **Triggers on:** `crates/kudelma-ui`, `crates/kudelma-ui-core`, `crates/kudelma-style`, `crates/kudelma-canvas`, `crates/kudelma-app`, and `docs/design/style-tokens.json`.
- **Points to:** [visual system](../design/visual-system.md), [UI layer](../design/ui-layer.md), [module faces](../design/module-faces.md), [panel widgets](../design/panel-widgets.md), [ADR-0093](../adr/0093-controls-share-one-set-of-measures.md).
- **Beside `ux-review`:** the `ux-review` skill runs the app and judges what a user meets. This one checks a change against the paradigm's rules. Each links to the other, and neither repeats the other's checks.

### Musical patches and music theory

- **Status:** Planned.
- **Scope:** whether example patches play themselves and sound musical, and whether the theory is right. A patch is built from modules in the [module catalogue](../product/module-catalogue.md). It renders the same twice, it starts and keeps playing with no input, and it has a reference render. Scales, chords, voicings, and Melody Chain presets match their theory and cite it.
- **Triggers on:** `patch-library/patches`, `crates/kudelma-theory`, and the theory modules in `crates/kudelma-modules/src/note` and `crates/kudelma-modules/src/pitch`, and the Melody Chain module.
- **Points to:** [patch library](../design/patch-library.md), [theory catalogue](../product/theory-catalogue.md), [scale and tuning](../design/scale-and-tuning.md), the explainers on [chords and voicings](../learn/chords-and-voicings.md) and [Markov chains](../learn/markov-chains.md).

### Clean room and licences

- **Status:** Planned.
- **Scope:** no names, layouts, parameter sets, presets, or text copied from another product. Every new dependency is permissive and passes `deny.toml`. Every reference recording and every audio file in a patch has open terms and a credit. It is cheap: a read of the diff and its pull request text.
- **Triggers on:** every pull request.
- **Points to:** [ADR-0018](../adr/0018-clean-room-module-development.md), [ADR-0006](../adr/0006-dependency-and-licence-policy.md), [prior art rules](../../AGENTS.md#prior-art), [patch licences](../learn/patch-licences.md).

## Process skills

| Skill | Status | For |
|---|---|---|
| [Devtel](#devtel) | Drafted | Claims about time, process changes, new checks, retros |

### Devtel

- **Status:** Drafted: [`.agents/skills/devtel/SKILL.md`](../../.agents/skills/devtel/SKILL.md).
- **Scope:** using [development telemetry](devtel.md) to measure rather than guess. It says when to reach for devtel: before claiming that something is slow or fast, when weighing a process change, when adding a check, hook, or CI step (measure before and after), and in a retro. It maps each question to the command or view that answers it: where a session's time went, which checks ran again on an unchanged tree, test queue waits, CI time per branch, and the cost of tool calls and tokens. It gives ready-made queries for the common questions, each tested against a real store.
- **Privacy:** everything stays on the machine; only `mise run devtel-ci-import` calls GitHub, and only when run. Raw transcripts and private paths never go into a pull request or an issue.
- **Reports:** key numbers first, then actions, then details on demand. No money figures.
- **Points to:** [devtel](devtel.md), [ADR-0048](../adr/0048-local-development-telemetry-in-files.md), [check reuse](check-reuse.md), [test runs](test-runs.md), and the `mise run devtel*` tasks in [commands](commands.md).
