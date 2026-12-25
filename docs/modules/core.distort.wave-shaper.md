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

## Curves

The Wave Shaper bends each sample through a curve. A bent wave is no longer a pure sine, so it gains harmonics: tones at whole-number multiples of its pitch. The [design](../design/shapers.md) has every rule, and [Distortion and aliasing](../learn/distortion-and-aliasing.md) explains the ideas.

- **Saturate.** Smooth and warm. It rounds the top of the wave softly, so the harmonics it adds are odd ones that fall away fast.
- **Soft clip.** A rounded top that turns flat at the clip. Below the clip it adds mostly the third harmonic.
- **Hard clip.** A flat top. Many odd harmonics, bright and buzzy.
- **Fold.** The wave folds back each time it reaches the edge. Each fold adds a new bend, so turning Drive up gives a brighter tone that moves.
- **Rectify.** Turns the bottom half of the wave up. On a sine it sounds an octave higher. Even harmonics.
- **Half rectify.** Keeps the top half of the wave and silences the bottom. It gives the note and its even harmonics; past the clip, odd ones too. A hollow, reedy sound.
- **Harmonic.** Turns a full-scale sine into one harmonic of it, the one Harmonic names. See below.

## Controls

- **Drive.** How far into the curve the signal goes. More drive, more harmonics.
- **Bias.** Moves the signal off the curve's centre before the curve, so the curve bends the two halves of the wave differently. That adds even harmonics to the odd curves, for a rounder, warmer tone. It adds no offset: with no input, the Wave Shaper stays silent at any bias.
- **Tone.** Turn left to darken the shaped signal, right to thin it. At the middle it changes nothing.
- **Mix.** 0 is the input alone, and 1 the shaped signal alone.
- **Output.** The level after everything else.

## Harmonic needs a full-scale sine

Harmonic uses a Chebyshev curve. With Drive at 0 dB, a sine at full scale, from -1 to 1, comes out as a sine at the harmonic Harmonic names: at 3, three times as high. Only then is it one clean harmonic.

- **A quieter sine** gives a mix of lower harmonics. At half scale, Harmonic 3 gives mostly the input's own pitch, with the third 19 dB down.
- **Drive** pushes the sine past full scale, where it is clipped, and many harmonics come out.
- **So** feed it an oscillator straight in, and leave Drive at 0 dB. The [Harmonic Bell](../../patch-library/patches/harmonic-bell.ron) example does this, with the envelope after the Wave Shaper, so the Wave Shaper always sees the whole sine.
- **A quiet signal** through an odd Harmonic comes out louder and turned upside down: Harmonic 3 makes it 3 times louder.

## Match

Match keeps the level steady as you turn Drive, so you hear the change in the sound and not a jump in loudness. It is on by default, because the point of the Wave Shaper is that more drive gives more character, not more level. Dynamics' Match is off by default: there it is for comparing before and after.

What that means when you play:

- **An oscillator straight in comes out quieter.** Raise Output to make up. Oscillators put out a full-scale signal, so with real drive it comes out 5 to 6 dB quieter, and about 4 dB quieter at the default drive with Saturate.
- **A quiet tail at high drive comes out louder,** so a note's release can swell as it fades.
- **A high tone through a bright curve at high drive comes out quieter.** The Wave Shaper removes the harmonics that would fold back below half the sample rate, and they carry part of the level. At 1 kHz this is up to 6 to 8 dB for Fold, Rectify, and the even Harmonics.

Figures. Match is a fixed gain for each curve and drive, set so that a sine at -6 dBFS keeps its level. A fixed gain is right for one level only. With Match on, at -30, -18, and 0 dBFS in, the level changes by:

- **Saturate at +12 dB:** +4.9 dB, +4.4 dB, and -4.9 dB.
- **Saturate at +24 dB:** +14.8 dB, +10.4 dB, and -5.8 dB.
- **Hard clip at +36 dB:** +23.0 dB, +11.8 dB, and -6.0 dB.
- **Fold at +12 dB:** +8.9 dB, +8.9 dB, and -5.7 dB.
- **At -6 dBFS near 100 Hz,** Harmonic holds the level within about 2.6 dB, and the other curves within 0.5 dB.

## Aliasing and the treble

- **Aliasing.** A harmonic above half the sample rate cannot be played. It folds back as a tone at a pitch that is no harmonic of the note, which sounds harsh and out of tune. The Wave Shaper uses a method that cuts much of the aliasing, at the cost of half a sample of delay. Fold, Rectify and the even Harmonics still alias at high drive.
- **The treble it costs.** On a quiet signal, the shaped signal is about 0.5 dB quieter at 5 kHz, 2 dB at 10 kHz, and 5 dB at 15 kHz, at 48 kHz. Mix below 100% blends the dry signal back in, which lessens the loss.
- **What it cannot fix.** Fold, Rectify, and the even Harmonics still alias heavily above +24 dB of drive on a bright input. Use less drive, or put a low-pass filter before the Wave Shaper.
- **Control signals.** The Wave Shaper is for audio. Its DC blocker removes the offset that an even curve adds, and it would also bend a slow LFO or an envelope out of shape. To bend a control signal, use Remap or Math.

## Example patch

A saw bass an octave below the keys, warmed by Saturate at drive 0.5 (+18 dB) with a little bias. Play low notes. The example patch [Saturated Bass](../../patch-library/patches/saturated-bass.ron) is the same voice with a filter.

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

## See also

- [Distortion and aliasing](../learn/distortion-and-aliasing.md)
- [Dynamics](core.fx.dynamics.md), whose Match is for comparing before and after
- [Remap](core.level.remap.md), for bending a control signal
