# Saw

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

A sawtooth wave at the pitch, with every harmonic and smoothed edges for clean high notes. A Phase module on the Phase input drives it with a cable, and Phase mod moves where the wave is read.

| | |
|---|---|
| ID | `loom.osc.saw` |
| Version | 1 |
| Family | Sources |
| Category | Oscillator |
| Fills roles | [Sound source](loom.role.source.md) |

## Inputs

| Port | Signal | Unconnected | Description |
|---|---|---|---|
| **Pitch** (`pitch`) | pitch | 0 | Sets the frequency. 0 is middle C, and +0.1 is one octave up. Ignored while a phase cable is connected. |
| **Phase** (`phase`) | phase | own phase | Position in the wave, from 0 to 1. With no cable, the oscillator runs its own phase at the pitch. A cable replaces it. |
| **Phase mod** (`phase_mod`) | modulation | 0 | Adds to where the wave is read, in cycles: 1 is one whole cycle. Patch a modulator here for FM tones. Unlike Pitch, a smooth modulator, such as a sine, keeps the pitch. |

## Outputs

| Port | Signal | Polarity | Description |
|---|---|---|---|
| **Out** (`out`) | audio | bipolar | Saw wave from -1 to 1. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tune** (`tune`) | -48 to 48 st | 0 st | Shifts the pitch in semitones. Ignored while a phase cable is connected. |
| **Octave** (`octave`) | -10 to 10 oct, whole numbers | 0 oct | Shifts the pitch in octaves. Ignored while a phase cable is connected. |

## Panel

6 by 3 grid units.

- Knob: **Tune** (`tune`)
- Knob: **Octave** (`octave`)

<!-- Hand-written notes go below this line. `loom modules --markdown` keeps them. -->

## When to use it

Use Saw for bright sounds with every harmonic, which a filter can then shape: basses, leads, and brass-like tones.

Patch a pitch into it and it plays, at middle C with nothing connected. Tune and Octave shift the pitch. A cable into Phase replaces its own phase, and then the wave follows the cable: share one Phase between several oscillators to keep them in step, or bend the phase first for a new wave. Its sharp edges are smoothed, so high notes do not gain harsh extra tones. To brighten the tone with a modulator, patch it into Phase mod: it moves where the wave is read, and a smooth modulator, such as a sine, keeps the pitch.

## Example patch

Plays a raw sawtooth wave an octave below middle C, with no cables in.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Saw Voice"),
    modules: [
        PatchModule(id: 1, kind: "loom.osc.saw@1", params: {"tune": -12}),
        PatchModule(id: 2, kind: "loom.io.audio-out@1"),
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
- [The Phase Mod example patch](../../examples/patches/phase-mod.ron)
- [Subtractive patch](../../examples/patches/subtractive.ron)
