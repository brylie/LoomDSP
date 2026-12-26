# Filters Specification

Eight filter modules that build on the filters of M1 and M2: the Slope Filter (`MT-FILTER-04`), the Comb Filter (`MT-FILTER-05`), the Low-Pass Gate (`MT-FILTER-06`), Formant (`MT-FILTER-08`), the Filter Bank (`MT-FILTER-09`), the Quarter-Cycle Pair (`MT-FILTER-10`), the Biquad (`MT-FILTER-11`), and the All-Pass Stage (`MT-FILTER-12`).

- **Status:** Agreed, M3 (navigator, 2026-12-08). The answers to the review's questions are under [Decisions](#decisions).
- **Requirements:** FR-LIB-03 (filters), FR-LIB-15 (comb, all-pass, and resonator filters). The Low-Pass Gate, Formant, the Quarter-Cycle Pair, and the Biquad are new catalogue entries.
- **Background:** [Filters near half the sample rate](../learn/filters-near-half-the-sample-rate.md). [Poles, zeros, and the biquad](../learn/poles-and-zeros.md). [Formants](../learn/formants.md).
- **Prior art:** analogue synthesizer filters, the low-pass gates of West Coast synthesis, vocoders' filter banks, and frequency shifters, and the formant filters of speech synthesis, named only to explain an idea. Each module is designed from its purpose and the sources under [Sources](#sources).
- **Code:** the algorithms are in `kudelma_dsp::filter` (`crates/kudelma-dsp/src/filter/`): `butterworth.rs` (the Slope Filter's sections), `comb.rs`, `hilbert.rs`, and `biquad.rs`. Formant's peaks are `kudelma_dsp::filter::eq`'s matched bell, the EQ's own section. The all-pass outputs are methods on the existing `svf::Outputs` and `one_pole::Outputs`. The modules are in `crates/kudelma-modules/src/filter/`, one file each. The fade between two settings that several modules share is `crates/kudelma-modules/src/fade.rs`.

## Goal

> I want a steeper low-pass than the Multimode Filter, so I add a Slope Filter at 48 dB per octave. A Comb Filter tuned to the note turns noise into a plucked string. A Low-Pass Gate struck by a trigger gives a woody, decaying pluck. Four All-Pass Stages and an LFO make a phaser. A Filter Bank tuned to the patch scale makes a drone ring in key. Formant gives a saw the colour of an "ah", and an LFO on its centre makes it say "wah". The Quarter-Cycle Pair and two sines shift a guitar by 7 Hz. And when I read a filter recipe in a book, I type its five numbers into a Biquad.

## Rules for all seven

1. **Every filter is a bilinear transform with pre-warping** (Zavalishin, the trapezoidal integrator and the Multimode Filter, as `svf.rs` cites), except the Comb Filter and the Biquad, whose structures are their definitions. So each filter is stable while its frequency moves at audio rate, and its tuned frequency lands where the knob says.
2. **Frequencies are clamped to 5 Hz and to `0.45 × f_s`**, as Ladder and Crossover are, and a NaN frequency reads 1 kHz for that frame, as the Multimode Filter does. *Why 0.45:* above it the warped prototype climbs steeply and a small cutoff change moves the response a lot ([Filters near half the sample rate](../learn/filters-near-half-the-sample-rate.md)).
3. **A frequency's jack adds pitch, 0.1 per octave**, so `f = knob × 2^(10 × jack)`, as the Multimode Filter's `cutoff` input does.
4. **Mono code, stereo by copies.** Audio inputs are `Channels::PerChannel`, and every other input is `Channels::Downmix`. Each copy has its own state.
5. **Non-finite input is replaced by 0 for that frame,** and a non-finite value that reaches a filter's state clears that state, as `tests/non_finite.rs` asks. The Quarter-Cycle Pair and the Filter Bank (and the Diffuser, [delay, rule 12](delay.md#rules)) extend the shared input guard (`kudelma_dsp::guard`, which holds a finite input at 300 dB) for their long-ringing linear filters: they hold their audio input to ±1000 (+60 dB), far above any real signal. The hold is inside the module, so the cable is untouched and is never clipped (ADR-0007), as for the overflow rule ([ADR-0037](../adr/0037-finite-inputs-hold-at-the-largest-finite-value.md)). *Why:* their lowest poles and resonant bands ring for seconds, so a peak at 300 dB would still be huge long after the input returns to normal. Below the limit they are exactly linear. The Quarter-Cycle Pair's ring at +60 dB still outlasts the huge-input check's settling time, so that check names it as an exception that stays bounded (`tests/extreme.rs`).
6. **Silence in, silence out:** zeros in give exact zeros out from `new` and from `reset`, for every module. After the input stops, a filter's ring decays, and a state below 1e-20 is set to 0, so it reaches exact zeros and never runs on subnormal numbers. The ring decays once the filter's settings hold still. A Biquad whose Back jacks keep swapping coefficients that grow its sums (rule 47) is driven, not silent: from a zero state it stays at 0, but a ringing state grows to the state limit and stays there until the swapping stops, and the output safety stage (ADR-0019) handles that level. The Multimode Filter and one-pole sections do this with their `flush` method, called once per sample after `tick`; a Multimode Filter's two values are cleared together, once both are below 1e-20, because clearing one alone leaves the other to fall far more slowly.
7. **A change of a choice parameter** (a response, a slope, a tuning, a form, an order) crossfades over 10 ms between the old and the new filter, with both running, through the shared `fade.rs`, as the Wave Shaper and Drive do. The incoming filter starts from rest, except in the Low-Pass Gate, whose one filter runs in every mode (rule 21). The Comb Filter and the Low-Pass Gate use `kudelma_dsp::blend::MemberFade` directly, because a comb's line is not `Copy` and the gate fades between outputs, not between filters. *Why:* a cascade's sections and its state change shape, so a jump would click.
8. **Continuous parameters are smoothed** with `kudelma_rt::Smoothed` over 10 ms and report their glide in `Module::param_glide`. Frequencies are smoothed in octaves, so a sweep sounds even.
9. **State is handed over on a swap** with `Module::copy_state_from` (ADR-0022), and block size never changes the output.
10. **Help text, value text, and the panel** follow [port and parameter text](port-and-parameter-text.md). The parameter names, saved units, and jack rules follow the naming decision of the module audit (PR B).

## Slope Filter (MT-FILTER-04)

`core.filter.slope`, name "Slope Filter", category Filter. Description: "A low-pass, high-pass, or all-pass filter with a steepness from 6 to 48 dB per octave and no resonance peak." Fills the [Filter role](../modules/core.role.filter.md).

| Port or parameter | Label | Range | Default | Notes |
|---|---|---|---|---|
| `in` (input) | In | audio | 0 | The audio to filter. |
| `cutoff` (input) | Cutoff | pitch | 0 | Adds pitch to the cutoff, 0.1 per octave. |
| `pitch`, `key_track`, `key_track_amount` | | | | [Key track](#key-track). |
| `out` (output) | Out | audio | | The filtered audio. |
| `response` | Response | Low-pass, High-pass, All-pass | Low-pass | Choice. |
| `slope` | Slope | 6, 12, 18, 24, 36, 48 dB/oct | 24 dB/oct | Choice. How steeply the level falls past the cutoff. The all-pass's phase turns by 90 degrees per 6 dB (help notes). |
| `cutoff` | Cutoff | 20 Hz to 20 kHz | 1 kHz | Logarithmic. |

### Slope Filter rules

11. **The filter is a Butterworth filter of order `N = slope / 6`** (Smith, *Introduction to Digital Filters*, "Butterworth Lowpass Design" and "Butterworth Lowpass Poles and Zeros"): maximally flat in the pass band, 3 dB down at the cutoff in every slope, and with no peak.
    - It is a chain of `floor(N / 2)` second-order sections and, when `N` is odd, one first-order section, all at the same pre-warped cutoff. Section `i` of `N / 2` has damping `k_i = 2 sin((2i - 1) π / (2N))`, the pole angles of the analogue Butterworth prototype.
    - Each second-order section is a `svf::Svf`, and the first-order section is a `one_pole::OnePole` (Zavalishin, as `one_pole.rs` and `svf.rs` cite). Low-pass takes each section's low output, high-pass its high output, and all-pass its all-pass output, chained.
    - The sections are ordered from the highest damping to the lowest, so the section with a peak comes last. *Why:* the level inside the chain then never rises far above the output's, which keeps the state small and easy to check.
12. **The all-pass output of a section** is `x - 2 k × band` for the Multimode Filter and `low - high` for the one-pole. Both are the bilinear transform of the analogue all-pass with the same poles. They have a magnitude of exactly 1, and at the cutoff the chain's phase is `-N × 90°`.
13. **No resonance.** The response is fixed at Butterworth. *Why:* the Multimode Filter and the Ladder are the resonant filters; this one is the clean, steep one. A blend of its stages to give other response shapes is out of scope, as the catalogue marks it proposed.
14. **Face:** the [Response curve](module-faces.md), 13 × 6 units, from `butterworth::magnitude_db`: the response at the chosen slope, 3 dB down at Cutoff, and flat at 0 dB for the all-pass, which changes only the phase. One handle, Cutoff, sits on the line and moves along x. Slope has no handle: a height that jumps between six steps would not glide as every handle does. The module publishes `cutoff`, the cutoff it uses now after its input and assignments, and [the band](module-faces.md#the-band) reads it. **Spoken line:** "Slope Filter, low-pass, 24 dB per octave. Cutoff 1000 Hz." The all-pass has no slope to name, and its picture is a flat line, so its words say what it does: "Slope Filter, all-pass. Level unchanged, phase turned 360 degrees at the cutoff. Cutoff 1000 Hz.", 90 degrees for each 6 dB of Slope.

## Comb Filter (MT-FILTER-05)

`core.filter.comb`, name "Comb Filter", category Filter. Description: "A short tuned delay that boosts or cuts a series of harmonics. With feedback near 1 it rings like a string."

| Port or parameter | Label | Range | Default | Notes |
|---|---|---|---|---|
| `in` (input) | In | audio | 0 | |
| `frequency` (input) | Frequency | pitch | 0 | Adds pitch, 0.1 per octave. A note's pitch here tunes the comb to the note. |
| `feedback` (input) | Feedback | modulation | 0 | Adds to Feedback as a share (ADR-0076): +0.1 adds 10 points. Peaks only. The [String model](sound-source-built-ins.md#string-model-mt-src-10) drives it and its makeup gain from one value. |
| `out` (output) | Out | audio | | |
| `form` | Form | Peaks, Notches | Peaks | Choice. |
| `frequency` | Frequency | 20 Hz to 5 kHz | 261.63 Hz, middle C to within 0.03 cents | Logarithmic. The fundamental of the harmonic series. *Why middle C:* pitch 0 is middle C everywhere else, so a new comb is in tune with a new oscillator. |
| `feedback` | Feedback | -1 to 1 | 0.9 | Shown in Peaks. Shown as a percent. The loop's own gain, held to ±0.99 inside the loop (rule 19). |
| `depth` | Depth | 0 to 1 | 1 | Shown in Notches. Shown as a percent. How deep the notches are; at 1 they reach silence. |
| `damping` | Damping | 0 to 1 | 0 | Shown as a percent. Darkens the delayed path, so high harmonics fade first. |

### Comb Filter rules

15. **Peaks is the feedback comb** `y[n] = c × x[n] + g × D(y)[n - M]` and **Notches is the feedforward comb** `y[n] = c × (x[n] + g × D(x)[n - M])` (Smith, *Physical Audio Signal Processing*, "Feedforward Comb Filters" and "Feedback Comb Filters"). `M = f_s / f` samples, `g` is Feedback or Depth, and `D` is the damping filter.
    - In Peaks, a positive `g` puts the peaks at every harmonic of `f`, and a negative `g` puts them at the odd harmonics of `f / 2`: a hollow tone an octave below.
    - In Notches, the notches are at the odd harmonics of `f / 2`, between the harmonics of `f`, which pass.
16. **The level is normalised so a peak is at 0 dB:** `c = 1 - |g|` in Peaks and `c = 1 / (1 + |g|)` in Notches. *Why:* the feedback comb's peaks reach `1 / (1 - |g|)`, which is +40 dB at 0.99. Without it, turning Feedback up would mostly make the module louder.
17. **The delay reads between samples** with `DelayLine` and `Interpolation::Lagrange6`, so a fractional `M` tunes the comb exactly. The line holds `f_s / 20 Hz` samples plus the reader's margin, allocated in `new`. The reader needs at least three samples of delay, so the tuned frequency, after the jack, is held to at most `f_s / 3` (16 kHz at 48 kHz). Near `f_s / 3` the damping filter's compensation runs out of line delay, so Damping pulls the tuning flat there, about -130 cents at Damping 1. The knob stops at 5 kHz, where a comb's first few harmonics still sound as a pitch.
18. **Damping is a one-pole low-pass** on the delayed path, `D(z) = (1 - p) / (1 - p z⁻¹)` with the pole `p = 0.9 × damping`. At 0 it is exactly the identity, so the comb is undamped; at 1 the top octaves fade within a few periods. Its gain at DC is 1. Its phase delay at the comb's lowest peak or notch (`f`, or `f / 2` where the series sits on the odd harmonics of `f / 2`) is subtracted from the line's delay, so the loop's whole delay there is exactly `f_s / f` and the comb stays in tune as it darkens. The higher harmonics drift a little sharp, as a real string's do with damping. From first principles. With Damping and Feedback near 1, it is the plucked-string model's loop.
19. **Bound:** in Peaks the magnitude never passes 1 at any frequency, so the output is never louder than the input's peak level by more than the transient of a change. Feedback is saved -1 to 1, a share with a sign (naming rule 1), and held to ±0.99 inside the loop, so the loop always decays. Between 0.99 and 1 the knob changes nothing. What Peaks writes to its line passes the Delay's soft limit (`echo::bend`), exact up to 4 (+12 dBFS) and never past 8, so a huge input rings down from a normal level instead of holding the guard's limit (rule 5). The output itself is not limited, and a normal input never reaches the knee, so below it the comb is exactly linear.
20. **Face:** the [Response curve](module-faces.md), 13 × 6 units, from `comb::magnitude_db`, drawn as [a curve with many teeth](module-faces.md#a-curve-with-many-teeth): `comb::turns` gives the place of every peak and every floor, so no tooth is missed and none is drawn that is not there. The highest peak is at 0 dB (rule 16), and at Feedback 90% with no damping the floor between two peaks is at -25.6 dB. One handle: Frequency along x, and Feedback up and down in Peaks, from -100% at the bottom to 100% at the top, or Depth in Notches. It stays at Frequency when Feedback is negative, so the first tooth, at half the frequency, stands an octave to its left and shows the shift. Damping is set from its knob. The module publishes `frequency` and `feedback`, the frequency it is tuned to and the feedback it uses now, after their inputs and assignments, and [the live curve](module-faces.md#the-live-curve) reads them. **Spoken line:** "Comb Filter, peaks at 261.63 Hz. Feedback 90%."

## Low-Pass Gate (MT-FILTER-06)

`core.filter.low-pass-gate`, name "Low-Pass Gate", category Filter. Description: "Closes a low-pass filter and an amplifier together with one control, so a sound gets darker as it gets quieter. Strike it with a trigger for a pluck." Trait Character.

| Port or parameter | Label | Range | Default | Notes |
|---|---|---|---|---|
| `in` (input) | In | audio | 0 | |
| `open` (input) | Open | modulation | 0 | Adds to Open, in shares of 0 to 1. An envelope goes here. |
| `trigger` (input) | Trigger | trigger | 0 | Strikes the gate: it opens at once, then closes over Decay. A short Decay opens it only part way, and darker. |
| `out` (output) | Out | audio | | |
| `mode` | Mode | Both, Filter only, Amplifier only | Both | Choice. |
| `open` | Open | 0 to 1 | 0 | Shown as a percent. 0 is closed and silent in Both. |
| `decay` | Decay | 10 ms to 5 s | 400 ms | Logarithmic. How long a strike takes to fade out almost completely: the output falls to -60 dB. |
| `resonance` | Resonance | 0 to 1 | 0 | As the Multimode Filter's. Shown in Both and Filter only. |

### Low-Pass Gate rules

21. **One control value `c` closes both.** `c = clamp(open + jack + strike, 0, 1)`, then it passes through the **response** of rule 22 to give `r`.
    - The filter is the Multimode Filter's low-pass (12 dB per octave) at `20 Hz × 1000^r`, so `r` of 0 is 20 Hz and 1 is 20 kHz.
    - The amplifier multiplies by `r²`. *Why squared:* at half open the sound is 12 dB down and noticeably darker, the shared fall of loudness and brightness that is the point of the module. With `r` alone, the level falls too slowly against the brightness.
    - Both uses both; Filter only keeps the amplifier at 1; Amplifier only keeps the filter open (bypassed, not at 20 kHz).
    - The filter runs in every mode, so a change of mode crossfades (rule 7) between outputs of one running filter, and none starts from rest.
22. **The response** is a one-pole follower with a rise time constant of 1 ms and a fall time constant of 30 ms. *Why:* the slow fall is the soft, natural close of an optically coupled gate (a lamp and a light-dependent resistor), and the fast rise keeps a strike's attack. It is also what keeps a stepped control from clicking. The rise and fall are fixed, and Decay sets the strike's own fall.
23. **A strike** is a rising edge on `trigger`, found by `kudelma_core`'s `EdgeDetector`. It sets the strike value to 1, which then falls exponentially to -30 dB (`10^-1.5`) over Decay. The amplifier squares the control, so the output falls to -60 dB over Decay. A new strike sets it to 1 again. So with Open at 0 and nothing in `open`, a trigger gives a pluck.
    - The follower's fixed rise and fall act on the strike too. Below a Decay of about 0.3 s a strike lasts longer than Decay (about 1.2 times at 0.2 s, 1.5 times at 0.1 s), and at the shortest decays the 30 ms close sets the length. The 1 ms rise cannot catch a strike that falls so fast, so a short strike opens the gate only part way, and darker.
24. **Silence and closing:** in Both and Amplifier only, `c` of 0 settled gives exact zeros. A closed gate passes nothing.
25. **Face:** none yet; it takes the Time trace, with the control under the audio. **Spoken line:** "Low-Pass Gate, both, closed. Decay 0.4 s." With Open above 0: "Low-Pass Gate, both, 40% open."

## All-Pass Stage (MT-FILTER-12)

`core.filter.all-pass-stage`, name "All-Pass Stage", category Filter. Description: "Passes every frequency at the same level and shifts their phase around a chosen frequency, which pitch can move. Chain several and mix with the dry signal for a phaser." It is not the Diffuser (`core.fx.diffuser`), which is a delay with feedback for reverbs; the help pages of both link each other.

| Port or parameter | Label | Range | Default | Notes |
|---|---|---|---|---|
| `in` (input) | In | audio | 0 | |
| `frequency` (input) | Frequency | pitch | 0 | Adds pitch, 0.1 per octave. An LFO here sweeps a phaser. |
| `out` (output) | Out | audio | | |
| `order` | Order | First, Second | First | Choice. |
| `frequency` | Frequency | 20 Hz to 20 kHz | 1 kHz | Logarithmic. Where the phase shift is half its total: 90 degrees in First, 180 in Second. |
| `resonance` | Resonance | 0 to 1 | 0.2 | As the Multimode Filter's. Shown in Second. Narrows the frequency range over which the phase turns. |

### All-Pass Stage rules

26. **First** is the first-order all-pass of a `one_pole::OnePole`, `low - high`; **Second** is the second-order all-pass of an `svf::Svf`, `x - 2 k × band` (rule 12). Their magnitude is exactly 1, and their phases are `-2 atan(w)` and `-2 atan2(k w, 1 - w²)` of the warped frequency `w` (Zavalishin, as `one_pole.rs` and `svf.rs` cite; Smith, *Introduction to Digital Filters*, "Allpass Filter Sections").
27. **A phaser:** the help page and the example patch chain four stages, sum them with the dry signal at equal level in a Mixer, and move all four Frequency jacks from one LFO. Each First stage then gives one notch per two stages.
28. **Face:** the Response curve on [the phase axis](module-faces.md#the-phase-axis): the stage's phase, worked out from the filter's own formula, with a handle for Frequency (x) that lies on the line, half way through the turn. Its level is the same at every frequency, so a level curve would say nothing. The axis is a whole cycle in both orders, so First is seen to turn half as far as Second. Resonance is the steepness of the line, and is on its knob. **Spoken line:** "All-Pass Stage, first order. Frequency 1000 Hz." Second adds the resonance: "All-Pass Stage, second order. Frequency 1000 Hz, resonance 0.2."

## Filter Bank (MT-FILTER-09)

`core.filter.bank`, name "Filter Bank", category Filter. Description: "Many band-pass filters in parallel, spaced evenly, on a harmonic series, or on the notes of the patch scale. With high resonance it rings as a bank of resonators."

| Port or parameter | Label | Range | Default | Notes |
|---|---|---|---|---|
| `in` (input) | In | audio | 0 | |
| `frequency` (input) | Frequency | pitch | 0 | Adds pitch to the whole bank, 0.1 per octave. |
| `out` (output) | Out | audio | | |
| `tuning` | Tuning | Spaced, Harmonic, Scale | Spaced | Choice. |
| `frequency` | Frequency | 20 Hz to 5 kHz | 110 Hz | Logarithmic. The lowest band. |
| `spacing` | Spacing | 0.05 to 2 oct | 0.5 oct | Shown in Spaced. The distance between neighbouring bands. A share of an octave, so it is not held to whole octaves as a transposition is: the registry's whole-octave check names it as its exception. |
| `bands` | Bands | 1 to 16 | 8 | Whole numbers. |
| `resonance` | Resonance | 0 to 1 | 0.3 | Q from 1 to 500, logarithmic. |

Display: `frequency`, the frequency used now (Hz), after the input and assignments. In Scale it is the frequency the scale is read from, not the first band. The face's live curve reads it.

### Filter Bank rules

35. **Band `i`** (from 0) is at `f × 2^(i × spacing)` in Spaced, `f × (i + 1)` in Harmonic, and in Scale at scale step `i` counted upward from the step of `f`, by the one rule for [counting scale steps](scale-and-tuning.md#following-the-scale): step 0 is the scale note at or below `f`, and a frequency set on a note counts that note: a frequency up to 0.01 cent below a note counts as on it, because the stored pitch may round below the note by an `f32` step, about 4e-4 cent on that path. So the bank is the scale, built upward from the base. It reads the patch scale with `ctx.scale_at`, and follows a change of the scale at the next frame. It has no `scale` setting of its own: it reads no notes and counts from no root of its own, so it follows the patch scale only.
36. **Each band** is the Multimode Filter's band output times `k` (a peak gain of 1), with `k = 1 / Q`. The sum is multiplied by `1 / sqrt(bands)`, so 1 band and 16 bands are about as loud on noise.
37. **A band above `0.45 × f_s` is silent** rather than clamped, so the top bands of a Harmonic bank at a high base do not pile up on one frequency. Its state is cleared, and it fades in over 10 ms if it comes back below.
38. **High resonance:** at Q 500 a band rings for about `Q / (π f)` seconds per neper. A short click into the bank gives a chord of decaying sines. The help page says so, and that the bank is quiet with a click, because a narrow band takes little energy.
39. **Bands** changes count with a 10 ms fade of the bands that come or go; the rest keep running.
40. **Face:** the Response curve, of the whole sum: the bands' outputs added as complex numbers, because bands that overlap add with their phases, times `1 / sqrt(bands)`. The range is −48 to +24 dB, since a close bank adds up above 0 dB. The curve has a point, and the axis a tick, at each band; a band the module silences (rule 37) has neither. Two handles on the curve: Frequency (x), on the lowest band, and in Spaced, Spacing (x), on the highest band in sight when that is not the lowest ([a handle on a distance](module-faces.md#a-handle-on-a-distance)); Resonance is on its knob. In Scale the bands stand on the patch's tuning and the scale in force now, and the picture is drawn again when one of them changes, not when the playhead moves. **Spoken line**, the face's own (`line`): "Filter Bank. 8 bands, spaced half an octave from 110 Hz. Resonance 30%." Harmonic says "on the harmonics of 110 Hz", and Scale "on the scale from 110 Hz".

## Formant (MT-FILTER-08)

`core.filter.formant`, name "Formant", category Filter. Description: "A few resonant peaks spread evenly around a centre frequency, for the coloured, vowel-like body of a voice. The centre input adds pitch: each +0.1 raises every peak one octave."

| Port or parameter | Label | Range | Default | Notes |
|---|---|---|---|---|
| `in` (input) | In | audio | 0 | |
| `centre` (input) | Centre | pitch | 0 | Adds pitch to every peak, 0.1 per octave. |
| `out` (output) | Out | audio | | |
| `centre` | Centre | 100 Hz to 5 kHz | 1.4 kHz | Logarithmic. The middle of the peaks. |
| `spacing` | Spacing | 0.25 to 2 oct | 0.85 oct | The distance between neighbouring peaks. A share of an octave, so the registry's whole-octave check names it as its exception, as for the Filter Bank. |
| `peaks` | Peaks | 1 to 5 | 3 | Whole numbers. A Number. |
| `depth` | Depth | 0 to 24 dB | 12 dB | The gain of every peak. |
| `resonance` | Resonance | 0 to 1 | 0.4 | Q = 20^r, from 1 to 20. |

Display: `centre`, the centre used now (Hz), after the input and assignments. The face's live curve reads it.

The defaults put three peaks at 780 Hz, 1.4 kHz, and 2.5 kHz, close to the first three formants of the vowel in "hod" ("father") in men's voices ([formants](../learn/formants.md)).

### Formant rules

51. **Peak `i`** (from 0) of `n` is at `centre × 2^((i − m) × spacing)`, where `m = (n − 1) / 2`, so the peaks sit evenly in octaves around Centre, which is the middle peak for an odd count and halfway between the two middle peaks for an even one. Frequencies are clamped to 5 Hz and `0.45 × f_s` (rule 2), and a NaN Centre reads the default. Centre itself, after its input, is held within 8 octaves past those two limits, so an extreme centre input keeps it finite and above 0. No peak is more than 8 octaves from Centre, so at that point every peak is already at its limit and the hold moves none.
52. **Each peak is a bell,** the matched peaking section of the EQ (`kudelma_dsp::filter::eq::Shape::Bell`, after Vicanek), with gain Depth and Q from Resonance. The peaks run in series. *Departure:* the formant filters of speech synthesis use all-pole resonators, whose skirts fall away and so tilt the sound. Bells pass the rest of the spectrum at 0 dB, so Depth 0 is an exact bypass and the module colours any sound without darkening it.
53. **The level is trimmed** so the top of the summed response is 0 dB: the output is multiplied by the inverse of the highest point of the analogue response of the peaks that sound. The top is found near each peak and each midpoint between neighbours, by one parabola step through three points an eighth of the gap each side (at least 0.01 oct). The search misses the true top by under 0.08 dB over every count, spacing, depth, and Q. So the loudest frequency comes out no louder than it went in, and Depth shapes the sound without making it louder. *Why:* close peaks add up (five peaks at 24 dB a quarter octave apart reach about +92 dB at Resonance 0), and a trim keeps the module safe to sweep.
54. **The trim follows the gliding values.** It is computed again when the place relative to Centre of a peak that sounds, a peak's gain, or Q changes, and is cached otherwise. A peak at gain 0 adds nothing to the sum, so its place does not count. A peak inside the range uses its ideal offset in octaves, so a moving Centre or a centre input does not recompute the trim; a sounding peak held at 5 Hz or `0.45 × f_s` uses its real place. The trim needs no smoothing of its own, because every value it reads already glides (rule 8). The trim is 1 exactly when every gain is 0.
55. **Peaks changes count without a step.** The offset `m` glides over 10 ms to its new value, so the peaks that stay slide to their new places, and a peak that comes or goes fades its gain in or out over 10 ms. A section whose fade reaches 0 is reset at that frame, so a peak that comes back starts from rest, and the output does not depend on the block size.
56. **A peak at or above `0.45 × f_s`** fades its gain to 0 dB over 10 ms rather than piling onto the limit, and fades back in when it comes below. So a high Centre with wide Spacing has fewer peaks than its count.
57. **A fast sweep does not click.** Spacing or Resonance swept from end to end and back in 50 ms on a sine moves no sample further than 1.2 times a sine of the local level can, and the level swells by less than 3 dB. *Why a swell:* a narrow peak widened fast lets out the energy it stored.
58. **Face:** the Response curve, from the sum of the matched bells' gains plus the trim, on the shared 20 Hz to 20 kHz axis and a 30 dB range, from −27 to +3 dB. One handle, Centre (x) and Resonance (y); its x sits at Centre, which is between the two middle peaks for an even count. The readouts are Centre and Resonance, from the handle. The face's curve adds a point at each peak (`peaks`), so a narrow peak is drawn at its true height, and a tick under each peak inside the axis, which stays at Depth 0. A peak below 20 Hz or above 20 kHz has no tick. The band shows the reach of the centre input, from the `centre` display.
59. **Spoken line**, the face's own (`line`): "Formant. 3 peaks: 780 Hz, 1.4 kHz, 2.5 kHz. Depth 12 dB, resonance 0.40." Frequencies are given to two figures. When a peak is left out because it is at or above `0.45 × f_s` (rule 56), the line says how many of the count sound: "4 of 5 peaks: ...", so the words do not disagree with the Peaks control. At Depth 0: "Formant. Depth 0 dB: the sound passes unchanged. Resonance 0.40." The line reads the peaks at 48 kHz, because a panel's read carries no sample rate; only a peak near the top of the range can differ.
60. **Stereo** by copies, rule 4; Formant has no choice parameter, so rule 7 does not apply.

## Quarter-Cycle Pair (MT-FILTER-10)

`core.filter.quarter-cycle-pair`, name "Quarter-Cycle Pair", category Filter. Description: "Splits a signal into two outputs with the same level and a phase 90 degrees apart, for frequency shifting and for an envelope that does not ripple." Trait Quality.

| Port or parameter | Label | Range | Default | Notes |
|---|---|---|---|---|
| `in` (input) | In | audio | 0 | |
| `out0` (output) | 0° | audio | | The input, with its phase moved. |
| `out90` (output) | 90° | audio | | The same, 90 degrees behind the 0° output at every frequency in the band. |
| `envelope` (output) | Envelope | modulation, 0 to 1 | | `sqrt(real² + imaginary²)`: the input's amplitude, without the ripple of a rectifier. Never negative. |

No parameters.

### Quarter-Cycle Pair rules

41. **Two chains of first-order all-pass sections in parallel,** seven in each, whose phase responses differ by 90 degrees over the band (Gold, Oppenheim, and Rader 1969; Oppenheim and Schafer, chapter 12). Each section is `y = a (x - y[n-1]) + x[n-1]`, so both outputs have a magnitude of exactly 1 at every frequency.
42. **The design:** the 14 coefficients are fixed digital constants, the same at every sample rate. They minimise the largest error of the phase difference over the band from `1.04e-4 × f_s` to `0.45 × f_s`, an equiripple fit: 20 Hz to 86 kHz at 192 kHz, and 4.6 Hz to 19.8 kHz at 44.1 kHz. So the band covers 20 Hz to `0.45 × f_s` at every sample rate up to 192 kHz. The coefficients are computed once, by `scripts/hilbert_pair_fit.py`, whose output is the same on every run (a fixed start and no random search), and stored as constants in `hilbert.rs` with the script's command. Over the band, the phase difference is 90 degrees within 0.501 degree (the fit reaches 0.5007), and a test checks it, with both magnitudes flat within 0.01 dB. The fit is equiripple: the error touches ±0.501 degree 15 times across the band. *Why seven sections in each chain:* six reach only ±1.19 degrees, and a frequency shifter's mirror image is about 40 dB down at 1.19 degrees and about 47 dB down at 0.501 degree. *Why fixed digital constants:* a fixed analogue design mapped by the bilinear transform is warped, so its band in Hz would move with the sample rate.
43. **Outside the band** the difference drifts from 90 degrees, and the help page says that a shifter then lets some of the mirror image through.
44. **Neither output is the input delayed:** both have their phase moved. *Why:* that is the price of an all-pass design without latency; a linear-phase FIR would add a delay of many milliseconds to reach 20 Hz.
45. **Face:** none yet; it takes the Time trace, with the two outputs and the envelope. **Spoken line:** "Quarter-Cycle Pair. 90 degrees from 20 Hz up."

## Biquad (MT-FILTER-11)

`core.filter.biquad`, name "Biquad", category Filter. Description: "A general two-pole, two-zero filter set by its five coefficients, for filters you design yourself or read from a book."

| Port or parameter | Label | Range | Default | Notes |
|---|---|---|---|---|
| `in` (input) | In | audio | 0 | |
| `forward0`, `forward1`, `forward2`, `back1`, `back2` (inputs) | Forward 0 ... Back 2 | modulation | 0 | Each adds to its coefficient, in its own unit. |
| `out` (output) | Out | audio | | |
| `forward0`, `forward1`, `forward2` | Forward 0, Forward 1, Forward 2 | -4 to 4 | 1, 0, 0 | `b0`, `b1`, `b2` in the formula (rule 46). The hover text reads "b0 in the formula: how much of the input passes now", and so on. Plain numbers. |
| `back1`, `back2` | Back 1, Back 2 | `back1` -2 to 2, `back2` -1 to 1 | 0, 0 | `a1`, `a2` in the formula, with the books' sign: they are subtracted (rule 46). The hover text reads "a1 in the formula, subtracted: …". |

The defaults pass the input unchanged. The hover text names each knob's symbol in the formula, so a reader can match it to a recipe.

### Biquad rules

46. **The filter is** `y[n] = b0 x[n] + b1 x[n-1] + b2 x[n-2] - a1 y[n-1] - a2 y[n-2]`, with `a0 = 1`, where `b0` to `b2` are Forward 0 to Forward 2 and `a1`, `a2` are Back 1 and Back 2. The back terms are subtracted, so a recipe's `a1` and `a2` go in as they are, as the [Audio EQ Cookbook](https://www.w3.org/TR/audio-eq-cookbook/) writes it after dividing by `a0`. It runs in transposed direct form II with state in `f64` (Smith, *Introduction to Digital Filters*, "Transposed Direct-Forms"). *Why `f64`:* a low cutoff puts the poles near 1, where `f32` state loses most of its precision.
47. **Stability is kept, not assumed.** Each frame both poles are held within radius `R = 0.9999`. The poles of `z² + a1 z + a2` lie strictly inside the unit circle exactly when `|a2| < 1` and `|a1| < 1 + a2`, the stability triangle, found from the two roots; Smith, "Stability Revisited", states the criterion it comes from, every pole strictly inside the circle. Writing `z = R w` scales the triangle to radius `R`, so `a2` is clamped to `±R²` and then `|a1|` to `R + a2 / R`. A pair already within `R` is left alone, so a low cutoff, whose poles lie near 1, is never moved: every cookbook low-pass from 20 Hz at Q 2 is untouched up to 192 kHz. A resonance that would ring longer than about 10,000 samples (0.2 s at 48 kHz) is held. The inspector says "Held stable" while a clamp is active. *What the player hears:* the poles stop at radius `R`, so instead of growing without limit the filter rings or swells with a decay of about 10,000 samples. A pair held near 0 Hz or `f_s / 2` becomes a double pole there, with a gain of up to `(|b0| + |b1| + |b2|) / (1 - R)²`, about 10⁸ times: a slow, very loud swell that the output safety stage catches. *Why:* an unstable setting would grow without limit, and the coefficients come from a patch. Both sums of the filter are also held within ±10³⁰: coefficients that change every frame can grow them even when each set is stable alone, as Back 1 at 1.8 and -1.8 with Back 2 at 0.81 do, about 2.17 times a frame. With the coefficients held still from the start, or since the sums were last within that bound, a sum stays under about 1.2 × 10²⁴ (the gain above times the input guard's 10¹⁵), so the limit never acts then, and the output stays finite. A sum that swapping has already driven toward the limit is not reset when the coefficients stop changing: it decays from there at the held set's pole radius. *Why a radius and not a margin on the triangle's sides:* `0.9999 × (1 + a2)` held every recipe below about `0.00225 × f_s` (108 Hz at 48 kHz), whatever its Q.
48. **The coefficients do not follow the sample rate.** The same five numbers give a different cutoff at 44.1 kHz than at 48 kHz. The help page says so, and links to the cookbook's low-pass recipe in [the explainer](../learn/poles-and-zeros.md#why-the-numbers-ignore-the-sample-rate) as the way to compute them for a sample rate.
49. **Coefficients are smoothed** over 10 ms only when a knob moves; a jack is not smoothed, so a patch can change them at audio rate. Each coefficient is its knob plus its jack, held to the knob's range: Forward 0 to Forward 2 at ±4, Back 1 at ±2, and Back 2 at ±1, before the clamp of rule 47.
50. **Face:** none yet; it takes the Response curve, from `biquad::magnitude_db`. **Spoken line:** "Biquad, low-pass shape, poles at radius 0.95." The shape word comes from the response at 0, `f_s / 4`, and `f_s / 2`: low-pass, high-pass, band-pass, notch, all-pass, or other.

## Key track

**Status:** Agreed (Brylie asked for a button that toggles it, 2026-12-25; the module designer's draft, 2026-12-25). Code: `crates/kudelma-modules/src/filter/key_track.rs`, `crates/kudelma-app/src/key_track.rs`.

> I play a bass line into a Ladder, and the high notes sound dull. I press Key track. The filter opens as the note rises, and every note keeps the same tone.

The Multimode Filter, Ladder, Gentle Filter, and Slope Filter each have it:

| Port or parameter | Label | Range | Default | Notes |
|---|---|---|---|---|
| `pitch` (input) | Pitch | pitch | 0 | The note the cutoff follows while Key track is on. 0 is middle C. |
| `key_track` | Key track | Off, On | Off | A switch on the tile. |
| `key_track_amount` | Key track amount | 0 to 200% | 100% | In the inspector only. At 100% the cutoff moves one octave for each octave of the note. |

1. **The sum, in octaves,** is `knob + cutoff jack / 0.1 + on × amount × pitch / 0.1`, clamped as every filter frequency is ([rule 2](#rules-for-all-seven)). It is the value the filter publishes as its `cutoff`. The centre is middle C: there the cutoff is what the knob says.
2. **With the switch off, or with nothing in Pitch, the sound is bit for bit the same** as without Key track (ADR-0043). A press of the switch and a change of the amount glide over 10 ms.
3. **Each voice follows its own note.** Pitch is `Channels::Downmix`, as Cutoff is.
4. **Turning it on with nothing in Pitch finds the note and patches it.** The app follows the cable in In upstream, through the audio inputs of the modules on the way, to the first module whose own Pitch input has a cable, and connects that same source to the filter's Pitch. The cable and the switch are one undo step. The status bar says "Key track follows MIDI Note: Pitch." *Why a cable:* a module does not know its voice's note, and a cable can be seen and moved.
5. **With no single note the switch stays off** and no cable is made. That is when no path has a note, or when two paths have notes that differ. The status bar says "No note found: patch a pitch into Pitch." *Why:* the switch never stands on doing nothing, and never guesses between two notes.
6. **In a sub-patch,** a path that reaches the sub-patch's own inputs takes the sub-patch's own Pitch input as its note, when that has a cable outside.
7. **A note with more voices than the sound is no note.** After a mix of the voices the sound is one signal, and a note with four voices would run the filter four times on the whole mix, four times as loud.
8. **A pitch cable already in Cutoff moves to Pitch** when the switch goes on, if it comes from a pitch output. It is one undo step, and at 100% the sound is the same.
9. **Patching Pitch by hand turns the switch on,** in the same undo step.
10. **Turning it off keeps the cable,** so off and on compare the two sounds. Turning it on again uses that cable, with no search.
11. **Only a press searches.** A MIDI control or an assignment that turns the switch does not patch a cable.
12. **The face** counts a note as it counts a cable in Cutoff: while Key track is on and Pitch has a cable, [the live curve](module-faces.md#the-live-curve) shows the cutoff in use, and with reduced motion [the band](module-faces.md#the-band) does. The handle stays at the knob. Voice 1 only.
13. **A screen reader** hears a switch named "Key track", on or off, and what it follows while it is on: "follows MIDI Note: Pitch".

**On the panel** Key track is in Cutoff's row, just after Cutoff, and after Resonance where there is one. The Ladder's Drive is beside Slope, so the rule is the same on all four.

The Comb Filter and the Filter Bank have no Key track: their Frequency inputs already take a note. The Low-Pass Gate has none, as Open sets the loudness too, nor Formant, whose peaks stay still while the note moves, nor the Biquad, which has no cutoff.

## Panels

Each panel is sized from its sibling and drawn in a module sheet before review. All controls are knobs, and choices are select lists, as on the Multimode Filter and the Wave Shaper.

| Module | Sibling | Widgets |
|---|---|---|
| Slope Filter | Multimode Filter | Face; Response and Slope selects; Cutoff knob; Key track switch |
| Comb Filter | Multimode Filter | Face; Form select; Frequency, Feedback or Depth, Damping knobs |
| Low-Pass Gate | Amplifier | Mode select; Open, Decay, Resonance knobs |
| All-Pass Stage | Gentle Filter | Order select; Frequency and Resonance knobs |
| Formant | Multimode Filter | the Response curve face, 12 wide; Peaks number; Centre, Spacing, Depth, Resonance knobs in one row |
| Filter Bank | EQ | Tuning select; Frequency, Spacing, Resonance knobs; Bands number |
| Quarter-Cycle Pair | Multiply | no controls; the ports only |
| Biquad | EQ | five knobs in one row |

## Help pages and explainers

- A help page per module, generated, with notes and an example patch below the marker: a string from noise (Comb), a struck pluck (Low-Pass Gate), a four-stage phaser (All-Pass Stage), a saw that sings "ah" with an LFO on its centre (Formant), a drone ringing in the scale (Filter Bank), a frequency shifter (Quarter-Cycle Pair), and a low-pass from the cookbook (Biquad).
- **Explainer, "Formants"** (`docs/learn/formants.md`): why a vowel keeps its colour on every note, the source and the filter, and a table of average formants derived from Hillenbrand et al. (1995), with how it was derived.
- **Explainer, "Poles, zeros, and the biquad"** (`docs/learn/poles-and-zeros.md`): what the five numbers do, the stability triangle, and why the cutoff moves with the sample rate.

## Decisions

The navigator's rulings on the review questions, 2026-12-08.

| Question | Decision |
|---|---|
| Comb Filter controls | Feedback in Peaks (a share with a sign, -1 to 1) and Depth in Notches (a share, 0 to 1), each shown by Form. |
| Low-Pass Gate's Open | Default 0, closed. |
| Low-Pass Gate's modes | Both, Filter only, Amplifier only. |
| Filter Bank level | `1 / sqrt(bands)`. |
| Hilbert outputs | 0° and 90°, with an Envelope output. |
| Biquad names | `forward0` to `forward2`, `back1`, `back2`, with the books' symbols in the help text and the books' sign (rule 46). |
| Faces | No new face work: every module is "none yet" with the archetype it takes. |
| Filter Bank and the scale | Scale builds the scale's steps upward from the base, and follows the patch scale only. |
| Shared fade | `distort/fade.rs` becomes `fade.rs`, moved with the reference renders bit-identical. |
| Formant controls | Centre, Spacing, Peaks, Depth, Resonance: evenly spaced bells, not a vowel morph. The vowels are recipes on the help page (navigator, 2026-12-14). |
| Formant level | The trim to 0 dB at the top of the response (rule 53). |
| Formant face | The Response curve with a point at each peak, and its own spoken line; the design board's layout (2026-12-14). |

## Out of scope

- A blend of the Slope Filter's stages for other shapes (the catalogue's proposal).
- Resonance on the Slope Filter: the Multimode Filter and the Ladder are the resonant filters.
- A vowel morph, a vowel table, or a per-peak control on Formant: even spacing gives a vowel-like colour, and a patch of EQ bells sets formants one by one.
- A frequency shifter module: a patch builds it from the Quarter-Cycle Pair, a sine pair, and math, and the help page shows how.
- A stereo spread of the Filter Bank's bands.
- Oversampling (the Quality trait), which waits for #538.

## Acceptance criteria

- [x] Slope Filter: each slope is 3.01 dB down at the cutoff within 0.01 dB, and matches `butterworth::magnitude_db` (the analogue Butterworth `1 / sqrt(1 + w^(2N))` at the warped frequency `w`) within 0.05 dB from 20 Hz to `0.45 f_s`, at 44.1 and 48 kHz and cutoffs from 100 Hz to 5 kHz. The all-pass is flat within 0.01 dB, and its phase at the cutoff is `-N × 90°` within 0.5 degree. (unit test, kudelma-dsp)
- [x] Comb Filter: in Peaks with positive Feedback, from 55 Hz to 2 kHz, the lowest peak is at `f` within 1 cent with Damping 0 and 0.5, and the harmonics below `0.25 f_s` are within 1 cent of `h f` with Damping 0, and the largest peak is 0 dB within 0.1 dB; in Notches at Depth 1, the notches are at the odd harmonics of `f / 2` and reach -60 dB or less. (unit test)
- [x] Slope Filter's and Comb Filter's faces: the drawn level is within 0.2 dB of a tone through the running module where it is above -40 dB, in each response and form, with Feedback above and below 0. (integration test, kudelma-modules)
- [x] Comb Filter's face: `comb::turns` names every peak and floor, and with Feedback 90% at 20 Hz, 220 Hz, and 5 kHz every peak is drawn at its full level and the floors at theirs. (unit tests, kudelma-dsp and kudelma-app)
- [x] Slope Filter's `cutoff` and Comb Filter's `frequency` and `feedback` display values are what the last sample used, the same at block sizes 1, 77, and 512. (integration test)
- [x] Low-Pass Gate: Open 0 settles to exact zeros in Both and Amplifier only; a strike rises within 5 ms; in Amplifier only with a DC input of 1, a strike's output falls to -60 dB at Decay within 10% for Decay of 0.4 s and more; an impulse in Filter only at Open 0 rings down to exact zeros; at Open 0.5 settled, the level is -12 dB within 0.1 dB in Amplifier only. (unit test)
- [x] All-Pass Stage: flat within 0.01 dB; phase at Frequency is -90 and -180 degrees within 0.5 degree. (unit test)
- [x] Filter Bank: in each tuning the bands peak where rule 35 says within 1%; in Scale they follow a change of scale. (unit test)
- [x] Quarter-Cycle Pair: the phase difference is 90 degrees, within 0.501 degree (rule 42), from 20 Hz to `0.45 f_s` at 44.1, 48, 96, and 192 kHz; both outputs are flat within 0.01 dB; the envelope of a 1 kHz sine of amplitude 0.5 is 0.5 within 1% after settling. (unit test)
- [x] Biquad: matches a direct-form reference in `f64` within 1e-6 for the cookbook's low-pass, high-pass, and peaking recipes; unstable coefficients (`back2` 1, and `back1` -2.1) with full-scale noise in for 10 s stay bounded, under `(|b0| + |b1| + |b2|) / (1 - R)²` times the input's peak, the bound no filter with both poles within `R` can pass, and report "Held stable"; cookbook low-passes from 20 Hz at Q 2 are not held at any rate up to 192 kHz. (unit test)
- [x] Biquad: Back 1 swapping between 1.8 and -1.8 every frame, with Back 2 at 0.81 and full-scale noise in for 1 s, gives finite output within the state limit, and silence after it gives exact zeros. (unit test)
- [x] Formant: the peaks sit where rule 51 says within 2% (found as the face curve's maxima); the sound matches the face within 0.5 dB; Depth 0 passes the input exactly; the trimmed curve's top is 0 dB within 0.5 dB on a grid of settings; the trim is 0 with no gain and below 0 otherwise; the defaults sit within 1.5 semitones of the Hillenbrand means for "hod"; at the default Resonance, neighbouring peaks are more than 6 dB above the dip between them. (unit test)
- [x] Formant: a fast sweep of Spacing and of Resonance, and a change of Peaks every 10 ms, do not click (rule 57); a new peak fades in over 10 ms; a peak above the top fades out; the centre input moves every peak an octave per 0.1. (unit test)
- [ ] Every module: a reference render identical at block sizes 1, 77, and 512; silence in gives exact silence out (rule 6); no allocation, non-finite, reset, copy state, and glide checks pass. (test)
- [ ] A choice change crossfades without a step larger than the input's level allows. (unit test)
- [ ] Help pages, catalogue status, module sheets. (review)

- [x] Key track: with the switch off, or with nothing in Pitch, the sound is bit for bit the same. On, an octave up moves the cutoff by the amount's share of an octave within 1 cent, the same at block sizes 1, 77, and 512. (unit test)
- [x] Key track: each voice of a chord follows its own note. (integration test)
- [x] Key track: a press finds the note, through a Pitch Math, through a mix of two sounds with one note, and in a sub-patch, and makes one cable in one undo step. With two notes, an audio input, a loop, or one voice of a chord, it stays off and says so. A pitch cable in Cutoff moves. A cable patched into Pitch by hand turns it on. (tests, kudelma-app)

## Sources

- J. O. Smith III, *Introduction to Digital Filters with Audio Applications*, W3K Publishing, 2007 (online at CCRMA): "Butterworth Lowpass Design", "Allpass Filter Sections", "Transposed Direct-Forms", "Stability Revisited".
- J. O. Smith III, *Physical Audio Signal Processing*, W3K Publishing, 2010 (online at CCRMA): "Feedforward Comb Filters", "Feedback Comb Filters", "The Karplus-Strong Algorithm" for a damped loop.
- V. Zavalishin, *The Art of VA Filter Design*, revision 2.1.2, 2020: the trapezoidal one-pole and Multimode Filter and pre-warping, as `one_pole.rs` and `svf.rs` already cite it. The all-pass outputs follow from those filters' transfer functions.
- R. Bristow-Johnson, "Audio EQ Cookbook", W3C Working Group Note, 2021: biquad recipes, and the peaking EQ that Formant's analogue response follows.
- M. Vicanek, "Matched Second Order Digital Filters", 2016: the matched bell that Formant's peaks are.
- J. O. Smith III, *Introduction to Digital Filters*, "Formant Filtering Example", and *Physical Audio Signal Processing*, "Formant Synthesis Models": the source and filter model of a voice.
- J. Hillenbrand, L. A. Getty, M. J. Clark, and K. Wheeler, "Acoustic characteristics of American English vowels", *J. Acoust. Soc. Am.* 97(5), 3099–3111, 1995, doi:10.1121/1.411872, from the data set published under the MIT licence (Barreda, 2024): the formant means behind Formant's defaults and the help page's recipes.
- B. Gold, A. V. Oppenheim, and C. M. Rader, "Theory and Implementation of the Discrete Hilbert Transform", *Proc. Symposium on Computer Processing in Communications*, 1969; A. V. Oppenheim and R. W. Schafer, *Discrete-Time Signal Processing*, 3rd ed., 2010, chapter 12: the Hilbert transform and 90-degree phase splitters.
