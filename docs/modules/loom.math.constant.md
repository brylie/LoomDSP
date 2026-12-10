# Constant

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Outputs a constant value. Useful for pitch offsets, gates, and testing.

| | |
|---|---|
| ID | `loom.math.constant` |
| Version | 1 |
| Family | Logic and math |
| Category | Math |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The value set by the parameter. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Value** (`value`) | -10 to 10. Control ranges -0.1 to 0.1, -1 to 1, 0 to 1, -5 to 5, 0 to 5, -10 to 10, 0 to 10 (default -1 to 1) | 0 | The number the output holds. |

## Panel

11 by 6 grid units.

- Number line face, with handles on **Value** (`value`)
- Knob: **Value** (`value`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use Constant when a patch needs a fixed number: a threshold for Compare, a steady value for a module input, or a test signal. For a pitch in semitones, Pitch Constant is easier. For a gain in decibels, use Level Constant.

## Example patch

Supplies a fixed control voltage to open a filter cutoff.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Fixed Offset"),
    modules: [
        PatchModule(id: 1, kind: "loom.osc.saw@1"),
        PatchModule(id: 2, kind: "loom.math.constant@1", params: {"value": 0.2}),
        PatchModule(id: 3, kind: "loom.filter.multimode@2", params: {"resonance": 0.0479128}),
        PatchModule(id: 4, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "in")),
        PatchCable(from: (2, "out"), to: (3, "cutoff")),
        PatchCable(from: (3, "low_pass"), to: (4, "in")),
    ],
)
```

## See also

- [Pitch Constant](loom.pitch.constant.md)
- [Level Constant](loom.level.constant.md)
- [Reading a module face](../learn/reading-a-module-face.md)
