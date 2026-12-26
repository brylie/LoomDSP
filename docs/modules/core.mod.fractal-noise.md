# Fractal Noise

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Smooth random curves in layers, each twice as fast and half as tall as the last. One layer drifts; several make a jagged ridge.

| | |
|---|---|
| ID | `core.mod.fractal-noise` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Reset** (`reset`) | gate | transport reset | A rising edge goes back to the start of the curve, so it plays the same way again. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The curve, from -1 to 1. It passes 0 at the start and at each new random slope of the first layer. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Rate** (`rate`) | 0.01 to 50 Hz, logarithmic | 0.5 Hz | How many new random slopes the first layer takes per second. Each layer after it takes twice as many. |
| **Layers** (`layers`) | 1 to 8, whole numbers | 4 | How many layers are added. One is a slow drift; more add faster, smaller wiggles on top. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the curve. The same seed gives the same curve. |

## Panel

6 by 3 grid units.

- Knob: **Rate** (`rate`)
- Number: **Layers** (`layers`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

A smooth random curve with detail at many speeds, like the outline of a mountain range. **Rate** sets the speed of the slowest layer. Each extra layer, up to **Layers**, adds a wiggle twice as fast and half as tall, so one layer drifts and eight make a rough ridge.

Use it where an LFO sounds too regular and Random too jumpy: a filter that breathes, a pitch that wavers, a pan that wanders. A reset plays the same curve again from the start, and the seed picks which curve.

## Example patch

Noise through a filter whose cutoff wanders.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Wandering Filter"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.mod.fractal-noise@1", params: {"rate": 0.5, "layers": 5}),
        PatchModule(id: 3, kind: "core.level.depth-offset@1", params: {"depth": 0.3}),
        PatchModule(id: 4, kind: "core.osc.noise@1"),
        PatchModule(id: 5, kind: "core.filter.multimode@2", params: {"cutoff": 800.0, "resonance": 0.195737}),
        PatchModule(id: 6, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (5, "cutoff")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "low_pass"), to: (6, "in")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Living systems](../design/living-systems.md#fractal-noise-mt-mod-10)
- [Repeatable randomness](../learn/repeatable-randomness.md)
- [LFO](core.mod.lfo.md)
