# Poles, zeros, and the biquad

The Biquad module is a filter you set with five plain numbers instead of a cutoff and a resonance. This explainer shows what the five numbers do, where the poles and zeros of the filter come from, why some settings blow up and how the module stops that, and why the same numbers give a different filter at another sample rate.

- **Specification:** [Filters, Biquad](../design/filters.md#biquad-mt-filter-11), rules 46 to 50.
- **Code:** `crates/kudelma-dsp/src/filter/biquad.rs` (the filter and its stability clamp) and `crates/kudelma-modules/src/filter/biquad.rs` (the module).

## Five numbers, one formula

A biquad makes each output sample from the last three input samples and the last two output samples:

```text
y[n] = b0 x[n] + b1 x[n-1] + b2 x[n-2] - a1 y[n-1] - a2 y[n-2]
```

The three **forward** numbers, `b0`, `b1`, and `b2`, weigh the input now, one sample ago, and two samples ago. The two **back** numbers, `a1` and `a2`, weigh the output one and two samples ago, and they are subtracted. The module calls them Forward 0 to Forward 2 and Back 1 and Back 2, and its help page puts the book symbol beside each.

With `b0 = 1` and everything else 0, the output is the input. With only forward numbers, the filter is an average of a few samples: it can cut some frequencies, but it cannot ring. The back numbers feed the output into itself, and that is what lets a filter resonate.

## Zeros and poles

Write `z⁻¹` for "one sample ago". The formula then becomes a ratio of two small polynomials, the filter's **transfer function**:

```text
        b0 + b1 z⁻¹ + b2 z⁻²
H(z) = ----------------------
         1 + a1 z⁻¹ + a2 z⁻²
```

The values of `z` that make the top zero are the filter's **zeros**, and those that make the bottom zero are its **poles**. Each polynomial is a quadratic, so there are two of each: hence the name, *bi-quad*ratic.

Plot them on a plane, with a circle of radius 1 around the middle, the **unit circle**. A frequency is a point on that circle: 0 Hz on the right, half the sample rate on the left, and every frequency between them on the upper half. The filter's gain at a frequency is its distance from the zeros, divided by its distance from the poles.

- A **zero on the circle** silences its frequency. A notch filter puts its two zeros there.
- A **pole near the circle** boosts the frequencies near it. The closer it is, the higher and narrower the peak, and the longer the filter rings after a click.
- A pole's distance from the middle, its **radius**, sets how fast the ringing dies. A pole at radius `r` loses a share `1 - r` of its level each sample.

The spoken line of the module says the shape of the curve and the poles' radius: "Biquad, low-pass shape, poles at radius 0.95."

## The stability triangle

A pole outside the unit circle has a radius above 1, so its ringing grows each sample instead of dying. The filter is **unstable**: one click in, and the output climbs without limit.

For a biquad there is a neat test. The poles are the roots of `z² + a1 z + a2`, and both lie inside the unit circle exactly when

```text
|a2| < 1   and   |a1| < 1 + a2
```

On a plane with `a1` across and `a2` up, those two conditions draw a triangle. Every point inside it is a stable filter, every point outside an unstable one. A recipe from a book always lands inside, but a patch can put any number on a knob or a cable, so the module checks every sample.

It does not use the triangle's edges as they are. A low cutoff, such as a 40 Hz low-pass at 48 kHz, puts its poles very close to 1, which is very close to the triangle's right corner. Instead, the module keeps both poles within radius `R = 0.9999`. Writing `z = R w` shrinks the triangle to that radius: `|a2| ≤ R²` and `|a1| ≤ R + a2 / R`. A pair inside is left alone; a pair outside is moved to the edge, and the module says "Held stable". At radius 0.9999 a pole rings for about 10,000 samples, so a held filter still rings or swells, often loudly, but it never grows without limit.

## Why the numbers ignore the sample rate

The formula counts in samples, not seconds. A pole at a given angle on the circle sits at a fixed share of the sample rate. So five numbers that make a 1 kHz low-pass at 48 kHz make a 919 Hz low-pass at 44.1 kHz, and a 2 kHz one at 96 kHz.

The filters with a cutoff knob avoid this by computing their numbers from the cutoff and the sample rate each time. To do the same with the Biquad, use a recipe. The Audio EQ Cookbook by Robert Bristow-Johnson gives one for each common shape. For a low-pass at frequency `f` with quality `Q` at sample rate `fs`:

```text
w = 2π f / fs        α = sin(w) / (2 Q)        a0 = 1 + α

b0 = (1 - cos w) / 2 / a0
b1 = (1 - cos w) / a0
b2 = (1 - cos w) / 2 / a0
a1 = -2 cos w / a0
a2 = (1 - α) / a0
```

The cookbook divides every number by `a0`, so the filter's own `a0` is 1, as the module's formula has it. Its `a1` and `a2` go into Back 1 and Back 2 as they are.

## Why the state is kept in 64-bit numbers

Near the right corner of the triangle, the numbers that matter are tiny differences between large ones. For a 40 Hz low-pass at 48 kHz, `1 + a1 + a2` is about 0.00003. A 32-bit float holds about seven digits, so most of that difference would be rounding. The module keeps its two running sums in 64-bit floats, so a bass filter is as clean as a treble one.

## Other tools

Most environments with a "raw filter" or "biquad" object take the same five numbers. They differ in the sign of the back numbers: some add them where the cookbook subtracts. Kudelma follows the cookbook's sign, so a recipe goes in unchanged.

## Sources

- R. Bristow-Johnson, "Audio EQ Cookbook", W3C Working Group Note, 2021.
- J. O. Smith, *Introduction to Digital Filters with Audio Applications*, 2007: "Transposed Direct-Forms" and "Stability Revisited".
