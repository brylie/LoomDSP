# Low-Pass Gate

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Closes a low-pass filter and an amplifier together with one control, so a sound gets darker as it gets quieter. Strike it with a trigger for a pluck.

| | |
|---|---|
| ID | `loom.filter.low-pass-gate` |
| Version | 1 |
| Family | Filters and effects |
| Category | Filter |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The audio to pass through the gate. |
| **Open** (`open`) | modulation | 0 | Adds to Open, as a share: +1 opens the gate fully. An envelope goes here. |
| **Trigger** (`trigger`) | gate | 0 | A rising edge strikes the gate: it opens fully, then closes over Decay. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The gated audio: darker and quieter as the gate closes. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Both, Filter only, or Amplifier only | Both | Both closes the filter and the amplifier together. Filter only keeps the level; Amplifier only keeps the brightness. |
| **Open** (`open`) | 0 to 100% | 0% | How far the gate is open. At 0% it is closed and silent in Both. |
| **Decay** (`decay`) | 0.01 to 5 s, logarithmic | 0.4 s | How long a strike takes to close the gate, to -60 dB. |
| **Resonance** (`resonance`) | 0 to 1 | 0 | Boosts the frequencies near the filter's cutoff. High values ring. |

## Panel

11 by 5 grid units.

- Select: **Mode** (`mode`)
- Knob: **Open** (`open`)
- Knob: **Decay** (`decay`)
- Knob: **Resonance** (`resonance`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
