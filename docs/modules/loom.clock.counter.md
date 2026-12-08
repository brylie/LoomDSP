# Counter

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Moves one step on each trigger and starts again after the last, and after a reset the first trigger plays step 1. The phase gives the step to Step Select, a sequencer, or any module that reads a phase.

| | |
|---|---|
| ID | `loom.clock.counter` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Clock |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | 0 | Each rising edge moves one step. The first after the start or a reset plays step 1. |
| **Reset** (`reset`) | gate | 0 | A rising edge goes back to step 1, and the next trigger plays it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | The step as a phase: 0 on the first, then up by 1 / Steps for each. |
| **Wrap** (`wrap`) | gate | unipolar | Fires when a trigger moves from the last step to the first. A reset does not fire it. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Steps** (`steps`) | 1 to 64, whole numbers | 4 | How many steps it counts before it starts again. |

## Panel

12 by 2 grid units.

- Number: **Steps** (`steps`)
- Readout: **Step** (`step`): The step it is on, counted from 1.
- Light: **Wrap** (`wrapped`): Flashes each time it starts again.

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use it to move through steps with triggers: bars, the ends of loops, or presses of a button. **Phase** says which step it is on, so anything that reads a phase can follow it: [Step Select](loom.gate.step-select.md) for one gate per step, or a pattern that reads a phase.

**Wrap** fires when it starts again. Patch it into another Counter to count rounds, or into whatever should happen after N times.

## The first trigger plays step 1

After the start or a reset, the first clock plays step 1, and the second moves to step 2. Every module a clock moves one step at a time does the same, so a clock on the beat plays step 1 on the downbeat.

When the triggers mark the end of something, such as the ends of loops, make the start the first trigger too: patch the start, or the reset, into **Trigger** beside the ends. The first loop then plays, it ends, and the second loop starts.

## Reset

A reset goes back to the first step and does not fire **Wrap**. When a trigger comes on the same frame as a reset, the reset comes first, so that trigger is the first one after it.

## Wrap, not Phase Trigger, for one or two steps

A [Phase Trigger](loom.phase.trigger.md) on **Phase** fires on each wrap for three steps or more. With two steps the phase goes between 0 and 0.5, which is too small a jump to be a wrap. With one step it is always 0. Phase Scale counts wraps the same way, so it sees none either. Use **Wrap**, which always works.

## Example patch

A note that jumps every beat: four steps, read by a pitch that follows the phase.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Four Steps"),
    modules: [
        PatchModule(id: 1, kind: "loom.clock.clock@1"),
        PatchModule(id: 2, kind: "loom.clock.counter@1", params: {"steps": 4}),
        PatchModule(id: 3, kind: "loom.level.factor-offset@1", params: {"factor": 0.2}),
        PatchModule(id: 4, kind: "loom.osc.triangle@1"),
        PatchModule(id: 5, kind: "loom.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 6, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "trigger"), to: (2, "trigger")),
        PatchCable(from: (2, "phase"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "pitch")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Step Select](loom.gate.step-select.md)
- [Clock Divide](loom.clock.divide.md), which at Offset 0 fires on the first trigger after a reset, then on every Nth
- [Phase and cycles](../learn/phase-and-cycles.md)
