# Wavetable aliasing: measurements

- **Kind:** Research snapshot (measurements of a model of the wavetable reader). Non-normative.
- **Date:** 2026-12-04.
- **Related decisions:** [ADR-0065](../adr/0065-wavetables-are-band-limited-by-levels-built-at-load.md) (the level spacing and lengths these measurements chose), ADR-0018 (clean room).
- **Related:** [Wavetables specification](../design/wavetables.md), which turns these numbers into acceptance criteria that test the code; [Wavetables explainer](../learn/wavetables.md).

This page is evidence, not a decision.

## Method

- **The model** is throwaway Python with no libraries, written for this study and not kept in the repository. It builds each level from a frame's harmonics by an inverse FFT, reads it with the Catmull-Rom cubic, and blends two levels as the specification's level pick says.
- **Two test frames** of 2,048 samples:
  - **saw:** harmonics 1 to 1,023 at `1/h`;
  - **flat:** harmonics 1 to 1,023 all equal, the hardest case.
- **Coherent pitch:** each render is 65,536 samples, and the pitch is an odd number of cycles in it, so an alias never lands on a harmonic. A **step** is the part of a cycle the phase moves in one sample, so a render serves every sample rate.
- **Aliasing** is the loudest bin that is not a harmonic, relative to the fundamental, from 0 Hz to 20 kHz. The 20 kHz edge is 0.417 of the sample rate at 48 kHz and 0.454 at 44.1 kHz, so each render gives both rates.
- **Each pair of levels** was rendered near five blend weights: 0.01, 0.25, 0.5, 0.75, and 0.99. Each target step was moved to the nearest odd number of cycles in a render, so the weights used differ from the targets by up to 0.10 in pairs 0-1 to 2-3, where a render holds the fewest cycles, and by 0.05 or less from pair 3-4 up. In pair 0-1 they were 0.05, 0.29, 0.51, 0.72, and 0.91.
- **The gain of the top harmonics** comes from the exact transform of the Catmull-Rom kernel and the blend weights, swept in steps of 1/96 of an octave over every harmonic. It needs no render.

## Levels

| Level | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Top harmonic | 1,024 | 724 | 512 | 362 | 256 | 181 | 128 | 90 | 64 | 45 | 32 | 22 | 16 | 11 | 8 | 5 | 4 | 2 | 1 |
| Samples | 2,048 | 2,048 | 2,048 | 2,048 | 4,096 | 4,096 | 2,048 | 2,048 | 1,024 | 1,024 | 512 | 512 | 256 | 256 | 128 | 128 | 128 | 128 | 128 |

The levels above 0 hold 11.06 frames of 2,048 samples.

## Aliasing by level pair

The worst of the five weights in each pair, in dB. A pair plays from the step where its lower level's neighbour below stops being free of aliasing to the step where its lower level stops.

| Pair | Steps | Saw, 48 kHz | Saw, 44.1 kHz | Flat, 48 kHz | Flat, 44.1 kHz |
|---|---|---|---|---|---|
| 0-1 | 1/2,897 to 1/2,048 | -71.6 | -71.6 | -14.4 | -14.4 |
| 1-2 | 1/2,048 to 1/1,448 | -72.4 | -72.4 | -15.2 | -15.2 |
| 2-3 | 1/1,448 to 1/1,024 | -79.3 | -79.3 | -25.1 | -25.1 |
| 3-4 | 1/1,024 to 1/724 | -85.7 | -85.7 | -34.6 | -34.6 |
| 4-5 | 1/724 to 1/512 | -112.3 | -112.3 | -64.2 | -64.2 |
| 5-6 | 1/512 to 1/362 | -106.2 | -106.2 | -64.0 | -64.0 |
| 6-7 | 1/362 to 1/256 | -106.5 | -106.5 | -64.3 | -64.3 |
| 7-8 | 1/256 to 1/180 | -100.2 | -100.2 | -64.1 | -64.1 |
| 8-9 | 1/180 to 1/128 | -100.2 | -100.2 | -64.1 | -64.1 |
| 9-10 | 1/128 to 1/90 | -94.2 | -94.2 | -64.1 | -64.1 |
| 10-11 | 1/90 to 1/64 | -94.2 | -94.2 | -64.1 | -64.1 |
| 11-12 | 1/64 to 1/44 | -90.6 | -88.2 | -66.5 | -64.1 |
| 12-13 | 1/44 to 1/32 | -90.6 | -90.6 | -66.5 | -66.5 |
| 13-14 | 1/32 to 1/22 | -84.6 | -82.2 | -66.5 | -64.1 |
| 14-15 | 1/22 to 1/16 | -84.6 | -84.6 | -66.6 | -66.6 |
| 15-16 | 1/16 to 1/10 | -91.1 | -91.1 | -77.1 | -77.1 |
| 16-17 | 1/10 to 1/8 | -97.7 | -95.3 | -85.6 | -83.2 |
| 17-18 | 1/8 to 1/4 | -107.9 | -107.9 | -101.8 | -101.8 |

