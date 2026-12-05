# Shapers: Aliasing, Level, and Match Figures

- **Kind:** Research snapshot. Non-normative.
- **Date:** 2026-12-06, for the [shapers and drive specification](../design/shapers.md), round 2 of its review.
- **Script:** [2026-12-06-shaper-aliasing-and-match.py](2026-12-06-shaper-aliasing-and-match.py). Run it with `uv run --no-project --with numpy python -I docs/research/2026-12-06-shaper-aliasing-and-match.py`. It writes the figures below to standard output.
- **Used by:** every aliasing, level, and match figure in the spec, and the tolerances of its acceptance criteria. The build turns the checks into unit tests on the real code. Do not update this snapshot later; write a new one after any changes.

## Method

- Each curve and its antiderivative `F` are written in `f64` with numpy, as the spec defines them, including Harmonic 2 to 8.
- **Aliasing.** A sine sits on a prime FFT bin of a 65,536-point frame, so a true harmonic lands on a multiple of that bin and a folded one lands elsewhere. The curve runs over two periods and the second is measured, so the method's memory has settled. The figure is the power off the harmonics against the power on them.
- **Methods.** The plain curve; the first-order antiderivative method (Parker, Zavalishin, and Le Bivic 2016, eq. 9 and eq. 10); and ideal oversampling at 2, 4, and 8 times, with brick-wall FFT filters, which is the best any real oversampler could do.
- **Levels** are RMS with the mean removed, as the DC blocker removes it.
- **Match.** The table is the spec's: 4,096 points of one cycle at 257 steps of drive, read by a straight line between steps, capped at ±24 dB. The error is measured through the method, at every step and every midpoint between steps.
- **Drive's filters** are modelled by their response at each frequency, with the standard biquad forms of R. Bristow-Johnson's "Cookbook formulae for audio EQ biquad filter coefficients", applied to the periodic signal in the frequency domain, which is its steady state. The build uses `loom-dsp`'s own sections, so its figures can differ a little.

## Limits

- Nothing was listened to.
- The DC blocker is modelled as removing the mean. Its loss at 100 Hz is about 0.01 dB.
- The clamp of the spec's rule 7 is not modelled. It changes nothing for these signals.
- The Drive figures hold for the spec's starting voicings. A tuned voicing needs a new run.

## Findings

1. **The antiderivatives are right.** With a step of 1e-6 in `f64`, at points at least 2 steps from any corner, `F' = f` within 1.5e-9 for every curve. Across every corner, at gaps from 1e-4 to 1, the method's result lies within the curve's range on the interval.
2. **The method lags half a sample.** Against `f` at the midpoint of two inputs, a 20 Hz sine at +12 dB is within 1.7e-4 for every curve up to Harmonic 5, 3.5e-4 for Harmonic 6, 6.5e-4 for Harmonic 7, and 1.1e-3 for Harmonic 8.
3. **Harmonic purity** through the method, at 100 Hz: every other component is at least 72.8 dB below the wanted one (T8). At 200 Hz the worst is 60.5 dB (T8).
4. **Aliasing.** At +12 dB the method cuts the folded power by 4.6 to 18 dB for every curve. At +36 dB it cuts it by 7 to 17.5 dB, except Fold at 5 kHz, where it gains nothing. Ideal 2× oversampling cuts much more on the gentle curves and on Fold. On Rectify and the even Harmonics at +36 dB it does no better than the method.
5. **Match at a low tone.** At 100 Hz, through the method, the level of a -6 dBFS sine stays within 0.18 dB for Saturate, Soft clip, Hard clip, Fold, Rectify, and Half rectify, and within 1.73 dB for every Harmonic (Harmonic 8 at high drive).
6. **Match at 1 kHz.** Saturate, Soft clip, Hard clip, and Half rectify stay within 0.1 dB. Fold, Rectify, and the even Harmonics come out up to 6.2 dB quieter at high drive, because the method removes what would fold back.
7. **Match at other levels** (plain curve): a -30 dBFS sine comes out 4.9 to 23 dB louder, and a full-scale one 4.9 to 6 dB quieter, depending on the curve and the drive.
8. **Drive.** Each mode's row, built at its bias, range, and curve, minus `f(bias)`, with Low cut and the filter before counted at 1 kHz, keeps a 1 kHz sine at -6 dBFS within 0.51 dB (Fuzz). Silence in gives exact zeros in every mode.
9. **Bit Reducer holds.** With the phase in `f64`, checked before it grows and set to 1 by reset, every hold at a 1 kHz rate at 48 kHz is 48 frames, the first included, over 10 s. With jitter at 100% the holds run from 24 to 72 frames, and the mean rate is 1005.7 Hz. A hold can be one frame shorter than its drawn length, by the phase carried over from the hold before.
10. **Treble.** At low level the method is the average of two samples, `cos(π f / f_s)`: -0.47, -2.01, and -5.11 dB at 5, 10, and 15 kHz at 48 kHz. A 50% mix is `0.75 + 0.25 z⁻¹`: -0.35, -1.41, -3.17, and -5.23 dB at 5, 10, 15, and 20 kHz.

