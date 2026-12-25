# Multiply

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Multiplies two signals, for ring modulation or to shape one signal by another. For loudness use Amplifier; to scale by a fixed amount use Depth and Offset, or set an assignment's depth.

| | |
|---|---|
| ID | `core.math.multiply` |
| Version | 1 |
| Family | Logic and math |
| Category | Math |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **A** (`a`) | audio | 0 | The first signal. |
| **B** (`b`) | modulation | 1 | The second signal. Reads 1 while no cable is connected, so A passes unchanged. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | A times B. |

## Parameters

None.

## Panel

11 by 5 grid units.

- Time trace face

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Multiply to multiply two signals, for example for ring modulation: two audio signals multiplied give the sum and difference of their frequencies, or to shape one signal by another, such as an LFO by a macro. With only A connected, Multiply passes A unchanged, because B reads 1 with no cable. With only B connected, it outputs 0, because A reads 0.

Multiply has no knob. To scale a signal by a fixed amount, use Depth and Offset, or set the depth of a modulation assignment. To control loudness, use Amplifier.

## Example patch

Ring-modulates two oscillators together for bell-like metallic timbres, then an Amplifier sets the level.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Ring Modulation"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Sine"), params: {"tune": 0}),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Sine"), params: {"tune": 7}),
        PatchModule(id: 3, kind: "core.math.multiply@1"),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "a")),
        PatchCable(from: (2, "out"), to: (3, "b")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Amplifier](core.level.amplifier.md)
- [Depth and Offset](core.level.depth-offset.md)
- [Divide](core.math.divide.md)
