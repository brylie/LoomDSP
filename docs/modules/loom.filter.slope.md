# Slope Filter

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A low-pass, high-pass, or all-pass filter with a steepness from 6 to 48 dB per octave and no resonance peak. The cutoff input adds pitch: each +0.1 raises the cutoff one octave.

| | |
|---|---|
| ID | `loom.filter.slope` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |
| Fills roles | [Filter](loom.role.filter.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to filter. |
| **Cutoff** (`cutoff`) | pitch | 0 | Moves the cutoff as pitch: each +0.1 raises it one octave. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The filtered audio. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Response** (`response`) | Low-pass, High-pass, or All-pass | Low-pass | What the filter passes: below the cutoff, above it, or everything with the phase turned. |
| **Slope** (`slope`) | 6 dB/oct, 12 dB/oct, 18 dB/oct, 24 dB/oct, 36 dB/oct, or 48 dB/oct | 24 dB/oct | How steeply the filter cuts past the cutoff. The all-pass turns the phase 90 degrees at the cutoff for each 6 dB. |
| **Cutoff** (`cutoff`) | 20 to 20000 Hz, logarithmic | 1000 Hz | The frequency where the output is 3 dB down, or where the all-pass is half way round. |

## Panel

12 by 5 grid units.

- Select: **Response** (`response`)
- Select: **Slope** (`slope`)
- Knob: **Cutoff** (`cutoff`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
