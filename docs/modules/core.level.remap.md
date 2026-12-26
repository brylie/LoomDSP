# Remap

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Maps a range of input values onto a range of output values; with the defaults it turns bipolar into unipolar.

| | |
|---|---|
| ID | `core.level.remap` |
| Version | 1 |
| Family | Level and routing |
| Category | Level |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The signal to map. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The input mapped onto the output range, in a straight line; it is not limited to that range. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **In low** (`in_low`) | -10 to 10. Control ranges -0.1 to 0.1, -1 to 1, 0 to 1, -5 to 5, 0 to 5, -10 to 10, 0 to 10 (default -1 to 1) | -1 | The input value that gives Out low. |
| **In high** (`in_high`) | -10 to 10. Control ranges -0.1 to 0.1, -1 to 1, 0 to 1, -5 to 5, 0 to 5, -10 to 10, 0 to 10 (default -1 to 1) | 1 | The input value that gives Out high. |
| **Out low** (`out_low`) | -10 to 10. Control ranges -0.1 to 0.1, -1 to 1, 0 to 1, -5 to 5, 0 to 5, -10 to 10, 0 to 10 (default -1 to 1) | 0 | What the output is when the input is at In low. |
| **Out high** (`out_high`) | -10 to 10. Control ranges -0.1 to 0.1, -1 to 1, 0 to 1, -5 to 5, 0 to 5, -10 to 10, 0 to 10 (default -1 to 1) | 1 | What the output is when the input is at In high; put it below Out low to flip the signal. |

## Panel

17 by 8 grid units.

- Number line face, with handles on **In low** (`in_low`), **In high** (`in_high`), **Out low** (`out_low`), **Out high** (`out_high`)
- Number: **In low** (`in_low`)
- Number: **In high** (`in_high`)
- Number: **Out low** (`out_low`)
- Number: **Out high** (`out_high`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Remap when you know the range a signal has and the range you want. Set In low and In high to the ends of the signal, and Out low and Out high to the ends you want: In low becomes Out low, In high becomes Out high, and every value between them keeps its place.

The defaults turn a signal from -1 to 1 into one from 0 to 1. Cross the output ends, Out low above Out high, to turn the signal upside down on the way. Remap does not limit its output: a value past the input range lands past the output range. Put a Clamp after it to keep it inside.

Scale does the same with a factor and an offset. Use Remap when the ends are easier to think about than the factor.

Clamp sets its two limits with one range control, but Remap has four ends, because Out high may sit below Out low.

## Example patch

An LFO swings the level of a saw between 0.3 and 1, a slow tremolo that never goes silent.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Tremolo Range"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 4}),
        PatchModule(id: 2, kind: "core.level.remap@1", params: {"out_low": 0.3, "out_high": 1}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 4, kind: "core.level.amplifier@1"),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (4, "level")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Depth and Offset](core.level.depth-offset.md)
- [Clamp](core.level.clamp.md)
- [Reading a module face](../learn/reading-a-module-face.md)
