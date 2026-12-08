# Fractal Noise

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Smooth random curves in layers, each twice as fast and half as tall as the last. One layer drifts; several make a jagged ridge.

| | |
|---|---|
| ID | `loom.mod.fractal-noise` |
| Version | 1 |
| Family | Modulation |
| Category | Modulation source |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Reset** (`reset`) | gate | 0 | A rising edge goes back to the start of the curve, so it plays the same way again. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | modulation | bipolar | The curve, from -1 to 1. It passes 0 at the start and at each new random slope of the first layer. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Rate** (`rate`) | 0.01 to 50 Hz, logarithmic | 0.5 Hz | How many new random slopes the first layer takes per second. Each layer after it takes twice as many. |
| **Layers** (`layers`) | 1 to 8, whole numbers | 4 | How many layers are added. One is a slow drift; more add faster, smaller wiggles on top. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the curve. The same seed gives the same curve. |

## Panel

8 by 3 grid units.

- Knob: **Rate** (`rate`)
- Number: **Layers** (`layers`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
