# Bounce

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A ball that keeps a share of its height at each bounce. Its bounces come faster and faster until it rests.

| | |
|---|---|
| ID | `loom.phys.bounce` |
| Version | 1 |
| Family | Modulation |
| Category | Physics |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Drop** (`drop`) | gate | play gate | A rising edge drops the ball from the top, even in the middle of a bounce. With no cable, starting the transport drops it. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Height** (`height`) | modulation | unipolar | The ball's height, from 1 at the top to 0 on the floor. |
| **Bounce** (`bounce`) | gate | unipolar | Fires each time the ball hits the floor. |
| **End** (`end`) | gate | unipolar | Fires once when the ball comes to rest. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Fall** (`fall`) | 0.01 to 10 s, logarithmic | 0.5 s | How long the first fall from the top takes. Each arc after it is shorter. |
| **Keep** (`keep`) | 0 to 100% | 63% | The share of its height the ball keeps at each bounce. Each arc lasts the square root of this share times the one before. |

## Panel

9 by 3 grid units.

- Knob: **Fall** (`fall`)
- Knob: **Keep** (`keep`)
- Light: **Bounce** (`bounce`): Flashes each time the ball hits the floor.

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
