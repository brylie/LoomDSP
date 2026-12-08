# Envelope follower

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Follows how loud a sound is and gives the level out as a control signal, with a gate while it is above a threshold.

| | |
|---|---|
| ID | `loom.mod.envelope-follower` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio, stereo | 0 | The sound to follow. A stereo cable is followed by its louder side. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | unipolar | The level, as a linear amplitude: a full-scale sine reads 1 in Peak. |
| **Gate** (`gate`) | gate | unipolar | High while the level is above the threshold; it falls 6 dB below it. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Detect** (`detect`) | Peak or RMS | Peak | Peak follows each sample's size; RMS follows the power, closer to how loud it sounds. |
| **Attack** (`attack`) | 0.0001 to 1 s, logarithmic | 0.01 s | How fast the level rises: the time to cover 63% of a step up. |
| **Release** (`release`) | 0.001 to 5 s, logarithmic | 0.15 s | How fast the level falls: the time to cover 63% of a step down. |
| **Gain** (`gain`) | −∞ to +24.0 dB | 0.0 dB | Turns the sound up or down before it is followed. |
| **Filter** (`filter`) | Off, Low-pass, Band-pass, or High-pass | Off | Chooses what part of the sound is followed: cut the highs to follow a bass, the lows to follow cymbals. |
| **Cutoff** (`cutoff`) | 20 to 20000 Hz, logarithmic | 1000 Hz | The filter's frequency. |
| **Threshold** (`threshold`) | -60 to 0 dB | -30 dB | The level above which the gate is high. |

## Panel

21 by 6 grid units.

- Select: **Detect** (`detect`)
- Select: **Filter** (`filter`)
- Level meter: **Out** (`out`)
- Knob: **Attack** (`attack`)
- Knob: **Release** (`release`)
- Knob: **Gain** (`gain`)
- Knob: **Threshold** (`threshold`)
- Knob: **Cutoff** (`cutoff`)
- Light: **Gate** (`gate`): Lit while the level is above the threshold.

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
