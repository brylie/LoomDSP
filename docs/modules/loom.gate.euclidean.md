# Euclidean Rhythm

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Spreads a number of hits as evenly as possible over a number of steps, driven by a phase or a clock. A cable in the phase input drives it in either mode.

| | |
|---|---|
| ID | `loom.gate.euclidean` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Gate |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | One cycle plays the whole pattern. A cable here drives it in either mode. With no cable, Phase mode follows the bar and waits while the transport is stopped. |
| **Clock** (`clock`) | gate | 0 | Each rising edge moves one step, in Clock mode while the phase input has no cable. |
| **Reset** (`reset`) | gate | 0 | A rising edge makes the next clock play the first step, in Clock mode while the phase input has no cable. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | unipolar | Fires once on entering each hit. |
| **Gate** (`gate`) | gate | unipolar | High for the whole of each hit step. |
| **Accent** (`accent`) | gate | unipolar | Fires once on the pattern's first hit. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Source** (`source`) | Phase or Clock | Phase | Phase: the step comes from the phase. Clock: each clock moves one step, while the phase input has no cable. |
| **Steps** (`steps`) | 1 to 32, whole numbers | 16 | How many steps the pattern has. |
| **Hits** (`hits`) | 0 to 32, whole numbers | 4 | How many of the steps are hits. Above the steps, every step is one. |
| **Rotation** (`rotation`) | 0 to 31, whole numbers | 0 | How many steps later the pattern plays. |

## Panel

12 by 10 grid units.

- Phase ring face
- Select: **Source** (`source`)
- Number: **Steps** (`steps`)
- Number: **Hits** (`hits`)
- Number: **Rotation** (`rotation`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use it for rhythms that feel musical with very little setting up. Choose how many steps and how many hits, and it spreads the hits as evenly as it can: 3 in 8 is `x..x..x.`. Then turn **Rotation** to move the pattern against the others. Two or three of these at different settings make a full, interlocking groove.

In **Phase** mode the pattern follows a phase, so with no cable it fills one bar and waits for the transport: it is silent while stopped, and after a stop or a jump it plays from the next step boundary, so no hit lands out of time. In **Clock** mode each clock moves one step. The module waits for its first clock, and **Reset** returns it to that wait, so the next clock always plays the first step.

**Trigger** fires on each hit, **Gate** is high for the whole of each hit step, and **Accent** fires on the first hit of the pattern. A change of the knobs is heard at the next step.

## Example patch

A short noise hit on 3 of 8 steps in each bar.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Three in Eight"),
    modules: [
        PatchModule(id: 1, kind: "loom.clock.transport@1"),
        PatchModule(id: 2, kind: "loom.gate.euclidean@1", params: {"steps": 8, "hits": 3}),
        PatchModule(id: 3, kind: "loom.mod.envelope@1", params: {"mode": 1, "attack": 0.001, "decay": 0.08}),
        PatchModule(id: 4, kind: "loom.osc.noise@1"),
        PatchModule(id: 5, kind: "loom.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 6, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## Its face

Euclidean Rhythm's face is a ring of steps: a hit is a filled yellow mark, a rest a hollow one, in order clockwise from the top. The step it is on is larger and white, with a yellow centre on a hit and a dark centre on a rest. In Phase mode the hand follows the phase input and the step is the one that phase falls in. In Clock mode with no cable in Phase, the module counts clock pulses, so the step and the hand come from its own count. A cable in Phase drives it in either mode. See [Reading a module face](../learn/reading-a-module-face.md).

## See also

- [Euclidean rhythms](../learn/euclidean-rhythms.md)
- [Triggers and gates](../learn/triggers-and-gates.md)
- [Phase Scale](loom.phase.ratio.md)
- [Reading a module face](../learn/reading-a-module-face.md)
