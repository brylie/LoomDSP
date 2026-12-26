# Melody Chain

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A Markov chain of notes: a line in the patch scale, each note picked from a style (Folk, Hymn, Song, or Wide) and from what you teach it. What it learns is not saved: reopening or Panic forgets it.

| | |
|---|---|
| ID | `core.seq.melody-chain` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Sequencer |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | bar phase | One cycle plays Steps steps. A cable here drives it in either mode. With no cable, Phase mode follows the bar and waits while the transport is stopped. |
| **Clock** (`clock`) | gate | 0 | Each rising edge plays one step, in Clock mode while the phase input has no cable. |
| **Reset** (`reset`) | gate | transport reset | A rising edge goes back to the first note at the next step. It does not forget what it learned. With no cable, the transport's return to bar 1 resets it. |
| **Pitch** (`pitch`) | pitch | 0 | The notes to learn from, read as each one starts on Played, moved by octaves into the register and snapped to its nearest note. A note more than 10 octaves from middle C is not learned. |
| **Played** (`played`) | gate | 0 | The gate of the notes to learn from. While Learn is on, each rising edge learns the note on Pitch. With no cable there is nothing to learn, and the style plays. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | bipolar | The note it plays, held between steps. 0 until its first step. |
| **Gate** (`gate`) | gate | unipolar | Rises on each step and falls after the length. Low while the register has no note. |
| **Trigger** (`trigger`) | gate | unipolar | Fires once on each step that plays a note. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Source** (`source`) | Phase or Clock | Phase | Phase: the steps come from the phase. Clock: each clock plays one step, while the phase input has no cable. |
| **Steps** (`steps`) | 1 to 32, whole numbers | 8 | How many steps one phase cycle plays: 8 in a bar plays eighth notes in 4/4. |
| **Style** (`style`) | Folk, Hymn, Song, Wide, or Even | Folk | How the line moves, from published statistics of melodies. Folk: mostly steps, in a narrow range. Hymn: the smallest steps, the narrowest range. Song: steps with more room. Wide: larger leaps over a wide range. Even: every note alike, to hear what the others add. |
| **Lowest** (`lowest`) | -36 to 36 st, whole numbers | 0 st | The lowest note it plays, in semitones from middle C. |
| **Span** (`span`) | 1 to 48 st, whole numbers | 24 st | How far above Lowest it may go, in semitones. The scale's notes in this register are the notes it plays, at most 32. |
| **Learn** (`learn`) | Off or On | Off | On: each note played on Pitch and Played adds one move from the note before. Turning it on starts a new take, so no move joins two takes. |
| **Weight** (`weight`) | 0 to 64, whole numbers | 16 | How many learned moves the style counts as. At 16, sixteen learned moves out of a note weigh as much as the style. At 0, a note with learned moves plays only those. |
| **Clear** (`clear`) | 0 to 1, whole numbers, not saved | 0 | Forgets every move it learned, once per press, and the style plays on. Never saved. |
| **Length** (`length`) | 0.01 to 1 (shown as 1% to 100%) | 50% | How much of each step the gate is high, read as the step starts. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the line. The same seed, style, and moves give the same line. |
| **Scale** (`scale`) | Patch or Own | Patch | Patch: the notes follow the patch's scale. Own: this module's own notes, over the patch tuning, with every note on until you edit them. |

## Panel

15 by 18 grid units.

- Chain face
- Readout: **Degree** (`degree`): The degree of the scale it is playing, counted from 1 at the root; 0 before the first step.
- Select: **Style** (`style`)
- Number: **Seed** (`seed`)
- Number: **Steps** (`steps`)
- Toggle: **Learn** (`learn`)
- Number: **Weight** (`weight`)
- Button: **Clear** (`clear`) (momentary)
- Two-way box: **Source** (`source`)
- Knob: **Lowest** (`lowest`)
- Knob: **Span** (`span`)
- Knob: **Length** (`length`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Melody Chain for a melody that moves as real ones do. With no cables it plays a line in the patch scale at once. **Style** picks how it moves: Folk goes mostly by step, Wide leaps more, and Even treats every note alike.

It can also learn from you. Cable a line's pitch to **Pitch** and its gate to **Played**, and turn **Learn** on.

**Try this:** teach it a short riff for a few bars, and turn Learn off. It plays new lines with the moves of your riff. Turn Weight down to hear more of the riff, and up to hear more of the style.

## Example patch

A random line in the patch scale teaches Melody Chain, and Melody Chain plays a sine pluck from what it learned.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Learning Line"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.clock.clock@2", params: {"note": "1/8"}),
        PatchModule(id: 3, kind: "core.mod.random@1"),
        PatchModule(id: 4, kind: "core.pitch.quantise@1"),
        PatchModule(id: 5, kind: "core.seq.melody-chain@1", params: {"learn": "On"}),
        PatchModule(id: 6, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 7, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.005, "decay": 0.2}),
        PatchModule(id: 8, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 9, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "trigger"), to: (3, "trigger")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "out"), to: (5, "pitch")),
        PatchCable(from: (2, "trigger"), to: (5, "played")),
        PatchCable(from: (5, "pitch"), to: (6, "pitch")),
        PatchCable(from: (5, "trigger"), to: (7, "gate")),
        PatchCable(from: (6, "out"), to: (8, "in")),
        PatchCable(from: (7, "out"), to: (8, "level")),
        PatchCable(from: (8, "out"), to: (9, "in")),
    ],
)
```

## Why it works this way

- **It learns moves, not tunes.** For each note it counts which note came next, and picks the next one by those counts. So it sounds like your line without repeating it.
- **It forgets when you close the patch.** What it learned is not saved yet. Panic clears it too.
- **It learns places in the scale.** Change the key, and the moves come along. If the number of notes in its range changes, it sets the moves aside until the number matches again.
- **Learn starts a new take each time.** The last note of one take never leads into the first of the next.

[Markov chains](../learn/markov-chains.md) explains the counting and the styles, and the [design](../design/generators.md#melody-chain-mt-seq-10) has every rule.

## See also

- [Markov Learner](../../patch-library/patches/markov-learner.ron), which learns from a built-in melody
- [Scale and Tuning](core.pitch.scale.md), which sets the notes
