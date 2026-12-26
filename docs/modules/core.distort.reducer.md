# Bit Reducer

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

Lowers the bit depth and the sample rate for digital grit, like a bit crusher.

| | |
|---|---|
| ID | `core.distort.reducer` |
| Version | 2 |
| Family | Filters and effects |
| Category | Distortion |
| Fills roles | [Effect](core.role.effect.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Input** (`in`) | audio | 0 | The signal to reduce. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Output** (`out`) | audio | bipolar | The reduced signal. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Bits** (`bits`) | 1 bit to 24 bits | 8 bits | How many bits each sample keeps. At 1 bit with Dither off, a sample quieter than half scale rounds to 0. |
| **Rate** (`rate`) | 20 to 96000 Hz, logarithmic | 8000 Hz | How often a sample is taken and held. At or above the sample rate, every sample is taken. |
| **Jitter** (`jitter`) | 0 to 1 (shown as 0% to 100%) | 0% | Moves the length of each hold at random, around the rate. |
| **Dither** (`dither`) | Off or On | Off | Adds a little noise before rounding. The grit sounds smoother and less buzzy. Silent input then gives hiss. |
| **Smooth** (`smooth`) | Off or On | Off | Softens the steps of the hold. |
| **Mix** (`mix`) | 0 to 1 (shown as 0% to 100%) | 100% | 0% is the input alone, and 100% is the reduced signal alone. |
| **Output** (`output`) | 0 to 3.981072 (shown as −∞ to +12.0 dB) | 0.0 dB | The level after everything else. |

## Panel

12 by 11 grid units.

- Waveform face, with handles on **Rate** (`rate`), **Bits** (`bits`)
- Knob: **Rate** (`rate`)
- Knob: **Jitter** (`jitter`)
- Knob: **Bits** (`bits`)
- Knob: **Mix** (`mix`)
- Toggle: **Smooth** (`smooth`)
- Toggle: **Dither** (`dither`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## What it does

The Bit Reducer makes the faults of an early digital sampler on purpose. It does two things, in the order a converter does them: it takes a sample at the Rate and holds it, then rounds it to the Bits. The [design](../design/shapers.md#bit-reducer-mt-shape-02) has every rule, and [Distortion and aliasing](../learn/distortion-and-aliasing.md#8-fewer-bits-and-a-lower-rate-on-purpose) explains the ideas.

## Aliasing is its sound

A low rate folds the high part of the sound back down as tones that are no harmonics of the note. When the note rises, they fall. That clangy, out-of-tune ring is what a bit crusher is for, so the Bit Reducer uses no anti-aliasing. At 8 kHz, everything above 4 kHz folds.

## Controls

- **The picture.** It shows what Rate and Bits do to a wave. At high Bits its steps are drawn coarser than they sound, so you can see them.
- **Rate.** How often a sample is taken, in hertz, from 20 Hz to 96 kHz. Between takes the sample is held, so the wave becomes steps. At or above the sample rate every sample is taken, and Rate changes nothing.
- **Jitter.** Makes each hold longer or shorter at random, by up to half its length at 100%, so the takes drift off an even beat. The folded tones smear into noise. On a stereo signal the two sides jitter apart, which widens the image.
- **Bits.** How many bits each sample keeps, from 1 to 24. Fewer bits give coarser steps and more grit. The knob moves smoothly between whole bits, so it can sweep without clicks; it shows the nearest whole bit, and the value field shows tenths.
- **Dither.** Adds a little noise before rounding, so the rounding no longer follows the signal: a quiet tail turns to a steady hiss instead of a buzz. With Dither on, silence comes out as hiss. It switches at once.
- **Smooth.** A low-pass after the hold, at a little under half the rate, never below 20 Hz and never above a little under half the sample rate. It softens the steps for a duller, older sound, like an early sampler's output filter. It fades in and out over 10 ms.
- **Mix.** 0% is the input alone, and 100% the reduced signal alone.
- **Output.** The level after everything else.

## The 1-bit rule

Bits round to the nearest step and do not clip, so with Dither off silence stays silent and a quiet signal gains no offset. At 1 bit with Dither off, a sample within full scale lands on -1, 0, or 1, and one quieter than half scale rounds to 0. A louder sample lands on a larger whole number, as 1.6 gives 2, and so can a loud one with Dither on. Turn Output down if a loud input at few bits comes out above full scale.

## Example patch

A noise hat on the offbeat eighths, through the Bit Reducer at 6 bits and 8 kHz. Turn Rate down and listen to the hat ring. The example patch [Crushed Drums](../../patch-library/patches/crushed-drums.ron) adds a kick and a snare.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Crushed Hat"),
    modules: [
        PatchModule(id: 1, kind: "core.gate.euclidean@1", params: {"hits": 4.0, "rotation": 2.0}),
        PatchModule(id: 2, kind: "core.mod.envelope@1", params: {"mode": "AD", "attack": 0.0005, "decay": 0.05}),
        PatchModule(id: 3, kind: "core.osc.noise@1"),
        PatchModule(id: 4, kind: "core.level.amplifier@1", params: {"gain": 0.5}),
        PatchModule(id: 5, kind: "core.distort.reducer@2", params: {"bits": 6.0, "rate": 8000.0}),
        PatchModule(id: 6, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "trigger"), to: (2, "gate")),
        PatchCable(from: (3, "out"), to: (4, "in")),
        PatchCable(from: (2, "out"), to: (4, "level")),
        PatchCable(from: (4, "out"), to: (5, "in")),
        PatchCable(from: (5, "out"), to: (6, "in")),
    ],
)
```

## See also

- [Distortion and aliasing](../learn/distortion-and-aliasing.md)
- [Wave Shaper](core.distort.wave-shaper.md), which clips before the Bit Reducer when you want a clip
