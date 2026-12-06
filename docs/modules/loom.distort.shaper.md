# Shaper

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

Bends a signal through a curve to add harmonics.

| | |
|---|---|
| ID | `loom.distort.shaper` |
| Version | 1 |
| Family | Filters and effects |
| Category | Distortion |
| Fills roles | [Shaper](loom.role.shaper.md) |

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
| **Drive** (`drive`) | 0 dB to +36 dB | +9 dB | How hard the signal is pushed into the curve, up to +36 dB. |
| **Bias** (`bias`) | -1 to 1 | 0 | Moves the signal off the curve's centre, which changes its harmonics but adds no offset. |
| **Harmonic** (`harmonic`) | 2 to 8, whole numbers | 3 | Which harmonic a full-scale sine becomes. One clean harmonic needs a full-scale sine and Drive at 0. |
| **Tone** (`tone`) | Dark 100% to Thin 100% | Flat | Darkens the shaped signal below the middle and thins it above. |
| **Match** (`match`) | Off or On | On | Turns the result to the loudness of the input, so you compare the sound and not the level. Keeps a -6 dB sine at the same level. A quiet signal can still get louder. A full-scale signal comes out quieter. |
| **Mix** (`mix`) | 0 to 1 | 1 | 0 is the input alone, and 1 is the shaped signal alone. |
| **Output** (`output`) | -24 to 24 dB | 0 dB | The level after everything else. |

## Panel

13 by 14 grid units.

- Shape preview: **Curve** (`out`) (read-only)
- Select: **Curve** (`curve`)
- Toggle: **Match** (`match`)
- Knob: **Drive** (`drive`)
- Knob: **Bias** (`bias`)
- Knob: **Tone** (`tone`)
- Knob: **Harmonic** (`harmonic`)
- Knob: **Mix** (`mix`)
- Knob: **Output** (`output`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## Notes

The Shaper bends each sample through a curve. A bent wave is no longer a pure sine, so it gains harmonics: tones at whole-number multiples of its pitch. The theory is in [Distortion and aliasing](../learn/distortion-and-aliasing.md), and the full rules in the [Shapers and Drive specification](../design/shapers.md).

### The curves

- **Saturate:** smooth and warm. It rounds the top of the wave softly, so the harmonics it adds are odd ones that fall away fast.
- **Soft clip:** a rounded top that turns flat at the clip. Below the clip it adds mostly the third harmonic.
- **Hard clip:** a flat top. Many odd harmonics, bright and buzzy.
- **Fold:** the wave folds back each time it reaches the edge. Each fold adds a new bend, so turning Drive up gives a brighter tone that moves.
- **Rectify:** turns the bottom half of the wave up. On a sine it sounds an octave higher. Even harmonics.
- **Half rectify:** keeps the top half of the wave and silences the bottom. Even and odd harmonics, a hollow, reedy sound.
- **Harmonic:** turns a full-scale sine into one harmonic of it, the one Harmonic names (see below).

Bias moves the signal off the curve's centre before the curve, so the curve bends the two halves of the wave differently. That adds even harmonics to the odd curves, for a rounder, warmer tone. It adds no offset: with no input, the Shaper stays silent at any bias.

### Harmonic needs a full-scale sine

Harmonic uses a Chebyshev curve. With Drive at 0, a sine at full scale, from -1 to 1, comes out as a sine at the harmonic Harmonic names: at 3, three times as high. Only then is it one clean harmonic:

- a quieter sine gives a mix of lower harmonics. At half scale, Harmonic 3 gives mostly the input's own pitch, with the third 19 dB down;
- Drive pushes the sine past full scale, where it is clipped, and many harmonics come out.

So feed it an oscillator straight in, and leave Drive at 0. The **Harmonic Bell** example (`examples/patches/harmonic-bell.ron`) does this: a full-scale sine, Drive at 0, and the envelope after the Shaper, so the Shaper always sees the whole sine.

A quiet signal through an odd Harmonic comes out louder and turned upside down: Harmonic 3 makes it 3 times louder.

### Match

Match keeps the level steady as you turn Drive, so you hear the change in the sound and not a jump in loudness. It is a fixed gain for each curve and drive, set so that a sine at -6 dBFS keeps its level. It is on by default, because the point of the Shaper is that more drive gives more character, not more level. Dynamics' Match is off by default: there it is for comparing before and after.

A fixed gain is right for one level only. With Match on, through the curve:

| Curve | Drive | -30 dBFS in | -18 dBFS in | 0 dBFS in |
|---|---|---|---|---|
| Saturate | +12 dB | +4.9 dB | +4.4 dB | -4.9 dB |
| Saturate | +24 dB | +14.8 dB | +10.4 dB | -5.8 dB |
| Hard clip | +36 dB | +23.0 dB | +11.8 dB | -6.0 dB |
| Fold | +12 dB | +8.9 dB | +8.9 dB | -5.7 dB |

- **An oscillator straight in comes out quieter.** Oscillators put out a full-scale signal, so with real drive it comes out 5 to 6 dB quieter, and about 4 dB quieter at the default drive with Saturate. Raise Output to make up for it.
- **A quiet tail at high drive comes out louder,** so a note's release can swell as it fades.
- **A high tone through a bright curve at high drive comes out quieter.** The Shaper removes the harmonics that would fold back below half the sample rate (see below), and they carry part of the level. At 1 kHz this is up to 6 to 8 dB for Fold, Rectify, and the even Harmonics.
- **Harmonic** holds the level within about 2.6 dB, and the other curves within 0.5 dB, for a -6 dBFS sine near 100 Hz.

### Aliasing and the treble

A harmonic above half the sample rate cannot be played. It folds back as a tone at a pitch that is no harmonic of the note, which sounds harsh and out of tune. This is aliasing. The Shaper uses a method that cuts most of it with no added latency (the [antiderivative method](../learn/distortion-and-aliasing.md#4-the-antiderivative-method)), but it costs a little treble: the shaped signal is about 0.5 dB quieter at 5 kHz, 2 dB at 10 kHz, and 5 dB at 15 kHz, at 48 kHz. Mix below 100% blends the dry signal back in, which lessens the loss.

Fold, Rectify, and the even Harmonics still alias heavily above +24 dB of drive on a bright input, whatever the method. Use less drive, or put a lowpass filter before the Shaper.

### Shaping control signals

The Shaper is for audio. Its DC blocker removes the offset that an even curve adds, and it would also bend a slow LFO or an envelope out of shape. To bend a control signal, use Remap or Math.
