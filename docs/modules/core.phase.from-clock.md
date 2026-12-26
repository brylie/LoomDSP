# Clock to Phase

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Turns a steady clock's triggers into a phase, one cycle per trigger. Patch Phase Ratio after it, and take its Trigger, to multiply the clock.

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
| **Trigger** (`trigger`) | gate | unipolar | Fires each time a clock trigger starts a cycle: on every one from the second on. |

## Parameters

None.

## Panel

11 by 4 grid units.

- Phase ring face
- Light: **Running** (`running`): Lit while the clock runs.
- Light: **Fired** (`fired`): Flashes each time the trigger fires.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Clock to Phase when a clock arrives as triggers, from a drum machine or from another module, and you want more than its triggers. As a phase, the clock can be multiplied, shifted, bent, and read by anything with a phase input.

**Try this:** patch **Phase** into [Phase Ratio](core.phase.ratio.md), set Multiply to 4, and take its **Trigger**. It fires four times for each trigger of the clock.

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
        PatchModule(id: 5, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.05}),
        PatchModule(id: 6, kind: "core.osc.noise@1"),
        PatchModule(id: 7, kind: "core.level.amplifier@1"),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "clock")),
        PatchCable(from: (2, "phase"), to: (3, "phase")),
        PatchCable(from: (3, "trigger"), to: (5, "gate")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (5, "out"), to: (7, "level")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## Why it works this way

- **It needs a steady clock.** It cannot know when the next trigger comes, so it takes the last gap as the next one.
- **When the clock slows down, it waits.** The phase holds just below 1 until the trigger comes, so nothing fires too early.
- **When the clock speeds up, it skips.** The trigger comes before the phase is at its end, so the last steps of a multiplied clock are missing. A swung clock does both by turns. Give this module a straight clock, and swing the phase after it.
- **The first trigger makes no hit.** Two triggers are needed to know the speed. So Trigger fires from the second one on.
- **It stops by itself.** After two periods with no trigger, Running goes low and the phase holds where it is.

[Phase and cycles](../learn/phase-and-cycles.md) explains the ideas, and the [design](../design/clock.md) has every rule.

## See also

- [Phase Ratio](core.phase.ratio.md)
- [Clock](core.clock.clock.md), for the patch's own tempo
