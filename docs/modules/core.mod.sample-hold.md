# Sample and Hold

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Takes the input's value on a trigger and holds it. With noise on the input, it makes stepped random values.

| | |
|---|---|
| ID | `core.mod.sample-hold` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The signal to sample. |
| **Trigger** (`trigger`) | gate | 0 | A rising edge takes a new value (Sample), or lets the input through while high (Track). |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The held value. It starts at 0. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Sample or Track | Sample | Sample: take the value on the rising edge. Track: follow the input while the trigger is high. |

## Panel

11 by 9 grid units.

- Time trace face
- Two-way box: **Mode** (`mode`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Sample and Hold to take a signal's value at a moment and keep it. With Noise on the input and a clock on Trigger, it makes a new random value on each step.

In Sample mode it takes a value on each rising edge. In Track mode it follows the input while the trigger is high and holds the last value while it is low. The output starts at 0.

## Example patch

Samples noise on every clock pulse to generate stepped random pitches.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Random Arpeggiator"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 6, "shape": "Square"}),
        PatchModule(id: 2, kind: "core.osc.noise@1"),
        PatchModule(id: 3, kind: "core.mod.sample-hold@1", params: {"mode": "Sample"}),
        PatchModule(id: 4, kind: "core.level.depth-offset@1", params: {"depth": 0.1}),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (3, "trigger")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Noise](core.osc.noise.md)
