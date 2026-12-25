# Shapers and Drive Specification

Four modules that add harmonics and grit: the Wave Shaper (`MT-SHAPE-01`), the Bit Reducer (`MT-SHAPE-02`), the Ring Modulator (`MT-SHAPE-03`), and Drive (`MT-FX-14`).

- **Kind:** living specification.
- **Status:** Agreed, M3. Every question raised in review is settled under [Decisions](#decisions).
- **Decision behind it:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room), [ADR-0020](../adr/0020-inferred-channel-count.md) (stereo ports), [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md) (hidden controls), [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `kudelma-dsp`), [ADR-0043](../adr/0043-unpatched-means-normalled.md) (normals and switched inputs), [ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md) (what an unplugged input says), [ADR-0078](../adr/0078-a-parameter-with-no-choices-can-say-what-an-input-plays-unplugged.md) (the Ring Modulator's Frequency says it).
- **Use case and requirements:** [FR-LIB-09](../product/requirements.md#5-module-library-lib), [NFR-RT-01](../product/non-functional-requirements.md#real-time-safety-rt), [NFR-SND-04](../product/non-functional-requirements.md#sound-quality-and-determinism-snd). Catalogue: MT-SHAPE-01, MT-SHAPE-02, MT-SHAPE-03, MT-FX-14; traits Character, Quality, Mix and output.
- **Background:** [Distortion and aliasing](../learn/distortion-and-aliasing.md) and [Ring and amplitude modulation](../learn/ring-modulation.md). The figures come from the research snapshot [Shapers: aliasing, level, and match figures](../research/2026-12-06-shaper-aliasing-and-match.md), with its script.
- **Prior art:** guitar pedals, tape machines, early digital samplers, and ring modulators, named only to explain an idea. Each module is designed from its purpose and the sources under [Sources](#sources).
- **Issues:** [#991](https://github.com/brylie/LoomDSP/issues/991). Related: [#767](https://github.com/brylie/LoomDSP/issues/767) (empty Shaper slots), [#281](https://github.com/brylie/LoomDSP/issues/281) (curve editor), [#538](https://github.com/brylie/LoomDSP/issues/538) (latency), [#951](https://github.com/brylie/LoomDSP/issues/951) (faces).
- **Code:** the curves, their antiderivatives, and the method are `kudelma_dsp::shaper` (`crates/kudelma-dsp/src/shaper.rs`), which the Delay's Tape mode also uses. The match table and Drive's mode settings are `kudelma_dsp::shaper::match_table` (`crates/kudelma-dsp/src/shaper/match_table.rs`, with the generated rows in `match_table/rows.rs`). Tone is `kudelma_dsp::filter::tone`. The Wave Shaper is `crates/kudelma-modules/src/distort/shaper.rs`. The hold, the rounding, and the dither are `kudelma_dsp::reduce` (`crates/kudelma-dsp/src/reduce.rs`), and the Bit Reducer is `crates/kudelma-modules/src/distort/reducer.rs`. Drive is `crates/kudelma-modules/src/distort/drive.rs`, and the fade between two settings that the Wave Shaper and Drive share is `crates/kudelma-modules/src/fade.rs`. A span in dB that follows another parameter is `DbSpan` in `kudelma-core` ([rule 41](#drive-rules)). The Ring Modulator is `crates/kudelma-modules/src/fx/ring.rs`, as IDs follow their categories ([port and parameter text, Module IDs and categories](port-and-parameter-text.md#module-ids-and-categories)). A module's source file need not sit in a folder named for its slug (ADR-0075).

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

> My bass is too clean. I put a Wave Shaper after it, choose Saturate, and turn Drive up until it growls. It does not jump in level, because level match is on. For a hollow, bell-like tone I choose Harmonic 3, set Drive to 0, and feed it a full-scale sine. On the drums I put a Bit Reducer at 6 bits and 8 kHz. Then I ring-modulate a pad with a slow sine and it wobbles, and with a fast one it turns metallic.

## Rules for all four

The [rules for M1 modules](p1-modules.md#rules-for-all-modules-here) apply.

1. **No lookahead and no delay line.** None of the four reads ahead or keeps a buffer of past input to play later, as [Dynamics, rule 1](dynamics-eq-crossover.md#rules-for-all-three) means. Their filters, the Bit Reducer's hold, and the antiderivative method's half sample ([rule 7](#aliasing)) still shift the signal a little, as any filter does. *Why:* [#538](https://github.com/brylie/LoomDSP/issues/538) is not built, so a branch with a delay line would comb-filter against a parallel one.
2. **Algorithms live in `kudelma-dsp`,** following [DSP algorithms](dsp-algorithms.md), each with a row there. The modules reuse what exists: `filter::DcBlocker`, `filter::eq::Section`, `filter::svf`, `phase::Phasor`, `oscillator::sine`, `blend::MemberFade`, the random stream, and `kudelma_rt::Smoothed`. The shape preview calls the same curve function as the audio. *Why:* one copy of each algorithm, tested once, and a preview that shares the math cannot disagree with the sound.
3. **A bad input is 0 for that frame, and a finite input past 1e15 is held there,** as Dynamics does ([rule 3](dynamics-eq-crossover.md#rules-for-all-three)). *Why:* cables are never clipped, so huge values arrive, and a curve's antiderivative must stay finite.
4. **Every parameter can be modulated at audio rate.** Continuous parameters are smoothed over 10 ms, as on the Delay and the Reverb. A choice switches at once, softened as each module's rules say. Every smoother steps once per frame, so each module is block-size invariant.
5. **`audio` ports run per channel** ([stereo, rule 4](stereo.md#rules)). A stereo cable makes two copies, and a voice bundle one copy per voice. *Why:* a Wave Shaper is a part of a voice ([Drum voice](../product/module-catalogue.md), MT-SRC-09). A `Stereo` port would make every voice after it stereo.
6. **Tone is shared.** The Wave Shaper and Drive use the Delay's Tone ([delay, rule 18](delay-effect.md#tone)): below 0 a low-pass from 20 kHz down to 1 kHz, above 0 a high-pass from 20 Hz up to 1 kHz, exact at 0, with the value text "Dark 40%", "Flat", and "Thin 40%" on the knob. It lives in `kudelma-dsp` (`filter::tone`), and the Delay uses the same code. *Why:* three modules with one control should mean one thing. Tone never boosts treble: positive Tone thins the bass.

### Aliasing

7. **Every Wave Shaper curve uses first-order antiderivative anti-aliasing** (Parker, Zavalishin, and Le Bivic 2016, eq. 9 and eq. 10). It runs in `f64`.
   - **The output:** `y_n = (F(u_n) - F(u_(n-1))) / (u_n - u_(n-1))`, where `F` is the curve's antiderivative and `u` the curve's input. When the two inputs are within 10⁻⁵ of each other, it is `f((u_n + u_(n-1)) / 2)`. The memory is the last input. `F` of it is computed again whenever `F` changes ([rule 11](#wave-shaper-rules)). After `new` and `reset`, the memory takes the first input it sees, so the first frame gives `f` of that input. A caller may start the memory from a given value, as the Delay's Tape stage starts from 0.
   - **The clamp:** the result is limited to the curve's whole range, with one min and one max: -1 to 1 for Saturate, Soft clip, Hard clip, Fold, and an odd Harmonic; 0 to 1 for Rectify and Half rectify; 0 to 2 for Harmonic 2 and 6; and -2 to 0 for Harmonic 4 and 8. In exact arithmetic the result is the mean of `f` over the line between the two inputs, so it already lies there. *Why:* rounding can still carry the quotient a little past the range. The input is formed in `f32`, so two different inputs are at least one `f32` step apart at any size, and the quotient passes the range by at most about 2⁻²⁹ times the curve's slope, below the `f32` step. The clamp makes the range hold by construction, which the bounds of rules 15 and 39 rest on.
   - **What it gives** (the research snapshot, finding 4): at +12 dB of drive the method cuts the folded power by 4.6 to 18 dB for every curve, with 1 kHz and 5 kHz sines at amplitude 0.5 at 48 kHz. At +36 dB, the top of the Wave Shaper's range, it cuts it by 7 to 17.5 dB, except Fold at 5 kHz, where it gains nothing and the folded power is above the harmonics. For example, Hard clip at +12 dB with a 1 kHz sine: -47.3 dB plain, -54.4 dB with the method. Saturate at +24 dB with a 5 kHz sine: -13.5 dB plain, -19.6 dB with it. Fold, Rectify, and the even Harmonics alias heavily above +24 dB on a bright input, whatever the method.
   - **What it costs:** half a sample of delay, and a treble loss at low levels, where the method is the average of two samples: `cos(π f / f_s)`. At 48 kHz that is -0.47 dB at 5 kHz, -2.0 dB at 10 kHz, and -5.1 dB at 15 kHz. At 96 kHz, -0.47 dB at 10 kHz. It costs one more evaluation of `F` per sample.
   - *Why this and not oversampling:* oversampling cuts much more aliasing on the gentle curves. Twice the rate with ideal filters gives Hard clip at +12 dB with a 1 kHz sine -62.3 dB, and four times -75.0 dB. But it needs filters, and linear-phase ones at 2× add about 34 samples of latency at 48 kHz, 0.7 ms, for the filters up and down together (Kaiser's length estimate for 90 dB, with the band from 20 to 28 kHz at 96 kHz). Minimum-phase filters add a few samples that vary with frequency, which still comb-filter against a parallel dry path. Rule 1 rules out both until #538. Oversampling, the Quality trait (TR-06), is not built yet: it waits for #538.
   - **The Bit Reducer and the Ring Modulator use no anti-aliasing.** In the Bit Reducer the folded images are the sound. In the Ring Modulator, products alias only when `f_in + f_mod` passes half the sample rate ([rule 33](#ring-modulator-rules)).

## Wave Shaper (MT-SHAPE-01)

`core.distort.wave-shaper`, name "Wave Shaper", category Distortion, family Filters and effects. Description: "Bends a signal through a curve to add harmonics."

| | |
|---|---|
| Inputs | `in` (audio, `PerChannel`, default 0), label "Input" |
| Outputs | `out` (audio, `PerChannel`), label "Output" |
| Roles | Fills `core.role.shaper`: `in`, `out`, `drive`, and `mix` by name. |
| Data | None. Drawn's `drawn` curve slot is not built yet: it waits for #281 ([rule 14](#wave-shaper-rules)). |
| Panel | See [Wave Shaper panel](#wave-shaper-panel) |

### Curves

`curve` is a select list of seven names. [Choices go by name](port-and-parameter-text.md#choices-go-by-name), so a patch keeps its curve when Drawn joins the list as the eighth. Each curve `f` has slope 1 at 0, except Harmonic, so a quiet signal passes at its own level.

| # | Curve | `f(x)` | Antiderivative `F(x)` | Its sound |
|---|---|---|---|---|
| 0 | Saturate | `tanh(x)` | `ln cosh(x)`, as `\|x\| + ln(1 + e^(-2\|x\|)) - ln 2` | Smooth. Odd harmonics that fall away fast. |
| 1 | Soft clip | `x - (4/27) x³` for `\|x\| ≤ 1.5`, `±1` beyond | `x²/2 - x⁴/27` inside, `\|x\| - 0.5625` beyond | A rounded top. Mostly the third harmonic until it clips. |
| 2 | Hard clip | `x` for `\|x\| ≤ 1`, `±1` beyond | `x²/2` inside, `\|x\| - 0.5` beyond | A flat top. Many odd harmonics. |
| 3 | Fold | `x` reflected at ±1, again and again | Periodic, with period 4 ([rule 9](#wave-shaper-rules)) | Each fold adds a new bend, so more drive gives a brighter, moving tone. |
| 4 | Rectify | `\|c(x)\|`, `c` the Hard clip | `c\|c\|/2 + \|c\|(x - c)` | An octave up on a sine. Even harmonics. |
| 5 | Half rectify | `max(c(x), 0)` | `d²/2 + max(x - 1, 0)`, with `d` the clip of `x` to 0 to 1 | Half the wave. Even and odd harmonics. |
| 6 | Harmonic | `T_n(c(x)) - T_n(0)`, `T_n` the Chebyshev polynomial of degree `n = harmonic` | `∫T_n(c) + T_n(sign x)(x - c) - T_n(0) x` ([rule 10](#wave-shaper-rules)) | A full-scale sine at Drive 0 comes out as its `n`th harmonic. |

A curve's **corners** are where `f` has a kink: ±1 for Hard clip, Harmonic, and the clip inside Rectify and Half rectify; ±1.5 for Soft clip; 0 for Rectify and Half rectify; and the odd whole numbers for Fold.

### Parameters

| Parameter | Label | Range | Default | Mapping and notes | Shown in |
|---|---|---|---|---|---|
| `curve` | Curve | the seven curves above | Saturate | Choice | All |
| `drive` | Drive | 0 to 1 | 0.25 | Linear. A gain from 0 to +36 dB, even in dB: `g = 10^(36 × drive / 20)`. No unit, as the Shaper role's `drive` and Ladder's. Value text in dB, `36 × drive` rounded to whole dB: "+9 dB" at 0.25, "0 dB" at 0 | All |
| `bias` | Bias | -1 to 1 | 0 | Linear. Added after the drive gain, before the curve, so the curve is used off centre | All |
| `harmonic` | Harmonic | 2 to 8 | 3 | Integer. Description: "Which harmonic a full-scale sine becomes, with Drive at 0 dB." | Harmonic |
| `tone` | Tone | -1 to 1 | 0 | Linear. The shared Tone ([rule 6](#rules-for-all-four)), with its value text | All |
| `match` | Match | 0 Off, 1 On | On | Toggle. Level match ([rule 12](#wave-shaper-rules)). Description: "Turns the result to the loudness of the input, so you compare the sound and not the level. Keeps a -6 dB sine at the same level. A quiet signal can still get louder. A full-scale signal comes out quieter." | All |
| `mix` | Mix | 0 to 1 | 1 | Linear blend ([rule 13](#wave-shaper-rules)). No unit, as the Wave Shaper and Effect roles' `mix` | All |
| `output` | Output | 0 to 3.98, shown as −∞ to +12 dB | 1 (0 dB) | | All |

Output is saved as a gain and shown in decibels, as on the Bit Reducer and the Drive ([ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md)). The Wave Shaper, the Bit Reducer, and the Drive are at version 2.

`harmonic` is hidden in every curve but Harmonic, and the inspector still lists it with its reason ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)).

### Signal path

For each sample:

1. **Drive:** `u = g × in + bias`, with the smoothed gain and bias.
2. **Curve:** `w = A_f(u) - A_f(bias)`, where `A_f` is the antiderivative method ([rule 7](#aliasing)) applied to each sequence, `u` and the smoothed bias, each with its own memory.
3. **Match:** times the match gain `m` ([rule 12](#wave-shaper-rules)), which moves to 1 with `match` off. During a curve change each side of the fade has its own `m` ([rule 11](#wave-shaper-rules)).
4. **DC blocker:** a first-order high-pass at 5 Hz, `filter::DcBlocker`, as the output safety's ([output safety, rule 5](output-safety.md#rules)).
5. **Tone:** the shared Tone.
6. **Out:** `out = output × ((1 - mix) × in + mix × wet)`.

### Wave Shaper rules

8. **Silence in gives silence out, at every bias and for every curve.** With no input, `u` is the bias, so step 2 computes the same values in the same order twice, and `w` is exactly 0, while the bias moves and on the first frame after `reset` too. With a still bias, `A_f(bias)` is exactly `f(bias)`, so it costs one more evaluation of `F` per frame only while the bias moves. Harmonic also subtracts `T_n(0)` inside `f`, so each curve's `f(0)` is 0. *Why:* a shaper on a silent channel must stay silent, and bias is for shifting the harmonics, not for adding an offset. Subtracting plain `f(bias)` would not do: the method is half a sample late, so a moving bias would leak. For a bias of amplitude 0.5 on a 1 kHz sine that is -30 dB or more on the plain curves, and more on Harmonic: about -20 dB for 3 and -12 dB for 8.
   - **An even curve makes a DC part that follows the level.** A rectified sine at full scale has a mean of 2/π, and T2 of one has a mean of 1. The DC blocker removes it with its 32 ms time constant, so a loud note that starts at once is heard with a soft thump. *Why it stays:* it is what an even curve does to a signal, and a faster blocker would cut real bass.
   - **The blocker also acts on control signals.** The Wave Shaper is for audio. To shape an LFO or an envelope, use Remap or Math.
9. **Fold reflects at ±1.** With `v = (u + 1) mod 4`, `f` is `v - 1` for `v < 2` and `3 - v` above. Its antiderivative is periodic, with no drift: `G(v) = v²/2 - v` for `v < 2`, and `3(v - 2) - (v² - 4)/2` above. *Why reflection:* it is what fold means in Phase Wrap and Fold (MT-PHASE-08), so one word keeps one meaning. *Why the antiderivative is periodic:* each period of `f` has a mean of 0, so `F` never grows with `u`, and stays exact for a large drive.
10. **Harmonic picks a harmonic of a full-scale sine.** `T_n(cos θ) = cos(nθ)`, the definition of the Chebyshev polynomials, so a sine at amplitude 1, at Drive 0, comes out as its `n`th harmonic alone.
    - **It holds only at full scale.** A quieter sine gives a mix of lower odd or even harmonics: at amplitude 0.5, T3 gives mostly the fundamental, with the third 19 dB down. A louder one is clipped first by `c`, so it gives many harmonics. Drive pushes the sine past full scale. So the `harmonic` description and the help page say: feed it a full-scale sine, and leave Drive at 0 dB. Amplitude is how this kind of curve is played: it is its brightness control.
    - **The small-signal gain is not 1.** An odd `T_n` has slope `±n` at 0: T3 is `4x³ - 3x`, so a quiet signal comes out 3 times louder and inverted. An even `T_n` has slope 0 there.
    - **The antiderivative:** within the clip, `F(x) = ∫T_n - T_n(0) x`, with `∫T_n = (T_(n+1) / (n + 1) - T_(n-1) / (n - 1)) / 2` for `n ≥ 2`. The `T_n(0) x` term is the subtraction of rule 8. Beyond the clip, `f` is the constant `T_n(±1) - T_n(0)`, so `F` grows in a straight line from its value at ±1.
    - **Why 2 to 8:** a higher `n` puts the harmonic above half the sample rate for ordinary notes: the 16th harmonic of a 2 kHz tone is 32 kHz.
11. **A change of curve is a crossfade over 10 ms.** A change of `curve`, of `harmonic` while Harmonic plays, or of the Drawn data while Drawn plays changes `F`, so each is a curve change. In the other curves `harmonic` changes nothing.
    - Both curves run during the fade, each with its own memories and its own match gain: the fade is of `m_A × w_A` and `m_B × w_B`. The incoming curve takes the running memories, the last `u` and the last bias, and `F` of each is computed again with the new `F`. *Why:* a cached `F(u_(n-1))` from the old curve, divided by a small step, makes a spike of 100 or more. And a match gain read from the new row at once would multiply the old curve by it: from Saturate to Rectify at drive 1 that is a jump of 21.7 dB.
    - The fade is linear: the gains sum to 1. It is `blend::MemberFade` with `Law::Linear`. *Why linear:* two curves of one input are correlated, so their amplitudes add, and an equal-power fade would bulge by up to 3 dB.
    - A change back to the curve fading out turns the fade around from where it is. A change to a third value during a fade waits until the fade ends, and then a new fade starts toward the latest value. That is how `MemberFade` behaves.
12. **Match is static: a gain read from a table, not measured from the signal.**
    - **The gain:** `m = R(x) / R(f(g x + bias) - f(bias) - mean)`, where `x` is a sine at amplitude 0.5 (-6 dBFS) and `R` is its RMS level over one cycle. So a -6 dBFS sine keeps its level as the drive and the curve change.
    - **The table** holds `m` for each curve and each `harmonic` at bias 0, at 257 even steps of `drive`, each from 4,096 points of one cycle. The audio reads it with a straight line between steps drawn in dB, then turns the result into a gain once per frame. It is generated once and checked in as a Rust table, a `static` beside `crates/kudelma-dsp/src/shaper/match_table.rs` (`match_table/rows.rs`), in dB rounded to 1e-6 dB, with Drive's rows ([rule 38](#drive-rules)) beside the Wave Shaper's. Drive's mode settings, the curve, bias, most drive, and the gain of Low cut and the filter before that its rows need, are plain `const` data in the same file, and `distort.rs` reads them. `match_table::build_row` builds a row and allocates nothing, so a control thread can build Drawn's. The writer lives in `kudelma-dsp`'s test code: `KUDELMA_UPDATE_MATCH=1` writes the table, as the style-token export is written. A test builds it again and compares the numbers within 1e-5 dB, because the platform's maths differ in the last bits. Nothing is computed in `new`. `m` is limited to ±24 dB, as Dynamics' Match is.
    - **Turning Match on or off** moves one weight `s` from 0 to 1 or back with `kudelma_rt::Smoothed`, as Dynamics does, over 10 ms here (Dynamics uses 5 ms). Each side of a fade uses it: `m_side = 1 + s × (m_row - 1)`, where `m_row` is that side's gain from the table. So the gain has one meaning during a fade too.
    - **What it holds** (the research snapshot, findings 5 and 6, and the build's own test). Near 100 Hz, a -6 dBFS sine keeps its level within 0.5 dB over the whole drive range for Saturate, Soft clip, Hard clip, Fold, Rectify, and Half rectify, and within 2.6 dB for every Harmonic. Near 1 kHz it holds within 0.5 dB for Saturate, Soft clip, Hard clip, and Half rectify. When a tone's period is a whole number of samples, such as 100 Hz at 48 kHz, the folded parts land on the true harmonics and add together, so the even Harmonics at full drive come out up to 2.5 dB quieter: Harmonic 8 by 2.50 dB and Harmonic 6 by 2.16 dB. At 99.6 Hz, whose period is not, the most is 1.73 dB. The level holds for a low tone. On a bright curve at high drive a high tone comes out quieter, because the method removes what would fold back: at 1 kHz, up to 6.2 dB, and up to 8.2 dB when the period is a whole number of samples, for Fold, Rectify, and the even Harmonics.
    - **At other input levels** it does not hold. With match on, through the plain curve:

      | Curve | Drive | -30 dBFS in | -18 dBFS in | 0 dBFS in |
      |---|---|---|---|---|
      | Saturate | +12 dB | +4.9 dB | +4.4 dB | -4.9 dB |
      | Saturate | +24 dB | +14.8 dB | +10.4 dB | -5.8 dB |
      | Hard clip | +36 dB | +23.0 dB | +11.8 dB | -6.0 dB |
      | Fold | +12 dB | +8.9 dB | +8.9 dB | -5.7 dB |

      Oscillators put out -1 to 1, so an oscillator straight into a Wave Shaper comes out 5 to 6 dB quieter with real drive. A quiet tail at high drive comes out louder.
    - *Why static:* the two copies of a stereo pair, and every voice, get the same gain for the same settings, so the image holds still, as [Dynamics' match](dynamics-eq-crossover.md#out-of-scope) would not in two copies. It is immediate, so a drive turned up while a note plays does not swell for 400 ms. It is deterministic and does not depend on the block size. A fixed gain that follows the drive is a common auto gain on saturators.
    - *Why -6 dBFS:* a higher reference would make a -6 dBFS signal louder, and a lower one would make a full-scale signal louder still. -6 dBFS errs toward quieter for oscillator-level input.
    - *Why on by default,* where Dynamics' Match is off: the Wave Shaper's story is "more drive is more character, not more level", so a newcomer hears the character. Dynamics' Match is for comparing before and after.
    - *With `bias` not 0,* the gain is the one for bias 0.
13. **`mix` is a linear blend.** *Why:* the dry and shaped signals stay close in phase, so their amplitudes add, as in [Dynamics, rule 15](dynamics-eq-crossover.md#mix-and-output). They differ by the method's half sample, the DC blocker, and Tone. At a low level and mix 0.5, the half sample makes the blend `0.75 + 0.25 z⁻¹`: -0.35 dB at 5 kHz, -1.41 dB at 10 kHz, -3.17 dB at 15 kHz, and -5.23 dB at 20 kHz, at 48 kHz. The dry path is not delayed to match, and no shelf makes up the loss: one that is right at a low level is wrong at a high one.
14. **Drawn.** Not built yet: it waits for #281. It is the eighth curve, with a `drawn` curve slot.
    - Drawn reads the curve in `drawn`, with odd symmetry off and both axes from -1 to 1 ([panel widgets, Curve](panel-widgets.md#curve)). Its input is the Hard clip of `u`, so it holds its end values past ±1. Its default data is the straight line `y = x`, so choosing Drawn first passes the signal unchanged.
    - Its antiderivative is summed segment by segment. How a bent segment is read is the curve widget's to define, so #281 is asked for a bend whose integral has a closed form.
    - Its match row is built on the control thread when its data is set, and sent with the data. The audio thread never builds it.
    - The curve editor takes the shape preview's place, at (0, 0), 13 × 5, in a shared place with the preview, each shown by `curve` ([panels, A shared place](panels.md#a-shared-place)). `Widget::shape` takes a plain function and cannot read a data slot, so the preview of Drawn needs a widget change.
15. **Bounds.** Both terms of step 2 lie in the curve's range, from `lo` to `hi` ([rule 7](#aliasing)), for any input and any bias. So `w` lies between `lo - hi` and `hi - lo`, and `|w| ≤ hi - lo`: 2, and 1 for Rectify and Half rectify. `m` is at most 16, the DC blocker's output at most twice its input, and Tone's at most 2.5 times (the sum of the absolute values of its impulse response, at Q 0.707). So `|wet| ≤ 160` for every curve.
16. **`reset` clears the method's memories, the filters, and the crossfade, and snaps every smoother.** `param_glide` gives each smoothed parameter its time, and `copy_state_from` takes over every running state.

### Wave Shaper panel

**Sibling: Dynamics** (`core.fx.dynamics`). It has the same parts in the same order: a shape preview on top, a row of choices, and two rows of knobs. The Wave Shaper should read as its relative. Draw both sheets side by side for the picture review ([module view](../dev/module-view.md)).

Grid places, as `(x, y)` of the top-left corner in grid units, with each kind's own size ([panels, A given size](panels.md#a-given-size)): knob 3 × 3, select list 6 × 2, number 5 × 2, toggle 3 × 2, shape preview its width × 5. The panel is **15 × 12**. The knobs keep a margin of at least one unit on each side, as the Delay's do.

| Widget | Kind | Place | Size | Shown in |
|---|---|---|---|---|
| Shape preview "Shape", bound to `out` | shape, decoration | (0, 0) | 14 × 5 | All. Captioned "Shape", because the select list is already named Curve |
| Curve | select list | (0, 6) | 6 × 2 | All |
| Harmonic | number | (6, 6) | 5 × 2 | Harmonic |
| Match | toggle | (11, 6) | 3 × 2 | All |
| Drive | knob | (1, 8) | 3 × 3 | All |
| Bias | knob | (5, 8) | 3 × 3 | All |
| Tone | knob | (9, 8) | 3 × 3 | All |
| Mix | knob | (3, 11) | 3 × 3 | All |
| Output | knob | (7, 11) | 3 × 3 | All |

- **The reading order** follows [panel layout](panels.md#panel-layout): what it does (the curve), how it behaves (Curve and Match), what you play (Drive, Bias, Tone), then what is set less often (Mix, Output). Harmonic sits beside Curve, because it is part of the curve it picks.
- **Mix then Output, as the Delay.** Dynamics puts Output first; the Wave Shaper follows the Delay, the other effect with a Tone.
- **Harmonic is a number,** not a knob, because it is a count with no unit ([panel widgets](panel-widgets.md#which-modules-use-which-widget)). It needs a number's 5 units, so the tile is 14 wide.
- **Knobs are 4 units apart,** one unit between them, as Ladder's are. Dynamics packs its knobs 3 apart. The Wave Shaper's captions are longer.
- **In every curve but Harmonic,** the Curve row closes up and centres: Curve and Match side by side. The tile keeps its 15 × 12 size, and no hole is left (rule 5 of panel layout).
- **The margin** keeps a focused value whole at the edge. A knob at the tile's edge has only its own 3 units for its value, and Tone's widest, "Thin 100%", needs more. The Delay has the same margin, so the two effects with a Tone lay out alike.
- **Curve is 6 wide,** a select list's own width, and its longest name, "Half rectify", shows whole in it (the module sheet's Half rectify state). If it does not fit, the panel widens and the spec changes, never the name.
- **The shape preview** is `Widget::shape`, drawn from the curve function. Across, the input `in` runs from -1 to 1. Up, `w` for that input at the current `drive` and `bias` runs from -1 to 1: the curve before Match, the DC blocker, and Tone. The drawing is clipped at ±1, so an even Harmonic, which reaches 2, and T3 near 0, with slope 3, run off its edges. Turning Drive up shows more of the curve, and so shows the clip that spoils one clean harmonic. It is decoration only, and it is hidden from the accessibility tree. Its line takes the audio role's colour, as Dynamics' curve does.
- **The face is "none yet".** The Wave Shaper takes the Transfer curve archetype ([module faces](module-faces.md#the-archetypes)), built in [#951](https://github.com/brylie/LoomDSP/issues/951). Until then the tile's description carries the spoken line after its neighbours ([canvas accessibility, rule 19](canvas-accessibility.md)), as the Delay's does.
- **Spoken line:** "Wave Shaper, Saturate. Drive +9 dB, bias 0, mix 100%." In Harmonic it names the harmonic: "Wave Shaper, Harmonic 3. Drive 0 dB, bias 0, mix 100%." With Match off it ends ", match off", because the level then changes with the drive.

## Bit Reducer (MT-SHAPE-02)

`core.distort.reducer`, name "Bit Reducer", category Distortion, family Filters and effects. Description: "Lowers the bit depth and the sample rate for digital grit, like a bit crusher."

| | |
|---|---|
| Inputs | `in` (audio, `PerChannel`, default 0), label "Input" |
| Outputs | `out` (audio, `PerChannel`), label "Output" |
| Roles | Fills `core.role.effect`: `in`, `out`, and `mix`. |
| Panel | See [Bit Reducer panel](#bit-reducer-panel) |

| Parameter | Label | Range | Default | Mapping and notes |
|---|---|---|---|---|
| `bits` | Bits | 1 to 24 | 8 | Linear, not whole: the step is `q = 2^(1 - bits)`, so a turn of the knob moves smoothly. Value text in whole bits: "8 bits", and "1 bit" at 1. The value field holds tenths, "7.6 bits", and a typed number is in bits, with or without the word. Description: "How many bits each sample keeps. At 1 bit with Dither off, a sample quieter than half scale rounds to 0." |
| `rate` | Rate | 20 Hz to 96 kHz | 8 kHz | Logarithmic. At or above the sample rate, every sample is taken. It glides in pitch, as a filter's cutoff does, and once it settles it is its value in Hz exactly. With Jitter off and a rate below the sample rate, every hold then has the same length when the sample rate is a whole multiple of the rate, and otherwise the holds differ by a frame, as 8 kHz at 44.1 kHz gives holds of 5 and 6 frames. Jitter moves each hold further ([rule 20](#bit-reducer-rules)). An assigned value is used in Hz as it is. The spoken line says it in kHz with at most one decimal from 1 kHz, "8.5 kHz", and in whole Hz below, "500 Hz" |
| `jitter` | Jitter | 0 to 1, shown as 0 to 100% | 0 | Linear |
| `dither` | Dither | 0 Off, 1 On | Off | Toggle. Description: "Adds a little noise before rounding. The grit sounds smoother and less buzzy. Silent input then gives hiss." |
| `smooth` | Smooth | 0 Off, 1 On | Off | Toggle. Description: "Softens the steps of the hold." |
| `mix` | Mix | 0 to 1 | 1 | Linear blend |
| `output` | Output | 0 to 3.98, shown as −∞ to +12 dB | 1 (0 dB) | |

### Bit Reducer rules

17. **Rate comes first, then bits**, as in a converter: a sample is taken, then rounded. It is rounded once, at the take, with that frame's `bits`, and the rounded value is held, so a turn of Bits acts at the next take and a hold stays flat. The hold, the rounding, and the dither are `kudelma-dsp` algorithms, each with a row in [DSP algorithms](dsp-algorithms.md).
18. **Rate holds a sample.** A phase `p`, in `f64`, decides when. Each frame, first the check: when `p ≥ 1 - 10⁻⁹`, `p` loses 1, and the module takes the input of that frame and holds it. Then `p` grows by the step `s`. *Why this order:* with `reset` setting `p` to 1, the first frame is taken and every hold, the first included, has the same length: at a 1 kHz rate and 48 kHz, every hold is 48 frames. *Why `f64`:* in `f32` the holds drift between 48 and 49 frames. *Why the tolerance:* a sum of steps such as six of 1/6 lands a hair below 1 even in `f64`, and the hold would then be one frame too long.
    - **The step** is `s = 1` when the nominal step `rate / f_s` is 1 or more, and `s = min(1, rate / f_s × k)` below that, recomputed each frame from the current rate, so a rate change acts on the next frame and a long hold at 20 Hz does not wait to hear it. `k` is the jitter factor of [rule 20](#bit-reducer-rules), 1 with jitter at 0. *Why at most 1:* a larger step would leave `p` above 1 after losing 1, so it would grow without end. With `s` at 1, every frame is taken once the phase reaches 1: after a long hold at a slow rate, a jump to the sample rate first finishes the phase, so the takes start one frame later. *Why 1 before `k`:* at or above the sample rate, jitter cannot stretch a hold.
    - *Why a phase:* the rate is in hertz, so it sounds the same at 44.1 and 96 kHz, and any rate works, not only whole divisions of the sample rate.
    - *What it adds:* a taken sample lands on a whole frame, so its time is off by up to one frame. That adds a little noise of its own, which is part of the sound.
19. **Bits round to the nearest step.** `y = q × round(x / q)`. With Dither off, silence stays silence. Values beyond ±1 are rounded too and not clipped. At 1 bit, `q` is 1, so with Dither off a sample within full scale lands on -1, 0, or 1, and one quieter than half scale rounds to 0. A louder sample lands on a larger whole number: 1.6 gives 2. With Dither on, so can a loud one: 0.9 with 0.7 of dither gives 2. *Why round, not floor:* rounding has a step at 0, so silence gives 0 and a quiet signal does not gain an offset. *Why no clip:* cables are never clipped; a Wave Shaper before it clips when that is wanted.
20. **Jitter moves each hold's length.** At each taken sample, the jitter factor for the next hold is drawn once: the hold length is drawn uniform from `1 - 0.5 × jitter` to `1 + 0.5 × jitter` times the nominal length, so `k = 1 / (1 + 0.5 × jitter × r)`, with `r` uniform from -1 to 1. At 100% a hold lasts between half and one and a half times its nominal length. Below `f_s × (1 - 0.5 × jitter)`, half the sample rate at 100%, the shortest hold is still a frame or more, so the mean rate holds. Above it, the cap of 1 on `s` stops the shortest holds from getting shorter, so the mean rate falls a little.
21. **Dither adds triangular noise before rounding,** the sum of two uniform values from `-q/2` to `q/2`, drawn once per taken sample, so a hold stays flat. It is drawn at every take with Dither off too, so turning it on does not shift the stream. *Why:* it turns the distortion of rounding into a steady noise that does not follow the signal. With it on, silence comes out as noise at the step size.
22. **Jitter and dither have seeds that mix in the channel and the voice,** as Noise does ([stereo, rule 15](stereo.md#rules)). There is no Seed parameter, as the catalogue gives no Seed trait. *Why:* the same noise on both sides is mono in disguise. With jitter on, the holds of the two sides fall at different times, which widens the image. Two runs of a patch are still identical. The seed is set as Noise sets its own: the stream restarts when `ctx.voice()` or `ctx.channel()` first differs from the one it was seeded for.
23. **Smooth puts a low-pass after the hold.** A 12 dB/octave Butterworth low-pass (`filter::svf`, Q 0.707) at `0.45 × rate`, held between 20 Hz and `0.45 × f_s`. It follows the nominal rate, not each hold's jittered one, so its settings do not jump at every hold. It runs while Smooth is off, so turning it on fades from a live state. It moves only when the cutoff moves by more than 0.1%. Turning Smooth on or off crossfades the filtered and plain signals over 10 ms. Turning Dither on or off switches at once: the noise it adds or takes away is at most one step. *Why:* it removes the steps of the hold, so the sound is duller and closer to an early sampler's.
24. **The folded images are the sound,** so no anti-aliasing is used ([rule 7](#aliasing)).
25. **`reset` sets the phase to 1, so the next frame is taken,** restarts both random streams from their seeds, and clears the filter and the crossfade.
26. **Spoken line:** "Bit Reducer. 8 bits at 8 kHz, jitter 0%, mix 100%." With Dither or Smooth on, it names them before the mix: "Bit Reducer. 8 bits at 8 kHz, jitter 0%, dither, smooth, mix 100%." The tile's description carries the line after its neighbours.

### Bit Reducer panel

**Sibling: the Wave Shaper,** for its picture above its knobs and the knob spacing. The panel is **12 × 11**.

| Widget | Kind | Place | Size |
|---|---|---|---|
| Face | [waveform](module-faces.md#the-waveform-face) | (0, 0) | 12 × 5 |
| Rate | knob | (0, 5) | 3 × 3 |
| Jitter | knob | (3, 5) | 3 × 3 |
| Bits | knob | (6, 5) | 3 × 3 |
| Mix | knob | (9, 5) | 3 × 3 |
| Smooth | toggle | (0, 8) | 3 × 3 |
| Dither | toggle | (3, 8) | 3 × 3 |
| Output | knob | (9, 8) | 3 × 3 |

- **The picture comes first.** It shows what Rate and Bits do to a wave, and its handle sets both. It is drawn coarser than the sound, and its hover text says so ([the Waveform face](module-faces.md#the-waveform-face), The Bit Reducer).
- **The first row of knobs** is in the order the sound happens ([panel layout](panels.md#panel-layout), rule 3): a sample is taken (Rate, and Jitter, which moves when), then rounded (Bits), then mixed.
- **The second row** is set less often. Smooth, which follows Rate, is under it, and Output is under Mix.

## Ring Modulator (MT-SHAPE-03)

`core.fx.ring`, name "Ring Modulator", category Effect, family Filters and effects. Description: "Multiplies the input by a second signal, from tremolo to metallic ring tones."

| | |
|---|---|
| Inputs | `in` (audio, `PerChannel`, default 0), label "Input". `modulator` (audio, `PerChannel`, switched: its own sine when nothing reaches it), label "Modulator" (the key spells its label's word out, [ADR-0076, Names in the file](../adr/0076-level-names-saved-values-and-parameter-jacks.md#names-in-the-file)), description "Multiplies the input. With nothing patched, the module's own sine at Frequency." |
| Outputs | `out` (audio, `PerChannel`), label "Output" |
| Roles | Fills `core.role.effect`: `in`, `out`, and `mix`. |
| Panel | See [Ring Modulator panel](#ring-modulator-panel) |

| Parameter | Label | Range | Default | Mapping and notes |
|---|---|---|---|---|
| `mix` | Mix | 0 to 1 | 1 | Linear. 0 is the input alone, 0.5 amplitude modulation, 1 ring modulation. Value text: "Dry" at 0, "AM" from 0.48 to 0.52, "Ring" at 1, and "70% ring" between, in whole percents from 1% to 99% (`MixWords` in `kudelma-core`). A player may type a number, a word, or a share: "0.7", "AM", "70% ring", "70 ring", or "70%". A double-click resets it to 1 |
| `frequency` | Frequency | 0.1 Hz to 20 kHz | 100 Hz | Logarithmic, and glides in pitch, as the Bit Reducer's Rate does. The own sine's frequency. Description: "The frequency of the module's own sine." Shown always ([rule 31](#ring-modulator-rules)) |

### Ring Modulator rules

27. **The output:** `out = in × (1 - mix + mix × m)`, where `m` is the `modulator` input or the own sine. That is `(1 - mix) × in + mix × (in × m)`: a linear dry and wet mix of the input and the ring product, so `mix` fills the Effect role's `mix`.
    - At mix 0 it is the input, exactly.
    - At 0.5 it is `in × (0.5 + 0.5 m)`: amplitude modulation at full depth. For two sines, the input's own frequency stays at -6 dB, and the sum and difference frequencies come in at -12 dB each.
    - At 1 it is `in × m`: only the sum and difference frequencies, at -6 dB each.
    - *Why one control:* the three are one line, so one knob moves smoothly from dry through tremolo-like modulation to a metallic ring. The help page names the AM point.
28. **`modulator` is a switched input** (ADR-0043, rule 3). When nothing reaches it, `m` is the module's own sine, `oscillator::sine` of a `phase::Phasor` in `f64` that grows by `frequency / f_s` each frame. The module asks `io.uses_default` on `modulator`, as Dynamics does for its sidechain, so a voice past a narrower bundle also gets the own sine. When a cable reaches it, the cable is `m`.
    - **The switch fades over 5 ms in the module.** When `uses_default` changes, `m` moves in a straight line from the old source to the new one over 5 ms, with both running. The own sine keeps running while a cable is in, so it is ready. *Why its own fade:* the engine's fade on a cable change ([live patching, rule 9](live-patching.md#rules)) moves the input's value from the cable to the port's default, 0. The module would then step from that ramp to the own sine. The old source in the module's fade is the input as the engine fades it, so on a pull a cable's share falls as (1 - t)² over the 5 ms, and on a plug it rises as t². Both curves are smooth and end where the straight line ends. A voice that falls past a narrower bundle gets no engine fade: its input reads 0 at once. So the module keeps the cable member from stepping when the source changes. It adds the difference between the member's last value and the input's new one, and moves that offset to 0 in a straight line over the same 5 ms.
    - **The first call after `new` and `reset`** takes its source with no fade, so a patch that loads with a cable in `modulator` does not fade in from the own sine. Live patching has no fade on the first schedule either.
    - **The words:** unplugged, the inspector and the hover say "Not connected, plays its own sine." for `modulator`. With a cable they say "Connected, replaces the own sine.", and Frequency says "Not used while a modulator cable is connected", the sentence other modules' unused controls already give.
    - **The descriptor change** (ADR-0078): `ParamSpec::unplugged` is keyed by a mode's choices (ADR-0066), and this module has no mode. So Frequency, the parameter that sets the source, says it with `ParamSpec::sets_unplugged`: what `modulator` plays unplugged ("plays its own sine"), in one entry, and what a cable does ("replaces the own sine"). A cable leaves Frequency itself unused, as it leaves a mode unused. `unplugged_text`, `cabled_text`, and `cable_unused_text` read it as they read a mode's. The registry refuses a parameter with no choices that gives other than one non-empty entry, and empty words for a cable. *Why not a field on `PortSpec`:* about 300 ports are struct literals, and each would need the field; one declaration on the parameter that sets the source serves both cases.
    - The registry-wide normals test lists `modulator` with its reason, and [Normals](../learn/normals.md), "Inputs that switch", lists it. *Why:* the catalogue asks for a ring modulator that works with one cable, and a slow sine on it is tremolo. *Why not an own-phase `phase` input:* the registry refuses `PortDefault::OwnPhase` on any input that is not a phase, and nothing else here reads a phase. A cable from an oscillator is the way to follow a note.
29. **The own sine's phase starts at 0** at `new` and `reset`, in each copy. So two runs are identical. A voice's copy does not restart on a note: it runs freely, as an oscillator does.
30. **No output knob.** With the own sine the output is never louder than the input.
31. **`frequency` stays shown with a cable in `modulator`.** A panel cannot hide a control by a cable's presence (ADR-0030 hides only by a mode). The inspector, the hover, and the spoken line say it is not used.
32. **Bound:** `|out| ≤ |in| × (|1 - mix| + mix × |m|)`. With the own sine it is at most `|in|`.
33. **No anti-aliasing.** A product of two signals has the sum of their frequencies. If `f_in + f_mod` passes `f_s / 2`, it folds back. With the own sine at 1 kHz at 48 kHz, only input content above 23 kHz folds. *Why:* the fix is oversampling, which waits for #538 ([rule 1](#rules-for-all-four)).
34. **Spoken line:** "Ring Modulator, ring mix. Own sine 100 Hz." The words after the name are the mix's value text in lower case, with "AM" kept as a name, then "mix": "AM mix", "ring mix", or "70% ring mix". At mix 0 the line is "Ring Modulator, dry mix.", with no own sine, which is not heard there. With a cable in `modulator`: "Ring Modulator, AM mix. Modulated by a cable. Frequency not used." The line reads the cable from `PanelRead::inputs_cabled`, which the app fills from the graph. Its face is the [time trace](module-faces.md#the-time-trace), as Multiply's: the input faint and the output bright, each the band it fills, with the own sine left out. The face's spoken line follows the time trace's rule; the tile's description carries this line after its neighbours.

### Ring Modulator panel

**Sibling: Multiply** (`core.math.multiply`), whose job it shares, and Multimode Filter, for two knobs on one row. The panel is **11 × 8**: the [time trace](module-faces.md#the-time-trace) across the top, the two knobs centred under it.

| Widget | Kind | Place | Size |
|---|---|---|---|
| Face | time trace | (0, 0) | 11 × 5 |
| Frequency | knob | (2, 5) | 3 × 3 |
| Mix | knob | (6, 5) | 3 × 3 |

- The ports `in` and `modulator` are on the left edge, in that order, and `out` on the right.
- **Knobs are 4 units apart,** so "Frequency" fits beside "Mix".

## Drive (MT-FX-14)

`core.distort.drive`, name "Drive", category Distortion, family Filters and effects. Description: "Six kinds of drive, from gentle saturation to fuzz: pick a Mode, then set how hard to push it."

A filter before, a curve, filters after, and level match, set by one Mode list. It is a module of its own that reuses the Wave Shaper's curves, method, and DC blocker from `kudelma-dsp`. Its structure, low-order filters around a static curve, is the usual one for a drive (Yeh, Abel, and Smith 2007, sections 1 and 6).

| | |
|---|---|
| Inputs | `in` (audio, `PerChannel`, default 0), label "Input" |
| Outputs | `out` (audio, `PerChannel`), label "Output" |
| Roles | Fills `core.role.shaper` (`in`, `out`, `drive`, `mix`) and `core.role.effect` (`in`, `out`, `mix`). |
| Panel | See [Drive panel](#drive-panel) |

| Parameter | Label | Range | Default | Mapping and notes |
|---|---|---|---|---|
| `mode` | Mode | the six modes below | Overdrive | Choice |
| `drive` | Drive | 0 to 1 | 0.4 | Linear. A gain from 0 dB up to the mode's most, even in dB. Value text in dB, the mode's most times `drive`, rounded to whole dB: "+12 dB" at 0.4 in Overdrive. The text follows the Mode ([rule 41](#drive-rules)) |
| `low_cut` | Low cut | 20 Hz to 1 kHz | 30 Hz | Logarithmic. A 12 dB/octave high-pass before the curve. It glides in pitch, as the EQ's frequencies do. *Why before:* bass that is cut before the curve does not muddy the harmonics. *Why 30 Hz:* a bass keeps its fundamental, 41 Hz for a low E |
| `tone` | Tone | -1 to 1 | 0 | Linear. The shared Tone ([rule 6](#rules-for-all-four)), after the curve, with its value text |
| `match` | Match | 0 Off, 1 On | On | Toggle. The Wave Shaper's static match ([rule 12](#wave-shaper-rules)), from the mode's own rows ([rule 38](#drive-rules)). The Wave Shaper's description, with Mode for Curve: "Keeps the level steady as you turn Drive or change Mode, so you hear the sound change and not the loudness." |
| `mix` | Mix | 0 to 1 | 1 | Linear blend |
| `output` | Output | 0 to 3.98, shown as −∞ to +12 dB | 1 (0 dB) | |

### Drive signal path

For each sample:

1. **Low cut:** `filter::eq::Section`, a low cut at `low_cut`, Q 0.707.
2. **Before the curve:** the mode's filter before, if it has one.
3. **Drive:** `u = g × v + b`, where `v` is the filtered input, `g` the drive gain, and `b` the mode's bias.
4. **Curve:** `w = A_f(u) - A_f(b)`, as the Wave Shaper's step 2. With the mode's bias still, `A_f(b)` is `f(b)`.
5. **Match:** times `m` from the mode's row, which moves to 1 with `match` off. During a mode change each chain has its own `m`.
6. **DC blocker:** the Wave Shaper's, at 5 Hz.
7. **After the curve:** the mode's filters after, in the order listed.
8. **Tone:** the shared Tone.
9. **Out:** `out = output × ((1 - mix) × in + mix × wet)`.

### Modes

Gentle to harsh. Each mode is a curve, a bias, the most drive, and a fixed voicing. The numbers are starting values, from the curves' theory, to be tuned by listening. Every filter is `filter::eq::Section`. A low-pass is its high cut, 12 dB/octave Butterworth, Q 0.707. A bell or shelf has the Q given.

Every filter's frequency, Low cut's included, is held at 0.45 of the sample rate or below. *Why:* a fixed voicing must stay a filter at a low sample rate. At 8 kHz, Tape's 12 kHz low-pass sits at 3.6 kHz. Below 6.67 kHz Tape's two shelves are held at the same frequency, so they stay each other's inverse ([rule 36](#drive-rules)).

| # | Mode | Curve | Bias | Most drive | Before the curve | After the curve |
|---|---|---|---|---|---|---|
| 0 | Warm | Saturate | 0.1 | +12 dB | none | none |
| 1 | Tape | Saturate | 0 | +24 dB | high shelf +6 dB at 3 kHz, Q 0.707 | high shelf -6 dB at 3 kHz, Q 0.707; low-pass at 12 kHz |
| 2 | Tube | Saturate | 0.2 | +30 dB | none | low-pass at 9 kHz |
| 3 | Overdrive | Soft clip | 0 | +30 dB | bell +4 dB at 800 Hz, Q 0.7 | low-pass at 6 kHz |
| 4 | Distortion | Hard clip | 0 | +40 dB | bell +6 dB at 1.2 kHz, Q 0.7 | low-pass at 5 kHz |
| 5 | Fuzz | Hard clip | 0.3 | +48 dB | none | low-pass at 4 kHz |

### Drive rules

35. **A bias leaves no DC.** Step 4 subtracts the method's result for the bias, so silence in gives exact zeros out in every mode, the first frame after `reset` included. The DC blocker removes the DC that an off-centre curve makes from a signal. *Why a bias in Warm, Tube, and Fuzz:* an off-centre curve clips one side of the wave first, which adds even harmonics. *What it leaves out:* a real tube's bias moves under load. A fixed bias is a simplification and fine for a voicing name.
36. **Tape's cut shelf is the exact inverse of its boost:** the same shelf with the opposite gain. *Why:* treble is raised before the curve and lowered after it by the same amount, so loud treble saturates first, and a quiet signal passes flat. This is the idea of pre-emphasis.
37. **A change of mode is a crossfade over 10 ms.** Low cut, step 1, is the same in every mode, so the chains share it. Steps 2 to 7 run for each chain during the fade, each with its own `m`, and the fade is linear, as the Wave Shaper's is ([rule 11](#wave-shaper-rules)). The two modules share the code of the fade, `fade.rs`. The incoming chain's filters start from rest, and its memories start at their own first inputs. A change back turns the fade around, and a change to a third mode waits, then fades to the latest mode. The incoming chain's DC blocker starts from rest, so after a change in a mode with a bias it settles over about 32 ms, at worst about -13 dB under the signal (Overdrive to Fuzz). That is chosen, as for the Wave Shaper: the blocker's state belongs to its curve.
38. **Match has a row per mode,** in the Wave Shaper's table file, built as the Wave Shaper's rows ([rule 12](#wave-shaper-rules)) at the mode's bias, range, and curve, with `f(b)` subtracted, and with the gain of Low cut at its default and the filter before at 1 kHz counted in `g`. Those gains are the filters' analogue response, kept as a constant per mode, so the rows do not depend on a sample rate. The filters after are not counted, so a dark mode is a little quieter. Match is set at 1 kHz: in Overdrive and Distortion the lift before the curve makes a low tone quieter at low drive, by up to 3 dB and 6 dB at 100 Hz, and a high tone is quieter in the dark modes. The research snapshot (finding 8) keeps a 1 kHz sine at -6 dBFS within 0.51 dB in every mode at the defaults.
39. **Bound:** every mode's curve gives `|f| ≤ 1`, and its bias at most `|f(b)| ≤ 0.3`, so `|w| ≤ 1.3`. The rows' largest `m` is 1.1. The DC blocker gives at most twice its input and Tone 2.5 times, as the Wave Shaper's ([rule 15](#wave-shaper-rules)). The filters after the curve have impulse responses whose absolute values sum to at most 1.2 at 44.1 kHz and above, and to 2.1 at any rate, held at 0.45 of it. So `|wet| ≤ 1.3 × 1.1 × 2 × 2.1 × 2.5`, about 15.
40. **Spoken line:** "Drive, Overdrive. Drive +12 dB, low cut 30 Hz, mix 100%." With Match off it ends ", match off". The face is "none yet": it takes the Transfer curve archetype, as the Wave Shaper does. The tile's description carries the line after its neighbours. A Drive face, when it is built, resolves Drive's span with `ModuleDescriptor::spec_at`, as rule 41 says.
41. **Drive's text follows the Mode.** `drive` declares one span per mode, `DbSpan::PerChoice`, read from `mode`. Every place that shows the value resolves the span from the patch's saved Mode first, through `ModuleDescriptor::spec_at`: the knob, the inspector, typing a value, the Panel pane's Low and High, the assignment and modulation range text, the hover text, the spoken line, and the control channel. `mode` takes modulation, and the fade of rule 37 covers a modulated change. While Mode is modulated, the dB text follows the saved Mode, as every control shows its base value. Where there is no patch, as on the help page, the range reads in the default mode's span, Overdrive's, and the page lists each mode's most drive. The registry refuses a span by choice that names a parameter that is not a named choice, or that has not one span for each choice. *Why:* "+12 dB" means the same push wherever it is read; a single span would say "+12 dB" for Warm's +5 dB.

### Drive panel

**Sibling: the Wave Shaper.** It has the same grid, so the two tiles read as one family, and a player who swaps one for the other in a Shaper slot finds Drive, Tone, Mix, and Output in the same places. The panel is **15 × 12**, with the Wave Shaper's margin.

| Widget | Kind | Place | Size |
|---|---|---|---|
| Shape preview "Curve", bound to `out`; the Wave Shaper's is "Shape", because its select list is named Curve | shape, decoration | (0, 0) | 13 × 5 |
| Mode | select list, `.wide(8)` | (1, 6) | 8 × 2 |
| Match | toggle | (9, 6) | 3 × 2 |
| Drive | knob | (1, 8) | 3 × 3 |
| Low cut | knob | (5, 8) | 3 × 3 |
| Tone | knob | (9, 8) | 3 × 3 |
| Mix | knob | (3, 11) | 3 × 3 |
| Output | knob | (7, 11) | 3 × 3 |

- **Low cut takes Bias's place.** Drive has no Bias knob, because each mode sets its own.
- **Mix then Output, as the Delay and the Wave Shaper.**
- **The shape preview** draws the mode's curve as the Wave Shaper's does: `w` with the mode's bias, clipped at ±1. The filters are not drawn, because a transfer curve cannot show a filter.

## The new-module checklist

The answers to the [checklist for a new module](visual-system.md#checklist-for-a-new-module), for all four:

1. **Anatomy:** header, ports, a shape preview where the module has one, then controls, as each panel table gives them.
2. **Face:** the Ring Modulator has its [time trace](module-faces.md#the-time-trace). The Bit Reducer has a [waveform](module-faces.md#the-waveform-face), the first half of a stepped cycle over the plain one. The Wave Shaper and Drive take the Transfer curve, not built yet. The archetype table in [module faces](module-faces.md#the-archetypes) lists all four.
3. **Traits and family:** the catalogue's traits, as the header lists them. The family is Filters and effects, which gives the family icon. The Wave Shaper, the Bit Reducer, and Drive open a new browser category, Distortion; the Ring Modulator joins Effect, with the Delay.
4. **Spoken line:** written first, in each module's rules, and carried in the tile's description until the face is built.
5. **Handles:** the Bit Reducer's, for Rate and Bits. None on the others until their faces are built.
6. **Reduced motion:** nothing moves. A shape preview changes only when a parameter changes, so it needs no other form.
7. **Tokens:** the existing ones only. The audio role's colour for the preview's line, as on Dynamics, and the knob, list, and toggle tokens. No new token.

## Help pages and explainers

- **Help pages:** one for each module in `docs/modules/`, from `mise run help-pages`, with notes below the marker:
  - **Wave Shaper:** what each curve sounds like; the full-scale rule for Harmonic, and that the bell example sets Drive to 0; why Match is on by default, where Dynamics' is off; the table of [rule 12](#wave-shaper-rules) at other levels, and that an oscillator straight in comes out 5 to 6 dB quieter, about 4 dB at the default drive with Saturate; that a high tone through a bright curve at high drive comes out quieter; the treble loss of [rule 7](#aliasing), and that Mix below 1 lessens it; that Fold, Rectify, and the even Harmonics alias heavily above +24 dB on a bright input; and that control signals are shaped with Remap or Math.
  - **Bit Reducer:** that aliasing is its sound, what Dither and Smooth do, and the 1-bit rule.
  - **Ring Modulator:** the AM point at the middle of Mix, and that a cable in Modulator replaces the own sine.
  - **Drive:** what each mode sounds like, and that its voicings are starting values from theory, to be tuned by listening.
- **Example patches:** one per module: a saturated bass, and a bell from a full-scale sine through the Wave Shaper at Harmonic 3 with Drive at 0 dB, as the Goal has it (Wave Shaper); a crushed drum loop (Bit Reducer); a pad with a slow own sine for tremolo and a fast one for a metallic ring (Ring Modulator); and an overdriven lead (Drive).
- **Explainer, "[Distortion and aliasing](../learn/distortion-and-aliasing.md)"**: why a curve makes harmonics, odd and even harmonics and symmetry, why harmonics above half the sample rate fold back, the antiderivative method and oversampling with this spec's numbers, Chebyshev curves, and bit and rate reduction with dither.
- **Explainer, "[Ring and amplitude modulation](../learn/ring-modulation.md)":** sum and difference frequencies, why ring modulation removes the input's own pitch, and how amplitude modulation keeps it.
- Both are linked from this spec's header and from the code.

## Decisions

The questions raised while this spec was drafted, and what was decided.

| Question | Decision |
|---|---|
| Aliasing before #538 | The first-order antiderivative method only, with no oversampling and no quality control until #538 ([rule 7](#aliasing)). |
| The method's treble loss and the dry path | Both accepted: the dry path is not delayed, and no shelf makes up the loss ([rule 13](#wave-shaper-rules)). |
| The curves | Seven built-in curves in the order of the table, each with slope 1 at 0 except Harmonic. |
| The drive range | 0 to 1, unitless for the role, +36 dB on the Wave Shaper, with value text in dB. |
| Match | Static, from a checked-in table, on by default, at -6 dBFS, with the promise of [rule 12](#wave-shaper-rules). |
| Harmonic | Drive stays live in Harmonic; the description and the preview show why one clean harmonic needs Drive at 0 dB. |
| Drawn | Not built yet: waits for #281. It is the eighth curve, with its slot. #281 is asked for a bend whose integral has a closed form. |
| Bit Reducer | Smooth is an on and off toggle; the output is not clipped; jitter and dither seeds mix in the channel and the voice. |
| Faces | The Bit Reducer has a waveform and the Ring Modulator a time trace. The Wave Shaper and Drive have none yet; the archetypes of [the checklist](#the-new-module-checklist). |
| Ring Modulator | `modulator` is switched, with its own fade and words; the control is `mix`, filling the Effect role; no `phase` input. |
| The words for `modulator` | Frequency says them, with `ParamSpec::sets_unplugged`, not a new field on `PortSpec` (ADR-0078). |
| Names and category | The names of this spec; a new category, Distortion, for the Wave Shaper, the Bit Reducer, and Drive; the Ring Modulator in Effect. IDs follow the category: `core.distort.wave-shaper`, `core.distort.reducer`, `core.distort.drive`, and `core.fx.ring`. |
| Drive's modes | Six modes, gentle to harsh, as starting values to be tuned by listening. |
| Drive's value text | One span in dB per mode, resolved from the saved Mode wherever the value is shown ([rule 41](#drive-rules)). |
| The fade between settings | One linear fade, shared by the Wave Shaper and Drive. |
| Docs | Two explainers, and the simulation as a dated research snapshot with its script. |
| Panels | The grids and siblings of each panel table; a stepped wave on the Bit Reducer, drawn coarser than the sound (Brylie, 2026-12-24); an 8-wide Curve list. |

## Acceptance criteria

**All four**

- [x] Each module registers in `ALL`, passes `panels_follow_the_spec`, `parameters_in_hz_and_seconds_are_logarithmic`, and the named-choice test, fills its roles, and builds for `wasm32-unknown-unknown`. (test)
- [x] Each panel matches its table: every widget at its place and size, and the rows that close up land where the spec says. (registry test on the descriptor)
- [x] Every curve name, mode name, and value text fits its widget without a cut word, at the widest values, the focused value included: Tone's "Thin 100%" at the panel's edge. (test)
- [x] Value text: Drive in dB on the Wave Shaper and in each Drive mode, Tone's "Dark", "Flat", and "Thin", Bits in whole bits, and the Ring Modulator's Mix as "Dry", "AM", "Ring", and "70% ring". (unit test)
- [x] Each spoken line matches its sentence exactly, in each variant this spec gives. The shape preview is not in the accessibility tree, and each tile's description holds its spoken line after its neighbours. (unit test)
- [x] A parameter hidden in a mode is still listed in the inspector with its reason. (unit test)
- [x] One reference render per curve and per mode, and one for each of the Bit Reducer and the Ring Modulator, identical at block sizes 1, 77, and 512. (test)
- [x] `tests/no_alloc.rs`: every module, while every parameter changes, allocates nothing. (test)
- [x] `param_glide`, `copy_state_from`, and the normals tests pass for each module. (test)
- [x] The Delay's reference renders are bit-identical after Tone and the curves move into `kudelma-dsp`, or the rewritten ones are listed in the pull request. (test)
- [x] Silence: zeros in give exact zeros out from the Wave Shaper for every curve at every bias, including a bias swept, or assigned to a 1 kHz sine, and the first frame after `reset`; from Drive in every mode, the first frame after `reset` included; from the Bit Reducer with dither off; and from the Ring Modulator. (unit test)
- [ ] For each build pull request, the module's sheet and its sibling's sheet are drawn at the head sent for review and judged in the picture review ([module view](../dev/module-view.md)). (check)
- [x] A help page for each, the catalogue status, and the example patches. (checks)

**The curves and the method**

- [x] `F' = f`: by central differences with a step of 1e-6 in `f64`, at 1000 points from -8 to 8 that are at least two steps from any corner, within 1e-6 for every curve and every `harmonic`. (unit test)
- [x] Corners: for input pairs either side of every corner, Fold's from -63 to 63, with gaps from 1e-4 to 1, `(F(b) - F(a)) / (b - a)` lies within the range of `f` on `[a, b]`, within 1e-9. (unit test)
- [x] Slow input: a 20 Hz sine at amplitude 0.5 and +12 dB, through the method, is within 1e-3 of `f` at the midpoint of the two inputs for every curve, and within 2e-3 for Harmonic 7 and 8. (unit test)
- [x] Less aliasing: with sines at 1 kHz and 5 kHz, amplitude 0.5, at 48 kHz, the folded-back power is at least 4.5 dB below the plain curve's for Saturate at +24 dB and for Soft clip, Hard clip, and Fold at +12 dB. The test notes the margin: the least is 5.0 dB, Saturate at +24 dB with a 1 kHz sine. (unit test)
- [x] Harmonic: a cosine at amplitude 1, Drive 0, at 100 Hz and 48 kHz, measured after 1 s, gives its `n`th harmonic with every other component at least 60 dB down, DC aside, for `n` from 2 to 8. The test notes the margin: the worst is about 73 dB, for T8. (unit test)
- [x] Bounded: full-scale noise for 10 s at drive 1, `output` +24 dB, every curve and mode; and an input of 1e15 held while the drive sweeps from 0 to 1: every sample is finite, and `w` and `wet` are within the bounds of rules 15 and 39. (unit test)

**Wave Shaper and Drive**

- [x] Curve changes, at 48 kHz, with Match on and measured at `out`, Tone 0, under a 1 kHz sine at -6 dBFS: `harmonic` stepped every 10 ms, and every 64 frames; `curve` and `mode` changed; and among the cases Saturate to Rectify at drive 1, and Harmonic 3 to 4 at drive 1. Every output stays within the bounds, and no step is larger than the larger step of the two curves alone, each with its own match, plus 1/480 of the largest difference between the two curves' `m × w`, before the DC blocker, computed from the `kudelma-dsp` curve and its table row. The test notes the margins: the closest cases reach 0.99995 of the bound (the Wave Shaper, Saturate to Hard clip) and 0.996 (Drive, Tube to Distortion at drive 1; Overdrive to Fuzz reaches 0.994). (unit test)
- [x] Match: with `match` on, a sine at -6 dBFS, measured after 1 s, keeps its RMS level over the whole drive range, at 99.6 Hz and at exactly 100 Hz within 0.5 dB for Saturate, Soft clip, Hard clip, Fold, Rectify, and Half rectify and within 2.6 dB for every Harmonic, and at 999 Hz and at exactly 1 kHz within 0.5 dB for Saturate, Soft clip, Hard clip, and Half rectify. For Drive at the defaults (Low cut 30 Hz, Tone 0), a 1 kHz sine at -6 dBFS keeps it within 1 dB in every mode. (unit test)
- [x] The match table is current: generating it again gives the checked-in data within 1e-5 dB. (test)
- [x] Turning Match on or off while a sine plays, at 48 kHz, moves the weight `s`, and so each side's gain, by at most 1/90 of the change in any frame: `Smoothed` over 10 ms first moves `1 - e^(-5/480)`, about 1/96, of it. (unit test)
- [x] The Wave Shaper's defaults: a -6 dBFS sine at 1 kHz, measured after 1 s, keeps its level within 0.5 dB and gains a third harmonic above -60 dB. (unit test)
- [x] Tape: a quiet sine through its shelves alone, boost then cut, comes out within 1e-5 of the input. (unit test)
- [x] Drive's text follows the Mode ([rule 41](#drive-rules)): in each mode the knob, the inspector, a typed value, and the accessibility description read in that mode's span; an unresolved span stops a debug build; the registry refuses a span by choice whose parameter is not a named choice or whose spans do not match its choices. (unit test)
- [x] Every mode runs at 8 kHz, with every filter held at 0.45 of the sample rate, and stays finite and silent for silence. (unit test)

**Bit Reducer**

- [x] The face's handle stands on a step the picture draws, a higher Rate always moves it right from 5 bits up, more Bits always move it up, Jitter makes the holds uneven, and Smooth rounds the corners. (tests in kudelma-modules)
- [x] At 8 bits with dither off, every output is a multiple of 2⁻⁷. At 1 bit, an input of 0.4 gives 0 and 0.6 gives 1. (unit test)
- [x] At a 1 kHz rate, jitter 0, at 48 kHz, every hold is 48 frames, the first included. With jitter at 100%, every hold is between 23 and 72 frames, and the mean rate over 10 s is within 2% of 1 kHz. (unit test)
- [x] At 24 bits and a rate of 96 kHz at 48 kHz, the output equals the input within 2⁻²³. (unit test)
- [x] With dither on, the output is flat during each hold. A stereo copy's two sides differ with dither or jitter on. (unit test)

**Ring Modulator**

- [x] With sines at 300 Hz in and 1 kHz on `modulator`: mix 1 gives 700 Hz and 1.3 kHz with every other component at least 80 dB down; mix 0.5 gives 300 Hz at -6 dB and the sidebands at -12 dB, within 0.1 dB; mix 0 gives the input exactly. The test notes the margin: at mix 1 the rest is about 155 dB down. (unit test)
- [x] With only `in` patched, the module makes sound: `m` is the own sine. A voice past a narrower `modulator` bundle plays the own sine, and a bundle that narrows while it plays does not click. (unit test; `tests/polyphony.rs`, `a_voice_past_a_narrower_modulator_bundle_plays_the_own_sine` and `a_narrowing_modulator_bundle_does_not_click`)
- [x] Plugging and pulling a cable on `modulator` while a note plays, at 48 kHz, gives no step larger than the larger of the two products' own largest steps, plus 1/240 of the largest difference between the two products. A patch that loads with a cable in `modulator` starts with no fade. (unit test)
- [x] The inspector says "Not connected, plays its own sine." for an unplugged `modulator`, "Connected, replaces the own sine." with a cable, and "Not used while a modulator cable is connected" for Frequency then. The registry refuses a parameter with no choices whose unplugged words are not one non-empty entry, or that has no words for a cable. The normals check (`tests/normals.rs`, with the switched-input list of ADR-0066) walks every parameter's unplugged declaration, a mode's and Frequency's alike. [Normals](../learn/normals.md) lists `modulator` under "Inputs that switch", and the normals test lists it with its reason. (test and check)

## Out of scope

- **Oversampling** (the Quality trait, TR-06) waits for #538.
- **The faces** are built in #951.
- **Drawn and its editor** wait for #281 ([rule 14](#wave-shaper-rules)).
- **A diode ring modulator,** whose own nonlinearity colours the product. It would be a Character choice, and the catalogue gives this entry no traits.
- **A pitch input for the Bit Reducer's rate** or for the Ring Modulator's own sine. Assignments move both, and an oscillator into `modulator` follows a note.
- **Jitter shared between the two sides.** It would need its own ADR as an exception to [stereo, rule 15](stereo.md#rules).
- **The Subharmonic generator** (MT-SHAPE-04), the Exciter (MT-FX-13), and Amp and cabinet (MT-FX-12) have their own entries.

## Sources

1. J. D. Parker, V. Zavalishin, and E. Le Bivic, "Reducing the Aliasing of Nonlinear Waveshaping Using Continuous-Time Convolution", *Proc. 19th Int. Conf. Digital Audio Effects (DAFx-16)*, Brno, 2016. Eq. 9 (first-order antiderivative anti-aliasing), eq. 10 and section 2.3 (nearly equal samples), section 4 (half a sample of delay), eq. 20 (`ln cosh`). Read for `kudelma_dsp::shaper::Waveshaper` ([DSP algorithms](dsp-algorithms.md)).
2. D. T. Yeh, J. S. Abel, and J. O. Smith, "Simplified, Physically-Informed Models of Distortion and Overdrive Guitar Effects Pedals", *Proc. 10th Int. Conf. Digital Audio Effects (DAFx-07)*, Bordeaux, 2007. Read: section 1, the opening of section 4, and section 6. Section 1: digital drives put filters before and after a saturating curve, the circuits use low-order filters, and a static curve in place of the circuit's equations is justified on perceptual grounds. Section 4: an overdrive's high-pass filters before its clipper and its low-pass tone filter after. Section 6: oversampling, low-order filters, and a tabulated curve as the usual structure. Drive follows that structure without the oversampling, which waits for #538.
3. S. Bilbao, F. Esqueda, J. D. Parker, and V. Välimäki, "Antiderivative Antialiasing for Memoryless Nonlinearities", *IEEE Signal Processing Letters*, vol. 24, no. 7, 2017. Not read: no open copy was found. The clamp of rule 7 rests on first principles: the method's result is the mean of `f` over the line between two inputs, so it lies within the range of `f` there.
4. F. Esqueda, H. Pöntynen, J. D. Parker, and S. Bilbao, "Virtual Analog Models of the Lockhart and Serge Wavefolders", *Applied Sciences*, vol. 7, no. 12, 2017. Not read: no copy could be opened. Fold rests on first principles: a reflection at ±1, whose periodic antiderivative is integrated by hand in rule 9.
5. M. Le Brun, "Digital Waveshaping Synthesis", *J. Audio Eng. Soc.*, vol. 27, no. 4, 1979. Not read. Harmonic rests on first principles: `T_n(cos θ) = cos(nθ)` is the definition of the Chebyshev polynomials, and the antiderivative follows from their standard integral.
6. S. P. Lipshitz, R. A. Wannamaker, and J. Vanderkooy, "Quantization and Dither: A Theoretical Survey", *J. Audio Eng. Soc.*, vol. 40, no. 5, 1992. Not read. Dither rests on first principles: the sum of two uniform values one step wide has a triangular density two steps wide, whose first two moments of the rounding error do not depend on the signal.
7. J. F. Kaiser, "Nonrecursive Digital Filter Design Using the I0-sinh Window Function", *Proc. IEEE ISCAS*, 1974. The length estimate for the latency figure, as `kudelma_dsp::resample` uses it.
8. The research snapshot [Shapers: aliasing, level, and match figures](../research/2026-12-06-shaper-aliasing-and-match.md), with its script: every aliasing, level, and match figure here.
