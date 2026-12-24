# Quantise to Clock

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Holds a trigger or a gate until the next grid point, so a launch lands on time. In Phase mode with no phase cable, the grid is the bar line, or each part of the bar set by Steps.

| | |
|---|---|
| ID | `core.clock.quantise` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Clock |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | 0 | The event to hold. A rising edge waits for the next grid point, and a gate ends on one too. |
| **Phase** (`phase`) | phase | bar phase | The grid: a grid point each time the phase enters one of its steps. A cable here sets the grid in either mode. With no cable, Phase mode follows the bar and waits while the transport is stopped. |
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
| **Source** (`source`) | Phase or Clock | Phase | Phase: the grid comes from the phase. Clock: each clock is a grid point. A cable in Phase always wins: it sets the grid in both modes. |
| **Steps** (`steps`) | 1 to 64, whole numbers | 1 | How many grid points each cycle of the phase has: 1 is each bar line with no cable, 4 each beat of a bar of 4/4. |

## Panel

13 by 3 grid units.

- Select: **Source** (`source`)
- Number: **Steps** (`steps`)
- Light: **Waiting** (`waiting`): Lit while an event waits for the next grid point.
- Light: **Fired** (`fired`): Flashes when an event goes through.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Quantise to Clock when an event arrives at any moment but should land on the beat or the bar: a button pressed by hand, a gate from another patch, a random trigger. The event waits, the Waiting light shows it, and it goes out on the next grid point.

With no cable in Phase the grid is the bar line, split into Steps parts: Steps 4 in 4/4 is each beat. Patch a phase to use its cycle instead. In Clock mode each clock is a grid point. A cable in Phase always wins over Source: it sets the grid in both modes, and Source and Clock are not used while it is connected. A gate keeps its length in whole grid steps: it rises on the grid point after it rises, and falls on the grid point after it falls. Reset drops an event that is waiting.

## Example patch

A slow LFO square, which has no link to the tempo, lands its hits on the beat.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Launch on the Beat"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 7, kind: "core.mod.lfo@1", params: {"rate": 1.3, "shape": "Square"}),
        PatchModule(id: 2, kind: "core.clock.quantise@1", params: {"steps": 4}),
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
