# Start and Reset Hub

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Turns a run gate and a reset into start, stop, and reset triggers for many modules, and resets them all once, a set time after the patch opens. With no cables it follows the transport.

| | |
|---|---|
| ID | `core.clock.start-reset` |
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
| **Delay** (`delay`) | 0, or 1 ms to 10 s, logarithmic | 0 s | How long after the patch opens it waits before it fires Reset, which resets what is patched to it, and lets Run through. |

## Panel

5 by 3 grid units.

- Number: **Delay** (`delay`)
- Light: **Run** (`run`): Lit while the run output is high.
- Light: **Start** (`started`): Flashes on each start.
- Light: **Stop** (`stopped`): Flashes on each stop.
- Light: **Reset** (`reset`): Flashes on each reset.

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Start and Reset Hub to start, stop, and reset many modules together: counters, sequencers, envelopes. Wire its Start, Stop, and Reset outputs to them instead of wiring the transport to each.

With no cables it follows the transport: Start and Stop fire as the transport starts and stops, and Reset fires on each return to bar 1. Delay waits a set time after the patch opens, then fires Reset once and lets Run through, so everything starts from its first step together once the patch has settled.

On a new patch the Start and Reset lights are lit for a moment: with a Delay of 0 the hub fires Reset, then Start, on its first frame.

## Example patch

A Clock Divide that the hub resets on bar 1 and once, half a second after the patch opens, so its count always starts from the top.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Reset Together"),
    modules: [
        PatchModule(id: 1, kind: "core.clock.transport@1"),
        PatchModule(id: 7, kind: "core.clock.start-reset@1", params: {"delay": 0.5}),
        PatchModule(id: 8, kind: "core.clock.clock@2"),
        PatchModule(id: 2, kind: "core.clock.divide@1", params: {"division": 3}),
        PatchModule(id: 3, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.001, "decay": 0.08}),
        PatchModule(id: 4, kind: "core.osc.noise@1"),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.3}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (8, "trigger"), to: (2, "clock")),
        PatchCable(from: (7, "reset"), to: (2, "reset")),
        PatchCable(from: (2, "trigger"), to: (3, "gate")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (3, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Triggers and gates](../learn/triggers-and-gates.md)
- [Clock Divide](core.clock.divide.md)
