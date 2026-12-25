# Divide

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Divides signal A by signal B. Outputs 0 while B is near zero.

| | |
|---|---|
| ID | `core.math.divide` |
| Version | 1 |
| Family | Logic and math |
| Category | Math |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **A** (`a`) | modulation | 0 | The signal to divide. |
| **B** (`b`) | modulation | 1 | The divisor. Reads 1 while no cable is connected. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | A divided by B, or 0 while B is within 1e-9 of zero. |

## Parameters

None.

## Panel

11 by 4 grid units.

- Number line face

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Divide to divide one signal by another. B reads 1 with no cable. While B is within 1e-9 of zero, the output is 0, so a division never gives infinity.

## Example patch

Divides an LFO signal by a constant to scale down its amplitude.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Divide Signal"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 2, "shape": "Triangle"}),
        PatchModule(id: 2, kind: "core.math.constant@1", params: {"value": 2}),
        PatchModule(id: 3, kind: "core.math.divide@1"),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "a")),
        PatchCable(from: (2, "out"), to: (3, "b")),
        PatchCable(from: (3, "out"), to: (4, "pitch")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## Its face

Divide's face is a number line: A, B, and the output as dots on one axis, B's dot a hollow ring and the output's larger and ringed. A red line at zero marks the guard: while B is within 1e-9 of zero, the output is 0. Under the line, two counts: how many times B came that close (guards), and how many times a result was too large to store and was held at the largest value (clips). A count counts events, not samples, so a B held at 0 counts once.

To start the counts again, press **Reset counts** in the inspector, or double-click the face. A reset is not an undo step: the counts are readings, not settings. They also start again when the patch opens. See [Reading a module face](../learn/reading-a-module-face.md).

## See also

- [Multiply](core.math.multiply.md)
- [Depth and Offset](core.level.depth-offset.md)
- [Reading a module face](../learn/reading-a-module-face.md)