## The script's output


### F' = f: central differences, h = 1e-6 in f64, 4000 points from -8 to 8 at least 2h from a corner (largest error)
- Saturate: 5.8e-10
- Soft clip: 7.5e-10
- Hard clip: 7.5e-10
- Fold: 1.0e-09
- Rectify: 7.5e-10
- Half rectify: 7.5e-10
- Harmonic 2: 1.5e-09
- Harmonic 3: 7.5e-10
- Harmonic 4: 1.3e-10
- Harmonic 5: 7.5e-10
- Harmonic 6: 1.5e-09
- Harmonic 7: 7.5e-10
- Harmonic 8: 3.1e-10

### Corners: (F(b) - F(a)) / (b - a) against f's range on [a, b], gaps 1e-4 to 1 across every corner (largest excess)
- Saturate: 0.0e+00 (no corner)
- Soft clip: 0.0e+00
- Hard clip: 0.0e+00
- Fold: 0.0e+00
- Rectify: 0.0e+00
- Half rectify: 0.0e+00
- Harmonic 2: 0.0e+00
- Harmonic 3: 0.0e+00
- Harmonic 4: 0.0e+00
- Harmonic 5: 0.0e+00
- Harmonic 6: 0.0e+00
- Harmonic 7: 0.0e+00
- Harmonic 8: 0.0e+00

### Slow input: a 20 Hz sine at amplitude 0.5, +12 dB, through the method, against f at the midpoint of the two inputs (largest error)
- Saturate: 7.9e-07
- Soft clip: 7.7e-07
- Hard clip: 5.5e-06
- Fold: 1.1e-05
- Rectify: 5.5e-06
- Half rectify: 5.5e-06
- Harmonic 2: 2.2e-05
- Harmonic 3: 4.9e-05
- Harmonic 4: 8.8e-05
- Harmonic 5: 1.7e-04
- Harmonic 6: 3.5e-04
- Harmonic 7: 6.5e-04
- Harmonic 8: 1.1e-03

### Harmonic: a cosine at amplitude 1, drive 0, through the method; strongest other component re the wanted one, DC aside
- 100 Hz: T2 -276.0, T3 -81.3, T4 -78.8, T5 -76.8, T6 -75.3, T7 -73.9, T8 -72.8 dB
- 203 Hz: T2 -273.0, T3 -69.1, T4 -66.6, T5 -64.6, T6 -63.0, T7 -61.7, T8 -60.5 dB

