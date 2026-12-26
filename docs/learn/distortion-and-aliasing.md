# Distortion and aliasing

Why bending a wave through a curve adds harmonics, why the shape of the curve decides which ones, why digital distortion can sound harsh where an analog circuit does not, and what Kudelma does about it. Then the other way to make grit: fewer bits and a lower sample rate, where the folding is the point. For players who turn up a drive knob and want to know what they hear, and for module authors who build a curve.

- **Kind:** explainer.
- **Used by:** [Shapers and Drive specification](../design/shapers.md), the example patches `patch-library/patches/saturated-bass.ron`, `patch-library/patches/harmonic-bell.ron`, `patch-library/patches/crushed-drums.ron`, and `patch-library/patches/overdriven-lead.ron`.
- **Related:** [Why feedback FM turns to noise](feedback-fm.md) (another way harmonics fold back), [Reading a spectrum](reading-a-spectrum.md), [How a dynamics processor hears a level](dynamics-detection.md#comparing-fairly) (comparing levels fairly).
- **Code:** `kudelma_dsp::shaper` (the curves, their antiderivatives, and the method), `core.distort.wave-shaper`; `kudelma_dsp::reduce` (the hold, the rounding, and the dither), `core.distort.reducer`; `core.distort.drive`, which uses the Shaper's curves and method.

## 1. A bent wave gains harmonics

A shaper, or waveshaper, takes each sample `x` and puts out `f(x)`, where `f` is a fixed curve. The curve has no memory: the same input always gives the same output. If `f(x) = x`, the straight line, nothing changes.

Any other curve changes the shape of the wave. A sine through a curve that flattens near ±1 comes out with rounded, flatter tops. That is no longer a sine, and any repeating wave that is not a sine is a sum of sines at whole-number multiples of its frequency: its **harmonics** (Fourier's theorem). So the curve has added harmonics. The more the wave is bent, the more harmonics, and the higher they reach.

**Drive** is a gain before the curve. A quiet signal stays near the middle of the curve, where most curves are close to a straight line, so it passes nearly clean. Drive pushes it out to where the curve bends, so more drive is more distortion. That is why one knob can go from warm to fuzzy.

## 2. Symmetry decides odd or even

The shape of the curve decides which harmonics come out.

- **An odd curve**, one with `f(-x) = -f(x)`, treats the top and the bottom of the wave alike. A sine half a cycle later is the same sine turned upside down, so the output half a cycle later is the same output turned upside down. Only the **odd harmonics** (1, 3, 5, ...) have that property, so they are the only ones that come out. Saturate, Soft clip, Hard clip, and Fold are odd. Their sound is the square-wave family: hollow to buzzy.
- **An even curve**, one with `f(-x) = f(x)`, gives the same output for the top and the bottom. So the output repeats twice per cycle: only the **even harmonics** (2, 4, 6, ...) and a constant offset. Rectify is even, which is why a sine through it sounds an octave higher.
- **A curve with no symmetry** gives both. Half rectify is one: it gives the note and its even harmonics; past the clip, odd ones too. So is an odd curve used off centre: **Bias** adds a constant before the curve, so the top of the wave meets a different part of the curve than the bottom does. That adds even harmonics, which many players hear as warmth. Valve amplifiers are known for a little of this.

An even part makes an **offset**, a DC part, that follows the level: a rectified sine at full scale has a mean of 2/π. A DC blocker after the curve removes it. That is also why the Shaper is not for control signals: the blocker would bend a slow LFO too.

## 3. Harmonics above half the sample rate fold back

A digital signal is a list of samples, taken `f_s` times a second. It can hold frequencies only up to half of that, the **Nyquist frequency**: 24 kHz at a sample rate of 48 kHz. An analog circuit works in continuous time. Its harmonics go up and up, getting quieter, and the ones above hearing simply are not heard.

A digital curve computes its output from the samples alone, so the harmonics above Nyquist have nowhere to go. They fold back: a harmonic at frequency `h` above Nyquist lands at `f_s - h`, or folds again if it is higher still. This is **aliasing**.

For example, a 5 kHz sine through Hard clip at 48 kHz. Its odd harmonics are at 15, 25, 35, and 45 kHz. The 15 kHz one is fine. 25 kHz lands at 23 kHz, 35 kHz at 13 kHz, and 45 kHz at 3 kHz. None of those is a harmonic of 5 kHz, so they sound out of tune with the note. When the note moves, they move the other way. That is the harsh, grainy edge of cheap digital distortion, and it is worst on high notes, at high drive, and on curves with sharp corners, whose harmonics fall away slowly.

## 4. The antiderivative method

Analog distortion avoids aliasing because the curve works on a continuous signal and the harmonics are filtered before anything is sampled. The **antiderivative method** (Parker, Zavalishin, and Le Bivic, 2016) does a little of the same, without a higher sample rate.

Imagine the input drawn as a straight line from one sample to the next. Put that line through the curve, and take the average of the result over the time between the two samples. The average is a simple low-pass filter, and it acts after the curve, on the harmonics the curve made. With `F` the antiderivative of the curve, `F' = f`, the average is:

```
y_n = (F(u_n) - F(u_(n-1))) / (u_n - u_(n-1))
```

So each curve needs its antiderivative written out by hand. When two inputs are nearly equal, the division is of two tiny numbers and loses precision, so the method uses `f` at the midpoint instead.

What it gives, from the research behind the [specification](../design/shapers.md#aliasing): at +12 dB of drive, with sines at 1 kHz and 5 kHz at half scale, at 48 kHz, it cuts the folded power by 4.6 to 18 dB for every curve. Hard clip with a 1 kHz sine goes from -47.3 dB to -54.4 dB.

What it costs:

- **Half a sample of delay**, because it averages over the step between two samples.
- **A little treble.** On a quiet signal the method is the average of two samples, a filter with gain `cos(π f / f_s)`: at 48 kHz, -0.5 dB at 5 kHz, -2.0 dB at 10 kHz, and -5.1 dB at 15 kHz. Blending in the dry signal with Mix lessens it.
- **One more evaluation of the curve's antiderivative per sample.**

It does not remove everything. A curve that bends many times, such as Fold at high drive, makes so many high harmonics that some fold back whatever is done.

## 5. Oversampling, and why Kudelma waits for it

The other common answer is **oversampling**: raise the sample rate, run the curve, filter away everything above the original Nyquist, and come back down. It cuts much more aliasing. Hard clip at +12 dB with a 1 kHz sine falls to -62.3 dB at twice the rate, and -75.0 dB at four times, against -54.4 dB for the antiderivative method. Software modular systems often offer it as a quality setting on their distortion modules.

But the filters cost time. Filters that keep the phase of every frequency, at twice the rate, add about 34 samples at 48 kHz, 0.7 ms, for the way up and the way down together. Filters with less delay shift each frequency by a different amount, and either kind smears the sound against an unprocessed copy beside it: a dry path mixed back in, or the other side of a parallel chain, makes a comb filter. Kudelma has no way yet to tell the rest of a patch about a module's latency (issue #538), so its shapers use the antiderivative method alone for now. Oversampling is the Quality trait in the module catalogue, to be built with that work.

## 6. Chebyshev curves pick one harmonic

Most curves give many harmonics at once. One family gives exactly one. The **Chebyshev polynomials** `T_n` are defined by

```
T_n(cos θ) = cos(n θ)
```

So a sine at full scale, `cos θ`, through the curve `T_n` comes out as `cos(n θ)`: its `n`th harmonic, alone. `T_2(x) = 2x² - 1`, `T_3(x) = 4x³ - 3x`, and each next one follows from `T_(n+1) = 2x T_n - T_(n-1)`. This is the Shaper's Harmonic curve. A synthesist can build a tone harmonic by harmonic by mixing several of them.

It holds only at full scale. A quieter sine meets a different part of the curve. At half scale, `T_3` gives

```
T_3(0.5 cos θ) = -1.125 cos θ + 0.125 cos 3θ
```

mostly the original pitch, upside down, with the third harmonic 19 dB below it. A louder sine is clipped first and gives many harmonics. So the amplitude going in is the brightness control of this kind of curve, and Drive pushes the sine past full scale. The Harmonic Bell example feeds a full-scale sine straight in, with Drive at 0 dB, and puts the envelope after the Shaper.

An odd `T_n` is steep near 0: `T_3` has a slope of -3 there, so a quiet signal comes out three times as loud and upside down. That is the price of a curve made for full scale.

## 7. Why the level changes, and how Match holds it

A curve that flattens near ±1 lets a quiet signal through at its own level but squashes a loud one. Drive makes the signal louder before the curve. So turning Drive up first makes the sound louder, then, once the curve flattens it, mostly brighter. People hear louder as better, so comparing two drive settings by ear is unfair unless their levels match (see [comparing fairly](dynamics-detection.md#comparing-fairly)).

The Shaper's Match is a fixed gain for each curve and drive, computed once so that a sine at -6 dBFS keeps its level. A fixed gain is right at one level only: a full-scale oscillator comes out 5 to 6 dB quieter, and a quiet tail louder. A gain measured from the signal would follow the level, but it would swell and fall behind the playing, and two copies of a stereo pair would each measure their own. The [design](../design/shapers.md#wave-shaper-rules), rule 12, gives the table.

## 8. Fewer bits and a lower rate, on purpose

The Bit Reducer makes the faults of an early digital sampler on purpose. It does two things, in the order a converter does them: it takes a sample, then rounds it.

**A lower rate folds on purpose.** At a rate of 8 kHz the Bit Reducer takes one sample every 6 frames at 48 kHz and holds it until the next. That is sampling at 8 kHz with no low-pass before it, so everything above 4 kHz folds back, as in [section 3](#3-harmonics-above-half-the-sample-rate-fold-back), around each multiple of 8 kHz. A 3 kHz sine comes out with images at 5, 11, 13, 19, and 21 kHz, which grow quieter as they go up. Most are not harmonics of 3 kHz (21 kHz is the seventh, by chance), and when the note rises, the 5 kHz image falls. That clangy, out-of-tune ring is the sound people want from it, so the Bit Reducer uses no anti-aliasing at all.

- **Smooth** puts a low-pass at 0.45 times the rate after the hold, never below 20 Hz and never above 0.45 times the sample rate, as the output filter of an early sampler did. It softens the images above half the rate, more the higher they are, and the steps of the hold with them, so the sound is duller. The images that already folded below half the rate stay: no filter after the fold can tell them from the note.
- **Jitter** makes each hold longer or shorter at random, by up to half its length at 100%, so the takes drift off an even beat. The images then smear into a noisy band instead of standing as tones.

**Fewer bits round the signal to steps.** At `b` bits the step is `2^(1 - b)`, and the error of each rounding is up to half a step. On a loud, busy signal that error sounds like noise, and each bit is worth about 6 dB of it. On a quiet or simple one the error follows the signal, so it is distortion, not noise: a fading tail turns to buzz, and then to silence, as it falls below half a step. At 1 bit with Dither off, a sample quieter than half scale rounds to 0.

**Dither** adds a little noise before rounding: triangular noise, the sum of two random values, each up to half a step. The error then no longer follows the signal. You hear a steady hiss instead of a buzz, and a fading tail sinks into the hiss instead of being cut off. The price is that silence comes out as hiss at the step size. The Bit Reducer draws the noise once per taken sample, so a hold stays flat.

## What to do about it

- **Harsh on high notes?** Lower Drive, or put a low-pass filter before the shaper, so fewer high harmonics are made.
- **Want warmth, not fuzz?** Saturate or Soft clip, a little drive, and a little Bias for even harmonics.
- **Want one clean harmonic?** Harmonic, a full-scale sine, Drive at 0 dB.
- **Shaping an LFO or an envelope?** Use Remap or Math, not a shaper.
- **Want lo-fi drums?** A Bit Reducer at 6 to 8 bits and 8 to 12 kHz. Turn Smooth on for an older, duller sampler, and Dither on when quiet tails buzz.

## Further reading

- J. D. Parker, V. Zavalishin, and E. Le Bivic, "Reducing the Aliasing of Nonlinear Waveshaping Using Continuous-Time Convolution", *DAFx-16*, 2016. The method of section 4, with examples.
- J. O. Smith, [Mathematics of the Discrete Fourier Transform](https://ccrma.stanford.edu/~jos/mdft/), 2007. Harmonics, sampling, and why frequencies above half the sample rate fold back.
- The research snapshot [Shapers: aliasing, level, and match figures](../research/2026-12-06-shaper-aliasing-and-match.md), with its script: every figure here.
