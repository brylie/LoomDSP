# Chord Parts

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Gives each note of a chord its own cable, from the bass up, so the bass, the inner notes and the top can each go their own way.

| | |
|---|---|
| ID | `core.voice.parts` |
| Version | 1 |
| Family | Level and routing |
| Category | Voice |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The chord's notes, one a voice, in any order. |
| **Gate** (`gate`) | gate | 1 | Which voices hold a note: a voice counts while its gate is above 0. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Part 4** (`part4`) | pitch | bipolar | The fourth note from the bottom. With no fourth note, the last one it had. |
| **Part 4 gate** (`part4_gate`) | gate | unipolar | Part 4's gate: the gate of its note's voice, or 0 with no note. |
| **Part 3** (`part3`) | pitch | bipolar | The third note from the bottom. With no third note, the last one it had. |
| **Part 3 gate** (`part3_gate`) | gate | unipolar | Part 3's gate: the gate of its note's voice, or 0 with no note. |
| **Part 2** (`part2`) | pitch | bipolar | The second note from the bottom. With no second note, the last one it had. |
| **Part 2 gate** (`part2_gate`) | gate | unipolar | Part 2's gate: the gate of its note's voice, or 0 with no note. |
| **Bass** (`bass`) | pitch | bipolar | The lowest note. With no note, the last one it had. |
| **Bass gate** (`bass_gate`) | gate | unipolar | The bass's gate: the gate of its note's voice, or 0 with no note. |

## Parameters

None.

## Panel

15 by 0 grid units.

- Part cells face

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Chord Parts splits a chord into its parts, so each note can go its own way: the bass to a low sound, the top note to a lead, the inner notes to a pad. Patch a bundle of notes into Pitch and Gate, from [Chord](core.pitch.chord.md), the [Chord Sequencer](core.seq.chords.md) or a keyboard.

- **Which notes count.** A voice counts while its gate is above 0. The counted notes are sorted by pitch, lowest first: the lowest goes to Bass, the next to Part 2, and so on up to Part 4. Equal pitches keep their voice order.
- **More than four notes.** The lowest four are sent, and the rest are left out.
- **A part with no note** keeps the last pitch it had, with its gate at 0, so a release still sounds on the right note.
- **Ranks move on their frame.** When a note moves above another, the parts swap on that frame.
- A one-voice cable is one note, on Bass.
- **The tile** shows a cell beside each part's two outputs: orange with the note's name while the part holds a note, and dark while it does not. A screen reader hears each part's note, and how many notes were left out.

## Example patch

A minor 7 chord plays on every beat, and only its bass note goes to a sine.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "The bass of a chord"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.clock@2"),
        PatchModule(id: 2, kind: "core.pitch.chord@1", params: {"note": "A", "octave": -1, "shape": "Minor 7"}),
        PatchModule(id: 3, kind: "core.voice.parts@1"),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Sine"), params: {"shape": "Sine"}),
        PatchModule(id: 5, kind: "core.mod.envelope@1", params: {"release": 0.4}),
        PatchModule(id: 6, kind: "core.level.amplifier@1", params: {"gain": 0.2}),
        PatchModule(id: 7, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "gate"), to: (2, "gate")),
        PatchCable(from: (2, "pitch"), to: (3, "pitch")),
        PatchCable(from: (2, "gate"), to: (3, "gate")),
        PatchCable(from: (3, "bass"), to: (4, "pitch")),
        PatchCable(from: (3, "bass_gate"), to: (5, "gate")),
        PatchCable(from: (4, "out"), to: (6, "in")),
        PatchCable(from: (5, "out"), to: (6, "level")),
        PatchCable(from: (6, "out"), to: (7, "in")),
    ],
)
```

## See also

- [Chord](core.pitch.chord.md)
- [Voice Split](core.voice.split.md)
