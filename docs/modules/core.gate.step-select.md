# Step Select

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Divides a phase into equal steps, with one gate for each. Exactly one gate is high at a time, or none while it is not enabled.

| | |
|---|---|
| ID | `core.gate.step-select` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Gate |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | Chooses the step. With no cable, it follows the bar. |
| **Enable** (`enable`) | gate | 1 | While low, every gate is low. With no cable, it is high. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Gate 1** (`gate1`) | gate | unipolar | High while the phase is on step 1. |
| **Gate 2** (`gate2`) | gate | unipolar | High while the phase is on step 2. |
| **Gate 3** (`gate3`) | gate | unipolar | High while the phase is on step 3. In use while Steps is 3 or more; low otherwise. |
| **Gate 4** (`gate4`) | gate | unipolar | High while the phase is on step 4. In use while Steps is 4 or more; low otherwise. |
| **Gate 5** (`gate5`) | gate | unipolar | High while the phase is on step 5. In use while Steps is 5 or more; low otherwise. |
| **Gate 6** (`gate6`) | gate | unipolar | High while the phase is on step 6. In use while Steps is 6 or more; low otherwise. |
| **Gate 7** (`gate7`) | gate | unipolar | High while the phase is on step 7. In use while Steps is 7 or more; low otherwise. |
| **Gate 8** (`gate8`) | gate | unipolar | High while the phase is on step 8. In use while Steps is 8 or more; low otherwise. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Steps** (`steps`) | 2 to 8, whole numbers | 4 | How many steps the cycle has. |

## Panel

3 by 3 grid units.

- Lamp column face
- Number: **Steps** (`steps`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use it to take turns: one gate is high at a time, and the phase says which. With a [Counter](core.clock.counter.md) on **Phase**, each trigger moves to the next gate. With the bar phase, which is what it follows with no cable, the bar is split into equal steps.

Patch the gates into whatever should take its turn: the play inputs of loops, the gates of envelopes, or the **Enable** of another Step Select. That last one makes levels: parts that hold loops, and a song that holds parts.

While **Enable** is low, every gate is low. The step goes on underneath, so it comes back where the phase is, not where it left off.

With no cable on **Phase**, it follows the bar. When you stop the transport, the bar phase holds still, so one gate stays high. To turn the gates off when it stops, patch the **Playing** gate of [Transport](core.clock.transport.md) into **Enable**.

## More than 8 steps

Use two, and a third to choose between them. For 16 steps:

- Patch the phase into a third Step Select with 2 steps. Its gates go to **Enable** on the first two.
- Patch the same phase through [Phase Ratio](core.phase.ratio.md), multiplied by 2, into the first two. Each then runs through its 8 steps in half a cycle.

## A reversed phase

A phase that runs backward reaches each step from above. At the exact edge between two steps it can be on the lower one for a moment. Through [Phase Mirror](core.phase.mirror.md) at a **Turn** of 0%, a count can be one step lower than you expect for the same reason.

## Example patch

Four gates take turns on a Counter, one for each eighth note, and two of them play a noise burst.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Taking Turns"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.clock@2", params: {"note": "1/8"}),
        PatchModule(id: 2, kind: "core.clock.counter@1", params: {"steps": 4}),
        PatchModule(id: 3, kind: "core.gate.step-select@1", params: {"steps": 4}),
        PatchModule(id: 4, kind: "core.logic.logic@1", params: {"mode": "Or"}),
        PatchModule(id: 5, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.1}),
        PatchModule(id: 6, kind: "core.osc.noise@1"),
        PatchModule(id: 7, kind: "core.level.amplifier@1"),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "trigger"), to: (2, "trigger")),
        PatchCable(from: (2, "phase"), to: (3, "phase")),
        PatchCable(from: (3, "gate1"), to: (4, "in1")),
        PatchCable(from: (3, "gate3"), to: (4, "in2")),
        PatchCable(from: (4, "out"), to: (5, "gate")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (5, "out"), to: (7, "level")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Phase and cycles](../learn/phase-and-cycles.md)
- [Counter](core.clock.counter.md)
- [Phase Ratio](core.phase.ratio.md)
