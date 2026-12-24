# Equal divisions and just intonation

What a tuning is, how cents measure an interval, why 12 equal steps are a compromise, what just ratios are, and why 19 or 31 equal steps can still sound "in key". For musicians who try another tuning on the Scale and Tuning module, and for developers who read `kudelma-theory`.

- **Kind:** explainer.
- **Used by:** [Scale and tuning](../design/scale-and-tuning.md), [ADR-0033](../adr/0033-one-scale-and-tuning-per-patch.md), [ADR-0067](../adr/0067-music-theory-lives-in-loom-theory.md).
- **Code:** `kudelma_theory::tuning` (`Tuning`, `BuiltIn`, `cents`, `pitch_of_cents`), `kudelma_core::scale`, and the module `core.pitch.scale` (`crates/kudelma-modules/src/pitch/scale.rs`).

## A tuning divides the octave

Two notes an octave apart have frequencies in the ratio 2 to 1. We hear them as "the same note, higher", so most music reuses the same few notes in every octave. A **tuning** says which notes those are: a list of **pitch classes**, each a step up from the first, and the **period** after which the list repeats. The period is almost always the octave.

Kudelma writes pitch as 0.1 per octave ([Pitch at 0.1 per octave](pitch.md)), so a tuning only has to say where its classes sit inside one octave. Class 0 is the reference: pitch 0.0, middle C in a 12-note tuning.

## Cents measure an interval

Intervals are ratios, and ratios multiply: a fifth (3/2) on top of a fourth (4/3) is an octave (2/1). Ratios are awkward to add up and compare, so we take their logarithm. The **cent** divides the octave into 1200 equal parts:

```text
cents(r) = 1200 × log2(r)
```

An octave is 1200 cents, and adding cents multiplies ratios. A 12-tone semitone is 100 cents. The cent comes from A. J. Ellis (1885), who used it to compare the scales of many musical cultures on one ruler.

In Kudelma pitch units, 1200 cents is 0.1, so class `k` in octave `o` has the pitch:

```text
pitch = (o × period + cents_k) / 12000
```

## Just ratios

Two notes sound smooth together when their frequencies are in a ratio of small whole numbers. Their overtones then line up instead of beating against each other. The octave is 2/1, the fifth 3/2, the fourth 4/3, the major third 5/4, the minor third 6/5. A tuning built from such ratios is **just intonation**.

The "5-limit" set uses only ratios whose prime factors are 2, 3, and 5. The "7-limit" set allows 7 too, which adds intervals such as the harmonic seventh, 7/4 (968.83 cents), that 12-tone music does not have.

Just intonation has a catch: the intervals do not close up. Stack three major thirds (5/4 each) and you get 125/64, which falls 41 cents short of the octave. A just scale is pure in one key and noticeably off in a key far from it. So a just tuning suits music that stays near its home key, or a drone.

## Equal divisions

The other way is to cut the octave into `n` equal steps of `1200 / n` cents. Every key is then the same as every other, and you can change key freely. The price is that most intervals are no longer exact ratios. A tuning of `n` equal steps is often written **n-EDO**, "n equal divisions of the octave"; the module lists them as "12 equal", "19 equal", and so on.

How close each tuning gets to the just intervals, in cents (the nearest step, and its error):

| Interval | Just | 12 equal | 19 equal | 31 equal | 53 equal |
|---|---|---|---|---|---|
| Fifth, 3/2 | 701.96 | 700.00 (−1.96) | 694.74 (−7.22) | 696.77 (−5.18) | 701.89 (−0.07) |
| Major third, 5/4 | 386.31 | 400.00 (+13.69) | 378.95 (−7.37) | 387.10 (+0.78) | 384.91 (−1.41) |
| Minor third, 6/5 | 315.64 | 300.00 (−15.64) | 315.79 (+0.15) | 309.68 (−5.96) | 316.98 (+1.34) |
| Harmonic seventh, 7/4 | 968.83 | 1000.00 (+31.17) | 947.37 (−21.46) | 967.74 (−1.08) | 973.58 (+4.76) |

The table is arithmetic you can check: divide the just interval by the step size, round to the nearest whole step, and multiply back.

What it shows:

- **12 equal** has a very good fifth and rather sharp major thirds. We are used to those thirds, so they sound normal.
- **19 equal** has a nearly pure minor third and a major third closer than 12's, at the cost of a flatter fifth. Music written for 12 steps still sounds "in key", only with sweeter thirds, because its 7-note scales map onto 19 steps one to one.
- **31 equal** has a nearly pure major third and harmonic seventh. Chords sound close to just, and you can still change key.
- **53 equal** is close to just for almost everything, with steps too small to play by hand: it suits sequenced and quantised music.
- **5, 7, 17, 22, and 24 equal** give other colours. 24 adds quarter tones between the 12 semitones. 5 and 7 have steps of 240 and about 171 cents, much wider than a semitone, so they have no small steps at all.

## Why the tuning belongs to the patch

A scale is a choice of classes from a tuning. If one module used 12 steps and another 19, their "note 7" would be different pitches, and a quantiser and a sequencer could never agree. So Kudelma has one tuning per patch, and a module may have its own scale over it but never its own tuning ([ADR-0033](../adr/0033-one-scale-and-tuning-per-patch.md)). A scale stores one cell per class, up to 64, so a scale drawn for 12 steps is redrawn when the tuning changes.

## Bringing your own tuning

Many tunings exist beyond the built-in ones: historical temperaments such as Werckmeister III, scales from other musical traditions, and tunings that repeat at an interval other than the octave, such as Bohlen-Pierce, which repeats at the twelfth, 3/1. The Scala `.scl` file is a plain-text way to write one down, published by the Huygens-Fokker Foundation and read by many tools. It holds a name, the number of notes, and one pitch per line above 1/1, each either cents with a point (`701.955`) or a ratio (`3/2`). Kudelma takes the last pitch as the period, the interval at which the tuning repeats, as tools commonly read the format.

The Scale and Tuning module imports such a file and keeps it in the patch, so the patch plays the same on a computer without the file. It keeps each pitch as the file wrote it. *Why:* a ratio such as 3/2 is exact, while its cents, 701.955..., go on forever. Kept as written, the ratio is turned into cents once, when the patch loads, and the patch keeps exactly what the player wrote: 3/2 stays 3/2.

Kudelma needs the pitches in rising order, each above 1/1 and above the one before, because a tuning's steps are counted upward from class 0. The format's text does not say pitches must rise, so a file that lists them in another order is refused, with the line where the order breaks.

## Further reading

- Huygens-Fokker Foundation, "Scala scale file format", <https://www.huygens-fokker.org/scala/scl_format.html>: the `.scl` format Kudelma imports.
- A. J. Ellis, "On the Musical Scales of Various Nations", *Journal of the Society of Arts* 33 (1885), 485 to 527: where the cent comes from.
- W. A. Sethares, *Tuning, Timbre, Spectrum, Scale*, 2nd edition, Springer 2005: why some intervals sound smooth, and how that depends on the sound's overtones.
- D. Benson, *Music: A Mathematical Offering*, 2006, chapters 4 to 6, listed in this folder's sources.
