# Note Values

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Reads every voice of a chord: how many keys are held, and a gate for each note name they are on.

| | |
|---|---|
| ID | `loom.mod.note-values` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The pitch of each voice. Each note lights the name nearest it. |
| **Gate** (`gate`) | gate | 0 | The gate of each voice: a voice counts while its gate is high. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Count** (`count`) | modulation | unipolar | How many voices are held, from 0 to 16. |
| **C** (`c`) | gate | unipolar | High while a held note is on C. |
| **C#** (`c_sharp`) | gate | unipolar | High while a held note is on C#. |
| **D** (`d`) | gate | unipolar | High while a held note is on D. |
| **D#** (`d_sharp`) | gate | unipolar | High while a held note is on D#. |
| **E** (`e`) | gate | unipolar | High while a held note is on E. |
| **F** (`f`) | gate | unipolar | High while a held note is on F. |
| **F#** (`f_sharp`) | gate | unipolar | High while a held note is on F#. |
| **G** (`g`) | gate | unipolar | High while a held note is on G. |
| **G#** (`g_sharp`) | gate | unipolar | High while a held note is on G#. |
| **A** (`a`) | gate | unipolar | High while a held note is on A. |
| **A#** (`a_sharp`) | gate | unipolar | High while a held note is on A#. |
| **B** (`b`) | gate | unipolar | High while a held note is on B. |

## Parameters

None.

## Panel

12 by 4 grid units.

- Readout: **Notes** (`notes`): The note names held now.
- Readout: **Count** (`count`): How many voices are held.

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use Note values to let the chord you hold switch things. Count says how many keys are down, so a second key can open a filter or bring in a layer. Each note name has its own gate, high while any held key is on that name in any octave, so holding a C anywhere can start a drone. It reads every voice of a polyphonic cable at once, and gives one value for the whole chord.

## Keytracking

Note values reads the whole chord at once, so it has no output per voice. For keytracking, patch the pitch through Factor and Offset (`loom.level.factor-offset`) into the cutoff jack: Factor is the amount, and Offset is minus the centre pitch times the amount. The pitch cable straight into the cutoff jack is full tracking centred on middle C.

```text
MIDI Note pitch ──▶ Factor and Offset (factor 0.5, offset 0) ──▶ Filter cutoff jack
```

At factor 0.5 the cutoff moves half an octave for each octave played. Each voice gets its own copy, so every note of a chord tracks its own pitch.

## Example patch

A four-voice sine synth, and a noise layer that plays while any C is held.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Note values"),
    modules: [
        PatchModule(id: 1, kind: "loom.io.midi-note@1", params: {"voices": 4.0}),
        PatchModule(id: 2, kind: "loom.osc.sine@1"),
        PatchModule(id: 3, kind: "loom.mod.envelope@1", params: {"attack": 0.01, "release": 0.3}),
        PatchModule(id: 4, kind: "loom.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 5, kind: "loom.mod.note-values@1"),
        PatchModule(id: 6, kind: "loom.osc.noise@1"),
        PatchModule(id: 7, kind: "loom.mod.envelope@1", params: {"mode": 2.0, "attack": 0.5, "release": 1.0}),
        PatchModule(id: 8, kind: "loom.level.amplifier@1", params: {"gain": 0.1}),
        PatchModule(id: 9, kind: "loom.mix.mixer@1"),
        PatchModule(id: 10, kind: "loom.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (1, "gate"), to: (3, "gate")),
        PatchCable(from: (2, "out"), to: (4, "in")),
        PatchCable(from: (3, "out"), to: (4, "level")),
        PatchCable(from: (1, "pitch"), to: (5, "pitch")),
        PatchCable(from: (1, "gate"), to: (5, "gate")),
        PatchCable(from: (5, "c"), to: (7, "gate")),
        PatchCable(from: (6, "out"), to: (8, "in")),
        PatchCable(from: (7, "out"), to: (8, "level")),
        PatchCable(from: (4, "out"), to: (9, "in1")),
        PatchCable(from: (8, "out"), to: (9, "in2")),
        PatchCable(from: (9, "out"), to: (10, "in")),
    ],
)
```

## See also

- [Polyphony](../design/polyphony.md)
- [Modulation sources specification](../design/modulation-sources.md#note-values-mt-mod-03)
