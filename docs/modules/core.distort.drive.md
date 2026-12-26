# Drive

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Six kinds of drive, from gentle saturation to fuzz: pick a Mode, then set how hard to push it.

| | |
|---|---|
| ID | `core.distort.drive` |
| Version | 2 |
| Family | Filters and effects |
| Category | Distortion |
| Fills roles | [Shaper](core.role.shaper.md), [Effect](core.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Input** (`in`) | audio | 0 | The signal to drive. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Output** (`out`) | audio | bipolar | The driven signal. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Mode** (`mode`) | Warm, Tape, Tube, Overdrive, Distortion, or Fuzz | Overdrive | The voicing, gentle to harsh: the curve, how hard it can be driven, and the filters around it. |
| **Drive** (`drive`) | 0 to 1 (shown as 0 dB to +30 dB in Overdrive) | +12 dB | How hard the signal is pushed into the curve, up to the mode's most. |
| **Low cut** (`low_cut`) | 20 to 1000 Hz, logarithmic | 30 Hz | Removes bass before the curve, so it does not muddy the harmonics. |
| **Tone** (`tone`) | -1 to 1 (shown as Dark 100% to Thin 100%) | Flat | Turn left to darken the driven signal, right to thin it. At the middle it changes nothing. |
| **Match** (`match`) | Off or On | On | Keeps the level steady as you turn Drive or change Mode, so you hear the sound change and not the loudness. |
| **Mix** (`mix`) | 0 to 1 | 1 | 0 is the input alone, and 1 is the driven signal alone. |
| **Output** (`output`) | 0 to 3.981072 (shown as −∞ to +12.0 dB) | 0.0 dB | The level after everything else. |

## Panel

15 by 12 grid units.

- Transfer curve face, with handles on **Drive** (`drive`)
- Select: **Mode** (`mode`)
- Toggle: **Match** (`match`)
- Knob: **Drive** (`drive`)
- Knob: **Low cut** (`low_cut`)
- Knob: **Tone** (`tone`)
- Knob: **Mix** (`mix`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Drive to push a sound until it is warm, crunchy, or wild. Each **Mode** is a finished sound, with its own curve and filters. From gentle to harsh:

- **Warm,** up to +12 dB. A gentle thickening.
- **Tape,** up to +24 dB. Loud highs soften first, and quiet sounds pass almost unchanged.
- **Tube,** up to +30 dB. Smooth and full, with a soft top.
- **Overdrive,** up to +30 dB. A warm edge with no fizz.
- **Distortion,** up to +40 dB. Buzzy and thick.
- **Fuzz,** up to +48 dB. The hardest, with the darkest top.

**Try this:** play a bass with a lot of drive, and turn Low cut up to 200 Hz. The mud goes. Then turn Mix down to about 40%, and the clean bass comes back under the dirt.

## Example patch

A saw lead through Overdrive at +17 dB, with Low cut at 120 Hz. Play notes above middle C, then try Tube or Fuzz. [Overdriven Lead](../../patch-library/patches/overdriven-lead.ron) adds an envelope.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Drive Lead"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw"}),
        PatchModule(id: 3, kind: "core.distort.drive@2", params: {"mode": "Overdrive", "drive": 0.55, "low_cut": 120.0}),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 5, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (1, "gate"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
    ],
)
```

## Why it works this way

- **Low cut comes before the drive.** Bass is loud, and it would push the curve and blur everything above it. Tone comes after, and shapes the result.
- **The same knob gives another drive in each mode.** The knob goes from 0 dB to the mode's most. So its default is +12 dB in Overdrive and +5 dB in Warm.
- **More Drive is not much louder.** Match holds a medium tone at about the same level. Low notes in Overdrive and Distortion, and high notes in the darker modes, come out quieter. Use Output for the rest.
- **High notes can turn harsh.** Harmonics too high to play fold back as tones that are out of tune, most in Warm, Tape, and Tube. Less Drive helps, and so does a lower Mix.

[Distortion and aliasing](../learn/distortion-and-aliasing.md) explains the ideas, and the [design](../design/shapers.md#drive-mt-fx-14) has every rule and figure.

## See also

- [Wave Shaper](core.distort.wave-shaper.md), for one curve with every setting open
- [Bit Reducer](core.distort.reducer.md), for another kind of dirt
- [Dynamics](core.fx.dynamics.md)
