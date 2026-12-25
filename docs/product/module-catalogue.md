# Module Catalogue

The module catalogue lists every kind of module Kudelma plans to have, in our own words. It is the plan for the module library: what to build, in which phase, and for which requirement. It also lists the shared **traits** that many modules use, and the **roles** that let parts of an abstraction be swapped.

Status: **Draft** (2026-10-17). Open for discussion.

- **Decision behind it:** [ADR-0017](../adr/0017-primitives-traits-and-abstractions.md) (primitives, traits, and open abstractions).
- **How it was written:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean-room development).
- **The theory the modules share:** the [theory catalogue](theory-catalogue.md), held in `kudelma-theory` ([ADR-0067](../adr/0067-music-theory-lives-in-loom-theory.md)).
- **Evidence it rests on:** the [prior-art survey](../research/2026-10-prior-art-survey.md), a dated snapshot of 15 other environments. The [VCV collections survey](../research/2026-11-vcv-collections-survey.md) of 2026-11-28 checked the catalogue against eleven more collections. The sentences marked "Proposed" and the entries with the status Idea come from that survey's gap list, from a check against other environments' kinds of module, and from the [living systems brainstorm](../research/2026-11-living-systems-brainstorm.md).

## How to read it

Each entry is a **module type**, not a module ID. A type says what a module does. A built module has an ID such as `core.osc.sine`. IDs never change after the first release (AGENTS.md, hard rule 5); before it, a rename that improves the design is allowed.

