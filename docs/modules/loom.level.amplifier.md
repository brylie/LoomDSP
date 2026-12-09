# Amplifier

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Scales a signal by a control signal, with a linear or exponential response.

| | |
|---|---|
| ID | `loom.level.amplifier` |
| Version | 1 |
| Family | Level and routing |
| Category | Level |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal to scale. |
| **Level** (`level`) | modulation | 1 | How loud the output is. Values below 0 count as 0. Above 1 both responses are linear: a level of 2 doubles the signal. Reads 1 while no cable is connected. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The input times the level, after the response curve, times the gain. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Gain** (`gain`) | 0 to 2 (shown as −∞ to +6.0 dB) | 0.0 dB | A fixed amount the output is multiplied by. |
| **Response** (`response`) | Linear or Exponential | Linear | How a level from 0 to 1 maps to loudness: linear, or exponential over 60 dB. Above 1 both are linear. |

## Panel

9 by 3 grid units.

- Select: **Response** (`response`)
- Knob: **Gain** (`gain`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use Amplifier to make a signal louder or quieter under control of another signal, such as an envelope or an LFO.

Level reads 1 with no cable, so the signal passes at full level until you connect something. The linear response suits control signals. The exponential response follows how we hear loudness, so it suits volume. Gain multiplies the result by a fixed amount.

## Example patch

Modulates oscillator amplitude with an LFO.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Tremolo"),
    modules: [
        PatchModule(id: 1, kind: "loom.osc.sine@1"),
        PatchModule(id: 2, kind: "loom.mod.lfo@1", params: {"rate": 5}),
        PatchModule(id: 3, kind: "loom.level.factor-offset@1", params: {"factor": 0.5, "offset": 0.5}),
        PatchModule(id: 4, kind: "loom.level.amplifier@1", params: {"response": 0}),
        PatchModule(id: 5, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (4, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## See also

- [Multiply](loom.math.multiply.md)
- [Envelope](loom.mod.envelope.md)