### Aliasing re harmonics, dB: sine at 1001.2 Hz, amplitude 0.5, fs 48000
| curve | drive dB | naive | adaa1 | os2 | os4 | os8 | adaa1+os2 |
|---|---|---|---|---|---|---|---|
| Saturate | 0 | -248.4 | -247.7 | -248.4 | -248.4 | -248.4 | -247.7 |
| Saturate | 12 | -154.1 | -158.7 | -247.5 | -247.5 | -247.5 | -247.2 |
| Saturate | 24 | -48.9 | -53.9 | -131.0 | -242.9 | -242.9 | -142.6 |
| Saturate | 36 | -23.8 | -30.8 | -45.0 | -86.5 | -169.5 | -58.8 |
| Soft clip | 0 | -248.5 | -248.5 | -248.5 | -248.5 | -248.5 | -248.4 |
| Soft clip | 12 | -74.5 | -80.3 | -98.5 | -118.0 | -136.5 | -112.9 |
| Soft clip | 24 | -45.3 | -52.3 | -69.3 | -88.5 | -106.4 | -85.6 |
| Soft clip | 36 | -22.5 | -29.7 | -45.7 | -63.3 | -82.4 | -58.6 |
| Hard clip | 0 | -248.5 | -248.5 | -248.5 | -248.5 | -248.5 | -248.5 |
| Hard clip | 12 | -47.3 | -54.4 | -62.3 | -75.0 | -87.3 | -77.7 |
| Hard clip | 24 | -36.3 | -45.9 | -50.6 | -63.1 | -75.0 | -68.5 |
| Hard clip | 36 | -21.7 | -29.3 | -41.3 | -53.9 | -64.9 | -54.6 |
| Fold | 0 | -248.5 | -247.7 | -248.5 | -248.5 | -248.5 | -246.8 |
| Fold | 12 | -36.5 | -43.5 | -51.5 | -64.2 | -76.4 | -66.9 |
| Fold | 24 | -20.0 | -27.6 | -34.9 | -47.7 | -59.7 | -51.2 |
| Fold | 36 | 2.9 | -7.4 | -19.3 | -29.3 | -40.3 | -36.6 |
| Rectify | 0 | -39.3 | -45.8 | -54.7 | -67.6 | -79.8 | -69.8 |
| Rectify | 12 | -32.1 | -39.7 | -46.9 | -59.6 | -71.8 | -62.6 |
| Rectify | 24 | -10.9 | -15.5 | -27.6 | -40.9 | -53.5 | -40.3 |
| Rectify | 36 | 3.1 | -6.7 | -3.2 | -34.5 | -43.2 | -18.4 |
| Half rectify | 0 | -47.3 | -53.8 | -62.7 | -75.5 | -87.8 | -77.8 |
| Half rectify | 12 | -41.3 | -48.7 | -56.1 | -68.8 | -81.0 | -71.7 |
| Half rectify | 24 | -26.6 | -32.2 | -43.0 | -56.2 | -68.6 | -56.5 |
| Half rectify | 36 | -19.5 | -28.1 | -29.5 | -53.1 | -63.7 | -44.7 |
| Harmonic 2 | 0 | -242.4 | -239.9 | -242.4 | -242.4 | -242.4 | -241.3 |
| Harmonic 2 | 12 | -32.3 | -38.3 | -48.1 | -61.0 | -73.3 | -62.9 |
| Harmonic 2 | 24 | -13.4 | -18.3 | -29.3 | -42.3 | -54.9 | -43.0 |
| Harmonic 2 | 36 | 2.4 | -7.0 | -4.9 | -18.5 | -31.4 | -19.6 |
| Harmonic 3 | 0 | -248.1 | -244.6 | -248.1 | -248.1 | -248.1 | -246.7 |
| Harmonic 3 | 12 | -28.2 | -34.9 | -43.5 | -56.2 | -68.4 | -58.7 |
| Harmonic 3 | 24 | -13.7 | -20.2 | -30.9 | -43.9 | -55.8 | -47.9 |
| Harmonic 3 | 36 | -17.1 | -32.1 | -19.4 | -36.5 | -47.3 | -36.7 |
| Harmonic 4 | 0 | -242.3 | -241.2 | -242.3 | -242.3 | -242.3 | -241.9 |
| Harmonic 4 | 12 | -19.7 | -25.6 | -35.3 | -48.2 | -60.5 | -50.1 |
| Harmonic 4 | 24 | -0.3 | -9.7 | -14.1 | -26.5 | -39.0 | -28.3 |
| Harmonic 4 | 36 | 3.9 | -7.9 | -1.8 | -4.8 | -16.6 | -22.0 |
| Harmonic 5 | 0 | -244.3 | -240.1 | -244.3 | -244.3 | -244.3 | -242.6 |
| Harmonic 5 | 12 | -18.9 | -25.2 | -34.5 | -47.3 | -59.5 | -49.7 |
| Harmonic 5 | 24 | -12.2 | -28.5 | -21.3 | -34.8 | -47.0 | -36.3 |
| Harmonic 5 | 36 | -17.7 | -32.2 | -20.6 | -21.4 | -39.1 | -42.7 |
| Harmonic 6 | 0 | -241.5 | -233.6 | -241.5 | -241.5 | -241.5 | -237.5 |
| Harmonic 6 | 12 | -13.0 | -19.3 | -28.0 | -40.8 | -53.1 | -42.8 |
| Harmonic 6 | 24 | -1.3 | -17.4 | -8.7 | -20.0 | -32.2 | -26.5 |
| Harmonic 6 | 36 | 3.9 | -7.7 | -1.7 | -3.5 | -10.4 | -23.4 |
| Harmonic 7 | 0 | -238.8 | -235.1 | -238.8 | -238.8 | -238.8 | -237.3 |
| Harmonic 7 | 12 | -13.3 | -19.7 | -28.5 | -41.3 | -53.5 | -43.5 |
| Harmonic 7 | 24 | -12.5 | -25.5 | -17.0 | -28.9 | -41.2 | -31.7 |
| Harmonic 7 | 36 | -17.8 | -32.0 | -20.8 | -28.1 | -29.4 | -42.9 |
| Harmonic 8 | 0 | -238.5 | -232.0 | -238.5 | -238.5 | -238.5 | -235.5 |
| Harmonic 8 | 12 | -8.1 | -14.4 | -22.7 | -35.4 | -47.6 | -37.7 |
| Harmonic 8 | 24 | -1.3 | -16.1 | -3.4 | -15.7 | -27.2 | -18.0 |
| Harmonic 8 | 36 | 4.0 | -7.7 | -1.6 | -7.7 | -12.2 | -23.9 |

