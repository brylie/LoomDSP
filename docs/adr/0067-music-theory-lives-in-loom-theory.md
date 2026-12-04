# ADR-0067: Music theory lives in `loom-theory`

- **Status:** Accepted
- **Date:** 2026-12-04
- **Related requirements:** FR-LIB-29, FR-SDK-06, NFR-PORT-02
- **Related decisions:** [ADR-0006](0006-dependency-and-licence-policy.md) (dependency and licence policy), [ADR-0007](0007-polymorphic-signal-model.md) (the pitch scale), [ADR-0018](0018-clean-room-module-development.md) (clean room), [ADR-0033](0033-one-scale-and-tuning-per-patch.md) (one scale and tuning per patch), [ADR-0035](0035-pure-dsp-algorithms-in-loom-dsp.md) (pure DSP algorithms in `loom-dsp`)
- **Specification:** [Scale and tuning](../design/scale-and-tuning.md). The [theory catalogue](../product/theory-catalogue.md) lists what the crate can grow into.
- **Issue:** [#309](https://github.com/brylie/LoomDSP/issues/309)

## Context

M3 brings modules that think in notes, not only in signals: the Scale and tuning module, the pitch quantiser, the sequencer's pitch lanes, and Chord. They share the same theory. A tuning divides a period into classes; a scale picks some of them; a step of a scale has a pitch; a chord is built from a root and a shape, then inverted and voiced. Later modules want more: voice leading, counterpoint, harmony, metre, and note names.

That theory is not signal processing. It works on classes, sets, and tables, and most of it runs on the control thread. If each module holds its own copy, the quantiser and Chord can disagree on what step 3 of a scale is. If it sits in `loom-core` or `loom-modules`, nobody outside the engine can use it, and a sibling app such as a piano roll or a notation tool would have to take the whole engine to read a chord symbol.

## Options considered

1. **Beside each module in `loom-modules`.** No new crate. The same theory is written several times, and nothing makes the copies agree.
2. **In `loom-dsp`.** It already has the purity rules. But its scope is per-sample algorithms with state and `tick` (ADR-0035), and theory is neither. A user who wants chords would take filters with them.
3. **In `loom-core`.** One copy for the engine, but it is tied to the engine's types and its breaking changes, so nobody else can use it.
4. **A new crate, `loom-theory`, with no dependencies.** One copy with its own tests against the theory, usable alone. Costs one more crate and its checks.

## Decision

Option 4 (Brylie, 2026-12-04). Music theory lives in `crates/loom-theory`, and modules stay thin wrappers over it in `loom-modules`.

- **Scope:** tunings, scales, intervals, chords with their inversions and voicings, harmony, voice leading, counterpoint, melody transforms, metre, and note names. The [theory catalogue](../product/theory-catalogue.md) lists each capability with a stable `TH-` ID.
- **Built now:** tunings and scales, which the Scale and tuning module needs first. Each later part comes with the first module that needs it: the quantiser's nearest step, the Scala file reader, note names, Chord's resolution, its inversions and voicings, and voice leading. Counterpoint and the rest wait for a module.
- **Not in it:** Euclidean rhythms stay in `loom-dsp`, where they are built (ADR-0035). Ports, parameters, panels, smoothing, and the patch's scale carrier stay in the modules and the engine. The words a player reads, such as a tuning's name in a list, belong to the module that shows them.
- **Pitch in LoomDSP's units.** A tuning gives pitch in the units of ADR-0007, 0.1 per octave, because the scale and tuning specification defines a note's pitch that way. The conversions between pitch and frequency stay in `loom-core`. When `loom-core` first depends on `loom-theory`, a test there checks that the two agree.
- **The same rules as `loom-dsp`.** No dependency that reaches users, and none in the workspace. No `unsafe`, panics, printing, locks, threads, files, clocks, environment, or random hashing, enforced by the same lints, `clippy.toml`, and tests. It is portable: it builds for WebAssembly, and `mise run portable` checks its source (hard rule 6). It uses `std`.
- **Fixed-size values.** A tuning holds at most 64 classes and a set at most 8 scales, as the specification limits them, so each is a plain `Copy` value. A host builds one on its control thread and moves it to its audio thread. Reading one never allocates, and a test checks it.
- **Deterministic** for the same build on the same target, as ADR-0035 says for `loom-dsp`.
- **Clean room.** Each part comes from textbooks, papers, or standards, which its documentation cites (ADR-0018), and has direct tests against its theory. No other product's scale list, chord list, or behaviour is copied.
- **No publishing yet.** It is a candidate for FR-SDK-06, published when its API is stable.

## Consequences

- **One answer for every module.** The quantiser, the sequencer, and Chord read a scale step the same way, from one tested function.
- **A sibling app can use the theory alone,** without the engine.
- **One more crate to know.** CONTRIBUTING.md and the architecture page say where theory goes, and the checks on portable crates (`mise run portable`, `mise run wasm`) cover it.
- **A capability with no module stays an idea.** The catalogue can list far more than is built, and nothing on it is promised.
