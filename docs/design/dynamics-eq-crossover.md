# Dynamics, EQ, and Crossover Specification

Three processors that finish a sound and shape a live vocal or instrument chain, and that show what they are doing.

- **Kind:** living specification.
- **Status:** Implemented, M2 (2026-11-03).
- **Decision behind it:** [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `kudelma-dsp`), [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room), [ADR-0020](../adr/0020-inferred-channel-count.md) (stereo ports).
- **Use case and requirements:** FR-LIB-09, FR-LIB-15, FR-PANEL-02.
- **Background:** [How a dynamics processor hears a level](../learn/dynamics-detection.md), [Filters near half the sample rate](../learn/filters-near-half-the-sample-rate.md).
- **Prior art:** none named. Each module is designed from its purpose and the sources under [Sources](#sources).
- **Issues:** [#541](https://github.com/brylie/LoomDSP/issues/541), [#557](https://github.com/brylie/LoomDSP/issues/557) (make-up gain), [#560](https://github.com/brylie/LoomDSP/issues/560) (the matched bell). Related: [#538](https://github.com/brylie/LoomDSP/issues/538) (latency), [#282](https://github.com/brylie/LoomDSP/issues/282) (read-only curve).
- **Code:** `crates/kudelma-dsp/src/dynamics.rs`, `loudness.rs`, `filter/eq.rs`, `filter/eq/matched.rs`, `filter/crossover.rs`, and `crates/kudelma-modules/src/dynamics.rs`, `eq.rs`, `filter.rs`. Tests: `crates/kudelma-modules/tests/dynamics_eq_crossover.rs`.

## Goal

> My vocal comes in through Audio In. I cut the rumble, lift the top a little, and compress it. I watch the meter to see how hard it works and the curve to see why. I set Make-up to Match, so I judge the sound and not the loudness, and then to Auto make-up, so the compressed vocal comes back up to its level. Then a kick on the sidechain ducks my pad.

## Rules for all three

The [rules for M1 modules](p1-modules.md#rules-for-all-modules-here) apply.

1. **Zero latency.** None of the three delays its signal. *Why:* [#538](https://github.com/brylie/LoomDSP/issues/538) is not built, so a delayed branch would comb-filter against a parallel one.
2. **Algorithms live in `kudelma-dsp`,** following [DSP algorithms](dsp-algorithms.md). The curve on a panel calls the same function as the audio. *Why:* a preview that shares the math cannot disagree with the sound.
3. **A bad input is 0 for that frame,** a finite input past 1e15 (300 dB) is held there, and bad state cannot stay. The wrapper guards, as `dsp-algorithms.md` says. *Why the limit:* filters in series can overflow on a huge sample that is itself finite, and infinity then stays in the next filter's memory.
4. **Every parameter can be modulated at audio rate** and stays stable. *Why:* every cable is a signal (ADR-0007), and the trapezoidal filter keeps its stability when its cutoff moves.

## Dynamics (MT-DYN-01)

`core.fx.dynamics`, category Effect, family Filters and effects.

| | |
|---|---|
| Inputs | `in` (audio, `Stereo`), `sidechain` (audio, `Downmix`, default 0) |
| Outputs | `out` (audio, `Stereo`), `factor` (modulation, mono): the gain applied, from 0 to 1, before make-up, Match, `output`, and `mix` |
| Parameters | See the table below |
| Display values | `reduction`: gain change in dB, from -36 to 0 |
| Panel | The transfer face and the `reduction` meter beside it. A row with the `mode` select list, the `detect` two-way box, and the `make_up` select list under them, each with its caption, then two rows of knobs: the curve (Threshold, Ratio, Knee, Range), then time and level (Attack, Hold, Release, Mix, Output). The tile is 18 units wide and 17 high. Controls that do nothing in the current mode are hidden ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)). |

| Parameter | Range | Default | Mapping and notes |
|---|---|---|---|
| `mode` | 0 Compress, 1 Limit, 2 Expand, 3 Gate, 4 Duck | Compress | Choice |
| `threshold` | -60 to 0 dB | -18 dB | Smoothed |
| `ratio` | 1 to 20 | 4 | Logarithmic. Compress and Expand only |
| `knee` | 0 to 24 dB | 6 dB | Compress and Expand only |
| `attack` | 0.1 ms to 200 ms | 10 ms | Logarithmic. Not in Limit |
| `hold` | 1 ms to 2 s | 20 ms | Logarithmic. Gate and Duck only |
| `release` | 10 ms to 2 s | 150 ms | Logarithmic |
| `range` | 0 to 96 dB | 40 dB | The most the gain falls. Expand, Gate, and Duck only |
| `detect` | 0 Peak, 1 RMS | Peak | Choice. Not in Limit |
| `make_up` | 0 Manual, 1 Auto, 2 Match | Manual | Choice, labelled Make-up. All three choices in every mode; Auto acts in Compress only (rule 18) |
| `output` | 0 to 15.85, shown as −∞ to +24 dB | 1 (0 dB) | Decibel mapping, smoothed. Saved as a gain ([ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md)) |
| `mix` | 0 to 1 | 1 | Smoothed |

### Dynamics rules

1. **One gain for both sides.** Detection reads the larger of the two sides, and both get the same gain. *Why:* the stereo image must hold still. This is why the ports are `Stereo`.
2. **A `Stereo` output stays stereo,** even from a mono input ([stereo, rule 7](stereo.md#rules)). Later modules then run as two copies.
3. **The sidechain replaces the main input for detection when a cable is connected.** It is `Downmix`, so it reads one signal, and the detector is the same. *Why:* TR-09. `io.uses_default` decides, so an unconnected input, or a voice past a narrower sidechain cable, does not detect silence.
4. **Attack means the signal rose, and release means it fell, in every mode.** *Why:* in a compressor the gain falls on attack, and in a gate it rises. A user thinks about the signal, so one word keeps one meaning.
5. **Feed-forward, smoothed in dB.** The static curve maps the detected level to a target gain in dB, and the target is then smoothed: attack or release, with `exp(-1 / (time × sample_rate))`. *Why:* smoothing after the curve does not change the threshold or ratio, and it works the same in every mode (Giannoulis, Massberg, and Reiss, 2012). The time is one time constant, not a 10% to 90% time ([explainer](../learn/dynamics-detection.md#what-an-attack-time-measures)).
6. **Detection.** Peak is the absolute value. RMS is the square root of the power through a one-pole filter with a 10 ms time constant. Levels below -120 dB read as -120 dB. *Why:* the logarithm of 0 is not finite. A key above +24 dB reads as +24 dB, the ceiling the Envelope Follower's detector also has ([envelope follower, rule 9](modulation-sources.md#rules)), and the RMS power takes it at that size too. Limit still turns a louder key down to the threshold on its own sample, so rule 8 holds, and its gain then releases from where a key at +24 dB would leave it. Below +24 dB nothing changes. *Why the ceiling:* a detector in hardware saturates near its supply rail or its full scale, so none reads 300 dB. A key held at the input guard's 300 dB would otherwise drive Compress about 238 dB down, and the release time in dB grows with the depth: from +24 dB, Compress at a 2 s release is back within 1 dB of a clean render in about 4 s, against about 2 s after a full-scale hit ([#587 measurements](../research/2026-12-12-spike-recovery-and-bell.md#587-recovery-after-a-huge-spike)). Output safety clamps its input at the same +24 dB.

### Static curves

`L` is the detected level in dB, `T` the threshold, `R` the ratio, `W` the knee width. The result is the target gain in dB.

| Mode | Target gain |
|---|---|
| Compress | Below the knee: 0. Above it: `(1 / R - 1) × (L - T)`. Inside the knee, the quadratic that joins the two with no corner. |
| Limit | `min(0, T - L)`. No knee. Attack is 0, so the gain applies on the same sample. |
| Expand | Above the knee: 0. Below it: `(R - 1) × (L - T)`, at least `-range`. Inside the knee, the quadratic that joins the two. |
| Gate | 0 while open, `-range` while closed. See rule 7. |
| Duck | `-range` while the level is above the threshold, otherwise 0. See rule 7. |

7. **Gate and Duck have two thresholds and a hold.** The state changes when the level passes the threshold going one way. It changes back only once the level is 3 dB past it the other way and has stayed there for `hold`. A hold shortened while it runs ends at its new length. *Why:* a level close to the threshold would otherwise flip the state on every cycle and chatter. *Why a knob:* a short hold suits a drum, and a longer one keeps a duck from pumping between words.
8. **Limit holds its ceiling on the detected signal.** With the main input as the detector, no sidechain, and `make_up` not at Match and Match fully faded out, no sample leaves above the threshold before `output` and `mix`, within rounding. Match fades out so it does not click: most of its gain is gone in 5 ms, and all of it in about 21 ms. Until then, a limited sample can still pass the threshold. Auto make-up never acts in Limit (rule 18), but after a switch to Limit from Compress it fades out over about 20 ms, as Match does, and until then a sample can still pass the threshold. *Why not Match:* it runs after the limit and can raise the level by up to 24 dB (rule 11). It is for comparing (rule 14), so a ceiling that must hold leaves it off. Output safety protects speakers and ears, not this ceiling. See [what a limiter's ceiling promises](../learn/dynamics-detection.md#what-a-limiters-ceiling-promises). There is no lookahead, so a fast peak is turned down on its own sample, which adds some distortion. Lookahead waits for #538.

### Showing the effect

9. **The curve** is a transfer face in its level form ([module faces, The level form](module-faces.md#the-level-form)). It shows the input level from -60 to 0 dB across and the output level from -60 to 0 dB up, with a faint 1:1 diagonal to read the bend against. It comes from the static curve function, Auto make-up included. In Duck, whose level is most often the sidechain's, it draws the gain against that level instead, a flat line that drops by Range at the threshold, captioned "Sidechain" ([module faces, Gain against the key](module-faces.md#the-level-form)). The solid line uses the parameters with no modulation, and a dashed line the values that play. Two handles stand on it: the knee point, at the threshold, moves along x (twin: Threshold); the slope point moves up and down (twin: Ratio). It stands on the curve halfway between the threshold and 0 dB input in Compress, and halfway between -60 dB and the threshold in Expand, on Range's floor where that flattens the curve; the other modes hide Ratio. *Why not at 0 dB:* with Auto make-up the curve passes through 0 dB out there at every ratio (rule 17), so a handle there would not move. Which way the handle moves as Ratio rises depends on the mode and the make-up: down with Manual make-up and in Expand, up with Auto make-up in Compress. So a drag takes the direction at the press, and the handle follows the pointer. Its keys stay its twin's: Up raises the ratio (module designer, 2026-12-20). A white dot stands where the input lands now: the input level across, and up, that level plus the gain taken off now plus the make-up, so it shows what the attack and release do as well as the curve. The level is the `level` display value, the largest detected level in each call, from the same detector as the gain. With no input above -60 dB there is no dot. The face says its settings, then "Input −12 dB, reduced by 3 dB." or "No input.". With reduced motion the dot and the words step every 250 ms. *Why a face:* the player drags the knee and the slope where they see them, and sees the input land on the curve (overhaul entry 12, Brylie's call, 2026-12-18).
10. **The meter** shows `reduction`. It is the [meter on a display value](panel-widgets.md#meter-on-a-display-value), which this work builds. Each call to the module publishes the largest change in that call, so a short hit is seen. Inside a feedback loop a call is one frame, so there it shows the latest frame. It draws down from 0. `DisplaySpec` gains the range that spec already calls for.

### Level match

11. **Match compares the loudness of the input and the processed signal, and turns the processed signal to match.** It is `make_up`'s third choice. It runs before `output` and `mix`. *Why:* TR-10 says a louder setting must not seem better only for being louder.
12. **How it is measured.** Each signal goes through the K-weighting filter of ITU-R BS.1770, then a one-pole power filter with a 400 ms time constant. The gain is the square root of the ratio of the two powers, limited to ±24 dB. Both sides are summed in power, as the standard does. Samples are read up to 40 dB over full scale. *Why:* one huge sample would otherwise fill the slow power filter, and hold the gain at its limit for many seconds.
13. **It holds still in silence.** While the input reads below -70 dB, the gain does not change. *Why:* the ratio means nothing there, and a jump at the next note would be heard.
14. **It is for comparing, not for mastering.** It is slow on purpose, and it undoes some of what a compressor does to long-term level. It is off by default.

### Mix and output

15. **`mix` is a linear blend of dry and processed.** *Why:* the two are in phase, because there is no latency. An equal-power law would raise the level in the middle by 3 dB.
16. **`output` comes after the blend.**

### Make-up gain

17. **Auto make-up turns the processed signal up by what the curve takes off a steady 0 dBFS input:** `-curve(0 dB)`, so a steady 0 dBFS input comes out at 0 dBFS. It depends only on the threshold, the ratio, and the knee, never on the signal. *Why:* it is the usual meaning of automatic make-up gain, documented for MATLAB Audio Toolbox's compressor, which cites Giannoulis, Massberg, and Reiss (2012). It is not loudness matching: that is Match, which follows the signal ([explainer](../learn/dynamics-detection.md#make-up-gain-and-match)).
18. **It acts in Compress only, and is at most +24 dB.** In Limit, Expand, Gate, and Duck it is 0 dB, and the list still offers it, with help text that says "Compress only". *Why the cap:* the curve at -60 dB and 20:1 takes 57 dB off a 0 dBFS input, and a quiet passage below the threshold would rise by all of it. +24 dB is the detector's key ceiling (rule 6), so one number bounds both. A Gain module after Dynamics gives more, which is rarely needed. *Why not Limit:* its threshold already sets its output level, and with make-up the ceiling would move to 0 dBFS, where output safety's limiter would act on every peak. *Why keep the choice in every mode:* a list whose choices change with `mode` would move under a player's hand and under a screen reader, and [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md) hides controls, not choices.
19. **It runs on the processed path,** after the detector's gain and before Match, `mix`, and `output`. In parallel compression the made-up signal then blends with the dry one at a similar level. It is worked out on every frame from the same curve as the gain, and smoothed in dB with a 5 ms time constant, as `output` is. *Why smoothed:* a ratio or knee moved at audio rate, or `make_up` switched while a note plays, would otherwise step.
20. **The curve includes it, and the meter and `factor` leave it out.** The curve's vertical axis is the output level, so a made-up curve meets the top right corner, unless the cap holds it lower. The `reduction` meter and the `factor` output show what the detector does, as they leave out Match. *Why:* a gain reduction meter shows reduction.

## EQ (MT-EQ-01)

`core.filter.eq`, category Filter, family Filters and effects.

| | |
|---|---|
| Inputs | `in` (audio, `PerChannel`) |
| Outputs | `out` (audio, `PerChannel`) |
| Panel | Response curve at full width, then the two slopes, then columns of knobs, one for each section |

The signal passes through five sections in this order.

| Section | What it does | Parameters | Range | Default |
|---|---|---|---|---|
| Low cut | Removes everything below its frequency. For rumble. | `low_cut`, `low_slope` | 10 Hz to 1 kHz. 0 Off, 1 12, 2 24, in dB per octave | 40 Hz, Off |
| Low shelf | Raises or lowers everything below its frequency by the same amount. | `low_freq`, `low_gain` | 20 Hz to 2 kHz. -24 to 24 dB | 120 Hz, 0 dB |
| Mid band | A bell: a bump or dip centred on its frequency. Q sets how narrow it is. | `mid_freq`, `mid_gain`, `mid_q` | 40 Hz to 16 kHz. -24 to 24 dB. Q 0.1 to 10 | 1 kHz, 0 dB, 1 |
| High shelf | Raises or lowers everything above its frequency by the same amount. | `high_freq`, `high_gain` | 1 kHz to 20 kHz. -24 to 24 dB | 8 kHz, 0 dB |
| High cut | Removes everything above its frequency. For hiss and harshness. | `high_cut`, `high_slope` | 1 kHz to 20 kHz, as High freq: every frequency is held below half the sample rate, so more would do nothing at 44.1 kHz. Same choices as low cut | 16 kHz, Off |

### EQ rules

1. **Runs per channel.** Stereo runs two copies, and mono stays mono. *Why:* a filter has no reason to link its sides, unlike a level detector.
2. **Five fixed sections, with one mid band.** A second mid band is a second EQ. *Why:* parameters are static in a descriptor, and the Mixer uses the same reasoning: a bigger one is two in a row.
3. **All built on the state variable filter.** The mid band and shelves are mixes of its outputs, and the cuts are one or two of them in series. *Why:* it stays stable under audio-rate modulation while its gain and damping stay positive, and a coefficient table of direct-form filters does not promise that.
4. **Flat means untouched.** With every gain at 0 and both cuts Off, the output equals the input exactly. *Why:* a user who bypasses by zeroing knobs must not get a changed signal.
5. **The mid band's gain is the gain at its centre.** Shelves reach half their gain in dB at their set frequency. *Why:* it is what the knob's name says.
6. **A cut switched On or Off crossfades over 5 ms,** with its filters always running. *Why:* no click, and the filter is already settled.
7. **The curve** shows 20 Hz to 20 kHz across on a logarithmic scale, and -24 to 24 dB up. It computes the digital response of the same five sections at the engine's sample rate: for the bell, the gain of the same matched filter the audio runs. *Why:* the shelves are squeezed toward half the sample rate, and an analogue curve would disagree with the sound there. See [Filters near half the sample rate](../learn/filters-near-half-the-sample-rate.md).
8. **The bell keeps its analogue shape up to half the sample rate.** A boost is Vicanek's matched bell, and a cut is the exact inverse of the boost of the same size. Both run on the same state variable filter with another cutoff gain, damping, and output mix, their coefficients worked out in `f64`. At 0 dB the bell is the input exactly, and the filter keeps the settings it has just beside 0 dB, so a gain moving through 0 does not jump. *Why:* the bilinear bell narrows near half the sample rate, 8 dB short for a bell at 16 kHz, +12 dB, at 44.1 kHz. The matched bell is within 0.9 dB in every case measured, and every setting has the positive gain and damping that the filter's proof of stability under modulation needs. That proof is written for another arrangement of the filter's state, so it is strong evidence for this code, not a proof, and an audio-rate sweep of every knob stays bounded ([#560 measurements](../research/2026-12-12-spike-recovery-and-bell.md#560-the-bell-near-half-the-sample-rate)). Working the coefficients out takes several times as long as for the bilinear bell (the snapshot measured 7.6×, about 0.13% of a core for a bell modulated at 48 kHz), and only while a knob moves.

## Crossover (MT-FILTER-07)

`core.filter.crossover`, category Filter, family Filters and effects.

| | |
|---|---|
| Inputs | `in` (audio, `PerChannel`) |
| Outputs | `low`, `mid`, `high` (audio, `PerChannel`) |
| Parameters | `bands`: 0 Two, 1 Three (default). `low_split`: 20 Hz to 16 kHz, default 200 Hz. `high_split`: 40 Hz to 20 kHz, default 2 kHz. Both logarithmic. |
| Panel | `bands` control, then one knob each for `low_split` and `high_split`. `high_split` is hidden with two bands. |

### Crossover rules

1. **Linkwitz-Riley, 24 dB per octave.** Each split is two second-order Butterworth low-passes in series, and two high-passes in series. *Why:* the bands are steep enough for multiband dynamics (MT-DYN-03), and they sum to a flat level.
2. **The bands sum to a flat level, not the same waveform.** The sum has the same level as the input at every frequency, within 0.01 dB, and its phase is rotated. It does not null against the dry signal. *Why:* a steep crossover cannot rebuild the exact waveform with no latency. This changes the catalogue's wording: "sum back to the original" becomes "sum to a flat level".
3. **Three bands stay aligned.** The low band also passes through an all-pass at `high_split`, the sum of that split's low and high parts. *Why:* the mid and high bands have been through that split, so without this the bands would sum with a dip.
4. **The splits stay in order.** While `high_split` is below `low_split`, the module uses `low_split` for both. *Why:* a modulated split must not swap the bands. The mid band is then a narrow band around that split, and the sum stays flat.
5. **With two bands,** only `low_split` acts: `low` and `high` carry the bands, and `mid` is silent. A change of `bands` crossfades over 5 ms. *Why:* no click. The level during the crossfade is not held flat, as it lasts only 5 ms.
6. **All filters always run.** *Why:* a change finds them already settled.

## Acceptance criteria

- [x] All three pass the harness at block sizes 1, 77, and 512, with reference renders.
- [x] Each algorithm has direct tests against theory, and is added to `no_alloc.rs` and `static_checks.rs`.
- [x] Given Compress at any tested threshold and ratio and a steady tone, the settled output level matches the static curve within 0.1 dB.
- [x] Given Limit and a signal far above the threshold, no output sample passes the threshold, at any block size.
- [x] Given a signal that sits at the threshold of Gate or Duck, the state does not chatter.
- [x] Given a stereo input with a hit on one side only, the two sides get the same gain.
- [x] Given a cable on `sidechain`, the gain follows it and not `in`.
- [x] The curve's function and the audio agree: the settled gain equals the curve within 0.1 dB, across the modes.
- [x] With `make_up` at Match, a compressed steady signal settles within 0.5 dB of the input's weighted loudness, and the filter matches the BS.1770 response.
- [x] Given Compress, Auto make-up, and a steady input of 1.0, the settled output is 1.0 within 0.1 dB for several thresholds, ratios, and knees, in Peak and RMS, at block sizes 1, 77, and 512. Where the cap holds, it is short by the part over +24 dB (`auto_makeup_restores_a_full_scale_input`). The gain equals `-curve(0 dB)`, capped (`makeup_is_the_reduction_at_zero_db` in `kudelma-dsp`).
- [x] Outside Compress, Auto make-up leaves the output bit for bit as Manual does (`auto_makeup_is_compress_only`, `only_compress_makes_up_gain`).
- [x] Auto make-up leaves the `factor` output unchanged (`auto_makeup_leaves_the_factor_alone`), and the meter reads the detector's gain only.
- [x] Switching `make_up` from Manual to Auto make-up while a tone plays does not step (`switching_to_auto_makeup_does_not_step`).
- [x] Given EQ with every gain at 0 and both cuts Off, the output equals the input bit for bit.
- [x] Each EQ section's measured response matches its analogue response within 0.1 dB, away from the top of the range where warping applies.
- [x] The bell is within 0.9 dB of the analogue bell from 20 Hz to 20 kHz, for boosts and cuts at 16 kHz at 44.1, 48, and 96 kHz, and at 40 Hz at 96 and 192 kHz (`the_bell_keeps_its_analogue_shape` in `kudelma-dsp`).
- [x] Every bell setting from 1 Hz to 0.49 of the rate, at 8 to 192 kHz, ±48 dB, and Q 0.1 to 10, has a positive gain and damping, and a bell with every knob swept at audio rate stays bounded (`every_setting_keeps_a_positive_g_and_k`, `a_bell_swept_at_audio_rate_stays_bounded`).
- [x] A cut undoes the boost of the same size, within rounding (`a_cut_undoes_the_same_boost`).
- [x] The Crossover's sum is flat within 0.01 dB from 20 Hz to 20 kHz, with two and with three bands.
- [x] Each Crossover band falls at 24 dB per octave well past its split.
- [x] Huge finite samples leave no bad state in any of the three: the output stays finite and comes back to normal.
- [x] Outside Limit, a key above +24 dB acts exactly as a key at +24 dB, in Peak and RMS. Limit holds its ceiling on a huge key and releases from where a +24 dB key leaves it (`a_key_above_the_ceiling_reads_as_the_ceiling`, `a_limiter_holds_a_huge_key_and_releases_from_the_ceiling` in `kudelma-dsp`). After a spike held at 300 dB, Compress and Limit at their defaults are back within 1 dB of a clean render in under 0.45 s (`tests/spike_recovery.rs`).
- [x] Given a bell at 16 kHz at 44.1, 48, and 96 kHz, the EQ's curve agrees with the measured sound within 0.2 dB, at 8, 16, and 20 kHz. The bell's curve agrees within 0.05 dB at every probe (`the_curve_is_the_sound`).
- [x] Given Gate with `hold` at 20 ms or 250 ms, the gate stays open for that time after the level falls, within 2 ms.
- [x] `docs/learn/` has an explainer on dynamics detection.
- [x] A gain reduction meter works on a display value, in the app, and in `--dump-ui`.

Manual, done: `--screenshot-window`, `--screenshot`, and `--dump-ui --frames` on a patch that chains all three, in Compress and Limit. The curves follow their settings, hidden controls close up, and the meter text read `Reduction: -22.0 dB`. With `--fake-audio` and the control channel, the meter text followed the threshold. Not done: listening, and driving it on a live audio device.

## Out of scope

- **Lookahead,** which waits for [#538](https://github.com/brylie/LoomDSP/issues/538).
- **Level match on EQ.** The catalogue gives the Mix and output trait to Dynamics only, and two copies of a matcher would each move their own side and shift the image.
- **EQ presets.** The catalogue names a one-knob tilt and a three-band cut. Modules have no preset system, so these wait for one.
- **Multiband dynamics** (MT-DYN-03), an abstraction of its own.
- **A live dot on the curve,** at the input's level now. It belongs to the [transfer curve face](module-faces.md) ([#951](https://github.com/brylie/LoomDSP/issues/951)).
- **A Range widget for the two splits.** Crossover keeps two knobs. Its splits have different ranges (20 Hz to 16 kHz, and 40 Hz to 20 kHz), `high_split` hides with the band count while `low_split` does not, and its rule for crossed splits differs from a range's. The [range](panel-widgets.md#range) widget refuses the first two.
- **Oversampling** (TR-06). Limit's distortion could use it, and it brings latency, so it waits as well.

## Sources

What was checked for each is in [DSP algorithms](dsp-algorithms.md#algorithms-and-sources).

| Subject | Source |
|---|---|
| Static curves, smoothing in dB | D. Giannoulis, M. Massberg, and J. D. Reiss, "Digital Dynamic Range Compressor Design: A Tutorial and Analysis", JAES 60(6), 2012 |
| Bell and shelf responses | R. Bristow-Johnson, "Audio EQ Cookbook", W3C Working Group Note, 2021 |
| The matched bell | M. Vicanek, "Matched Second Order Digital Filters", 2016, eqs. 11, 12, 25 to 29, and 42 to 45 |
| Stability of the filter under modulation | K. J. Werner and R. McClellan, "Time-Varying Filter Stability and State Matrix Products", Proc. DAFx20in22, 2022, section 6.3 |
| State variable filter, and how the bell and shelves mix it | A. Simper, "Solving the continuous Multimode Filter equations using trapezoidal integration and equivalent currents", Cytomic, 2013. V. Zavalishin, "The Art of VA Filter Design", revision 2.1.2, 2020 |
| Crossover | S. H. Linkwitz, "Active Crossover Networks for Noncoincident Drivers", JAES 24(1), 1976 |
| Loudness | ITU-R BS.1770-5 (2023), "Algorithms to measure audio programme loudness and true-peak audio level" |

## Settled in review

Agreed with the maintainer on 2026-11-03.

- **Stereo:** Dynamics is linked, with `Stereo` ports.
- **Crossover:** Linkwitz-Riley. The bands sum to a flat level and do not null against the dry signal.
- **Lookahead:** none now, so no dependency on #538.
- **The `gain` output on Dynamics:** included. One detector can drive anything else in a patch, which suits a modular tool, and it costs one buffer.
- **EQ sections:** five fixed sections with one mid band, as a second EQ adds another. "Peak" in the catalogue is called the mid band, or a bell, here: the word also means a signal's highest level, as Dynamics uses it.
- **Gate and Duck timing:** the 3 dB is fixed. `hold` is a knob, because professional tools offer it and ducking needs a longer one. Its default of 20 ms is the value it had while fixed.
- **Level match:** K-weighted. It costs more than plain RMS, but it is a published standard, and plain RMS misjudges a change in the low end.
- **Match in Limit:** stays available, and Limit's ceiling is promised only with it off. Disabling it would still leave `output` and `mix` able to pass the ceiling, and it would remove the comparison where it helps most. The output stage is what protects speakers and ears. Limiting after Match, capping its gain, moving the ceiling after `output` and `mix`, and a fixed ceiling with a drive knob were also considered. [The explainer](../learn/dynamics-detection.md#five-ways-to-make-the-ceiling-hold-and-what-each-costs) gives what each costs.

Agreed with the navigator on Brylie's answers of 2026-12-13 ([#557](https://github.com/brylie/LoomDSP/issues/557), [#560](https://github.com/brylie/LoomDSP/issues/560)).

- **The matched bell** is the only bell, with no mode to choose the bilinear one. An error of 8 to 13 dB on a bell at 16 kHz is heard in mixing and sound design, and the extra cost is paid only while a knob moves.
- **Auto make-up** is capped at +24 dB, the key's ceiling, so there is one number to learn. Brylie: a cap follows from creativity by constraint, and a Gain module after Dynamics is the rare escape.
- **No make-up in Limit:** its threshold already sets its output.
- **One list** (Manual, Auto make-up, Match) replaces the `match` toggle, since make-up and Match would undo each other.
- **The list keeps all three choices in every mode,** and Auto make-up gives 0 dB outside Compress. A list whose choices change under the player is worse for muscle memory and for screen readers, whose listbox pattern expects a stable set of options.
- **Its name and place** (agreed with the navigator on 2026-12-13): it is named Make-up (`make_up`), after the job it does, not Level, because [ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md) keeps Level for a quantity in dB and its registry test checks it. It has its own row under Mode and Detect, because choices come before knobs and three lists do not fit in one row.
