# Modulated delay Specification

How the Modulated delay sweeps a short delay and mixes its copies with the dry sound, for chorus, ensemble, flanging, through-zero flanging, vibrato, and doubling.

- **Kind:** living specification.
- **Status:** Implemented, M3. Agreed with the navigator on Brylie's handover of 2026-12-13, from the designs of plan round 1 for [#999](https://github.com/brylie/LoomDSP/issues/999) (2026-12-08).
- **Decision behind it:** none of its own. It builds on [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md) and [ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md) (an own phase that a cable replaces), [ADR-0022](../adr/0022-copies-take-state-from-the-running-instance.md) (state on a swap), and [ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md) (names and saved values).
- **Use case and requirements:** FR-LIB-09. Catalogue entry [MT-DELAY-05](../product/module-catalogue/time-effects.md).
- **Background:** [Chorus and flanging](../learn/chorus-and-flanging.md). [Phase and cycles](../learn/phase-and-cycles.md). [The Delay](delay-effect.md), whose line and soft limit it shares.
- **Prior art:** chorus, flanger, and vibrato units are common as pedals and in studio effects. We use the ideas, from their theory, and our own names.
- **Issues:** [#999](https://github.com/brylie/LoomDSP/issues/999).
- **Code:** `crates/kudelma-modules/src/fx/modulated_delay.rs`. It uses `kudelma_dsp::delay::DelayLine`, `kudelma_dsp::echo::soft_limit`, and `kudelma_dsp::gradient_noise`.

## Goal

> I put a Modulated delay on a thin synth line and it widens into a chorus. I switch to Ensemble and it turns into a string section. I pick Flanger, turn Delay down to 2 ms and Feedback up, and a jet sweeps through the drums. I pick Doubler on a vocal and it sounds like two takes.

## Modulated delay (MT-DELAY-05)

`core.fx.modulated-delay` (Modulated Delay), category Effect, family Filters and effects. Traits: Spread, Mix and output. It fills the Effect role.

| | |
|---|---|
| Inputs | `in` (audio, `Channels::Stereo`, default 0). `phase` (phase, `PortDefault::OwnPhase`, `Channels::Downmix`): the sweep's phase. |
| Output | `out` (audio, `Channels::Stereo`) |

| Parameter | Label | Range | Default | Shown |
|---|---|---|---|---|
| `mode` | Mode | Chorus, Ensemble, Flanger, Through-zero, Vibrato, Doubler | Chorus | always |
| `rate_mode` | Rate mode | Hertz, Notes | Hertz | always |
| `rate` | Rate | 0.01 to 10 Hz, logarithmic | 0.8 Hz | in Hertz |
| `note` | Note length | the shared note lengths, 4 bars to 1/32 | 1 bar | in Notes |
| `delay` | Delay | 0.5 to 40 ms, logarithmic | 12 ms | always |
| `depth` | Depth | 0 to 1 (shown as a percent) | 0.3 | always |
| `feedback` | Feedback | −0.95 to 0.95 (shown as −95% to 95%) | 0 | in Flanger and Through-zero |
| `spread` | Spread | 0 to 1 (shown as a percent) | 0.5 | always |
| `mix` | Mix | 0 to 1 (shown as a percent) | 0.5 | in every mode but Vibrato |
| `output` | Output | 0 to 3.98 (shown as −∞ to +12.0 dB) | 1 (0 dB) | always |
| `copies` | Copies | 2 to 6 | 3 | in Ensemble |
| `seed` | Seed | 1 to 65535 | 1 | in Doubler, in the inspector |

### Rules

1. **The copy's delay.** A copy reads the line `delay × (1 + depth × w)` behind the write, where `w`, from −1 to 1, is the mode's wave at the sweep's phase. So at depth 1 the delay sweeps from none to twice Delay. The line never reads nearer than its floor of 2 samples. *Why depth is a share of Delay:* the read can never pass the write, at any setting, and a deeper sweep at a longer delay moves the pitch the same amount at the same rate.
2. **The modes.** One table drives them: the wave, how many copies, whether the copy comes back, and whether the dry sound is read from the line.

   | Mode | Wave | Copies a side | Feedback | Dry sound |
   |---|---|---|---|---|
   | Chorus | sine | 1 | no | the input |
   | Ensemble | sine | Copies | no | the input |
   | Flanger | triangle | 1 | yes | the input |
   | Through-zero | triangle | 1 | yes | the line at Delay |
   | Vibrato | sine | 1 | no | none: the copy alone |
   | Doubler | seeded drift | 1 | no | the input |

   *Why a triangle for the flangers:* its sweep moves the notches at an even speed, where a sine lingers at the ends. *Why Through-zero reads the dry sound late:* the copy then passes the dry sound on each sweep, so the notches sweep up out of hearing and come back down. Where the two meet they are the same sound and add, so at Mix 50% the full sound is there for a moment (`through_zero_is_loud_where_the_copy_meets_the_dry_sound`). The whole output is Delay late, and the help page says so.
3. **Ensemble.** A side's copies sweep on phases spaced `1 / copies` of a cycle apart and are summed times `1 / √copies`. *Why:* the copies are nearly uncorrelated, so their power adds, and the sum keeps about the level of one copy. A steady input, where every copy reads the same value, is `√copies` louder.
4. **Doubler.** The wave is a smooth seeded drift: gradient noise, its lattice moving at 0.7 points a second, so the copy's delay wanders about once a second, as a second take drifts against the first. The same `seed` gives the same drift: each side's noise takes a word of the module's declared streams, so another module's seed never gives the same drift. The seed is set in the inspector, as on Noise. The left side drifts on one layer of the noise and the right on another, mixed with the left's by Spread.
5. **Feedback.** In Flanger and Through-zero the copy comes back into the line one sample later, times Feedback. What the line is written passes through the Delay's soft limit (`echo::soft_limit`, [Delay](delay-effect.md) rule 15), so a loop at ±95% cannot run away. As in the [Phaser](phaser.md) (rule 6), feedback adds peaks between the notches and makes the notches shallower. During a change of mode, each reading feeds back its own copy times its fade gain.
6. **The sweep's phase.** As the Phaser's: a cable in `phase` sets it; with none, Rate mode Hertz runs the own phase at Rate, and Notes reads the transport at the note length, so a sweep lasts that note. Spread puts the right side's phase ahead by `spread × 0.25` of a cycle, up to a quarter.
7. **A change of mode** fades over 30 ms from the old mode's output to the new one's. Both read the same two lines, so no memory is lost and nothing clicks. A change during a fade waits for it to end.
8. **Mix is linear:** `(1 − mix) × dry + mix × copy`. *Why linear and not equal power:* at mix 0.5 the dry sound and a copy at the same level cancel fully at a flanger's notches, the effect's depth. The Vibrato mode is the copy alone, so Mix is hidden there.
9. **Glides.** Delay, Depth, Feedback, Spread, Mix, and Output glide over 10 ms; Delay glides in octaves of time, as its knob is logarithmic. A change of Delay moves the read, so its glide is heard as a short pitch bend, as on a tape delay.
10. **Memory.** The two lines, one per side, are each 85 ms long, twice the longest Delay with room for the 4-point read. They are allocated when the module is made, never in `process`, and a copy of its state copies them in place.
11. **Delay's default is 12 ms in every mode.** One Delay control serves every mode, so changing the mode changes only the mode. 12 ms suits Chorus, Ensemble, Vibrato, and Doubler. A flanger is usually set between about 1 and 5 ms; Delay's description, on the help page, says to turn it down for Flanger and Through-zero.
12. **The spoken line:** "Modulated Delay, Chorus. Delay 12.0 ms, depth 30%. Mix 50%." Vibrato says no Mix. The face's description adds what moves the sweep: "Rate 0.80 Hz.", in Notes "One sweep per 1 bar.", and with a cable in `phase` "Swept by a cable."
13. **Display values.** `time_now` is the middle of the sweep, in seconds, after its glide and any modulation. `copy1` to `copy6` are where each left copy reads on the last frame of the block, as a share of the face's axis, and 0 for a copy the mode does not make. They change nothing in the sound.

### Panel

24 × 11 grid units. The face, 24 × 5, is at the top. Under it, a row with the select lists for Mode and Note length (shown in Notes), a two-way box for Rate mode between them, and the number for Copies (in Ensemble). Then a row of knobs: Rate (shown in Hertz), Delay, Depth, Feedback (shown in Flanger and Through-zero), Spread, Mix (hidden in Vibrato), and Output. Seed is in the inspector only.

### The face

A taps face with a sweep ([module faces](module-faces.md#a-sweep-on-the-taps-face)): the dry sound, the band the copies sweep through, and each left copy where it is now, with handles for Delay and Depth.

## Acceptance criteria

- [x] Mix 0 is the dry sound bit for bit (`mix_zero_is_the_dry_sound`).
- [x] With a still sweep, Vibrato puts an impulse out exactly Delay late (`vibrato_at_a_still_sweep_is_delay_late`).
- [x] At depth 1 and the shortest Delay, nothing comes out before the input goes in (`the_read_never_passes_the_write`).
- [x] Through-zero delays the dry sound by Delay (`through_zero_delays_the_dry_sound`).
- [x] Ensemble sums its copies at `1 / √copies`, for 2, 4, and 6 copies (`ensemble_sums_its_copies_at_one_over_root_n`).
- [x] The Doubler follows its seed: the same seed gives the same bits at block sizes 1 and 512, and another seed another sound (`the_doubler_follows_its_seed_at_any_block_size`).
- [x] In Flanger, feedback adds peaks between the notches and makes the notches shallower, and at −90% the peaks are where the notches were (`feedback_adds_peaks_and_makes_the_notches_shallower`).
- [x] Feedback at ±95% on a full-scale square stays bounded, and does nothing in Chorus (`feedback_at_its_most_stays_bounded`, `feedback_does_nothing_in_chorus`).
- [x] A change of mode fades without a click (`a_mode_change_fades`).
- [x] A phase cable sets the sweep and the own phase moves it (`tests/own_phase.rs`).
- [x] The same output at block sizes 1, 77, and 512, against a reference render for each mode (`tests/reference/modulated_delay_*.wav`).
- [x] No allocation, no lasting NaN, reset, copy, and glides (`tests/no_alloc.rs`, `tests/non_finite.rs`, `tests/reset.rs`, `tests/copy_state.rs`, `tests/param_glide.rs`).
- [x] The band is the copy's reach, the dry sound stands where each mode plays it, and the words say what moves the sweep (`the_band_is_the_reach_of_a_copy`, `each_mode_puts_the_dry_sound_where_it_plays`, `the_words_say_what_moves_the_sweep`).
- [x] The display values say where the left copies read, at any block size (`the_displays_say_where_each_copy_reads`).

## Out of scope

- Panning Ensemble's copies across the field. Each side's copies stay on their side, and Spread moves their phases.
- A choice of read quality. The copies use the line's standard Catmull-Rom read, as the Delay's default.
- Sweep shapes other than the mode's. A cable in `phase` from another module gives any timing.

## Sources

- J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus", *J. Audio Eng. Soc.* 45(10), 1997: the moving read, chorus and flanging as a swept delay mixed with the dry sound, and the typical delay ranges.
- U. Zölzer (ed.), *DAFX: Digital Audio Effects*, 2nd ed., Wiley, 2011, chapter 2, "Filters and delays": vibrato, flanger, chorus, and the doubling effect as delay lines with a moving read.
- K. Perlin, "Improving Noise", SIGGRAPH 2002: the gradient noise of the Doubler's drift, through `kudelma_dsp::gradient_noise`.
- The `1 / √n` sum of uncorrelated copies, and the through-zero dry path, from first principles.
