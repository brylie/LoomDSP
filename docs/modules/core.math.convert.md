# Convert

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Converts between decibels and level, and between pitch and frequency in Hz.

| | |
|---|---|
| ID | `core.math.convert` |
| Version | 1 |
| Family | Logic and math |
| Category | Math |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The value to convert. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The converted value. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | dB to level, Level to dB, Pitch to Hz, or Hz to pitch | dB to level | Which conversion to do: dB to level, level to dB, pitch to Hz, or Hz to pitch. |

## Panel

11 by 6 grid units.

- Number line face
- Select: **Mode** (`mode`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Convert to move between the units Kudelma signals use and the units people know: decibels and level, or pitch and frequency in Hz. Pitch uses 0.1 per octave with 0 at middle C.

## Example patch

Converts a decibel value into linear gain for an amplifier.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "dB to level"),
    modules: [
        PatchModule(id: 1, kind: "core.math.constant@1", params: {"value": -6}),
        PatchModule(id: 2, kind: "core.math.convert@1", params: {"mode": "dB to level"}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 4, kind: "core.level.amplifier@1"),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (2, "out"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Pitch at 0.1 per octave](../learn/pitch.md)
- [Amplifier](core.level.amplifier.md)
- [Reading a module face](../learn/reading-a-module-face.md)