### Aliasing re harmonics, dB: sine at 5000.2 Hz, amplitude 0.5, fs 48000
| curve | drive dB | naive | adaa1 | os2 | os4 | os8 | adaa1+os2 |
|---|---|---|---|---|---|---|---|
| Saturate | 0 | -66.6 | -72.5 | -227.4 | -234.3 | -234.3 | -234.1 |
| Saturate | 12 | -28.3 | -33.6 | -91.2 | -216.9 | -233.7 | -104.7 |
| Saturate | 24 | -13.5 | -19.6 | -31.6 | -65.9 | -130.9 | -45.8 |
| Saturate | 36 | -10.5 | -18.0 | -19.4 | -29.9 | -46.6 | -35.2 |
| Soft clip | 0 | -234.3 | -235.5 | -234.3 | -234.3 | -234.3 | -234.7 |
| Soft clip | 12 | -31.5 | -38.7 | -61.5 | -84.3 | -101.0 | -75.3 |
| Soft clip | 24 | -12.6 | -18.9 | -30.1 | -54.1 | -73.1 | -43.9 |
| Soft clip | 36 | -10.3 | -17.9 | -18.8 | -28.2 | -46.5 | -34.8 |
| Hard clip | 0 | -234.3 | -235.5 | -234.3 | -234.3 | -234.3 | -234.7 |
| Hard clip | 12 | -25.5 | -33.2 | -40.0 | -55.1 | -65.7 | -53.9 |
| Hard clip | 24 | -12.2 | -18.6 | -27.2 | -39.4 | -58.0 | -41.6 |
| Hard clip | 36 | -10.2 | -17.9 | -18.5 | -27.3 | -41.9 | -34.6 |
| Fold | 0 | -234.3 | -235.5 | -234.3 | -234.3 | -234.3 | -234.7 |
| Fold | 12 | -14.5 | -22.0 | -29.1 | -44.2 | -54.7 | -42.9 |
| Fold | 24 | 6.9 | -8.8 | -8.8 | -15.3 | -32.5 | -23.6 |
| Fold | 36 | 10.0 | 10.5 | 5.8 | 3.1 | -17.8 | -16.1 |
| Rectify | 0 | -19.5 | -27.4 | -34.7 | -46.3 | -58.5 | -52.3 |
| Rectify | 12 | -7.9 | -15.0 | -24.2 | -39.1 | -49.6 | -41.4 |
| Rectify | 24 | 4.8 | -6.6 | -1.0 | -15.5 | -23.4 | -18.8 |
| Rectify | 36 | 11.8 | -5.0 | 8.4 | 4.8 | -0.3 | -13.3 |
| Half rectify | 0 | -27.5 | -35.9 | -42.8 | -54.3 | -66.5 | -60.4 |
| Half rectify | 12 | -18.0 | -25.8 | -34.0 | -48.9 | -59.4 | -50.3 |
| Half rectify | 24 | -10.9 | -18.3 | -21.3 | -35.0 | -44.7 | -38.0 |
| Half rectify | 36 | -9.9 | -17.9 | -17.6 | -24.9 | -33.2 | -34.4 |
| Harmonic 2 | 0 | -228.3 | -229.2 | -228.9 | -228.9 | -228.9 | -229.1 |
| Harmonic 2 | 12 | -10.3 | -17.7 | -27.8 | -39.0 | -51.4 | -45.0 |
| Harmonic 2 | 24 | 4.1 | -6.8 | -2.2 | -20.5 | -26.1 | -19.7 |
| Harmonic 2 | 36 | 11.3 | -5.1 | 7.8 | 4.2 | -1.5 | -13.5 |
| Harmonic 3 | 0 | -233.9 | -235.4 | -234.1 | -234.1 | -234.1 | -234.5 |
| Harmonic 3 | 12 | -3.1 | -9.2 | -19.7 | -34.6 | -45.1 | -33.9 |
| Harmonic 3 | 24 | -9.7 | -20.8 | -13.5 | -21.3 | -36.2 | -31.4 |
| Harmonic 3 | 36 | -9.9 | -18.1 | -17.5 | -22.8 | -25.3 | -36.0 |
| Harmonic 4 | 0 | -228.2 | -229.3 | -228.9 | -228.9 | -228.9 | -229.1 |
| Harmonic 4 | 12 | 1.5 | -9.9 | -10.4 | -22.5 | -35.3 | -26.7 |
| Harmonic 4 | 24 | 5.4 | -7.8 | 0.7 | 0.3 | -13.4 | -21.2 |
| Harmonic 4 | 36 | 12.2 | -5.3 | 8.7 | 5.1 | 0.2 | -14.3 |
| Harmonic 5 | 0 | -30.5 | -36.8 | -230.8 | -230.8 | -230.8 | -231.2 |
| Harmonic 5 | 12 | -3.8 | -16.1 | -12.8 | -25.7 | -36.3 | -30.2 |
| Harmonic 5 | 24 | -10.0 | -20.3 | -14.1 | -16.8 | -24.0 | -36.7 |
| Harmonic 5 | 36 | -9.9 | -18.0 | -17.6 | -23.8 | -26.6 | -35.7 |
| Harmonic 6 | 0 | -36.3 | -45.0 | -228.2 | -228.2 | -228.2 | -228.5 |
| Harmonic 6 | 12 | 0.5 | -13.2 | -4.1 | -15.6 | -29.0 | -20.6 |
| Harmonic 6 | 24 | 5.5 | -7.6 | 0.7 | -9.4 | -13.8 | -22.4 |
| Harmonic 6 | 36 | 12.3 | -5.2 | 8.9 | 5.5 | 0.6 | -14.1 |
| Harmonic 7 | 0 | -14.1 | -18.9 | -225.6 | -225.6 | -225.6 | -225.8 |
| Harmonic 7 | 12 | -4.1 | -15.6 | -5.8 | -19.4 | -30.5 | -20.9 |
| Harmonic 7 | 24 | -10.1 | -20.2 | -14.9 | -19.0 | -19.3 | -38.1 |
| Harmonic 7 | 36 | -10.0 | -18.0 | -17.6 | -23.6 | -26.7 | -35.6 |
| Harmonic 8 | 0 | -19.6 | -27.8 | -225.4 | -225.4 | -225.4 | -225.7 |
| Harmonic 8 | 12 | 0.3 | -17.7 | -1.2 | -11.3 | -24.4 | -20.4 |
| Harmonic 8 | 24 | 5.6 | -7.6 | 0.7 | -0.9 | -2.8 | -22.5 |
| Harmonic 8 | 36 | 12.3 | -5.2 | 8.9 | 5.4 | 0.2 | -14.1 |

