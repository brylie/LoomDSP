# ADR-0071: Phase modulation in cycles, added after the phase is chosen

- **Status:** Accepted
- **Date:** 2026-12-06
- **Related requirements:** FR-LIB-02
- **Specification:** [Oscillators, Phase modulation](../design/oscillators.md#phase-modulation)
- **Explainer:** [Phase modulation and FM](../learn/phase-modulation.md)
- **Supersedes:** [ADR-0042](0042-unpatched-phase-inputs-are-wired-for-the-player.md) in part: "Phase modulation that adds to the own phase is a separate input, added with the FM operator (MT-SRC-07)." Phase modulation is the oscillators' `pm` input, added after the own phase or a cable is chosen. Everything else in ADR-0042 still holds.
- **Decided by:** the navigator, for the maintainer.

## Context

The catalogue entry for the oscillator, MT-SRC-01, promises pitch, phase, and frequency modulation inputs. ADR-0042 made the phase input normalled to the oscillator's own phase, and left modulation that adds to that phase for a separate input, to come with the FM operator (MT-SRC-07).

Until now the only way to modulate an oscillator's speed was its `pitch` input. That is exponential FM: a modulator into `pitch` moves the frequency by octaves, so the average pitch drifts as the depth grows, and deep settings turn to noise ([feedback FM](../learn/feedback-fm.md)). The FM voice needs a modulation whose depth can rise while the pitch holds.

Two more things shape the choice. An FM voice keeps its oscillators at a whole-number ratio by driving them from one Phase, through Phase Scale, so the input must work while a phase cable is in. And Phase Shift already adds a signal, in cycles, to a phase.

## Options considered

1. **Linear FM in Hz,** added to the speed inside the own phase. Through zero, it gives the classic sounds. But it needs a depth scale in Hz, a DC offset on the modulator detunes the oscillator, and it cannot act on a phase cable, whose speed the oscillator does not set.
2. **Phase modulation in cycles, added to the own phase only.** It keeps the pitch, but it goes dead while a phase cable is in, so a voice driven from one Phase could not use it.
3. **Phase modulation in cycles, added after the phase is chosen,** whether that is the own phase or a cable. No depth knob: the size of the signal is the depth. (Chosen.)
4. **The same as option 3, with a depth knob.** A knob scales the signal before it is added. It grows four panels for a scale that one module in front already gives, and it would need its own glide.

## Decision

Option 3. The oscillators that run the shared own-phase code have a `pm` input, in cycles, with a default of 0. The wave reads `wrap(wrap(phase) + wrap(pm))`, where `phase` is the own phase or the cable's. This is the same function as Phase Shift, so an oscillator with `pm` is the same, bit for bit, as a Phase Shift in front of it. There is no depth knob. Phase modulation stands in place of the linear FM that MT-SRC-01 names.

The reasons:

- **It is the FM voice's own formula.** Chowning writes the voice as `e = A·sin(αt + I·sin βt)`: the modulator sits inside the phase, so it is phase modulation. Its sidebands sit at the carrier plus and minus whole multiples of the modulator, at any depth, so the pitch holds as the depth rises (J. M. Chowning, "The Synthesis of Complex Audio Spectra by Means of Frequency Modulation", *J. Audio Eng. Soc.* 21(7), 1973, pp. 526–534).
- **It gives linear FM's sounds.** Frequency is the rate of change of phase, so phase modulation by a signal is linear FM by that signal's rate of change. It already runs through zero.
- **It works with a phase cable.** Ratio-locked voices, one Phase through Phase Scale into several oscillators, need it there.
- **One meaning for adding to a phase.** Phase Shift and `pm` share one function.
- **No knob.** `pitch` and `phase` have no attenuator either. Multiply, or an Amplifier that an envelope drives, scales the depth and lets it move.

## Consequences

- Every oscillator that uses the shared own-phase code gets `pm` at input 2 through `split`, including the Wavetable when it is built ([#1027](https://github.com/brylie/LoomDSP/issues/1027)). The build fails if `pm` is anywhere else.
- The oscillator tiles grow by one input row.
- An unplugged `pm` adds 0, so every existing patch sounds the same, bit for bit, for a finite phase.
- A phase cable that is not finite now reads the wave at phase 0, as Phase Shift does.
- The Buffer Reader, Phase, and the LFO get no `pm`. Phase Shift adds to any phase.
- A depth knob can be added later with a default of 1, which changes no render.
- The FM operator (MT-SRC-07) builds on `pm`.
- Deep or fast modulation aliases. There is no oversampling ([oscillators](../design/oscillators.md#phase-modulation), rule 14).

## Prior art

Many Eurorack oscillators have a PM input beside their FM input, and Bitwig Grid gives its oscillators phase inputs. We take the idea of a phase modulation jack, not their designs ([ADR-0018](0018-clean-room-module-development.md)).
