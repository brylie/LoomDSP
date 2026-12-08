# Note values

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

6 by 4 grid units.

- Readout: **Notes** (`names`): The note names held now.
- Readout: **Count** (`count`): How many voices are held.

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## Keytracking

Note values reads the whole chord at once, so it has no output per voice. For keytracking, patch the pitch through Factor and Offset (`loom.level.factor-offset`) into the cutoff jack: Factor is the amount, and Offset is minus the centre pitch times the amount. The pitch cable straight into the cutoff jack is full tracking centred on middle C.

```text
MIDI Note pitch ──▶ Factor and Offset (factor 0.5, offset 0) ──▶ Filter cutoff jack
```

At factor 0.5 the cutoff moves half an octave for each octave played. Each voice gets its own copy, so every note of a chord tracks its own pitch.
