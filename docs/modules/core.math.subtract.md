# Subtract

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Subtracts signal B from signal A.

| | |
|---|---|
| ID | `core.math.subtract` |
| Version | 1 |
| Family | Logic and math |
| Category | Math |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **A** (`a`) | modulation | 0 | The signal to subtract from. |
| **B** (`b`) | modulation | 0 | The signal to subtract. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | A minus B. |

## Parameters

None.

## Panel

11 by 3 grid units.

- Number line face

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Subtract to take one signal away from another: find how far apart two pitches are, or remove one part of a mix by subtracting it.

## Example patch

Subtracts an envelope from a steady value to create an inverted modulation contour. A Depth and Offset sets its depth on the filter's cutoff: a depth of 0.3 gives up to three octaves (0.1 per octave).

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Inverted Envelope"),
    modules: [
        PatchModule(id: 1, kind: "core.math.constant@1", params: {"value": 1}),
        PatchModule(id: 2, kind: "core.mod.envelope@1", params: {"attack": 0.05, "decay": 0.2, "sustain": 0.3, "release": 0.3}),
        PatchModule(id: 3, kind: "core.math.subtract@1"),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 5, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
        PatchModule(id: 7, kind: "core.level.depth-offset@1", params: {"depth": 0.3}),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "a")),
        PatchCable(from: (2, "out"), to: (3, "b")),
        PatchCable(from: (3, "out"), to: (7, "in")),
        PatchCable(from: (7, "out"), to: (5, "cutoff")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "low_pass"), to: (6, "in")),
    ],
)
```

## See also

- [Add](core.math.add.md)
- [Depth and Offset](core.level.depth-offset.md)
- [Reading a module face](../learn/reading-a-module-face.md)
