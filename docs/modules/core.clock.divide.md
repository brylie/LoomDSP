# Clock Divide

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

With Offset 0 it fires on the first clock after the start or a reset, then once every Division clocks. Offset makes each firing later: with Division 4 and Offset 3 it fires on the 4th, 8th, and 12th clock.

| | |
|---|---|
| ID | `core.clock.divide` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Clock |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Clock** (`clock`) | gate | 0 | The clock to count. |
| **Reset** (`reset`) | gate | transport reset | Starts the count again, so the next clock is the first. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | unipolar | Fires once every Division clocks. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Division** (`division`) | 1 to 64, whole numbers | 2 | How many clocks make one firing. |
| **Offset** (`offset`) | 0 to 63, whole numbers | 0 | Makes each firing this many clocks later. Offset Division minus 1 fires on the last clock of each group. A larger offset counts as Division minus 1. |

## Panel

12 by 7 grid units.

- Bar face, with handles on **Division** (`division`), **Offset** (`offset`)
- Number: **Division** (`division`)
- Number: **Offset** (`offset`)
- Light: **Fired** (`fired`): Flashes each time the output fires.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Clock Divide to make slower rhythms from a fast clock. With Offset 0 it fires on the first trigger after the start or a reset, then on every Nth, so a division of 4 turns quarter notes into whole notes, each on the downbeat.

Offset makes each firing later by that many triggers. With Offset N minus 1 it fires on the Nth trigger, once each whole group: "loop twice, then move on" is N 2 and Offset 1. Reset starts the count again, for example on bar 1, and a trigger on the same frame is the first.

## Example patch

Divides a fast clock to trigger an envelope every 4th pulse.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Clock Divider"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 8, "shape": "Square"}),
        PatchModule(id: 2, kind: "core.clock.divide@1", params: {"division": 4, "offset": 0}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"attack": 0.005, "decay": 0.1, "sustain": 0, "release": 0.1}),
        PatchModule(id: 4, kind: "core.osc.noise@1"),
        PatchModule(id: 5, kind: "core.level.amplifier@1"),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "clock")),
        PatchCable(from: (2, "trigger"), to: (3, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Phase Ratio](core.phase.ratio.md)
