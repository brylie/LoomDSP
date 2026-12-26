# Sound Source Built-ins Specification

How the built-in sound sources made from existing modules work: the String model, the FM operator, the Drum voice, the Cross-modulated pair, and the Endless glissando.

- **Kind:** living specification.
- **Status:** Implemented, M3. Agreed with the navigator on Brylie's handover of 2026-12-13, from the plan for [#1006](https://github.com/brylie/LoomDSP/issues/1006) (2026-12-14). The FM operator and the Drum voice agreed with the navigator on the plan for [#1002](https://github.com/brylie/LoomDSP/issues/1002) (2026-12-14).
- **Decision behind it:** none of its own. A built-in is an ordinary sub-patch shipped with the app ([built-in abstractions](sub-patches.md#built-in-abstractions-agreed-2026-11-14)). The Comb Filter's feedback jack follows [ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md).
- **Use case and requirements:** FR-LIB-15. Catalogue entries [MT-SRC-07, MT-SRC-09, and MT-SRC-10 to MT-SRC-12](../product/module-catalogue/sound-sources.md).
- **Background:** [Plucked strings](../learn/plucked-strings.md). The [Comb Filter](filters.md#comb-filter-mt-filter-05) and the [Low-Pass Gate](filters.md#low-pass-gate-mt-filter-06), which the String model is made of. [Phase modulation and FM](../learn/phase-modulation.md) for the FM operator and the pair, and [feedback FM](../learn/feedback-fm.md) for the FM operator. [Endless pitch](../learn/endless-pitch.md) for the glissando.
- **Prior art:** plucked-string synthesis from a delay loop is a textbook method, named after its authors. Frequency modulation synthesis is Chowning's published method (1973). We use the published theory and our own names.
- **Issues:** [#1006](https://github.com/brylie/LoomDSP/issues/1006), [#1002](https://github.com/brylie/LoomDSP/issues/1002).
- **Code:** `crates/kudelma-app/library/String model.ron`, with its twin in `patch-library/patches/string-model.ron`; behaviour tests in `crates/kudelma-modules/tests/string_model.rs`. The Comb Filter's `feedback` jack is in `crates/kudelma-modules/src/filter/comb.rs`. `crates/kudelma-app/library/FM operator.ron`, with its twin in `patch-library/patches/fm-operator.ron`; behaviour tests in `crates/kudelma-modules/tests/fm_operator.rs`. `crates/kudelma-app/library/Drum voice.ron`, with its twin in `patch-library/patches/drum-voice.ron`; behaviour tests in `crates/kudelma-modules/tests/drum_voice.rs`. `Cross-modulated pair.ron`, with its twin `patch-library/patches/cross-modulated-pair.ron`; behaviour tests in `crates/kudelma-modules/tests/cross_modulated_pair.rs`. `Endless glissando.ron`, with its twin `patch-library/patches/endless-glissando.ron`; behaviour tests in `crates/kudelma-modules/tests/endless_glissando.rs`.

## Goal

A player plucks a string with each note, without patching the loop by hand. They make it ring longer or shorter, darker or brighter, plucked near the middle or near the end, and hold it sounding. Opening it shows how a string is made.

## String model (MT-SRC-10)

A built-in abstraction: a sub-patch shipped with the app, listed in the module browser and inserted as a copy.

- **Ports:** inputs `pitch` (the note, 0.1 per octave, 0 is middle C) and `gate` (each rising edge plucks; while high, Sustain excites the string); output `out` (mono).
- **Inside:**

| Module | Kind | Values | Wiring |
|---|---|---|---|
| Exciter | `core.osc.noise` | white | out to Pluck `in` and Held `in` |
| Pluck | `core.filter.low-pass-gate` | decay 50 ms | Sub-patch Input `gate` into `trigger`; out to Excitation `in1` |
| Held | `core.level.amplifier` | gain 1 | Sub-patch Input `gate` into `level`; out to Sustain amount `in` |
| Sustain | `core.math.constant` | 0 | out to Sustain amount `level` |
| Sustain amount | `core.level.amplifier` | gain 1 | out to Even sustain `in` |
| Even sustain | `core.level.amplifier` | gain 1 | Even sustain gain into `level`; out to Sustain level |
| Sustain level | `core.level.depth-offset` | factor 0.61 | out to Excitation `in2` |
| Excitation | `core.mix.mixer` | | out to Pick `in` |
| Pick point | `core.pitch.math` | ratio 6 / 1 | Sub-patch Input `pitch` into `pitch`; `pitch` to Pick `frequency` |
| Pick | `core.filter.comb` | Notches, 261.63 Hz, depth 1 | out to Makeup `in` |
| Makeup | `core.level.amplifier` | | Makeup gain into `level`; out to String `in` |
| String | `core.filter.comb` | Peaks, 261.63 Hz, feedback 0, damping 0.3 | Sub-patch Input `pitch` into `frequency`; Ring limit into `feedback`; out to Level |
| Ring | `core.math.constant` | 0.97 | out to Ring limit |
| Ring limit | `core.level.clamp` | 0 to 0.99 | out to String `feedback` and Loss `b` |
| One | `core.math.constant` | 1 | out to Loss `a` and Makeup gain `a` |
| Loss | `core.math.subtract` | | out to Makeup gain `b` and Even sustain gain `a` |
| Makeup gain | `core.math.divide` | | out to Makeup `level` |
| Sustain root | `core.math.constant` | 2.5 | out to Even sustain gain `b` |
| Even sustain gain | `core.math.function` | Root | out to Even sustain `level` |
| Level | `core.level.amplifier` | gain 1 | out to Sub-patch Output `out` |

- **Surface, in order:** `Ring` (Ring's value, 0.8 to 0.99, with its own hover text), `Damping` (String's damping, 0 to 1), `Pluck` (Pluck's decay, 10 to 300 ms), `Sustain` (Sustain's value, 0 to 1, with its own hover text), `Pick` (Pick point's ratio top, 4 to 16), `Level` (Level's gain, 0 to 2). The names are labels in sentence case, as the panel shows them. Ring and Sustain are Constants, so each reads as a share of its range, 0 to 100%.
- **Panel** (designed, 17 by 9 units): knobs Ring, Damping, and Pick in the first row; Pluck, Sustain, and Level in the second.

Rules:

1. **The string is a loop one period long** with a low-pass inside it (Karplus and Strong): the String Comb Filter in Peaks, tuned by the patch input `pitch`, with Damping as the loop's low-pass. Both combs are set to 261.63 Hz, middle C, so a pitch of 0 tunes them to middle C and every note to its own pitch. The comb keeps the loop in tune as Damping darkens it ([filters](filters.md#comb-filter-rules), rule 18).
2. **Ring is the loop's gain,** a share from 0.8 to 0.99, through the String comb's `feedback` jack. At one Ring a higher note dies sooner, since its sound goes round the loop more times each second, as on a real string. *Why a share and not a time:* a time would need a gain that changes with the note (`10^(-3 / (f × T60))`), and the knob would no longer say what the loop does. Ring's hover text, its own ([sub-patches](sub-patches.md#patch-file), `hover`), says so.
3. **A pluck is as loud at any Ring, and moving Ring never jumps the level.** The comb scales its input by `1 - Ring` so its peaks stay at the input's level ([filters](filters.md#comb-filter-rules), rule 16). Makeup multiplies by `1 / (1 - Ring)`, from the same Ring value, so the burst's level reaches the loop unchanged and the loop is `y = x + Ring × D(y)`. Makeup sits before the String comb. *Why before:* a gain after the loop scales what is already ringing, so turning Ring from 90% to 99% during a tail would change it by 20 dB at once. Before the loop it scales only what goes in, and Ring changes how fast the tail dies and nothing else.
4. **One Ring, held at 99%, everywhere.** Ring limit holds Ring between 0 and 0.99, the bound of the comb's own loop ([filters](filters.md#comb-filter-rules), rule 19), and the loop, the loss, and the sustain's scaling all read that held value. *Why:* modulation can push Ring past its knob's range. Unheld, a Ring of 1 makes the loss 0 and the makeup gain nothing, which is silence, and a Ring above 1 makes the loss negative, which turns the string over.
5. **A pluck is a burst of noise.** Each rising edge on `gate` strikes the Pluck Low-Pass Gate, which opens at once and closes over Pluck. The gate darkens as it closes, so a short Pluck gives a soft, dark pluck and a long one a bright, noisy one: the brightness of a harder pluck (Jaffe and Smith, the dynamics filter). *Why a burst over time, and not Karplus and Strong's loop filled once with one period of noise:* the string is made of modules a player can open, and the Comb Filter's line is filled only through its input, as any filter's is. A burst that is fed in does the same work, since the loop keeps only what fits its period. It lasts 10 to 300 ms, which at most pitches is several periods, so the pluck has a short noisy start that the one-period fill does not. *Why a gate that closes, and not Jaffe and Smith's fixed filter set by the dynamic:* the built-in has no velocity input, so the length of the burst is the one control of how hard the pluck is, and the gate ties its brightness to that length.
6. **Pick is where the string is plucked.** A string plucked at `1/k` of its length lacks every harmonic at a multiple of `k`. Jaffe and Smith model this with a comb on the excitation, `1 - z^(-βN)`, where `β` is the pick point as a share of the length and `N` the loop's length in samples, which cuts every multiple of the `1/β`-th harmonic. The Pick comb approximates it: in Notches at `2k` times the note's frequency, it cuts the odd multiples of the `k`-th harmonic, where Jaffe and Smith's comb cuts all of them. The even multiples, such as the `2k`-th harmonic, stay. *Why an approximation:* the Comb Filter's Notches put their zeros at odd harmonics of half its frequency, and its delay follows the note's pitch through the `frequency` jack, so `k` is set by a pitch ratio and the patch needs no delay of its own. Pick is `2k`, from 4 (the middle, `k = 2`, a hollow tone) to 16 (near the end, `k = 8`, bright). Pick moves in whole steps, as the ratio is a whole number. **The limit:** the Pick comb tunes no higher than a third of the sample rate ([filters](filters.md#comb-filter-rules), rule 17), and it is tuned to Pick times the note. So above a note of `f_s / (3 × Pick)` it stays at that top frequency and no longer follows the pitch: at 48 kHz that is 4 kHz at Pick 4 and 1 kHz, about C6, at Pick 16. Higher notes still sound, with their pick point nearer the middle than the knob says.
7. **Sustain keeps the string sounding, about as loud at any Ring.** While the gate is high, Held lets the noise through beside the pluck, scaled by Sustain (a share, so it reads 0 to 100%), by `(1 - Ring)^(1/2.5)` (Even sustain), and by 0.61 (Sustain level), so a held note is about as loud as a pluck. *Why the scaling:* a steady noise in a loop of gain `g` comes out louder by `1 / sqrt(1 - g²)`, so a held note would grow with Ring. In theory that is 12.6 dB from 80% to 99%, and the root of the loss would undo it. Measured, this loop gives less, 10.4 dB at A3 and 9.2 dB at A5, since the noise is filtered on its way in and the loop loses a little at the top. So the root is 2.5 and not 2, fitted to the measured loop: at Damping 0, Ring 80% to 99% then changes a held note by 0.1 dB at A2 and A3, 0.5 dB at A4, and 1.2 dB at A5. The 0.61 keeps the level at the default Ring as it was. It is a steady excitation and not a model of a bow, which would need the friction of a bow on the string.
8. **No note, no sound.** With the gate low, the Pluck gate is closed and Sustain is at 0, so the output is silent.

### Acceptance criteria

- [x] The string rings at the note's pitch: A4's period is `48000 / 440` frames within 0.2% (`the_string_rings_at_the_notes_pitch`).
- [x] At one Ring, A4 dies sooner than A2 (`higher_notes_die_sooner`).
- [x] A pluck peaks between 0.3 and 0.8 at Ring 80% to 99% and notes A2 to A5 (`a_pluck_is_as_loud_at_any_ring_and_note`).
- [x] Ring's own hover text shows on the tile and in the inspector (`an_exposed_hover_text_replaces_the_inner_description`, `an_exposed_rows_hover_text_is_its_own`).
- [x] Pick 6 cuts the third harmonic to a quarter of its level at Pick 16, and keeps the second (`pick_cuts_the_harmonics_of_the_pick_point`).
- [x] Moving Ring from 99% to 90% during a tail changes its level by no more than the tail's own decay: under 6 dB across 20 ms, where a gain after the loop gives 22.6 dB (`moving_ring_does_not_jump_the_level`).
- [x] Ring pushed past its range rings exactly as at 99% (`ring_past_its_range_rings_as_at_its_top`).
- [x] The loss is `One - Ring`, the makeup gain `One / Loss`, and Makeup sits before the loop (`the_loss_and_the_makeup_are_wired_the_right_way_round`).
- [x] Full Sustain keeps a held note sounding; without it the pluck dies away (`sustain_keeps_a_held_note_sounding`).
- [x] At Damping 0, a held note changes by less than 2 dB from Ring 80% to 99%, from A2 to A5 (`sustain_is_as_loud_at_any_ring`).
- [x] With no note the output is silent, also with Sustain up (`with_no_note_it_is_silent`, `sustain_with_no_note_is_silent`).
- [x] The Comb Filter's feedback jack adds a share, in Peaks only (`the_feedback_jack_adds_a_share`, `the_feedback_jack_does_nothing_in_notches`).
- [x] The example patch matches its reference render, and the built-in file matches the example (`kudelma-app` built-in tests).
## FM operator (MT-SRC-07)

A built-in abstraction: one operator for frequency modulation synthesis. A player builds an FM voice from two or more, cabling one operator's output into another's `phase mod` input.

- **Ports:** inputs `pitch` (the note), `gate`, `velocity` (normal 1: full level unpatched, through the Velocity Amplifier's `level` normal, as on the [Synth voice](sub-patches.md#the-synth-voice-mt-src-08)), and `phase mod` (in cycles, as the oscillators' [phase modulation](oscillators.md#phase-modulation) input); output `out`.
- **Inside:**

| Module | Kind | Values | Wiring |
|---|---|---|---|
| Ratio | `core.pitch.math` | ratio 1/1 | Sub-patch Input `pitch` into `pitch`; `pitch` to Pitch sum `a` |
| Fine span | `core.pitch.constant` | 1 st | out to Fine `in` |
| Fine | `core.level.depth-offset` | factor 0 | out to Pitch sum `b` |
| Pitch sum | `core.math.add` | | out to Osc `pitch` |
| Osc | `core.osc.oscillator` | | Sub-patch Input `phase mod` into `phase_mod`; out to Amp `in` |
| Envelope | `core.mod.envelope` | ADSR, attack 0.005 s, decay 0.3 s, sustain 0.7, release 0.3 s | Sub-patch Input `gate` into `gate`; out to Velocity `in` |
| Velocity | `core.level.amplifier` | gain 1 | Sub-patch Input `velocity` into `level`; out to Amp `level` |
| Amp | `core.level.amplifier` | gain 1 | out to Level `in` |
| Level | `core.level.depth-offset` | factor 1 | out to Sub-patch Output `out` |

- **Surface, in order:** `ratio` and `divide` (Ratio's ratio top and bottom, 1 to 16), `fine` (−1 to 1, which is ±1 semitone at the ends), `attack`, `decay`, `sustain`, `release` (the Envelope's own ranges), and `level` (0 to 4, linear). Ratio, divide, fine, and level have their own hover text ([sub-patches](sub-patches.md#patch-file), `hover`).
- **Panel** (designed, 23 by 8 units): number boxes Ratio and Divide, then knobs Fine and Level in the first row; knobs Attack, Decay, Sustain, and Release in the second. The first row starts at the panel's top row, so no empty band sits between the ports and the controls.

Rules:

1. **The frequency is the note times ratio over divide,** plus `fine`. Chowning's ratios are whole numbers or their quotients, such as 1/1 for brass and 5/7 (ratio 5, divide 7) for a bell, so Ratio and Divide move in whole steps, as Pitch Math's ratio does. `fine` detunes by up to a semitone either way, built as the Synth voice's fine tune is. *Why a detune:* a small offset makes the reflected side frequencies miss the upper ones, so the tone beats (Chowning 1973, p. 532).
2. **With nothing in `phase mod`, the operator is a sine** at that frequency, shaped by its envelope and level, so one operator plays on its own.
3. **The modulation index is 2π times the modulator's output.** The sine's `phase_mod` is in cycles, so a modulator whose output peaks at `L` gives an index of `I = 2πL` radians at the carrier, and through the envelope `I(t) = 2π · level · envelope(t) · velocity`. The carrier and its side frequencies, `n` steps of the modulator's frequency away, have amplitudes `|J_n(I)|`, the Bessel functions of the first kind (Chowning 1973, eq. 1). *Why the modulator's envelope:* Chowning shapes the index with an envelope so that the spectrum changes through the note; here the modulator's own envelope does it.
4. **Level runs from 0 to 4, linear.** Chowning's examples peak at an index of 2 (drum-like), 5 (brass), 10 (bell), and 25 (wood drum) (pp. 532–533). A Level of 1 is an index of about 6.3, so Level reaches 4, an index of about 25. Above 1 the output is louder than full scale, which is for a modulator only; a carrier stays at 1 or below. *Why linear and not decibels:* as a modulator, Level is the index, and the theory and the explainers read it linearly. *Why a Scale and not an Amplifier's gain:* the gain stops at 2.
5. **Feedback** is a cable from `out` into the operator's own `phase mod`. The graph breaks the loop with a one-sample delay ([live patching](live-patching.md)). Phase feedback stays tamer than pitch feedback but still turns to noise at a high level ([feedback FM](../learn/feedback-fm.md)). There is no feedback knob.

The example patch, `fm-operator.ron`, is Chowning's brass-like tone (p. 532): a modulator into a carrier at 1/1, the modulator's Level 0.8, an index of about 5, with both envelopes alike, so the tone brightens as it grows louder. Each operator in it holds its own copy of the definition, as two inserted built-ins do.

### Acceptance criteria

- [x] With nothing in `phase mod`, the operator is a sine at the note, with no energy at the octave (`with_phase_mod_unpatched_it_is_a_sine_at_the_note`).
- [x] Ratio over divide sets the frequency: 2/1 an octave up, 3/2 a fifth (`ratio_over_divide_sets_the_frequency`).
- [x] A modulator at level `L` gives side frequencies of amplitude `|J_n(2πL)|` within 0.01, at indices 1 and 2, for `n` from 0 to 3, measured at c:m = 8/1 so that no reflected side frequency lands on a measured one (`side_frequencies_follow_the_bessel_functions`).
- [x] The example's modulator level of 0.8 is Chowning's brass index of 5, and its carrier plays no louder than its level (`the_example_is_chownings_brass_index`).
- [x] The example patch matches its reference render, and the built-in file matches the example (`kudelma-app` built-in tests).

## Drum voice (MT-SRC-09)

A built-in abstraction: one template for a kick, snare, hat, or other percussion. It is the electronic template. For drums that sound like a real kit, use the [Drum](drum.md) module's Kick drum and Snare drum and the [Cymbal](cymbal.md) module's Hi-hat. Each rising gate strikes it. It is our own derivation from first principles, built from modules Kudelma has: a sine whose pitch falls fast after the hit for the body, a noise layer for the snap, a shaper, a filter, and an amplitude decay. The phase restart follows ADR-0012 (rule 3). The exciter, shaper, filter, and amplitude envelope are slots, so a player swaps a part to make another drum.

- **Ports:** inputs `pitch` (the note), `gate` (each rising edge strikes), and `velocity` (normal 1, as on the Synth voice); output `out`. These are the Voice role's names.
- **Inside:**

| Module | Kind | Part and values | Wiring |
|---|---|---|---|
| Sweep envelope | `core.mod.envelope` | AD, attack 0.5 ms, decay 50 ms, curve 0.6 | Sub-patch Input `gate` into `gate`; out to Sweep span |
| Sweep span | `core.level.depth-offset` | factor 0.3 | out to Pitch sum `b` |
| Pitch sum | `core.math.add` | | Sub-patch Input `pitch` into `a`; out to Phase `pitch` |
| Phase | `core.phase.generator` | octave −2 | Sub-patch Input `gate` into `reset`; `phase` to Exciter `phase` |
| Exciter | Sound source slot | Oscillator | out to Body mix `a` |
| Noise | `core.osc.noise` | white | out to Noise level |
| Noise level | `core.level.amplifier` | gain 0 | out to Body mix `b` |
| Body mix | `core.math.add` | | out to Amp `in` |
| Amp envelope | Envelope slot | Envelope, AD, attack 1 ms, decay 0.4 s, curve 0.6 | Sub-patch Input `gate` into `gate`; out to Velocity `in` |
| Velocity | `core.level.amplifier` | gain 1 | Sub-patch Input `velocity` into `level`; out to Amp `level` |
| Amp | `core.level.amplifier` | gain 1 | out to Wave Shaper `in` |
| Wave Shaper | Shaper slot | Drive, Warm, drive 0.2, low cut 20 Hz | out to Filter `in` |
| Filter | Filter slot | Multimode Filter, cutoff 8 kHz, resonance 0 | out to Level `in` |
| Level | `core.level.amplifier` | gain 0.5 | out to Sub-patch Output `out` |

- **Surface, in order:** `tune` (the Phase Generator's tune, −24 to 24 st), `sweep` (Sweep span's factor, 0 to 0.5), `sweep time` (the Sweep envelope's decay, 1 ms to 0.5 s), `noise` (Noise level's gain, 0 to 1), `drive` (the Shaper slot's drive), `cutoff` and `res` (the Filter slot's cutoff and resonance), `decay` (the Amp envelope slot's decay, 1 ms to 2 s), and `level` (Level's gain, 0 to 1). Tune, sweep, sweep time, and noise have their own hover text. The slot parameters are role parameters, so their controls follow the slot across swaps ([slots](sub-patches.md#slots)).
- **Panel** (designed, 29 by 8 units, the first row at the panel's top row): knobs Tune, Sweep, Sweep time, Noise, and Drive in the first row, the body of the hit; Cutoff, Resonance, Decay, and Level in the second, its colour and length.

Rules:

1. **The defaults are a kick:** a sine two octaves below the note (middle C plays C2, about 65 Hz), starting three octaves higher at the hit and falling to its pitch over about 50 ms, then dying away over 0.4 s.
2. **The sweep is linear in pitch,** so the frequency falls exponentially, the usual shape of a synthesized kick's pitch drop. At the hit the body sits `10 × sweep` octaves above its pitch.
3. **Every strike starts the same.** The gate resets the Phase, so the body's wave starts at 0 on each hit and every kick has the same attack. *Why:* a free-running oscillator starts each hit at a different point in its wave, so hits would differ in their first cycle, the part that makes a drum's click. The body follows a phase that the strike restarts, the phase-driven way of building ([ADR-0012](../adr/0012-arrangement-from-phase-driven-primitives.md)). Noise ignores the phase, as it should.
4. **The envelope shapes the hit before the shaper and filter,** so the drive follows the hit's level, dirtier at the hit and cleaner as it dies, and nothing rings in the filter between hits.
5. **Noise is a layer of its own,** beside the exciter, because the usual snare is a tonal body plus noise. With one exciter a snare would be noise alone.
6. **Tune moves nothing when the Exciter holds Noise:** Noise has no pitch. Tune keeps its value for when a pitched part comes back.

Recipes, from the defaults:

- **Snare:** tune 17 (about 175 Hz), sweep 0.1, sweep time 20 ms, noise 0.6, cutoff 6 kHz, decay 0.15 s.
- **Hat:** swap the Exciter to Noise and the Filter to Slope, response High-pass, cutoff 7 kHz; sweep 0, decay 50 ms.
- **Tom:** tune up by 7 to 12, sweep 0.15, decay 0.3 s.

The example patch, `drum-voice.ron`, plays a kick, the snare recipe, and the hat recipe on Euclidean gates: the kick on beats 1 and 3, the snare on 2 and 4, and the hat on each eighth. Each voice holds its own copy of the definition; the hat's copy has its slots swapped.

### Acceptance criteria

- [x] Nothing sounds before the first strike (`it_is_silent_before_the_first_strike`).
- [x] The pitch falls from the hit to the body, two octaves below the note, within 4 Hz (`the_pitch_falls_from_the_hit_to_the_body`).
- [x] By 0.45 s the default kick is 60 dB down (`it_dies_away_after_its_decay`).
- [x] Two strikes are the same wave within 0.001; without the phase reset they differ by more than 0.5 (`every_strike_starts_the_same`).
- [x] Noise at 0 adds nothing, and at 0.6 it adds noise (`the_noise_layer_adds_noise`).
- [x] The example patch matches its reference render, and the built-in file matches the example (`kudelma-app` built-in tests).

## Cross-modulated pair (MT-SRC-12)

A built-in abstraction: two sines, A and B, that change each other by frequency modulation each way, ring modulation, and hard sync.

- **Ports:** input `pitch` (the note, 0.1 per octave); output `out` (mono). It has no gate: it sounds while it runs, and an envelope after it shapes each note.
- **Inside:**

| Module | Kind | Values | Wiring |
|---|---|---|---|
| Phase A | `core.phase.generator` | | Sub-patch Input `pitch` into `pitch`; `phase` to A `phase` and Sync phase `a` |
| A | `core.osc.oscillator` | | out to A to B `a` and Ring of A `a` |
| B | `core.osc.oscillator` | tune 12 st | Sub-patch Input `pitch` into `pitch`; out to B to A `a` and Ring product `a` |
| One | `core.math.constant` | 1 | out to Sync `in` |
| Sync | `core.route.mute` | off, fades 0 | out to Sync on |
| Sync on | `core.level.depth-offset` | factor -1, offset 1 | out to Sync phase `b` |
| Sync phase | `core.math.multiply` | | out to B `sync` |
| FM A to B | `core.math.constant` | 0 | out to A to B `b` |
| A to B | `core.math.multiply` | | out to B `phase_mod` |
| FM B to A | `core.math.constant` | 0 | out to B to A `b` |
| B to A | `core.math.multiply` | | out to A `phase_mod` |
| Ring | `core.math.constant` | 0 | out to Ring of A `b` and Ring less `b` |
| Ring of A | `core.math.multiply` | | out to Ring less `a` |
| Ring less | `core.math.subtract` | | out to Ring gain |
| Ring gain | `core.level.depth-offset` | factor 1, offset 1 | out to Ring product `b` |
| Ring product | `core.math.multiply` | | out to Sub-patch Output `out` |

- **Surface, in order:** `Ratio` (B's tune, -24 to 36 st), `FM A to B` (0 to 1), `FM B to A` (0 to 1), `Ring` (Ring's value, 0 to 1), `Sync` (the Mute's switch, Off or On). Each has its own hover text.
- **Panel** (designed, 17 by 9 units): Ratio, Ring, and the Sync switch in the first row; FM A to B and FM B to A in the second, centred. Every control but Ratio reads 0 to 100% or Off and On.

Rules:

1. **B is A plus Ratio.** Both read the patch input `pitch`; B's Tune adds Ratio in semitones, continuous. Shift's fine step gives a precise ratio, such as 19 for an octave and a fifth. *Why semitones and not whole-number ratios:* a semitone knob plays both the clean ratios (12, 19, 24) and the detuned ones between, and it reads like every oscillator's Tune.
2. **FM is phase modulation.** FM A to B scales A's output into B's `phase_mod` jack, in cycles: at 100% A moves where B's wave is read by one whole cycle each way, an index of 2π. FM B to A does the same from B to A. Sidebands appear at B ± k × A (Chowning). Phase modulation keeps each oscillator's pitch as it modulates ([Phase modulation and FM](../learn/phase-modulation.md)).
3. **Each can modulate the other.** With both FM amounts up, A and B form a loop. The compiler runs it one sample at a time, with a one-sample delay where it closes (ADR-0002). The sound grows noisy as both rise, which is the point of the pair; it stays finite, as both waves are sines from -1 to 1.
4. **Ring multiplies.** The output is B × (1 − Ring + Ring × A). Ring 0 is B alone, the middle amplitude modulation, and 1 ring modulation, B × A, where only the sum and difference frequencies of A and B sound (sin a × sin b = ½(cos(a − b) − cos(a + b))). *Why arithmetic and not the Ring Modulator:* its Mix reads in its own words, not as a share, and it has no jack for a Constant to drive. The sum is the same blend.
5. **Sync restarts B with A.** On, A's phase goes into B's `sync` jack, so B starts its cycle again each time A wraps. The pair then sounds at A's pitch, and Ratio changes its tone, not its pitch. Off, the product is 0, which never wraps, so B runs free. *Why a Mute:* its switch is the panel's widget for a setting that stays on or off, as Reverse and Loop are. A Mute on a constant 1 gives 1 while off and 0 while on, and Sync on turns that into 1 − x, so the switch reads On while B is synced. Its fades are 0, so the switch acts at once.
6. **Both are sines.** *Why no Wave select:* no module offers a band-limited wave choice that a sub-patch could expose. Each oscillator is its own module with its own wave. A sub-patch can expose a module's own choice, but no module picks between other modules by name. Sync on a sine already gives a bright, edged wave.

### Acceptance criteria

- [x] With everything off, the pair is B alone at the note plus Ratio (`plain_it_is_b_at_the_ratio`).
- [x] Full Ring leaves only the sum and difference of A and B (`ring_leaves_the_sum_and_difference`).
- [x] FM A to B adds sidebands at B ± A (`fm_a_to_b_adds_sidebands`).
- [x] FM both ways stays finite and changes the sound (`fm_b_to_a_feeds_back`).
- [x] Sync makes B repeat with each cycle of A (`sync_locks_b_to_a`).
- [x] The example patch matches its reference render, and the built-in file matches the example.

## Endless glissando (MT-SRC-11)

A built-in abstraction: a Shepard-Risset tone. Eight sines an octave apart glide together, and each fades in at the bottom of the span and out at the top, so the whole seems to rise, or fall, forever.

- **Ports:** inputs `phase` (the glide's phase, 0 to 1; normal: Glide's own phase) and `pitch` (adds to Lowest, 0.1 per octave, normal 0); output `out` (mono). It sounds while it runs.
- **Inside:**

| Module | Kind | Values | Wiring |
|---|---|---|---|
| Glide | `core.mod.lfo` | Free, rate 0.02 Hz | Sub-patch Input `phase` into `phase`; `phase` to Reversed and Direction `in1` |
| Reversed | `core.phase.mirror` | turn 0% | `phase` to Direction `in2` |
| One | `core.math.constant` | 1 | out to Down `in` |
| Down | `core.route.mute` | off, fades 0 | out to Direction select |
| Direction select | `core.level.depth-offset` | factor -0.5, offset 0.5 | out to Direction `select` |
| Direction | `core.route.selector` | Select, count 2, fade 0 | out to Partials `glide` |
| Lowest | `core.pitch.constant` | -48 st | out to Base `b` |
| Base | `core.math.add` | | Sub-patch Input `pitch` into `a`; out to Partials `pitch` |
| Partials | sub-patch `partial`, Stack, 8 copies | spread on Place 0.21875 | out to Level |
| Level | `core.level.amplifier` | gain 0.5 | out to Sub-patch Output `out` |

- **Inside Partials** (each copy): Place (`core.phase.shift`, offset 0.5, exposed as `Place` on 0 to 1) moves the glide phase; Octaves (`core.level.depth-offset`, factor 0.8) turns it into pitch above Base (Partial pitch, `core.math.add`) for a sine (Partial); Window (`core.mod.lfo`, driven by Place's phase, amount -0.5, offset 0.5) gives the level on `out90`; Partial level (`core.level.amplifier`) multiplies the sine by it.
- **Surface, in order:** `Lowest` (-48 to 0 st), `Rate` (0.01 to 0.25 Hz), `Down` (Off or On), `Level` (0 to 2). Each but Level has its own hover text.
- **Panel** (designed, 17 by 9 units): knobs Lowest, Rate, and Level in the first row; the Down switch under Rate.

Rules:

1. **K = 8 partials an octave apart.** Copy `k` sits at the place `p_k = wrap(x + o_k)`, where `x` is the glide phase and the offsets `o_k` are 1/8 apart. Its pitch is Base + 0.8 × `p_k`, so the eight span eight octaves, and the lowest sits at Lowest. At the default, -48 st (C0, about 16 Hz), they span about 16 Hz to 4 kHz, the audible range where a sine is heard as pitch. *Why eight:* fewer leave gaps that the ear follows as separate glides; more reach above 4 kHz, where a sine adds little to the pitch (Shepard).
2. **The window is fixed.** A partial's level is `0.5 - 0.5 cos(2π p_k)`: zero at the bottom and top of the span, full in the middle, the same bell over log frequency for every partial (Shepard, Risset). So a partial fades in as it enters and out as it leaves, and the ear never hears one arrive or go. Eight raised cosines 1/8 apart sum to a constant, so the loudness holds as the tone glides.
3. **The offsets come from a stack.** Partials is one partial run as 8 copies (ADR-0040), with an even spread on Place. The spread moves a value by an offset from -1 to 1 in the parameter's own range, here Place's -1 to 1, so an amount of 7/32 puts the copies from 0.0625 to 0.9375, 1/8 apart. *Why a stack and not eight lanes:* one partial is the job, done eight times (ADR-0081); a player can open it and change the count, and the spread keeps the copies even.
4. **Rate is the glide's speed.** Glide runs free at Rate. Each partial moves eight octaves a cycle, so the tone moves 8 × Rate octaves a second: 0.02 Hz is about 6 seconds an octave.
5. **Down reverses the glide.** Direction picks Glide's phase or its reverse; the Down switch is a Mute on a constant 1, turned into a select of 0 or 0.5. *Why a switch:* the setting stays on or off, as Reverse and Loop do. Turning it moves each partial to the mirror of its place, a jump the window keeps quiet at the ends but not in the middle.
6. **Phase drives it.** The `phase` input feeds Glide's own `phase` jack. Unpatched, the flattener leaves that jack unconnected, so Glide runs its own phase at Rate (ADR-0043). A cable from a Transport, an LFO, or any phase sets the glide instead, and Rate does nothing then; a cable held still holds the tone at one place.

### Acceptance criteria

- [x] The partials are an octave apart (`the_partials_are_an_octave_apart`).
- [x] They glide up by 2^0.4 in 0.2 s at Rate 0.25 Hz (`the_partials_glide_up`), and down with Down on (`down_makes_them_glide_down`).
- [x] The level holds within 3 dB over an octave of glide (`the_level_holds_as_it_glides`).
- [x] A cable into `phase` drives the glide; one held still holds the tone (`a_cable_into_phase_drives_the_glide`).
- [x] The example patch matches its reference render, and the built-in file matches the example.

## Out of scope

- A bowed string with friction (Smith, *Physical Audio Signal Processing*, "Bowed strings"): no module models the bow's stick and slip.
- A tube in place of the string, which the catalogue marks proposed.
- Decay as a time (String model, rule 2).
- Fine tuning by an all-pass in the loop: the Comb Filter's fractional delay already tunes the loop exactly.
- A stereo string.
- An index floor: Chowning's instrument moves the index between two values, `I1` and `I2`, and his woodwind tones start high and fall. The operator's index runs from 0 at the envelope's foot to its Level at the peak. A player who wants a floor adds an offset to the modulator's output.
- An operator at a fixed frequency, not following the note.
- A feedback knob on the FM operator (its rule 5).
- Drum voice: a choice of drum by name (kick, snare, hat) on one control. The recipes are settings and slot swaps.
- Drum voice: a sample as the exciter. A sample reader fills the Sound source role, but no built-in ships audio.
- A Spread knob on the Endless glissando for the octaves it covers: it has eight partials an octave apart (its rule 1).
- A Wave select on the Cross-modulated pair (its rule 6), and outputs for A and B on their own: the pair has one Out.

## Sources

- J. M. Chowning, "The Synthesis of Complex Audio Spectra by Means of Frequency Modulation", *Journal of the Audio Engineering Society* 21(7), 1973, pp. 526–534: the spectrum as Bessel functions of the index (eq. 1, Fig. 2), the dynamic index (Fig. 10), and the brass, bell, drum, and wood drum parameters (pp. 532–533).
- K. Karplus and A. Strong, "Digital Synthesis of Plucked-String Timbres", *Computer Music Journal* 7(2), 1983: noise into a delay loop of one period with an averaging low-pass.
- D. A. Jaffe and J. O. Smith, "Extensions of the Karplus-Strong Plucked-String Algorithm", *Computer Music Journal* 7(2), 1983: the pick-position comb, the dynamics filter, and how decay changes with pitch.
- J. O. Smith, *Physical Audio Signal Processing*, W3K, 2010, "The Karplus-Strong Algorithm" and "Bowed strings" (the latter only to say what is out of scope).
- R. N. Shepard, "Circularity in Judgments of Relative Pitch", *Journal of the Acoustical Society of America* 36(12), 1964: partials an octave apart under a fixed bell over log frequency.
- J.-C. Risset, "Pitch Control and Pitch Paradoxes Demonstrated with Computer-Synthesized Sounds", *JASA* 46(1A), 1969: the continuous glide.
- The Cross-modulated pair is otherwise our own derivation from the modules it uses, as [#1006](https://github.com/brylie/LoomDSP/issues/1006) asks; the ring product is the product-to-sum identity.