- One type can be built as more than one module. For example, the Oscillator type is built today as `core.osc.sine`, `core.osc.saw`, `core.osc.pulse`, and `core.osc.triangle`. A cheap special-purpose module is often worth keeping next to a general one.
- **A built module's ID prefix is its category's slug,** from the table in [Module IDs and categories](../design/port-and-parameter-text.md#module-ids-and-categories). A job becomes a category once this catalogue holds three entries for it, so a new module finds its prefix there (ADR-0075).
- **Catalogue IDs** look like `MT-FILTER-02` (MT for "module type"). They are stable, like requirement IDs: if an entry is dropped, mark it **Withdrawn** instead of reusing the ID. Issues say "Implements MT-FILTER-02", so the link survives renames.
- **Primitive** entries are modules with one job. **Abstraction** entries are open patches made from primitives (FR-LIB-24): they work as one module, and you can open and change them.
- **Traits** are shared options, listed by name. They are defined in [Traits](#traits).
- **Phase** follows the use case the type unblocks: M1 for the subtractive tutorial (UC1), M2 for sub-patches and polyphony, M3 for panels and live play (UC2, UC3), self-arranging sets, sequencing chords and note clips (UC8, UC10), and the rest of the catalogue, M3.5 for studio processing (pitch, spectral, convolution, and dynamics), and M4 for sharing and OSC. A phase is not a design: before a module is built, its behaviour is agreed ([Ready to build](../design/README.md#ready-to-build)) and its tile is designed ([checklist](../design/visual-system.md#checklist-for-a-new-module)).
- **Req.** links to the requirement that covers the type, or says **New** when no requirement covers it yet.
- **Status** is **Built** (with its module IDs), **Built in part** (some of the described behaviour is built; the status names what is missing), **Specified** (in a design specification), **Planned**, or **Idea**. An idea is named and described but not yet designed, and nothing is promised, even though it has a phase. It becomes Planned when backlog refinement has settled its design.
- **Proposed:** a sentence that starts with "Proposed:" is a suggested addition to an entry. It is not specified and not built, and it does not change the entry's status. Backlog refinement decides whether it stays.

Why types and not modules: a plan written as module IDs would fix names and port lists before anyone designs them. A type fixes only the job, so the design stays open until its specification is written.

## Changing the catalogue

- Add or change an entry in a pull request, in its category's file below, in the same style: a plain name and one sentence on what the module does. Each category has its own file, so two pull requests that add modules to different categories change different files.
- Write descriptions from first principles. Do not copy or paraphrase another product's documentation (ADR-0018).
- Before adding a type, check whether an existing type, a trait, or an abstraction already covers it. The merge rule is in [ADR-0017](../adr/0017-primitives-traits-and-abstractions.md#decision).
- A primitive does its job once. Where a player wants the job several times, they place more modules, or the catalogue lists an abstraction. A module holds several parts only where they work together in a way copies cannot easily give, and its entry says why; a multi-lane module is added beside the one-lane primitive, never in place of it ([ADR-0081](../adr/0081-a-module-does-its-job-once.md)).
- When a type is built, update its status with the module IDs.

## Categories

The module types, one file per category.

- [Time, transport, and phase](module-catalogue/time-transport-and-phase.md)
- [Sound sources](module-catalogue/sound-sources.md)
- [Samples, buffers, and loops](module-catalogue/samples-buffers-and-loops.md)
- [Filters](module-catalogue/filters.md)
- [Shapers and distortion](module-catalogue/shapers-and-distortion.md)
- [Level, mixing, and routing](module-catalogue/level-mixing-and-routing.md)
- [Voices](module-catalogue/voices.md)
- [Envelopes and modulation sources](module-catalogue/envelopes-and-modulation-sources.md)
- [Randomness](module-catalogue/randomness.md)
- [Math and logic](module-catalogue/math-and-logic.md)
- [Gates and rhythm](module-catalogue/gates-and-rhythm.md)
- [Pitch and scale](module-catalogue/pitch-and-scale.md)
- [Sequencers and generators](module-catalogue/sequencers-and-generators.md)
- [Note effects](module-catalogue/note-effects.md)
- [Time effects](module-catalogue/time-effects.md)
- [Dynamics, EQ, and spectral](module-catalogue/dynamics-eq-and-spectral.md)
- [Displays and controls](module-catalogue/displays-and-controls.md)
- [Structure, arrangement, and state](module-catalogue/structure-arrangement-and-state.md)
- [Physical systems](module-catalogue/physical-systems.md)
- [Acoustic instruments](module-catalogue/acoustic-instruments.md)
- [Fields and patterns](module-catalogue/fields-and-patterns.md)
- [Living things](module-catalogue/living-things.md)
- [Geometry](module-catalogue/geometry.md)
- [Numbers](module-catalogue/numbers.md)
- [Input and output](module-catalogue/input-and-output.md)

---

## Traits

A trait is a set of parameters and behaviour defined once in the module SDK and declared by any module that needs it (FR-SDK-07). Users learn a trait once, and it looks and behaves the same on every module.

Why traits: many module types differ only in an option that many other types also have, such as "synced to the bar or free". Building that option once keeps the library small and the controls consistent, and it means a fix or an improvement reaches every module at once.

| ID | Trait | What it adds |
|---|---|---|
| TR-01 | Shape source | A choice of wave shape: the basic shapes, a blend of them, a wavetable, or a drawn curve. A drawn curve on an LFO is a Curve reader (MT-MOD-02) that reads the LFO's phase. Proposed: window shapes, for grains and fades, and a drawn curve on the Oscillator, which needs it made into a band-limited table first. |
| TR-02 | Timebase | How rate or time is set: in hertz or seconds, in musical divisions locked to the transport, or by an external phase input. |
| TR-03 | Retrigger | What restarts the module: nothing (free running), each new note, a gate, or the transport. |
| TR-04 | Spread | A different value of any chosen parameter for each copy in a stack, each voice, or each side of a stereo pair. |
| TR-05 | Character | A choice of response model, such as clean, analog-style, tape-style, or slow and lagging. |
| TR-06 | Quality | How clean the module's sound is, traded against CPU: a better read between samples, or oversampling. Two levels, Standard and High; Standard is the default and no level adds latency ([ADR-0074](../adr/0074-quality-standard-is-todays-sound.md), [DSP algorithms, Quality](../design/dsp-algorithms.md#quality)). |
| TR-07 | Seed | A stored random seed, so random results repeat when the patch loads (NFR-SND-04). |
| TR-08 | Scale awareness | Follows the patch-wide scale and tuning (MT-PITCH-03) unless overridden. |
| TR-09 | Sidechain | A second input that drives detection instead of the main input. |
| TR-10 | Mix and output | Dry and wet balance and output level, with an equal-loudness option. |
| TR-11 | Smoothing | Glides between output values, so changes do not step or click. |

### Proposed traits

Shared parts seen in several of the ideas above. A proposed trait has no ID. It becomes a trait above when three built or specified modules share it, so its shape is known before it is fixed.

| Proposed trait | What it adds | Seen in |
|---|---|---|
| Push | An input that disturbs the state: a kick, a drop, a gust. | Driven oscillator, Ripple surface, Mass chain, Flock |
| Energy | One main control from calm to wild. Where a system has several real controls, they stay visible. | Iterated map, Driven oscillator, Bounce |
| Reading point | Where in a field the outputs read from, as X and Y inputs. | Drifting Cells, Pattern field, Ripple surface, Reaction field |
| Coupling | How strongly the parts pull on each other. | Coupled phases, Flock, Cell network, Voices that lean |
| Damping | How fast it settles after a push. | Spring, Mass chain, Bounce |
| Count | How many bodies, cells, or walkers, up to a fixed limit. | Flock, Orbits, Cell network, Trail walkers |
| Look | The output is settled only when a trigger asks. | The box, Settling phrase, the jump mode proposed for Pitch quantiser; Sample and hold already works this way |
| Trail | What is used grows stronger, and what is left alone fades. | Trail walkers, Cell network, Tiring |
| Copy with error | Each copy differs a little from its source. | Letter strands, Division, Evolving melody |
| Seek | It moves toward more of something on an input. | Seeker, Forager, Regulator, Clock to phase with looseness |

## Roles

A role is a contract: a set of port names and core parameter names that a module or sub-patch promises to have (ADR-0017). A slot in an abstraction accepts anything that fills its role, so the user can swap it and keep the cables and the main settings. Role names and versions are settled (OQ-20, [sub-patches](../design/sub-patches.md#roles)): a role is `core.role.<name>@<version>`, and each port and parameter is required or optional. A part fits a role when it has every required port and parameter, of the role's kind. Optional ones carry across when both parts have them.

| Role | Inputs | Outputs | Core parameters | Declared on |
|---|---|---|---|---|
| Sound source `core.role.source` | `pitch` (pitch, optional), `phase` (phase, optional), `phase_mod` (modulation, optional) | `out` (audio) | `tune` (st, optional), `octave` (oct, whole, optional) | Sine, Saw, Pulse, Triangle, Noise. Later: Buffer reader, Grain engine, String model |
| Filter `core.role.filter` | `in` (audio), `cutoff` (pitch, optional) | `out` (audio) | `cutoff` (Hz), `resonance` (optional), `drive` (optional) | Multimode Filter, One-pole, Ladder. Later: Comb filter, Formant filter |
| Wave Shaper `core.role.shaper` | `in` (audio) | `out` (audio) | `drive`, `mix` (optional) | Wave Shaper, Drive |
| Envelope `core.role.envelope` | `gate` (gate) | `out` (modulation) | `attack` (s), `release` (s), `decay` (s, optional), `sustain` (optional) | Envelope. The Segment envelope and the Function generator do not take it: they have no `attack` and `release` |
| Modulator `core.role.modulator` | none | `out` (modulation) | `rate` (Hz, optional) | LFO, Curve |
| Effect `core.role.effect` | `in` (audio) | `out` (audio) | `mix` (optional) | Delay line, All-pass, Dynamics, EQ, Bit Reducer, Reverb, Drive, Ring Modulator. Later: Modulated delay |
| Voice `core.role.voice` | `pitch` (pitch), `gate` (gate), `velocity` (modulation, optional) | `out` (audio) | `level` (optional) | User sub-patches. Later: Synth voice, Drum voice, Sampler |

Sound source takes a pitch, a phase that replaces the source's own, and a `phase_mod` that moves where the wave is read: an oscillator plays at its pitch with no phase cable, any phase can drive it, and `phase_mod` adds to whichever phase it reads ([oscillators](../design/oscillators.md)). All three are optional, because Noise has none of them. Voice takes the per-voice signals of ADR-0038 in place of a "note in". Most core parameters are optional because the built-in modules do not all have them, and every one has a built-in part behind it. Modulator has no inputs, so only a module that moves with nothing patched fills it: Random, which moves on a trigger, does not ([sub-patches](../design/sub-patches.md#roles)).

A user's own sub-patch can declare a role and then fill any matching slot (FR-ENCAP-09).

---

## Summary

<!-- catalogue-summary start: written by `sh scripts/catalogue-summary.sh fix` -->
| Phase | Types | Of which new (no requirement yet) |
|---|---|---|
| M0 | 3 | 0 |
| M1 | 35 | 0 |
| M2 | 21 | 1 |
| M3 | 155 | 109 |
| M3.5 | 24 | 14 |
| M4 | 28 | 4 |
| **Total** | **266** | **128** |

63 of the types are ideas.
Plus 11 traits and 7 initial roles. The 10 proposed traits are not counted.
<!-- catalogue-summary end -->
