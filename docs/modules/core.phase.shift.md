# Phase Shift

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Moves a phase along its cycle, at the same speed. Trigger then fires at a chosen point of the input's cycle.

| | |
|---|---|
| ID | `core.phase.shift` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | The phase to move. With no cable, it follows the bar. |
| **Offset** (`offset`) | modulation | 0 | Added to the Offset knob, in cycles. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | The input phase, moved by the offset and wrapped to 0 to 1. |
| **Trigger** (`trigger`) | gate | unipolar | Fires each time the moved phase starts its cycle, so Offset sets the point of the input's cycle where it fires. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Offset** (`offset`) | -1 to 1 | 0 | How far to move the phase, in cycles. |

## Panel

11 by 8 grid units.

- Phase ring face, with handles on **Offset** (`offset`)
- Knob: **Offset** (`offset`)
- Light: **Fired** (`fired`): Flashes each time the trigger fires.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to fire at a chosen point of a cycle. **Trigger** fires where the shifted phase wraps: at an **Offset** of -0.3 it fires as the input passes 0.3, in either direction. Turning **Offset** never fires it. See [crossing a point](../learn/phase-and-cycles.md#crossing-a-point-shift-then-detect).

It also moves one part of a patch against another that shares the same phase, so two waves or two rhythms stay locked with a fixed gap between them. The speed never changes.

With nothing on **Phase**, it follows the bar, and it holds when the transport stops.

## Example patch

Two sines that share one phase, a quarter of a cycle apart, one on each side.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Quarter Cycle Apart"),
    modules: [
        PatchModule(id: 1, kind: "core.phase.generator@1"),
        PatchModule(id: 2, kind: "core.phase.shift@1", params: {"offset": 0.25}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 5, kind: "core.mix.mixer@1"),
        PatchModule(id: 6, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "phase"), to: (2, "phase")),
        PatchCable(from: (1, "phase"), to: (3, "phase")),
        PatchCable(from: (2, "phase"), to: (4, "phase")),
        PatchCable(from: (3, "out"), to: (5, "in1")),
        PatchCable(from: (4, "out"), to: (5, "in2")),
        PatchCable(from: (5, "out"), to: (6, "in")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md)
- [Phase Mirror](core.phase.mirror.md)
- [Reading a module face](../learn/reading-a-module-face.md)
