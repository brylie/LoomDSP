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

## What it does

Drive is a finished drive in one module: a low cut, a filter before the curve, the curve, filters after it, and level match, all set by one Mode list. It uses the [Wave Shaper](core.distort.wave-shaper.md)'s curves and anti-aliasing. The [design](../design/shapers.md#drive-mt-fx-14) has every rule, and [Distortion and aliasing](../learn/distortion-and-aliasing.md) explains the ideas.

## Modes

Gentle to harsh. Each mode is a curve, a tilt off its centre, how hard it can be driven, and fixed filters. These voicings are starting values from the curves' theory, to be tuned by listening, so they may change before the first release.

- **Warm,** up to +12 dB. A gentle, rounded thickening. A small tilt adds even harmonics.
- **Tape,** up to +24 dB. Treble is raised before the curve and lowered by the same amount after it, so loud highs soften first and quiet sounds pass flat.
- **Tube,** up to +30 dB. A smooth curve tilted to one side, for even harmonics, with a soft top.
- **Overdrive,** up to +30 dB. A soft clip with a lift in the middle before it and a low-pass after it: warm edge, no fizz.
- **Distortion,** up to +40 dB. A hard clip with a stronger lift in the middle, darker after. Buzzy and thick.
- **Fuzz,** up to +48 dB. A hard clip tilted to one side, driven hardest, with the darkest top.

## Controls

- **Mode.** The voicing. A change of mode fades over 10 ms, so it does not click.
- **Drive.** How hard the signal is pushed into the curve, from 0 dB up to the mode's most drive. Its value reads in dB for the mode chosen: 0.4, the default, is +12 dB in Overdrive and +5 dB in Warm. The table above, under Parameters, gives the range in Overdrive, the default mode; the Modes list gives each mode's most. While Mode is modulated, the dB text follows the Mode set on the panel.
- **Low cut.** Removes bass before the curve, so it does not muddy the harmonics. 30 Hz keeps a bass guitar's lowest note; raise it to tighten a lead or a guitar.
- **Tone.** Turn left to darken the driven signal, right to thin it. At the middle it changes nothing.
- **Match.** Keeps a -6 dBFS tone at about the same level as you turn Drive or change Mode, so you hear the sound change and not the loudness. Match is set at 1 kHz. In Overdrive and Distortion the lift before the curve makes a low tone quieter at low drive, by up to 3 dB and 6 dB at 100 Hz. A high tone is quieter in the dark modes, because the filters after the curve are not counted.
- **Mix.** 0 is the input alone, and 1 the driven signal alone.
- **Output.** The level after everything else.

## Aliasing

A high tone at high drive folds back as tones that are not harmonics of the note, most in Tape, Warm, and Tube, whose smooth curves are driven far. Drive uses the Wave Shaper's anti-aliasing, which lessens it; Mix below 100% lessens it more.

## At low sample rates

Every filter is held at 0.45 of the sample rate or below, so the voicings stay filters at a low rate. At 8 kHz, Tape's 12 kHz low-pass sits at 3.6 kHz.

## Example patch

A saw lead through Overdrive at +17 dB, with Low cut at 120 Hz. Play notes above middle C, then try Tube or Fuzz. The example patch [Overdriven Lead](../../patch-library/patches/overdriven-lead.ron) adds an envelope.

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

## See also

- [Wave Shaper](core.distort.wave-shaper.md), for one curve with every setting open
- [Distortion and aliasing](../learn/distortion-and-aliasing.md)
