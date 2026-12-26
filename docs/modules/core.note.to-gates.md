# Notes to Gates

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Reads the note values of a chord's voices: how many keys are held, and a gate for each note name they are on.

| | |
|---|---|
| ID | `core.note.to-gates` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Note |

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

6 by 2 grid units.

- Lamp column face
- Readout: **Count** (`count`): How many voices are held.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Notes to Gates to let the chord you hold switch things on and off.

- **Count** says how many notes are held. Send it to a filter, and more fingers make a brighter sound.
- **Each note name has a gate.** It is high while you hold that note, in any octave.

**Try this:** in the example patch, play a chord with no C in it, and then add a C. A layer of noise comes in slowly, and leaves when you let the C go.

## Example patch

A sine synth with four voices, and a layer of noise that plays while any C is held.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Note values"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1", params: {"voices": 4.0}),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"attack": 0.01, "release": 0.3}),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.25}),
        PatchModule(id: 5, kind: "core.note.to-gates@1"),
        PatchModule(id: 6, kind: "core.osc.noise@1"),
        PatchModule(id: 7, kind: "core.mod.envelope@1", params: {"mode": "AR", "attack": 0.5, "release": 1.0}),
        PatchModule(id: 8, kind: "core.level.amplifier@1", params: {"gain": 0.1}),
        PatchModule(id: 9, kind: "core.mix.mixer@1"),
        PatchModule(id: 10, kind: "core.io.audio-out@1"),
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

## Why it works this way

- **It reads the whole chord at once.** So it gives one Count and one set of gates, and not one for each voice.
- **Each pitch lights the name nearest to it.** A note that is a little out of tune still counts as its nearest name.
- **It does not do keytracking,** where a higher note opens the filter further. That needs a value for each voice. Patch the pitch into the filter's cutoff jack instead, through a Depth and Offset if you want less of it.

The [design](../design/modulation-sources.md#note-values-mt-mod-03) has every rule.

## See also

- [MIDI Note](core.io.midi-note.md)
- [Note Monitor](core.display.note-monitor.md), to see what is held
- [Triggers and gates](../learn/triggers-and-gates.md)
