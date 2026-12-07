# Drive

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A finished overdrive, distortion, or saturation, chosen by one Mode list.

| | |
|---|---|
| ID | `loom.distort.drive` |
| Version | 1 |
| Family | Filters and effects |
| Category | Distortion |
| Fills roles | [Shaper](loom.role.shaper.md), [Effect](loom.role.effect.md) |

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
| **Drive** (`drive`) | 0 dB to +30 dB | +12 dB | How hard the signal is pushed into the curve, up to the mode's most. |
| **Low cut** (`lowcut`) | 20 to 1000 Hz, logarithmic | 30 Hz | Removes bass before the curve, so it does not muddy the harmonics. |
| **Tone** (`tone`) | Dark 100% to Thin 100% | Flat | Darkens the driven signal below the middle and thins it above. |
| **Match** (`match`) | Off or On | On | Keeps the level steady as you turn Drive or change Mode, so you hear the sound change and not the loudness. |
| **Mix** (`mix`) | 0 to 1 | 1 | 0 is the input alone, and 1 is the driven signal alone. |
| **Output** (`output`) | -24 to 24 dB | 0 dB | The level after everything else. |

## Panel

13 by 14 grid units.

- Shape preview: **Curve** (`out`) (read-only)
- Select: **Mode** (`mode`)
- Toggle: **Match** (`match`)
- Knob: **Drive** (`drive`)
- Knob: **Low cut** (`lowcut`)
- Knob: **Tone** (`tone`)
- Knob: **Mix** (`mix`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## What it does

Drive is a finished drive in one module: a low cut, a filter before the curve, the curve, filters after it, and level match, all set by one Mode list. It uses the [Shaper](loom.distort.shaper.md)'s curves and anti-aliasing. The [design](../design/shapers.md#drive-mt-fx-14) has every rule, and [Distortion and aliasing](../learn/distortion-and-aliasing.md) explains the ideas.

## Modes

Gentle to harsh. Each mode is a curve, a tilt off its centre, how hard it can be driven, and fixed filters. These voicings are starting values from the curves' theory, to be tuned by listening, so they may change before the first release.

| Mode | Most drive | What it sounds like |
|---|---|---|
| Warm | +12 dB | A gentle, rounded thickening. A small tilt adds even harmonics. |
| Tape | +24 dB | Treble is raised before the curve and lowered by the same amount after it, so loud highs soften first and quiet sounds pass flat. |
| Tube | +30 dB | A smooth curve tilted to one side, for even harmonics, with a soft top. |
| Overdrive | +30 dB | A soft clip with a lift in the middle before it and a low-pass after it: warm edge, no fizz. |
| Distortion | +40 dB | A hard clip with a stronger lift in the middle, darker after. Buzzy and thick. |
| Fuzz | +48 dB | A hard clip tilted to one side, driven hardest, with the darkest top. |

## Controls

- **Mode.** The voicing. A change of mode fades over 10 ms, so it does not click.
- **Drive.** How hard the signal is pushed into the curve, from 0 dB up to the mode's most drive. Its value reads in dB for the mode chosen: 0.4, the default, is +12 dB in Overdrive and +5 dB in Warm. The table above, under Parameters, gives the range in Overdrive, the default mode; the Modes table lists each mode's most. A cable on Mode changes the sound, but the value text reads in the Mode set on the panel.
- **Low cut.** Removes bass before the curve, so it does not muddy the harmonics. 30 Hz keeps a bass guitar's lowest note; raise it to tighten a lead or a guitar.
- **Tone.** Below the middle it darkens, above it thins. At the middle it changes nothing.
- **Match.** Keeps a -6 dBFS tone at about the same level as you turn Drive or change Mode, so you hear the sound change and not the loudness. A dark mode is a little quieter, because the filters after the curve are not counted.
- **Mix.** 0 is the input alone, and 1 the driven signal alone.
- **Output.** The level after everything else.

## At low sample rates

Every filter is held at 0.45 of the sample rate or below, so the voicings stay filters at a low rate. At 8 kHz, Tape's 12 kHz low-pass sits at 3.6 kHz.

## Example patch

A saw lead through Overdrive at +17 dB, with Low cut at 120 Hz. Play notes above middle C, then try Tube or Fuzz. The example patch [Overdriven Lead](../../examples/patches/overdriven-lead.ron) adds an envelope.

```ron
Patch(
    version: 1,
    metadata: Metadata(name: "Drive Lead"),
    modules: [
        PatchModule(id: 1, kind: "loom.midi.note@1"),
        PatchModule(id: 2, kind: "loom.osc.saw@1"),
        PatchModule(id: 3, kind: "loom.distort.drive@1", params: {"mode": 3.0, "drive": 0.55, "lowcut": 120.0}),
        PatchModule(id: 4, kind: "loom.level.amp@1", params: {"gain": 0.5}),
        PatchModule(id: 5, kind: "loom.io.audio-out@1"),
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

- [Shaper](loom.distort.shaper.md), for one curve with every setting open
- [Distortion and aliasing](../learn/distortion-and-aliasing.md)
