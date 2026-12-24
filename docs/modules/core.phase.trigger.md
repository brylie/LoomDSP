# Phase Trigger

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Fires a trigger each time the phase wraps, forward or backward.

| | |
|---|---|
| ID | `core.phase.trigger` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | The phase to watch. Each wrap fires a trigger. Unpatched, it reads the bar phase, so it fires at each bar start while the transport runs. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | unipolar | Fires once each time the phase wraps. |

## Parameters

None.

## Panel

11 by 4 grid units.

- Phase ring face

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Phase Trigger to turn the start of every cycle into a trigger, to start an envelope or step a sequence in time with an oscillator or a clock phase.

It fires when the phase wraps forward (from near 1 to near 0) or backward.

## Example patch

Fires sample-and-hold random values once per cycle of an LFO phase.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Phase Clock"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 4}),
        PatchModule(id: 2, kind: "core.phase.trigger@1"),
        PatchModule(id: 3, kind: "core.osc.noise@1"),
        PatchModule(id: 4, kind: "core.mod.sample-hold@1"),
        PatchModule(id: 5, kind: "core.osc.sine@1"),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "phase"), to: (2, "phase")),
        PatchCable(from: (2, "trigger"), to: (4, "trigger")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## Its face

Phase Trigger's face is one ring: the phase it reads, with a yellow mark at the top where it wraps and fires. The lamp in the middle lights each time it fires, so the face shows a firing once. The lamp replaces the light the panel had before. See [Reading a module face](../learn/reading-a-module-face.md).

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Phase and cycles](../learn/phase-and-cycles.md)
- [Reading a module face](../learn/reading-a-module-face.md)
