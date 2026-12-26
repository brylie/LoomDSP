# Level Meter

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Shows the peak and RMS level of its input. Passes the input through unchanged.

| | |
|---|---|
| ID | `core.display.meter` |
| Version | 1 |
| Family | Interface |
| Category | Display |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **In** (`in`) | audio | 0 | The signal to measure. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The input, unchanged. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **View** (`view`) | Meter or Meter and history | Meter | Shows the meter alone, or with its level over the last seconds beside it. |
| **Window** (`window`) | 1 s, 5 s, or 30 s | 5 s | How much time the level history shows. |

## Panel

12 by 6 grid units.

- Level meter: **Out** (`out`)
- Level history: **Out** (`out`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Level Meter to see how loud a sound is at any place in a patch. The sound passes through unchanged, so you can put a meter in the middle of a chain.

**Try this:** put one after a filter and turn the resonance up. You see the level grow before you hear anything go wrong. For a longer view, set View to Meter and history.

## Example patch

Measures an oscillator on its way to the output.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Metered Sine"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Sine")),
        PatchModule(id: 2, kind: "core.display.meter@1"),
        PatchModule(id: 3, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "out"), to: (3, "in")),
    ],
)
```

## Why it works this way

- **It shows two levels.** The peak is the highest point of the wave, and tells you if it will clip. The RMS level is an average, and is closer to how loud it sounds.
- **The light stays on after a peak reaches 0 dB.** A peak is over in a moment, and you may be looking somewhere else. Click the light to turn it off.
- **The light is a warning, not damage.** Inside a patch, a sound may go over 0 dB and come back down. It is only at the output that it must fit.
- **The number is the highest peak so far.** Double-click the meter, or press **Reset clip** in the inspector, to start again.

[Output safety](../learn/output-safety.md) explains what happens at the output.

## See also

- [Scope](core.display.scope.md), to see the wave
- [Number Display](core.display.number.md), to read the peak as a number
- [Dynamics](core.fx.dynamics.md), to keep a level under control
