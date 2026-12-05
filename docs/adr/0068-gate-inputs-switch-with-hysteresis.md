# ADR-0068: Gate inputs switch with hysteresis

- **Status:** Accepted
- **Date:** 2026-12-05
- **Related requirements:** FR-SIG-06
- **Specification:** [port ranges](../design/port-ranges.md), the Gate row; explainer [Triggers and gates](../learn/triggers-and-gates.md)
- **Supersedes:** [ADR-0007](0007-polymorphic-signal-model.md) in part: in the value conventions table, the Gate row's note "Any input reads values above 0.5 as high"; in Triggers, "(above 0.5)" in the rule for a trigger input; and the line "**No hysteresis.** The 0.5 threshold is the same rule as for gates." Everything else in ADR-0007 still holds.

## Context

ADR-0007 reads a gate input as high above 0.5, with no hysteresis. Two problems follow (#709, OQ-19).

- **A 5 V gate is not high.** Under the "1.0 = 10 V" model, a gate of 5 V is 0.5, which is not above 0.5. Many hardware gates and many unipolar sources sit at or just above half scale, so a user who patches one in hears nothing, or hears notes drop out.
- **A slow or noisy signal chatters.** One threshold means a signal that wanders across it switches on every crossing. A slow LFO or an envelope used as a gate can fire many edges where the player meant one, and a counter or a sequencer then skips.

## Options considered

1. **Keep one threshold at 0.5.** Nothing changes. Both problems stay.
2. **One lower threshold, such as 0.2.** A 5 V gate reads high. Chatter stays, and moves to a lower level where slow modulation sources spend more time.
3. **Two thresholds: high above 0.2, low below 0.1.** A 5 V gate reads high, and a signal must fall well below the rising threshold before it can rise again, so noise between the two cannot chatter. Each gate input keeps one bit of state.
4. **Two thresholds closer to zero, high above 0.2 and low below 0.01.** The common suggestion for modular gear (prior art). Its wider gap rejects more noise, but a source whose lowest point sits between 0.01 and 0.1, such as a unipolar LFO with a small offset or an envelope that decays to a floor, never falls below 0.01, so its gate would never close. Option 3 closes it, and gives up some noise rejection for that.

## Decision

A gate or trigger input goes high when its value rises above 0.2 (2 V) and goes low when it falls below 0.1 (1 V). Between the two it keeps its state. NaN reads low in either state. A new input, and one after `Module::reset`, is low, except where a module keeps its state through a panic, as the Transport's run input does. One reader in `loom_core::signal` (`GateReader`, used by `EdgeDetector`) holds the rule, and every gate input reads through it.

On and off parameters are not gates. They keep one midpoint, on at 0.5 and above, whatever moves them: a knob or a modulation assignment. The thresholds are about cable voltages, so a 5 V gate must read high. A parameter's value sits in its own normalised range, and its midpoint is where a switch flips. To drive a switch from a cable with the gate rule, patch the cable to a gate input.

Decided by the navigator session for Brylie, who delegated the call, on 2026-12-05.

## Prior art

The VCV Rack manual's voltage standards page suggests that a gate or trigger input use a Schmitt trigger with a low threshold near 0.1 V and a high one near 2 V. We keep the 2 V rise and choose 1 V for the fall (option 3), so a source that never quite reaches zero still closes its gate (option 4).

## Consequences

- **Breaking.** A gate or trigger input that sees a value between 0.1 and 0.5 behaves differently. A 0.5 gate is now high. Gates of 0 and 1, and triggers of one sample, work as before. Patches still load.
- Every module that reads a gate level keeps a reader for each input and each copy, so the result stays the same at any block size. A module that reads both a level and an edge on one input reads one state, so the two always agree.
- The module test harness's busy waves rise at new frames, and its timing constants move with them.
- A gate downmixed from two stereo sides keeps the maximum. A gate input would read the mean of a one-sided gate (0.5) as high too, but a module that passes the gate on, or uses it as a level, would get half of it ([stereo](../design/stereo.md), rule 11).
