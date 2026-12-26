# ADR-0109: One Constant for a number or a level

- **Status:** Accepted
- **Date:** 2026-12-25
- **Related requirements:** FR-LIB-05, FR-LIB-11
- **Related decisions:** [ADR-0076](0076-level-names-saved-values-and-parameter-jacks.md) names Level Constant as an example of a value saved in dB. Its rule still holds, and Constant's `level` follows it. [ADR-0094](0094-a-plain-value-may-be-played-and-modulated.md) (a plain value may be played and modulated).
- **Specification:** [M1 modules, Constant family](../design/p1-modules.md#constant-family-mt-level-01)
- **Decided by:** Brylie, 2026-12-24.

## Context

Constant holds a plain number. Level Constant holds a level in decibels. They were two modules because a parameter's range and unit are fixed, and because a small tile for each seemed clearer than one tile whose control changes meaning.

A player looks for one Constant and finds two. The tile shows the unit in its value, "-6.0 dB", so one tile can say what its number means.

## Options considered

1. **Keep two modules.** No work. The browser shows two rows for one idea, and to change the unit a player swaps the module.
2. **One Constant with a unit, and one parameter whose range and unit change with it.** One number to save. But modulation, a MIDI mapping, or a hand-written file could then hold a number meant for the other unit.
3. **One Constant with a unit, and a parameter for each unit.** Only the one in use shows. Each keeps its own range, unit, and number.

## Decision

Option 3. `core.math.constant` has a `unit` choice, Number or Decibels, and the parameters `value` and `level`. Number is the default. A change of unit fades, so it does not click.

Pitch Constant stays a module of its own, because its output is a pitch signal, which has its own cable colour and hints.

## Consequences

- `core.level.constant` goes. A patch names Constant, with `unit` set to Decibels and the same `level`.
- A patch with a Constant opens and sounds as before.
- The hidden parameter keeps its number and its modulation, and does nothing to the output.
- The unit stands in the inspector only, so the tile keeps its size.
