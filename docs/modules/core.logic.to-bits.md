# Number to Bits

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Turns a number from 0 to 1 into one gate per bit: the code is the number times 2 to the power of the bits, rounded down.

| | |
|---|---|
| ID | `core.logic.to-bits` |
| Version | 1 |
| Family | Logic and math |
| Category | Logic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | modulation | 0 | The number, 0 to 1. A Counter's phase or any "which one of N" value counts in binary here. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Bit 1** (`bit1`) | gate | unipolar | One bit: bit 1 is the lowest. |
| **Bit 2** (`bit2`) | gate | unipolar | One bit: bit 1 is the lowest. |
| **Bit 3** (`bit3`) | gate | unipolar | One bit: bit 1 is the lowest. |
| **Bit 4** (`bit4`) | gate | unipolar | One bit: bit 1 is the lowest. |
| **Bit 5** (`bit5`) | gate | unipolar | One bit: bit 1 is the lowest. |
| **Bit 6** (`bit6`) | gate | unipolar | One bit: bit 1 is the lowest. |
| **Bit 7** (`bit7`) | gate | unipolar | One bit: bit 1 is the lowest. |
| **Bit 8** (`bit8`) | gate | unipolar | One bit: bit 1 is the lowest. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Bits** (`bits`) | 1 to 8, whole numbers | 8 | How many bits are in use, from 1 to 8. Bits past this stay low. |

## Panel

3 by 6 grid units.

- Lamp column face
- Number: **Bits** (`bits`)
- Readout: **Code** (`code`): The code now, from 0 to 2 to the power of the bits, less 1: bit 1 adds 1, bit 2 adds 2, and so on.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to turn a step number into rhythms. A [Counter](core.clock.counter.md) of 8 steps into Number to Bits with 3 bits counts 0 to 7 in binary: **Bit 1** changes on every step, **Bit 2** on every second, and **Bit 3** on every fourth. Each bit is a gate, so each plays a rhythm of its own.

The input runs from 0 to 1, the same "which one of N" as a Counter's phase or Selector's **Select**. The code is the input times 2 to the power of **Bits**, rounded down. Bits past **Bits** stay low.

## Example patch

A Counter's steps through Number to Bits, with the bits swapped, and back to a pitch through Bits to Number.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Bits Swapped"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.clock.counter@1", params: {"steps": 8}),
        PatchModule(id: 3, kind: "core.logic.to-bits@1", params: {"bits": 3}),
        PatchModule(id: 4, kind: "core.logic.from-bits@1", params: {"bits": 3}),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 6, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "on_beat"), to: (2, "trigger")),
        PatchCable(from: (2, "phase"), to: (3, "in")),
        PatchCable(from: (3, "bit1"), to: (4, "bit3")),
        PatchCable(from: (3, "bit2"), to: (4, "bit2")),
        PatchCable(from: (3, "bit3"), to: (4, "bit1")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Bits to Number](core.logic.from-bits.md)
- [Counter](core.clock.counter.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
