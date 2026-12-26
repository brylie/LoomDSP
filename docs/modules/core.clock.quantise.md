# Clock Quantise

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Holds a trigger or a gate until the next grid point, so a launch lands on time: the next bar, the next quarter note, or any note length. A phase or a clock can set the grid too.

| | |
|---|---|
| ID | `core.clock.quantise` |
| Version | 2 |
| Family | Time and rhythm |
| Category | Clock |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | 0 | The event to hold. A rising edge waits for the next grid point, and a gate ends on one too. |
| **Phase** (`phase`) | phase | bar phase | The grid: a grid point each time the phase enters one of its steps. A cable here sets the grid in every mode, with Steps grid points in each cycle. With no cable, Phase mode follows the bar and waits while the transport is stopped. |
| **Clock** (`clock`) | gate | 0 | Each rising edge is a grid point, in Clock mode while the phase input has no cable. |
| **Reset** (`reset`) | gate | 0 | A rising edge drops a held event and ends the output gate, with no trigger. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | unipolar | Fires on the grid point that lets an event through. |
| **Gate** (`gate`) | gate | unipolar | The input gate with both its edges moved to grid points. A short trigger gives one grid step. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Source** (`source`) | Notes, Phase, or Clock | Notes | Notes: a grid point at each note length, with the transport. Phase: the grid comes from the phase. Clock: each clock is a grid point. A cable in Phase always wins: it sets the grid in every mode. |
| **Steps** (`steps`) | 1 to 64, whole numbers | 1 | How many grid points each cycle of the phase has: 1 is each bar line with no cable, 4 each beat of a bar of 4/4. |
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1 bar | The time from one grid point to the next, counted from bar 1: 4 bars to 1/32, straight, dotted, or triplet. |

## Panel

15 by 3 grid units.

- Select: **Source** (`source`)
- Select: **Note length** (`note`)
- Number: **Steps** (`steps`)
- Light: **Waiting** (`waiting`): Lit while an event waits for the next grid point.
- Light: **Fired** (`fired`): Flashes when an event goes through.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Clock Quantise when an event arrives at any moment but should land on the beat or the bar: a button pressed by hand, a gate from another patch, a random trigger. The event waits, the Waiting light shows it, and it goes out on the next grid point.

**Source** says what the grid is:

- **Notes:** a grid point at each **Note length**, counted from bar 1. At 1 bar an event waits for the next bar, and at 1/4 for the next quarter note.
- **Phase:** the bar, split into **Steps** parts. Patch a phase to use its cycle instead.
- **Clock:** each clock is a grid point. A Clock with swing gives a grid with swing.

A cable in Phase always wins over Source: it sets the grid in every mode, with Steps grid points in each cycle. The tile shows Steps only when Source is Phase, so set Source to Phase when you patch one.

 A gate keeps its length in whole grid steps: it rises on the grid point after it rises, and falls on the grid point after it falls. Reset drops an event that is waiting.

## Example patch

A slow LFO square, which has no link to the tempo, lands its hits on the beat.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Launch on the Beat"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 7, kind: "core.mod.lfo@1", params: {"rate": 1.3, "shape": "Square"}),
        PatchModule(id: 2, kind: "core.clock.quantise@2", params: {"note": "1/4"}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.08}),
        PatchModule(id: 4, kind: "core.osc.noise@1"),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (7, "out"), to: (2, "trigger")),
        PatchCable(from: (2, "trigger"), to: (3, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Euclidean Rhythm](core.gate.euclidean.md)
