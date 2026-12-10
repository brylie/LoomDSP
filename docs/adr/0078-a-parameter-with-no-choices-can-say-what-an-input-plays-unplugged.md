# ADR-0078: A parameter with no choices can say what an input plays unplugged

- **Status:** Accepted
- **Date:** 2026-12-08
- **Decided by:** Brylie, while planning the Ring Modulator (B5 of [#991](https://github.com/brylie/LoomDSP/issues/991)), 2026-12-08: the words go on the Frequency parameter, not on a new field of `PortSpec`.
- **Related requirements:** FR-LIB-09, FR-LIB-11 (module text)
- **Refines:** [ADR-0066](0066-a-patched-phase-cable-always-wins.md), decision 5. ADR-0066 lets only a mode parameter say what an unplugged input plays. This ADR lets a parameter with no choices say it too, with its own words for a cable. Everything else in ADR-0066 still holds.
- **Related decisions:** [ADR-0043](0043-unpatched-means-normalled.md) (switched inputs), [ADR-0016](0016-ports-and-parameters-carry-their-own-text.md) (ports and parameters carry their own text)
- **Specification:** [Shapers and Drive, Ring Modulator rule 28](../design/shapers.md#ring-modulator-rules)
- **Explainer:** [Normals](../learn/normals.md#inputs-that-switch)

## Context

The Ring Modulator's `modulator` input is switched (ADR-0043): with no cable it plays the module's own sine at Frequency, and a cable replaces the sine. The inspector, the port's hover text, and the screen reader must say so, as they do for the LFO's `phase` (ADR-0066, decision 5).

ADR-0066 gives those words to a mode parameter, one entry per choice (`ParamSpec::unplugged`), and the registry refuses them on a parameter with no choices. The Ring Modulator has no mode. Its source is set by Frequency, a parameter with no choices, and a cable makes Frequency unused.

The agreed spec put the words on the input's `PortSpec` instead, and said the const helpers that build a port would give the new field its default. No such helpers exist: about 300 ports in the workspace are struct literals, and each would need the new field.

## Options considered

1. **A field on `PortSpec`**, as the spec first said. The words sit on the input they describe. Every port literal in the workspace changes, and a second way to say the same thing lives beside a mode's, so the registry must refuse an input with both.
2. **The parameter that sets the source says it.** `ParamSpec::sets_unplugged` gives one entry for what the input plays, the words for what a cable does, and the names a cable leaves unused. The parameter itself is always unused under a cable, as a mode is in ADR-0066. One mechanism serves both cases. (Chosen.)

## Decision

Option 2.

1. **A parameter with no choice names can say what an input plays unplugged.** It gives one entry, such as "plays its own sine". A mode still gives one entry per choice.
2. **Each declaration carries the words for a cable.** A mode's are "drives the module in every mode" (ADR-0066). A parameter with no choices gives its own, such as "replaces the own sine".
3. **The parameter is unused while the input has a cable,** with any names it lists, and says "Not used while a modulator cable is connected", the words ADR-0066 gives.
4. **The registry checks it:** one non-empty entry on a parameter with no choices, one per choice on a mode, words for a cable, names the module has, and one parameter per input.
5. **These are switched inputs** (ADR-0043, decision 3). The normals test lists them, and checks that every input a parameter speaks for is on the list.

## Consequences

- No port changes. `PortSpec` keeps its fields.
- The text a player reads has one source: the parameter that picks or sets the source of an input.
- The words of a parameter with no choices do not change as its value moves, so the app does not rebuild the scene when it moves (`mode_key`).
- A later module whose unplugged source is set by a continuous control (a noise colour, an own clock's rate) uses the same declaration.

## Prior art

On a Eurorack module a normalled jack is wired to an internal source, and the panel's printing near the jack says what that source is. We take the convention that a patched jack replaces its normal, not any design ([ADR-0018](0018-clean-room-module-development.md)).
