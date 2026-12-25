# Saw

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A sawtooth wave at the pitch, with every harmonic that fits, so high notes stay clean. A Phase cable drives it, Phase mod moves where the wave is read, and Sync restarts it when another phase wraps.

| | |
|---|---|
| ID | `core.osc.saw` |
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
| **Out** (`out`) | audio | bipolar | Saw wave, about -1 to 1. It ripples beside its jump, up to about 1.2, more under Sync or fast Phase mod. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tune** (`tune`) | -48 to 48 st | 0 st | Shifts the pitch in semitones. Ignored while a phase cable is connected. |
| **Octave** (`octave`) | -10 to 10 oct, whole numbers | 0 oct | Shifts the pitch in octaves. Ignored while a phase cable is connected. |

## Panel

11 by 7 grid units.

- Waveform face
- Knob: **Tune** (`tune`)
- Number: **Octave** (`octave`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Saw for bright sounds with every harmonic, which a filter can then shape: basses, leads, and brass-like tones.

Patch a pitch into it and it plays, at middle C with nothing connected. Tune and Octave shift the pitch. A cable into Phase replaces its own phase, and then the wave follows the cable: share one Phase between several oscillators to keep them in step, or bend the phase first for a new wave. It plays only the harmonics that fit below half the sample rate, so high notes do not gain harsh extra tones. That makes a small ripple beside its jump, up to about 1.2: put Clamp after it if something needs a hard limit of 1. To brighten the tone with a modulator, patch it into Phase mod: it moves where the wave is read, and a smooth modulator, such as a sine, keeps the pitch.

For hard sync, patch a second Phase Generator into Sync. Each time that phase wraps, the wave starts its cycle again, so the tone takes that phase's pitch, and this oscillator's own pitch, Tune, and Octave move a bright edge through it: sweep Tune for the classic sync sound. The restarts are filtered, so very little aliases. While a Sync cable is in, the wave plays two samples late (42 microseconds at 48 kHz), which the filter needs. Mixed with a copy that is not synced, the two cancel a little near 12 kHz. Sync restarts only the oscillator's own phase: with a cable in Phase, Sync does nothing, so put a [Phase Generator](core.phase.generator.md) in that phase's path instead, and use its Reset.

## Example patch

Plays a raw sawtooth wave an octave below middle C, with no cables in.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Saw Voice"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.saw@1", params: {"tune": -12}),
        PatchModule(id: 2, kind: "core.io.audio-out@1"),
    ],
    cables: [
        PatchCable(from: (1, "out"), to: (2, "in")),
    ],
)
```

## See also

- [Oscillators](../design/oscillators.md)
- [Phase and cycles](../learn/phase-and-cycles.md)
- [Phase modulation and FM](../learn/phase-modulation.md)
- [The Phase Mod example patch](../../patch-library/patches/phase-mod.ron)
- [Subtractive patch](../../patch-library/patches/subtractive.ron)
