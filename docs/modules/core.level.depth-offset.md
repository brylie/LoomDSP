# Depth and Offset

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Scales a signal by a depth and adds an offset: an attenuverter, which can also flip the signal. To map one range onto another, use Remap.

| | |
|---|---|
| ID | `core.level.depth-offset` |
| Version | 1 |
| Family | Level and routing |
| Category | Level |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The signal to scale. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The input times the depth, plus the offset. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Depth** (`depth`) | -10 to 10. Control ranges -0.01 to 0.01, -0.1 to 0.1, -1 to 1, 0 to 1, -5 to 5, 0 to 5, -10 to 10, 0 to 10 (default -1 to 1) | 1 | What the input is multiplied by: 1 passes it, 0 silences it, a negative depth flips it. Up to 10 on a wider range. |
| **Offset** (`offset`) | -10 to 10. Control ranges -0.01 to 0.01, -0.1 to 0.1, -1 to 1, 0 to 1, -5 to 5, 0 to 5, -10 to 10, 0 to 10 (default -1 to 1) | 0 | A fixed amount added after the depth, in the input's unit: on a pitch, 0.1 is one octave. |

## Panel

11 by 6 grid units.

- Number line face, with handles on **Offset** (`offset`)
- Knob: **Depth** (`depth`)
- Knob: **Offset** (`offset`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Scale to fit a signal to the range another module expects. Factor multiplies the signal and Offset adds to it. When you know the ends of the range you have and the range you want, [Remap](core.level.remap.md) takes the four ends instead.

Scale is also the depth knob before a cable input, as an attenuverter is: on the default range of -1 to 1, left flips the signal, the middle silences it, and right passes it. A wider range reaches a factor of 10, and the finest, -0.01 to 0.01, sets a small pitch depth such as a vibrato. For loudness, use [Amplifier](core.level.amplifier.md).

A factor of -1 turns a signal upside down. A factor of 0.5 with an offset of 0.5 turns a signal from -1 to 1 into one from 0 to 1.

## Example patch

Turns a bipolar LFO into a unipolar sweep of the filter's cutoff: a factor of 0.15 and an offset of 0.15 map -1 to 1 onto 0 to 0.3, so the cutoff rises up to three octaves (0.1 per octave) and never falls below its knob.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Bipolar to Unipolar"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 1}),
        PatchModule(id: 2, kind: "core.level.depth-offset@1", params: {"depth": 0.15, "offset": 0.15}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 4, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (4, "cutoff")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "low_pass"), to: (5, "in")),
    ],
)
```

## See also

- [Modulation without cables](../learn/modulation-without-cables.md)
- [Clamp](core.level.clamp.md)
- [Remap](core.level.remap.md)
- [Reading a module face](../learn/reading-a-module-face.md)
