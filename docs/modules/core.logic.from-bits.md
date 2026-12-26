# Bits to Number

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Turns one gate per bit into a number from 0 to 1: the code of the high bits, divided by 2 to the power of the bits.

| | |
|---|---|
| ID | `core.logic.from-bits` |
| Version | 1 |
| Family | Logic and math |
| Category | Logic |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Bit 1** (`bit1`) | gate | 0 | One bit: bit 1 is the lowest. |
| **Bit 2** (`bit2`) | gate | 0 | One bit: bit 1 is the lowest. |
| **Bit 3** (`bit3`) | gate | 0 | One bit: bit 1 is the lowest. |
| **Bit 4** (`bit4`) | gate | 0 | One bit: bit 1 is the lowest. |
| **Bit 5** (`bit5`) | gate | 0 | One bit: bit 1 is the lowest. |
| **Bit 6** (`bit6`) | gate | 0 | One bit: bit 1 is the lowest. |
| **Bit 7** (`bit7`) | gate | 0 | One bit: bit 1 is the lowest. |
| **Bit 8** (`bit8`) | gate | 0 | One bit: bit 1 is the lowest. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | unipolar | The number, 0 to 1. With every bit high it reads 1 minus one step, never 1. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Bits** (`bits`) | 1 to 8, whole numbers | 8 | How many bits are in use, from 1 to 8. Bits past this are ignored. |

## Panel

3 by 6 grid units.

- Lamp column face
- Number: **Bits** (`bits`)
- Readout: **Code** (`code`): The code now, from 0 to 2 to the power of the bits, less 1: bit 1 adds 1, bit 2 adds 2, and so on.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to build a number from gates. Each high bit adds its weight: **Bit 1** the smallest, 1 / 2 to the power of **Bits**, and each next bit twice the one before. The output runs from 0 to just under 1, so with every bit high it reads 1 minus one step, never 1. Bits past **Bits** are ignored.

After [Number to Bits](core.logic.to-bits.md) it gives the input back, rounded down to the number of bits. Swap or drop bit cables between the two to scramble a sequence in a way that still repeats.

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

- [Number to Bits](core.logic.to-bits.md)
- [Counter](core.clock.counter.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
