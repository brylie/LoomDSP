# Drifting Cells

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A Voronoi field: a plane divided into cells around seed points that wander. A probe reads which cell it is in and how far it is from the edge, and fires a trigger when it crosses into another cell.

| | |
|---|---|
| ID | `core.field.drifting-cells` |
| Version | 1 |
| Family | Modulation |
| Category | Field |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **X** (`x`) | modulation | 0 | Added to the X setting: moves the probe left and right. The plane runs from -1 to 1 and wraps, so 1 meets -1. |
| **Y** (`y`) | modulation | 0 | Added to the Y setting: moves the probe down and up. The plane runs from -1 to 1 and wraps, so 1 meets -1. |
| **Reset** (`reset`) | gate | transport reset | A rising edge puts every seed point back at its start, so the cells wander the same way again. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Cell** (`cell`) | modulation | unipolar | Which cell the probe is in, in steps from 0 for the first seed point to 1 for the last. |
| **Edge** (`edge`) | modulation | unipolar | How far the probe is from the edge of its cell: 0 on the edge, near 1 in the middle of an average cell. |
| **Cross** (`cross`) | gate | unipolar | Fires when the probe crosses into another cell, whether the probe moved or the cells did. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Seeds** (`seeds`) | 2 to 16, whole numbers | 8 | How many seed points, and so how many cells. Adding one keeps the others where they are. |
| **Drift** (`drift`) | 0.001 to 10 Hz, logarithmic | 0.05 Hz | How fast the seed points wander: how many new random turns each takes per second. |
| **X** (`x`) | -1 to 1 | 0 | Where the probe stands, left and right. The X jack adds to it. |
| **Y** (`y`) | -1 to 1 | 0 | Where the probe stands, down and up. The Y jack adds to it. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks where the seed points start and how they wander. The same seed gives the same cells. |

## Panel

12 by 15 grid units.

- State space face, with handles on **X** (`x`), **Y** (`y`)
- Knob: **Drift** (`drift`)
- Number: **Seeds** (`seeds`)
- Knob: **X** (`x`)
- Knob: **Y** (`y`)
- Light: **Cross** (`cross`): Flashes each time the probe crosses into another cell.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->
## When to use it

Picture a map of a few countries whose borders slowly shift. **Cell** says which country the probe stands in, as a step from 0 to 1, so it makes a short set of values to turn into notes. **Edge** says how far the probe is from the nearest border: it falls to 0 just as the probe crosses, so it makes a smooth swell between the steps. **Cross** fires at each border.

The picture is that map. The white dot is the probe, its country is lit, and the white line shows how far the nearest border is. Point at the picture and drag the handle, or set **X** and **Y**, to stand the probe elsewhere; a dashed line shows how far the jacks carry it from there.

With X and Y unpatched the probe stands still in the middle, and the borders drift past it at **Drift**: a slow, uneven rhythm with no clock. Patch an LFO or a Wandering Particle into X and Y to walk the probe across the map as well. The map wraps at its edges, so a value past 1 comes back in at -1, and a rising ramp sweeps on for ever.

**Seeds** sets how many countries there are. Each keeps its place when you add one more, so the map changes a little rather than all at once. **Seed**, in the inspector, picks another map; the same seed always gives the same map and the same wander.

## Example patch

A probe wanders across drifting cells. Each crossing plays a note, and the cell picks it.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Drifting Cells"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.phys.wandering-particle@1", params: {"speed": 0.3}),
        PatchModule(id: 3, kind: "core.field.drifting-cells@1", params: {"seeds": 6.0, "drift": 0.2}),
        PatchModule(id: 4, kind: "core.level.depth-offset@1", params: {"depth": 0.5}),
        PatchModule(id: 5, kind: "core.pitch.quantise@1"),
        PatchModule(id: 6, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 7, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.002, "decay": 0.3}),
        PatchModule(id: 8, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 9, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "position"), to: (3, "x")),
        PatchCable(from: (3, "cell"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "pitch")),
        PatchCable(from: (3, "cross"), to: (7, "gate")),
        PatchCable(from: (6, "out"), to: (8, "in")),
        PatchCable(from: (7, "out"), to: (8, "level")),
        PatchCable(from: (8, "out"), to: (9, "in")),
    ],
)
```

## See also

- [Living systems](../design/living-systems.md#drifting-cells-mt-mod-09)
- [Fractal Noise](core.mod.fractal-noise.md)
- [Wandering Particle](core.phys.wandering-particle.md)
- [Quantise](core.pitch.quantise.md)
