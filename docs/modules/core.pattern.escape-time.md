# Escape-Time Fractal

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Moves a point over the Mandelbrot set or a Julia set and steps its orbit. Gives how many steps the orbit takes to escape, a trigger when it does, and where the orbit is.

| | |
|---|---|
| ID | `core.pattern.escape-time` |
| Version | 1 |
| Family | Modulation |
| Category | Pattern |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **X** (`x`) | modulation | 0 | Added to the X setting: moves the point left and right of Centre. -1 to 1 spans the view at Zoom. |
| **Y** (`y`) | modulation | 0 | Added to the Y setting: moves the point down and up from Centre. -1 to 1 spans the view at Zoom. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Count** (`count`) | modulation | unipolar | How many steps the last orbit stayed before it escaped, as a share of Limit: 0 far outside the set, near 1 close to its edge, and exactly 1 only inside it. Held until the next orbit ends. |
| **Escape** (`escape`) | gate | unipolar | Fires when an orbit escapes. A point inside the set never fires it. |
| **Orbit X** (`orbit_x`) | modulation | bipolar | Where the orbit is, left and right: 1 is 2 units right of 0, the escape circle's edge. |
| **Orbit Y** (`orbit_y`) | modulation | bipolar | Where the orbit is, down and up: 1 is 2 units above 0, the escape circle's edge. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Set** (`set`) | Mandelbrot, Rabbit, Dendrite, San Marco, Siegel disk, or Own c | Mandelbrot | Mandelbrot: the orbit starts at 0 and adds the point each step. The other choices are Julia sets: the orbit starts at the point and adds a fixed number each step. Rabbit, Dendrite, San Marco, and Siegel disk are named sets. Own c: set c with Julia X and Y in the inspector. |
| **Centre X** (`centre_x`) | -2 to 2 | 0 | The middle of the view, left and right, from the set's own middle: at 0 the view is centred on -0.5 for Mandelbrot, and on 0 for a Julia set. |
| **Centre Y** (`centre_y`) | -2 to 2 | 0 | The middle of the view, down and up. At 0 the view is centred on the set. |
| **Zoom** (`zoom`) | 0.5 to 10000, logarithmic | 1 | How close the view is. At 1 the inputs span 4 units, the whole Mandelbrot set; at 100 they span 0.04. |
| **Julia X** (`julia_x`) | -2 to 2 | -0.8 | The number a Julia orbit adds each step, left and right. Each choice is a different set. |
| **Julia Y** (`julia_y`) | -2 to 2 | 0.156 | The number a Julia orbit adds each step, down and up. |
| **Limit** (`limit`) | 8 to 256, whole numbers | 64 | The most steps an orbit takes. An orbit that has not escaped by then counts as inside the set, and a new one starts. |
| **Rate** (`rate`) | 1 to 2000 Hz, logarithmic | 200 Hz | How many steps the orbit takes per second. At the default an orbit of 64 steps takes about a third of a second. |
| **X** (`x`) | -1 to 1 | 0 | Where the point is in the view, left and right. The X jack adds to it. |
| **Y** (`y`) | -1 to 1 | 0 | Where the point is in the view, down and up. The Y jack adds to it. |

## Panel

12 by 18 grid units.

- State space face, with handles on **X** (`x`), **Y** (`y`)
- Select: **Set** (`set`)
- Number: **Limit** (`limit`)
- Knob: **Zoom** (`zoom`)
- Knob: **Rate** (`rate`)
- Knob: **X** (`x`)
- Knob: **Y** (`y`)
- Light: **Escape** (`escape`): Flashes each time an orbit escapes.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Each point of the plane has an orbit: start somewhere and apply `z <- z^2 + c` again and again. Far from the set the orbit flies away in a step or two; near its edge it wanders for a long time before it escapes; inside, it never does. **Count** is how long the last orbit took, as a share of **Limit**, so it is small far away, large near the edge, and 1 inside. **Escape** fires each time an orbit gets away, and **Orbit X** and **Orbit Y** follow the orbit itself as it hops.

The picture is the set itself: near black inside, and brighter where orbits stay longer. Point at the picture and drag the handle to move the point, and watch its orbit hop over the picture, the white dot in front. With nothing dragged or patched the point sits at **Centre**, in the inspector: at 0 that is the middle of the chosen set. Patch slow LFOs or a Wandering Particle into X and Y to move the point along the edge: Count turns into a melody of sudden jumps, and Escape into an uneven rhythm. **Zoom** brings the view closer, so the same input moves the point less. **Rate** is how many steps per second the orbit takes: slow rates give an audible walk through each orbit, fast ones a quick reading of each point.

The other choices in **Set** are Julia sets: each keeps the added number fixed and starts each orbit at the point instead. **Rabbit**, **Dendrite**, **San Marco**, and **Siegel disk** are classic shapes, each with its own number. **Own c** adds **Julia X** and **Julia Y**, in the inspector, so any pair of numbers gives a set of your own.

When the last orbit never escaped, Count is 1. An orbit that escapes, even on its last step, always counts below 1.

## Example patch

A slow loop around the edge of the set. Count picks the notes; Escape plays them.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Edge Melody"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.mod.lfo@1", params: {"rate": 0.05, "amount": 0.6}),
        PatchModule(id: 3, kind: "core.pattern.escape-time@1", params: {"centre_x": -0.25, "centre_y": 0.1, "zoom": 4.0, "rate": 40.0}),
        PatchModule(id: 4, kind: "core.level.depth-offset@1", params: {"depth": 0.3}),
        PatchModule(id: 5, kind: "core.pitch.quantise@1"),
        PatchModule(id: 6, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 7, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.002, "decay": 0.15}),
        PatchModule(id: 8, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 9, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "out"), to: (3, "x")),
        PatchCable(from: (2, "out90"), to: (3, "y")),
        PatchCable(from: (3, "count"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "pitch")),
        PatchCable(from: (3, "escape"), to: (7, "gate")),
        PatchCable(from: (6, "out"), to: (8, "in")),
        PatchCable(from: (7, "out"), to: (8, "level")),
        PatchCable(from: (8, "out"), to: (9, "in")),
    ],
)
```

## See also

- [Living systems](../design/living-systems.md#escape-time-fractal-mt-mod-12)
- [Wandering Particle](core.phys.wandering-particle.md)
- [Quantise](core.pitch.quantise.md)
