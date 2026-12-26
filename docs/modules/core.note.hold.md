# Note Hold

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Sets or scales how long notes last, or keeps them sounding after the keys are released.

| | |
|---|---|
| ID | `core.note.hold` |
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
| **Hold** (`hold`) | gate | 0 | While high, notes keep sounding after they end, until it falls. |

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
| **Length mode** (`length_mode`) | From input, Seconds, Notes, or Scaled | From input | From input: notes end with their keys. Seconds and Notes: each lasts the set length. Scaled: each lasts Factor times its key's length. |
| **Length** (`length`) | 0.001 to 10 s, logarithmic | 0.25 s | How long each note lasts. |
| **Note length** (`note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/4 | How long each note lasts, as a note length at the tempo when it starts. |
| **Factor** (`factor`) | 1 to 8 | 2 | How many times longer than its key each note lasts. |
| **Latch** (`latch`) | Off or On | Off | On: notes keep sounding after their keys are released, until the next key is pressed. |
| **Voices** (`voices`) | 1 to 16, whole numbers | 8 | Number of simultaneous voices. |
| **Mode** (`mode`) | Oldest, Quietest, Legato, or Retrigger | Oldest | How notes steal voices, or how a single voice articulates notes. |

## Panel

16 by 10 grid units.

- Note picture face, with handles on **Length** (`length`), **Note length** (`note`), **Factor** (`factor`)
- Select: **Length mode** (`length_mode`)
- Select: **Mode** (`mode`)
- Knob: **Length** (`length`)
- Select: **Note length** (`note`)
- Knob: **Factor** (`factor`)
- Number: **Voices** (`voices`)
- Toggle: **Latch** (`latch`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Put it between a note source and a synth to change how long notes last. It reads every voice of the bundle and plays the notes on its own voices, so a note can go on sounding after the key that started it is free again.

- **Length mode** picks what ends a note: its key (From input), a set time (Seconds), a note length at the tempo (Notes), or its key's length times **Factor** (Scaled).
- **Hold** is a sustain pedal. Patch a MIDI controller on controller 64 to it, and released notes ring until the pedal comes up.
- **Latch** keeps the notes of the last chord sounding after the hands leave the keys, until the next chord. Before an arpeggiator, it keeps a pattern going.
- A key pressed again on a note that still sounds restarts that note instead of playing it twice.

## Example patch

Notes from a MIDI keyboard with a sustain pedal on controller 64, each held twice as long as its key.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Pedal and long notes"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.io.midi-controller@1", params: {"controller": 64, "smoothing": 0}),
        PatchModule(id: 3, kind: "core.note.hold@1", params: {"length_mode": "Scaled", "factor": 2}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 5, kind: "core.mod.envelope@1", params: {"release": 0.5}),
        PatchModule(id: 6, kind: "core.level.amplifier@1", params: {"gain": 0.2}),
        PatchModule(id: 7, kind: "core.voice.merge@1"),
        PatchModule(id: 8, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (3, "pitch")),
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (1, "velocity"), to: (3, "velocity")),
        PatchCable(from: (2, "out"), to: (3, "hold")),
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

- [Note effects spec](../design/note-effects.md#note-hold-mt-note-06)
- [Gate Shaper](core.gate.shaper.md)
- [Voices and polyphony](../learn/voices-and-polyphony.md)
