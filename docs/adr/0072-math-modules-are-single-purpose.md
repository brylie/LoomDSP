# ADR-0072: Math modules are single-purpose

- **Status:** Accepted
- **Date:** 2026-12-06
- **Related requirements:** FR-LIB-05, FR-MOD-09
- **Specification:** [M1 modules](../design/p1-modules.md), Arithmetic and Scale; [control ranges](../design/control-ranges.md); [module faces](../design/module-faces.md), the number line
- **Builds on:** [ADR-0014](0014-modulation-without-cables.md) (modulation assignments, each with its own depth)

## Context

Add had an Offset parameter, so its output was `a + b + offset`. Multiply had a Gain parameter, so its output was `a × b × gain`. Three other places already did the same jobs:

- **Every parameter has a depth.** A modulation assignment (ADR-0014) scales its source by a depth from -1 to 1 before it reaches the parameter. That is an attenuverter on every parameter, with no module in between.
- **Scale is the attenuverter as a module.** `loom.level.scale` multiplies a signal by a factor and adds an offset. A signal that must be scaled before a cable input goes through it.
- **Amplifier is loudness.** `loom.level.amp` multiplies audio by a level, with a gain shown in decibels and a choice of response.

So Multiply's gain was a third way to scale a signal, and Add's offset a second way to offset one. It led the example patches to use Multiply for loudness, against Multiply's own help text ("To control loudness, use Amplifier"), and to hide a depth inside an arithmetic module, where a reader of the patch does not look for it. Scale's factor stopped at -1 to 1, so a patch that needed a factor of 4 had no other home for it.

## Options considered

1. **Keep the gain and the offset.** Nothing breaks. Three ways stay to do one job, and patches keep reaching for the arithmetic module.
2. **An attenuverter knob on every input jack.** Each input gets its own depth. But an assignment already gives every parameter a depth, so a second one would stack with it, and two controls would do one job on the same input.
3. **Single-purpose arithmetic.** Add and Multiply do only their arithmetic. Scale takes every fixed scale and offset, with a factor wide enough for the values patches use, and the control ranges a fine depth needs. Amplifier takes loudness. Assignments keep each parameter's depth.

## Decision

Option 3.

- **Add** outputs `a + b`, **Subtract** `a − b`, **Multiply** `a × b`, and **Divide** `a ÷ b`. None of them has a parameter. Divide's guard near zero stays: it keeps infinity off the cable, and scales nothing.
- **Scale** is where a fixed scale or offset lives. Its factor goes from -10 to 10. The factor and the offset each offer one list of control ranges, from -0.01 to 0.01 up to 0 to 10, and both start on -1 to 1.
- **Amplifier** is where loudness lives.
- **A modulation assignment's depth** is each parameter's attenuverter. No input jack gets a knob of its own.

Decided by Brylie, with the navigator session, on 2026-12-06.

## Prior art

Modular synthesizers keep arithmetic and scaling apart. A mixer or a ring modulator does its sum or product, and a separate attenuator or attenuverter scales a signal. VCV Rack and Bitwig Grid follow the same split. We follow it for the same reason: each module says what it does, so a patch reads as a chain of jobs.

## Consequences

- **Breaking.** Multiply's `gain` and Add's `offset` are gone, so a patch that sets either one no longer loads. Every patch, test, and help page in the repository moves in the same change: a Multiply with a gain becomes a Scale (or a Multiply then a Scale, when both inputs are cabled), or an Amplifier when it sets loudness; an Add with an offset becomes a Scale. The patch format stays at version 1, with no alias (AGENTS.md, Project stage).
- Scale's factor is wider, so an existing Scale keeps its value and its default range of -1 to 1, and only its knob can now reach further.
- **Breaking.** Scale's offset now starts on -1 to 1, where its knob, an assignment, and MIDI used to span -10 to 10. So the depth of an existing assignment, and the span of a MIDI mapping, on a Scale's offset shrink by ten, and modulation is limited to -1 to 1 until the player picks a wider range (control-ranges.md, rules 4 and 5). No patch in the repository has either.
- A depth that a source sets live (an LFO times a macro) takes a Multiply and then a Scale: two tiles where one took a knob.
- Add, Subtract, Multiply, and Divide stay small tiles. Add and Subtract show their number line only, and Multiply shows its ports only.
