# Function generator

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A rise to 1 and a fall back to its input, started by a trigger or looped, that slews its input while nothing runs.

| | |
|---|---|
| ID | `loom.mod.function-generator` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | 0 | Going high starts a rise from the present level; held high, the level stays at the top. |
| **In** (`in`) | modulation | 0 | Where a fall goes, and what the output follows, slewed, while nothing runs. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The level. |
| **Rising** (`rising`) | gate | unipolar | High during a rise and while the level holds the top. |
| **End** (`end`) | gate | unipolar | One short pulse when a fall reaches its target. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Rise** (`rise`) | 0.0005 to 10 s, logarithmic | 0.01 s | Time to rise to 1 from where the level is. |
| **Fall** (`fall`) | 0.0005 to 10 s, logarithmic | 0.2 s | Time to fall from 1 to the input; while nothing runs, the time the slew takes to fall by 1. |
| **Rise note** (`rise_note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/16 | The rise time as a note at the tempo. |
| **Fall note** (`fall_note`) | 4 bars, 4 bars dotted, 4 bars triplet, 2 bars, 2 bars dotted, 2 bars triplet, 1 bar, 1 bar dotted, 1 bar triplet, 1/2, 1/2 dotted, 1/2 triplet, 1/4, 1/4 dotted, 1/4 triplet, 1/8, 1/8 dotted, 1/8 triplet, 1/16, 1/16 dotted, 1/16 triplet, 1/32, 1/32 dotted, or 1/32 triplet | 1/4 | The fall time as a note at the tempo. |
| **Time mode** (`time_mode`) | Seconds or Notes | Seconds | Whether the rise and fall are set in seconds or as notes at the tempo. |
| **Curve** (`curve`) | -1 to 1 | 0 | Bends the rise and the fall. 0 is straight, above 0 starts fast with a slow tail, below 0 starts slow. |
| **After** (`after`) | Fall or Hold | Fall | What follows the top: Fall goes back to the input; Hold stays at 1 until the next trigger. |
| **Loop** (`loop`) | Off or On | Off | Starts a new rise whenever nothing runs, so the level cycles between the input and 1. |

## Panel

15 by 12 grid units.

- Shape preview: **Shape** (`out`) (read-only)
- Select: **Time mode** (`time_mode`)
- Select: **After** (`after`)
- Toggle: **Loop** (`loop`)
- Knob: **Rise** (`rise`)
- Knob: **Fall** (`fall`)
- Select: **Rise note** (`rise_note`)
- Select: **Fall note** (`fall_note`)
- Knob: **Curve** (`curve`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
