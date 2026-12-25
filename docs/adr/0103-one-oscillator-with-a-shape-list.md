# ADR-0103: One Oscillator with a Shape list

- **Status:** Accepted
- **Date:** 2026-12-24
- **Related requirements:** FR-LIB-01, FR-LIB-11
- **Supersedes:** [ADR-0017](0017-primitives-traits-and-abstractions.md) in part: "`loom.osc.sine` and `loom.osc.saw` are both built forms of one Oscillator type." The four basic shapes are no longer modules of their own. Everything else in it still holds.
- **Specification:** [Oscillators, Shapes](../design/oscillators.md#shapes)
- **Decided by:** Brylie, 2026-12-24.

## Context

Sine, Triangle, Saw, and Pulse have the same four inputs, the same output, and the same Tune and Octave. Only the wave differs, and Pulse adds Width. To try another wave, a player swaps the module, and cannot do that while a note plays. The LFO already has its shapes in one list.

## Options considered

1. **Keep four modules.** No work, and each ID says its wave. The browser shows four rows for one idea.
2. **One Oscillator with a Shape list.** One row, and the wave can change in a patch, from a front panel, or while a note plays.
3. **One Oscillator that takes in Wavetable too.** One module for every pitched wave. But Wavetable has a table to load and a Position knob, so the tile would change size with the shape.

## Decision

Option 2. `core.osc.oscillator` has a `shape` list: Sine, Triangle, Saw, Pulse. Sine is the first and the default, as in the LFO. A change of shape fades, so it does not click.

Wavetable, Additive, Noise, and Sweep stay apart, because each has controls of its own.

## Consequences

- The four IDs `core.osc.sine`, `core.osc.triangle`, `core.osc.saw`, and `core.osc.pulse` go. A patch names the Oscillator and its Shape.
- Each shape sounds the same as the module it replaces, bit for bit.
- One knob, Width, hides on three of the four shapes.
- A Sound source slot offers one Oscillator in place of four parts.
- Only one wave is worked out while no fade runs, so an oscillator costs what it cost before.

## Prior art

One oscillator with a choice of basic waves is the usual form in subtractive synthesis, in hardware and in textbooks. The [LFO](../design/p1-modules.md#lfo-mt-mod-01) here has worked this way from the start.
