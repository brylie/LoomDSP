# Clamp

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Limits a signal to the range between two limits. NaN becomes 0 first, so Clamp makes a signal safe.

| | |
|---|---|
| ID | `core.level.clamp` |
| Version | 1 |
| Family | Level and routing |
| Category | Level |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The signal to limit. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The input, held between the two limits. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Low** (`low`) | -10 to 10. Control ranges -0.1 to 0.1, -1 to 1, 0 to 1, -5 to 5, 0 to 5, -10 to 10, 0 to 10 (default -1 to 1) | -1 | One limit. If it is above High, the two swap. |
| **High** (`high`) | -10 to 10. Control ranges -0.1 to 0.1, -1 to 1, 0 to 1, -5 to 5, 0 to 5, -10 to 10, 0 to 10 (default -1 to 1) | 1 | The other limit. If it is below Low, the two swap. |

## Panel

12 by 3 grid units.

- Range: **Low** (`low`) to **High** (`high`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Clamp to keep a signal between two limits, for example to stop a modulation from pushing a parameter too far.

It also makes a signal safe: a NaN becomes 0 before the limits apply. If Low is above High, the two swap.

## Example patch

Restricts an LFO swing between 0 and 0.8, then a Depth and Offset sets its depth on the filter's cutoff: a depth of 0.3 gives up to about 2.4 octaves (0.1 per octave).

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Clamped LFO"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 2}),
        PatchModule(id: 2, kind: "core.level.clamp@1", params: {"low": 0, "high": 0.8}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 4, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
        PatchModule(id: 6, kind: "core.level.depth-offset@1", params: {"depth": 0.3}),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (6, "in")),
        PatchCable(from: (6, "out"), to: (4, "cutoff")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "low_pass"), to: (5, "in")),
    ],
)
```

## See also

- [Depth and Offset](core.level.depth-offset.md)
- [Output safety](../learn/output-safety.md)
- [Reading a module face](../learn/reading-a-module-face.md)
