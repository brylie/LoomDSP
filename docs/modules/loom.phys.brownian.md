# Brownian

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A particle that wanders smoothly between two walls: random pushes move it, and drag slows it. The seed makes it repeatable.

| | |
|---|---|
| ID | `loom.phys.brownian` |
| Version | 1 |
| Family | Modulation |
| Category | Physics |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Reset** (`reset`) | gate | 0 | A rising edge puts the particle back in the middle, at rest, and starts its pushes again from the seed. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Position** (`position`) | modulation | bipolar | Where the particle is, from -1 to 1. The walls turn it back at both ends. |
| **Velocity** (`velocity`) | modulation | bipolar | How fast the particle moves and which way: above 0 while it rises. 1 is three times the typical speed. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Speed** (`speed`) | 0.01 to 10, logarithmic | 0.2 | How fast the particle typically moves, in units of position per second. The box is 2 units wide. |
| **Glide** (`glide`) | 0.01 to 10 s, logarithmic | 0.5 s | How long a direction lasts before drag and new pushes turn it. Short is jittery, long sweeps. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks the pushes. The same seed gives the same path. |

## Panel

6 by 3 grid units.

- Knob: **Speed** (`speed`)
- Knob: **Glide** (`glide`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
