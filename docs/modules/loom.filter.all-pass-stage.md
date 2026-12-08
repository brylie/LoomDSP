# All-Pass Stage

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Passes every frequency at the same level and shifts their phase around a frequency set by pitch. Chain several and mix with the dry signal for a phaser.

| | |
|---|---|
| ID | `loom.filter.all-pass-stage` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to shift in phase. |
| **Frequency** (`frequency`) | pitch | 0 | Moves the frequency as pitch: each +0.1 raises it one octave. An LFO here sweeps a phaser. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The input at the same level, with its phase shifted. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Order** (`order`) | First or Second | First | First turns the phase up to half a cycle, Second up to a whole cycle. |
| **Frequency** (`frequency`) | 20 to 20000 Hz, logarithmic | 1000 Hz | Where the phase shift is half its total: 90 degrees in First, 180 in Second. |
| **Resonance** (`resonance`) | 0 to 1 | 0.2 | Narrows the range of frequencies over which the phase turns. |

## Panel

7 by 5 grid units.

- Select: **Order** (`order`)
- Knob: **Frequency** (`frequency`)
- Knob: **Resonance** (`resonance`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
