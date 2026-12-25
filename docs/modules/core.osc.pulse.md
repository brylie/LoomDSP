# Pulse

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A pulse wave at the pitch, with a set width and every harmonic that fits, so high notes stay clean. A Phase cable drives it, Phase mod moves where the wave is read, and Sync restarts it when another phase wraps.

| | |
|---|---|
| ID | `core.osc.pulse` |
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
| **Out** (`out`) | audio | bipolar | Pulse wave, about -1 to 1. It ripples beside its jumps, up to about 1.2, or 1.4 for a narrow pulse, more under Sync or fast Phase mod. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Tune** (`tune`) | -48 to 48 st | 0 st | Shifts the pitch in semitones. Ignored while a phase cable is connected. |
| **Octave** (`octave`) | -10 to 10 oct, whole numbers | 0 oct | Shifts the pitch in octaves. Ignored while a phase cable is connected. |
| **Width** (`width`) | 0.01 to 0.99 | 0.5 | Share of the cycle spent high, from 0.01 to 0.99. 0.5 is a square wave. |

## Panel

11 by 7 grid units.

- Waveform face, with handles on **Width** (`width`)
- Knob: **Tune** (`tune`)
- Number: **Octave** (`octave`)
- Knob: **Width** (`width`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Pulse for hollow and buzzy sounds. Width sets how much of each cycle is high: 0.5 is a square wave, and narrow widths sound thinner. Moving the width with an LFO gives a slowly changing tone.

Patch a pitch into it and it plays, at middle C with nothing connected. Tune and Octave shift the pitch. A cable into Phase replaces its own phase, and then the wave follows the cable: share one Phase between several oscillators to keep them in step, or bend the phase first for a new wave. It plays only the harmonics that fit below half the sample rate, so high notes do not gain harsh extra tones. That makes a small ripple beside its jumps, up to about 1.2, or 1.4 when it is narrow: put Clamp after it if something needs a hard limit of 1. It still works as a gate or a clock. To brighten the tone with a modulator, patch it into Phase mod: it moves where the wave is read, and a smooth modulator, such as a sine, keeps the pitch.

For hard sync, patch a second Phase Generator into Sync. Each time that phase wraps, the wave starts its cycle again, so the tone takes that phase's pitch, and this oscillator's own pitch, Tune, and Octave move a bright edge through it: sweep Tune for the classic sync sound. The restarts are filtered, so very little aliases. While a Sync cable is in, the wave plays two samples late (42 microseconds at 48 kHz), which the filter needs. Mixed with a copy that is not synced, the two cancel a little near 12 kHz. Sync restarts only the oscillator's own phase: with a cable in Phase, Sync does nothing, so put a [Phase Generator](core.phase.generator.md) in that phase's path instead, and use its Reset.

For a sub octave under another oscillator, share its phase: patch one Phase into that oscillator and into Phase Ratio with Divide at 2 or 4, then Phase Ratio into this Pulse's Phase, at width 0.5 for a square. The sub stays locked to the main wave. The Phase Ratio page has this patch as its example. For a sub under audio that has no phase you can share, such as a sample or a live input, use [Subharmonic](core.fx.subharmonic.md), which follows the input's pitch.

## Example patch

Plays a thin pulse wave at middle C, with no cables in.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Pulse Voice"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.pulse@1", params: {"width": 0.25}),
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
- [Saw](core.osc.saw.md)
- [Phase Ratio](core.phase.ratio.md), for a sub octave
