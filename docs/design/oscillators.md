# Oscillators Specification

How the oscillators (Sine, Saw, Pulse, Triangle) take a pitch, how a phase cable takes over from it, and how a phase modulation input moves the phase they read.

- **Kind:** living specification.
- **Status:** Implemented (2026-11-09). Rule 2's phase replug fade ([#763](https://github.com/brylie/LoomDSP/issues/763)) Implemented, 2026-11-15. [Phase modulation](#phase-modulation) ([#711](https://github.com/brylie/LoomDSP/issues/711)) Implemented, 2026-12-06.
- **Decision behind it:** [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md) (unpatched phase inputs are wired for the player). [ADR-0071](../adr/0071-phase-modulation-in-cycles-after-the-phase-is-chosen.md) (phase modulation in cycles, added after the phase is chosen) supersedes one sentence of it. It builds on [ADR-0007](../adr/0007-polymorphic-signal-model.md) (pitch and phase signals) and [ADR-0017](../adr/0017-primitives-traits-and-abstractions.md) (one Oscillator type, built as several modules).
- **Use case and requirements:** UC1, FR-LIB-01, FR-LIB-02. Catalogue entry [MT-SRC-01](../product/module-catalogue.md).
- **See also:** [Wavetables](wavetables.md), the Wavetable oscillator, which follows these rules.
- **Background:** [Phase and cycles](../learn/phase-and-cycles.md) explains what a phase is. [Pitch at 0.1 per octave](../learn/pitch.md) explains the pitch scale. [Phase modulation and FM](../learn/phase-modulation.md) explains phase modulation, linear FM, and exponential FM.
- **Prior art:** a Eurorack VCO takes a 1 V per octave input and has its own tuning knobs. The phase input is a **normalled** jack, in Eurorack terms: wired inside to a default source (the own phase), which a cable replaces. Bitwig Grid makes phase a signal type of its own. A phase amount control on an oscillator does not say whether a cable replaces the oscillator's own phase or adds to it, so it is no evidence either way (ADR-0066 withdraws ADR-0042's reading of it). We take the conventions, not their designs.
- **Issues:** hard sync and a sub output are [#547](https://github.com/brylie/LoomDSP/issues/547). The phase replug fade is [#763](https://github.com/brylie/LoomDSP/issues/763). What the Phase module is for is [#712](https://github.com/brylie/LoomDSP/issues/712). Phase modulation is [#711](https://github.com/brylie/LoomDSP/issues/711).
- **Code:** `crates/loom-modules/src/osc.rs`; the shared ports, knobs, `PitchedPhase`, `split`, `PM_PORT`, and `shift` (shared with Phase Shift) in `crates/loom-modules/src/own_phase.rs`; `PortDefault::OwnPhase` in `crates/loom-core/src/descriptor/port.rs`. A new module with an own phase follows the checklist in ADR-0042.

## Goal

> I patch a note's pitch into a Saw and hear it at once. Later I patch one Phase into a Saw and a Sine, so they stay in lock, and bend that phase to get a new wave.

Phase drives everything in LoomDSP, but a player should not have to patch it by hand to hear an oscillator. So the phase is wired for them: with no cable, an oscillator runs its own phase. This is the same idea as an input that follows the transport with no cable ([clock](clock.md#default-inputs)).

## Behaviour

Sine, Saw, Pulse, and Triangle all have these ports and knobs. So does Wavetable, which adds a `position` knob and a table: its table, its band limit, and how it reads are in [wavetables](wavetables.md).

| | Name | Signal | With no cable | What it does |
|---|---|---|---|---|
| Input | `pitch` | pitch | 0, middle C | Sets the frequency, at 0.1 per octave. |
| Input | `phase` | phase | own phase | Position in the wave, from 0 to 1. A cable replaces the own phase. |
| Input | `phase_mod` | modulation | 0 | Moves where the wave is read, in cycles: 1 is one whole cycle. It adds to the own phase or to a phase cable. A modulator with no net phase advance, such as a sine, keeps the pitch; a wrapping phase ramp adds its own speed (rule 12). |
| Output | `out` | audio | | The wave, from -1 to 1. Wavetable plays its table as stored, which can pass 1 ([wavetables](wavetables.md#output)). |

| Knob | Range | Default | What it does |
|---|---|---|---|
| `tune` | -48 to 48 semitones | 0 | Shifts the pitch. Fractions of a semitone fine-tune it. |
| `octave` | -10 to 10 octaves | 0 | Shifts the pitch in whole octaves. |

Pulse also keeps its `width` knob. Its panel shows Tune, Octave, and Width, in that order. The others show Tune and Octave.

| What is connected | The wave follows |
|---|---|
| Nothing | Its own phase, at middle C plus the knobs. |
| `pitch` only | Its own phase, at the pitch plus the knobs. |
| `phase` | The cable. `pitch`, `tune`, and `octave` do nothing. |

`phase_mod` adds to whichever phase the wave follows ([phase modulation](#phase-modulation)).

## Rules

1. **With no phase cable, an oscillator runs its own phase.** The phase rises from 0 to 1 at the frequency of `pitch + tune / 120 + octave / 10`, exactly as a Phase module with the same knobs would make it. *Why:* one cable from a note should make a sound, as on any synthesizer. Making it the same as a Phase module, bit for bit, means a patch can drop a Phase module that only fed one oscillator and sound the same.
2. **A phase cable replaces the own phase,** like a normalled jack. The wave reads the cable, and `pitch`, `tune`, and `octave` are ignored. Phase modulation is a separate input, `phase_mod`, which adds to the phase after this choice ([rule 10](#phase-modulation)). *Why:* phase drives everything, and any phase must be able to drive any shape: one Phase for several shapes in lock, a phase from Phase Shift or Phase Scale to bend the wave, or a slow ramp to read the wave as a table. Adding the knobs to a cable's phase would give two ways to tune one oscillator, and a bent phase would no longer be the shape the player made. Plugging, moving, or pulling a phase cable while the patch plays switches the phase on the swap frame, and what the oscillator's output feeds fades over 5 ms, so the jump does not click ([live patching](live-patching.md), rule 9; [#763](https://github.com/brylie/LoomDSP/issues/763)).
3. **The own phase holds while a cable is connected.** When the cable is removed, the own phase continues from where it stopped. *Why:* it costs nothing while it is not heard, and a held phase gives the same result at any block size.
4. **The knobs are read every sample, with no smoothing.** `octave` is a whole number, and a modulated value rounds to one. Modulation can move both knobs. *Why:* the same as Phase, so rule 1 holds. A pitch step is not a click: the phase does not jump, only its speed changes.
5. **A wild pitch cannot stop the oscillator.** A pitch so high that the frequency overflows runs the phase at its largest step, just under half the sample rate, and a pitch that is not a number gives the same. The wave plays again as soon as the pitch is normal ([#121](https://github.com/brylie/LoomDSP/issues/121)). *Why:* a feedback patch can send any value into a pitch, and the sound must come back.
6. **A reset starts the own phase from 0.** The controller resets a new module once. *Why:* the same patch gives the same output, bit for bit.
7. **The band limit works the same from either phase.** Saw, Pulse, and Triangle smooth their edges from the step between this phase and the last one ([DSP algorithms](dsp-algorithms.md)). *Why:* one way to find the step means an own phase and a cable sound the same at the same speed.
8. **The phase input's default is "own phase".** It is a `PortDefault` of its own, so help pages and the inspector say "own phase", not "0". The engine reads it as 0, and the module uses its own phase. The registry refuses it on any input that is not a phase. *Why:* the help text must say what really happens, and the default only means something for a phase.
9. **The Sound source role has an optional `pitch` input and optional `tune` and `octave` knobs, `octave` a whole number.** *Why:* a slot that swaps a Saw for a Pulse keeps the cable into `pitch`, and the tuning carries across by name ([sub-patches](sub-patches.md)). Noise fills the role too, with none of them.

## Phase modulation

**Status:** Implemented, 2026-12-06 ([#711](https://github.com/brylie/LoomDSP/issues/711)). Decision: [ADR-0071](../adr/0071-phase-modulation-in-cycles-after-the-phase-is-chosen.md).

Phase modulation moves where the wave is read without changing how fast the phase runs. When the modulator is a sine, phase modulation and linear frequency modulation with a matching index sound alike. What differs is that phase modulation by a modulator with no net phase advance does not detune the oscillator as the depth grows; a wrapping phase ramp adds its own speed (rule 12, [phase modulation and FM](../learn/phase-modulation.md)).

10. **`phase_mod` moves the read position, in cycles.** The wave reads `wrap(wrap(phase) + wrap(phase_mod))`, where `phase` is the own phase or the cable's. 1 is one whole cycle, so a `phase_mod` of 0.25 reads a quarter of a cycle ahead. This is the same, bit for bit, as a Phase Shift with its knob at 0 in front of the wave and `phase_mod` patched into its `offset` input. Both use one function. *Why cycles:* phase is in cycles everywhere in LoomDSP, so a Phase output, an LFO, or another oscillator can be patched in with a known meaning. *Why the same as Phase Shift:* adding to a phase then means one thing in every module.
11. **`phase_mod` adds to a phase cable too.** Rule 2 still holds: a cable replaces the own phase, and `phase_mod` is added after that choice. *Why:* two oscillators driven by one Phase, one of them through Phase Scale, stay in an exact whole-number ratio, and an FM voice needs that. An input that stopped working while a cable is in could not serve such a voice. A shared or bent phase is still the one the player made, until they patch `phase_mod`.
12. **It is phase modulation, not frequency modulation.** `phase_mod` moves where the wave is read and leaves the selected phase as it is: the own phase at the pitch, or the phase cable (rule 2). A steady `phase_mod` turns the wave and keeps its pitch, and a DC offset on the modulator does not itself change the pitch. A `phase_mod` that wraps, such as a phase ramp, adds its own speed: a phase at twice the pitch, through Phase Scale ×2, reads the wave at three times the pitch. For a sine modulated by a sine, the sidebands sit at the oscillator's frequency plus and minus whole multiples of the modulator's, with levels J_k(β), at any depth (J. M. Chowning, "The Synthesis of Complex Audio Spectra by Means of Frequency Modulation", *J. Audio Eng. Soc.* 21(7), 1973, pp. 526–534). Those are the levels before folding: a sideband below 0 Hz folds back with its sign turned, and at a whole-number ratio two sidebands can land on one frequency and add, so a line's level can differ from J_k(β) ([sidebands](../learn/phase-modulation.md#sidebands)). *Why:* the depth can then rise without the pitch moving. Exponential FM through `pitch` detunes as the depth grows ([feedback FM](../learn/feedback-fm.md)).
13. **The depth is the size of the signal.** There is no depth knob. A sine from -1 to 1 moves the read position up to one whole cycle each way. That is a modulation index of 2π (the index is the peak swing in radians). Scale it before the input with Scale, or with an Amplifier that an envelope drives. *Why:* `pitch` and `phase` have no attenuator either, and one module in front gives the scale and its modulation. A knob on all four oscillators would grow their panels for that.

    | `phase_mod` peak | Index (radians) | What you hear, on a sine with a sine modulator at an audio rate |
    |---|---|---|
    | 0.01 | 0.06 | A faint edge: the first sidebands are 30 dB down |
    | 0.1 | 0.63 | Mellow, with a few partials: the first sidebands are about 10 dB down |
    | 0.3 | 1.9 | Bright and full: the first sidebands are louder than the carrier |
    | 1 | 6.3 | Bright and harsh, with energy spread over about 8 sidebands each side, aliasing from a modulator of about 2.5 kHz on a low carrier at 48 kHz, and sooner on a high one |

    A slow modulator moves the pitch only by ±2π·A·fm Hz, so 0.01 at 5 Hz is ±0.3 Hz. For vibrato, patch the LFO into `pitch`.

14. **The band limit follows the phase that is read.** Saw, Pulse, and Triangle work out their step from the phase after `phase_mod` (rule 7). So their edges are smoothed at the speed the wave is really read, including while `phase_mod` runs the phase backward.
    - **A step of half a cycle or more cannot be known**, and those samples alias, as a phase cable that jumps does ([#547](https://github.com/brylie/LoomDSP/issues/547)). A sine `phase_mod` of peak A at fm adds up to 2π·A·fm/fs cycles per sample. At A = 1 and 48 kHz, that reaches half a cycle at fm ≈ 3.8 kHz, less the oscillator's own step.
    - **Where the read phase turns back within one step of an edge,** the step for that sample is wrong, and the edge correction can give a one-sample error of up to 1. The output stays within -1 to 1. A phase cable that turns back does the same.
    - **Sine has no edges,** but sidebands above half the sample rate fold back on every shape, so deep or fast modulation aliases. On Saw, Pulse, and Triangle, harmonic k is modulated k times as deeply, so they alias at smaller depths than Sine. There is no oversampling.
    - *Why:* one rule for every phase. Oversampling would cost on every oscillator, modulated or not. A smaller depth or a lower modulator keeps the sidebands below Nyquist.
15. **A phase that is not finite (infinity or NaN) reads the wave at phase 0, as Phase Shift gives 0. A `phase_mod` that is not finite adds 0.** Each term is wrapped before they are added, so a huge value keeps only the fraction that an `f32` can hold. *Why:* the sound must come back as soon as the input is normal (rule 5).
16. **Unplugged, `phase_mod` reads 0, and for a finite phase the wave is the same, bit for bit, as without the input.** It is an ordinary modulation input with a default value (ADR-0043). So plugging or pulling a `phase_mod` cable ramps over 5 ms, and the read position does not jump ([live patching](live-patching.md), rule 9). A `phase_mod` cable that carries a wrapping phase can click once during that ramp, because a part of a wrap is not a whole cycle. When every `phase_mod` value of a block is 0, the oscillator skips the sum, which gives the same bits. The skip looks at the values only, never at whether a cable is in, so the ramp after a pull still plays. *Why:* existing patches sound the same, a replug does not jump, and an unplugged `phase_mod` costs almost nothing.
17. **The Sound source role has an optional `phase_mod` input.** *Why:* a slot that swaps a Saw for a Sine keeps the cable into `phase_mod`, as rule 9 keeps `pitch`. Noise fills the role with no `phase_mod`.

## The Phase module

**Status:** Implemented ([#712](https://github.com/brylie/LoomDSP/issues/712)). `loom.phase.generator` (MT-PHASE-01) makes a phase at a pitch. It is for a phase that is **shared** between shapes, or **bent** before one reads it. A single oscillator does not need one (rule 1).

| | |
|---|---|
| Inputs | `pitch` (pitch, default 0, middle C), `reset` (trigger, default 0) |
| Output | `phase` |
| Parameters | `tune` and `octave`, as on an oscillator |

1. **It keeps its pitch input, with `tune` and `octave`.** *Why:* what it shares it shares between oscillators, and they are tuned by pitch. One cable from a note then tunes every shape that reads it. Nothing needs to be patched: it runs at middle C with no cable, so it is a phase source as [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md) describes one, which needs no input.
2. **It has no rate in Hz.** *Why:* a mode would give one module two sets of controls, and the LFO already has one in Hz.
3. **The LFO's free phase stays the LFO's**, while its `phase` input is unplugged; a cable drives it in either mode ([ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)). *Why:* the LFO is set in Hz because a slow rate is heard as a speed, not as a pitch, and its wave and phase belong together. Its `phase` output gives that phase to anything.

| To get a phase at | Use |
|---|---|
| a pitch | Phase |
| a slow rate in Hz | the LFO's `phase` output |
| a note length | Clock |
| the bar or the beat | Transport, or no cable at all on an input that follows the bar |
| the speed of triggers from elsewhere | Clock to Phase |

## Acceptance criteria

- [x] Given no phase cable, when an oscillator plays a gliding pitch with tune 7 and octave -1, then its output is the same, bit for bit, as a Phase module with those knobs in front of it. Checked for all four (`osc/own_phase_tests.rs`).
- [x] Given nothing connected, a Saw plays middle C, 261.63 Hz.
- [x] Given a phase cable, changing `pitch`, `tune`, and `octave` does not change the output.
- [x] Given a cable connected and then removed, the own phase continues from where it stopped.
- [x] `octave` 1.4 plays the same as `octave` 1.
- [x] `octave` is declared a whole number on every module that has it, so its knob shows and saves only whole octaves (`octaves_are_whole_numbers`).
- [x] A pitch of 50, then NaN, gives finite output, and the wave plays again afterwards. The extreme-input test checks every oscillator's `pitch` stays bounded, and has a stated reason why it cannot match a clean render: the wave comes back at another point in its cycle.
- [x] A reset gives the same render again.
- [x] Reference renders of all four with only `pitch` connected match at block sizes 1, 77, and 512 (`tests/reference/*_at_pitch.wav`).
- [x] The registry refuses `PortDefault::OwnPhase` on an input that is not a phase.
- [x] The help pages show `own phase` as the phase input's default, and Tune and Octave on each oscillator.
- [x] Every example patch where a Phase module fed only one oscillator now patches the pitch into the oscillator, and its reference render does not change.
- [x] The Phase module's description and help page say when to use it, and which module to use instead for each other kind of phase ([The Phase module](#the-phase-module)).
- [x] Every registered module that declares an own phase moves with no cable and plays differently with a cable of zeros (`tests/own_phase.rs`), so a module that forgets its own phase fails. A voice past a narrower phase bundle runs its own phase too (`narrower_phase_bundles_pad_with_own_phase` in `tests/polyphony.rs`, on the sine), which a module that asks `!io.is_connected` instead of `io.uses_default` gets wrong.
- [x] With `phase_mod` unplugged, each oscillator's output equals the raw `loom_dsp::oscillator` shape fed the same phases, bit for bit, with the own phase and with a phase cable.
- [x] `mise run reference-report` on main and on the branch match line for line, sample counts and largest differences included.
- [x] `shift` equals Phase Shift's old expression bit for bit over the wrap edges, negatives, NaN, infinity, and 1e30. Phase Shift's references do not move.
- [x] A Sine at frame 0 on its own phase reads above 0.9999 with `phase_mod` 0.25, and below -0.9999 with `phase_mod` -0.25.
- [x] Each oscillator on its own phase with a moving `phase_mod` equals Phase, then Phase Shift with `phase_mod` at its `offset` input, then the same shape on a cable, bit for bit.
- [x] At f = 220 Hz, Saw, Pulse, and Triangle on their own phase with `phase_mod` from Phase(f) through Phase Scale ×2 (read speed 3f) match the same shape on Phase(f) through Phase Scale ×3, within 1e-4. With `phase_mod` from Phase(f) through Phase Scale ×4 and Phase Reverse (read speed -3f), they match the shape on Phase(f) through Phase Scale ×3 and Phase Reverse.
- [x] A Sine keeps its pitch under phase modulation. Fed exact phase cables at 1,200 Hz (carrier) and 300 Hz (modulator), with a `phase_mod` peak of 0.1 (β ≈ 0.628), over a whole number of 160-sample periods, the lines at fc, fc ± fm, and fc ± 2fm match J0, J1, and J2 within 1 % of each (J0 ≈ 0.904, J1 ≈ 0.299, J2 ≈ 0.048).
- [x] At 48 kHz, with fc 300 Hz and a `phase_mod` peak of 0.3 at fm 1,200 Hz, each sample from the second period on is within 1e-4 of the one 160 before it. The same modulator into `pitch` gives some sample more than 0.1 from the one 160 before it.
- [x] A DC `phase_mod` of 0.3 on a Sine at 300 Hz gives the same number of upward zero crossings over whole cycles, counted from off frame 0, as no `phase_mod`.
- [x] A Sine on a phase cable that is not finite, with `phase_mod` 0.25, reads 0. A `phase_mod` of NaN, then infinity, then 1e30 gives finite output, and the wave plays again afterwards.
- [x] Pulling a `phase_mod` cable that carries 0.25 from a Sine at middle C, at frame 39,424: from the step across the pull and for at least 5 ms, the largest step between output samples stays below twice the largest step of a plain Sine at that pitch. The ramp moves the read about 0.001 cycle per sample; a skipped ramp would jump by up to 1.4, depending on the phase at the pull, and the test checks that its own would-be jump is above 0.5.
- [x] Reference renders of all four with `pitch` and an audio-rate `phase_mod` match at block sizes 1, 77, and 512 (`tests/reference/*_with_pm.wav`).
- [x] Every module that declares a `phase_mod` input has it at input 2, and a constant `phase_mod` of 0.25 changes its output (`tests/own_phase.rs`).
- [x] A slot swap from Saw to Sine keeps the `phase_mod` cable.
- [x] `examples/patches/phase-mod.ron` renders to its reference.
- [x] The help pages show `phase_mod` on each oscillator. The Sound source role lists `phase_mod`.

## Out of scope

- **Hard sync and a sub output.** [#547](https://github.com/brylie/LoomDSP/issues/547). Both work on the own phase, so they build on this.
- **A linear FM input with a depth in Hz.** Phase modulation gives the same sounds (rule 12), and it already runs through zero.
- **A depth knob on `phase_mod`.** Rule 13 says why. A knob can be added later, with a default of 1, without changing any render.
- **Oversampling.** Rule 14 says why.
- **`phase_mod` on Phase, the LFO, and the Buffer Reader.** Phase Shift adds to any phase.
- **A phase output** on the oscillator. Phase gives one when a patch needs to share a phase.
- **A mark on the port for own phase.** Inputs that follow the transport show a clock mark, because they follow something outside the module ([panels](panels.md#clock-mark-on-transport-inputs)). An oscillator making its own phase is what an oscillator is expected to do, so the hover text is enough.
- **Smoothing on `tune` and `octave`.** Rule 4 says why it is not needed.

### Phase defaults in a bundle

A phase cable narrower than the oscillator's voice count supplies only its own
voices. Later voices read `OwnPhase`, as the bundle padding rule requires.
`PortIo::uses_default` distinguishes this case from a cable supplying a phase
value. `is_connected` still reports whether a cable exists. The shared own-phase
helper uses `uses_default`, so an unpatched voice and a padded voice both run
their own phase, while a real cable of zeros still holds its phase at zero.
