# Note Variation

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Small random changes to each note: whether it plays, how late it starts, its velocity, and its pitch.

| | |
|---|---|
| ID | `core.note.variation` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Note |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The pitch of each note. 0 is middle C. |
| **Gate** (`gate`) | gate | 0 | Each rise is a note, varied when it rises. |
| **Velocity** (`velocity`) | modulation | 1 | The velocity of each note. |
| **Reset** (`reset`) | gate | transport reset | A rising edge starts the random choices again from the seed. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | bipolar | The input pitch, moved by the note's scale steps. |
| **Gate** (`gate`) | gate | unipolar | High while a note that plays sounds, late by its delay. |
| **Velocity** (`velocity`) | modulation | bipolar | The input velocity, lowered by the note's share. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Chance** (`chance`) | 0 to 1 (shown as 0% to 100%) | 100% | How likely each note is to play. |
| **Delay** (`delay`) | 0, or 1 ms to 0.25 s, logarithmic | 0 s | Each note starts up to this much later. |
| **Velocity** (`velocity`) | 0 to 1 (shown as 0% to 100%) | 25% | Lowers each note's velocity by up to this share. |
| **Scale steps** (`scale_steps`) | 0 to 7, whole numbers | 0 | Moves each note by up to this many notes of the scale, up or down. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the sequence of changes. The same seed plays the same way each time. |
| **Scale** (`scale`) | Patch or Own | Patch | Patch: scale steps follow the patch's scale. Own: this module's own scale, over the patch tuning. |

## Panel

19 by 9 grid units.

- Note picture face, with handles on **Delay** (`delay`)
- Knob: **Chance** (`chance`)
- Knob: **Delay** (`delay`)
- Knob: **Velocity** (`velocity`)
- Number: **Scale steps** (`scale_steps`)
- Number: **Seed** (`seed`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Put it after a note source to make a part less exact: some notes drop out, some start a little late, some are softer, and some move a step in key. The seed makes the same patch play the same way each time it loads. It runs once per voice, and each voice varies on its own.

- **Each note is decided when its gate rises,** and keeps its changes until it ends. A turned knob reaches the next note.
- **Chance** is how likely each note is to play. A note that does not play leaves every output as it was. Every note draws all four of its random numbers, so lowering Chance does not change the notes that still play.
- **Delay** starts each note up to this much later, and ends it the same time later, so it keeps its length. If a late note is still sounding when the next one starts, it ends first, with a one-sample gap, so an envelope after it starts again.
- **For a loose chord with a steady line,** leave Delay at 0 and put [Strum](core.note.strum.md) before this module, with a Time of a few milliseconds and Direction on Random. Strum keeps the first note of each chord on time and never delays a single note. A chord played by hand is already loose, so Strum leaves it as it is.
- **Velocity** lowers each note's velocity by up to this share. It never makes a note louder. A new Note Variation has it at 25% and changes nothing else.
- **Scale steps** moves each note up or down by up to this many notes of the scale. **Scale** picks the patch's scale or an own one, as on [Pitch Math](core.pitch.math.md). The Pitch output moves when the input note rises, before a late note's gate.
- **Reset** starts the random choices again from the seed, so a pattern can repeat each bar. It does not end a note.
- With Chance at 100% and every other amount at 0, the outputs are the inputs, so the module can wait in a patch until a part needs it.

## Example patch

A clock plays a random melody in C major. Note Variation drops a few notes, lets others drag a little, and moves some a step in key; its Velocity output sets each note's level.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Loose melody"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.clock@2"),
        PatchModule(id: 2, kind: "core.pitch.scale@1", data: {
            "scales": Pattern(lanes: [
                Steps(on: [0, 2, 4, 5, 7, 9, 11]),
            ]),
        }),
        PatchModule(id: 3, kind: "core.mod.random@1", params: {"low": -0.05, "high": 0.1}),
        PatchModule(id: 4, kind: "core.pitch.quantise@1"),
        PatchModule(id: 5, kind: "core.note.variation@1", params: {"chance": 0.8, "delay": 0.03, "velocity": 0.5, "scale_steps": 1}),
        PatchModule(id: 6, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 7, kind: "core.mod.envelope@1", params: {"release": 0.3}),
        PatchModule(id: 8, kind: "core.level.amplifier@1", params: {"gain": 0.2}),
        PatchModule(id: 9, kind: "core.level.amplifier@1"),
        PatchModule(id: 10, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "trigger"), to: (3, "trigger")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (1, "gate"), to: (5, "gate")),
        PatchCable(from: (5, "pitch"), to: (6, "pitch")),
        PatchCable(from: (5, "gate"), to: (7, "gate")),
        PatchCable(from: (6, "out"), to: (8, "in")),
        PatchCable(from: (7, "out"), to: (8, "level")),
        PatchCable(from: (8, "out"), to: (9, "in")),
        PatchCable(from: (5, "velocity"), to: (9, "level")),
        PatchCable(from: (9, "out"), to: (10, "in")),
    ],
)
```

## See also

- [Note effects spec](../design/note-effects.md#note-variation-mt-note-05)
- [Repeatable randomness](../learn/repeatable-randomness.md)
- [Chance](core.gate.chance.md)
