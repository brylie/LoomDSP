# Fields and patterns

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

A surface or a flat pattern, read at a point the patch can move. Drifting Cells (MT-MOD-09) and Escape-time fractal (MT-MOD-12) are of this kind.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-FIELD-01 | Ripple surface | A water surface. Each trigger drops a stone, and a reading point gives the height of the water where it sits. | | M3 | New | Idea |
| MT-FIELD-02 | Reaction field | Two substances that spread and react into spots and stripes. A reading point gives the amount of one of them. | | M3 | New | Idea |
| MT-FIELD-03 | Landscape walker | A reading point walks a fractal landscape. Height is a value, slope is another, and crossing a contour fires a trigger. Built on Fractal noise (MT-MOD-10). | | M3 | New | Idea |
| MT-FIELD-04 | Pattern field | A flat pattern made of regions, read at a point: which region, the distance to the nearest edge, and a trigger on crossing one. Kinds: tilings that repeat and tilings that never do, circles packed inside a circle, the still lines of a vibrating plate, two gratings sliding over each other, the field round a set of charges, and the counting numbers wound in a spiral with the primes marked. It has the same ports as Drifting Cells (MT-MOD-09). | | M3 | New | Idea |
| MT-FIELD-05 | Grid automaton | A two-dimensional grid of cells that follow a local rule on each step. Presets: cells that live or die by their neighbours, one walker that turns by the colour of its cell, and grains that pile up and slide in avalanches of every size. It may become modes of Growing Pattern (MT-SEQ-09). | | M3 | New | Idea |
