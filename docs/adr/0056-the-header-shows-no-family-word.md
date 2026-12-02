# ADR-0056: The header shows no family word

- **Status:** Accepted
- **Date:** 2026-12-01
- **Related requirements:** FR-SIG-02 (a colour and a shape per signal type), NFR-UX-03 (colour is never the only cue), NFR-UX-08 (accessibility floors)
- **Related decisions:** [ADR-0052](0052-signal-colour-and-shape.md) (neutral headers, the family by name and icon), [ADR-0053](0053-module-anatomy-and-face-archetypes.md) (module anatomy)
- **Supersedes:** [ADR-0053](0053-module-anatomy-and-face-archetypes.md) in part: in "One anatomy", item 1, the words "the family word". Everything else in ADR-0053 still holds.
- **Specification:** [Visual system, Module anatomy](../design/visual-system.md#module-anatomy) and [Module families](../design/visual-system.md#module-families)

## Context

ADR-0053 lists a tile's header as "an icon, the name, the family word, and badges such as POLY". When the tiles were drawn at their M2.5 size, the designer's boards showed the header without the word, and long names such as "Phase Wrap and Fold" with a word and a badge do not fit. The family icon, 16 px beside the name, already names the family on the tile (ADR-0052), and the family word is in the header's hover text and the tile's accessible name.

## Options considered

1. **A. No family word in the header.** The header shows the icon, the name, and POLY when the module carries voices. When space runs short, the badge goes first and the name is cut last. The family word stays in the hover text, the accessible name, the module browser, the inspector's title, and help.
2. **B. The family word in the header,** as ADR-0053 says, in `SMALL` beside the name. Long names are cut sooner, and the tile says the family twice.

## Decision

Option A (Brylie, 2026-12-01, accepting the designer's answer G3 in the M2.5 build, round G). *Why:* one cue per fact on a tile. The icon names the family, and a word beside it repeats the icon and takes the room that a module's name needs. The word is never the only cue lost: a screen reader hears it, and hover shows it.

In the same round Brylie accepted G1: the header is 36 px high and a tile's corners are 10 px, while knobs grow by 11/9 only. That sets sizes within ADR-0053's anatomy and supersedes nothing.

## Consequences

- **ADR-0053's item 1** now reads: the header, which is the handle: an icon, the name, and badges such as POLY.
- **The family word** appears in the header's hover text and the tile's accessible name ("SVF, Filters and effects"), the module browser, the inspector's title, and help, and nowhere on the tile.
