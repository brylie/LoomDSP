# Phase Mirror

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Runs a phase to its end and back within one cycle. Turn sets where it turns back, and at 0% it only runs backward.

| | |
|---|---|
| ID | `core.phase.mirror` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | The phase to mirror. With no cable, it follows the bar. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | The phase, up from 0 to almost 1 and back down. |
| **Trigger** (`trigger`) | gate | unipolar | Fires at the start of each cycle of the input, where the way out begins. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Turn** (`turn`) | 0 to 1 (shown as 0% to 100%) | 50% | Where in the cycle the phase turns back. At 100% it only runs forward, and at 0% it only runs backward. |

## Panel

11 by 8 grid units.

- Waveform face, with handles on **Turn** (`turn`)
- Knob: **Turn** (`turn`)
- Light: **Fired** (`fired`): Flashes each time the trigger fires.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to play anything that reads a phase forward, then backward: a pattern, a clip, or a slow sweep that comes back the way it went.

**Turn** is the place in the cycle where it turns back. At 50% the way out and the way back take the same time. At 75% the way out takes three quarters of the cycle and the way back a quarter, so the way back is faster.

At the ends it goes one way only. At 100% the phase passes through as it came. At 0% it runs backward: a saw falls instead of rising, and a pattern plays from its end. An input of 0 still gives 0 there, so the cycles line up.

**Trigger** fires once per cycle, as the way out starts. For an event at the turn, patch the phase from before the mirror into a [Phase Shift](core.phase.shift.md) too, with its **Offset** at minus the turn (-0.5 for a turn of 50%), and take its **Trigger**.

The output comes as close to 1 as a number can and never reaches it, because 1 is the same place as 0. [Phase Ratio](core.phase.ratio.md) at **Multiply** 2 does not do the same: it runs forward twice and never backward.

## Example patch

A pattern of five hits in eight steps, forward and then backward in each bar.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "There And Back"),
    modules: [
        PatchModule(id: 1, kind: "core.phase.mirror@1"),
        PatchModule(id: 2, kind: "core.gate.euclidean@1", params: {"steps": 8, "hits": 5}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.08}),
        PatchModule(id: 4, kind: "core.osc.noise@1"),
        PatchModule(id: 5, kind: "core.level.amplifier@1"),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "phase"), to: (2, "phase")),
        PatchCable(from: (2, "trigger"), to: (3, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md#bending-a-phase)
- [Phase Shift](core.phase.shift.md)
- [Phase Warp](core.phase.warp.md)
- [Reading a module face](../learn/reading-a-module-face.md)
