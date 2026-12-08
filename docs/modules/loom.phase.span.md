# Span Phase

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A phase that runs once across a number of bars, counted from bar 1, so it has the same value at the same place in the song after any stop, jump, or reset.

| | |
|---|---|
| ID | `loom.phase.span` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Phase |

## Inputs

None.

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Phase** (`phase`) | phase | unipolar | From 0 at the start of each span to 1 at its end. |
| **Trigger** (`trigger`) | gate | unipolar | Fires at the start of each span while the transport runs. |
| **Bar** (`bar`) | phase | unipolar | The bar inside the span as a count: 0 in the first, then up by 1 / Bars for each. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Bars** (`bars`) | 1 to 64, whole numbers | 4 | How many bars one cycle covers. |

## Panel

12 by 6 grid units.

- Phase ring face
- Number: **Bars** (`bars`)
- Light: **Fired** (`fired`): Flashes at the start of each span.

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
