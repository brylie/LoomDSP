# Tape Specification

A Tape module (`MT-FX-18`) that gives a sound the colour of analogue tape, and the shared tape algorithm in `kudelma-dsp` that it and the Delay's Tape mode both use.

- **Kind:** living specification.
- **Status:** Agreed.
- **Decision behind it:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room), [ADR-0020](../adr/0020-inferred-channel-count.md) (stereo ports), [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `kudelma-dsp`), [ADR-0043](../adr/0043-unpatched-means-normalled.md) (normals). No new ADR: the choices below are rules with their reasons.
- **Use case and requirements:** [FR-LIB-15](../product/requirements.md#5-module-library-lib), [NFR-RT-01](../product/non-functional-requirements.md#real-time-safety-rt), [NFR-SND-02](../product/non-functional-requirements.md#sound-quality-and-determinism-snd). Catalogue: MT-FX-18, trait Mix and output.
- **Evidence:** [Tape processing, 2026-12-12](../research/2026-12-12-tape-processing.md), a research snapshot of the theory and of what tape effects offer.
- **Background:** [Distortion and aliasing](../learn/distortion-and-aliasing.md), [Delays and interpolation](../learn/delays-and-interpolation.md).
- **Prior art:** tape recorders and tape effects, named only to explain an idea. The module is designed from the sources under [Sources](#sources).
- **Sibling:** the Delay's Tape mode ([delay effect, rule 20](delay-effect.md#tape)) uses the same saturation, loss, and wobble ([The shared algorithm](#the-shared-algorithm)).
- **Code:** `crates/kudelma-dsp/src/tape.rs` (the shared algorithm), `crates/kudelma-modules/src/fx/tape.rs` (the module). Neither is built yet.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

> My drum bus sounds too clean and too still. I put a Tape module on it at 15 ips and push Drive until the peaks round off, without the level jumping. A touch of Wow makes the pads breathe, and a little hiss glues it together. On a lo-fi patch I drop the speed to 1 7/8, and the top goes dull, the bass bumps up, and Flutter makes it waver like an old cassette. When I bounce it twice, it sounds the same both times.

## Behaviour

`core.fx.tape`, name "Tape", category Effect, family Filters and effects. Its description holds the words "saturation", "wow", "flutter", and "hiss", so a search for any of them finds it.

| | |
|---|---|
| Inputs | `in` (audio, `Stereo`, default 0) |
| Outputs | `out` (audio, `Stereo`) |
| Display values | None |
| Parameters | See the table below |
| Panel | See [Panel](#panel) |

### Parameters

| Parameter | Label | Range | Default | Mapping and notes |
|---|---|---|---|---|
| `speed` | Speed | 1 7/8, 3 3/4, 7 1/2, 15, 30 ips | 15 ips | Choice, a select list. [Choices go by name](port-and-parameter-text.md#choices-go-by-name). Value text "15 ips". Moves the loss, the head bump, and the hiss ([rule 8](#speed)) |
| `drive` | Drive | 0 to 1 | 0 | Linear. A gain from 0 to +24 dB, even in dB: `g = 10^(24 × drive / 20)`. Value text in whole dB, "+12 dB" at 0.5. Smoothed 10 ms |
| `match` | Match | 0 Off, 1 On | On | Toggle. Drive's static match for its Tape mode ([rule 4](#saturation)) |
| `wow` | Wow | 0 to 1, shown as 0 to 100% | 0 | Linear. The amount moves toward it at a set rate ([rule 11](#wow-and-flutter)) |
| `flutter` | Flutter | 0 to 1, shown as 0 to 100% | 0 | Linear. The amount moves toward it at a set rate |
| `bump` | Head bump | 0 to 1, shown as 0 to 100% | 0.5 | Linear, smoothed 10 ms. 0 to +6 dB at the bump |
| `hiss` | Hiss | 0 to 1, shown as Off to -36 dB | 0 (Off) | Linear in dB above 0: -84 dB RMS just above 0 to -36 dB RMS at 1, before the speed's offset ([rule 13](#hiss)). Smoothed 10 ms |
| `dropouts` | Dropouts | 0 to 1, shown as 0 to 100% | 0 | Linear. How often the tape lifts from the head ([rule 15](#dropouts)) |
| `mix` | Mix | 0 to 1 | 1 | Linear blend ([rule 18](#mix-and-output)) |
| `seed` | Seed | 1 to 65,535 | 1 | Whole number. Picks the hiss, the dropouts, and the wow's drift ([rule 16](#seeds-state-and-safety)). In the inspector |
| `output` | Output | 0 to 3.98, shown as −∞ to +12 dB | 1 (0 dB) | As the Shaper's |

Every parameter takes modulation (ADR-0014), the choices too, one value per frame. **Every value, saved or modulated, is clamped to its range on each frame, before any smoothing or glide,** as the Delay does: a modulated Wow of 3 is read as 1, and a modulated Head bump of 5 as 1. a modulated `speed` glides as a turned one does (rule 9), and a modulated `match` moves its weight over 10 ms, as the Shaper's does.

### Signal path

For each side, every frame:

1. **Record.** The input passes the record emphasis, a high shelf of +6 dB at 3 kHz ([rule 5](#saturation)), then the drive gain.
2. **The tape stage.** The shared `tape::Stage`: the anti-aliased `tanh`, then the loss for the speed ([The shared algorithm](#the-shared-algorithm)). Then the match gain.
3. **Hiss** is added, if on ([rule 13](#hiss)). It comes after the match, so its level does not follow Drive.
4. **Playback.** The playback de-emphasis, the shelf's exact inverse, then the head bump's bell ([rule 10](#head-bump)).
5. **Write** to a short buffer.
6. **Read** the buffer at the base delay plus the wobble ([rules 11 and 12](#wow-and-flutter)). With Wow and Flutter at 0 both are 0, and the read is the sample just written. A dropout, if one runs, dips the read ([rule 15](#dropouts)).
7. **Out.** `out = output × ((1 - mix) × dry + mix × wet)`, where `dry` is the input read from its own buffer at the same fractional base delay `B` as the wet read, on the same frame, from the same amounts, with the same read (rule 11).

## Rules

### Both sides

1. **`in` and `out` are `Stereo`.** A mono cable reads on both sides, and `out` is always stereo ([stereo, rules 5, 7, and 12](stereo.md#rules)). *Why:* each side's hiss has its own random stream, so a mono input with hiss comes out with a little width, as a two-track tape gives.
2. **Both sides share one transport.** One wobble moves both reads, and one dropout lifts both. Hiss has its own random stream on each side. *Why:* a tape's tracks pass the same capstan and the same heads, so their speed is the same and the image stays still. Their noise is not the same.

### Saturation

3. **The saturation is the Delay's:** `tanh` with first-order antiderivative anti-aliasing, started from 0 ([delay effect, rule 20](delay-effect.md#tape); Parker et al. 2016). Drive raises the level before it.
4. **Match is Drive's static match for its Tape mode** ([shapers, rules 12 and 38](shapers.md#drive-rules)). Drive's Tape mode has the same curve, the same +6 dB shelf before it, and the same +24 dB span, so its row already counts the shelf, and Tape reads it at the same `drive`. With Match on, turning Drive changes the character, and a -6 dBFS low tone keeps its level. With Match off, the output rises with Drive until the curve flattens it. *Why:* make-up gain is the norm in tape effects ([research](../research/2026-12-12-tape-processing.md#conventions)), and the row already exists, so Tape adds none. The shelf's settings are the constants Drive's row was built with, in `shaper::match_table`, so the two cannot drift apart.
5. **Emphasis around the tape.** A high shelf of +6 dB at 3 kHz, Q 0.707, comes before the drive, and its exact inverse, the same shelf at -6 dB, comes after the stage. A quiet signal passes them flat. Loud treble reaches the curve 6 dB hotter, so it saturates first. *Why:* a tape machine boosts the treble before the tape and cuts it after (Kadis, "Equalization"). **They are Drive's Tape shelves,** the same settings that Drive's Tape mode reads from `kudelma_dsp::shaper::match_table` ([shapers, rule 36](shapers.md#drive-rules)), run by the same `filter::eq` sections, so one shape has one implementation. They sit outside `tape::Stage`, so the Delay does not run them.
6. **No hysteresis and no bias.** *Why:* the Jiles-Atherton model needs a solver and 16 times oversampling (Chowdhury 2019, sections 3.2 and 5.1), and oversampling waits for latency compensation (#538). Without the loop, a bias control has nothing to act on. See [Out of scope](#out-of-scope).

### Speed

7. **Every loss depends on frequency over speed.** Halving the speed moves the loss down an octave (Chowdhury 2019, eq. 13 and 14). So Speed sets the loss's cutoff, the head bump, and the hiss together.
8. **The speed table.** Starting values, from the theory's trend, to be tuned by listening:

    | Speed | Low-pass setting | -6 dB point at 48 kHz | Head bump | Hiss offset |
    |---|---|---|---|---|
    | 1 7/8 ips | 3 kHz | 3 kHz | 50 Hz | +12 dB |
    | 3 3/4 ips | 6 kHz | 6 kHz | 13 Hz | +9 dB |
    | 7 1/2 ips | 10 kHz | 10 kHz | 25 Hz | +6 dB |
    | 15 ips | 15 kHz | 13.8 kHz | 51 Hz | +3 dB |
    | 30 ips | 20 kHz | 15.8 kHz | 102 Hz | 0 dB |

    - **The values are tuned, not measured.** They follow the papers' trend, a loss that rises with frequency over tape speed (`k = 2πf / v`, Chowdhury 2019, eq. 14), as the Delay's rule 20 does, and are set by listening.
    - **The low-pass setting** is the shared loss's low-pass ([The shared algorithm](#the-shared-algorithm)), held at 0.45 f_s. 3 3/4 ips is the Delay's 6 kHz. The setting does not halve with each halving of speed, because a real machine's playback equalisation makes up part of the loss.
    - **Above f_s / 4 the stage is darker than its setting.** The loss makes up the saturation's two-sample average only while its Q stays at or below 0.707, which holds up to f_s / 4: 12 kHz at 48 kHz ([delay effect, rule 20](delay-effect.md#tape)). Above it, the average's own loss, `cos(π f / f_s)`, dominates: at 48 kHz the pair is -8.1 dB at 15 kHz and -14.7 dB at 20 kHz, and 6 dB down at 13.8 and 15.8 kHz. So at 44.1 and 48 kHz, 15 and 30 ips differ less in the top end than in the bump and the hiss. At 96 kHz they are 6 dB down at their settings. *Why this is kept:* the stage is the Delay's, and a shelf outside it to win back the average's loss would be a second loss path the Delay does not have. At 15 and 30 ips the tape is already bright, and the table is tuned by listening.
    - **The head bump** of the open-reel speeds is `v / L` with L = 7.5 mm, a chosen starting value that puts 15 ips at 51 Hz: 381 mm/s over 7.5 mm. The sources say only that the bump follows the speed and depends on the head. The cassette's bump, 50 Hz, is a starting value too. At 3 3/4 ips the bump is below hearing, so only the fall below it shows.
    - **The hiss offset** adds 3 dB for each halving of speed. *Why:* a slower tape has less output for the same noise (Kadis).
9. **A change of speed glides, and never clicks.** The loss's cutoff and the bump's frequency move to the new speed's values over 100 ms, along a straight line in log frequency, recomputing their settings once per frame while they move. The hiss level moves over the same 100 ms. *Why:* the Delay's Analog mode already moves its loop filters' cutoff with the clock, frame by frame, with no click ([delay effect, rule 21](delay-effect.md#analog-b3)). The `filter::eq` sections keep their stability when their settings move at audio rate (`kudelma_dsp::filter::eq`). A filter whose settings glide needs no crossfade between two chains, as Drive's new curve does.

### Head bump

10. **The bump is a bell and a fall.** A peaking bell at the bump frequency `f_b`, Q 1, with a gain of `6 dB × bump`, a `filter::eq` section after the de-emphasis. The fall below it is the shared loss's 6 dB/octave high-pass, set to `f_b / 4`, at every `bump`. At `f_b` that high-pass is 0.26 dB down, the same at every `bump`, so the bell's lift is exactly its own gain.
    - *Why:* the response at low frequencies rises to a peak and falls away below it, and the peak follows the speed (Kadis, "Tape transport"; Chowdhury 2019, section 5.3; Mikkonen et al. 2023, section 7.1). The ripple of smaller peaks above it is left out: one bell keeps what is heard and costs little.
    - **The high-pass takes the place of the Delay's 40 Hz.** The shared loss takes its high-pass frequency as a setting: the Delay gives 40 Hz, and Tape gives `f_b / 4`, from 3.2 Hz at 3 3/4 ips to 25.5 Hz at 30 ips ([The shared algorithm](#the-shared-algorithm)). There is one high-pass, not two.
    - *Departure:* most tape effects move the bump only with the speed. One gives it its own amount ([research](../research/2026-12-12-tape-processing.md#how-common-each-feature-is)). An amount lets a player keep the speed's top end with less low end.

### Wow and flutter

11. **Wow and flutter move the read, as in the Delay.** The read is `B + a_w × w(t) + a_f × f(t)` samples, where `w(t)` and `f(t)` are the shared `tape::Wobble`'s two parts, which it gives in seconds, times f_s, `a_w` and `a_f` the gliding amounts of Wow and Flutter (below), and `B` the base delay (rule 12).
    - **The parts are the Delay's, unchanged:** wow is a 0.4 Hz sine of 1.5 ms plus a seeded drift of 1.5 ms with a new value each second, and flutter a 6 Hz sine of 0.05 ms ([delay effect, rule 20](delay-effect.md#tape)). At 100% the wow changes the pitch by about 0.85% and the flutter by about 0.19%.
    - *Why the same numbers:* the Delay at Wobble 100% and the Tape at Wow and Flutter 100% wobble alike, so a player who knows one knows the other, and the two never drift apart.
    - **Two knobs,** where the Delay has one. *Why:* separate wow and flutter is the common convention in detailed tape effects ([research](../research/2026-12-12-tape-processing.md#conventions)), and a player often wants the slow drift without the fast waver.
    - **The amounts move at a set rate.** Each amount, `a_w` or `a_f`, moves toward its knob in a straight line, by at most `1 / (0.6 s × f_s)` per frame, so a full turn from 0 to 100% takes 0.6 s. A modulated `wow` or `flutter` reaches the read the same way, so modulation faster than that is smoothed away. *Why:* the base delay is made from the amounts (rule 12), so how fast they move is how far the pitch bends. A straight line keeps the bend steady and bounded. *Departure:* the Delay glides its one amount with a one-pole of 250 ms, whose start is its fastest part: with Tape's base delay that start would bend the pitch by about 6%, a semitone.
    - **The read** is the 4-point Catmull-Rom read of [delay](delay.md) from 1 sample up. Below 1 sample it is a straight line between the sample just written and the one before, because the 4-point read needs a sample newer than the read point ([delay, rule 6](delay.md#rules)). Both reads give a whole sample exactly, so at 1 sample the switch has no step.
12. **The base delay follows the amounts, so at rest there is none.** `B = (a_w × 3 ms + a_f × 0.05 ms) × f_s` samples, the most each part can reach. So the read, `B` plus the offset, stays between 0 and `2B`, and never runs ahead of the write.
    - **At Wow and Flutter 0 the module adds no delay.** `B` and the offset are 0, the read is the sample just written, and the dry path's read is the input itself. A patch that uses Tape only for saturation or hiss, beside its dry signal, has no comb filter.
    - **Turning Wow or Flutter up from 0 adds up to about 3 ms, gliding.** `B` moves with the amounts, so the sound slides later and the pitch dips while it moves: from 0 to 100% Wow, `B` moves 3 ms in 0.6 s, a 0.5% dip, and the wobble's own amount rising adds as much again. With the wobble's own movement, the read's pitch change stays within about 2% while an amount moves, and within the Delay's 1% at rest. Turning them down slides it back. The help page says so.
    - *Why:* a fixed base delay would put a comb filter on every parallel patch, even with no wobble. Where wobble is wanted, the pitch movement is the point. No module adds a fixed latency yet, and latency compensation waits for #538 ([DSP algorithms, Quality, rule 3](dsp-algorithms.md#quality)).

### Hiss

13. **Hiss is seeded white noise through the shared loss.** Each side has its own `noise::Noise` on its own random stream (rule 16). Its level `L` in dBFS RMS is `-84 + 48 × hiss` plus the speed's offset (rule 8), whatever Drive and Match say. The noise's white output, even from -1 to 1, is -4.77 dBFS RMS (`1 / √3`), so it is scaled by `10^((L + 4.77) / 20)`. 0 is off: no noise is drawn and nothing is added. It passes its own copy of the loss at the speed's settings, so it is darker at a lower speed, then the de-emphasis and the head bump with the signal.
    - **It is steady.** It does not follow or duck under the input, and it does not stop in silence. *Why:* a tape's hiss is steady. A gate is an effect of its own, and a Gate after the Tape gives one.
    - *Why white through the loss:* the noise is laid down on the tape, so it passes the playback chain as the signal does (Mikkonen et al. 2023, section 2).
14. **The module is never silent with Hiss on.** A patch with Tape and Hiss above 0 is not silent with no input. Off is the default, so a new module adds no noise.

### Dropouts

15. **A dropout is a short rise in head spacing.** The spacing loss is `e^(-k d)` (Chowdhury 2019, eq. 13), so a lift dips the level and darkens the read at once, more in the treble.
    - **When:** each frame with no dropout running, a seeded draw of a whole 32-bit number starts one when it is below `round(dropouts × 2 / f_s × 2^32)`, a probability of `dropouts × 2 / f_s`. *Why a whole number:* at 192 kHz the probability is about 1e-5, near the step of an `f32` in 0 to 1. So at 100% the wait averages 0.5 s, and with the mean length of 85 ms there are about 103 dropouts a minute.
    - **How long and how deep:** each draws a length from 20 to 150 ms and a depth from 0.2 to 1. Over its length a raised-cosine envelope `e` rises from 0 to the depth and falls back.
    - **What it does:** the read passes a 12 dB/octave low-pass, Q 0.707, whose cutoff moves from 20 kHz (held at 0.45 f_s) down to 2 kHz at `e = 1`, along a straight line in log frequency, and a gain of `10^(-12 e / 20)`, -12 dB at `e = 1`. The low-pass runs at every frame, at its top cutoff between dropouts, so a dropout has no step at its start. At its top cutoff it takes at most 0.05 dB below 16 kHz at 44.1 and 48 kHz. The speed table's -6 dB points (rule 8) and their acceptance criterion measure the stage alone, without it.
    - *Why:* dropouts are the main thing a physical model without wear misses (Chowdhury 2019, section 5.2), and most colour effects offer them ([research](../research/2026-12-12-tape-processing.md#how-common-each-feature-is)). The numbers are starting values, to be tuned by listening.

### Seeds, state, and safety

16. **Every random part is seeded.** The output is bit-identical on every run (hard rule 3).
    - **The hiss and the dropouts take `seed`,** on the module's own random streams in the per-module scheme of #1140: the hiss on lane 0, one stream per side through the channel, and the dropouts on lane 1, channel 0 only, as both sides share them. The scheme keys each stream by the module's ID, so Tape never shares a stream with another kind of module.
    - *Why a Seed:* two Tape modules with one fixed seed would hiss identically, so on a patch with Tape on several tracks their hiss would sum 6 dB louder than separate noises, 3 dB. A different seed on each gives separate noise. It sits in the inspector, as the living systems' seeds do.
    - **The wow's drift takes `seed` too, and Seed 1 is the Delay's.** Its seed is the Delay's left-side fixed seed XOR `(seed - 1)`, outside the stream scheme, as the Reverb's seeds are. So at Seed 1 Tape's wobble is the Delay's exactly, and other seeds drift apart. The sines keep the Delay's start phase at every seed. *Why:* two Tapes on two tracks with different seeds should wow apart, as two machines do, not in step like one motor.
17. **Memory is allocated at `new`.** Two buffers per side, the wet and the dry, each of `ceil(2 × 3.05 ms × f_s) + 4` samples, the longest read, `2B` at full amounts, plus room for the 4-point read: about 1.2 KB per side at 48 kHz. `process` allocates nothing (hard rule 1). Block-size invariant: every smoother, the wobble, the dropout, and the glide step once per frame (hard rule 2).

### Mix and output

18. **`mix` is a linear blend.** *Why:* the wet and dry are read at the same base delay `B`, whatever the amounts, so they stay close in phase and their amplitudes add, as in the Shaper ([shapers, rule 13](shapers.md#shaper-rules)). With Wow or Flutter on, a partial mix moves the two apart and back: a slow chorus, which is a known use of tape.
19. **`reset` clears the buffers, the filters, the stage, and the dropout, restarts every stream from its seed, and snaps every smoother, the speed's glide, and the Wow and Flutter amounts to their knobs.** `param_glide` gives each its time: 10 ms for Drive, Head bump, and Hiss, 100 ms for Speed, and 0.6 s for Wow and Flutter, a full turn of their amounts. `copy_state_from` takes over the buffers and every running state, so a replacement keeps the sound.
20. **A non-finite input is read as 0** before the stage, so it never reaches a filter's memory. A non-finite modulated value is read as the parameter's default before the clamp.

## The shared algorithm

`kudelma_dsp::tape` holds what the Delay's Tape mode and the Tape module share. It follows [DSP algorithms](dsp-algorithms.md): plain structs, `tick` for one sample, `Copy` coefficients computed apart from `tick`, no allocation after `new`.

| Item | What it is |
|---|---|
| `Wobble` | The wow and the flutter as a read offset in seconds, from a seed and a start phase. `tick_parts` gives them apart. With `WOBBLE_MOST`, 3.05 ms. The Delay's Analog mode uses it too, so the move changes Analog's import, not its sound |
| `Saturation` | `tanh` by the antiderivative method (`shaper::Waveshaper` with `Curve::Saturate`), started from 0 |
| `LossCoefficients::new(low_pass_hz, high_pass_hz, sample_rate)` | The 12 dB/octave low-pass with the make-up for the saturation's two-sample average in its damping, held at 0.45 f_s and at Q 0.707 at most, so the make-up holds up to f_s / 4, and the 6 dB/octave one-pole high-pass ([delay effect, rule 20](delay-effect.md#tape)) |
| `Loss` | The two filters' state |
| `Stage` | `Saturation`, then `Loss`: the Delay's Tape colour stage |

- **The Delay's Tape colour stage is `tape::Stage`,** with a low-pass at 6 kHz and a high-pass at 40 Hz. The Delay's wobble is `tape::Wobble`.
- **Same arithmetic, so the same sound.** `Stage::tick` runs the same operations in the same order as the Delay's stage: the shaper's output in `f64` cast to `f32`, the low-pass's low output, then the high-pass's high output. The Delay's reference renders `delay_effect_tape` and `delay_effect_analog` are bit-identical through the shared code. Three things keep it so:
  - `LossCoefficients::new` holds the low-pass at 0.45 f_s **before** it computes the damping, as the Delay does today;
  - the high-pass is the one-pole, `filter::one_pole`, not another section;
  - `Stage` resets its saturation with `reset_to(0.0)`, as the Delay's stage does, not with `Waveshaper::reset`, which would take the first input as its memory.
- **What stays out of `Stage`.** The emphasis shelves, the drive gain, the match, the head bump, the hiss, and the dropouts belong to the Tape module. *Why:* a shelf at 0 dB or a gain of exactly 1 is not guaranteed to leave a sample bit for bit, so the Delay must not run them at all.
- **New, for the Tape module:** `Dropout` (the seeded events of rule 15, with its envelope) and `tape::speed`, the table of rule 8. The hiss is `noise::Noise` through a `Loss`, and the head bump is one `filter::eq` bell with the loss's high-pass, so neither needs a type of its own.
- **Tests against theory** in `tape/tests.rs`: the loss with its average is 6 dB down at its cutoff and has no peak (moved from the Delay's tests), the wobble's bound and slope, the dropout's rate over a long run and its envelope's bound, and the same seed giving the same output.

## Panel

- **The order:** header; the ports, `in` on the left and `out` on the right; the face; a row with Speed and Match; then two rows of knobs.
- **First knob row:** Drive, Wow, Flutter, Head bump.
- **Second knob row:** Hiss, Dropouts, Mix, Output.
- **Seed** is in the inspector only.
- **Spoken line:** "Tape, 15 ips. Drive +6 dB, wow 20%, flutter 10%, hiss off." Wow, flutter, and dropouts are left out at 0. Hiss is always said, "hiss off" or "hiss -60 dB", so a player knows whether the module adds noise. With Match off it ends ", match off".
- **The face** is the Transfer curve archetype, as Drive's: the tape's curve at the current Drive, emphasis included. It is built with Drive's face ([module faces, The archetypes](module-faces.md#the-archetypes)). *Why not a tape loop:* here the heads' gap is at most 6 ms, with no time control, so a loop would show almost nothing that changes. The knobs move the curve. A tape-loop form may come later, once the Delay's Tape face exists.

## Acceptance criteria

- [ ] The shared algorithm: the Delay's reference render `delay_effect_tape` and every Delay test give the same output, bit for bit, through `kudelma_dsp::tape`. (reference render)
- [ ] With every knob at its default but `bump` at 0 and Match on, a -6 dBFS sine at 1 kHz at 15 ips comes out within 0.5 dB of its input, with no delay beyond the saturation's half sample. (unit test)
- [ ] Wow and Flutter at 0: a parallel patch of the dry input and Tape at Drive 0, Match on, mixed 50/50, has no notch from 100 Hz to 10 kHz deeper than 1 dB. (unit test)
- [ ] With Match on, a -6 dBFS 100 Hz sine keeps its level within 0.5 dB across the Drive range. (unit test)
- [ ] The stage at each speed is 6 dB down at the table's setting, within 0.1 dB, where the setting is at most f_s / 4, and at the table's -6 dB point within 2% at 48 kHz otherwise. It has no peak, at 44.1 and 48 kHz. (unit test)
- [ ] At each open-reel speed, the output at `f_b` with `bump` 1 is 6 dB above the output with `bump` 0, within 0.1 dB. (unit test)
- [ ] Wow and Flutter at 100%: the read is never more than 6.1 ms behind the write and never ahead of it. With Wow and Flutter at 100%, the offset from `B` is within 1e-9 samples of the Delay's Tape offset at Wobble 100%, depth 1, with the Delay's left side's seed and start, at Seed 1. Turning Wow and Flutter from 0 to 100% at once keeps the read's slope within 2.1% and has no step. (unit test)
- [ ] A change of speed while a sine plays has no step larger than the sine's own largest step plus 1e-3. (unit test)
- [ ] Hiss at 1, 30 ips, silent input, any Drive: the noise source's level is -36 dBFS within 1 dB before its loss, and each side's noise differs. Hiss at 0: the output of silence is exactly 0. (unit test)
- [ ] Dropouts at 1 over 60 s: between 80 and 125 dropouts, none deeper than -12 dB, none longer than 150 ms. (unit test)
- [ ] Wow modulated to 5 reads as 1: the read is never ahead of the write and never more than 6.1 ms behind. Head bump modulated to 5 lifts at most 6 dB. (unit test)
- [ ] Two Tapes with different seeds hiss, drop out, and wow apart; with the same seed, identically. (unit test)
- [ ] Two renders of one patch are bit-identical, and the output does not depend on the block size. (module test harness)
- [ ] No allocation in `process`; `tape` items in `crates/kudelma-dsp/tests/no_alloc.rs` and `src/static_checks.rs`. (unit test)
- [ ] A reference render, a help page in `docs/modules/`, a module sheet looked at before review, the catalogue status, and one example patch. The help page says that Wow and Flutter delay the sound by up to about 3 ms, gliding. (checks)

## Out of scope

- **Hysteresis and bias.** The Jiles-Atherton loop, a Bias control, the dead zone, and hiss made by the loop. They need a solver and oversampling (rule 6). A later Quality level could add them when #538 lands.
- **Record and playback equalisation standards** (NAB, IEC), a calibration level, and a tape type or formulation list.
- **Compression** as its own control. Drive and the curve give the tape's own soft compression.
- **Azimuth, crosstalk, print-through, and modulation noise.**
- **Noise reduction** encode and decode, as the Delay leaves out companding ([delay effect, rule 21](delay-effect.md#analog-b3)).
- **Tape stop and speed changes that bend the pitch.** They are Buffer repeat (MT-FX-04) and Varispeed (MT-FX-07). Speed here is a voicing: it never changes the pitch.
- **A stereo wobble,** with the sides moving apart. Both sides share the transport (rule 2).
- **Hiss that follows or ducks under the input.**

## Sources

1. J. Chowdhury, "Real-Time Physical Modelling for Analog Tape Machines", *Proc. 22nd Int. Conf. Digital Audio Effects (DAFx-19)*, Birmingham, 2019, pp. 292-298. Eq. 13 and 14 (playback losses and wave number), sections 3.2 and 5.1 (hysteresis and its oversampling), 4.4 (wow and flutter), 5.2 and 5.3 (hiss, dropouts, head bump).
2. J. Kadis, "Magnetic Recording: Analog Tape", lecture notes, CCRMA, Stanford University. https://ccrma.stanford.edu/~jay/subpages/Lectures/Lecture7-Magnetic_recording.pdf. Sections "Equalization", "Tape transport", and the loss terms.
3. O. Mikkonen, A. Wright, E. Moliner, and V. Välimäki, "Neural Modeling of Magnetic Tape Recorders", *Proc. 26th Int. Conf. Digital Audio Effects (DAFx23)*, Copenhagen, 2023. Sections 2 (noise), 3.1 (timing), and 7.1 (head bump).
4. J. D. Parker, V. Zavalishin, and E. Le Bivic, "Reducing the Aliasing of Nonlinear Waveshaping Using Continuous-Time Convolution", *Proc. 19th Int. Conf. Digital Audio Effects (DAFx-16)*, Brno, 2016. Eq. 9, 10, and 20.
