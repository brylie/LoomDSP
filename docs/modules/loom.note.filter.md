# Note Filter

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Passes notes inside a pitch and velocity range on one gate, and the rest on another.

| | |
|---|---|
| ID | `loom.note.filter` |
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
| **Lowest note** (`lowest_note`) | -60 to 67 st | -60 st | The lowest note that passes, in semitones from middle C. |
| **Highest note** (`highest_note`) | -60 to 67 st | 67 st | The highest note that passes, in semitones from middle C. |
| **Lowest velocity** (`lowest_velocity`) | 0 to 100% | 0% | The softest velocity that passes. |
| **Highest velocity** (`highest_velocity`) | 0 to 100% | 100% | The loudest velocity that passes. |

## Panel

6 by 4 grid units.

- Range: **Lowest note** (`lowest_note`) to **Highest note** (`highest_note`)
- Range: **Lowest velocity** (`lowest_velocity`) to **Highest velocity** (`highest_velocity`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