### Without match: level of a 1 kHz sine at -6 dBFS through the plain curve, RMS with the mean removed, out re in (dB)
| curve | +0 dB | +12 dB | +24 dB | +36 dB |
|---|---|---|---|---|
| Saturate | -0.5 | +7.1 | +8.7 | +8.9 |
| Soft clip | -0.2 | +7.7 | +8.8 | +9.0 |
| Hard clip | +0.0 | +8.0 | +8.8 | +9.0 |
| Fold | +0.0 | +3.1 | +3.8 | +4.4 |
| Rectify | -7.2 | -1.9 | -7.0 | -12.8 |
| Half rectify | -5.3 | +2.4 | +2.9 | +3.0 |
| Harmonic 2 | -6.0 | +6.1 | +1.1 | -4.7 |
| Harmonic 3 | +7.1 | +8.2 | +8.8 | +9.0 |
| Harmonic 4 | +3.6 | +5.3 | -0.0 | -5.9 |
| Harmonic 5 | +6.4 | +8.2 | +8.9 | +9.0 |
| Harmonic 6 | +6.2 | +5.1 | -0.2 | -6.1 |
| Harmonic 7 | +4.6 | +8.2 | +8.9 | +9.0 |
| Harmonic 8 | +5.1 | +5.0 | -0.3 | -6.1 |

