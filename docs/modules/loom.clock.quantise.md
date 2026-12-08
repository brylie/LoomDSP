# Quantise to Clock

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Holds a trigger or a gate until the next grid point, so a launch lands on time. With no cable the grid is the bar line, or each part of the bar set by Steps.

| | |
|---|---|
| ID | `loom.clock.quantise` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Clock |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | 0 | The event to hold. A rising edge waits for the next grid point, and a gate ends on one too. |
| **Phase** (`phase`) | phase | bar phase | The grid: a grid point each time the phase enters one of its steps. A cable here sets the grid in either mode. With no cable, Phase mode follows the bar and waits while the transport is stopped. |
| **Clock** (`clock`) | gate | 0 | Each rising edge is a grid point, in Clock mode while the phase input has no cable. |
| **Reset** (`reset`) | gate | 0 | A rising edge drops a held event and ends the output gate, with no trigger. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Trigger** (`trigger`) | gate | unipolar | Fires on the grid point that lets an event through. |
| **Gate** (`gate`) | gate | unipolar | The input gate with both its edges moved to grid points. A short trigger gives one grid step. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Source** (`source`) | Phase or Clock | Phase | Phase: the grid comes from the phase. Clock: each clock is a grid point, while the phase input has no cable. |
| **Steps** (`steps`) | 1 to 64, whole numbers | 1 | How many grid points each cycle of the phase has: 1 is each bar line with no cable, 4 each beat of a bar of 4/4. |

## Panel

12 by 4 grid units.

- Select: **Source** (`source`)
- Number: **Steps** (`steps`)
- Light: **Waiting** (`waiting`): Lit while an event waits for the next grid point.
- Light: **Fired** (`fired`): Flashes when an event goes through.

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
