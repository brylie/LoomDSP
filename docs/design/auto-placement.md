# Automatic Placement Specification

Where the app puts module tiles that have no saved position, so a loaded patch reads left to right with few crossing cables.

- **Kind:** living specification.
- **Status:** Agreed and Implemented, M1.
- **Decision behind it:** none of its own. Builds on [ADR-0010](../adr/0010-own-patch-canvas.md) (the canvas is free-form; positions belong to the app).
- **Use case and requirements:** FR-CANVAS-09 (signal flowing left to right), FR-CANVAS-01.
- **Prior art:** the first steps of layered graph drawing (Sugiyama and others, 1981): break cycles, give each node a layer, then order each layer to reduce crossings. We use only a simple form of each step.
- **Code:** the placing rules are `place` in `crates/kudelma-patch/src/placement.rs`, which needs only each tile's size and its sources. `auto_layout_levels` in `crates/kudelma-app/src/layout.rs` gives it the tiles of each level.

## Goal

> I open an example patch. I want to see where the sound starts and where it ends, and follow the main signal path without tracing tangled cables.

Most example patches are saved without positions, so this placement is the first thing a learner sees. `subtractive.ron` saves its own, because automatic placement puts a cable behind its filter's tile, where it reads as one of the filter's outputs. It only decides where tiles go. A tile's face is drawn the same wherever it sits.

## Behaviour

The canvas is free-form, and tiles snap to the grid. Placement runs when a patch is loaded and some of its modules have no position. Modules that already have a position keep it. Placed modules go below them, so nothing overlaps.

Tiles are placed in columns from left to right, by how far each module is from the start of the signal. Each column is as wide as its widest tile, plus a gap for cables.

Auto layout places every tile a level shows, structural tiles included, by the same rules, at every level ([#945](https://github.com/brylie/LoomDSP/issues/945)): a sub-patch's instance tile, its Sub-patch Input and Output port tiles, and its slots join the flow as modules do, from the cables the level draws. A Sub-patch Input tile is a source, so it lands in the first column; a Sub-patch Output tile is a sink, as an audio output is (rule 3). A slot's part, which no level draws, takes its slot's place.

## Rules

1. **A module goes one column right of its furthest-right source.** A module with no sources goes in the first column. *Why:* signal flow reads left to right, as on most patching tools and signal diagrams.
2. **A feedback loop is opened where the signal enters it.** When every module left is waiting on a loop, the next one is the module with the most sources already placed (lowest ID on a tie). *Why:* the loop then reads left to right, and only its return cable runs backwards. Opening it at an arbitrary module put the loop's end before its start.
3. **Audio outputs and a level's Sub-patch Output tiles go in the last column.** *Why:* the user looks for where the sound leaves the patch at the right edge.
4. **Each column is ordered by its sources.** Tiles are sorted by the average height of the sources already placed, so a tile sits near the tiles that feed it. Tiles with no placed source come last. When two tiles tie, as two tiles fed by the same source do, or two tiles with no placed source, the tile whose targets sit higher comes first. A tile's targets are the tiles its cables feed; a modulation assignment is not a cable. A first pass places every tile, and a second pass orders each tie by the average height of the tile's targets in the first pass. A tile with no target comes after the tiles with one, so a Transport or an LFO with no cable out (one that drives only assignments, say) goes below the signal chain instead of pushing it down. Tiles that still tie go by ID. *Why:* the first pass alone removes most crossing cables, for little code. Targets only break ties, because the sources are what a reader follows from left to right; letting targets move a tile away from its sources would trade one crossing for another. Without the tie-break, the ID decides, and a fan-out often crosses its own cables.
5. **A tile lines up with its main source.** The main source feeds the tile's first connected input. The tile's top goes level with that source's top, or lower if a tile above in its column is in the way. *Why:* a chain of modules then sits on one row, and a straight cable reads as the main signal path.
6. **No two tiles overlap, and every position is on the grid.** *Why:* overlapping tiles hide ports, and the grid keeps the canvas tidy.

## Acceptance criteria

- [x] A chain of modules is placed in one row, with each cable straight (rule 5).
- [x] In a feedback loop with an entry from outside, the module where the signal enters is placed before the rest of the loop (rule 2).
- [x] An audio output is placed in the last column, even when its source is in an earlier column (rule 3).
- [x] A tile is placed next to its source rather than above an unrelated tile (rule 4).
- [x] Two tiles fed by the same source are ordered by the tiles they feed, so their cables do not cross (rule 4; `tiles_that_tie_follow_their_targets`; #398).
- [x] Targets never reorder tiles whose sources differ in height (rule 4; `targets_never_override_sources`; #398).
- [x] Among tiles that tie on their sources, a tile with no cable out goes below the ones that feed others, even with the lower ID, so an unconnected Transport leaves Note input's chain on the top row; in the modulation example, the amp envelope sits above the filter envelope, whose only target is an assignment (rule 4; `a_tile_with_no_target_goes_last`, `the_amp_envelope_sits_beside_its_multiply`; #398).
- [x] No overlaps and grid positions for every example patch and for a generated patch (rule 6).
- [x] Inside a sub-patch with no saved positions, the Sub-patch Inputs start the flow, the Sub-patch Output ends it, the slots sit by flow, and no two tiles overlap, at every level (`a_level_places_its_port_tiles_and_slots_by_flow`, `no_tracked_patch_has_overlapping_tiles`; #945).

## Out of scope

- Moving modules that already have a position.
- Placement of pasted modules ([clipboard](clipboard.md)) and modules added from the browser ([module browser](module-browser.md)). They go to the [free place](free-places.md) nearest to where the user is working.
- Full crossing minimisation (many sweeps, or routing cables around tiles). One pass by sources, and a second pass that only breaks ties by targets, are enough for patches of the size people write by hand.
- The `--generate` test patches, which have their own grid layout.

## Open points

None.
