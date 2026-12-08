# Start and Reset Hub

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Turns a run gate and a reset into start, stop, and reset triggers for many modules, and resets them all once, a set time after the patch opens. With no cables it follows the transport.

| | |
|---|---|
| ID | `loom.clock.start-reset` |
| Version | 1 |
| Family | Time and rhythm |
| Category | Clock |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Run** (`run`) | gate | play gate | High runs, low stops. With no cable it follows the transport's play gate. |
| **Reset** (`reset`) | gate | transport reset | Each rising edge fires the reset output. With no cable it follows the transport's reset. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Run** (`run`) | gate | unipolar | The run input, held low until the delay after the patch opens has passed. |
| **Start** (`start`) | gate | unipolar | Fires when Run rises. |
| **Stop** (`stop`) | gate | unipolar | Fires when Run falls. |
| **Reset** (`reset`) | gate | unipolar | Fires on each reset, and once when the delay after the patch opens has passed, before Start. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Delay** (`delay`) | 0, or 1 ms to 10 s, logarithmic | 0 s | How long after the patch opens it waits before it resets everything and lets Run through. |

## Panel

12 by 4 grid units.

- Knob: **Delay** (`delay`)
- Light: **Start** (`started`): Flashes on each start.
- Light: **Stop** (`stopped`): Flashes on each stop.
- Light: **Reset** (`reset`): Flashes on each reset.

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->
