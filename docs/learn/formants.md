# Formants: why a vowel keeps its colour

Sing "ah" on a low note and then on a high one. The pitch changes, but the vowel stays "ah". This explainer shows why: a voice is a source and a filter, and the filter's peaks, the formants, stay where they are while the pitch moves. It is the idea behind the Formant module.

- **Specification:** [Filters, Formant](../design/filters.md#formant-mt-filter-08), rules 51 to 60.
- **Code:** `crates/kudelma-modules/src/filter/formant.rs`. Its peaks are the EQ's bell, `crates/kudelma-dsp/src/filter/eq.rs`.

## A source and a filter

A voice has two parts that work apart from each other.

- **The source** is the vocal cords. They buzz at the pitch of the note, and the buzz has many harmonics: the pitch `f`, then `2f`, `3f`, `4f`, and on up, each a little quieter. The pitch sets where the harmonics are.
- **The filter** is the throat, the mouth, and the lips. Their shape makes some frequencies ring louder than others. Each of these peaks is a **formant**. Moving the tongue and the lips moves the formants, and that is what changes one vowel into another.

So the sound that comes out is the buzz, with the harmonics that fall near a formant lifted and the rest left lower. Change the note and the harmonics move, but the formants stay: a different set of harmonics is lifted, by the same peaks, and the ear still hears "ah".

This is called the source-filter model of speech. A synthesizer builds a voice the same way: a bright oscillator is the source, and a formant filter after it is the mouth ([Smith, *Introduction to Digital Filters*, "Formant Filtering Example"](#sources)).

## Why a bright source

A filter can only lift what is there. A sine has one harmonic, so a formant filter can only make it louder or quieter: it has no vowel. A saw, a pulse, or noise has energy at every frequency the formants can reach, so the peaks have something to shape. That is why the help page suggests a bright sound.

## What the formants of real vowels are

Hillenbrand and others recorded men, women, and children saying twelve American English vowels in the frame "h_d", and measured the first three formants, F1 to F3, near the middle of each vowel ([Hillenbrand et al., 1995](#sources)). Seven of the vowels, averaged:

| Vowel | Men F1 | Men F2 | Men F3 | Women F1 | Women F2 | Women F3 |
|---|---|---|---|---|---|---|
| heed | 340 | 2320 | 3000 | 440 | 2760 | 3370 |
| head | 590 | 1800 | 2600 | 730 | 2060 | 2950 |
| had | 590 | 1930 | 2600 | 680 | 2330 | 2970 |
| hod | 760 | 1310 | 2530 | 920 | 1530 | 2830 |
| hood | 470 | 1120 | 2430 | 520 | 1230 | 2830 |
| who'd | 380 | 990 | 2360 | 460 | 1110 | 2740 |
| hud | 620 | 1180 | 2550 | 760 | 1420 | 2900 |

All values are in Hz. Two things stand out.

- **F1 goes with how open the mouth is.** "hod" (as in "father") has the highest F1, and "heed" and "who'd" the lowest.
- **F2 goes with where the tongue is.** A tongue at the front, as in "heed", gives a high F2 close to F3. A tongue at the back, as in "who'd", gives a low F2 close to F1.

Women's formants are about 15% higher than men's, between 2 and 3 semitones, because their vocal tracts are shorter.

**How the table was made.** It comes from the data file `vowdata.dat` of the data set, which is published under the MIT licence. For each speaker group and vowel, it is the mean of the steady-state F1, F2, and F3 columns over the speakers, leaving out the zeros that mark a formant that could not be measured, rounded to 10 Hz. The recordings themselves are not part of Kudelma.

## Evenly spaced peaks

The Formant module does not set each formant by hand. It places a few peaks evenly in octaves around one centre, with one Spacing between neighbours. Two knobs then move the whole set:

- **Centre** moves every peak by the same number of octaves. That is what the length of the vocal tract does, so a higher Centre sounds like a smaller speaker.
- **Spacing** moves the lowest peak down and the highest up as it widens. A lower F1 is a more closed mouth, so an open "ah" closes towards "oo". For a full "oo", lower Centre a little too, because F2 is lower there.

Even spacing fits the back vowels well. The defaults, three peaks around 1.4 kHz with 0.85 octave between them, sit at 780 Hz, 1.4 kHz, and 2.5 kHz, within about a semitone of the men's "hod" above. The front vowels fit badly: in "heed" F2 and F3 sit close together far above F1, and one even spacing cannot place both gaps. So the module gives a vowel-like colour, not an exact vowel.

These settings, with 3 peaks, put each peak within about a semitone of the men's average for that vowel:

- **"hod"**, as in "father" (the default): Centre 1.4 kHz, Spacing 0.85.
- **"hood"**: Centre 1.1 kHz, Spacing 1.2.
- **"who'd"**: Centre 1.0 kHz, Spacing 1.3.
- **"hud"**: Centre 1.2 kHz, Spacing 1.0.

For a woman's voice, raise Centre by 2 to 3 semitones, and further for a child's.

## Peaks that add up

Two peaks close together overlap, and where they overlap their boosts add. With the widest peaks, at Resonance 0, five peaks at 24 dB a quarter octave apart reach about +92 dB at their middle. So the module measures the highest point of its own response and turns its output down by that much: its loudest frequency comes out at the level it went in, and the rest comes out quieter. The Depth knob then shapes the sound without making it louder.

## Bells, not resonators

Speech synthesizers usually build each formant from a resonator, a filter that only has a peak: away from the peak its level keeps falling, so a stack of them also tilts the sound ([Smith, *Physical Audio Signal Processing*, "Formant Synthesis Models"](#sources)). Formant uses bells instead, the EQ's peaking filter, which passes every frequency away from its peak at 0 dB ([Bristow-Johnson](#sources); [Vicanek](#sources)). So Depth 0 is an exact bypass, and the module colours any sound without also darkening it.

## Sources

- J. Hillenbrand, L. A. Getty, M. J. Clark, and K. Wheeler, "Acoustic characteristics of American English vowels", *J. Acoust. Soc. Am.* 97(5), 3099–3111, 1995, doi:10.1121/1.411872. The data set as published by S. Barreda (2024) under the MIT licence.
- J. O. Smith III, *Introduction to Digital Filters with Audio Applications*, W3K Publishing, 2007 (online at CCRMA): "Formant Filtering Example".
- J. O. Smith III, *Physical Audio Signal Processing*, W3K Publishing, 2010 (online at CCRMA): "Formant Synthesis Models".
- R. Bristow-Johnson, "Audio EQ Cookbook", W3C Working Group Note, 2021: the peaking EQ.
- M. Vicanek, "Matched Second Order Digital Filters", 2016: the matched bell.
