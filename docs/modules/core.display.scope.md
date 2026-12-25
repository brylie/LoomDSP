# Scope

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Shows its input over time. Passes the input through unchanged.

| | |
|---|---|
| ID | `core.display.scope` |
| Version | 1 |
| Family | Interface |
| Category | Display |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal to show. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The input, unchanged. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Window** (`window`) | 0.001 to 1 s, logarithmic | 0.02 s | The time shown across the display. |
| **Auto** (`auto`) | Off or On | On | Triggers halfway between the signal's lowest and highest values. |
| **Threshold** (`threshold`) | -10 to 10. Control ranges -1 to 1, -10 to 10 (default -1 to 1) | 0 | The level that starts the trace while Auto is Off. |
| **Edge** (`edge`) | Rising or Falling | Rising | Which edge starts the trace. |

## Panel

11 by 8 grid units.

- Scope: **Out** (`out`)
- Knob: **Window** (`window`)
- Toggle: **Auto** (`auto`)
- Knob: **Threshold** (`threshold`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Scope to see a signal's shape over time: an oscillator's wave, an envelope's rise and fall, or how far a modulation moves.

Window sets how much time the display shows. With Auto On, the trace starts where the signal crosses halfway between its lowest and highest values, so a steady wave stands still. Turn Auto Off to set that level yourself. Slope, in the inspector, chooses a rising or a falling edge. The input passes through unchanged.

## Example patch

Displays an LFO triangle wave before it modulates a filter cutoff.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Scope Waveform"),
    modules: [
        PatchModule(id: 1, kind: "core.mod.lfo@1", params: {"shape": "Triangle"}),
        PatchModule(id: 2, kind: "core.display.scope@1"),
        PatchModule(id: 3, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 4, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (4, "cutoff")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (4, "low_pass"), to: (5, "in")),
    ],
)
```

## See also

- [Modulation without cables](../learn/modulation-without-cables.md)
- [Level Meter](core.display.meter.md)
