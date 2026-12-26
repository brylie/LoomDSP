# Strum

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Spreads the notes of a chord in time, from low to high or high to low.

| | |
|---|---|
| ID | `core.note.strum` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Note |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The pitch of each input voice's note. 0 is middle C. |
| **Gate** (`gate`) | gate | 0 | Each rising edge starts a note on this input voice. Nothing plays without a cable here. |
| **Velocity** (`velocity`) | modulation | 1 | The velocity of each input voice's note, from 0 to 1. |
| **Pressure** (`pressure`) | modulation | 0 | The pressure of each input voice's note, from 0 to 1. It follows the note while it sounds. |
| **Timbre** (`timbre`) | modulation | 0 | The timbre of each input voice's note, from 0 to 1. It follows the note while it sounds. |
| **Level** (`level`) | modulation | 0 | The loudness of each output voice, patched back from its envelope, for Quietest stealing. |
| **Reset** (`reset`) | gate | transport reset | A rising edge starts the random order again from the seed, and Alternate again from Up. With no cable, the transport's return to bar 1 resets it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | bipolar | The pitch of this voice's note. 0 is middle C. |
| **Gate** (`gate`) | gate | unipolar | High while this voice holds a note. |
| **Velocity** (`velocity`) | modulation | unipolar | The velocity of this voice's note, from 0 to 1. |
| **Pressure** (`pressure`) | modulation | unipolar | The pressure of this voice's note, from 0 to 1. |
| **Timbre** (`timbre`) | modulation | unipolar | The timbre of this voice's note, from 0 to 1. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Time** (`time`) | 0, or 1 ms to 0.25 s, logarithmic | 0.03 s | Time between two notes of a strum. |
| **Direction** (`direction`) | Up, Down, Alternate, or Random | Up | Up: from the lowest note. Down: from the highest. Alternate: up, then down. Random: a new order for each chord. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the random orders. The same seed plays the same way each time. |
| **Voices** (`voices`) | 1 to 16, whole numbers | 8 | Number of simultaneous voices. |
| **Mode** (`mode`) | Oldest, Quietest, Legato, or Retrigger | Oldest | How notes steal voices, or how a single voice articulates notes. |

## Panel

12 by 12 grid units.

- Note picture face, with handles on **Time** (`time`)
- Select: **Direction** (`direction`)
- Select: **Mode** (`mode`)
- Knob: **Time** (`time`)
- Number: **Seed** (`seed`)
- Number: **Voices** (`voices`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Put it between a chord source and a synth to play each chord like a hand across strings: the notes start one after another instead of all at once. It reads every voice of the bundle, so it sits after Chord, MIDI Note, or a sequencer, before the synth's voices.

- **A chord is the keys that go down on one sample.** The Chord Sequencer and other sequencers send a chord that way. A chord played by hand is already spread, so each of its notes starts on its own.
- **Time** is the gap between two notes of a strum. A few tens of milliseconds sound like a guitar; a tenth of a second or more is a slow arpeggio.
- **Direction** picks low to high, high to low, the two in turn, or a new random order for each chord. **Seed** picks the random orders, and **Reset** starts them again.
- Each note still ends when its key does. A key let go before its turn never plays.

## Example patch

Four chords from a Chord Sequencer, strummed down and up in turn, on a plucked saw.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Strummed chords"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 2, kind: "core.seq.chords@1", params: {"steps": 8, "division": 2}, data: {
            "chords": Pattern(lanes: [Chords(chords: {
                0: Chord(root: Name("C"), shape: "major"),
                2: Chord(root: Name("A"), shape: "minor"),
                4: Chord(root: Name("F"), shape: "major"),
                6: Chord(root: Name("G"), shape: "major"),
            })]),
        }),
        PatchModule(id: 3, kind: "core.note.strum@1", params: {"time": 0.04, "direction": "Alternate"}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 5, kind: "core.mod.envelope@1", params: {"attack": 0.002, "decay": 0.5, "sustain": 0.2, "release": 0.4}),
        PatchModule(id: 6, kind: "core.level.amplifier@1", params: {"gain": 0.2}),
        PatchModule(id: 7, kind: "core.voice.merge@1"),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (2, "pitch"), to: (3, "pitch")),
        PatchCable(from: (2, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "velocity"), to: (3, "velocity")),
        PatchCable(from: (3, "pitch"), to: (4, "pitch")),
        PatchCable(from: (3, "gate"), to: (5, "gate")),
        PatchCable(from: (4, "out"), to: (6, "in")),
        PatchCable(from: (5, "out"), to: (6, "level")),
        PatchCable(from: (6, "out"), to: (7, "in")),
        PatchCable(from: (7, "out"), to: (8, "in")),
    ],
)
```

## See also

- [Note effects spec](../design/note-effects.md#strum-mt-note-03)
- [Chord Sequencer](core.seq.chords.md)
- [Voices and polyphony](../learn/voices-and-polyphony.md)
