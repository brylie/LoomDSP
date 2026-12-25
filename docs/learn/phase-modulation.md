# Phase Modulation and FM

When the modulator is a sine, phase modulation and linear frequency modulation with a matching index sound the same. What differs is that phase modulation does not detune the carrier as the depth grows, as exponential FM through Pitch does. This explainer shows why, what the depth means, and where the sound starts to alias. It is for players who want an FM tone, and for developers who wonder why Kudelma's oscillators have a `phase_mod` input and not a linear FM input.

- **Kind:** explainer.
- **Used by:** [oscillators specification](../design/oscillators.md#phase-modulation), [ADR-0071](../adr/0071-phase-modulation-in-cycles-after-the-phase-is-chosen.md), the example patch `patch-library/patches/phase-mod.ron`.
- **Related:** [Phase and cycles](phase-and-cycles.md), [Why feedback FM turns to noise](feedback-fm.md), [Pitch at 0.1 per octave](pitch.md).
- **Code:** `PM_PORT` and `shift` in [`own_phase.rs`](../../crates/kudelma-modules/src/own_phase.rs), and the oscillators `core.osc.sine`, `saw`, `pulse`, and `triangle` in [`osc.rs`](../../crates/kudelma-modules/src/osc.rs).

## Three ways to wobble an oscillator

An oscillator reads a wave at a phase, and the phase runs at the oscillator's frequency ([phase and cycles](phase-and-cycles.md)). A second signal, the **modulator**, can change that in three ways.

| Kind | What the modulator changes | In Kudelma |
|---|---|---|
| Exponential FM | The pitch, in octaves | Patch into `pitch` |
| Linear FM | The frequency, in Hz | No input of its own (see below) |
| Phase modulation (PM) | Where the wave is read, in cycles | Patch into `phase_mod` |

**Exponential FM** is what a pitch input does. Pitch is 0.1 per octave, so a modulator that swings by 0.1 moves the frequency an octave up and an octave down. An octave up adds more hertz than an octave down takes away, so the average frequency rises as the depth grows, and the note goes out of tune. That is fine for vibrato, and the wrong tool for an FM tone ([feedback FM](feedback-fm.md)).

**Linear FM** adds hertz to the frequency. Its average stays put as long as the modulator has no DC offset. An offset detunes it.

**Phase modulation** leaves the frequency alone and moves the read position instead. The oscillator's phase runs at its pitch as always, and the wave is read at that phase plus the modulator.

## Why PM keeps the pitch

Frequency is how fast the phase moves. Write the phase the wave is read at, in cycles, as

> θ(t) = fc·t + m(t)

where fc is the oscillator's frequency and m(t) is the modulator. The frequency is how fast θ grows:

> f(t) = fc + m′(t)

So phase modulation by m is linear FM by m′, the rate of change of m. Two things follow from first principles:

- **A DC offset in m does nothing to the pitch.** A constant has no rate of change, so f stays fc. The wave is only turned.
- **The average pitch stays fc for any m that comes back to the value it started from,** such as a sine or any other modulator that moves smoothly, without whole-cycle jumps. Its rate of change averages to zero.
- **A phase ramp is the exception.** A ramp from 0 to 1 that wraps never comes back down: its wrap is a whole cycle, which the wave cannot tell from no jump at all. So it adds its own speed. A phase at twice the carrier, patched into `phase_mod`, reads the wave at three times the carrier's pitch.

Linear FM gives the same sounds as PM: modulate the frequency by a cosine and the phase moves by a sine. PM runs through zero by itself: when m′ is more negative than fc, the phase runs backward for a moment. So Kudelma has a phase modulation input and no linear FM input with a depth in Hz ([ADR-0071](../adr/0071-phase-modulation-in-cycles-after-the-phase-is-chosen.md)). J. O. Smith's *Spectral Audio Signal Processing*, in its page "Frequency Modulation (FM) Synthesis", takes the same view: FM can also be regarded as phase modulation.

## The FM voice is phase modulation

John Chowning's paper that started FM synthesis writes the voice as

> e = A·sin(αt + I·sin βt)

The modulator, `I·sin βt`, sits inside the sine, added to the carrier's phase. That is phase modulation (J. M. Chowning, "The Synthesis of Complex Audio Spectra by Means of Frequency Modulation", *J. Audio Eng. Soc.* 21(7), 1973, pp. 526–534). The bright, bell-like and brassy sounds of FM synthesis come from this formula.

## Depth: the index, in cycles and in radians

In Kudelma, `phase_mod` is in cycles, like every phase: 1 is one whole cycle. A sine modulator of peak A moves the read position up to A cycles each way.

The **modulation index** β is the same swing in radians, the unit of Chowning's formula: β = 2π·A. A full-scale sine, from -1 to 1, gives β = 2π ≈ 6.3, which is very deep. There is no depth knob on the oscillator, so scale the modulator first with Depth and Offset, or with an Amplifier that an envelope drives.

| `phase_mod` peak | Index (radians) | What you hear, on a sine with a sine modulator at an audio rate |
|---|---|---|
| 0.01 | 0.06 | A faint edge: the first sidebands are 30 dB down |
| 0.1 | 0.63 | Mellow, with a few partials: the first sidebands are about 10 dB down |
| 0.3 | 1.9 | Bright and full: the first sidebands are louder than the carrier |
| 1 | 6.3 | Bright and harsh, with energy spread over about 8 sidebands each side, aliasing from a modulator of about 2.5 kHz on a low carrier at 48 kHz, and sooner on a high one |

A slow modulator moves the pitch only by ±2π·A·fm Hz, so 0.01 at 5 Hz is ±0.3 Hz. For vibrato, patch the LFO into `pitch`.

## Sidebands

A sine carrier at fc, phase-modulated by a sine at fm with index β, is a sum of sines:

> sin(2π·fc·t + β·sin 2π·fm·t) = Σ J_k(β)·sin(2π·(fc + k·fm)·t), for every whole number k

J_k is the Bessel function of the first kind. Each line sits at the carrier plus or minus a whole multiple of the modulator, so the spectrum is in tune with them both, at any depth. Only the levels change with β.

At β = 0.628 (a `phase_mod` peak of 0.1), J0 ≈ 0.904, J1 ≈ 0.299, and J2 ≈ 0.048. The carrier keeps most of the level, and the first pair of sidebands is about 10 dB down.

**Sidebands below 0 Hz fold back.** A line at a negative frequency sounds at the same positive frequency, with its sign turned. At a whole-number ratio it lands on another line and adds to it. In `phase-mod.ron` the modulator runs at twice the carrier, so the line at fc - 2fc = -fc folds onto fc. Its level, J1 with both signs turned, adds to J0. That is why the fundamental of that patch reads about 1.2 at a depth of 0.1, not 0.904. The lines then sit at odd multiples of fc only, which sounds hollow and reed-like.

## Bandwidth and aliasing

J_k(β) falls fast once k passes about β + 1. So a deeper index spreads the sound over more sidebands, about β + 1 of them each side. At β = 2π, J8 ≈ 0.073 (-23 dB) and J10 ≈ 0.010 (-40 dB).

A digital signal holds only frequencies below half the sample rate (24 kHz at 48 kHz). A sideband above that folds back to a lower, unrelated frequency, which sounds like noise ([feedback FM](feedback-fm.md)). The highest loud sideband sits near fc + (β + 1)·fm, so the limit depends on both the carrier and the modulator. At β = 2π, the sidebands from fc + 8fm to fc + 10fm must stay below 24 kHz. On a low carrier, a few hundred hertz, they reach it once fm is about 2.4 to 3 kHz, so a full-scale `phase_mod` aliases from a modulator of about 2.5 kHz. A higher carrier aliases sooner: at fc = 10 kHz and fm = 2 kHz, fc + 8fm is already 26 kHz.

There is also a hard limit on the speed of the read position. A sine `phase_mod` of peak A at fm moves the phase by up to 2π·A·fm/fs cycles per sample. At A = 1 and 48 kHz, that reaches half a cycle per sample at fm ≈ 3.8 kHz. Past it, the step from one sample to the next cannot be known, because a step of 0.6 looks the same as a step of -0.4.

### Saw, Pulse, and Triangle

These shapes have harmonics, and harmonic k of the carrier is phase-modulated k times as deeply: a shift of A cycles is k·A cycles of the k-th harmonic. So they alias at smaller depths than Sine.

Saw and Pulse read a table that holds only the harmonics that fit at the wave's speed. At very low speeds they play the plain shape, jumps and all, where the little that folds back is quiet. Triangle has corners and no jumps, so it is the plain shape with each corner rounded a little, which lowers the harmonics that fold back but does not remove them all. Each of the three takes its speed from the step between this sample's phase and the last one ([oscillators](../design/oscillators.md), rule 7). With `phase_mod`, that is the step of the phase after `phase_mod`, so it is the speed the wave is really read at, forward or backward. A fast part of the sweep of a Saw or Pulse plays fewer harmonics, and a slow part more. Where the read position turns back within one sample, the step is too small for that sample, and a little more folds back.

This limits the wave's own harmonics, not the sidebands that the modulation makes. The oscillators do not run faster than the sample rate to catch those. A smaller depth or a lower modulator keeps the sidebands below half the sample rate.

## Plugging a cable into `phase_mod`

`phase_mod` is a modulation input. When its cable changes, its value ramps from the old signal to the new one over 5 ms ([live patching](../design/live-patching.md), rule 9), so the read position does not jump.

One case can click once. A Phase output wraps from 1 back to 0, which is no jump for the wave, because a whole cycle reads the same place. During the 5 ms ramp, though, the wrap is only part of a cycle, so the read position jumps by that part.

## Two patches

**A ratio-locked pair** (`patch-library/patches/phase-mod.ron`). One Phase runs at the note's pitch. It drives the carrier Sine's `phase` directly, and the modulator Sine's `phase` through Phase Ratio ×2, so the modulator runs at exactly twice the carrier. The modulator goes through a Depth and Offset, labelled "PM depth", into the carrier's `phase_mod`. Turn PM depth up for a brighter tone: 0.1 is mellow and reed-like, 0.3 bright, 1 harsh.

*Why Phase Ratio:* two oscillators tuned an octave apart are only close to 2:1, because a pitch of 0.1 cannot be held exactly in an `f32`. They drift apart very slowly. Phase Ratio is exact. This is also why `phase_mod` adds to a phase cable, not only to the oscillator's own phase.

**Feedback.** Patch a Sine's output through a Depth and Offset into its own `phase_mod`. The compiler puts a one-sample delay in the loop ([feedback loops](feedback-loops.md)). The tone grows brighter as the depth rises, and rough at high depth, but it stays far tamer than feedback through `pitch` ([feedback FM](feedback-fm.md)).

## In Kudelma

| Piece | What it does |
|---|---|
| `phase_mod` on `core.osc.sine`, `saw`, `pulse`, `triangle` | Adds to the phase the wave reads, in cycles, after the own phase or a phase cable is chosen. |
| `own_phase::shift` | The sum: `wrap(wrap(phase) + knob + wrap(phase_mod))`. A phase that is not finite gives 0, and a `phase_mod` that is not finite adds 0. |
| `core.phase.shift` (Phase Shift) | The same sum as a module of its own, for any phase. |
| `own_phase::PM_PORT` | The input's description, shared by the four oscillators. |

## Further reading

- John Chowning, "The Synthesis of Complex Audio Spectra by Means of Frequency Modulation", *Journal of the Audio Engineering Society* 21(7), 1973, pp. 526–534.
- Julius O. Smith, *Spectral Audio Signal Processing*, the page "Frequency Modulation (FM) Synthesis" (free online at ccrma.stanford.edu/~jos).
