# Spectrum

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Shows the frequency content of its input. Passes the input through unchanged.

| | |
|---|---|
| ID | `core.display.spectrum` |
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
| **Tilt** (`tilt`) | Off or On | Off | Lifts the high frequencies by 4.5 dB per octave on the display, so a full mix reads closer to level. |
| **Peak hold** (`peak_hold`) | Off or On | Off | Keeps a line at each recent peak for two seconds. |

## Panel

11 by 6 grid units.

- Face: the spectrum measured at **Out** (`out`), drawn as a response curve

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Spectrum to see which frequencies a signal holds: where a filter cuts, how bright an oscillator is, or which part of a mix is too loud.

Across is frequency, from 20 Hz to 20 kHz, on a scale where each octave has the same width. Up is level, from -90 dB to 0 dB. A full-scale sine peaks at 0 dB. Turn Tilt on to make a full mix read closer to level across the range, and Hold to keep a line at each recent peak for two seconds. The input passes through unchanged. Both settings are in the inspector, and neither changes the sound.

On a stereo cable it shows the mean of the two sides. A full-scale sine on one side only reads -6 dB, and sides in opposite phase cancel, so they read nothing.

## Example patch

Shows a saw wave's harmonics, with the filter cutting the highest ones.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Spectrum of a Saw"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 2, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128}),
        PatchModule(id: 3, kind: "core.display.spectrum@1", params: {"peak_hold": "On"}),
        PatchModule(id: 4, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
        PatchCable(from: (2, "low_pass"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
    ],
)
```

## See also

- [Reading a spectrum](../learn/reading-a-spectrum.md)
- [Scope](core.display.scope.md)
- [Level Meter](core.display.meter.md)
