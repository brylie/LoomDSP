# Chord

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Makes one chord from a pitch: a root from a keyboard, a sequencer, or the Note setting, with a shape and a voicing, as four voices of pitch and gate.

| | |
|---|---|
| ID | `core.pitch.chord` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Pitch |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Root** (`root`) | pitch | 0 | The chord's root. With no cable, Note and Octave set it. |
| **Gate** (`gate`) | gate | 1 | Plays every note of the chord while high. With no cable, the notes always play. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | bipolar | The chord's notes, lowest on voice 1. A voice past the last note repeats the top note. |
| **Gate** (`gate`) | gate | unipolar | The incoming gate on each voice that holds a note, and 0 on the others. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Note** (`note`) | C, C#, D, Eb, E, F, F#, G, Ab, A, Bb, or B | C | The root's note while no cable reaches Root. |
| **Octave** (`octave`) | -4 to 4 oct, whole numbers | 0 oct | The root's octave while no cable reaches Root. Octave 0 holds middle C. |
| **Shape** (`shape`) | Major, Minor, Diminished, Augmented, Sus2, Sus4, Dominant 7, Major 7, Minor 7, Diminished 7, Minor 7 flat 5, or 6 | Major | Which notes the chord has. |
| **Inversion** (`inversion`) | 0 to 3, whole numbers | 0 | How many of the lowest notes move up an octave. |
| **Drop** (`drop`) | None, Drop 2, Drop 3, or Drop 2 and 4 | None | Moves notes down an octave, counted from the top, as an arranger opens a chord for four voices. |
| **Spread** (`spread`) | 0 to 3, whole numbers | 0 | How far the notes open up over the octaves. |

## Panel

18 by 11 grid units.

- Keyboard face
- Select: **Note** (`note`)
- Number: **Octave** (`octave`)
- Select: **Shape** (`shape`)
- Number: **Inversion** (`inversion`)
- Select: **Drop** (`drop`)
- Number: **Spread** (`spread`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Chord to turn one pitch into a chord on four voices. Set the root with Note and Octave, or patch a keyboard or a sequencer into Root, pick a Shape, and voice it: Inversion lifts the lowest notes, Drop lowers notes for an open sound, and Spread opens the chord over more octaves.

**Try this:** play the example, then raise Inversion one step at a time. The same four notes stay, and the lowest one moves to the top each time. The keyboard on the face shows where each note went.

## Example patch

A minor 7 chord, opened with Spread 1, plays on every beat of the clock.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Minor 7 on the beat"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.clock@2"),
        PatchModule(id: 2, kind: "core.pitch.chord@1", params: {"note": "A", "octave": -1, "shape": "Minor 7", "spread": 1}),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"release": 0.4}),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.1}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "gate"), to: (2, "gate")),
        PatchCable(from: (2, "pitch"), to: (3, "pitch")),
        PatchCable(from: (2, "gate"), to: (4, "gate")),
        PatchCable(from: (3, "out"), to: (5, "in")),
        PatchCable(from: (4, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## Why it works this way

- **A triad plays on three voices.** The chord's notes take voices 1 to n, lowest first. A voice above n repeats the top note with its gate at 0, so it stays silent.
- **A cable root can sit between keys.** The chord is built on the cable's exact pitch: D 14 cents sharp gives a chord 14 cents sharp. A root that is not a number holds the last chord.
- **It plays one chord, not a row.** A row of chords over time is the [Chord Sequencer](core.seq.chords.md), which shares Chord's shapes and voicing.

## See also

- [Chord Sequencer](core.seq.chords.md)
- [Pitch Math](core.pitch.math.md)
