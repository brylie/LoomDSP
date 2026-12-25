# Add

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Adds two signals. To add a fixed amount, use Depth and Offset's offset or a Constant.

| | |
|---|---|
| ID | `core.math.add` |
| Version | 1 |
| Family | Logic and math |
| Category | Math |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **A** (`a`) | modulation | 0 | The first signal to add. |
| **B** (`b`) | modulation | 0 | The second signal to add. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | A plus B. |

## Parameters

None.

## Panel

11 by 3 grid units.

- Number line face

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Add to sum two signals: mix two control signals, or add a vibrato to a pitch. With one input connected, Add passes it unchanged.

Add has no knob. To add a fixed amount, use Depth and Offset's offset, or a Constant into B. To move a pitch by a set interval, use a Pitch Constant into B.

## Example patch

Adds an LFO vibrato to a keyboard pitch before the oscillator.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Pitch Vibrato"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.mod.lfo@1", params: {"rate": 5}),
        PatchModule(id: 3, kind: "core.level.depth-offset@1", params: {"depth": 0.01}),
        PatchModule(id: 4, kind: "core.math.add@1"),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Triangle"), params: {"shape": "Triangle"}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (4, "a")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "b")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Pitch at 0.1 per octave](../learn/pitch.md)
- [Subtract](core.math.subtract.md)
- [Depth and Offset](core.level.depth-offset.md)
- [Reading a module face](../learn/reading-a-module-face.md)
