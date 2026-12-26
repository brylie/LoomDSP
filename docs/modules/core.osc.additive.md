# Additive

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A tone made of up to 64 sine partials. Draw how loud each one is, and shape them all with Slope, Balance, Stretch, and Drift.

| | |
|---|---|
| ID | `core.osc.additive` |
| Version | 2 |
| Family | Sources |
| Category | Oscillator |
| Fills roles | [Sound source](core.role.source.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | Sets the frequency. 0 is middle C, and +0.1 is one octave up. Ignored while a phase cable is connected. |
| **Phase** (`phase`) | phase | own phase | Position in the wave, from 0 to 1. With no cable, the oscillator runs its own phase at the pitch. A cable replaces it. |
| **Phase mod** (`phase_mod`) | modulation | 0 | Adds to where the wave is read, in cycles: 1 is one whole cycle. Patch a modulator here for FM tones. Unlike Pitch, a smooth modulator, such as a sine, keeps the pitch. |
| **Sync** (`sync`) | phase | 0 | Hard sync. Patch another Phase Generator here: each time it wraps, the wave starts its cycle again. The tone takes that phase's pitch, and this oscillator's own pitch shapes it. While a cable is in, the wave plays two samples late. Ignored while Phase has a cable: put a Phase Generator in that phase's path instead, and use its Reset. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | The tone. A saw drawing is as loud as the Oscillator's Saw. With Drift up, or with many high bars, it peaks well above 1, so turn it down after the module. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tune** (`tune`) | -48 to 48 st | 0 st | Shifts the pitch in semitones. Ignored while a phase cable is connected. |
| **Octave** (`octave`) | -10 to 10 oct, whole numbers | 0 oct | Shifts the pitch in octaves. Ignored while a phase cable is connected. |
| **Partials** (`partials`) | 1 to 64, whole numbers | 64 | How many partials play. Those that would pass the top of the band fade out. |
| **Slope** (`slope`) | -2 to 2 | 0 | Tilts the drawing. Up is brighter, down is darker: 1 is 6 dB for each octave. An envelope here opens and closes the tone, as on a filter. |
| **Balance** (`balance`) | -1 to 1 | 0 | Down to -1 turns the even partials off, for a hollow, square-like tone. Up to 1 turns the odd ones off, the fundamental too, for a tone an octave up. |
| **Stretch** (`stretch`) | 0 to 1 | 0 | Spreads the partials above the harmonics, as in a stiff string. A little sounds like a piano; a lot sounds like a bell. |
| **Drift** (`drift`) | 0 to 1 | 0.3 | Lets each partial wander slowly on its own, as a real instrument's do. At 0 the wave repeats exactly, and every note has the same one. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks how the partials drift. The same seed drifts the same way. |

## Panel

24 by 16 grid units.

- Number: **Tune** (`tune`)
- Number: **Octave** (`octave`)
- Number: **Partials** (`partials`)
- Waveform face
- Level bars: **Partial levels** (`levels`), a bar for each partial, drawn with a drag
- Knob: **Slope** (`slope`)
- Knob: **Balance** (`balance`)
- Knob: **Stretch** (`stretch`)
- Knob: **Drift** (`drift`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## How it sounds

The Additive builds its tone from sines, its partials: the first at the pitch, and each next one higher. With nothing patched it plays at once, as a saw whose partials wander a little.

With **Drift** at 0 it is a saw in step with the Saw of the [Oscillator](core.osc.oscillator.md): layered at one pitch, the two add up. With Drift up, the two move in and out of step, so the bass comes and goes. On low notes it is darker than that Saw, as it stops at 64 partials: at 7 kHz for a note at 110 Hz. With Drift at 0 and only the first partial it is the Oscillator's Sine upside down, so layered with that Sine at the same pitch and level it falls silent.

- **The bars** set how loud each partial is, the first at the left. Drag across them to draw a tone. Their sounding marks show each level after Slope and Balance.
- **Partials** sets how many play, up to 64. The bars above that number stay as you drew them, and come back when you turn it up. Partials that would pass the top of the band fade out, so a high note has fewer.
- **Slope** tilts your drawing. Up is brighter and down is darker. Assign an envelope to it to open and close the tone, as you would a filter.
- **Balance** turns the odd or the even partials down. To the left it is hollow, like a square or a clarinet; all the way to the right only the even partials play, and the tone sounds an octave up.
- **Stretch** spreads the partials above their usual places, as a stiff string does. A little sounds like a piano's upper notes; a lot sounds like a bell.
- **Drift** lets each partial wander slowly in pitch, for a slow shimmer on long, held sounds such as pads. The partials of a real instrument are never quite steady, so a sum of perfectly still ones can sound synthetic. A slow wander brings some of that life back, so it starts at 0.3. With it up, repeated notes, as in a bass line, each start with a different wave. Turn it to 0 for notes that all have the same wave, and for a wave that repeats exactly, for example when you play the Additive very low as a slow modulator.
- **Seed**, in the inspector, picks the wandering. Two Additives with the same seed that start together drift alike, so give each its own when you layer them.

The wave above the bars is the tone with its partials in line. A loud drawing is drawn smaller, so its peaks stay in the picture. Stretch and Drift move them apart, so the shape at the output then differs, and "Partials in line" shows while it does. When you turn both back to 0, the partials take 2 seconds to glide back into line.

**Pitch**, **Tune**, **Octave**, **Phase**, **Phase mod**, and **Sync** work as on the [Oscillator](core.osc.oscillator.md). With the partials in line, a phase cable reads the tone like a table, and hard sync repeats exactly.

**Mind the level.** With Drift up, the partials meet in new ways all the time. The tone stays as loud, but a new Additive's peaks, near 1.2 at first, are then usually about 1.3 and at times about 2. A drawing with many high bars peaks well above 1, because all its partials meet at one point of the cycle. With every bar full it peaks near 4.8 while the partials are in line. A bright drawing also gets quieter on high notes, as the partials that fade out still count. Turn it down after the module, before Audio Out or anything that clips.

**Mind the load.** 64 partials with many voices is the expensive end: eight voices take about eight times the work of one. If the audio breaks up, turn Partials down first. 16 partials take about half the work of 64.

**Modulate at a moderate speed.** Slope, Balance, Partials, and Stretch follow an envelope or an LFO smoothly, up to about 750 Hz. For tones from faster modulation, use **Phase mod**.

## From an older patch

Version 2 opens a patch that has version 1 as an unknown module, and the rest of the patch plays. To move it by hand, add a new Additive, and set Slope to 1 minus the old Slope, so 1 becomes 0. Set Partials to the old number, 16 if you never changed it, and Drift to the old value, 0.2 if you never changed it. The tone is louder than before.

## Example patch

A hollow, slowly shimmering tone an octave below middle C.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Shimmering Partials"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.additive@2", params: {"balance": -0.6, "slope": -0.2, "drift": 0.5, "octave": -1}),
        PatchModule(id: 2, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
    ],
)
```

## See also

- [Oscillator](core.osc.oscillator.md)
- [Resonant Body](core.acoustic.resonant-body.md)