Summary, at both rates:
- **Saw:** -78.3 dB from a step of 1/1,680 (28.6 Hz at 48 kHz, 26.3 Hz at 44.1 kHz), and -71.6 dB at every step.
- **Flat:** -64.0 dB from a step of 1/724 (66 Hz at 48 kHz, 61 Hz at 44.1 kHz). Below that, levels 1 to 3 have 2.8 to 5.7 samples per cycle of their top harmonic, and the flat frame reaches -14 to -35 dB.

## Gain of the top harmonics

The strict blend alone dips a harmonic by:

| Spacing | 0.5 dB from | 1.5 dB from | 3 dB from | 6 dB from |
|---|---|---|---|---|
| Octave | 0.130 fs | 0.140 fs | 0.153 fs | 0.177 fs |
| Half octave | 0.255 fs | 0.264 fs | 0.277 fs | 0.297 fs |
| Third of an octave | | 0.327 fs | | |

The cubic also dulls a harmonic with few samples per cycle in its level. In a level of 2,048 samples: harmonic 1,023 by 6.13 dB, 724 by 1.89 dB, 512 by 0.55 dB, 362 by 0.15 dB, and 256 by 0.04 dB.

Both together, for every harmonic up to 0.26 of the sample rate:
- within 1.5 dB from a step of 1/1,975;
- within 1.0 dB from a step of 1/1,396;
- below a step of 1/2,897, level 0 plays alone, and harmonic 1,023 is 6.1 dB down.

## Choices that were measured and not taken

| Choice | Extra frames of 2,048 per frame | Result |
|---|---|---|
| Levels an octave apart | 10, all at 2,048 | A dip of 6 dB from 0.177 fs |
| Loose blend: the lower level may alias | as chosen | Aliasing at -17 to -23 dB near each change of level |
| Every level at 2,048 | 18 | Rendered with octave spacing only, where it was cleanest: -64 dB for the flat frame at 91 Hz. Not rendered with half-octave spacing |
| 16 samples per cycle, 64 to 2,048 | 9 | The flat frame at -55 dB near 97 Hz |
| The chosen lengths with a 64-sample floor | 10.97 | The saw at -76.2 dB at a step of 1/10, in the level whose top is harmonic 4 |
| Levels 1 to 3 at 4,096 | 14.06 | The flat frame at -24 dB at 20.5 Hz, -38 dB at 26 Hz, and -56 dB at 50 Hz, against -16, -18, and -36 dB |
| Straight-line reading at 2,048 | as chosen | 10 to 50 dB more aliasing than the cubic |

## A table read with the wrong frame length

A table of 64 frames of 1,024 samples that morphs from a sine to a bright saw, read as 32 frames of 2,048:
- it plays an octave up;
- where neighbouring cycles differ, the true pitch remains, 22 to 27 dB down, as a rough sub-octave;
- position reaches every other frame only.

Nothing in the file tells the reader, as 64 × 1,024 is a whole number of frames of 2,048.

## The built-in tables

Each frame is the harmonic sum that the specification's built-in formulas give, with harmonics up to 1,023.

| Frame | Peak before scaling | RMS after scaling to peak 1, against a sine |
|---|---|---|
| Triangle | 1.000 | -1.76 dB |
| Ramp | 1.178 | -3.19 dB |
| Square | 1.179 | +1.58 dB |
| Harmonics 2, 8, 64 | 1.299, 1.674, 1.827 | -1.30, -2.64, -3.12 dB |
| Pulse, widths 1/2, 0.344, 0.188, 1/32 | 1.179, 1.492, 1.804, 2.120 | +1.58, -0.91, -4.27, -12.70 dB |

Every frame has nothing at harmonic 1,024. Each is within 3.7e-3 of its ideal shape, more than 64 samples from its jumps and corners.
