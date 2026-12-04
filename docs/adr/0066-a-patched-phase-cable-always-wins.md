# ADR-0066: A patched phase cable always wins

- **Status:** Accepted
- **Date:** 2026-12-04
- **Decided by:** Brylie, in [#707](https://github.com/brylie/LoomDSP/issues/707#issuecomment-7402551671) (2026-12-04): "a patched phase cable always wins. On a module with a source mode (LFO, Euclidean rhythm, multi-lane sequencer), a cable in the phase input drives the module, whatever the mode says."
- **Related requirements:** FR-LIB-01, FR-LIB-14
- **Refines:** [ADR-0043](0043-unpatched-means-normalled.md). It adds the source-mode inputs to ADR-0043's switched inputs.
- **Supersedes:** [ADR-0042](0042-unpatched-phase-inputs-are-wired-for-the-player.md) in part: in Prior art, the words "Its manual does not say whether a cable into an oscillator's phase input replaces or adds to the oscillator's phase; one oscillator's phase input has a 0 to 800 % amount, which suggests it adds." Everything else in ADR-0042 still holds.
- **Specification:** [M1 modules, LFO](../design/p1-modules.md#lfo-mt-mod-01), [P2 modules, Euclidean rhythm](../design/p2-modules.md#euclidean-rhythm-mt-gate-02) and Multi-lane sequencer, [Clock and transport, Default inputs](../design/clock.md#default-inputs)
- **Explainer:** [Normals](../learn/normals.md#inputs-that-switch), [Euclidean rhythms](../learn/euclidean-rhythms.md)

## Context

ADR-0042 made a normalled phase input the rule for oscillators: with no cable the module has a phase, and a cable replaces it. That is how a normalled jack works: a patched jack always does something.

Three modules followed an older pattern. A setting picked the source, and a cable in `phase` was ignored in the other mode:

- The **LFO**: in Free mode the `phase` input was ignored, even with a cable on it.
- **Euclidean rhythm**: in Clock mode a phase cable did nothing.
- The **multi-lane sequencer** (agreed, not built): `read` is Phase, Clock, or Select, the same pattern.

The reason given was sound. The `phase` input has a default, the bar phase, so whether a cable is there cannot be the switch between modes. But the result surprises a modular player. They patch a phase into an LFO and nothing changes, with no sign why. Phase is the core model of LoomDSP, so a phase input should follow one rule.

## Options considered

1. **Keep the mode pattern.** Narrow ADR-0042's words to "in a mode that reads the phase", and show on the port when a mode ignores it. The player still meets a cable that does nothing.
2. **The mode picks only the unplugged source; a cable always wins.** A cable in `phase` drives the module in every mode. The mode says what plays while `phase` is unplugged. (Chosen.)
3. **Split the modules**, a free LFO and a synced LFO. It doubles the module list, and Euclidean rhythm and the sequencer would need the same split.

## Decision

Option 2.

1. **A cable in `phase` drives the module, whatever its mode.** The mode picks the source only while `phase` is unplugged.

   | Module | Unplugged, by mode | With a phase cable |
   |---|---|---|
   | LFO | Free: runs at `rate`. Synced: follows the bar phase. | Follows the cable, `cycles` waves per cycle, as in Synced mode. |
   | Euclidean rhythm | Phase: follows the bar phase. Clock: steps on each clock. | Follows the cable by the Phase rule; `clock` and `reset` are ignored. |
   | Multi-lane sequencer | Phase: follows the bar phase. Clock: counts clocks. Select: follows `select`. | Follows the cable by the Phase rule, Select included. |

2. **Per voice.** A voice past a narrower phase cable counts as unplugged, so it keeps its mode (ADR-0043, rule 1).
3. **Plugging and pulling are changes of source.** Plugging is a change to Phase, pulling a change back, by each module's existing rules. Euclidean rhythm moves to the phase's step, and when the cable is pulled it stays on that step until the next clock. A free LFO runs on from the last phase it used, with no jump.
4. **The port's default stays the bar phase.** The engine binds defaults when the patch changes, not when a parameter moves, so a default cannot follow the mode ([clock.md](../design/clock.md#default-inputs)). The module reads `!io.uses_default(phase)` to tell a cable from the default.
5. **The words follow the mode.** A mode parameter says, for each choice, what the unplugged input plays (`ParamSpec::unplugged`). The inspector, the port's hover text, and the screen reader say it: "Not connected, runs at its own rate." for a free LFO, "Not connected, reads bar phase." for a synced one. A cable says the other half: the port says it "drives the module whatever the mode is", and the mode, and what the cable leaves unused (the LFO's rate, Euclidean rhythm's clock and reset), say "Not used while a phase cable is connected".
6. **These are switched inputs** (ADR-0043, decision 3). The normals test lists them with their reasons, and checks that every input a mode speaks for is on the list.

## Consequences

- A phase patched anywhere does something. A player bends the bar phase once and patches the result into an LFO and a Euclidean rhythm, and both follow it.
- `examples/patches/polysynth-large.ron` gives each layer a key-tracked LFO ([polyphony](../design/polyphony.md#the-large-reference-patch)): a Phase at the note's pitch, 9 octaves down, cabled into a free LFO. That cable did nothing before, so the LFOs ran at 1 Hz. Now they follow the note, as the patch's spec says, and its reference render is new.
- The multi-lane sequencer ([#307](https://github.com/brylie/LoomDSP/issues/307)) is built on this rule.
- The LFO's `cycles` knob shows only in Synced mode, but a cable in Free mode uses `cycles` too. The inspector lists it in every mode.

## Prior art

On a Eurorack module, a normalled input jack is wired inside to a default source, and a plug breaks that link in every mode of the module. Bitwig Grid fills some unpatched inputs with a global signal, which it calls a pre-cord ([user guide, special connections](https://www.bitwig.com/userguide/latest/special_connections/)).

**Correction to ADR-0042's Prior art.** ADR-0042 read one Grid oscillator's 0 to 800 % phase amount as a sign that a cable adds to the oscillator's phase. That reading is withdrawn: an amount control does not say whether a cable replaces the module's own phase or adds to it, and LoomDSP's choice rests on the normalled-jack convention, not on it. The living spec, [oscillators](../design/oscillators.md), now says so. We take the convention, not the design ([ADR-0018](0018-clean-room-module-development.md)).
