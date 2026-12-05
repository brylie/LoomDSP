# Shapers and Drive Specification

Four modules that add harmonics and grit: the Shaper (`MT-SHAPE-01`), the Bit Reducer (`MT-SHAPE-02`), the Ring Modulator (`MT-SHAPE-03`), and Drive (`MT-FX-14`).

- **Kind:** living specification.
- **Status:** Proposed. Not ready to build. The open questions are in the driver's notes until they are answered. Each place below marked **(Q*n*)** follows the recommendation of question *n*, and changes with its answer.
- **Decision behind it:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room), [ADR-0020](../adr/0020-inferred-channel-count.md) (stereo ports), [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md) (hidden controls), [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `loom-dsp`), [ADR-0043](../adr/0043-unpatched-means-normalled.md) (normals and switched inputs). No new ADR.
- **Use case and requirements:** [FR-LIB-09](../product/requirements.md#5-module-library-lib), [NFR-RT-01](../product/non-functional-requirements.md#real-time-safety-rt), [NFR-SND-04](../product/non-functional-requirements.md#sound-quality-and-determinism-snd). Catalogue: MT-SHAPE-01, MT-SHAPE-02, MT-SHAPE-03, MT-FX-14; traits Character, Quality, Mix and output.
- **Background:** to come, an explainer on distortion and aliasing and one on ring modulation ([Help pages and explainers](#help-pages-and-explainers)).
- **Prior art:** guitar pedals, tape machines, early digital samplers, and ring modulators, named only to explain an idea. Each module is designed from its purpose and the sources under [Sources](#sources).
- **Issues:** [#991](https://github.com/brylie/LoomDSP/issues/991). Related: [#767](https://github.com/brylie/LoomDSP/issues/767) (empty Shaper slots), [#281](https://github.com/brylie/LoomDSP/issues/281) (curve editor), [#538](https://github.com/brylie/LoomDSP/issues/538) (latency), [#951](https://github.com/brylie/LoomDSP/issues/951) (faces).
- **Code:** to come: `crates/loom-dsp/src/shaper.rs` (the curves and their antiderivatives), `crates/loom-modules/src/shape.rs`, `crates/loom-modules/src/fx/drive.rs`. `loom_dsp::shaper::Tanh` exists and is used by the Delay's Tape mode.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

> My bass is too clean. I put a Shaper after it, choose Saturate, and turn Drive up until it growls. It does not get louder, because level match is on. For a hollow, bell-like tone I choose Harmonic 3 and feed it a sine. On the drums I put a Bit Reducer at 6 bits and 8 kHz. Then I ring-modulate a pad with a slow sine and it wobbles, and with a fast one it turns metallic.

## Rules for all four

The [rules for M1 modules](p1-modules.md#rules-for-all-modules-here) apply.

1. **No latency beyond half a sample.** None of the four delays its signal by a whole sample or more. *Why:* [#538](https://github.com/brylie/LoomDSP/issues/538) is not built, so a delayed branch would comb-filter against a parallel one, as [Dynamics, rule 1](dynamics-eq-crossover.md#rules-for-all-three) says. The half sample is the antiderivative method's ([rule 6](#aliasing)). **(Q1)**
2. **Algorithms live in `loom-dsp`,** following [DSP algorithms](dsp-algorithms.md). The shape preview calls the same curve function as the audio. *Why:* a preview that shares the math cannot disagree with the sound.
3. **A bad input is 0 for that frame, and a finite input past 1e15 is held there,** as Dynamics does ([rule 3](dynamics-eq-crossover.md#rules-for-all-three)). *Why:* cables are never clipped, so huge values arrive, and a curve's antiderivative must stay finite.
4. **Every parameter can be modulated at audio rate.** Continuous parameters are smoothed over 10 ms, as on the Delay and the Reverb. A choice switches at once, softened as each module says.
5. **`audio` ports run per channel** ([stereo, rule 4](stereo.md#rules)). A stereo cable makes two copies, and a voice bundle one copy per voice. Nothing here links the two sides, so each copy is the same on both sides for the same input. *Why:* a Shaper is a part of a voice ([Drum voice](../product/module-catalogue.md), MT-SRC-09). A `Stereo` port would make every voice after it stereo.

### Aliasing

6. **Every curve uses first-order antiderivative anti-aliasing** (Parker, Zavalishin, and Le Bivic 2016, eq. 9 and eq. 10).
   - **The output:** `y_n = (F(x_n) - F(x_(n-1))) / (x_n - x_(n-1))`, where `F` is the curve's antiderivative. When the two inputs are within 10⁻⁵ of each other, it is `f((x_n + x_(n-1)) / 2)`. This is `loom_dsp::shaper::Tanh` generalised to every curve. It runs in `f64`.
   - **What it gives:** a simulation ran each curve at 48 kHz on a sine at amplitude 0.5, and measured the folded-back power against the power of the true harmonics. At +12 dB of drive the method cut it by 5 to 12 dB for every curve. The one exception is Saturate at 1 kHz, which is already below -150 dB there. At +36 dB, the top of the Shaper's range, it cut it by 7 to 17 dB, except for Fold at 5 kHz, where it gained nothing and the folded power is above the harmonics. So the top of the range aliases heavily on a bright input, whatever the method. **(Q1, Q4)** For example, Hard clip at +12 dB with a 1 kHz sine: -47.3 dB plain, -54.4 dB with the method. Saturate at +24 dB with a 5 kHz sine: -13.5 dB plain, -19.6 dB with it. The script and its full table are with the open questions.
   - **What it costs:** half a sample of delay, and a treble loss at low levels, where the method is the average of two samples: `cos(π f / f_s)`. At 48 kHz that is -0.47 dB at 5 kHz, -2.0 dB at 10 kHz, and -5.1 dB at 15 kHz. At 96 kHz, -0.47 dB at 10 kHz. It costs one more evaluation of `F` per sample. **(Q2)**
   - *Why this and not oversampling:* oversampling cuts much more aliasing. Twice the rate with ideal filters gives Hard clip at +12 dB with a 1 kHz sine -62.3 dB, and four times -75.0 dB. But it needs filters, and linear-phase ones at 2× add about 34 samples of latency at 48 kHz, 0.7 ms, for the filters up and down together (Kaiser's length estimate for 90 dB, with the band from 20 to 28 kHz at 96 kHz). Rule 1 forbids that until #538. The Quality trait (TR-06) adds oversampling after #538. **(Q1)**
7. **The Bit Reducer and the Ring Modulator use no anti-aliasing.** In the Bit Reducer the folded images are the sound. In the Ring Modulator, products only alias when `f_in + f_mod` passes half the sample rate ([rule 30](#ring-modulator-rules)).

## Shaper (MT-SHAPE-01)

`loom.shape.shaper`, name "Shaper", category Shaper, family Filters and effects. **(Q11)**

| | |
|---|---|
| Inputs | `in` (audio, `PerChannel`, default 0) |
| Outputs | `out` (audio, `PerChannel`) |
| Roles | Fills `loom.role.shaper`: `in`, `out`, `drive`, and `mix` by name. |
| Data | `drawn`, a curve slot with odd symmetry off, for the Drawn curve ([rule 14](#shaper-rules)) |
| Panel | See [Shaper panel](#shaper-panel) |

### Curves

`curve` is a select list. Choices are saved by number, so curves are listed in the order they are built. Each curve `f` has slope 1 at 0, except Harmonic, so a quiet signal passes at its own level. **(Q3)**

| # | Curve | `f(x)` | Antiderivative `F(x)` | Its sound |
|---|---|---|---|---|
| 0 | Saturate | `tanh(x)` | `ln cosh(x)`, as `\|x\| + ln(1 + e^(-2\|x\|)) - ln 2` | Smooth. Odd harmonics that fall away fast. |
| 1 | Soft clip | `x - (4/27) x³` for `\|x\| ≤ 1.5`, `±1` beyond | `x²/2 - x⁴/27` inside, `\|x\| - 0.5625` beyond | A rounded top. Mostly the third harmonic until it clips. |
| 2 | Hard clip | `x` for `\|x\| ≤ 1`, `±1` beyond | `x²/2` inside, `\|x\| - 0.5` beyond | A flat top. Many odd harmonics. |
| 3 | Fold | `x` reflected at ±1, again and again | Periodic, with period 4 ([rule 9](#shaper-rules)) | Each fold adds a new bend, so more drive gives a brighter, moving tone. |
| 4 | Rectify | `\|c(x)\|`, `c` the Hard clip | `x\|x\|/2` inside, from the clip beyond | An octave up on a sine. Even harmonics. |
| 5 | Half rectify | `max(c(x), 0)` | `x²/2` for `0 ≤ x ≤ 1`, 0 below, from the clip above | Half the wave. Even and odd harmonics. |
| 6 | Harmonic | `T_n(c(x)) - T_n(0)`, `T_n` the Chebyshev polynomial of degree `n = harmonic` | `∫T_n - T_n(0) x` ([rule 10](#shaper-rules)), from the clip beyond | A full-scale sine comes out as its `n`th harmonic ([rule 10](#shaper-rules)). |
| 7 | Drawn | the curve in `drawn` | from its segments ([rule 14](#shaper-rules)) | Any shape the player draws. Built after #281. |

### Parameters

| Parameter | Label | Range | Default | Mapping and notes | Shown in |
|---|---|---|---|---|---|
| `curve` | Curve | the eight curves above | Saturate | Choice | All |
| `drive` | Drive | 0 to 1 | 0.25 | Linear. A gain from 0 to +36 dB, even in dB: `g = 10^(36 × drive / 20)`, so 0.25 is +9 dB. No unit, as the Shaper role's `drive` and Ladder's. **(Q4)** | All |
| `bias` | Bias | -1 to 1 | 0 | Linear. Added after the drive gain, before the curve, so the curve is used off centre | All |
| `harmonic` | Harmonic | 2 to 8 | 3 | Integer | Harmonic |
| `tone` | Tone | -1 to 1 | 0 | Linear. The Delay's Tone filter and value text ([delay, rule 18](delay-effect.md#tone)): below 0 darker, above 0 thinner, exact at 0 | All |
| `match` | Match | 0 Off, 1 On | On | Choice. Level match ([rule 12](#shaper-rules)) **(Q5)** | All |
| `mix` | Mix | 0 to 1 | 1 | Linear blend ([rule 13](#shaper-rules)). No unit, as the Shaper and Effect roles' `mix` | All |
| `output` | Output | -24 to 24 dB | 0 dB | | All |

### Signal path

For each sample:

1. **Drive:** `u = g × in + bias`.
2. **Curve:** `w = f(u)` by the antiderivative method ([rule 6](#aliasing)).
3. **DC blocker:** a first-order high-pass at 5 Hz, the output safety's ([output safety, rule 5](output-safety.md#rules)).
4. **Tone:** the Delay's Tone filter.
5. **Match:** times the match gain `m` ([rule 12](#shaper-rules)), or 1 with `match` off.
6. **Out:** `out = output × ((1 - mix) × in + mix × wet)`.

### Shaper rules

8. **Silence in gives silence out** with `bias` at 0, for every curve: each `f(0)` is 0. Harmonic subtracts `T_n(0)` for that reason: an even `T_n` is ±1 at 0. With `bias` not 0, the curve's output has a constant part, and the DC blocker removes it: within 1 s of a change it is below -90 dB. *Why:* a shaper on a silent channel must stay silent, and bias is for shifting the harmonics, not for adding an offset.
   - **An even curve makes a DC part that follows the level.** A rectified sine at full scale has a mean of 2/π, and T2 of one has a mean of 1. The blocker removes it with its 32 ms time constant, so a loud note that starts at once is heard with a soft thump. *Why it stays:* it is what an even curve does to a signal, and a faster blocker would cut real bass. **(Q6)**
9. **Fold reflects at ±1.** With `v = (u + 1) mod 4`, `f` is `v - 1` for `v < 2` and `3 - v` above. Its antiderivative is periodic, with no drift: `G(v) = v²/2 - v` for `v < 2`, and `3(v - 2) - (v² - 4)/2` above. *Why reflection:* it is what fold means in Phase Wrap and Fold (MT-PHASE-08), so one word keeps one meaning. *Why the antiderivative is periodic:* each period of `f` has a mean of 0, so `F` never grows with `u`, and stays exact for a large drive.
10. **Harmonic picks a harmonic of a full-scale sine.** `T_n(cos θ) = cos(nθ)`, so a sine at amplitude 1, at drive 0, comes out as its `n`th harmonic alone (Le Brun 1979).
   - **It holds only at full scale.** A quieter sine gives a mix of lower odd or even harmonics: at amplitude 0.5, T3 gives mostly the fundamental, with the third 19 dB down. A louder one is clipped first by `c`, so it gives many harmonics. Drive pushes the sine past full scale. So the help page says: feed it a full-scale sine, and leave Drive at 0. **(Q6)**
   - **The small-signal gain is not 1.** An odd `T_n` has slope `±n` at 0: T3 is `4x³ - 3x`, so a quiet signal comes out 3 times louder and inverted. An even `T_n` has slope 0 there.
   - **The antiderivative:** within the clip, `F(x) = ∫T_n - T_n(0) x`, with `∫T_n = (T_(n+1) / (n + 1) - T_(n-1) / (n - 1)) / 2` for `n ≥ 2`. The `T_n(0) x` term is the subtraction of rule 8. Beyond the clip, `f` is constant, so `F` grows in a straight line.
   - **Why 2 to 8:** a higher `n` puts the harmonic above half the sample rate for ordinary notes: the 16th harmonic of a 2 kHz tone is 32 kHz.
11. **A change of curve crossfades over 10 ms.** Both curves run during the fade, with their own antiderivative memory, from the same `u`. *Why:* a step from one curve to another clicks. The memory of a curve is its last input, so the incoming curve starts with the right one.
12. **Match is static: a gain computed from the curve, not measured from the signal.** **(Q5)**
    - **The gain:** `m = R(x) / R(f(g x + bias) - mean)`, where `x` is a sine at amplitude 0.5 (-6 dBFS) and `R` is its RMS level over one cycle. So a -6 dBFS sine keeps its level as the drive and the curve change.
    - **How it runs:** at `new`, a table holds `m` at 65 even steps of `drive` for each curve and each `harmonic`, at `bias` 0, computed from 256 points of one cycle. The audio reads it with a straight line between steps. Drawn recomputes its row when its curve changes, with no allocation. `m` is limited to ±24 dB, as Dynamics' match is.
    - *Why static:* the two copies of a stereo pair, and every voice, get the same gain for the same settings, so the image holds still, as [Dynamics' match](dynamics-eq-crossover.md#out-of-scope) would not in two copies. It is immediate, so a drive turned up while a note plays does not swell for 400 ms. It does not depend on the block size.
    - *What it does not do:* it is exact only for a -6 dBFS sine. A louder or quieter signal, or a chord, changes level a little. With `bias` not 0, the gain is the one for `bias` 0.
    - *What it gives:* without it, Saturate at +12 dB raises a -6 dBFS sine by 7.1 dB, and at +24 dB by 8.7 dB. Fold at +24 dB raises it by 3.8 dB.
13. **`mix` is a linear blend.** *Why:* the dry and shaped signals are in phase but for the half sample of rule 6, so their amplitudes add, as in [Dynamics, rule 15](dynamics-eq-crossover.md#mix-and-output). *What the half sample does:* a 50% mix of a signal and itself half a sample late is -0.47 dB at 10 kHz and -2.0 dB at 20 kHz at 48 kHz, on top of the method's own loss. The dry path is not delayed to match. **(Q2)**
14. **Drawn reads the `drawn` curve** with both axes from -1 to 1 ([panel widgets, Curve](panel-widgets.md#curve)). Its input is the Hard clip of `u`, so it holds its end values past ±1. Its antiderivative is summed segment by segment. How a bent segment is read, and so its integral, is the curve widget's to define ([#281](https://github.com/brylie/LoomDSP/issues/281)). Drawn is built after #281, in its own pull request. **(Q7)**
15. **Bounds.** Every curve gives `|w| ≤ 1`, except an even Harmonic, which gives `|w| ≤ 2`. The DC blocker's output is at most twice its input, the Tone filter's at most its gain bound, and `m` at most 24 dB. The build pull request states the bound of `wet` from these, and a test checks it.
16. **`reset` clears the antiderivative memory, the filters, and the crossfade, and snaps every smoother.** `param_glide` gives each smoothed parameter its time, and `copy_state_from` takes over every running state. Block-size invariant: every smoother steps once per frame.

### Shaper panel

**Sibling: Dynamics** (`loom.dyn.dynamics`). It has the same parts in the same order: a shape preview on top, a row with a list and the Match toggle, and two rows of knobs. The Shaper should read as its relative. Draw both sheets side by side for the picture review ([module view](../dev/module-view.md)).

Grid places, as `(x, y)` of the top-left corner in grid units, with each kind's own size ([panels, A given size](panels.md#a-given-size)): knob 3 × 3, select list 6 × 2, toggle 3 × 2, shape preview its width × 5. The panel is **11 × 14**.

| Widget | Kind | Place | Size | Shown in |
|---|---|---|---|---|
| Shape preview "Curve", bound to `out` | shape, decoration | (0, 0) | 11 × 5 | All |
| Curve | select list, `.wide(8)` | (0, 6) | 8 × 2 | All |
| Match | toggle | (8, 6) | 3 × 2 | All |
| Drive | knob | (0, 8) | 3 × 3 | All |
| Bias | knob | (4, 8) | 3 × 3 | All |
| Tone | knob | (8, 8) | 3 × 3 | All |
| Harmonic | knob | (0, 11) | 3 × 3 | Harmonic |
| Mix | knob | (4, 11) | 3 × 3 | All |
| Output | knob | (8, 11) | 3 × 3 | All |

- **The reading order** follows [panel layout](panels.md#panel-layout): what it does (the curve), how it behaves (Curve and Match), what you play (Drive, Bias, Tone), then what is set less often (Harmonic, Mix, Output).
- **Knobs are 4 units apart,** one unit between them, as Ladder's are, so "Harmonic" fits between its neighbours. Dynamics packs its knobs 3 apart. The Shaper's captions are longer.
- **In every curve but Harmonic,** the second row closes up and centres: Mix at (2, 11) and Output at (6, 11). The tile keeps its 11 × 14 size, and no hole is left (rule 5 of panel layout).
- **Curve is 8 wide** so its longest name, "Half rectify", shows whole. The build's list test checks this. If it does not fit, the panel widens and the spec changes, never the name.
- **The shape preview** is `Widget::shape`, drawn from the curve function. Across, the input `in` runs from -1 to 1. Up, the curve's output for that input at the current `drive` and `bias` runs from -1 to 1. So turning Drive up shows more of the curve. It is decoration only, and it is hidden from the accessibility tree. Its line takes the audio role's colour, as Dynamics' curve does.
- **The face is "none yet".** The Shaper takes the Transfer curve archetype ([module faces](module-faces.md#the-archetypes)), built in [#951](https://github.com/brylie/LoomDSP/issues/951). Until then the tile's description carries the spoken line.
- **Spoken line:** "Shaper, Saturate. Drive 9 dB, bias 0, mix 100%." In Harmonic it adds the harmonic: "Shaper, Harmonic 3. Drive 0 dB, bias 0, mix 100%."

## Bit Reducer (MT-SHAPE-02)

`loom.shape.reducer`, name "Bit Reducer", category Shaper, family Filters and effects. **(Q11)**

| | |
|---|---|
| Inputs | `in` (audio, `PerChannel`, default 0) |
| Outputs | `out` (audio, `PerChannel`) |
| Roles | Fills `loom.role.effect`: `in`, `out`, and `mix`. |
| Panel | See [Bit Reducer panel](#bit-reducer-panel) |

| Parameter | Label | Range | Default | Mapping and notes |
|---|---|---|---|---|
| `bits` | Bits | 1 to 24 | 8 | Linear, not whole: the step is `q = 2^(1 - bits)`, so a turn of the knob moves smoothly |
| `rate` | Rate | 20 Hz to 96 kHz | 8 kHz | Logarithmic. At or above the sample rate, every sample is taken |
| `jitter` | Jitter | 0 to 100% | 0% | Linear |
| `dither` | Dither | 0 Off, 1 On | Off | Choice |
| `smooth` | Smooth | 0 Off, 1 On | Off | Choice **(Q8)** |
| `mix` | Mix | 0 to 1 | 1 | Linear blend |
| `output` | Output | -24 to 24 dB | 0 dB | |

### Bit Reducer rules

17. **Rate comes first, then bits**, as in a converter: a sample is taken, then rounded.
18. **Rate holds a sample.** A phase `p` grows by a step `s` each frame, where `s` is `rate / f_s`, at most 1 ([rule 20](#bit-reducer-rules) sets it with jitter). When `p` reaches 1, it loses 1, and the module takes the input of that frame and holds it. With `s` at 1, every frame is taken. *Why at most 1:* a larger step would leave `p` above 1 after losing 1, so it would grow without end. *Why a phase:* the rate is in hertz, so it sounds the same at 44.1 and 96 kHz, and any rate works, not only whole divisions of the sample rate. *What it adds:* a taken sample lands on a whole frame, so its time is off by up to one frame. That adds a little noise of its own, which is part of the sound.
19. **Bits round to the nearest step.** `y = q × round(x / q)`. Silence stays silence. Values beyond ±1 are rounded too and not clipped. *Why round, not floor:* rounding has a step at 0, so silence gives 0 and a quiet signal does not gain an offset. *Why no clip:* cables are never clipped; a Shaper before it clips when that is wanted.
20. **Jitter moves each hold time.** At each taken sample, the next phase step is `s = min(1, rate / f_s × (1 + 0.5 × jitter × r))`, with `r` from -1 to 1. So at 100% a hold lasts between 2/3 and 2 times its length.
21. **Dither adds triangular noise before rounding,** the sum of two uniform values from `-q/2` to `q/2`. *Why:* it turns the distortion of rounding into a steady noise that does not follow the signal (Lipshitz, Wannamaker, and Vanderkooy 1992). With it on, silence comes out as noise at the step size.
22. **Jitter and dither have fixed internal seeds,** the same on both sides and in every voice. There is no Seed parameter, as the catalogue gives no Seed trait. *Why the same on both sides:* the holds of the two sides then fall on the same frames, so the image holds still.
23. **Smooth puts a low-pass after the hold.** A 12 dB/octave Butterworth low-pass (SVF, Q 0.707) at `0.45 × rate`, held between 20 Hz and `0.45 × f_s`. It moves only when the cutoff moves by more than 0.1%. Turning Smooth on or off crossfades the filtered and plain signals over 10 ms. Turning Dither on or off switches at once: the noise it adds or takes away is at most one step. *Why:* it removes the steps of the hold, so the sound is duller and closer to an early sampler's.
24. **The folded images are the sound,** so no anti-aliasing is used ([rule 7](#aliasing)).
25. **`reset` sets the phase to 1, so the next frame is taken,** restarts both random streams from their seeds, and clears the filter. Block-size invariant.
26. **Spoken line:** "Bit Reducer. 8 kHz, jitter 0%, 8 bits, mix 100%." The face is "none yet". **(Q9)**

### Bit Reducer panel

**Sibling: Dynamics**, for its Match toggle beside knobs and its Mix and Output, and the Shaper, for the knob columns. It has no shape preview: a still picture of a stepped wave would only repeat Bits and Rate, and a module with no useful result has no preview ([panel widgets](panel-widgets.md#read-only-shape-preview)). The panel is **11 × 8**.

| Widget | Kind | Place | Size |
|---|---|---|---|
| Dither | toggle | (2, 0) | 3 × 2 |
| Smooth | toggle | (6, 0) | 3 × 2 |
| Rate | knob | (0, 2) | 3 × 3 |
| Jitter | knob | (4, 2) | 3 × 3 |
| Bits | knob | (8, 2) | 3 × 3 |
| Mix | knob | (2, 5) | 3 × 3 |
| Output | knob | (6, 5) | 3 × 3 |

- **The toggles come first,** where the panel would put its choices ([panel layout](panels.md#panel-layout), rule 2). They sit over the columns of Mix and Output, so the top and bottom rows line up. **(Q8)**
- **The play row** is in the order the sound happens ([panel layout](panels.md#panel-layout), rule 3): a sample is taken (Rate, and Jitter, which moves when), then rounded (Bits).

## Ring Modulator (MT-SHAPE-03)

`loom.shape.ring`, name "Ring Modulator", category Shaper, family Filters and effects. **(Q11)**

| | |
|---|---|
| Inputs | `in` (audio, `PerChannel`, default 0), `mod` (audio, `PerChannel`, switched: its own sine when nothing reaches it) |
| Outputs | `out` (audio, `PerChannel`) |
| Roles | Fills `loom.role.effect`: `in` and `out`. It has no `mix`; `blend` does that job. |
| Panel | See [Ring Modulator panel](#ring-modulator-panel) |

| Parameter | Label | Range | Default | Mapping and notes |
|---|---|---|---|---|
| `blend` | Blend | 0 to 1 | 1 | Linear. 0 is the input alone, 0.5 amplitude modulation, 1 ring modulation. Value text: "Dry", "AM", "Ring" at those points, a percentage between. **(Q10)** |
| `frequency` | Frequency | 0.1 Hz to 20 kHz | 100 Hz | Logarithmic. The own sine's frequency. Shown always ([rule 29](#ring-modulator-rules)) |

### Ring Modulator rules

27. **The output:** `out = in × (1 - blend + blend × m)`, where `m` is the `mod` input or the own sine.
   - At blend 0 it is the input, exactly.
   - At 0.5 it is `in × (0.5 + 0.5 m)`: amplitude modulation at full depth. For two sines, the input's own frequency stays at -6 dB, and the sum and difference frequencies come in at -12 dB each.
   - At 1 it is `in × m`: only the sum and difference frequencies, at -6 dB each.
   - *Why one blend:* the three are one line, so one knob moves smoothly from dry through tremolo-like modulation to a metallic ring.
28. **`mod` is a switched input** (ADR-0043, rule 3). When nothing reaches it, `m` is the module's own sine, `sin(2π φ)`, with `φ` a phase that grows by `frequency / f_s` each frame. The module asks `io.uses_default` on `mod`, as Dynamics does for its sidechain, so a voice past a narrower bundle also gets the own sine. When a cable reaches it, the cable is `m`.
    - **The switch fades over 5 ms in the module.** When `uses_default` changes, `m` moves in a straight line from the old source to the new one over 5 ms, with both running. The own sine keeps running while a cable is in, so it is ready. *Why its own fade:* the engine's fade on a cable change ([live patching, rule 9](live-patching.md#rules)) moves the input's value from the cable to the port's default, 0. The module would then step from that ramp to the own sine.
    - The registry-wide normals test lists it with this reason. *Why:* the catalogue asks for a ring modulator that works with one cable, and a slow sine on it is tremolo. *Why not an own-phase `phase` input:* nothing else in this module reads a phase, and the own sine is only for convenience. A cable from an oscillator is the way to follow a note. **(Q10)**
29. **`frequency` stays shown with a cable in `mod`.** A panel cannot hide a control by a cable's presence (ADR-0030 hides only by a mode). Its description says it sets the own sine.
30. **No anti-aliasing.** A product of two signals has the sum of their frequencies. If `f_in + f_mod` passes `f_s / 2`, it folds back. With the own sine at 1 kHz at 48 kHz, only input content above 23 kHz folds. *Why:* the fix is oversampling, which waits for #538 ([rule 1](#rules-for-all-four)).
31. **The own sine's phase starts at 0** at `new` and `reset`, in each copy. So two runs are identical. A voice's copy does not restart on a note: it runs freely, as an oscillator does.
32. **Bound:** `|out| ≤ |in| × (|1 - blend| + blend × |m|)`. With the own sine it is at most `|in|`.
33. **Spoken line:** "Ring Modulator, ring. Own sine 100 Hz." With a cable: "Ring Modulator, AM. Modulated by Saw." The face is "none yet". **(Q9)**

### Ring Modulator panel

**Sibling: Multiply** (`loom.math.mul`), whose job it shares, and SVF, for two knobs on one row. The panel is **7 × 3**.

| Widget | Kind | Place | Size |
|---|---|---|---|
| Blend | knob | (0, 0) | 3 × 3 |
| Frequency | knob | (4, 0) | 3 × 3 |

- The ports `in` and `mod` are on the left edge, in that order, and `out` on the right.
- **Knobs are 4 units apart,** so "Frequency" fits beside "Blend".

## Drive (MT-FX-14)

`loom.fx.drive`, name "Drive", category Effects, family Filters and effects.

A finished effect: a filter before, a curve, a filter after, and level match, set by one Mode list. It uses the Shaper's curves and its antiderivative method from `loom-dsp`. **(Q12)**

| | |
|---|---|
| Inputs | `in` (audio, `PerChannel`, default 0) |
| Outputs | `out` (audio, `PerChannel`) |
| Roles | Fills `loom.role.shaper` (`in`, `out`, `drive`, `mix`) and `loom.role.effect` (`in`, `out`, `mix`). |
| Panel | See [Drive panel](#drive-panel) |

| Parameter | Label | Range | Default | Mapping and notes |
|---|---|---|---|---|
| `mode` | Mode | the six modes below | Overdrive | Choice |
| `drive` | Drive | 0 to 1 | 0.4 | Linear. A gain from 0 dB up to the mode's most, even in dB |
| `lowcut` | Low cut | 20 Hz to 1 kHz | 80 Hz | Logarithmic. A 12 dB/octave high-pass before the curve. *Why before:* bass that is cut before the curve does not muddy the harmonics |
| `tone` | Tone | -1 to 1 | 0 | Linear. The Delay's Tone, after the curve |
| `match` | Match | 0 Off, 1 On | On | Choice. The Shaper's static match ([rule 12](#shaper-rules)), from the mode's curve, with the voicing filter before it counted as its gain at 1 kHz. The filters after it are not counted, so a dark mode is a little quieter |
| `mix` | Mix | 0 to 1 | 1 | Linear blend |
| `output` | Output | -24 to 24 dB | 0 dB | |

### Modes

Each mode is a curve, a bias, the most drive, and a fixed voicing: a peak filter before the curve and a low-pass after it. These numbers are the spec's own, from the curves' theory and from listening, not from any product. **(Q12)**

| # | Mode | Curve | Bias | Most drive | Before the curve | After the curve |
|---|---|---|---|---|---|---|
| 0 | Overdrive | Soft clip | 0 | +30 dB | +4 dB peak at 800 Hz, Q 0.7 | low-pass at 6 kHz |
| 1 | Distortion | Hard clip | 0 | +40 dB | +6 dB peak at 1.2 kHz, Q 0.7 | low-pass at 5 kHz |
| 2 | Fuzz | Hard clip | 0.3 | +48 dB | none | low-pass at 4 kHz |
| 3 | Tube | Saturate | 0.2 | +30 dB | none | low-pass at 9 kHz |
| 4 | Tape | Saturate | 0 | +24 dB | +6 dB high shelf at 3 kHz | -6 dB high shelf at 3 kHz, low-pass at 12 kHz |
| 5 | Warm | Saturate | 0.1 | +12 dB | none | none |

- *Why a bias in Fuzz, Tube, and Warm:* an off-centre curve clips one side of the wave first, which adds even harmonics.
- *Why Tape's shelves:* treble is raised before the curve and lowered after it by the same amount, so loud treble saturates first, and a quiet signal passes flat.
- **A change of mode crossfades over 10 ms,** as the Shaper's curve does.
- **Spoken line:** "Drive, Overdrive. Drive 12 dB, low cut 80 Hz, mix 100%." The face is "none yet". **(Q9)**

### Drive panel

**Sibling: the Shaper.** It has the same grid, so the two tiles read as one family, and a player who swaps one for the other in a Shaper slot finds Drive, Tone, Mix, and Output in the same places. The panel is **11 × 14**.

| Widget | Kind | Place | Size |
|---|---|---|---|
| Shape preview "Curve", bound to `out` | shape, decoration | (0, 0) | 11 × 5 |
| Mode | select list, `.wide(8)` | (0, 6) | 8 × 2 |
| Match | toggle | (8, 6) | 3 × 2 |
| Drive | knob | (0, 8) | 3 × 3 |
| Low cut | knob | (4, 8) | 3 × 3 |
| Tone | knob | (8, 8) | 3 × 3 |
| Mix | knob | (2, 11) | 3 × 3 |
| Output | knob | (6, 11) | 3 × 3 |

- **Low cut takes Bias's place.** Drive has no Bias knob, because each mode sets its own.
- **The shape preview** draws the mode's curve, as the Shaper's does, with its bias. The voicing filters are not drawn, because a transfer curve cannot show a filter.

## The new-module checklist

The answers to the [checklist for a new module](visual-system.md#checklist-for-a-new-module), for all four:

1. **Anatomy:** header, ports, a shape preview where the module has one, then controls, as each panel table gives them.
2. **Face:** "none yet" for all four. The Shaper takes the Transfer curve, and the others the archetypes of **(Q9)**.
3. **Traits and family:** the catalogue's traits, as the header lists them. The family is Filters and effects, which gives the family icon.
4. **Spoken line:** written first, in each module's rules, and carried in the tile's description until the face is built.
5. **Handles:** none until the faces are built.
6. **Reduced motion:** nothing moves. A shape preview changes only when a parameter changes, so it needs no other form.
7. **Tokens:** the existing ones only. The audio role's colour for the preview's line, as on Dynamics, and the knob, list, and toggle tokens. No new token.

## Help pages and explainers

- **Help pages:** one for each module in `docs/modules/`, from `mise run help-pages`, with notes below the marker: what each curve or mode sounds like, the full-scale rule for Harmonic, why Match is on, and that aliasing is the Bit Reducer's sound.
- **Example patches:** one per module: a saturated bass (Shaper), a crushed drum loop (Bit Reducer), a bell from a ring-modulated sine (Ring Modulator), and an overdriven lead (Drive).
- **Explainer, "Distortion and aliasing"** (`docs/learn/distortion-and-aliasing.md`, new): why a curve makes harmonics, odd and even harmonics and symmetry, why harmonics above half the sample rate fold back, the antiderivative method and oversampling with this spec's numbers, Chebyshev curves, and bit and rate reduction with dither.
- **Explainer, "Ring and amplitude modulation"** (`docs/learn/ring-modulation.md`, new): sum and difference frequencies, why ring modulation removes the input's own pitch, and how amplitude modulation keeps it.
- Both are linked from this spec's header and from the code. **(Q13)**

## Acceptance criteria

- [ ] Each module registers in `ALL`, passes `panels_follow_the_spec`, `parameters_in_hz_and_seconds_are_logarithmic`, and the named-choice test, fills its roles, and builds for `wasm32-unknown-unknown`. (test)
- [ ] Each curve's antiderivative is right: `F'(x) = f(x)` within 1e-4 at 1000 points from -8 to 8, by central differences, for every curve and every `harmonic`. (unit test)
- [ ] A slow input matches the plain curve: a 20 Hz sine at amplitude 0.5 and drive +12 dB, each curve, within 1e-3 of `f`. (unit test)
- [ ] Less aliasing: with sines at 1 kHz and 5 kHz, amplitude 0.5, at 48 kHz, the folded-back power is at least 4.5 dB below the plain curve's for Saturate at +24 dB and for Soft clip, Hard clip, and Fold at +12 dB. (unit test)
- [ ] Harmonic: a cosine at amplitude 1, drive 0, gives its `n`th harmonic with every other at least 60 dB down, DC aside, for `n` from 2 to 8, at 200 Hz and 48 kHz. (unit test)
- [ ] Silence: zeros in give exact zeros out from the Shaper for every curve at `bias` 0, from the Bit Reducer with dither off, and from the Ring Modulator. With `bias` 0.5, the Shaper's DC is below -90 dB after 1 s. (unit test)
- [ ] Match: with `match` on, a 1 kHz sine at -6 dBFS keeps its RMS level within 0.5 dB from drive 0 to 1 for every Shaper curve, and within 1.5 dB for every Drive mode at Low cut 20 Hz and Tone 0. (unit test)
- [ ] A change of curve or mode while a sine plays gives no step larger than the largest step of either curve alone. (unit test)
- [ ] Bit Reducer: at 8 bits with dither off, every output is a multiple of 2⁻⁷. At 1 kHz rate and jitter 0, the output changes at most once per 48 frames at 48 kHz. At 24 bits and a rate of 96 kHz at 48 kHz, the output equals the input within 2⁻²³. (unit test)
- [ ] Ring Modulator: with sines at 300 Hz in and 1 kHz on `mod`, blend 1 gives 700 Hz and 1.3 kHz with every other component at least 80 dB down; blend 0.5 gives 300 Hz at -6 dB and the sidebands at -12 dB, within 0.1 dB; blend 0 gives the input exactly. With `mod` unconnected, `m` is the own sine. (unit test)
- [ ] The normals test lists `mod` as a switched input with its reason. (test)
- [ ] Bounded: full-scale noise for 10 s at drive 1, `output` +24 dB, every curve and mode: every sample is finite and within the bound the build pull request states. (unit test)
- [ ] One reference render per curve and per mode, and one for each of the Bit Reducer and the Ring Modulator, identical at block sizes 1, 77, and 512. (test)
- [ ] `tests/no_alloc.rs`: every module, while every parameter changes, allocates nothing, and Drawn's curve swap allocates nothing. (test)
- [ ] `param_glide`, `copy_state_from`, and the normals tests pass for each module. (test)
- [ ] The shape preview is not in the accessibility tree, and each tile's description holds its spoken line. (unit test)
- [ ] Each panel matches its table: every widget at its place and size, and the rows that close up land where the spec says (registry test on the descriptor).
- [ ] For each build pull request, the module's sheet and its sibling's sheet are drawn at the head sent for review and judged in the picture review ([module view](../dev/module-view.md)). (check)
- [ ] A help page for each, the catalogue status, and the example patches. (checks)

## Out of scope

- **Oversampling** (the Quality trait, TR-06) waits for #538. **(Q1)**
- **The faces** are built in #951.
- **Drawn's editor** is #281. Drawn is built after it ([rule 14](#shaper-rules)).
- **A diode ring modulator,** whose own nonlinearity colours the product. It would be a Character choice, and the catalogue gives this entry no traits.
- **A pitch input for the Bit Reducer's rate** or for the Ring Modulator's own sine. Assignments move both, and an oscillator into `mod` follows a note.
- **The Subharmonic generator** (MT-SHAPE-04), the Exciter (MT-FX-13), and Amp and cabinet (MT-FX-12) have their own entries.

## Sources

1. J. D. Parker, V. Zavalishin, and E. Le Bivic, "Reducing the Aliasing of Nonlinear Waveshaping Using Continuous-Time Convolution", *Proc. 19th Int. Conf. Digital Audio Effects (DAFx-16)*, Brno, 2016. Eq. 9 (first-order antiderivative anti-aliasing), eq. 10 and section 2.3 (nearly equal samples), section 4 (half a sample of delay), eq. 20 (`ln cosh`). Read for `loom_dsp::shaper::Tanh` ([DSP algorithms](dsp-algorithms.md)).
2. M. Le Brun, "Digital Waveshaping Synthesis", *J. Audio Eng. Soc.*, vol. 27, no. 4, pp. 250-266, 1979. Not read: the property used, `T_n(cos θ) = cos(nθ)`, is the definition of the Chebyshev polynomials, and the antiderivative follows from it.
3. U. Zölzer (ed.), *DAFX: Digital Audio Effects*, 2nd ed., Wiley, 2011. Not read. Named by #991 for drive; no rule here rests on it yet. **(Q12)**
4. S. P. Lipshitz, R. A. Wannamaker, and J. Vanderkooy, "Quantization and Dither: A Theoretical Survey", *J. Audio Eng. Soc.*, vol. 40, no. 5, pp. 355-375, 1992. Not read: triangular dither of two steps' width is used as it is commonly described.
5. J. F. Kaiser, "Nonrecursive Digital Filter Design Using the I0-sinh Window Function", *Proc. IEEE ISCAS*, 1974. The length estimate for the latency figure, as `loom_dsp::resample` uses it.
6. The simulation behind every aliasing and level figure here: `e-991-sim.py`, with the open questions. It moves into `docs/research/` or the build's tests when the spec is agreed. **(Q13)**
