# Filters near half the sample rate

Why a digital filter changes shape near the top of the range, why the EQ's bell does not, and why a filter's curve depends on the sample rate.

- **Kind:** explainer.
- **Used by:** [Dynamics, EQ, and Crossover specification](../design/dynamics-eq-crossover.md).
- **Code:** `Shape::gain_db` in `crates/kudelma-dsp/src/filter/eq.rs`, the matched bell in `crates/kudelma-dsp/src/filter/eq/matched.rs`, and EQ's response curve face (`response_db` in `crates/kudelma-modules/src/eq.rs`).
- **Sources:** R. Bristow-Johnson, "Audio EQ Cookbook", W3C Working Group Note, 2021. V. Zavalishin, "The Art of VA Filter Design", revision 2.1.2, 2020. M. Vicanek, ["Matched Second Order Digital Filters"](https://www.vicanek.de/articles/BiquadFits.pdf), 2016, which gives the matched bell and describes Orfanidis's design. K. J. Werner and R. McClellan, "Time-Varying Filter Stability and State Matrix Products", Proc. DAFx20in22, 2022.

## The top of the range is squeezed

An analogue filter's frequencies go up forever. A digital filter's frequencies stop at half the sample rate, because a sampled signal cannot hold anything higher. So a digital filter must fit an endless range into a limited one.

The common way to do this is the bilinear transform. It keeps a filter stable, and it moves each frequency. A frequency `f` in the digital filter behaves like this frequency in the analogue design:

```text
tan(pi × f / sample_rate)
```

Well below half the sample rate, the tangent is almost a straight line, so little changes. Near half the sample rate, it climbs toward infinity. So all of the analogue range above that point is squeezed into the last part of the digital range. This is called cramping or warping.

## What this does to a bilinear bell

A bell made with the bilinear transform is set up so that its centre lands exactly where the knob says. This step is called pre-warping. So the centre and its gain are always right. Everything around the centre still moves, and the bell gets narrower.

A bilinear bell at 16 kHz, +12 dB, and Q 1 measures like this:

| Sample rate | At 8 kHz | At 16 kHz | At 20 kHz |
|---|---|---|---|
| Analogue design | 4.0 dB | 12.0 dB | 9.6 dB |
| 96 kHz | 3.4 dB | 12.0 dB | 8.7 dB |
| 48 kHz | 1.8 dB | 12.0 dB | 3.4 dB |
| 44.1 kHz | 1.4 dB | 12.0 dB | 1.6 dB |

At 44.1 kHz, the bell has almost gone by 20 kHz. There is 8 dB less air than the analogue design would give.

A high cut goes the other way. It reaches silence exactly at half the sample rate, because that is where the analogue filter's infinity lands. So it falls faster near the top than its slope says.

## What the EQ's bell does instead

The EQ's bell is not bilinear. It is a matched bell (Vicanek's design): its poles come from another mapping, which does not squeeze, and its zeros are chosen so the gain is 1 far below the centre and the knob's gain at the centre, with its peak there. A cut is the exact inverse of the boost of the same size. The same bell, at 16 kHz, +12 dB, and Q 1 at 44.1 kHz, is within about 0.6 dB of the analogue design at every frequency measured, where the bilinear bell was 8 dB short.

It runs on the same state variable filter as the other sections. That filter can run any stable second-order filter, with another cutoff, damping, and mix of its outputs. The filter stays stable while a knob moves at audio rate as long as its cutoff gain and damping stay positive, and a matched bell always has them positive. The published proof of that is written for another arrangement of the filter's state than ours, so it is strong evidence, not a proof for our code, and a test that sweeps every knob at audio rate stays bounded.

Two costs come with it. The design divides by a very small number for a low bell at a high rate, so its coefficients are worked out in double precision. And working them out takes several times as long as a bilinear bell's, which matters only while a knob moves.

The shelves and cuts are still bilinear. A shelf does not narrow, but its slope is squeezed near the top too, less than a bell's.

## Why the curve uses the sample rate

The wrong turn here is to draw the analogue response, which needs no sample rate and looks tidy. It is what the filter was designed from, and low in the range it is correct. But a bilinear bell would show 9.6 dB where you hear 1.6 dB, which is worse than showing nothing. You would turn the knob for a change that is not happening.

So the EQ's curve works out the digital response of each section at the sample rate of the running engine: the same warp as a shelf or cut, and the gain of the same matched filter for the bell. Where a section's sound depends on the rate, so does its curve.

## Other ways to fix the sound

There are two other known ways, and each has a cost.

- **Oversampling.** Run the filter at a higher rate, as the 96 kHz row shows. This costs CPU and adds latency, so it waits for [#538](https://github.com/brylie/LoomDSP/issues/538). Even at twice the rate, the bilinear bell above is 1.2 dB short.
- **Orfanidis's design.** It sets the gain at half the sample rate instead of fitting the peak. In the form Vicanek describes, it cannot place a bell this high with our bandwidth.

Many digital equalisers simply accept the narrowing. The [research snapshot](../research/2026-12-12-spike-recovery-and-bell.md#560-the-bell-near-half-the-sample-rate) has the measurements behind the choice.

## Why the ladder's curve is different

The Ladder's curve does not use the sample rate. It is a schematic: its drive and saturation depend on the input, so no curve could be exact. Its text says so.
