# DSP Algorithms Specification

The conventions of `loom-dsp`, the crate of pure algorithms that modules wrap.

- **Kind:** living specification.
- **Status:** Implemented
- **Decision behind it:** [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md), with [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room) and [ADR-0022](../adr/0022-copies-take-state-from-the-running-instance.md) (state copy).
- **Requirements:** FR-SDK-06, NFR-PORT-02.
- **Issues:** [#537](https://github.com/brylie/LoomDSP/issues/537)
- **Code:** `crates/loom-dsp`.

## Conventions

| Item | Rule | Why |
|---|---|---|
| `tick` | Processes one sample. | A feedback loop needs one sample at a time, and block size cannot change a result that has no blocks. |
| `reset` | Returns to the state of `new`, with no allocation. `Noise` has `restart` instead, because it needs a seed. `Ladder::reset` and `Pulse::reset` take the value to start from. | A reset object must equal a new one, so tests can say so. |
| Whole-buffer work | An algorithm that needs all of its input at once works on the caller's buffers, not `tick`. `Resampler::process` writes the caller's output, and any split of the output gives the same samples. `Fft` transforms the caller's points in place, and `Dft::kept_bins` writes the caller's bins. `LevelBuilder` and `BuiltinBuilder` write one frame's wavetable levels into the caller's slice, so a caller can stop between frames. | The caller can stop part way, and the algorithm allocates nothing. |
| Coefficients | A small `Copy` type, computed apart from `tick`. | The caller decides how often to pay for a tangent. |
| Several settings of one type | A struct with named fields, as in `envelope::Settings`, `limiter::Settings`, and `ladder::Settings`. | Four `f32` values in a row are easy to swap, and the compiler cannot see it. |
| A choice | An enum, as in `Colour`, `Slope`, and `limiter::Mode`. | A bad value cannot compile. A `usize` slope could panic at run time. |
| Units | Plain `f32` with the unit in the name, such as `cutoff_hz`. No newtypes yet. | Nobody needs them yet. |
| Samples | `f32`. An algorithm may use `f64` inside. | It is what cables carry. `Phasor`, `Slew`, and `Dynamics` need `f64`: a small step on a large value rounds away in `f32`, and the state stalls. The phase shapes in `phase::warp` need it too: in `f32` a rising phase gave results that step back by a rounding error. |
| `new` | The only method that allocates. | The audio thread must never allocate. |
| `copy_from` | An algorithm with heap memory has one. It returns false, with nothing changed, if the two have different room. It never allocates. | Stereo copies take state on the audio thread (ADR-0022), and a derived `clone_from` allocates. |

## Two layers for band-limited shapes

A band limit needs the phase step. Each shape has a function that takes it (`saw`, `triangle`, `pulse`) and a struct that works it out from the last phase (`Saw`, `Triangle`, `Pulse`).

- **The function** suits a caller who knows its rate. A reset or a hard sync jump is not mistaken for a very high pitch. The step is a size: for a phase running backward, a caller passes the absolute value of the negative step from `Phasor::step_for`.
- **The struct** suits a phase from a cable, which can be bent or modulated with nothing to say how fast it moves. This is what the modules use today.

The sync API itself waits for its own specification. See [phase and cycles](../learn/phase-and-cycles.md).

## Keeping coefficients

Coefficients are `Copy`, and their settings can be compared. So a wrapper keeps them until a setting moves (`crates/loom-modules/src/cached.rs`). A tangent per sample costs nothing to skip when no knob moves, and audio-rate modulation still gets a new value each sample.

## What stays out

Music theory, such as tunings, scales, and chords, lives in `loom-theory` under the same rules ([ADR-0067](../adr/0067-music-theory-lives-in-loom-theory.md)); Euclidean rhythms stay here. Ports, parameter ranges, knob mapping, smoothing, panels, and display values stay in modules. So do `loom.phase.scale`, `wrap`, and `trigger`, and patching logic. The pitch scale, `WrapDetector`, `EdgeDetector`, and `trigger` stay in `loom-core`, because they describe LoomDSP's cables.

## Guards

An algorithm documents the input it accepts and does not check it in a release build. A debug build asserts it, so every module test also checks that its wrapper guards. Two kinds of check stay in the algorithm, because a caller cannot do them:

- one inside a feedback path, such as the all-pass's check on what it writes;
- one that keeps a read inside memory, such as a delay time.

`Phasor::step_for` limits its step and turns NaN into 0, because a caller gets a valid step from it with no other work.

## What a caller must do

- **Stay in the documented range,** and smooth parameters.
- **Handle denormals.** `DcBlocker` and `Allpass` flush for themselves. `Svf`, `OnePole`, and `Ladder` do not, so a caller turns on flush-to-zero where the CPU has it. LoomDSP's desktop host does. WebAssembly has no such setting.
- **Expect repeatable results within one build on one target.** Rust does not fix the precision of `tan`, `powf`, `exp`, or `sin` across targets and versions, and flush-to-zero changes results.

## Checks

| Check | What it enforces | Where |
|---|---|---|
| No allocation | `tick`, `reset`, and `copy_from` of every algorithm, including the limiter's fullest queue | `crates/loom-dsp/tests/no_alloc.rs` |
| No user dependencies | Any `[dependencies]` or `[build-dependencies]` entry fails | `crates/loom-dsp/tests/purity.rs` |
| Lints | No `unsafe`, panics, or printing; docs, `Debug`, and `#[inline]` on public items | `crates/loom-dsp/src/lib.rs` |
| Banned APIs | Locks, threads, files, sockets, clocks, environment, and random hashing | `crates/loom-dsp/clippy.toml` |
| Compile-time | Every algorithm is `Send`, and every coefficient type is `Copy` | `crates/loom-dsp/src/static_checks.rs` |
| Input ranges | `debug_assert!` on documented ranges | each `tick` and `new` |
| WebAssembly | The crate builds for `wasm32-unknown-unknown` | `mise run wasm` |
| Same sound | A move of code keeps reference renders identical, bit for bit | `crates/loom-modules/tests` |

## Adding an algorithm

1. Put it in `crates/loom-dsp`, as a plain struct, following the conventions above. A new family gets its own module.
2. Write down its sources from published theory (ADR-0018), or say it is built from first principles. Do not cite from memory.
3. State the input range in the docs, and `debug_assert!` it.
4. Give the module a short runnable doc example.
5. Test it against its theory in `foo/tests.rs`, with no module API.
6. Add it to `tests/no_alloc.rs` and `src/static_checks.rs`.
7. Break it on purpose once, and see a test fail.
8. Wrap it in a module for ports, mapping, smoothing, and guards.

## Algorithms and sources

Each row says how far its source was checked.

- **Read:** the text was opened and compared with the code. The row names the part compared.
- **Record:** a library or publisher record shows that the work exists with these details. The row names the record. The text was not opened, for the reason given, so it was not compared with the code.
- **First principles:** built from its own maths. A test checks it.
- **No citation:** the method is known and has a name, but we found no text that states the rule and that we could open. A test checks it.

Where a text and the code differ, the row says how. No difference calls for a change of sound.

| Algorithm | Source | Mark | What was checked |
|---|---|---|---|
| `Svf` | A. Simper, "Solving the continuous SVF equations using trapezoidal integration and equivalent currents", Cytomic, 2013 | Read | The section on low, band, high, notch, and peak with bounded terms. The code is the same, step for step |
| `Svf` | V. Zavalishin, "The Art of VA Filter Design", revision 2.1.2, 2020 | Read | Section 4.4. The code solves the same loop as equation 4.14, with the terms arranged another way |
| `OnePole` | Zavalishin, as above | Read | Sections 3.8 to 3.10. The code is equations 3.30 to 3.32 |
| `prewarp`, `warped` | Zavalishin, as above | Read | Sections 3.7 and 3.8 |
| `butterworth_dampings` | J. O. Smith III, *Introduction to Digital Filters with Audio Applications*, CCRMA, Stanford University, online book, section "Butterworth Lowpass Poles and Zeros" | Read | The poles of an order-N Butterworth sit at `θ_k = (2k + 1) π / (2N)`. The page gives the angles, not the Qs: a pole pair `-sin θ ± j cos θ` gives the section `s² + 2 sin θ s + 1`, so the damping `2 sin θ` is derived from it. Used by the 24 dB/octave cuts of `eq`, by the Delay's Analog loop, and by Shimmer's 8th-order low-passes. Tests check each damping against its angle, that the sections in series have the magnitude `1 / (1 + w^2N)` for orders 2, 4, and 8, and the 8th-order low-pass's L1 norm, 2.00 at 0.225 f_s and 2.16 at 0.3 f_s, on which Shimmer's bounds rest ([delay effect, rule 17](delay-effect.md#feedback-and-safety)) |
| `Ladder` | T. Stilson and J. Smith, "Analyzing the Moog VCF with Considerations for Digital Implementation", ICMC 1996 | Read | The loop of one-pole stages, and oscillation at `k = 4` for four stages. The paper does not give `k = 8` for three stages: that is from first principles, and a test checks that 8.4 sings |
| `Ladder` | Zavalishin, as above | Read | Sections 3.6 to 3.9, 5.2, and 5.3: the stages, the loop with no unit delay (equation 5.8), and `k = 4`. The line that stands in for the `tanh` in the loop is from first principles |
| `DcBlocker`, `Envelope`, `Slew`, `Phasor`, `phase::wrap`, `phase::fraction`, `phase::shortest_step`, `warp::skew`, `warp::mirror` | None | First principles | Not applicable |
| `warp::bend`, `warp::s_curve` | C. Schlick, "Fast Alternatives to Perlin's Bias and Gain Functions", in *Graphics Gems IV*, Academic Press, 1994, pages 401 to 403 | Record | Publisher record, DOI 10.1016/b978-0-12-336156-1.50050-1, ISBN 9780123361561. It gives the series name, *Graphics Gems*, and Open Library gives the volume for that ISBN. We found no open copy of the text. Tests check the curves' values, and that the opposite amount undoes them |
| `saw`, `pulse`, `triangle` (two-sample step) | V. Välimäki and A. Huovilainen, "Antialiasing Oscillators in Subtractive Synthesis", IEEE Signal Processing Magazine 24(2), 2007, pages 116 to 125 | Record | Publisher record, DOI 10.1109/msp.2007.323276. We found no open copy of the text. Tests check the aliasing |
| `triangle` (ramp, `poly_blamp`) | None | First principles | Half the integral of `poly_blep`, with time counted in samples |
| `SlowWave`, `sine` | None | First principles | Not applicable |
| `Noise` (pink) | R. F. Voss and J. Clarke, "1/f noise in music and speech", Nature 258(5533), 1975, pages 317 to 318 | Record | Publisher record, DOI 10.1038/258317a0. We found no open copy of the text. Background only |
| `Noise` (pink) | M. Gardner, "White and brown music, fractal curves and one-over-f fluctuations", Scientific American 238(4), 1978, pages 16 to 32 | Record | Publisher record, DOI 10.1038/scientificamerican0478-16, whose title is "Mathematical Games", the name of the column. We found no record that gives the article title, which comes from our earlier citation. We found no open copy of the text. Background only |
| `Noise` (pink, the row-update rule) | None | No citation | The Voss-McCartney method. A test checks the slope of the spectrum |
| `Noise` (white), `random::xorshift32` | G. Marsaglia, "Xorshift RNGs", Journal of Statistical Software 8(14), 2003 | Read | The list of shift triples includes the code's shifts, 13, 17, and 5, as 5, 17, 13 in reverse. The shifts have the full period, 2^32 - 1: raising their matrix to that power gives the identity, and to that power over any of its prime factors does not |
| `random::Rng` (mixing a word) | A. Appleby, MurmurHash3, the 32-bit finaliser | Read | The author's published notes. The constants match |
| `euclid::Pattern` | G. Toussaint, "The Euclidean Algorithm Generates Traditional Musical Rhythms", BRIDGES 2005, pages 47 to 56 | Read | The code's patterns match the paper's, up to rotation. The closed form is from first principles, and a test checks it and its even spread |
| `DelayLine`, `interpolate::catmull_rom` | E. Catmull and R. Rom, "A Class of Local Interpolating Splines", in *Computer Aided Geometric Design*, 1974, pages 317 to 326 | Record | Publisher record, DOI 10.1016/b978-0-12-079050-0.50020-5. We found no open copy of the text. A test checks the four weights against the formula. `DelayLine` and the wavetable reader share the one function |
| `Allpass` | M. R. Schroeder and B. F. Logan, "'Colorless' Artificial Reverberation", IRE Transactions on Audio AU-9(6), 1961, pages 209 to 214 | Record | Publisher record, DOI 10.1109/tau.1961.1166351. We found no open copy of the text. A test checks the flat response |
| `DelayLine::read`, `DelayLine::write` | First principles | First principles | A read before the write takes the 4-point read at least 2 samples back, so the newest sample it uses is 1 sample old. Tests check that a whole-sample read is exact and that a shorter delay is held at 2 |
| `bend`, `soft_limit` (`echo`) | First principles | First principles | `bend(x, knee, ceiling)` is linear up to the knee, then a `tanh` bend toward the ceiling with slope 1 at the knee, and 0 for a sample that is not finite. `soft_limit` is `bend(x, 1, 2)` ([delay effect, rules 15 and 16](delay-effect.md#feedback-and-safety)); Analog's roughness takes its input through `bend(x, 1, 1.5)` (rule 21). Tests check exactness below the knee, the bound of 2, the slope of 1 at the knee, that it rises, that NaN and infinity give 0, and that `bend` with knee 1 and ceiling 2 is the soft limit for any input |
| `roughness` (`echo`) | C. Raffel and J. Smith, "Practical Modeling of Bucket-Brigade Device Circuits", DAFx-10, 2010 | Read | Section 4.4: a long chain of storage cells distorts by about 1% for every 1,024 stages. The polynomial `u + a u² + b u³`, its even split of the 4% between the second and third harmonics, and its input through `bend(x, 1, 1.5)` are from first principles ([delay effect, rule 21](delay-effect.md#analog-b3)). Tests check 4% on a full-scale sine, within 0.2%, with the two harmonics equal, and that it rises from -1000 to 1000 |
| `Heads` (`echo`) | J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus", J. Audio Eng. Soc. 45(10), 1997 | Read | Section 6.2.12, footnote 104: the splicer crossfades with two quadrants of a raised cosine. The fade's length (30 ms), its start rule, the one-pole glide, and its cap of 0.5 samples per sample are from first principles ([delay effect, rules 9 to 11](delay-effect.md#time-changes)). Up to 4 taps move as one set: tap k of N at `round(k × T / N)`, a new count or shift is a fade, and in a glide every tap's step is scaled alike, so they converge to their ratios and keep them, and none moves more than half a sample ([rule 26](delay-effect.md#taps-b3)). Tests check the levels, the waiting target, the glide's time constant, that a long glide never moves more than half a sample a sample, the taps' places and ratios on every frame of a capped glide, and that inner taps left between samples fade to whole samples |
| `Wobble` (`echo`) | J. Chowdhury, "Real-Time Physical Modelling for Analog Tape Machines", DAFx-19, 2019 | Read | Section 4.4: wow and flutter as small changes in a motor's speed, modelled by a delay line moved in time. The paper fits a periodic function to one machine; the sines, the seeded random part, and their sizes are from first principles ([delay effect, rule 20](delay-effect.md#tape)). `tick_parts` gives the wow and the flutter apart, so Analog can take the wow alone (rule 21). Tests check the reach of 3.05 ms, the slope under 1.1%, and that the parts add up to `tick` |
| `Reverser` (`echo`) | J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus", J. Audio Eng. Soc. 45(10), 1997 | Read | Section 4.4.3: a head whose delay grows by 2 a sample reads backward at the speed of the write, a pitch ratio of -1. Section 6.2.12: a splice crossfaded with a raised cosine has no click. The shared window clock, its halves of `round(W / 2)` read only at a half's start, the heads that restart at 2 samples, and the entry at `2 + 2H` are our own derivation from them ([delay effect, rule 22](delay-effect.md#reverse-b3)): over its two halves each head's level is a Hann window, one level is `sin²(π u / 2)` and the other 1 minus it, and the heads read whole samples. Tests check that the levels sum to 1 on every frame, also across a window that changes at any point of a half, that every delay is a whole number of samples within `[2, 2 + 2(H_old + H_new)]` and grows by exactly 2 a frame, that a new window waits for the next half, the places on start, and the Hann window |
| `PitchShifter` (`pitch_shift`) | J. Dattorro, "Effect Design, Part 2: Delay-Line Modulation and Chorus", J. Audio Eng. Soc. 45(10), 1997 | Read | Section 4.4.3: a delay that moves by `1 - r` samples a sample plays at r times the speed, so the pitch moves by the ratio r. Section 6.2.12: the splice crossfaded with a raised cosine. Taking each head's level from its own place in the window, `sin²(π (d - 2) / W)`, with the other head half a window away at 1 minus it, is our own derivation ([delay effect, rule 25](delay-effect.md#shimmer-b3)): a head's level is near 0 on the frame it wraps, at most `sin²(π \|1 - r\| / W)` within f32 rounding, at any speed and in either direction, and the levels sum to 1 with no clock the heads share. The ratio is fixed. It reads, then writes, so its mean delay is `2 + W / 2`. *Limit:* a steady tone comes out as lines `2 \|1 - r\| f_s / W` apart, 33.4 Hz for an octave up and 16.7 Hz for a fifth up or an octave down with a 60 ms window at 48 kHz. Tests check that each head moves by exactly `1 - r` a frame in `f64` and the heads stay W/2 apart, the level at a wrap against its bound at 48 and 44.1 kHz, the sum of 1, the mean, that the strongest line of a 440 Hz tone is the line nearest r × 440 Hz, and the copy |
| `mix`, `LEFT_SIGNS`, `RIGHT_SIGNS` (`reverb`) | J. O. Smith III, *Physical Audio Signal Processing*, CCRMA, Stanford University, online book, sections "Feedback Delay Networks", "FDN Stability", and "Householder Feedback Matrix" | Read | A network whose matrix keeps the L2 norm and whose line gains are below 1 is stable. Jot's Householder matrix `A_4 = I - (1/2) 1 1ᵀ` has entries of one size and costs `2N - 1` additions. Its Kronecker product with the normalised `H_2`, the 1/√2 folded into the line gains, and the output signs from rows 1 and 2 of the 8 × 8 Hadamard matrix are our own derivation ([reverb, rule 5](reverb.md#structure)). Tests check `QᵀQ = I` within 1e-6 with the 1/√2, that every entry has size `1/(2√2)`, and that the two output rows are orthogonal |
| `Absorber` (`reverb`) | Smith, as above, section "Achieving Desired Reverberation Times" | Read | A pass of M samples falls 60 dB in T60 when its gain is `10^(-3 M / (T60 f_s))`, with a low-pass that is never above 1 for faster high decays. The second-order Butterworth low-pass set to an exact ratio at 5 kHz, its delay at 0 Hz counted in the pass, the 1 kHz floor, and the `exp_m1` form are our own ([rule 11](reverb.md#decay-damping-and-modulation)). Tests run the `f32` SVF's exact response at 44.1 to 192 kHz, on passes of 2.25 to 191 ms, decays of 0.1 to 60 s, and dampings of 0 to 100%: the gain is below 1 at every frequency, the 250 Hz decay is within 1%, the 5 kHz decay is within 5% where the cutoff is not held, and the cutoff is never below 1 kHz. Damping leaving 0 does not step, and more damping never lengthens the 5 kHz decay |
| `PrimeTable`, `geometric` (`reverb`) | Smith, as above, sections "Choice of Delay Lengths" and "Mode Density Requirement" | Read | Mutually prime lengths put off the first repeat of the pattern, and a total length of at least `0.15 × T60 × f_s` gives enough modes. The sieve, the geometric steps, and moving an equal result to the next free prime are first principles ([rule 7](reverb.md#structure)). Tests check the sieve against trial division up to 5000, that `nearest` agrees with `echo::nearest_prime`, and that distinct primes skip the ones in use |
| `Diffuser` (`reverb`) | Smith, as above, section "Schroeder Allpass Sections"; J. Dattorro, "Effect Design, Part 1: Reverberator and Other Filters", J. Audio Eng. Soc. 45(9), 1997 | Read | Schroeder all-passes in series expand each sample into many, and 0.7 is a typical gain (Smith). Input diffusers decorrelate an attack, and gains near 1 buzz (Dattorro, section 1.3.1). Four stages with one gain are the spec's ([rule 6](reverb.md#structure)). Tests check that an impulse keeps its energy within 1e-4 and comes out below half its peak, and copy and reset |
| `Taps`, `EarlyReflections` (`reverb`) | Smith, as above, section "Early Reflections" | Read | Early reflections are sparse and are often a tapped delay line. The stratified seeded taps and their level `1 / (1 + t / 20 ms)` are our own ([rule 8](reverb.md#structure)). Tests check that each tap lies in its own slot, that a seed gives the same taps, the levels, and that each tap reads at its delay with its level |
| `Fdn` (`reverb`) | Smith, as above; Dattorro, as above, sections 1.3.2 and 1.3.7 | Read | The network of Smith's sections. All-passes inside the loop remove the pattern of the recirculation (Dattorro, section 1.3.2), and a slow change of each read point breaks up ringing (section 1.3.7). The soft limit on every write, the in-line stage's blend law, and the sines kept on the unit circle by one Newton step are our own ([rules 10, 12, 14, and 15](reverb.md#rules)). Tests check that a lossless network keeps its energy within 1e-4 over 20,000 frames, that the energy falls 60 dB in the decay within 2%, that a huge or non-finite input never puts more than 2 in a line and the tail then falls, that the in-line stage at share 0 is left out and at share 1 neither dies nor grows, that the sines keep their radius within 1e-9 over a million frames, and copy and reset |
| `shaper::Tanh` | J. D. Parker, V. Zavalishin, and E. Le Bivic, "Reducing the Aliasing of Nonlinear Waveshaping Using Continuous-Time Convolution", DAFx-16, 2016 | Read | Eq. 9 (first-order antiderivative anti-aliasing), section 2.3 and eq. 10 (the midpoint for nearly equal inputs), section 4 (the half-sample delay), and section 5.1 with eq. 20 (`ln cosh` as the integral of `tanh`). The threshold of 10⁻⁵ and the overflow-free form of `ln cosh` are from first principles. Tests check `ln cosh` against its definition, the still and quiet cases, nearly equal inputs, and at least 10 dB less fold-back than a plain `tanh` |
| `Limiter` | D. Giannoulis, M. Massberg, and J. D. Reiss, "Digital Dynamic Range Compressor Design: A Tutorial and Analysis", JAES 60(6), 2012, pages 399 to 408 | Record | OpenAlex record, which lists no open copy. Background only |
| `Limiter` (sliding minimum) | D. Lemire, "Streaming Maximum-Minimum Filter Using No More than Three Comparisons per Element", Nordic Journal of Computing 13(4), 2006, pages 328 to 339 | Read | The author's preprint. The code uses one monotonic queue, for the minimum, where the paper keeps two |
| `Dynamics` | Giannoulis, Massberg, and Reiss, as above | Record | OpenAlex record, which lists no open copy. The curves are tested against their formulas. [#561](https://github.com/brylie/LoomDSP/issues/561) asks whether its advice on detectors supports our smoothing |
| `Dynamics` (two thresholds, hold) | None | First principles | Not applicable |
| `eq::Section` | R. Bristow-Johnson, "Audio EQ Cookbook", W3C Working Group Note, edited by R. Toy, 8 June 2021 | Read | The bell and shelf formulas. A test writes them out |
| `eq::Section` (how the outputs are mixed) | Simper, as above | Read | The bell, low shelf, and high shelf with bounded terms. The mixes, and the move of the cutoff by the square root of `A`, are the same |
| `Crossover` (two bands) | S. H. Linkwitz, "Active Crossover Networks for Noncoincident Drivers", JAES 24(1), 1976, pages 2 to 8 | Read | The section "Optimum crossover function": two identical Butterworth filters in series, as in the 24 dB network. Page scans on the author's site |
| `Crossover` (third band, aligned low band) | None | First principles | Not applicable |
| `blend::equal_power`, `blend::pan`, `MemberFade` | C. Roads, *The Computer Music Tutorial*, MIT Press, 1996 | Record | Open Library record. It dates most copies 1995 and one 1996. The publisher's page did not open. Tests check the laws: the power stays 1, the centre is -3 dB, and a reversed fade does not step |
| `blend::equal_power`, `blend::pan` | U. Zölzer (ed.), *DAFX: Digital Audio Effects*, 2nd ed., Wiley, 2011 | Record | Open Library record, ISBN 9780470665992. A printed book |
| `blend::unison_gain` | A. Papoulis and S. U. Pillai, *Probability, Random Variables and Stochastic Processes*, 4th ed., McGraw-Hill, 2002 (variance of a sum of independent variables) | Record | Open Library record. A printed book. A test checks N seeded noise sources at 1/√N keep the power of one |
| `KWeighting` | ITU-R BS.1770-5, 2023 | Read | Tables 1 and 2, the coefficients at 48 kHz. Our filter is a fit to them: at nine frequencies from 20 Hz to 20 kHz, a test finds it within 0.02 dB. The test first takes out about 0.04 dB, the gain at the top of the standard's high-pass, which ours does not have |
| `LevelMatch` | ITU-R BS.1770-5, 2023 | Read | The standard averages 400 ms blocks and gates them. The code uses a one-pole filter of 400 ms and no block gating, so it is not a LUFS reading. Below a power of 1e-7, about -70 dB, it holds its gain |
| `Resampler` | J. O. Smith and P. Gossett, "A Flexible Sampling-Rate Conversion Method", ICASSP 1984, pages 112 to 115 | Record | Publisher record, DOI 10.1109/icassp.1984.1172555. OpenAlex lists no open copy of the text. Tests check the pass band, stop band, length, and delay against theory |
| `Fft` | J. W. Cooley and J. W. Tukey, "An Algorithm for the Machine Calculation of Complex Fourier Series", *Mathematics of Computation* 19(90), 1965, pages 297 to 301 | Record | Publisher record, DOI 10.1090/S0025-5718-1965-0178586-1. We found no open copy of the text. A test compares it with a direct DFT at every power of two from 2 to 65,536, within 1e-9 in `f64`, and with the definition in both directions |
| `Dft` (the first bins, directly) | None | First principles | The DFT's definition, for the kept bins only, with each twiddle read at `k·n mod N`. A test matches it to the FFT of the same band-limited wave at 65,535 and 65,536 points, within 1e-6 for harmonics 0 to 1,023 |
| `LevelBuilder` (resizing and cutting a frame) | J. O. Smith, *Mathematics of the Discrete Fourier Transform (DFT)*, second edition, W3K Publishing, 2007, ISBN 978-0-9745607-4-8 | Read | The Zero Padding page, whose definition of zero padding requires the value at the Nyquist bin to be 0 for an even length, and the page "Periodic Interpolation (Spectral Zero Padding)". Tests resize band-limited frames of 256 to 4,096 samples and of 600, and check each level's harmonics, the Nyquist bin, and the mean |
| `LevelBuilder` (the levels' tops and lengths) | None | No citation | Levels per pitch range are a known method, and we found no text that states these tops and lengths and that we could open. The [wavetable aliasing snapshot](../research/2026-12-wavetable-aliasing.md) measured them |
| `wavetable::Reader` (the level pick and the strict blend) | None | No citation | Levels per pitch range are a known method, and we found no text that states this pick and that we could open. The [wavetable aliasing snapshot](../research/2026-12-wavetable-aliasing.md) measured it. Tests check the aliasing of a saw frame and a flat frame at five weights in each level pair, the gain of the top harmonics over a dense sweep of the step and in renders between two levels' tops, that the weight meets at each change of pair, and that each frame reads its own level's samples |
| `wavetable::Reader` (the hold and ramp of a swap) | None | First principles | As a cable change does in [live patching](live-patching.md), rule 9, and with the same steps: the first sample is the held value, each sample mixes the two by weights that add to 1, and a held value that is not finite switches at once. Tests check the straight line, a swap during a ramp, a swap from a value that is not a number, `reset`, and a copy |
| `BuiltinBuilder` | None | First principles | The Fourier series of each shape. Tests compare each frame with its shape more than 64 samples from its jumps and corners, within 4e-3 |
| `Resampler` (window) | J. F. Kaiser, "Nonrecursive Digital Filter Design Using the I0-Sinh Window Function", ISCAS 1974 | No citation | The details come from our earlier citation. We found no record of this paper in Crossref or OpenAlex, and no text that we could open. A test checks the window's stop band |
