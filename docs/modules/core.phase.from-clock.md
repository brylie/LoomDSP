# Clock to Phase

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Turns a steady clock's triggers into a phase, one cycle per trigger. Patch Phase Scale and Phase Trigger after it to multiply the clock.

| | |
|---|---|
| ID | `core.phase.from-clock` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Clock** (`clock`) | gate | 0 | The triggers to follow. The time between the last two sets the speed. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | Rises from 0 to 1 over each clock period. It holds below 1 when the next trigger is late. |
| **Running** (`running`) | gate | unipolar | High while the clock runs. Goes low after two periods with no trigger. |

## Parameters

None.

## Panel

11 by 4 grid units.

- Phase ring face
- Light: **Running** (`running`): Lit while the clock runs.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it when a clock arrives as triggers, from a drum machine or from another module, and you want more than its triggers. As a phase it can be multiplied, shifted, bent, and read by anything with a phase input.

To multiply a clock, patch **Phase** into [Phase Scale](core.phase.ratio.md), then into [Phase Trigger](core.phase.trigger.md). Multiply by 4, and it fires four times per trigger.

## It needs a steady clock

It cannot know when the next trigger comes, so it takes the last gap as the next one.

- **A clock that slows down:** the phase waits just below 1 until the trigger comes. So no early trigger is made.
- **A clock that speeds up:** the trigger sends the phase back to 0 before it reaches the end. So the last steps of a multiplied clock are skipped.
- **A clock that doubles its speed:** the phase goes back from below a half, which is too small a jump to be a wrap. So Phase Trigger does not fire on that trigger, and a Phase Scale with **Divide** is one cycle behind from then on.
- **A swung clock, or one with a trigger missing,** is slow and fast by turns, so it skips and waits by turns. Swing the phase after this module instead.
- **Two triggers close together,** as from a switch that bounces, make a very short period. **Running** goes low, and the phase starts again from the next trigger.

## Starting and stopping

It needs two triggers to know the speed. Until the second one, **Phase** is 0 and **Running** is low.

After two periods with no trigger, **Running** goes low and **Phase** holds where it is. The next trigger sets it to 0 and starts measuring again.

A Phase Trigger on **Phase** fires on each wrap, and the phase wraps from the third trigger on. So on a first start, neither the first nor the second trigger gives a hit on its own beat. Phase Trigger does fire once on the very first frame, because the phase is exactly 0 there. After a stop, the phase waits near the end of its cycle, so the first trigger gives a hit and the second does not.

## Example patch

Four hi-hat hits for each trigger of a clock. A slow square wave stands in for the clock.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Four to One"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"rate": 2, "shape": "Square"}),
        PatchModule(id: 2, kind: "core.phase.from-clock@1"),
        PatchModule(id: 3, kind: "core.phase.ratio@1", params: {"multiply": 4}),
        PatchModule(id: 4, kind: "core.phase.trigger@1"),
        PatchModule(id: 5, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.05}),
        PatchModule(id: 6, kind: "core.osc.noise@1"),
        PatchModule(id: 7, kind: "core.level.amplifier@1"),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "clock")),
        PatchCable(from: (2, "phase"), to: (3, "phase")),
        PatchCable(from: (3, "phase"), to: (4, "phase")),
        PatchCable(from: (4, "trigger"), to: (5, "gate")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (5, "out"), to: (7, "level")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md)
- [Phase Scale](core.phase.ratio.md)
- [Phase Trigger](core.phase.trigger.md)
- [Clock](core.clock.clock.md), for the patch's own tempo
