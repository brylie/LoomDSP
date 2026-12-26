# Phaser Specification

How the Phaser sweeps a chain of all-pass stages and mixes it with the dry sound, so notches move up and down through it.

- **Kind:** living specification.
- **Status:** Agreed, M3 (the navigator, on Brylie's handover of 2026-12-13; designs from plan round 1 for [#999](https://github.com/brylie/LoomDSP/issues/999), 2026-12-08).
- **Decision behind it:** none of its own. It builds on [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `kudelma-dsp`), [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md) and [ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md) (an own phase that a cable replaces), and [ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md) (names and saved values).
- **Use case and requirements:** FR-LIB-15. Catalogue entry [MT-FX-02](../product/module-catalogue/time-effects.md).
- **Background:** [Phasing and flanging](../learn/phasing-and-flanging.md). [Phase and cycles](../learn/phase-and-cycles.md).
- **Prior art:** phasers are common as pedals and in studio effects. We use the idea, from its theory, and our own names.
- **Issues:** [#999](https://github.com/brylie/LoomDSP/issues/999).
- **Code:** the chain in `crates/kudelma-dsp/src/filter/phaser.rs`; the module in `crates/kudelma-modules/src/fx/phaser.rs`.

## Goal

> I put a Phaser on a pad and its sound starts to swirl as notches drift up and down. I turn Feedback up and the sound rings. I set the rate to one sweep per bar so the swirl breathes with the song, or I cable a slow LFO's phase in to sweep two Phasers together.

## Phaser (MT-FX-02)

`core.fx.phaser`, category Effect, family Filters and effects. Traits: Mix and output. It fills the Effect role.

| | |
|---|---|
| Inputs | `in` (audio, `Channels::Stereo`, default 0). `phase` (phase, `PortDefault::OwnPhase`, `Channels::Downmix`): the sweep's phase. |
| Output | `out` (audio, `Channels::Stereo`) |

| Parameter | Label | Range | Default | Shown |
|---|---|---|---|---|
| `stages` | Stages | 2, 4, 6, 8, 10, 12 (a choice) | 4 | always |
| `rate_mode` | Rate mode | Hertz, Notes | Hertz | always |
| `rate` | Rate | 0.01 to 10 Hz, logarithmic | 0.5 Hz | in Hertz |
| `note` | Note length | the shared note lengths, 4 bars to 1/32 | 1 bar | in Notes |
| `centre` | Centre | 100 Hz to 5 kHz, logarithmic | 800 Hz | always |
| `depth` | Depth | 0 to 4 octaves | 2 octaves | always |
| `feedback` | Feedback | −0.9 to 0.9 (shown as −90% to 90%) | 0.5 | always |
| `stereo_offset` | Stereo offset | 0 to 180 degrees | 90 degrees | always |
| `mix` | Mix | 0 to 1 (shown as a percent) | 0.5 | always |
| `output` | Output | 0 to 3.98 (shown as −∞ to +12.0 dB) | 1 (0 dB) | always |

### Rules

1. **The chain.** `stages` first-order all-pass sections in series, all at one frequency, `fc`. Each passes every frequency at unit gain and turns the phase from 0 at DC to half a cycle at half the sample rate, a quarter cycle at `fc`. `N` sections turn it `N` times as far, so added to the dry sound in equal parts, they cancel at `N / 2` frequencies: the notches. *Why even counts only:* an odd count adds half a notch at half the sample rate, which is not heard.
2. **The sweep.** `fc = centre × 2^(depth × w)`, where `w` is a sine of the sweep's phase, from −1 to 1. So `depth` is how many octaves the sweep moves each way. `fc` is held between 20 Hz and 0.45 of the sample rate. The setting is computed every frame.
3. **The mix is linear:** `out = output × ((1 − mix) × in + mix × wet)`. *Why:* at 0.5 the dry and wet are equal, which gives notches of full depth. An equal-power blend would leave them shallow.
4. **Stages.** A new count fades over 10 ms from the old chain to a fresh one at rest, so it does not click. A change while a fade runs waits for it to end.
5. **The sweep's phase.** A cable in `phase` sets it (ADR-0066). With no cable it is the module's own phase (ADR-0042): in Hertz it runs at `rate` cycles a second; in Notes it is the transport's phase for one note length, read from the position at each frame, never added up step by step ([clock](clock.md#position)), so it lines up with bar 1 and holds still while the transport is stopped. A switch from Notes or a cable back to Hertz goes on from the last phase used, with no jump. A voice past a narrower `phase` cable runs its own phase, as with no cable.
6. **Feedback.** The last section's output, one sample late and times `feedback`, is added to the chain's input. Every section has unit gain, so the loop's gain is `|feedback|` at every frequency, and 0.9 is stable. The loop makes peaks between the notches, by up to `1 / (1 − |feedback|)`, 20 dB at 90%. It does not deepen the notches: at Mix 50% they cancel in full only at 0, and are about 16 dB down at 50% Feedback and 13 dB down at 90%. A negative value raises the places where the notches were, and near −90% the peaks are there.
7. **Stereo offset.** The right side's sweep reads the phase `stereo_offset / 360` of a cycle ahead of the left's. A mono cable in gives a stereo cable out, which differs on its two sides once the offset is not 0.
8. **Glides.** Centre (in pitch, so evenly in octaves), Depth, Feedback, Stereo offset, Mix, and Output glide over 10 ms and report their glide. Rate and Note length do not glide: the phase moves on from where it is, so a change does not click.
9. **Guards.** A non-finite input reads as 0. A non-finite parameter or cable value reads as its default, and every value is held to its range. Each section's state below `kudelma_dsp::filter::FLUSH` is set to 0, so a chain ringing down reaches exact zeros.
10. **Reset** clears the chains, starts the own phase at 0, and snaps the glides to their targets. A copy (ADR-0022) takes the chains, the fade, and the own phase.

### Panel

Select lists for Stages and Note length (shown in Notes), with a two-way box for Rate mode between them, in the first row; knobs for Rate (shown in Hertz), Centre, Depth, and Feedback in the second; Stereo offset, Mix, and Output in the third. Face: none yet; it takes the Response curve archetype ([module faces](module-faces.md#the-archetypes)), the notches on a log-frequency axis moving with the sweep, the curves at the sweep's two ends drawn faint, and the readout "4 stages, 2 notches", as the design board's Phaser mockup draws it. Spoken line: "Phaser, 4 stages. Centre 800 Hz, depth 2 oct, rate 0.5 Hz. Feedback 50%." In Notes, "one sweep per 1 bar" takes the rate's place, and with a cable in `phase`, "swept by a cable". Reduced motion: the panel has nothing that moves.

## Acceptance criteria

- [x] The chain is flat and its phase is `N` times a section's, for 2 to 12 sections (`chain_is_flat_and_turns_stages_times_as_far`).
- [x] Dry plus wet in equal parts cancels at the closed-form notches, `N / 2` of them (`equal_mix_cancels_at_the_closed_form_notches`).
- [x] Feedback is one sample late, and ±0.9 under a full-swing sweep of noise stays below `1 / (1 − 0.9)` (`feedback_adds_the_last_output_once_a_sample_later`, `most_feedback_stays_bounded_under_a_sweep`).
- [x] Feedback adds peaks between the notches and makes the notches shallower, and at −90% the peaks are where the notches were (`feedback_adds_peaks_and_makes_the_notches_shallower`).
- [x] The module cuts at the notch with a still sweep, for 4 and 12 stages (`a_still_sweep_cuts_at_the_notches`, `twelve_stages_cut_at_the_sixth_notch`).
- [x] A phase cable sets the sweep; the own phase moves it; Notes on a stopped transport holds it (`a_phase_cable_sets_the_sweep`, `the_own_phase_moves_the_sweep`, `notes_on_a_stopped_transport_hold_the_sweep`, and `tests/own_phase.rs`).
- [x] A new stage count fades without a click (`a_new_stage_count_fades_in`).
- [x] Mix 0 is the dry sound bit for bit (`mix_zero_is_the_dry_sound`).
- [x] The same output at block sizes 1, 77, and 512, against a reference render (`tests/reference/`).
- [x] No allocation, no lasting NaN, reset, copy, and glides (`tests/no_alloc.rs`, `tests/non_finite.rs`, `tests/reset.rs`, `tests/copy_state.rs`, `tests/param_glide.rs`).

## Out of scope

- A face: it takes the Response curve, with the faces work.
- Sweep shapes other than a sine. A cable in `phase` from another module gives any shape.
- Second-order sections. The All-Pass Stage (MT-FILTER-12) has them, for a phaser built by hand.

## Sources

- The section's phase, `-2 atan(w)` of the warped frequency, is `one_pole::Outputs::all_pass`'s, first principles in [dsp algorithms](dsp-algorithms.md#algorithms-and-sources). The notch formula follows from it.
- J. O. Smith III, *Introduction to Digital Filters with Audio Applications*, CCRMA, 2007, "Allpass Filters", on the [reading list](../learn/README.md#reading-for-module-authors): background on all-pass sections.
