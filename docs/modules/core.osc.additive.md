# Additive

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A tone made of up to 64 sine partials, shaped by Slope, Balance, Stretch, and Drift.

| | |
|---|---|
| ID | `core.osc.additive` |
| Version | 1 |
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
| **Out** (`out`) | audio | bipolar | The tone, from -1 to 1. Under hard sync it can pass 1 by about 0.05. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tune** (`tune`) | -48 to 48 st | 0 st | Shifts the pitch in semitones. Ignored while a phase cable is connected. |
| **Octave** (`octave`) | -10 to 10 oct, whole numbers | 0 oct | Shifts the pitch in octaves. Ignored while a phase cable is connected. |
| **Partials** (`partials`) | 1 to 64, whole numbers | 16 | How many partials play. Those that would pass the top of the band fade out. |
| **Slope** (`slope`) | 0 to 3 | 1 | How fast the partials fall: each is 1 over its number to this power. 0 is flat, 1 a saw's spectrum, 2 with odd partials only a triangle's. |
| **Balance** (`balance`) | -1 to 1 | 0 | Down to -1 turns the even partials off, for a hollow, square-like tone. Up to 1 turns the odd ones off, the fundamental too, for a tone an octave up. |
| **Stretch** (`stretch`) | 0 to 1 | 0 | Spreads the partials above the harmonics, as in a stiff string. A little sounds like a piano; a lot sounds like a bell. |
| **Drift** (`drift`) | 0 to 1 | 0.2 | Lets each partial wander slowly in pitch, by up to 1%, so the tone lives. The Seed picks the wandering. |
| **Seed** (`seed`) | 1 to 65535, whole numbers | 1 | Picks how the partials drift. The same seed drifts the same way. |

## Panel

12 by 6 grid units.

- Knob: **Tune** (`tune`)
- Number: **Octave** (`octave`)
- Number: **Partials** (`partials`)
- Knob: **Slope** (`slope`)
- Knob: **Balance** (`balance`)
- Knob: **Stretch** (`stretch`)
- Knob: **Drift** (`drift`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## How it sounds

The Additive builds its tone from sines, its partials: the first at the pitch, and each next one higher. With nothing patched it plays at once, like the other oscillators.

- **Partials** sets how many play, up to 64. Those that would pass the top of the band fade out, so a high note has fewer.
- **Slope** sets how fast the partials fall. At 1 the tone is close to a saw; at 2 it is soft, and with Balance all the way left it is close to a triangle; at 0 every partial is as loud as the first, a bright buzz.
- **Balance** turns the odd or the even partials down. To the left it is hollow, like a square or a clarinet; all the way to the right only the even partials play, and the tone sounds an octave up.
- **Stretch** spreads the partials above their usual places, as a stiff string does. A little sounds like a piano's upper notes; a lot sounds like a bell.
- **Drift** lets each partial wander slowly in pitch, so the tone lives and shimmers. It starts at 0.2; at 0, with Stretch also at 0, the tone is an exact harmonic wave that repeats cycle for cycle. **Seed**, in the inspector, picks the wandering: the same seed drifts the same way.

**Pitch**, **Tune**, **Octave**, **Phase**, **Phase mod**, and **Sync** work as on the [Oscillator](core.osc.oscillator.md). With Stretch and Drift at 0, a phase cable reads the tone like a table, and hard sync repeats exactly.

The tone stays within -1 to 1. With many partials and a low Slope, most of its energy is in the partials, so it can sound quieter than a saw at the same setting.

## Example patch

A hollow, slowly shimmering tone an octave below middle C.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Shimmering Partials"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.additive@1", params: {"balance": -0.6, "slope": 1.2, "drift": 0.5, "octave": -1}),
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
