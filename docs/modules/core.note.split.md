# Note Split

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A note filter with two ways out: passes notes inside a pitch and velocity range on one gate, and the rest on another.

| | |
|---|---|
| ID | `core.note.split` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Note |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The pitch of each note, tested when its gate rises. 0 is middle C. |
| **Gate** (`gate`) | gate | 0 | Each rise is a note, sent to one output until the gate falls. |
| **Velocity** (`velocity`) | modulation | 1 | The velocity of each note, tested when its gate rises. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Gate** (`gate`) | gate | unipolar | High for each note inside both ranges. |
| **Rest** (`rest`) | gate | unipolar | High for each note outside a range. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Lowest note** (`lowest_note`) | -60 to 67 (shown as C−1 to G9) | C−1 | The lowest note that passes, in semitones from middle C. |
| **Highest note** (`highest_note`) | -60 to 67 (shown as C−1 to G9) | G9 | The highest note that passes, in semitones from middle C. |
| **Lowest velocity** (`lowest_velocity`) | 0 to 1 (shown as 0% to 100%) | 0% | The softest velocity that passes. |
| **Highest velocity** (`highest_velocity`) | 0 to 1 (shown as 0% to 100%) | 100% | The loudest velocity that passes. |

## Panel

11 by 6 grid units.

- Range: **Lowest note** (`lowest_note`) to **Highest note** (`highest_note`)
- Range: **Lowest velocity** (`lowest_velocity`) to **Highest velocity** (`highest_velocity`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Put it after a note source to send some notes one way and the rest another: low notes to a bass and high ones to a lead, or soft notes to one sound and hard ones to another. It runs once per voice, so a whole chord is split note by note.

- **A note is tested when its gate rises,** on its pitch and its velocity, and keeps its output until the gate falls. A note that glides out of the range while it sounds stays where it went.
- **Gate** is high for a note inside both ranges, and **Rest** for a note outside either. The pitch and velocity cables go to both sounds unchanged; only the gates differ.
- **Notes** is the pitch range, in semitones from middle C, and **Velocity** the velocity range. Their defaults pass every note. A turned range reaches the next note. The arrow keys move a range end by about 1.27 semitones, so for an exact note type a whole number in the inspector.
- MIDI Note gives one bundle per MIDI channel, so to split by channel use one MIDI Note module for each.

## Example patch

A random melody over two octaves, snapped to the patch scale: notes below middle C play a sine bass, and the rest a saw.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Bass and lead split"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.clock@2"),
        PatchModule(id: 2, kind: "core.mod.random@1", params: {"low": -0.1, "high": 0.1}),
        PatchModule(id: 3, kind: "core.note.split@1", params: {"lowest_note": -60, "highest_note": -1}),
        PatchModule(id: 4, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 5, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 6, kind: "core.mod.envelope@1", params: {"release": 0.2}),
        PatchModule(id: 7, kind: "core.mod.envelope@1", params: {"release": 0.2}),
        PatchModule(id: 8, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 9, kind: "core.level.amplifier@1", params: {"gain": 0.15}),
        PatchModule(id: 10, kind: "core.mix.mixer@1"),
        PatchModule(id: 11, kind: "core.io.audio-out@1"),
        PatchModule(id: 12, kind: "core.pitch.quantise@1"),
    ],
    cables: [
        PatchCable(from: (1, "trigger"), to: (2, "trigger")),
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "out"), to: (12, "in")),
        PatchCable(from: (12, "out"), to: (3, "pitch")),
        PatchCable(from: (12, "out"), to: (4, "pitch")),
        PatchCable(from: (12, "out"), to: (5, "pitch")),
        PatchCable(from: (3, "gate"), to: (6, "gate")),
        PatchCable(from: (3, "rest"), to: (7, "gate")),
        PatchCable(from: (4, "out"), to: (8, "in")),
        PatchCable(from: (6, "out"), to: (8, "level")),
        PatchCable(from: (5, "out"), to: (9, "in")),
        PatchCable(from: (7, "out"), to: (9, "level")),
        PatchCable(from: (8, "out"), to: (10, "in1")),
        PatchCable(from: (9, "out"), to: (10, "in2")),
        PatchCable(from: (10, "out"), to: (11, "in")),
    ],
)
```

## See also

- [Note effects spec](../design/note-effects.md#note-filter-mt-note-07)
- [MIDI Note](core.io.midi-note.md)
- [Voices and polyphony](../learn/voices-and-polyphony.md)
