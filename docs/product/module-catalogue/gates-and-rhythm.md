# Gates and rhythm

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-GATE-01 | Gate shaper | Sets the length of a gate, delays it, or turns its start or end into a trigger. Proposed: several delayed copies on separate outputs, and a rest time after each gate during which new ones are ignored. | Timebase | M3 | New | Built (`core.gate.shaper`, [spec](../../design/p2-modules.md#gate-shaper-mt-gate-01)); the proposed parts are not built |
| MT-GATE-02 | Euclidean rhythm | Spreads N hits as evenly as possible over M steps, with rotation, and a gate length as a share of a step. | | M2 | FR-LIB-08 | Built (`core.gate.euclidean`) |
| MT-GATE-03 | Repeater | Repeats a gate at a rate while it is high, or fires a quick burst of N triggers from one trigger. | Timebase | M3 | New | Built (`core.gate.repeater`, [spec](../../design/logic-and-gate-tools.md#repeater-mt-gate-03)) |
| MT-GATE-04 | Euclidean rings (abstraction) | Four Euclidean rhythms read from one phase, each with its own hits, steps, rotation, and gate length, so the hits that land together line up. | | M3 | New | Built (built-in `Euclidean rings`, [spec](../../design/logic-and-gate-tools.md#euclidean-rings-mt-gate-04)) |
