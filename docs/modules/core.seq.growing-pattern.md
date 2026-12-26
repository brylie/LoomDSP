# Growing Pattern

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A cellular automaton: plays a row of steps as gates, and each time round grows the next row by a rule over each step and its neighbours. Some rules give order, some look random, and some build moving shapes.

| | |
|---|---|
| ID | `core.seq.growing-pattern` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Sequencer |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | One cycle plays the whole row, and each wrap grows the next one. A cable here drives it in either mode. With no cable, Phase mode follows the bar and waits while the transport is stopped. |
| **Clock** (`clock`) | gate | 0 | Each rising edge moves one step, in Clock mode while the phase input has no cable. The clock that goes from the last step to the first grows the next row. |
| **Reset** (`reset`) | gate | transport reset | A rising edge goes back to the start row. In Clock mode the next clock then plays step 1. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | unipolar | Fires once on entering each live step. |
| **Gate** (`gate`) | gate | unipolar | Rises on each live step and falls after the length, or when the step ends. |
| **Grown** (`grown`) | gate | unipolar | Fires once each time a new row grows. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Source** (`source`) | Phase or Clock | Phase | Phase: the step comes from the phase. Clock: each clock moves one step, while the phase input has no cable. |
| **Steps** (`steps`) | 1 to 32, whole numbers | 16 | How many steps the playhead passes, at once. The row itself takes the new length when it next grows. In Clock mode, a playhead already past a lower value wraps at the next clock. |
| **Rule** (`rule`) | 0 to 255, whole numbers | 30 | Which of the 256 rules grows the next row: each bit says whether a step lives for one pattern of the step and its two neighbours. Read when the next row grows. |
| **Start** (`start`) | One cell or Random | One cell | The row it starts from, and goes back to on a reset or when a row dies out. One cell: step 1 alone is live. Random: each step is live with even odds, from the seed. |
| **Length** (`length`) | 0.01 to 1 (shown as 1% to 100%) | 100% | How much of each live step the gate is high, read as the step starts. At 100% live steps next to each other join into one gate; lower it, or use Trigger, to start each one again. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the random start row. The same seed gives the same rows. |

## Panel

14 by 8 grid units.

- Readout: **Row** (`row`): The newest row, steps 1 to 16: 1 for a live step, step 1 first.
- Number: **Rule** (`rule`)
- Select: **Start** (`start`)
- Number: **Steps** (`steps`)
- Select: **Source** (`source`)
- Knob: **Length** (`length`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Growing Pattern for a rhythm that keeps changing but is never random: the same rule and start row always give the same rows. With nothing patched it follows the bar, so it plays one row of sixteenths per bar and grows the next row on each bar line. Patch a phase to play the row at another speed, or set Source to Clock and step it with a clock.

Rule picks how the row grows. Each step of the next row looks at three steps of the row before: itself and its two neighbours. The row is a ring, so the first and last steps are neighbours. Some rules to try:

- **30** and **45** never settle and sound varied.
- **90** grows a nested triangle from one cell.
- **110** grows shapes that move and meet.
- **184** moves each live step along, like traffic.
- **204** keeps the row as it is, and **51** turns it inside out each time.

A rule that empties the row starts again from the start row, so the module never falls silent. This is not part of the theory: it keeps a rule like 0 or 8 from leaving a silent tile on stage. Reset goes back to the start row too, so a phrase clock on Reset makes the rows repeat every few bars.

Rule is read when the next row grows, so turning it never changes the row that is playing. Steps acts on the playhead at once: more steps play dead steps past the end of the row. With fewer steps in Clock mode, a playhead already past the new length wraps at the next clock, which grows the next row early; a playhead before it plays on. In Phase mode the phase picks the step out of the new count, and the row still grows only when the phase wraps. The row itself takes the new length when it grows: more steps add cells at the end that start dead before the rule runs, so the rule can make them live, and fewer cut it from the end.

## Example patch

Rule 30 from one cell, played as a noise hit on each live sixteenth.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Growing Rhythm"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.seq.growing-pattern@1", params: {"length": 0.5}),
        PatchModule(id: 3, kind: "core.osc.noise@1"),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.08}),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (4, "gate")),
        PatchCable(from: (3, "out"), to: (5, "in")),
        PatchCable(from: (4, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Cellular automata](../learn/cellular-automata.md)
- [Euclidean Rhythm](core.gate.euclidean.md)
- [Shift Register](core.logic.shift-register.md)
