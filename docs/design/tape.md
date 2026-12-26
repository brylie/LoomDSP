# Tape Specification

A Tape module (`MT-FX-18`) that gives a sound the colour of analogue tape, and the shared tape algorithm in `kudelma-dsp` that it and the Delay's Tape mode both use.

- **Kind:** living specification.
- **Status:** Implemented. The [Panel](#panel)'s face waits for the Transfer curve ([#951](https://github.com/brylie/LoomDSP/issues/951)).
- **Decision behind it:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room), [ADR-0020](../adr/0020-inferred-channel-count.md) (stereo ports), [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (algorithms in `kudelma-dsp`), [ADR-0043](../adr/0043-unpatched-means-normalled.md) (normals). No new ADR: the choices below are rules with their reasons.
- **Use case and requirements:** [FR-LIB-15](../product/requirements.md#5-module-library-lib), [NFR-RT-01](../product/non-functional-requirements.md#real-time-safety-rt), [NFR-SND-02](../product/non-functional-requirements.md#sound-quality-and-determinism-snd). Catalogue: MT-FX-18, trait Mix and output.
- **Evidence:** [Tape processing, 2026-12-12](../research/2026-12-12-tape-processing.md), a research snapshot of the theory and of what tape effects offer.
- **Background:** [Distortion and aliasing](../learn/distortion-and-aliasing.md), [Delays and interpolation](../learn/delays-and-interpolation.md).
- **Prior art:** tape recorders and tape effects, named only to explain an idea. The module is designed from the sources under [Sources](#sources).
- **Sibling:** the Delay's Tape mode ([delay effect, rule 20](delay-effect.md#tape)) uses the same saturation, loss, and wobble ([The shared algorithm](#the-shared-algorithm)).
- **Code:** `crates/kudelma-dsp/src/tape.rs` (the shared algorithm), `crates/kudelma-modules/src/fx/tape.rs` (the module). Both are built, and the Delay runs on the shared algorithm.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

> My drum bus sounds too clean and too still. I put a Tape module on it at 15 ips and push Drive until the peaks round off, without the level jumping. A touch of Wow makes the pads breathe, and a little hiss glues it together. On a lo-fi patch I drop the speed to 1⅞, and the top goes dull, the bass bumps up, and Flutter makes it waver like an old cassette. When I bounce it twice, it sounds the same both times.

## Behaviour

`core.fx.tape`, name "Tape", category Effect, family Filters and effects. Its description holds the words "saturation", "wow", "flutter", and "hiss", so a search for any of them finds it.

| | |
|---|---|
| Inputs | `in`, "Input" (audio, `Stereo`, default 0) |
| Outputs | `out`, "Output" (audio, `Stereo`) |
| Display values | None |
| Parameters | See the table below |
| Panel | See [Panel](#panel) |

### Parameters

| Parameter | Label | Range | Default | Mapping and notes |
|---|---|---|---|---|
| `speed` | Speed | 1⅞, 3¾, 7½, 15, 30 ips | 15 ips | Choice, a select list. [Choices go by name](port-and-parameter-text.md#choices-go-by-name), so a file holds "7½ ips". Value text "15 ips". Moves the loss, the head bump, and the hiss ([rule 8](#speed)) |
| `drive` | Drive | 0 to 1 | 0 | Linear. A gain from 0 to +24 dB, even in dB: `g = 10^(24 × drive / 20)`. Value text in whole dB, "+12 dB" at 0.5. Smoothed 10 ms |
| `match` | Match | 0 Off, 1 On | On | Toggle. Drive's static match for its Tape mode ([rule 4](#saturation)) |
| `wow` | Wow | 0 to 1, shown as 0 to 100% | 0 | Linear. The amount moves toward it at a set rate ([rule 11](#wow-and-flutter)) |
| `flutter` | Flutter | 0 to 1, shown as 0 to 100% | 0 | Linear. The amount moves toward it at a set rate |
| `bump` | Head bump | 0 to 1, shown as 0 to 100% | 0.5 | Linear, smoothed 10 ms. 0 to +6 dB at the bump |
| `hiss` | Hiss | 0 to 0.0158, shown as Off to -36 dB | 0 (Off) | The hiss's RMS level at 30 ips, saved as a gain on the [decibel mapping](modulation.md#parameter-mapping) with its floor at -84 dB, so the knob's travel is even in dB from -84 to -36 dB. 0 [reads "Off"](port-and-parameter-text.md#rules), and a typed "off" sets it. The speed adds its offset ([rule 13](#hiss)). Smoothed 10 ms along the travel |
| `dropouts` | Dropouts | 0 to 1, shown as 0 to 100% | 0 | Linear, not smoothed. How often the tape lifts from the head ([rule 15](#dropouts)) |
| `mix` | Mix | 0 to 1, shown as 0 to 100% | 1 | Linear blend ([rule 18](#mix-and-output)). Smoothed 10 ms |
| `seed` | Seed | 1 to 65,535 | 1 | Whole number. Picks the hiss, the dropouts, and the wow's drift ([rule 16](#seeds-state-and-safety)). In the inspector |
| `output` | Output | 0 to 3.98, shown as −∞ to +12 dB | 1 (0 dB) | As the Wave Shaper's |

Every parameter takes modulation (ADR-0014), the choices too, one value per frame. **Every value, saved or modulated, is clamped to its range on each frame, before any smoothing or glide,** as the Delay does: a modulated Wow of 3 is read as 1, and a modulated Head bump of 5 as 1. A modulated `speed` glides as a turned one does (rule 9), and a modulated `match` moves its weight over 10 ms, as the Wave Shaper's does.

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
6. **No hysteresis and no bias.** *Why:* the Jiles-Atherton model needs a solver and 16 times oversampling (Chowdhury 2019, "Hysteresis" and "Oversampling"), and oversampling waits for latency compensation (#538). Without the loop, a bias control has nothing to act on. See [Out of scope](#out-of-scope). **Without oversampling, hot treble aliases a little:** at 15 ips and 48 kHz, the loudest false tone of a -6 dBFS tone at 5 kHz is 40 dB below it at +12 dB of Drive, and 30 dB at +24 dB.

### Speed

7. **Every loss depends on frequency over speed.** Halving the speed moves the loss down an octave (Chowdhury 2019, eq. 13 and 14). So Speed sets the loss's cutoff, the head bump, the hiss, and how dull a dropout is.
8. **The speed table.** Starting values, from the theory's trend, to be tuned by listening:

    | Speed | Low-pass setting | -6 dB point at 48 kHz | Head bump | Hiss low-pass | Hiss offset |
    |---|---|---|---|---|---|
    | 1⅞ ips | 3 kHz | 3 kHz | 50 Hz | 12 kHz | +8 dB |
    | 3¾ ips | 6 kHz | 6 kHz | 13 Hz | 20 kHz | +6 dB |
    | 7½ ips | 10 kHz | 10 kHz | 25 Hz | 20 kHz | +4 dB |
    | 15 ips | 15 kHz | 13.8 kHz | 51 Hz | 20 kHz | +2 dB |
    | 30 ips | 20 kHz | 15.8 kHz | 102 Hz | 20 kHz | 0 dB |

    - **The values are tuned, not measured.** They follow the papers' trend, a loss that rises with frequency over tape speed (`k = 2πf / v`, Chowdhury 2019, eq. 14), as the Delay's rule 20 does, and are set by listening.
    - **The low-pass setting** is the shared loss's low-pass ([The shared algorithm](#the-shared-algorithm)), held at 0.45 f_s. 3¾ ips is the Delay's 6 kHz. The setting does not halve with each halving of speed, because a real machine's playback equalisation makes up part of the loss.
    - **Above f_s / 4 the stage is darker than its setting.** The loss makes up the saturation's two-sample average only while its Q stays at or below 0.707, which holds up to f_s / 4: 12 kHz at 48 kHz ([delay effect, rule 20](delay-effect.md#tape)). Above it, the average's own loss, `cos(π f / f_s)`, dominates: at 48 kHz the pair is -8.1 dB at 15 kHz and -14.7 dB at 20 kHz, and 6 dB down at 13.8 and 15.8 kHz. So at 44.1 and 48 kHz, 15 and 30 ips differ less in the top end than in the bump and the hiss. At 96 kHz they are 6 dB down at their settings. *Why this is kept:* the stage is the Delay's, and a shelf outside it to win back the average's loss would be a second loss path the Delay does not have. At 15 and 30 ips the tape is already bright, and the table is tuned by listening.
    - **The head bump** of the open-reel speeds is `v / L` with L = 7.5 mm, a chosen starting value that puts 15 ips at 51 Hz: 381 mm/s over 7.5 mm. The sources say only that the bump follows the speed and depends on the head. The cassette's bump, 50 Hz, is a starting value too. At 3¾ ips the bump is below hearing, so only the fall below it shows.
    - **The hiss low-pass** is what the playback head's gap leaves of the hiss ([rule 13](#hiss)): `v / 2g`, with a gap g of 2 µm, held at 20 kHz. The filter is 3 dB down there, near the 3.9 dB of the gap loss `sin(kg/2) / (kg/2)` (Kadis, "Gap Loss"). The gap is a chosen value.
    - **The hiss offset** adds 2 dB for each halving of speed. *Why:* a slower tape has less output for the same noise (Kadis). The size of the step is set by listening.
9. **A change of speed glides, and never clicks.** The loss's cutoff and the bump's frequency move to the new speed's values over 100 ms, along a straight line in log frequency, recomputing their settings once per frame while they move. The hiss level moves over the same 100 ms. A new speed on the way starts a new 100 ms line from the values it has reached. *Why:* the Delay's Analog mode already moves its loop filters' cutoff with the clock, frame by frame, with no click ([delay effect, rule 21](delay-effect.md#analog-b3)). The `filter::eq` sections keep their stability when their settings move at audio rate (`kudelma_dsp::filter::eq`). A filter whose settings glide needs no crossfade between two chains, as Drive's new curve does.

### Head bump

10. **The bump is a bell and a fall.** A peaking bell at the bump frequency `f_b`, Q 1, with a gain of `6 dB × bump`, a `filter::eq` section after the de-emphasis. The fall below it is the shared loss's 6 dB/octave high-pass, set to `f_b / 4`, at every `bump`. At `f_b` that high-pass is 0.26 dB down, the same at every `bump`, so the bell's lift is exactly its own gain.
    - *Why:* the response at low frequencies rises to a peak and falls away below it, and the peak follows the speed (Kadis, "Tape transport"; Chowdhury 2019, "Results"; Mikkonen et al. 2023, section 7.1). The ripple of smaller peaks above it is left out: one bell keeps what is heard and costs little.
    - **The high-pass takes the place of the Delay's 40 Hz.** The shared loss takes its high-pass frequency as a setting: the Delay gives 40 Hz, and Tape gives `f_b / 4`, from 3.2 Hz at 3¾ ips to 25.5 Hz at 30 ips ([The shared algorithm](#the-shared-algorithm)). There is one high-pass, not two.
    - *Departure:* most tape effects move the bump only with the speed. One gives it its own amount ([research](../research/2026-12-12-tape-processing.md#how-common-each-feature-is)). An amount lets a player keep the speed's top end with less low end.

### Wow and flutter

11. **Wow and flutter move the read, as in the Delay.** The read is `B + a_w × w(t) + a_f × f(t)` samples, where `w(t)` and `f(t)` are the shared `tape::Wobble`'s two parts, which it gives in seconds, times f_s, `a_w` and `a_f` the gliding amounts of Wow and Flutter (below), and `B` the base delay (rule 12).
    - **The parts are the Delay's, unchanged:** wow is a 0.4 Hz sine of 1.5 ms plus a seeded drift of 1.5 ms with a new value each second, and flutter a 6 Hz sine of 0.05 ms ([delay effect, rule 20](delay-effect.md#tape)). At 100% the wow changes the pitch by about 0.85% and the flutter by about 0.19%.
    - *Why the same numbers:* the Delay at Wobble 100% and the Tape at Wow and Flutter 100% wobble alike, so a player who knows one knows the other, and the two never drift apart.
    - **Two knobs,** where the Delay has one. *Why:* separate wow and flutter is the common convention in detailed tape effects ([research](../research/2026-12-12-tape-processing.md#conventions)), and a player often wants the slow drift without the fast waver.
    - **The amounts move at a set rate.** Each amount, `a_w` or `a_f`, moves toward its knob in a straight line, by at most `1 / (0.6 s × f_s)` per frame, so a full turn from 0 to 100% takes 0.6 s. A modulated `wow` or `flutter` reaches the read the same way, so modulation faster than that is smoothed away. *Why:* the base delay is made from the amounts (rule 12), so how fast they move is how far the pitch bends. A straight line keeps the bend steady and bounded. *Departure:* the Delay glides its one amount with a one-pole of 250 ms, whose start is its fastest part: with Tape's base delay that start would bend the pitch by about 6%, a semitone.
    - **The read** is the 4-point Catmull-Rom read of [delay](delay.md) from 1 sample up. Below 1 sample it is the cubic through the four newest samples (Lagrange), because the 4-point read needs a sample newer than the read point ([delay, rule 6](delay.md#rules)). Both reads give a whole sample exactly, so at 1 sample the switch has no step. It is `DelayLine::tick_from_zero`.
    - **Between two samples a read changes the treble a little,** as every read of [delay](delay.md) does. At 48 kHz, below 1 sample it is within 1 dB up to 15 kHz. From 1 sample up it takes up to 0.6 dB at 10 kHz and 2.6 dB at 15 kHz, halfway between two samples. The dry sound of Mix has the same small loss, and the wet sound's changes as the read moves.
12. **The base delay follows the amounts, so at rest there is none.** `B = (a_w × 3 ms + a_f × 0.05 ms) × f_s` samples, the most each part can reach. So the read, `B` plus the offset, stays between 0 and `2B`, and never runs ahead of the write.
    - **At Wow and Flutter 0 the module adds no delay.** `B` and the offset are 0, the read is the sample just written, and the dry path's read is the input itself. A patch that uses Tape only for saturation or hiss, beside its dry signal, has no comb filter.
    - **Turning Wow up from 0 adds up to 3 ms, gliding, and Flutter up to 0.05 ms.** At full Wow the wobble then moves the read between 0 and about 6 ms, and with Flutter alone between 0 and 0.1 ms. `B` moves with the amounts, so the sound slides later and the pitch dips while it moves: from 0 to 100% Wow, `B` moves 3 ms in 0.6 s, a 0.5% dip, and the wobble's own amount rising adds as much again. With the wobble's own movement, the read's pitch change stays within about 2% while an amount moves, and within about 1% at rest. While the sines glide to a new seed's phase ([rule 16](#seeds-state-and-safety)) it stays within 1.2%. Turning them down slides it back. The help page says so.
    - *Why:* a fixed base delay would put a comb filter on every parallel patch, even with no wobble. Where wobble is wanted, the pitch movement is the point. No module adds a fixed latency yet, and latency compensation waits for #538 ([DSP algorithms, Quality, rule 3](dsp-algorithms.md#quality)).

### Hiss

13. **Hiss is seeded white noise through a loss of its own.** Each side draws white noise, `noise::next_white`, on its own random stream (rule 16). Its RMS level is the `hiss` gain times the speed's offset (rule 8), whatever Drive and Match say. White noise even from -1 to 1 is -4.77 dBFS RMS (`1 / √3`), so it is also scaled by √3. 0 is off: no noise is drawn and nothing is added, and noise already in the loss rings out. It passes a loss with the speed's hiss low-pass (rule 8) and the same high-pass as the signal's, then the de-emphasis and the head bump with the signal.
    - **The knob's level is the noise's before the loss.** What comes out is quieter: at 48 kHz and the top of the knob, about -35 dBFS at 1⅞ ips, with its 8 dB offset, and -41.5 dBFS at 30 ips.
    - **It is as loud at every sample rate,** within 0.5 dB from 48 to 192 kHz, and so is what its own loss leaves at 10 kHz. The noise is also scaled by `√(f_s / 48 kHz)`. *Why:* white noise spreads evenly up to half the rate, so at a higher rate less of it lies where people hear.
    - **It is steady.** It does not follow or duck under the input, and it does not stop in silence. *Why:* a tape's hiss is steady. A gate is an effect of its own, and a Gate after the Tape gives one.
    - *Why a loss of its own:* the signal's loss stands for all the treble a tape loses, in recording and in playback. The noise is on the tape already, so only the playback touches it, and it stays bright on a slow, dull tape. Mikkonen et al. (2023, section 3.3) add the noise after the whole signal chain. No source here gives the noise's exact spectrum, so its colour is tuned by listening. It is a `LossCoefficients` too, with a plain low-pass, Q 0.707: the noise does not pass the saturation, so nothing makes up for its average. A glide of the speed works out this one more set a frame.
14. **The module is never silent with Hiss on.** A patch with Tape and Hiss above 0 is not silent with no input. Off is the default, so a new module adds no noise.

### Dropouts

15. **A dropout is a short rise in head spacing.** The spacing loss is `e^(-k d)` (Chowdhury 2019, eq. 13), so a lift dips the level and darkens the read at once, more in the treble.
    - **When:** each frame with no dropout running, a seeded draw of a whole 32-bit number starts one when it is below `round(dropouts × 2 / f_s × 2^32)`, a probability of `dropouts × 2 / f_s`. *Why a whole number:* at 192 kHz the probability is about 1e-5, near the step of an `f32` in 0 to 1. So at 100% the wait averages 0.5 s, and with the mean length of 145 ms there are about 93 dropouts a minute.
    - **How long and how deep:** each draws a length from 40 to 250 ms and a depth from 0.4 to 1. Over its length a raised-cosine envelope `e` rises from 0 to the depth and falls back, so both ends are soft.
    - **A few are shallow ones.** The depth is also times `min(1, 0.25 + 1.875 × dropouts)` as the dropout starts: a quarter just above 0, and all of it from 40% up. *Why:* the start of the knob should be subtle, and rare deep dropouts are not.
    - **What it does:** the read passes a 12 dB/octave low-pass, Q 0.707, whose cutoff moves by `e (2 - e)` of the way from 20 kHz (held at 0.45 f_s) down to an eighth of the speed's low-pass setting, along a straight line in log frequency, and a gain of `10^(-18 e² / 20)`, -18 dB at `e = 1`. So the treble goes first and the level follows. *Why it follows the speed:* the spacing loss is 54.6 dB per wavelength of spacing (Kadis, "Spacing Loss"), and a slower tape has shorter wavelengths. A fixed cutoff would hardly show on a tape that is already dull. The low-pass runs at every frame, at its top cutoff between dropouts, so a dropout has no step at its start. At its top cutoff it takes 0.06 dB at 16 kHz at 44.1 kHz and 0.20 dB at 48 kHz, and less below. The speed table's -6 dB points (rule 8) and their acceptance criterion measure the stage alone, without it.
    - *Why:* dropouts are the main thing a physical model without wear misses (Chowdhury 2019, "Results"), and most colour effects offer them ([research](../research/2026-12-12-tape-processing.md#how-common-each-feature-is)). The numbers are starting values, to be tuned by listening.

### Seeds, state, and safety

16. **Every random part is seeded.** The output is bit-identical on every run (hard rule 3).
    - **The hiss and the dropouts take `seed`,** on the module's own random streams in the per-module scheme of #1140: the hiss on lane 0, one stream per side through the channel, and the dropouts on lane 1, channel 0 only, as both sides share them. The scheme keys each stream by the module's ID, so Tape never shares a stream with another kind of module.
    - *Why a Seed:* two Tape modules with one fixed seed would hiss identically, so on a patch with Tape on several tracks their hiss would sum 6 dB louder than separate noises, 3 dB. A different seed on each gives separate noise. It sits in the inspector, as the living systems' seeds do.
    - **The wow's drift takes `seed` too, and Seed 1 is the Delay's.** Its seed is the Delay's left-side fixed seed XOR `(seed - 1)`, outside the stream scheme, as the Reverb's seeds are. The sines start at the Delay's phase at Seed 1, and `0.618 × (seed - 1)` cycles on at the others, the golden ratio, so the first few seeds start well apart. Some pairs further on, such as 1 and 14, start close together, and then only the drift tells them apart. So at Seed 1 Tape's wobble is the Delay's exactly, and other seeds drift apart. *Why:* two Tapes on two tracks with different seeds should wow apart, as two machines do, not in step like one motor.
    - **A new seed while it plays makes no step.** The hiss and the dropouts start their new streams at once, and a dropout that runs goes on to its end. The hiss keeps its level. The sines glide to the new seed's phase, the short way round at 1/8 of a cycle a second, so in at most 4 s two Tapes are as far apart as after a reload. The drift draws its next value from the new seed.
    - **Voices share the wow, and not the hiss.** Each voice of a bundle has its own hiss and dropouts, on the stream scheme's voice, so many voices sum as separate noises do. Voices that start together drift with one wow, from the same seed: the voices of one chord are on one tape. A voice added while the patch plays starts its wow from the seed's start ([polyphony](polyphony.md)). `copy_state_from` carries the wow, the buffers, and every other state over, and starts the hiss and the dropouts again from the seed ([stereo, rule 27](stereo.md#rules)).
17. **Memory is allocated at `new`.** Two buffers per side, the wet and the dry, each of `ceil(2 × 3.05 ms × f_s) + 4` samples, the longest read, `2B` at full amounts, plus room for the 4-point read: about 1.2 KB each at 48 kHz, so 2.4 KB per side. `process` allocates nothing (hard rule 1). Block-size invariant: every smoother, the wobble, the dropout, and the glide step once per frame (hard rule 2).

### Mix and output

18. **`mix` is a linear blend.** *Why:* the wet and dry are read at the same base delay `B`, whatever the amounts, so they stay close in phase and their amplitudes add, as in the Wave Shaper ([shapers, rule 13](shapers.md#wave-shaper-rules)). With Wow or Flutter on, a partial mix moves the two apart and back: a slow chorus, which is a known use of tape.
    - **Beside its own dry sound there is no comb, but the treble falls.** The tape's filters turn the phase of the treble, so an even mix with the dry sound at 15 ips and 48 kHz is 0.9 dB down at 5 kHz, 2.7 dB at 8 kHz, and 4.7 dB at 10 kHz. It has one broad dip, 10.9 dB down near 14 kHz, and comes back to 6 dB down, the dry sound alone. At slower speeds the dip is lower: 7.9 dB down near 4.8 kHz at 1⅞ ips. At 1 kHz the tape is 0.9 samples late in phase through the stage, and 1.1 samples with the read's low-pass (rule 15). *Why not delay the dry sound to match:* the phase differs at each frequency, so no one delay matches it.
19. **`reset` clears the buffers, the filters, the stage, and the dropout, restarts every stream from its seed, and snaps every smoother, the speed's glide, and the Wow and Flutter amounts to their knobs.** `param_glide` gives the value now of Drive, Head bump, Hiss, Mix, and Output while they glide, and the amount now of Wow and Flutter while it moves. Speed is a choice and reports nothing. `copy_state_from` is in rule 16.
20. **A non-finite input is read as 0** before the stage, so it never reaches a filter's memory. A non-finite modulated value is read as the parameter's default before the clamp.
21. **It costs about 0.6% of real time** for one stereo voice on the development machine, at 48 kHz and 128 frames, and about 0.92% while the speed glides. The benchmarks are `fx-tape`. *Why more in a glide:* the filters' settings are worked out again at every frame (rule 9).

## The shared algorithm

`kudelma_dsp::tape` holds what the Delay's Tape mode and the Tape module share. It follows [DSP algorithms](dsp-algorithms.md): plain structs, `tick` for one sample, `Copy` coefficients computed apart from `tick`, no allocation after `new`.

| Item | What it is |
|---|---|
| `Wobble` | The wow and the flutter as a read offset in seconds, from a seed and a start phase. `tick_parts` gives them apart. With `WOBBLE_MOST`, 3.05 ms. The Delay's Analog mode uses it too, so the move changes Analog's import, not its sound |
| `Saturation` | `tanh` by the antiderivative method (`shaper::Waveshaper` with `Curve::Saturate`), started from 0 |
| `LossCoefficients::new(low_pass_hz, high_pass_hz, sample_rate)` | The 12 dB/octave low-pass with the make-up for the saturation's two-sample average in its damping, held at 0.45 f_s and at Q 0.707 at most, so the make-up holds up to f_s / 4, and the 6 dB/octave one-pole high-pass ([delay effect, rule 20](delay-effect.md#tape)) |
| `Loss` | The two filters' state |
| `Stage` | `Saturation`, then `Loss`: the Delay's Tape colour stage |
| `Speed`, `SPEEDS` | The table of [rule 8](#speed). `toward` gives the values between two speeds (rule 9), `loss` the signal's `LossCoefficients`, `hiss_loss` the hiss's, from the gap loss (Kadis, "Gap Loss") with a chosen gap of 2 µm, and `bump` the bell |
| `Dropout` | The seeded events of [rule 15](#dropouts): `tick` gives the envelope `e` |
| `LiftCoefficients`, `Lift` | What `e` does to the read: the low-pass and the gain of rule 15 |

- **The Delay's Tape colour stage is `tape::Stage`,** with a low-pass at 6 kHz and a high-pass at 40 Hz. The Delay's wobble is `tape::Wobble`.
- **Same arithmetic, so the same sound.** `Stage::tick` runs the same operations in the same order as the Delay's stage: the shaper's output in `f64` cast to `f32`, the low-pass's low output, then the high-pass's high output. The Delay's reference renders `delay_effect_tape` and `delay_effect_analog` are bit-identical through the shared code. Three things keep it so:
  - `LossCoefficients::new` holds the low-pass at 0.45 f_s **before** it computes the damping, as the Delay does today;
  - the high-pass is the one-pole, `filter::one_pole`, not another section;
  - `Stage` resets its saturation with `reset_to(0.0)`, as the Delay's stage does, not with `Waveshaper::reset`, which would take the first input as its memory.
- **What stays out of `Stage`.** The emphasis shelves, the drive gain, the match, the head bump, the hiss, and the dropouts belong to the Tape module. *Why:* a shelf at 0 dB or a gain of exactly 1 is not guaranteed to leave a sample bit for bit, so the Delay must not run them at all.
- **The hiss and the head bump need no type of their own.** The hiss is `noise::next_white`, times `HISS_FULL` (√3), its RMS level, and the scale for the sample rate (rule 13), through a `Loss`. The head bump is one `filter::eq` bell, whose shape `Speed::bump` gives, with the loss's high-pass.
- **Tests against theory** in `tape/tests.rs`: the loss with its average is 6 dB down at its cutoff and has no peak (the Delay's tests check the same through the module), the stage against a copy of the Delay's earlier colour stage, bit for bit, the wobble's bound and slope, the speed table's levels, the bump's lift, the hiss's level, the dropouts' rate over a long run, their lengths, depths, and envelope's bound, and the same seed giving the same output.

## Panel

- **12 by 15 grid units,** in columns of 3.
- **The order:** header; the ports, `in` on the left and `out` on the right; the face, 12 by 6; a row with Speed, a select list as wide as Drive's Mode, and Match, a switch; then two rows of knobs.
- **First knob row:** Drive, Wow, Flutter, Head bump. The tile says "Bump", as "Head bump" is wider than its column. The knob's name for a screen reader, its hover text, and the inspector say "Head bump".
- **Second knob row:** Hiss, Dropouts, Mix, Output.
- **Seed** is in the inspector only.
- **Spoken line:** "Tape, 15 inches per second. Drive +6 dB, wow 20%, flutter 10%, hiss off." The slower speeds are said as numbers, "7.5 inches per second". *Why:* a screen reader may read "ips" as a word. Wow, flutter, and dropouts are left out at 0. Hiss is always said, "hiss off" or "hiss −60.0 dB", so a player knows whether the module adds noise. With Match off it ends ", match off".
- **The face** is "none yet": it takes the Transfer curve archetype, as Drive's does ([module faces, The archetypes](module-faces.md#the-archetypes)). Until it is built, the tile draws Drive's shape preview: the curve of Drive's Tape mode at the current Drive. The emphasis is not drawn, because a transfer curve cannot show a filter. *Why not a tape loop:* here the heads' gap is at most 6 ms, with no time control, so a loop would show almost nothing that changes. The knobs move the curve. A tape-loop form may come later, once the Delay's Tape face exists.

## Acceptance criteria

- [x] The shared algorithm: the Delay's reference renders `delay_effect_tape` and `delay_effect_analog` give the same output, bit for bit, through `kudelma_dsp::tape`, and every Delay test passes unchanged. (reference render, unit test)
- [x] With every knob at its default but `bump` at 0 and Match on, a -6 dBFS sine at 1 kHz at 15 ips comes out within 0.5 dB of its input. No whole sample of delay is added: the first sample in is heard in the first sample out, and the sine is less than 1.2 samples late in phase. (unit test)
- [x] Wow and Flutter at 0: a parallel patch of the dry input and Tape at 15 ips, Drive 0, Match on, mixed 50/50, has no dip from 100 Hz to 10 kHz more than 1 dB below the level on both sides of it. Its fall is in rule 18. (unit test)
- [x] With Match on, a -6 dBFS 100 Hz sine keeps its level within 0.5 dB across the Drive range. (unit test)
- [x] The stage at each speed is 6 dB down at the table's setting, within 0.1 dB, where the setting is at most f_s / 4, and at the table's -6 dB point within 2% at 48 kHz otherwise. It has no peak, at 44.1 and 48 kHz. (unit test)
- [x] At each open-reel speed, the output at `f_b` with `bump` 1 is 6 dB above the output with `bump` 0, within 0.1 dB. (unit test)
- [x] Wow and Flutter at 100%: the read is never more than 6.1 ms behind the write and never ahead of it. With Wow and Flutter at 100%, the offset from `B` is within 1e-9 samples of the Delay's Tape offset at Wobble 100%, depth 1, with the Delay's left side's seed and start, at Seed 1. Turning Wow and Flutter from 0 to 100% at once keeps the read's slope within 2.1% and has no step. (unit test)
- [x] A change of speed while a sine plays has no step larger than the played sine's own largest step at either speed plus 1e-3, and nor has a second change 50 ms later. With Head bump at 100% it makes no click. (unit test)
- [x] Hiss at its top, 30 ips, 48 kHz, silent input, any Drive: the noise source's level is -36 dBFS within 1 dB before its loss, and each side's noise differs. Hiss at 0: the output of silence is exactly 0. (unit test)
- [x] Dropouts at 1 over 60 s: between 70 and 115 dropouts, none taking the lows down by more than 18 dB, none longer than 250 ms. At 5% none has more than 35% of a whole lift. (unit test)
- [x] Wow modulated to 5 reads as 1: the read is never ahead of the write and never more than 6.1 ms behind. Head bump modulated to 5 lifts at most 6 dB. (unit test)
- [x] Two Tapes with different seeds hiss, drop out, and wow apart; with the same seed, identically. One mono sound with Wow, Flutter, and Dropouts at 100% comes out the same on both sides. (unit test)
- [x] Two renders of one patch are bit-identical, and the output does not depend on the block size. (module test harness)
- [x] No allocation in `process`; `tape` items in `crates/kudelma-dsp/tests/no_alloc.rs` and `src/static_checks.rs`. (unit test)
- [x] A reference render, a help page in `docs/modules/`, a module sheet looked at before review, the catalogue status, and one example patch, on the help page. The help page says that Wow delays the sound by about 3 ms, and by up to 6 ms at the most, and that the pitch dips while it is turned up. (checks)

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

1. J. Chowdhury, "Real-Time Physical Modelling for Analog Tape Machines", *Proc. 22nd Int. Conf. Digital Audio Effects (DAFx-19)*, Birmingham, 2019, pp. 292-298. Eq. 13 and 14 (playback losses and wave number), and the sections "Hysteresis", "Wow and Flutter", "Oversampling", and "Results" (hiss, dropouts, head bump).
2. J. Kadis, "Magnetic Recording: Analog Tape", lecture notes, CCRMA, Stanford University. https://ccrma.stanford.edu/~jay/subpages/Lectures/Lecture7-Magnetic_recording.pdf. Sections "Equalization", "Tape transport", and the loss terms.
3. O. Mikkonen, A. Wright, E. Moliner, and V. Välimäki, "Neural Modeling of Magnetic Tape Recorders", *Proc. 26th Int. Conf. Digital Audio Effects (DAFx23)*, Copenhagen, 2023. Sections 2 (noise), 3.1 (timing), and 7.1 (head bump).
4. J. D. Parker, V. Zavalishin, and E. Le Bivic, "Reducing the Aliasing of Nonlinear Waveshaping Using Continuous-Time Convolution", *Proc. 19th Int. Conf. Digital Audio Effects (DAFx-16)*, Brno, 2016. Eq. 9, 10, and 20.
