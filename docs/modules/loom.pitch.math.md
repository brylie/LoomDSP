# Pitch Math

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Moves a pitch by scale steps, octaves, semitones, or a ratio, adds a second pitch, and gives a pair spread around it.

| | |
|---|---|
| ID | `loom.pitch.math` |
| Version | 1 |
| Family | Notes and pitch |
| Category | Pitch |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | The pitch to move. 0 is middle C. |
| **Add** (`add`) | pitch | 0 | A second pitch added to the result, at 0.1 per octave. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | bipolar | The moved pitch. |
| **Low** (`low`) | pitch | bipolar | The pitch less half the spread. |
| **High** (`high`) | pitch | bipolar | The pitch plus half the spread. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Scale steps** (`scale_steps`) | -24 to 24, whole numbers | 0 | Moves the pitch along the scale by this many notes. |
| **Octave** (`octave`) | -4 to 4 oct, whole numbers | 0 oct | Moves the pitch by whole octaves. |
| **Semitones** (`semitones`) | -12 to 12 st, whole numbers | 0 st | Moves the pitch by semitones. |
| **Ratio top** (`ratio_top`) | 1 to 16, whole numbers | 1 | The top of a frequency ratio: 3 over 2 is a fifth. |
| **Ratio bottom** (`ratio_bottom`) | 1 to 16, whole numbers | 1 | The bottom of a frequency ratio: 3 over 2 is a fifth. |
| **Spread** (`spread`) | 0 to 1200 cents | 0 cents | How far apart the Low and High outputs are, centred on the pitch. |
| **Scale** (`scale`) | Patch or Own | Patch | Patch: scale steps follow the patch's scale. Own: this module's own scale, over the patch tuning. |

## Panel

15 by 5 grid units.

- Number: **Scale steps** (`scale_steps`)
- Number: **Octave** (`octave`)
- Number: **Semitones** (`semitones`)
- Number: **Ratio top** (`ratio_top`)
- Number: **Ratio bottom** (`ratio_bottom`)
- Knob: **Spread** (`spread`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
