# Constant

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Outputs a fixed value: a number, or a level in decibels (dB). Useful for gains, pitch offsets, gates, and testing.

| | |
|---|---|
| ID | `core.math.constant` |
| Version | 1 |
| Family | Logic and math |
| Category | Math |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The number set by Value, or the level as a factor: 0 dB is 1. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Unit** (`unit`) | Number or Decibels | Number | What the output is set in: a plain number, or a level in decibels. |
| **Value** (`value`) | -10 to 10. Control ranges -0.1 to 0.1, -1 to 1, 0 to 1, -5 to 5, 0 to 5, -10 to 10, 0 to 10 (default -1 to 1) | 0 | The number the output holds. |
| **Level** (`level`) | -60 to 12 dB | 0 dB | The level in decibels. 0 dB is 1.0 and -6 dB is about 0.5. |

## Panel

6 by 3 grid units.

- Number: **Value** (`value`)
- Number: **Level** (`level`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Constant when a patch needs a fixed number: a threshold for Compare, a steady value for a module input, or a test signal. For a pitch in semitones, Pitch Constant is easier.

For a fixed gain, set Unit to Decibels in the inspector: a steady level for an Amplifier or a Multiply, or a reference level to compare against. 0 dB outputs 1.0, and -6 dB outputs about 0.5.

Only the setting that is shown counts, Value or Level. The other one keeps its number and its modulation, but does nothing until you choose its unit.

## Example patch

Supplies a fixed control voltage to open a filter cutoff.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Fixed Offset"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 2, kind: "core.math.constant@1", params: {"value": 0.2}),
        PatchModule(id: 3, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "in")),
        PatchCable(from: (2, "out"), to: (3, "cutoff")),
        PatchCable(from: (3, "low_pass"), to: (4, "in")),
    ],
)
```

## See also

- [Pitch Constant](core.pitch.constant.md)
- [Amplifier](core.level.amplifier.md)
- [Convert](core.math.convert.md)
- [Reading a module face](../learn/reading-a-module-face.md)