### Shaper match: level error of a -6 dBFS sine through the method, match on, drive 0 to 1 (lowest and highest, dB)
Table: 4096 points per cycle, 257 steps of drive, read by a straight line; cap +-24 dB; measured at every step and every midpoint.

#### 99.6 Hz
| curve | lowest | highest |
|---|---|---|
| Saturate | -0.00 | +0.00 |
| Soft clip | -0.00 | +0.00 |
| Hard clip | -0.00 | +0.00 |
| Fold | -0.18 | +0.17 |
| Rectify | -0.17 | +0.00 |
| Half rectify | -0.00 | +0.00 |
| Harmonic 2 | -0.14 | +0.01 |
| Harmonic 3 | -0.01 | +0.01 |
| Harmonic 4 | -0.73 | +0.02 |
| Harmonic 5 | -0.04 | +0.02 |
| Harmonic 6 | -1.36 | +0.03 |
| Harmonic 7 | -0.10 | +0.03 |
| Harmonic 8 | -1.73 | +0.03 |

#### 999.0 Hz
| curve | lowest | highest |
|---|---|---|
| Saturate | -0.06 | -0.01 |
| Soft clip | -0.07 | -0.01 |
| Hard clip | -0.08 | -0.01 |
| Fold | -6.21 | -0.00 |
| Rectify | -5.05 | -0.04 |
| Half rectify | -0.10 | -0.01 |
| Harmonic 2 | -4.64 | -0.03 |
| Harmonic 3 | -0.22 | -0.00 |
| Harmonic 4 | -5.70 | -0.03 |
| Harmonic 5 | -0.36 | -0.00 |
| Harmonic 6 | -5.75 | -0.03 |
| Harmonic 7 | -0.49 | -0.06 |
| Harmonic 8 | -5.80 | -0.05 |

### Static match at other input levels: plain curve, match on, level out re level in (dB)
| curve | drive | -30 dBFS | -18 dBFS | -6 dBFS | 0 dBFS |
|---|---|---|---|---|---|
| Saturate | +12 dB | +4.9 | +4.4 | -0.0 | -4.9 |
| Saturate | +24 dB | +14.8 | +10.4 | -0.0 | -5.8 |
| Hard clip | +36 dB | +23.0 | +11.8 | -0.0 | -6.0 |
| Fold | +12 dB | +8.9 | +8.9 | -0.0 | -5.7 |

### Drive match: a 1 kHz sine at -6 dBFS, Low cut 30 Hz, Tone 0, match on, drive 0 to 1 (lowest and highest level error, dB)
Each mode's row is built at its bias, range, and curve, minus f(bias), with the gain of Low cut and the filter before at 1 kHz counted. The filters after are not counted.
| mode | lowest | highest | silence out |
|---|---|---|---|
| Warm | -0.01 | -0.01 | 0.0e+00 |
| Tape | -0.42 | -0.09 | 0.0e+00 |
| Tube | -0.11 | -0.01 | 0.0e+00 |
| Overdrive | -0.27 | -0.01 | 0.0e+00 |
| Distortion | -0.40 | -0.02 | 0.0e+00 |
| Fuzz | -0.51 | -0.03 | 0.0e+00 |

### The method at low level: the two-sample average, cos(pi f / fs)
- fs 44.1 kHz: 5 kHz -0.56 dB, 10 kHz -2.42 dB, 15 kHz -6.35 dB, 20 kHz -16.74 dB
- fs 48 kHz: 5 kHz -0.47 dB, 10 kHz -2.01 dB, 15 kHz -5.11 dB, 20 kHz -11.74 dB
- fs 96 kHz: 5 kHz -0.12 dB, 10 kHz -0.47 dB, 15 kHz -1.09 dB, 20 kHz -2.01 dB

### Mix 0.5 at low level: dry plus the method's average, 0.75 + 0.25 z^-1
- fs 44.1 kHz: 5 kHz -0.42 dB, 10 kHz -1.68 dB, 15 kHz -3.73 dB, 20 kHz -5.75 dB
- fs 48 kHz: 5 kHz -0.35 dB, 10 kHz -1.41 dB, 15 kHz -3.17 dB, 20 kHz -5.23 dB

### Bit Reducer holds: rate 1 kHz at 48 kHz, 10 s, the phase in f64, check then grow, p = 1 after reset
- jitter 0%: 9999 holds, shortest 48, longest 48, mean rate 1000.0 Hz
- jitter 100%: 10057 holds, shortest 24, longest 72, mean rate 1005.7 Hz
