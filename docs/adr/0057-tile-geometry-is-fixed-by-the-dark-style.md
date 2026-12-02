# ADR-0057: Tile geometry is fixed by the dark style

- **Status:** Accepted
- **Date:** 2026-12-02
- **Related requirements:** NFR-OSS-09 (one style definition), FR-PANEL-06 (global themes), FR-FILE-01 (patch files)
- **Related decisions:** [ADR-0054](0054-one-style-definition-in-its-own-crate.md) (one style definition in its own crate), [ADR-0008](0008-patch-format-ron.md) (the patch format)
- **Supersedes:** [ADR-0054](0054-one-style-definition-in-its-own-crate.md) in part: in Consequences, "Readers", the sentence "The canvas reads the style through its model", for the sizes and places that layout and hit-testing use. Everything else in ADR-0054 still holds.
- **Specification:** [Visual system, How the definition is built](../design/visual-system.md#how-the-definition-is-built) (layout, not look)

## Context

ADR-0054 has the canvas read every value of the style through its model, so a second style could change anything the canvas draws. When the tiles grew in M2.5 (#945), their sizes became the layout of every patch: a tile's bounds decide where its ports and controls are hit, how auto layout places modules, and which saved positions overlap. A style that changed a tile's size at run time would move every module in every saved patch and every hit target with it.

## Options considered

1. **A. Layout from the dark style at compile time; look from the active style.** The sizes and places that layout and hit-testing use (the grid, header, rows, tile and face geometry, jacks, rings' room, level-of-detail edges) are constants read from `loom_style::DARK` when the program is built. Colours, and the widths and sizes the spec's look list names (cables, shadows, a header's padding), are read from the style the canvas is given.
2. **B. Everything through the model,** as ADR-0054 says. A second style may resize tiles, and saved patches then move or overlap under it.

## Decision

Option A (Brylie, 2026-12-02, after the M2.5 batch's architecture review; the navigator made the call in #945's build and Brylie accepted recording it). *Why:* tile bounds are layout, not look. A patch saved under one style must open in the same places under another, and a hit target must sit where its mark is drawn.

## Consequences

- **A style never resizes or moves a tile or a face.** Inside a tile, only what the spec's look list names follows the style: colours, and the widths and small sizes it lists, such as a cable's width or a header's padding. A future light theme changes those only.
- **One source per size.** Where a drawn width bounds a reserved room (a ring, a label row), both come from the layout side, so drawing never crosses the room it was given. A test changes a copy of the style and checks that no hit target or place moves.
- **The spec lists which tokens are layout** and which are look ([How the definition is built](../design/visual-system.md#how-the-definition-is-built)).
