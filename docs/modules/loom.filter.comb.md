# Comb Filter

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A short tuned delay that boosts or cuts a series of harmonics; with feedback near 100% it rings like a string. The frequency input adds pitch: each +0.1 raises it one octave.

| | |
|---|---|
| ID | `loom.filter.comb` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to filter. Noise or a short click makes a plucked tone. |
| **Frequency** (`frequency`) | pitch | 0 | Moves the frequency as pitch: each +0.1 raises it one octave. A note's pitch here tunes the comb to the note. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The filtered audio. Its highest peak is at the input's level. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Form** (`form`) | Peaks or Notches | Peaks | Peaks boosts the harmonics of the frequency. Notches cuts between them. |
| **Frequency** (`frequency`) | 20 to 5000 Hz, logarithmic | 220 Hz | The fundamental of the harmonic series. |
| **Feedback** (`feedback`) | -1 to 100% | 95% | How strongly the echo is fed back. Near 100% it rings; below 0 the peaks move to the odd harmonics an octave down. |
| **Depth** (`depth`) | 0 to 100% | 100% | How deep the notches are. At 100% they reach silence. |
| **Damping** (`damping`) | 0 to 100% | 0% | Darkens the echo, so the high harmonics fade first, as on a plucked string. |

## Panel

11 by 5 grid units.

- Select: **Form** (`form`)
- Knob: **Frequency** (`frequency`)
- Knob: **Feedback** (`feedback`)
- Knob: **Depth** (`depth`)
- Knob: **Damping** (`damping`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
