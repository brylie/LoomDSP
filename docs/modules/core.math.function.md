# Function

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Applies one chosen function to A, and to B where it takes two values: power, root, exponential, logarithm, rounding, absolute value, sign, minimum, maximum, mean, sine, or cosine.

| | |
|---|---|
| ID | `core.math.function` |
| Version | 1 |
| Family | Logic and math |
| Category | Math |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **A** (`a`) | modulation | 0 | The value the function applies to. Sine and Cosine read it in cycles, as a phase. |
| **B** (`b`) | modulation | 1 | The second value: the power, the root, the rounding step, or the other value. Not used by Exponential, Logarithm, Absolute, Sign, Sine, or Cosine. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The function's value. It never reaches infinity. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Function** (`function`) | Power, Root, Exponential, Logarithm, Round, Round down, Round up, Absolute, Sign, Minimum, Maximum, Mean, Sine, or Cosine | Power | Which function to apply. Power and Root keep A's sign. The roundings use B as their step. |

## Panel

7 by 3 grid units.

- Select: **Function** (`function`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Function to bend or reshape a control signal with one mathematical step: Power curves a 0 to 1 envelope or LFO, Round snaps a value to a grid, Minimum and Maximum pick between two signals, and Sine and Cosine turn a phase into a smooth wave. Power and Root keep A's sign, so a signal that swings both ways keeps doing so.

B is the second value: the power, the root, the rounding step, or the other signal. With no cable it reads 1, so Power and Root pass A unchanged, and the roundings go to whole numbers. Exponential, Logarithm, Absolute, Sign, Sine, and Cosine do not use B. No result reaches infinity.

## Example patch

A random pitch on every beat, rounded to the nearest semitone. A pitch is 0.1 per octave, so a semitone is 0.1 / 12 = 0.00833, which the Constant feeds into B.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Semitone Steps"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.clock.clock@2"),
        PatchModule(id: 3, kind: "core.mod.random@1", params: {"low": -0.1, "high": 0.1}),
        PatchModule(id: 4, kind: "core.math.constant@1", params: {"value": 0.0083333}),
        PatchModule(id: 5, kind: "core.math.function@1", params: {"function": "Round"}),
        PatchModule(id: 6, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 7, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.005, "decay": 0.3}),
        PatchModule(id: 8, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 9, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "trigger")),
        PatchCable(from: (3, "out"), to: (5, "a")),
        PatchCable(from: (4, "out"), to: (5, "b")),
        PatchCable(from: (5, "out"), to: (6, "pitch")),
        PatchCable(from: (2, "trigger"), to: (7, "gate")),
        PatchCable(from: (6, "out"), to: (8, "in")),
        PatchCable(from: (7, "out"), to: (8, "level")),
        PatchCable(from: (8, "out"), to: (9, "in")),
    ],
)
```

## See also

- [Convert](core.math.convert.md)
- [Pitch](../learn/pitch.md)
