# Wave Shaper

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Bends a signal through a curve to add harmonics.

| | |
|---|---|
| ID | `core.distort.wave-shaper` |
| Version | 2 |
| Family | Filters and effects |
| Category | Distortion |
| Fills roles | [Shaper](core.role.shaper.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Input** (`in`) | audio | 0 | The signal to shape. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Output** (`out`) | audio | bipolar | The shaped signal. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Curve** (`curve`) | Saturate, Soft clip, Hard clip, Fold, Rectify, Half rectify, or Harmonic | Saturate | The curve the signal is bent through. |
| **Drive** (`drive`) | 0 to 1 (shown as 0 dB to +36 dB) | +9 dB | How hard the signal is pushed into the curve, up to +36 dB. |
| **Bias** (`bias`) | -1 to 1 | 0 | Moves the signal off the curve's centre, which changes its harmonics but adds no offset. |
| **Harmonic** (`harmonic`) | 2 to 8, whole numbers | 3 | Which harmonic a full-scale sine becomes, with Drive at 0 dB. |
| **Tone** (`tone`) | -1 to 1 (shown as Dark 100% to Thin 100%) | Flat | Turn left to darken the shaped signal, right to thin it. At the middle it changes nothing. |
| **Match** (`match`) | Off or On | On | Keeps the level steady as you turn Drive or change Curve, so you hear the sound change and not the loudness. |
| **Mix** (`mix`) | 0 to 1 | 1 | 0 is the input alone, and 1 is the shaped signal alone. |
| **Output** (`output`) | 0 to 3.981072 (shown as −∞ to +12.0 dB) | 0.0 dB | The level after everything else. |

## Panel

15 by 12 grid units.

- Transfer curve face, with handles on **Drive** (`drive`), **Bias** (`bias`)
- Select: **Curve** (`curve`)
- Number: **Harmonic** (`harmonic`)
- Toggle: **Match** (`match`)
- Knob: **Drive** (`drive`)
- Knob: **Bias** (`bias`)
- Knob: **Tone** (`tone`)
- Knob: **Mix** (`mix`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use the Wave Shaper to make a sound warmer, brighter, or rougher. It bends the wave through a curve, and a bent wave has new harmonics. Pick a **Curve** first, from gentle to strange:

- **Saturate:** smooth and warm.
- **Soft clip:** a rounded top that turns flat when pushed.
- **Hard clip:** a flat top, bright and buzzy.
- **Fold:** the wave folds back at the edge. More Drive gives a brighter tone that moves.
- **Rectify:** turns the bottom half up. A sine sounds an octave higher.
- **Half rectify:** keeps only the top half. Reedy and full.
- **Harmonic:** turns a sine into one of its harmonics.

**Try this:** play a sine through Fold. Set Drive to 0 dB, and turn it up slowly. New tones come in above the note. Then send an envelope to Drive, and each note opens and closes.

## Example patch

A saw bass, warmed by Saturate at +18 dB with a little Bias. Play low notes. [Saturated Bass](../../patch-library/patches/saturated-bass.ron) is the same voice with a filter.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Warm Bass"),
    modules: [
        PatchModule(id: 1, kind: "core.io.midi-note@1"),
        PatchModule(id: 2, kind: "core.osc.oscillator@1", label: Some("Saw"), params: {"shape": "Saw", "octave": -1.0}),
        PatchModule(id: 3, kind: "core.distort.wave-shaper@2", params: {"drive": 0.5, "bias": 0.15}),
        PatchModule(id: 4, kind: "core.mod.envelope@1", params: {"release": 0.15}),
        PatchModule(id: 5, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "pitch"), to: (2, "pitch")),
        PatchCable(from: (1, "gate"), to: (4, "gate")),
        PatchCable(from: (2, "out"), to: (3, "in")),
        PatchCable(from: (3, "out"), to: (5, "in")),
        PatchCable(from: (4, "out"), to: (5, "level")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## Why it works this way

- **More Drive is not much louder.** Match holds the level, so you hear the change in the sound. It is right for a medium level only. So an oscillator straight in comes out 5 to 6 dB quieter with real drive, and the quiet end of a note can swell. Use Output, or turn Match off.
- **Bias adds warmth.** It bends the top and the bottom of the wave in different ways, which adds even harmonics. With no sound in, it stays silent.
- **Harmonic needs a loud, plain sine.** Patch a sine oscillator straight in, and leave Drive at 0 dB. A quieter sine gives a mix of lower harmonics. Put the envelope after the Wave Shaper, as [Harmonic Bell](../../patch-library/patches/harmonic-bell.ron) does.
- **High notes can turn harsh.** Harmonics too high to play fold back as tones that are out of tune, most in Fold, Rectify, and the even Harmonics. Use less Drive, or put a low-pass before it.
- **It is for sound, not for control signals.** It removes any steady offset, so an envelope loses its shape. Use [Remap](core.level.remap.md) to bend one.

[Distortion and aliasing](../learn/distortion-and-aliasing.md) explains the ideas, and the [design](../design/shapers.md#wave-shaper-mt-shape-01) has every rule and figure.

## See also

- [Drive](core.distort.drive.md), for a finished sound from one list
- [Dynamics](core.fx.dynamics.md)
- [Bit Reducer](core.distort.reducer.md)
