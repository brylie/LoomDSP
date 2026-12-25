# Oscillator

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

A sine, triangle, saw, or pulse wave at the pitch, clean on high notes too. A Phase cable drives it, Phase mod moves where the wave is read, and Sync restarts it when another phase wraps.

| | |
|---|---|
| ID | `core.osc.oscillator` |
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
| **Out** (`out`) | audio | bipolar | The wave, about -1 to 1. A saw and a pulse ripple beside their jumps, up to about 1.2, or 1.4 for a narrow pulse, more under Sync or fast Phase mod. |

## Parameters

| Parameter | Range | Default | Description |
|---|---|---|---|
| **Shape** (`shape`) | Sine, Triangle, Saw, or Pulse | Sine | The wave: sine, triangle, saw or pulse. A change fades in 5 ms, so it does not click. |
| **Width** (`width`) | 0.01 to 0.99 (shown as 1% to 99%) | 50% | Share of the cycle the pulse spends high. 50% is a square wave. |
| **Tune** (`tune`) | -48 to 48 st | 0 st | Shifts the pitch in semitones. Ignored while a phase cable is connected. |
| **Octave** (`octave`) | -10 to 10 oct, whole numbers | 0 oct | Shifts the pitch in octaves. Ignored while a phase cable is connected. |

## Panel

11 by 10 grid units.

- Waveform face, with handles on **Width** (`width`)
- Select: **Shape** (`shape`)
- Knob: **Width** (`width`)
- Knob: **Tune** (`tune`)
- Number: **Octave** (`octave`)

<!-- Hand-written notes go below this line. `kudelma modules --markdown` keeps them. -->

## When to use it

Use Oscillator for a steady tone at a pitch: the sound a synthesizer voice starts from. Shape picks the wave:

- **Sine** is a pure tone with no harmonics: a deep sub bass, a test tone, or either side of frequency modulation.
- **Triangle** is soft, with few harmonics, between a sine and a square. It suits gentle leads and flute-like sounds. Its corners are smoothed, so high notes stay clean.
- **Saw** is bright, with every harmonic, which a filter can then shape: basses, leads, and brass-like tones.
- **Pulse** is hollow and buzzy. Width sets how much of each cycle is high: 50% is a square wave, and narrow widths sound thinner. Moving the width with an LFO gives a slowly changing tone. Width shows only on this shape.

Shape can change while a note plays. The change fades over 5 ms, so it does not click. Modulation can move Shape too, up to about 200 changes a second. When it asks for more, some shapes are skipped. To mix two waves fast, use two Oscillators and a [Crossfade](core.mix.crossfade.md).

Patch a pitch into it and it plays, at middle C with nothing connected. Tune and Octave shift the pitch. A cable into Phase replaces its own phase, and then the wave follows the cable: share one phase between several oscillators to keep them in step, or bend the phase first for a new wave. It plays only the harmonics that fit below half the sample rate, so high notes do not gain harsh extra tones. That makes a small ripple beside the jumps of a saw and a pulse, up to about 1.2, or 1.4 for a narrow pulse: put Clamp after it if something needs a hard limit of 1. A pulse still works as a gate or a clock. To brighten the tone with a modulator, patch it into Phase mod: it moves where the wave is read, and a smooth modulator, such as a sine, keeps the pitch.

For hard sync, patch a second Phase Generator into Sync. Each time that phase wraps, the wave starts its cycle again, so the tone takes that phase's pitch, and this oscillator's own pitch, Tune, and Octave move a bright edge through it: sweep Tune for the classic sync sound. The restarts are filtered, so very little aliases. While a Sync cable is in, the wave plays two samples late (42 microseconds at 48 kHz), which the filter needs. Mixed with a copy that is not synced, the two cancel a little near 12 kHz. Sync restarts only the oscillator's own phase: with a cable in Phase, Sync does nothing, so put a [Phase Generator](core.phase.generator.md) in that phase's path instead, and use its Reset.

For a sub octave, share the phase: patch one Phase Generator into this oscillator and into Phase Ratio with Divide at 2 or 4, then Phase Ratio into the Phase of a second Oscillator, on Pulse at a width of 50% for a square. The sub stays locked to the main wave. The Phase Ratio page has this patch as its example. For a sub under audio that has no phase you can share, such as a sample or a live input, use [Subharmonic](core.fx.subharmonic.md), which follows the input's pitch.

## Example patch

Plays a raw saw wave an octave below middle C, with no cables in.

```ron example
Patch(
    version: 1,
    metadata: Metadata(name: "Saw Voice"),
    modules: [
        PatchModule(id: 1, kind: "core.osc.oscillator@1", params: {"shape": "Saw", "octave": -1.0}),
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
- [Why feedback FM turns to noise](../learn/feedback-fm.md)
- [The Phase Mod example patch](../../patch-library/patches/phase-mod.ron)
- [Subtractive patch](../../patch-library/patches/subtractive.ron)
- [Sine patch](../../patch-library/patches/sine.ron)
- [Wavetable](core.osc.wavetable.md), for waves of your own
- [Phase Ratio](core.phase.ratio.md), for a sub octave
