# Oscillators Specification

How the oscillators (the Oscillator, with its shapes Sine, Triangle, Saw, and Pulse, the [Wavetable](wavetables.md), and the [Chaotic source](#chaotic-source)) take a pitch, how a phase cable takes over from it, how a phase modulation input moves the phase they read, and how another phase restarts theirs (hard sync).

- **Kind:** living specification.
- **Status:** Implemented (2026-11-09). Rule 2's phase replug fade ([#763](https://github.com/brylie/LoomDSP/issues/763)) Implemented, 2026-11-15. [Phase modulation](#phase-modulation) ([#711](https://github.com/brylie/LoomDSP/issues/711)) Implemented, 2026-12-06. [Hard sync](#hard-sync) ([#547](https://github.com/brylie/LoomDSP/issues/547)) Implemented, 2026-12-13. [The sub octave](#the-sub-octave) is a patch, not a port, Agreed 2026-12-13. [Chaotic source](#chaotic-source) (MT-SRC-04, part of [#1005](https://github.com/brylie/LoomDSP/issues/1005)) Implemented, 2026-12-14. [Shapes](#shapes) ([#1348](https://github.com/brylie/Kudelma/issues/1348)) Implemented, 2026-12-25.
- **Decision behind it:** [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md) (unpatched phase inputs are wired for the player). [ADR-0071](../adr/0071-phase-modulation-in-cycles-after-the-phase-is-chosen.md) (phase modulation in cycles, added after the phase is chosen) supersedes one sentence of it. It builds on [ADR-0007](../adr/0007-polymorphic-signal-model.md) (pitch and phase signals) and [ADR-0017](../adr/0017-primitives-traits-and-abstractions.md) (one Oscillator type, built as several modules). [ADR-0103](../adr/0103-one-oscillator-with-a-shape-list.md) (the four basic shapes are one module) supersedes a part of it.
- **Use case and requirements:** UC1, FR-LIB-01, FR-LIB-02. Catalogue entries [MT-SRC-01](../product/module-catalogue.md) and MT-SRC-04 (Chaotic source).
- **See also:** [Wavetables](wavetables.md), the Wavetable oscillator, which follows these rules.
- **Background:** [Phase and cycles](../learn/phase-and-cycles.md) explains what a phase is. [Pitch at 0.1 per octave](../learn/pitch.md) explains the pitch scale. [Phase modulation and FM](../learn/phase-modulation.md) explains phase modulation, linear FM, and exponential FM.
- **Prior art:** a Eurorack VCO takes a 1 V per octave input and has its own tuning knobs. The phase input is a **normalled** jack, in Eurorack terms: wired inside to a default source (the own phase), which a cable replaces. Bitwig Grid makes phase a signal type of its own. A phase amount control on an oscillator does not say whether a cable replaces the oscillator's own phase or adds to it, so it is no evidence either way (ADR-0066 withdraws ADR-0042's reading of it). We take the conventions, not their designs.
- **Issues:** hard sync and the sub octave are [#547](https://github.com/brylie/LoomDSP/issues/547). The phase replug fade is [#763](https://github.com/brylie/LoomDSP/issues/763). What the Phase Generator is for is [#712](https://github.com/brylie/LoomDSP/issues/712). Phase modulation is [#711](https://github.com/brylie/LoomDSP/issues/711).
- **Code:** `crates/kudelma-modules/src/osc.rs`; the shared ports, knobs, `PitchedPhase`, `split`, `PM_PORT`, `SYNC_PORT`, `HardSync`, and `shift` (shared with Phase Shift) in `crates/kudelma-modules/src/own_phase.rs`; the sync algorithm in `crates/kudelma-dsp/src/hard_sync.rs`; the Chaotic source in `crates/kudelma-modules/src/chaos.rs`, with its algorithm in `crates/kudelma-dsp/src/systems/chaotic_source.rs` and `stochastic.rs`; `PortDefault::OwnPhase` in `crates/kudelma-core/src/descriptor/port.rs`. A new module with an own phase follows the checklist in ADR-0042.

## Goal

> I patch a note's pitch into an Oscillator and hear it at once. I try its other shapes while the note plays. Later I patch one phase into two Oscillators, a saw and a sine, so they stay in lock, and bend that phase to get a new wave.

Phase drives everything in Kudelma, but a player should not have to patch it by hand to hear an oscillator. So the phase is wired for them: with no cable, an oscillator runs its own phase. This is the same idea as an input that follows the transport with no cable ([clock](clock.md#default-inputs)).

## Behaviour

The Oscillator (`core.osc.oscillator`) has these ports and settings. Below, Sine, Triangle, Saw, and Pulse are its [shapes](#shapes). Wavetable has the same ports, Tune, and Octave, and adds a `position` knob and a table: its table, its band limit, and how it reads are in [wavetables](wavetables.md).

| | Name | Signal | With no cable | What it does |
|---|---|---|---|---|
| Input | `pitch` | pitch | 0, middle C | Sets the frequency, at 0.1 per octave. |
| Input | `phase` | phase | own phase | Position in the wave, from 0 to 1. A cable replaces the own phase. |
| Input | `phase_mod` | modulation | 0 | Moves where the wave is read, in cycles: 1 is one whole cycle. It adds to the own phase or to a phase cable. A modulator with no net phase advance, such as a sine, keeps the pitch; a wrapping phase ramp adds its own speed (rule 12). |
| Input | `sync` | phase | 0, never syncs | Hard sync: each wrap of this phase restarts the own phase ([hard sync](#hard-sync)). |
| Output | `out` | audio | | The wave. Sine and Triangle stay from -1 to 1, and under hard sync can pass 1 by about 0.05 beside a restart. Saw and Pulse are near -1 and 1 and ripple past them beside a jump (rule 7). Wavetable plays its table as stored, which can pass 1 ([wavetables](wavetables.md#output)). |

| Setting | Range | Default | What it does |
|---|---|---|---|
| `shape` | Sine, Triangle, Saw, Pulse | Sine | The wave ([shapes](#shapes)). |
| `width` | 0.01 to 0.99 | 0.5 | On Pulse only: the share of the cycle the wave spends high. It reads as a percentage, 1% to 99%. |
| `tune` | -48 to 48 semitones | 0 | Shifts the pitch. Fractions of a semitone fine-tune it. |
| `octave` | -10 to 10 octaves | 0 | Shifts the pitch in whole octaves. |

**The panel** is 11 × 10 grid units. A [Waveform face](module-faces.md#the-waveform-face) stands across the top, 11 × 4: one still cycle of the chosen shape and, under it, the notes the voices play now, "C4, E4, G4". Under it Shape has a row of its own, as wide as the face. The last row is Tune, Octave, and, on Pulse, Width. Width shows only on Pulse, on the panel and as a handle on the face's falling edge, and keeps its value while it is hidden. On the other shapes Tune and Octave stand in the middle of their row, as in any row with a hidden control ([panels](panels.md#panel-layout)). Shape and the tile's size stay the same on every shape. *Why Shape has its own row:* a player steps through the shapes with the pointer on the list or with the arrow keys, and a list that moves away is hard to use. *Why Tune and Octave may move:* they move only when the shape changes to or from Pulse, when the hand is on Shape.

The face's name ends with the shape, so a screen reader says "Oscillator waveform, Saw shape" before the notes. *Why:* two Oscillators must be told apart by ear.

Each voice publishes its pitch with the knobs counted, as the `note` display value, not a number while a Phase cable drives the wave. A display value keeps the module scheduled, so an unplugged oscillator still shows its note ([module faces](module-faces.md#the-waveform-face)).

| What is connected | The wave follows |
|---|---|
| Nothing | Its own phase, at middle C plus the knobs. |
| `pitch` only | Its own phase, at the pitch plus the knobs. |
| `phase` | The cable. `pitch`, `tune`, and `octave` do nothing. |

`phase_mod` adds to whichever phase the wave follows ([phase modulation](#phase-modulation)).

## Rules

1. **With no phase cable, an oscillator runs its own phase.** The phase rises from 0 to 1 at the frequency of `pitch + tune / 120 + octave / 10`, exactly as a Phase Generator with the same knobs would make it. *Why:* one cable from a note should make a sound, as on any synthesizer. Making it the same as a Phase Generator, bit for bit, means a patch can drop a Phase Generator that only fed one oscillator and sound the same.
2. **A phase cable replaces the own phase,** like a normalled jack. The wave reads the cable, and `pitch`, `tune`, and `octave` are ignored. Phase modulation is a separate input, `phase_mod`, which adds to the phase after this choice ([rule 10](#phase-modulation)). *Why:* phase drives everything, and any phase must be able to drive any shape: one Phase for several shapes in lock, a phase from Phase Shift or Phase Ratio to bend the wave, or a slow ramp to read the wave as a table. Adding the knobs to a cable's phase would give two ways to tune one oscillator, and a bent phase would no longer be the shape the player made. Plugging, moving, or pulling a phase cable while the patch plays switches the phase on the swap frame, and what the oscillator's output feeds fades over 5 ms, so the jump does not click ([live patching](live-patching.md), rule 9; [#763](https://github.com/brylie/LoomDSP/issues/763)).
3. **The own phase holds while a cable is connected.** When the cable is removed, the own phase continues from where it stopped. *Why:* it costs nothing while it is not heard, and a held phase gives the same result at any block size.
4. **The knobs are read every sample, with no smoothing.** `octave` is a whole number, and a modulated value rounds to one. Modulation can move both knobs. *Why:* the same as Phase, so rule 1 holds. A pitch step is not a click: the phase does not jump, only its speed changes.
5. **A wild pitch cannot stop the oscillator.** A pitch so high that the frequency overflows runs the phase at its largest step, just under half the sample rate, and a pitch that is not a number gives the same. The wave plays again as soon as the pitch is normal ([#121](https://github.com/brylie/LoomDSP/issues/121)). *Why:* a feedback patch can send any value into a pitch, and the sound must come back.
6. **A reset starts the own phase from 0.** The controller resets a new module once. *Why:* the same patch gives the same output, bit for bit.
7. **The band limit works the same from either phase.** Saw, Pulse, and Triangle take their band limit from the step between this phase and the last one ([DSP algorithms](dsp-algorithms.md#two-layers-for-band-limited-shapes)). *Why:* one way to find the step means an own phase and a cable sound the same at the same speed.
   - **Saw and Pulse read a table of one saw,** kept as copies with fewer and fewer harmonics, so each pitch plays every harmonic that fits below half the sample rate and none above it. Pulse is the difference of two reads, `width` apart, and keeps the mean of a plain pulse, `2 width - 1`. Measured at 48 kHz, aliasing is 80 dB or more below a saw from 55 Hz to 7 kHz, and 60 dB or more below the narrowest pulse.
   - **A slow phase goes over to the plain shape.** From 20 Hz down to 5 Hz (at 48 kHz) the table fades into the plain saw or pulse, and a phase that is slower or stands still reads the plain shape exactly. *Why:* a Saw on a still or slow phase is a shape to read, and a table would round its corner. The plain shape aliases more, about 44 dB below the wave at 2 Hz, so a very slow Saw heard as clicks is as clean as any plain one and no cleaner.
   - **The wave ripples beside a jump.** Saw and Pulse pass 1 there, by up to about 0.2, and a narrow Pulse by up to 0.4. *Why it is not cut off:* a wave with no harmonics past a limit has this ripple. Clipping it makes new harmonics, which alias. Use Clamp after it where a hard limit matters. A Pulse still gives one edge per cycle in a gate, clock, or reset input.
   - **Triangle rounds its corners** with a short correction, and stays from -1 to 1.
8. **The phase input's default is "own phase".** It is a `PortDefault` of its own, so help pages and the inspector say "own phase", not "0". The engine reads it as 0, and the module uses its own phase. The registry refuses it on any input that is not a phase. *Why:* the help text must say what really happens, and the default only means something for a phase.
9. **The Sound source role has an optional `pitch` input and optional `tune` and `octave` knobs, `octave` a whole number.** *Why:* a slot that swaps an Oscillator for a Wavetable keeps the cable into `pitch`, and the tuning carries across by name ([sub-patches](sub-patches.md)). Noise fills the role too, with none of them.

## Shapes

**Status:** Implemented, 2026-12-25 ([#1348](https://github.com/brylie/Kudelma/issues/1348)). Decision: [ADR-0103](../adr/0103-one-oscillator-with-a-shape-list.md).

Shape picks the wave: Sine, Triangle, Saw, or Pulse, in the LFO's order. It can change while a note plays, by hand, by MIDI, or by modulation.

42. **Every shape follows every rule on this page.** They differ only in the wave they read, and Pulse in its `width`.
43. **A change of shape fades, and never clicks.** For 5 ms the output is a weighted sum of the old wave and the new one, both read at the same phase. The phase goes on through the change. The two gains are linear and add up to 1, so the sum is never louder than the louder of the two waves. *Why linear:* the waves share a pitch and a phase, so gains of equal power could add up past 1. *What you may hear:* a Saw starts its cycle at its lowest point, so its first harmonic is upside down next to a Sine's, and the level dips for a moment in a fade between them.
44. **A change back turns the fade round where it is. A third shape waits for the fade to end.** So a fast change of Shape lags: at most 200 changes a second are heard. When modulation asks for more, the Oscillator ends the fade it is in, and then goes to the shape asked for at that moment. The shapes in between are skipped. The help says so. *Why:* a jump between shapes is a click, and clicks at an audio rate alias. To mix waves fast, use two Oscillators and a Crossfade.
45. **The new wave starts from the last phase that was read.** So its band limit is right from its first sample (rule 7), and after the fade the output is the same, bit for bit, as if the shape had always played.
46. **Hard sync works through the fade.** The synced wave is the same weighted sum, in one run of the sync filter. *Why:* two runs would cost twice, and could restart at different places.
47. **Width glides on every shape,** also while it is hidden. *Why:* it is then in its place when the shape becomes Pulse.
48. **Only one wave is worked out while no fade runs.** *Why:* a choice of four shapes must not cost four waves.
49. **A swap of the schedule in the middle of a fade carries the fade over** ([ADR-0022](../adr/0022-copies-take-state-from-the-running-instance.md)).

## Phase modulation

**Status:** Implemented, 2026-12-06 ([#711](https://github.com/brylie/LoomDSP/issues/711)). Decision: [ADR-0071](../adr/0071-phase-modulation-in-cycles-after-the-phase-is-chosen.md).

Phase modulation moves where the wave is read without changing how fast the phase runs. When the modulator is a sine, phase modulation and linear frequency modulation with a matching index sound alike. What differs is that phase modulation by a modulator with no net phase advance does not detune the oscillator as the depth grows; a wrapping phase ramp adds its own speed (rule 12, [phase modulation and FM](../learn/phase-modulation.md)).

10. **`phase_mod` moves the read position, in cycles.** The wave reads `wrap(wrap(phase) + wrap(phase_mod))`, where `phase` is the own phase or the cable's. 1 is one whole cycle, so a `phase_mod` of 0.25 reads a quarter of a cycle ahead. This is the same, bit for bit, as a Phase Shift with its knob at 0 in front of the wave and `phase_mod` patched into its `offset` input. Both use one function. *Why cycles:* phase is in cycles everywhere in Kudelma, so a Phase output, an LFO, or another oscillator can be patched in with a known meaning. *Why the same as Phase Shift:* adding to a phase then means one thing in every module.
11. **`phase_mod` adds to a phase cable too.** Rule 2 still holds: a cable replaces the own phase, and `phase_mod` is added after that choice. *Why:* two oscillators driven by one Phase, one of them through Phase Ratio, stay in an exact whole-number ratio, and an FM voice needs that. An input that stopped working while a cable is in could not serve such a voice. A shared or bent phase is still the one the player made, until they patch `phase_mod`.
12. **It is phase modulation, not frequency modulation.** `phase_mod` moves where the wave is read and leaves the selected phase as it is: the own phase at the pitch, or the phase cable (rule 2). A steady `phase_mod` turns the wave and keeps its pitch, and a DC offset on the modulator does not itself change the pitch. A `phase_mod` that wraps, such as a phase ramp, adds its own speed: a phase at twice the pitch, through Phase Ratio ×2, reads the wave at three times the pitch. For a sine modulated by a sine, the sidebands sit at the oscillator's frequency plus and minus whole multiples of the modulator's, with levels J_k(β), at any depth (J. M. Chowning, "The Synthesis of Complex Audio Spectra by Means of Frequency Modulation", *J. Audio Eng. Soc.* 21(7), 1973, pp. 526–534). Those are the levels before folding: a sideband below 0 Hz folds back with its sign turned, and at a whole-number ratio two sidebands can land on one frequency and add, so a line's level can differ from J_k(β) ([sidebands](../learn/phase-modulation.md#sidebands)). *Why:* the depth can then rise without the pitch moving. Exponential FM through `pitch` detunes as the depth grows ([feedback FM](../learn/feedback-fm.md)).
13. **The depth is the size of the signal.** There is no depth knob. A sine from -1 to 1 moves the read position up to one whole cycle each way. That is a modulation index of 2π (the index is the peak swing in radians). Scale it before the input with Depth and Offset, or with an Amplifier that an envelope drives. *Why:* `pitch` and `phase` have no attenuator either, and one module in front gives the scale and its modulation. A knob on the oscillator would grow its panel for that.

    | `phase_mod` peak | Index (radians) | What you hear, on a sine with a sine modulator at an audio rate |
    |---|---|---|
    | 0.01 | 0.06 | A faint edge: the first sidebands are 30 dB down |
    | 0.1 | 0.63 | Mellow, with a few partials: the first sidebands are about 10 dB down |
    | 0.3 | 1.9 | Bright and full: the first sidebands are louder than the carrier |
    | 1 | 6.3 | Bright and harsh, with energy spread over about 8 sidebands each side, aliasing from a modulator of about 2.5 kHz on a low carrier at 48 kHz, and sooner on a high one |

    A slow modulator moves the pitch only by ±2π·A·fm Hz, so 0.01 at 5 Hz is ±0.3 Hz. For vibrato, patch the LFO into `pitch`.

14. **The band limit follows the phase that is read.** Saw, Pulse, and Triangle work out their step from the phase after `phase_mod` (rule 7). So their band limit fits the speed the wave is really read at, including while `phase_mod` runs the phase backward.
    - **A step of half a cycle or more cannot be known**, and those samples alias, as a phase cable that jumps does ([#547](https://github.com/brylie/LoomDSP/issues/547)). A sine `phase_mod` of peak A at fm adds up to 2π·A·fm/fs cycles per sample. At A = 1 and 48 kHz, that reaches half a cycle at fm ≈ 3.8 kHz, less the oscillator's own step.
    - **Where the read phase turns back within one step of an edge,** the step for that sample is wrong, and the edge correction can give a one-sample error of up to 1. The output stays within -1 to 1. A phase cable that turns back does the same.
    - **Sine has no edges,** but sidebands above half the sample rate fold back on every shape, so deep or fast modulation aliases. On Saw, Pulse, and Triangle, harmonic k is modulated k times as deeply, so they alias at smaller depths than Sine. There is no oversampling.
    - *Why:* one rule for every phase. Oversampling would cost on every oscillator, modulated or not. A smaller depth or a lower modulator keeps the sidebands below Nyquist.
15. **A phase that is not finite (infinity or NaN) reads the wave at phase 0, as Phase Shift gives 0. A `phase_mod` that is not finite adds 0.** Each term is wrapped before they are added, so a huge value keeps only the fraction that an `f32` can hold. *Why:* the sound must come back as soon as the input is normal (rule 5).
16. **Unplugged, `phase_mod` reads 0, and for a finite phase the wave is the same, bit for bit, as without the input.** It is an ordinary modulation input with a default value (ADR-0043). So plugging or pulling a `phase_mod` cable ramps over 5 ms, and the read position does not jump ([live patching](live-patching.md), rule 9). A `phase_mod` cable that carries a wrapping phase can click once during that ramp, because a part of a wrap is not a whole cycle. When every `phase_mod` value of a block is 0, the oscillator skips the sum, which gives the same bits. The skip looks at the values only, never at whether a cable is in, so the ramp after a pull still plays. *Why:* existing patches sound the same, a replug does not jump, and an unplugged `phase_mod` costs almost nothing.
17. **The Sound source role has an optional `phase_mod` input.** *Why:* a slot that swaps an Oscillator for a Wavetable keeps the cable into `phase_mod`, as rule 9 keeps `pitch`. Noise fills the role with no `phase_mod`.

## Hard sync

**Status:** Agreed with the navigator on Brylie's answer of 2026-12-13 ("Continue with hard sync code, making it cross-purpose if possible so multiple modules can use it"), which settled the edge (rule 21) and the input's kind (rule 18). Implemented, 2026-12-13 ([#547](https://github.com/brylie/LoomDSP/issues/547)). The algorithm is in `kudelma-dsp` ([DSP algorithms, hard sync](dsp-algorithms.md#hard-sync)).

Hard sync restarts an oscillator's own phase each time another phase, the master, wraps. The oscillator keeps its own pitch, but its wave starts again at the master's rate, so the sound has the master's pitch and a bright, vocal edge that moves as the oscillator's own pitch moves ([hard sync](../learn/hard-sync.md)).

| | Name | Signal | With no cable | What it does |
|---|---|---|---|---|
| Input | `sync` | phase | 0, never syncs | Each wrap of this phase restarts the own phase at the moment the wrap fell. |

The Oscillator and Wavetable have it, as input 3, after `phase_mod`. The LFO, the Buffer Reader, and Phase Generator do not: the LFO and the Buffer Reader restart their own phase from a trigger, and [the Phase Generator](#the-phase-module) restarts a copy of any phase.

18. **`sync` takes a phase, not a trigger.** Patch a Phase Generator's output, the master, into it. A wrap is a jump of more than half a cycle from one frame to the next, in either direction, as `WrapDetector` finds every wrap in Kudelma. *Why a phase:* a phase tells where inside the sample the master wrapped (`edge_fraction`), and the band limit needs that share. A trigger tells only the sample, and an edge rounded to a whole sample makes the period wobble by up to a sample, which is heard as roughness on a high note. A gate patched here syncs only where it falls by more than half, so it does not do what it seems to: the help says so.
19. **A `sync` that never wraps changes nothing, bit for bit.** Unpatched, `sync` reads 0, and a cable at 0, or at any phase that holds still, plays the same as no cable (ADR-0043). The oscillator runs its usual code until the master first wraps. *Why:* existing patches sound the same, an unpatched `sync` costs almost nothing, and an input's normal must sound like a cable carrying it.
20. **`sync` restarts the own phase only.** While a `phase` cable is in, `sync` does nothing, and the help says so. *Why:* a phase from a cable belongs to its source, as the LFO restarts only its own phase ([phase and cycles](../learn/phase-and-cycles.md)). To sync a shared phase, put a Phase Generator in its path; that restart is not band-limited.
21. **A synced wave is made many times per sample and filtered down, and it plays two samples late.** The plain wave runs with its restart at its own place between the samples, and one low-pass filter takes the whole of it down to the sample rate ([DSP algorithms, hard sync](dsp-algorithms.md#hard-sync)). The filter needs two samples on each side. From the master's first wrap the synced wave fades in over the usual one in 32 samples (0.67 ms at 48 kHz), and fades out the same way when the cable is pulled. The fade moves once per frame, so it is the same at every block size. Until the fade in ends, the usual wave plays on with no restart, so only the filtered wave ever jumps. *Why a fade:* the two waves are two samples apart, so a hard switch would step. *Why so short:* while both play they cancel near 12 kHz. *Why this late:* two samples is Brylie's choice of 2026-12-16 ([ADR-0090](../adr/0090-a-synced-wave-plays-two-samples-late.md)). Two samples are 42 µs at 48 kHz. A synced oscillator mixed with an unsynced copy has a dip near 12 kHz.
22. **The jump is whatever the wave was doing.** At the restart, the wave jumps from its value at the edge to its value at phase 0, and a Sine or Triangle also changes slope there. The filter treats both alike, so nothing needs to know their size. *Why:* a sync jump is not a fixed size, unlike a wrap.
23. **An own phase running backward restarts towards the end of its cycle.** A negative pitch runs the phase backward; after a restart it leaves 0 downward, so it reads the wave just below 1. *Why:* the same restart, read in the direction the phase moves.
24. **A master that falls syncs as one that rises.** A falling master wraps when it passes 0, and the share since is `(1 - now) / step`. *Why:* Phase Mirror at a Turn of 0% makes a falling phase, and the sync must still land on the wrap.
25. **The restart lands on the master's wrap whatever the block size.** The edge, the phase, and the switch to sync are worked out per frame. *Why:* hard rule 2.
26. **Wavetable takes the same input once it is built,** reading its table in place of a shape. *Why:* one rule for every oscillator. The algorithm takes any wave read from a phase (`Wave`), so this is one line in the module.
27. **Under sync, `phase_mod` still moves the read.** The own phase restarts at 0, and the wave is read at that phase plus `phase_mod`, as without sync (rule 10). So the restart lands where `phase_mod` puts the read, and the wave's own edges fall where the read phase meets them, moving at the own step plus the change in `phase_mod`, as without sync (rule 7). Agreed with the navigator, 2026-12-13. *Why:* FM under sync stays band-limited, and patching `sync` does not change what `phase_mod` means.

## The sub octave

**Status:** Agreed with the navigator on Brylie's handover of 2026-12-13 ("I'm relying on you. I trust your judgment here"), which settled [#547](https://github.com/brylie/LoomDSP/issues/547)'s sub output question.

28. **The oscillators have no sub output. A sub octave is a patch.** Patch one Phase into the oscillator's `phase` input and into Phase Ratio (`core.phase.ratio`) with Divide at 2 or 4. Then patch Phase Ratio's output into the `phase` input of a second Oscillator, on Pulse (width 0.5 for a square) or any other shape, and mix the two. The sub sounds one or two octaves down and stays locked to the main wave, because both read the same phase. The Phase Ratio help page has this patch as its example. *Why:* a module does one job ([ADR-0081](../adr/0081-a-module-does-its-job-once.md)). A sub is a slower copy of the same phase, which Phase Ratio already makes, so a port would give every oscillator a second job and a fixed choice of shape and octave. The patch lets a player pick the shape, the octave, and the level.

## The Phase Generator

**Status:** Implemented ([#712](https://github.com/brylie/LoomDSP/issues/712)). `core.phase.generator` (MT-PHASE-01) makes a phase at a pitch. It is for a phase that is **shared** between shapes, or **bent** before one reads it. A single oscillator does not need one (rule 1).

| | |
|---|---|
| Inputs | `pitch` (pitch, default 0, middle C), `phase` (phase, default **own phase**), `reset` (trigger, default 0) |
| Outputs | `phase`, `trigger` ([the trigger of a phase module](clock.md#the-trigger-of-a-phase-module)) |
| Parameters | `tune` and `octave`, as on an oscillator |

1. **It keeps its pitch input, with `tune` and `octave`.** *Why:* what it shares it shares between oscillators, and they are tuned by pitch. One cable from a note then tunes every shape that reads it. Nothing needs to be patched: it runs at middle C with no cable, so it is a phase source as [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md) describes one, which needs no input.
2. **It has no rate in Hz.** *Why:* a mode would give one module two sets of controls, and the LFO already has one in Hz.
3. **The LFO's free phase stays the LFO's**, while its `phase` input is unplugged; a cable drives it in either mode ([ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)). *Why:* the LFO is set in Hz because a slow rate is heard as a speed, not as a pitch, and its wave and phase belong together. Its `phase` output gives that phase to anything.

### A cable in its phase input

With a cable in `phase`, the module follows that phase, and `reset` restarts only this copy. So one phase can start again for one sound while the others that read it go on.

- **Its speed next to the source is the pitch it would play, over middle C's:** `2^octave × 2^(tune / 12 + pitch / 0.1)`. With all three at 0 the speeds are the same. One octave up is twice the source's speed.
- **Reset puts the output at 0 on that frame,** and it goes on from there. The source, and everything else that reads it, does not move. A reset that is high on the first frame counts. *Why:* the module changes where a cycle starts, for its own readers only.
- **It listens to its pitch under a cable, and an oscillator does not.** *Why:* an oscillator with a cable reads its wave at the place the cable gives, and a second speed would pull it off that place. This module's whole job is where a cycle starts and how fast it runs.
- **At the same speed** the output is `fract(input − offset)`, worked out from the input on each frame, never added up. The offset is 0 when the cable goes in, so the phase passes through bit for bit until the first reset, and never drifts.
- **Turned up by Octave alone,** with Tune and the pitch at exactly 0, the speed `s` is 2, 4, 8, and so on, and the output is `fract(s × input − offset)`. So it meets the source on each of its cycles for as long as it plays. *Why only Octave:* a pitch cable of 0.1 is not exactly one octave in `f32`, so it gives a speed a hair off 2, and drifts slowly.
- **At any other speed** it adds `s` times the input's movement on each frame, the shorter way round, in `f64`, and at most 0.49 of a cycle, the limit an own phase has. It then meets the source again only by chance, or on a reset. For a locked ratio such as 3 to 2, or a cycle over several bars, use Phase Ratio.
- **A turned knob makes no jump.** When the speed changes, the output goes on from where it is. *The cost:* an octave turned up in the middle of a bar stays off the bar line until the next reset. *Why:* a jump clicks in every sound that reads the phase. A patch that opens with the octave set starts in line.
- **Plugging and pulling.** A cable that goes in takes over at its own place, and that fires no trigger unless the source is at exactly 0. When it is pulled, the phase runs on from where it is, at its own pitch. A voice past a narrower cable counts as unplugged.
- **A phase that is not finite** gives 0. A reset on that frame does nothing, since there is no place to restart from.
- **To restart a phase of the bar,** patch Transport's bar phase into `phase` and a trigger into `reset`. *Why the extra cable:* with no cable the module runs by itself.

| To get a phase at | Use |
|---|---|
| a pitch | Phase |
| a slow rate in Hz | the LFO's `phase` output |
| a note length | Clock |
| the bar or the beat | Transport, or no cable at all on an input that follows the bar |
| the speed of triggers from elsewhere | Clock to Phase |
| the speed of another phase, with a start of its own | Phase, with that phase in its `phase` input |

## Chaotic source

**Status:** Implemented, 2026-12-14 (MT-SRC-04, part of [#1005](https://github.com/brylie/LoomDSP/issues/1005)). The navigator approved the plan and its measurements on 2026-12-14.

`core.osc.chaotic` plays a tone from a chaotic system at the pitch. One pitch cable plays a note, as on any oscillator. Chaos takes the tone from steady, through octaves below, into noise around the note. The systems and their rules for determinism are shared with [Attractor and Iterated map](living-systems.md); this section says what changes when one plays at audio rate.

| | Name | Signal | With no cable | What it does |
|---|---|---|---|---|
| Input | `pitch` | pitch | 0, middle C | As on every oscillator. |
| Input | `phase` | phase | own phase | As on every oscillator. |
| Input | `phase_mod` | modulation | 0 | As on every oscillator: it moves where the system is read. |
| Input | `sync` | phase | 0, never syncs | Each wrap restarts the phase and the system (rule 33). |
| Output | `out` | audio | | The system's first coordinate, about -1 to 1, with its mean taken off. |
| Output | `y` | audio | | The second coordinate: the map's last value, Hénon's or Lorenz's y, or the stochastic wave a quarter of a cycle back. |

| Control | Range | Default | What it does |
|---|---|---|---|
| `tune`, `octave` | as on every oscillator | 0 | |
| `system` | Logistic, Hénon, Lorenz, Stochastic | Logistic | Which system plays. |
| `chaos` | 0 to 100% | 20% | From steady into chaos (rule 30). For Stochastic, how far the corners walk. |
| `seed` | 1 to 65,535, in the inspector | 1 | Picks Stochastic's wave and walk, as Noise's seed does. |

29. **One cycle of the phase is a fixed amount of the system.** The Logistic and Hénon maps take 2 steps per cycle, at phase 0 and 1/2. Lorenz runs 96 steps of 1/128, the mean time between maxima of z at ρ = 28, measured over 20,806 orbits. Stochastic makes one pass over its 12 corners. *Why:* a phase drives everything (rule 1), so the pitch cable, a phase cable, and sync all work as on any oscillator. With 2 steps, a map in its cycle of 2 plays the pitch, and each doubling adds the octave below. With 4 steps, the cycle of 4 near r = 3.5 has its fundamental 14 to 23 dB under the octave above, measured from r = 3.46 to 3.54, so the note would sound an octave high.
30. **Chaos starts where the motion lasts.** Logistic's r runs from 3.1 to 4, Hénon's a from 0.45 to 1.4, and Lorenz's ρ from 25 to 28. So Logistic is in its cycle of 4 past about 39% (r = 3.45), in its cycle of 8 past about 49%, and in chaos from about 52%, with a cycle of 3 near 81% (r = 3.83). Hénon doubles near 49% and is chaotic from about 64%. These start past the still points that Attractor's and Iterated map's ranges begin with. *Why:* a still point is a constant, and the DC blocker (rule 35) makes it silent. With the modulators' ranges, Lorenz is silent for 70 of 101 Chaos settings, Logistic for 17, and Hénon for 14. On a modulator a still point is an honest output. On a sound source it is a dead knob.
31. **Lorenz's pitch is near the phase's, not on it.** Its orbits vary with a standard deviation of 13%, from 79 to 200 steps. The mean drifts by about 7%, a little over a semitone, from ρ = 28 down to 25. *Why:* that wobble is the sound of the system. A pitch tracker that measured each orbit would remove it.
32. **Lorenz takes at most 16 steps a frame.** Past that, the flow runs slower than the phase, so the pitch falls behind it, and the system reads less accurately the faster it runs. The cap is reached at a pitch of about 8 kHz. *Why:* the cost. At the Stepper's own cap of 64 steps, one voice costs 2.4 µs a frame, about 12% of a core. At 16 it costs about 0.6 µs. Above 2 kHz the orbit's own harmonics already fold back at the top of the band: measured energy above 16 kHz is -96 dB at 440 Hz, -84 dB at 2 kHz, and -43 dB at 4 kHz.
33. **Sync restarts the phase and the system,** back to the seeded start, so the wave repeats at the master's period, even in chaos. It is hard sync: a repeating cycle, so Chaos plays as timbre. A cable that never wraps changes nothing (rule 19), a falling master syncs as a rising one (rule 24), and a phase cable turns sync off (rule 20). *A known limit:* the restart falls on a whole sample, not at the master's wrap between two samples as on the other oscillators (rule 21). So the length of a synced cycle wobbles by up to a sample, which roughens high notes. *Why:* the sync rules for the shapes compare against a naive synced wave, which a chaotic system does not have, so `tests/sync.rs` leaves this module out and its own tests check these rules.
34. **Each map step is made many times per sample and filtered down,** by the filter hard sync uses (rule 21), so Logistic and Hénon play two samples late. Lorenz and Stochastic have no jump and no delay. Measured over whole cycles of the maps, from 220 to 3,520 Hz, the power off the harmonics under 20 kHz is 48 to 59 dB below the wave. In chaos the spectrum is broadband, so the filter neither helps nor harms. *Why:* a held step at audio rate is a staircase, and its aliases are audible under a periodic tone.
35. **The outputs are in fixed spans, with the mean taken off.** Logistic gives `2x − 1`. Hénon gives `x / 1.5` and `y / 0.5`, from measured peaks of 1.43 and 0.43 over every Chaos from the start. Lorenz gives `x / 20` and `y / 30`, from measured peaks of 19.6 and 27.1. These are Attractor's spans. Both outputs then pass a DC blocker at 5 Hz, whose pole is `1 − 2π fc / fs` so that every machine gives the same bits. Swept over every system and Chaos, with a sync every tenth of a second, the peak is 1.20, and a test holds it to 1.25. *Why:* a lopsided cycle and chaos both sit off zero, and a source must not send a constant into effects.
36. **Stochastic is dynamic stochastic synthesis** (I. Xenakis, *Formalized Music*, revised edition, Pendragon, 1992; M.-H. Serra, "Stochastic Composition and Stochastic Timbre: GENDY3 by Iannis Xenakis", *Perspectives of New Music* 31(1), 1993; P. Hoffmann, "The New GENDYN Program", *Computer Music Journal* 24(2), 2000). The wave is a closed polygon of 12 corners joined by lines. At each wrap each corner's amplitude and duration take one step of two random walks: a Cauchy step moves the speed, and the speed moves the corner, each held by mirror barriers. Amplitudes stay in -1 to 1, and durations in 0.25 to 4 times the mean. Chaos scales the steps and the speed limits. At 0 nothing walks, and the wave is a fixed seeded shape. Each corner is rounded by polyBLAMP; measured on a still wave at 3,520 Hz, the share of power off the harmonics falls from -16.9 to -26.5 dB.
37. **Stochastic departs from the method in one way: its pitch is exact.** The durations are scaled to sum to one cycle of the phase. In the method the summed durations make the pitch, and it wanders. *Why:* the module fills the Sound source role, so one pitch cable must play its note. The walk changes the wave inside each cycle, not its length. The Cauchy step is the method's own, `tan(π(u − ½))`, with tan as the ratio of exact sine and cosine, so every machine gives the same bits. A cycle's 24 draws and walks cost about 0.85 µs, measured: 0.34% of a core at a 4 kHz note. *Why Cauchy:* it is the method's own choice, its long tail gives the walk its sudden jumps, and with exact sine and cosine it costs little.
38. **The stochastic wave never jumps.** Four cycles are kept: two before this one, this one, and the next. The last line of a cycle ends on the next cycle's first corner, and new values take effect only at the wrap, where the read is always at the first corner. Knowing the next cycle gives the change of slope at each corner before the read reaches it, so the rounding is causal.
39. **Each voice and side has its own stochastic wave,** from the seed and its stream channel, as Noise does. A reset or sync brings back the start. *Why:* voices that differ but repeat (hard rule 3).
40. **The scope draws the system's state, not the outputs.** It is an XY scope bound to the module's state ([state probes](telemetry.md#state-probes)): a map's value at each step, `[x_n, x_{n-1}]` for Logistic and `[x, y]` for Hénon, drawn as dots; Lorenz's `[x, y]` every frame, and the stochastic polygon against itself a quarter cycle back, without its rounding, drawn as lines. Each is in the outputs' spans, before the filter (rule 34) and the DC blocker (rule 35). It shows the last 2048 points. *Why:* the outputs are shaped for the ear. A scope of them draws the filter's in-between samples as a line between a map's points, and a held value sliding toward 0, which are not in the system. In its cycle of 2 the default draws two dots.
42. **Beside a map's scope stands a [split picture](module-faces.md#the-split-picture):** the values the map settles on at every Chaos, with Chaos across. Logistic and Hénon start at two lines, for the pitch, and split into four, then more, and then spread into noise. An upright line stands at Chaos, with a handle at its foot. The dots are the map's own steps, by the function that plays them (`chaotic_source::settled`): 120 settings of Chaos from 0 to 100%, 200 steps left out at each, and the 24 after them shown. Each map's picture is worked out once, when a tile first shows it, and kept. Lorenz and Stochastic split nowhere, so their scope stands alone, and the tile keeps its size, so no control moves. *Why beside the scope:* the scope says what the system does now, and the split picture says where it goes when Chaos turns. *Why two lines at the left and not one:* the range starts past the still point (rule 30). A resized tile makes the scope larger, and the split picture keeps its size beside it.
41. **A slow phase cable is nearly silent.** The DC blocker (rule 35) takes away what moves slower than about 5 Hz. A phase cable from an LFO at a few hertz steps the system at that rate, so the outputs hold still and fall to 0 between steps. *Why it stays:* this is a sound source, and a few hertz is below hearing. For a slow chaotic modulator, use Attractor or Iterated map, which keep their values ([living systems](living-systems.md)).


## Acceptance criteria

- [x] Each shape plays the reference renders of the module it replaced, bit for bit: with a pitch, with a phase cable, with `phase_mod`, and with `sync` (`tests/reference/`).
- [x] A change between each of the 12 pairs of shapes, at 55, 440, and 3,520 Hz and at 16 places in the cycle, makes no step larger than the two waves' own steps and the fade's slope allow (`a_change_of_shape_never_clicks`), and a cut between them does (`the_click_check_catches_a_cut`).
- [x] The same holds under `sync`, with the master wrapping inside the fade (`a_change_under_sync_never_clicks`).
- [x] After the fade, the output is that of an Oscillator that always had the new shape, bit for bit, with and without `sync` (`after_the_fade_it_is_as_if_the_shape_had_always_played`).
- [x] A change back turns round, and a third shape waits (`a_change_back_turns_the_fade_round`, `a_third_shape_waits_and_the_ones_between_are_skipped`).
- [x] With Shape modulated over all four shapes at 0.5, 50, and 1,000 Hz there is no click, and blocks of 1, 77, and 512 frames give the same output (`tests/modulated_choices.rs`).
- [x] A change of shape allocates nothing (`tests/no_alloc/modules.rs`), and a new instance carries a fade on (`a_swap_carries_the_fade_over`).
- [x] Width shows only on Pulse, in the tile, the inspector, and the accessibility tree. The other controls keep their places on every shape (`the_oscillators_shape_list_stays_where_it_is`).
- [x] Given no phase cable, when an oscillator plays a gliding pitch with tune 7 and octave -1, then its output is the same, bit for bit, as a Phase Generator with those knobs in front of it. Checked for all four shapes (`osc/own_phase_tests.rs`).
- [x] Given nothing connected, a Saw plays middle C, 261.63 Hz.
- [x] Given a phase cable, changing `pitch`, `tune`, and `octave` does not change the output.
- [x] Given a cable connected and then removed, the own phase continues from where it stopped.
- [x] `octave` 1.4 plays the same as `octave` 1.
- [x] `octave` is declared a whole number on every module that has it, so its knob shows and saves only whole octaves (`octaves_are_whole_numbers`).
- [x] A pitch of 50, then NaN, gives finite output, and the wave plays again afterwards. The extreme-input test checks every oscillator's `pitch` stays bounded, and has a stated reason why it cannot match a clean render: the wave comes back at another point in its cycle.
- [x] A reset gives the same render again.
- [x] Reference renders of all four shapes with only `pitch` connected match at block sizes 1, 77, and 512 (`tests/reference/*_at_pitch.wav`).
- [x] The registry refuses `PortDefault::OwnPhase` on an input that is not a phase.
- [x] The help pages show `own phase` as the phase input's default, and Tune and Octave on each oscillator.
- [x] Every example patch where a Phase Generator fed only one oscillator now patches the pitch into the oscillator, and its reference render does not change.
- [x] The Phase Generator's description and help page say when to use it, and which module to use instead for each other kind of phase ([The Phase Generator](#the-phase-generator)).
- [x] With a cable in its `phase` and pitch, Tune, and Octave at 0, the Phase Generator's output is the source less its place at the last reset, bit for bit, with resets on many frames and on the first, and a source that rises, falls, jumps, is outside 0 to 1, or is not finite (`a_followed_phase_restarts_bit_for_bit`).
- [x] At Octave 1 and 2, its output is 0 on each frame where the source is, after 10,000 cycles (`octaves_stay_locked`).
- [x] A change of its speed moves the output by no more than one frame's step, and fires nothing (`a_change_of_speed_makes_no_jump`).
- [x] Every registered module that declares an own phase moves with no cable and plays differently with a cable of zeros (`tests/own_phase.rs`), so a module that forgets its own phase fails. A voice past a narrower phase bundle runs its own phase too (`narrower_phase_bundles_pad_with_own_phase` in `tests/polyphony.rs`, on the sine), which a module that asks `!io.is_connected` instead of `io.uses_default` gets wrong.
- [x] With `phase_mod` unplugged, each oscillator's output equals the raw `kudelma_dsp::oscillator` shape fed the same phases, bit for bit, with the own phase and with a phase cable.
- [x] `mise run reference-report` on main and on the branch match line for line, sample counts and largest differences included.
- [x] `shift` equals Phase Shift's old expression bit for bit over the wrap edges, negatives, NaN, infinity, and 1e30. Phase Shift's references do not move.
- [x] A Sine at frame 0 on its own phase reads above 0.9999 with `phase_mod` 0.25, and below -0.9999 with `phase_mod` -0.25.
- [x] Each oscillator on its own phase with a moving `phase_mod` equals Phase, then Phase Shift with `phase_mod` at its `offset` input, then the same shape on a cable, bit for bit.
- [x] At f = 220 Hz, Saw, Pulse, and Triangle on their own phase with `phase_mod` from Phase(f) through Phase Ratio ×2 (read speed 3f) match the same shape on Phase(f) through Phase Ratio ×3, within 1e-4. With `phase_mod` from Phase(f) through Phase Ratio ×4 and Phase Mirror at a Turn of 0% (read speed -3f), they match the shape on Phase(f) through Phase Ratio ×3 and the same Mirror.
- [x] A Sine keeps its pitch under phase modulation. Fed exact phase cables at 1,200 Hz (carrier) and 300 Hz (modulator), with a `phase_mod` peak of 0.1 (β ≈ 0.628), over a whole number of 160-sample periods, the lines at fc, fc ± fm, and fc ± 2fm match J0, J1, and J2 within 1 % of each (J0 ≈ 0.904, J1 ≈ 0.299, J2 ≈ 0.048).
- [x] At 48 kHz, with fc 300 Hz and a `phase_mod` peak of 0.3 at fm 1,200 Hz, each sample from the second period on is within 1e-4 of the one 160 before it. The same modulator into `pitch` gives some sample more than 0.1 from the one 160 before it.
- [x] A DC `phase_mod` of 0.3 on a Sine at 300 Hz gives the same number of upward zero crossings over whole cycles, counted from off frame 0, as no `phase_mod`.
- [x] A Sine on a phase cable that is not finite, with `phase_mod` 0.25, reads 0. A `phase_mod` of NaN, then infinity, then 1e30 gives finite output, and the wave plays again afterwards.
- [x] Pulling a `phase_mod` cable that carries 0.25 from a Sine at middle C, at frame 39,424: from the step across the pull and for at least 5 ms, the largest step between output samples stays below twice the largest step of a plain Sine at that pitch. The ramp moves the read about 0.001 cycle per sample; a skipped ramp would jump by up to 1.4, depending on the phase at the pull, and the test checks that its own would-be jump is above 0.5.
- [x] Reference renders of all four shapes with `pitch` and an audio-rate `phase_mod` match at block sizes 1, 77, and 512 (`tests/reference/*_with_pm.wav`).
- [x] Every module that declares a `phase_mod` input has it at input 2, and a constant `phase_mod` of 0.25 changes its output (`tests/own_phase.rs`).
- [x] A slot swap from the Oscillator to Wavetable keeps the `phase_mod` cable.
- [x] `patch-library/patches/phase-mod.ron` renders to its reference.
- [x] The help pages show `phase_mod` on each oscillator. The Sound source role lists `phase_mod`.
- [x] Every module with `sync` plays the same, bit for bit, with no cable as with a cable at 0, 0.3, or 0.999 (`tests/sync.rs`; the shared normals test checks it too).
- [x] Synced to a 200 Hz master, each module's wave repeats every 240 samples within 1e-3, whatever its own pitch.
- [x] Synced, with a moving `phase_mod`, each module gives the same output at block sizes 1, 77, and 512.
- [x] With a phase cable in, a `sync` cable changes no bit.
- [x] A falling master gives the same wave as a rising one wrapping at the same moments, within 1e-3.
- [x] Each module synced to 1,100 Hz at 2.7 times that keeps under 1.5 % of a naive synced wave's alias power, and the Additive ([sound sources](sound-sources.md#additive-oscillator-mt-src-03)) under 3 % with its 64 default partials, at a 221 Hz master too, where 36 of them play, and 1.5 % with one, as Sine (`tests/sync.rs`).
- [x] From 55 Hz to 7 kHz, aliasing is at least 80 dB below a Saw and 60 dB below a Pulse at width 0.01 (`aliasing_is_below_its_limits`), and their harmonics and the Pulse's mean are those of the plain waves (`the_saw_has_its_fourier_series`, `the_pulse_has_its_fourier_series_and_mean`).
- [x] A still phase reads the plain Saw and Pulse exactly, and the wave changes smoothly as a phase slows to a stop (`a_still_phase_reads_the_plain_waves`, `the_wave_moves_smoothly_with_the_speed`).
- [x] A Pulse gives one gate edge per cycle from 0.5 to 3,520 Hz at widths from 0.01 to 0.99, wherever both parts last two samples or more (`a_pulse_is_one_gate_edge_per_cycle`).
- [x] The fades in and out of sync are the same at block sizes 1, 77, and 512, and a Saw's level never falls by 10 % as they run (`the_fade_in_and_out_of_sync_holds_the_level`).
- [x] Patching `sync` mid-note makes no step larger than the synced wave's own restarts, at block sizes 1, 77, and 512, and pulling it makes no step larger than twice the free wave's.
- [x] The first wrap after a cable comes in puts no unfiltered jump in the output, and a cable that comes back within the fade makes no step larger than the synced wave's own restarts (`the_first_wrap_puts_no_unfiltered_jump_in_the_output`, `a_cable_back_within_the_fade_does_not_click`).
- [x] With the pitch moving one octave each way at 2,970 and 6,050 Hz, Sine, Saw, Triangle, and Pulse synced stay within 5 dB of the false tones of the same wave made at 32 times the rate (`a_moving_pitch_adds_no_false_tones_under_sync`).
- [x] A huge value on `sync` is a real wrap: the extreme-input test checks `sync` stays bounded, with that reason.
- [x] Reference renders of all four shapes synced to 220 Hz while their own pitch glides match at block sizes 1, 77, and 512 (`tests/reference/*_synced.wav`).
- [x] The help pages show `sync` on each oscillator, say it plays two samples late, and send a player with a phase cable to the Phase Generator. The Sound source role lists `sync`, so a slot swap from the Oscillator to Wavetable keeps the cable.
- [x] The Oscillator's help page shows how to patch a sub octave and links to Phase Ratio, whose example patch is the sub (rule 28).
- [x] Chaotic source: no Chaos setting of any system is silent at 220 Hz (`no_setting_is_silent`).
- [x] Chaotic source: with no cable it plays middle C, about 262 upward zero crossings a second, and the default's first harmonic is its loudest.
- [x] Chaotic source: filtering the map steps lowers the off-harmonic power by at least 15 dB at 440, 1,760, and 3,520 Hz; rounding the stochastic corners lowers it by at least 6 dB at 3,520 Hz.
- [x] Chaotic source: the Lorenz orbit constant matches a fresh measurement within one step, the fixed spans hold over every Chaos, and the peak with syncs stays within 1.25.
- [x] Chaotic source: sync repeats the wave in every system, from a rising or a falling master; a cable that never wraps changes no bit; a phase cable turns sync off.
- [x] Chaotic source: the stochastic wave never jumps at a wrap or at its quarter, stays in its span, keeps its shape at Chaos 0, and follows its seed.
- [x] Chaotic source: its scope reads the system's state: in the default cycle of 2 the points fall in two clusters on the map, and a state probe changes no bit of the sound (`the_chaotic_source_scope_reads_its_state`). A map makes one point per step before the filter, and a flow or the wave one per frame (`a_map_point_is_its_value_before_the_filters`, `a_flow_and_the_wave_make_a_point_every_frame`).
- [x] Chaotic source: block-size invariant in every system, with reference renders of each system at tolerance 0 (`tests/reference/chaotic_source_*.wav`).
- [x] Chaotic source: the split picture's values are the steps the sound plays, bit for bit (`the_settled_values_are_the_steps_the_sound_plays`), and a flow or the wave has none (`only_a_map_settles`).
- [x] Chaotic source: Logistic's picture has 2 values at Chaos 20%, 4 at 45%, 3 near 81%, and many at 95%, and Hénon's splits later (`logistic_splits_from_two_to_four_to_many`, `henon_splits_later`). Each picture is worked out once (`a_picture_is_kept`).
- [x] Chaotic source: the split picture shows for the maps alone, and the tile keeps its width (`the_split_picture_shows_for_the_maps_alone`).

## Out of scope

- **A sub output port.** [The sub octave](#the-sub-octave) is a patch of Phase Generator, Phase Ratio, and a second Oscillator.
- **A linear FM input with a depth in Hz.** Phase modulation gives the same sounds (rule 12), and it already runs through zero.
- **A depth knob on `phase_mod`.** Rule 13 says why. A knob can be added later, with a default of 1, without changing any render.
- **Oversampling under phase modulation.** The table and Triangle's corners follow the read speed (rule 14), and sidebands past half the sample rate still fold back. Only sync and the maps of the Chaotic source are made faster than the sample rate.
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
