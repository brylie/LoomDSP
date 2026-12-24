# Phase Mirror

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Runs a phase forward in the first half of its cycle and backward in the second, at twice the speed.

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

## Parameters

None.

## Panel

11 by 5 grid units.

- Phase ring face

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to play anything that reads a phase forward, then backward: a pattern, a clip, or a slow sweep that comes back the way it went.

It does not wrap, so a [Phase Trigger](core.phase.trigger.md) after it fires on the first frame only, if the phase starts at 0. For an event per cycle, take the phase from before the mirror. For an event at the turn, take that same phase through a [Phase Shift](core.phase.shift.md) of 0.5 into the trigger. Do not shift the mirror's output: the trigger would then fire twice per cycle, away from the turn.

The output comes as close to 1 as a number can and never reaches it, because 1 is the same place as 0. [Phase Scale](core.phase.ratio.md) at **Multiply** 2 does not do the same: it runs forward twice and never backward.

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
- [Phase Reverse](core.phase.reverse.md)
- [Phase Warp](core.phase.warp.md)
- [Reading a module face](../learn/reading-a-module-face.md)
