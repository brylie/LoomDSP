# Logic

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Combines up to four gates with And, Or, or Xor; only inputs with a cable count. Invert gives Nand, Nor, Xnor, and Not.

| | |
|---|---|
| ID | `core.logic.logic` |
| Version | 1 |
| Family | Logic and math |
| Category | Logic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In 1** (`in1`) | gate | 0 | A gate to combine. An input with no cable is ignored, not counted as low. |
| **In 2** (`in2`) | gate | 0 | A gate to combine. An input with no cable is ignored, not counted as low. |
| **In 3** (`in3`) | gate | 0 | A gate to combine. An input with no cable is ignored, not counted as low. |
| **In 4** (`in4`) | gate | 0 | A gate to combine. An input with no cable is ignored, not counted as low. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | gate | unipolar | The result: exactly 0 or 1. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | And, Or, or Xor | And | And: all connected inputs are high. Or: any is high. Xor: an odd number are high. |
| **Invert** (`invert`) | Off or On | Off | Flips the result. |

## Panel

8 by 3 grid units.

- Select: **Mode** (`mode`)
- Toggle: **Invert** (`invert`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Logic to combine gates into one: And is high when every connected input is high, Or when any is, and Xor when an odd number are. Invert flips the result, which gives Nand, Nor, and Xnor, and Not with one input.

An input with no cable is left out, not counted as low, so you can use as many inputs as you need.

## Example patch

Combines two gate signals with an And operation to trigger an envelope only when both gates are active.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Coincidence Gate"),
    modules: [
        PatchModule(id: 1, kind: "core.control.button@1", params: {"mode": "Toggle", "on": "On"}),
        PatchModule(id: 2, kind: "core.io.midi-note@1"),
        PatchModule(id: 3, kind: "core.logic.logic@1", params: {"mode": "And", "invert": "Off"}),
        PatchModule(id: 4, kind: "core.mod.envelope@1"),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 6, kind: "core.level.amplifier@1"),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "gate"), to: (3, "in1")),
        PatchCable(from: (2, "gate"), to: (3, "in2")),
        PatchCable(from: (3, "out"), to: (4, "gate")),
        PatchCable(from: (2, "pitch"), to: (5, "pitch")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (4, "out"), to: (6, "level")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Memory](core.logic.memory.md)
