# Phase Warp

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Speeds a phase up and slows it down inside its cycle. The cycles still line up.

| | |
|---|---|
| ID | `core.phase.warp` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | The phase to bend. With no cable, it follows the bar. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | The bent phase, from 0 to 1. |
| **Trigger** (`trigger`) | gate | unipolar | Fires at the start of each cycle. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Shape** (`shape`) | Bend, S-curve, or Skew | Bend | Bend: one end is faster. S-curve: the middle or the ends are. Skew: the halves differ in length. |
| **Amount** (`amount`) | -1 to 1 | 0 | Above 0, Bend and S-curve start slow, and Skew makes the first half longer. 0 changes nothing. |

## Panel

15 by 9 grid units.

- Shape preview: **Curve** (`phase`) (read-only)
- Select: **Shape** (`shape`)
- Knob: **Amount** (`amount`)
- Readout: **At 0.25** (`quarter`): The output where the input is a quarter through its cycle.
- Readout: **At 0.75** (`three_quarters`): The output where the input is three quarters through its cycle.
- Light: **Fired** (`fired`): Flashes each time the trigger fires.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Put it between a phase and what reads it. The cycle keeps its length, and time inside it speeds up and slows down.

- **Bend** makes a pattern slow at the start of the bar and fast at the end, or the other way with a negative **Amount**.
- **S-curve** eases a sweep in and out. With a negative amount, the sweep rushes at both ends.
- **Skew** swings: of two steps, the first is longer, or the second.

On an oscillator's phase, it changes the tone, because the wave is read unevenly.

At 0 it changes nothing. The knob's ends make the fastest part 8 times as fast.

**At 0.25** and **At 0.75** say in numbers where the curve is. With **Amount** at 0 they show 0.25 and 0.75.

**Trigger** fires at the start of each cycle, at the same moment as before the bend. Turning **Amount** never fires it.

Two of them with opposite amounts undo each other, for Bend and S-curve.

## Example patch

A beat's phase drives two hits, and the skew gives them a swing.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Swung Hits"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.clock@2", params: {"note": "1/4"}),
        PatchModule(id: 2, kind: "core.phase.warp@1", params: {"shape": "Skew", "amount": 0.4}),
        PatchModule(id: 3, kind: "core.gate.euclidean@1", params: {"steps": 2, "hits": 2}),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.06}),
        PatchModule(id: 5, kind: "core.osc.noise@1"),
        PatchModule(id: 6, kind: "core.level.amplifier@1"),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "phase"), to: (2, "phase")),
        PatchCable(from: (2, "phase"), to: (3, "phase")),
        PatchCable(from: (3, "trigger"), to: (4, "gate")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (4, "out"), to: (6, "level")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md#bending-a-phase)
- [Phase Mirror](core.phase.mirror.md)
- [Phase Shift](core.phase.shift.md)
