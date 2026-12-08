# Note Variation

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Small random changes to each note: whether it plays, how late it starts, its velocity, and its pitch.

| | |
|---|---|
| ID | `loom.note.variation` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Note |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The pitch of each note. 0 is middle C. |
| **Gate** (`gate`) | gate | 0 | Each rise is a note, varied when it rises. |
| **Velocity** (`velocity`) | modulation | 1 | The velocity of each note. |
| **Reset** (`reset`) | gate | 0 | A rising edge starts the random choices again from the seed. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | bipolar | The input pitch, moved by the note's scale steps. |
| **Gate** (`gate`) | gate | unipolar | High while a note that plays sounds, late by its delay. |
| **Velocity** (`velocity`) | modulation | bipolar | The input velocity, lowered by the note's share. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Chance** (`chance`) | 0 to 100% | 100% | How likely each note is to play. |
| **Delay** (`delay`) | 0, or 1 ms to 0.25 s, logarithmic | 0 s | Each note starts up to this much later. |
| **Velocity** (`velocity`) | 0 to 100% | 0% | Lowers each note's velocity by up to this share. |
| **Scale steps** (`scale_steps`) | 0 to 7, whole numbers | 0 | Moves each note by up to this many notes of the scale, up or down. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the sequence of changes. The same seed plays the same way each time. |
| **Scale** (`scale`) | Patch or Own | Patch | Patch: scale steps follow the patch's scale. Own: this module's own scale, over the patch tuning. |

## Panel

10 by 5 grid units.

- Knob: **Chance** (`chance`)
- Knob: **Delay** (`delay`)
- Knob: **Velocity** (`velocity`)
- Number: **Scale steps** (`scale_steps`)
- Number: **Seed** (`seed`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
