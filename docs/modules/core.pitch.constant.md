# Pitch Constant

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Outputs a fixed pitch, set in semitones from middle C.

| | |
|---|---|
| ID | `core.pitch.constant` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Pitch |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | pitch | bipolar | The pitch, at 0.1 per octave. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Semitones** (`semitones`) | -48 to 48 st | 0 st | How far from middle C the pitch is. 12 is one octave up. |

## Panel

12 by 3 grid units.

- Number: **Semitones** (`semitones`)
- Readout: **Note** (`note`): The pitch at the output, as a note name and how far it is from that note.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Pitch Constant when a patch needs a fixed pitch, set in semitones from middle C: a drone, a fixed interval to add to a note, or a test tone. 12 semitones is one octave, which is 0.1 in pitch.

## Example patch

Sets an oscillator to play a fixed pitch 7 semitones above middle C.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Fixed Fifth Pitch"),
    modules: [
        PatchModule(id: 1, kind: "core.pitch.constant@1", params: {"semitones": 7}),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
```

## See also

- [Pitch at 0.1 per octave](../learn/pitch.md)
- [MIDI Note](core.io.midi-note.md)
- [Reading a module face](../learn/reading-a-module-face.md)
