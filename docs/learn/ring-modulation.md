# Ring and amplitude modulation

What happens when one signal multiplies another: why two sines make two new pitches, why ring modulation removes the input's own pitch while amplitude modulation keeps it, and why a slow modulator is tremolo while a fast one turns metallic. For players who reach for the Ring Modulator and want to know what the Mix knob does.

- **Kind:** explainer.
- **Used by:** [Shapers and Drive specification](../design/shapers.md#ring-modulator-mt-shape-03), the example patch `patch-library/patches/ring-pad.ron`.
- **Related:** [Reading a spectrum](reading-a-spectrum.md), [Distortion and aliasing](distortion-and-aliasing.md) (why a frequency past half the sample rate folds back), [Normals](normals.md#inputs-that-switch) (the own sine on an unplugged input).
- **Code:** `core.fx.ring` (`crates/kudelma-modules/src/fx/ring.rs`).

## 1. Multiplying two sines

Take two sines, one at frequency `a` and one at `b`. A trigonometric identity, the product-to-sum formula, says:

```text
sin(2π a t) × sin(2π b t) = ½ cos(2π (a − b) t) − ½ cos(2π (a + b) t)
```

The product is two new sines, at the **difference** `a − b` and the **sum** `a + b`, each at half the amplitude. Neither of the two original frequencies is left. These two new frequencies are called **sidebands**, because they sit on either side of one of the inputs.

An example. A 300 Hz input times a 1 kHz modulator gives 700 Hz and 1.3 kHz. Each is at half the amplitude, which is −6 dB.

This is **ring modulation**. The name comes from an analog circuit that did the multiplying with four diodes in a ring. A digital multiply does it exactly, with no colour of its own.

## 2. Why it sounds metallic

A musical tone is a sum of harmonics: `f`, `2f`, `3f`, and so on. The ear hears their common spacing as the pitch.

Multiply that tone by a sine at `m`, and every harmonic `k f` becomes `k f − m` and `k f + m`. The new partials are still spaced by `f`, but they are shifted by `m`, so they are no longer whole-number multiples of any frequency. Partials that are not harmonic are what a bell, a gong, or a struck metal bar make. That is why ring modulation sounds metallic.

When `m` is a whole-number multiple of `f`, or a simple ratio of it, the shifted partials line up again with a harmonic series, and the result sounds more like a tone. Moving the modulator's frequency moves through these consonant and clangorous places.

## 3. Amplitude modulation keeps the input

**Amplitude modulation** (AM) turns the input's level up and down with the modulator instead of multiplying by it outright. With a modulator `m` from −1 to 1, full-depth AM is:

```text
in × (0.5 + 0.5 m)
```

The gain moves between 0 and 1, so it never turns the input upside down. Written out with the sines of section 1, that is half the input, plus half the ring product:

```text
0.5 in + 0.5 (in × m)
```

So AM keeps the input's own frequency at −6 dB, and adds the two sidebands at −12 dB each. The input's pitch stays, with the sidebands around it.

## 4. One knob from dry to ring

The Ring Modulator's Mix knob draws one straight line through all three:

```text
out = in × (1 − mix + mix × m)
```

- At 0 it is the input alone: **dry**.
- At 0.5 it is full-depth **AM**: the input at −6 dB and the sidebands at −12 dB.
- At 1 it is the **ring** product alone: the sidebands at −6 dB, and no input.

The knob reads "Dry", "AM", and "Ring" at those points, and "70% ring" between them.

The module's [face](../design/module-faces.md#the-split-face) draws this split on an example tone at 440 Hz: the tone in the middle, and a sideband on each side.

## 5. Slow and fast modulators

The same multiply sounds very different at different modulator frequencies.

- **Below about 20 Hz**, the sidebands are too close to the input for the ear to hear them as separate pitches. It hears the level going up and down instead: **tremolo**. At Mix 0.5 that is a classic tremolo, the level moving between silence and full. At Mix 1 the input also flips upside down on every half cycle of the modulator, which sounds like a tremolo at twice the rate.
- **From about 20 Hz to a few hundred Hz**, the sidebands become a rough, buzzing texture.
- **Higher still**, they are separate pitches, and the result is the metallic, bell-like sound of section 2.

With nothing in its Modulator input, the Ring Modulator plays its own sine at Frequency, so one cable makes all of these. A cable in Modulator replaces the own sine. An oscillator in that cable, playing the same note as the input, makes the sidebands follow the note.

## 6. When a sideband folds back

The sum `a + b` is higher than either input. If it passes half the sample rate, it folds back to a lower frequency, as any frequency does ([Distortion and aliasing](distortion-and-aliasing.md)). With the own sine at 1 kHz at 48 kHz, only input content above 23 kHz folds, so this rarely matters. Two bright signals multiplied together fold more. Kudelma does not oversample the Ring Modulator yet; that waits for [#538](https://github.com/brylie/Kudelma/issues/538).

## Sources

- Product-to-sum identities: any trigonometry text, for example M. Abramowitz and I. A. Stegun, *Handbook of Mathematical Functions*, 1964, formula 4.3.32.
- C. Roads, *The Computer Music Tutorial*, MIT Press, 1996, chapter on modulation synthesis: ring modulation and amplitude modulation, and their sidebands.
