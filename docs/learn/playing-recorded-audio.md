# Playing recorded audio

How a module plays a recording from a phase, why a loop that follows the clock changes its pitch, why a loop clicks where it starts again and what a crossfade does there, and why a recording played faster can sound harsh. The first section is for musicians. The rest is for anyone who wants to know how a reader works.

- **Kind:** explainer.
- **Used by:** the Buffer Reader's specification ([#836](https://github.com/brylie/LoomDSP/issues/836)).
- **Related:** [Audio in a patch](audio-in-patches.md), [Phase and cycles](phase-and-cycles.md), [Delays and interpolation](delays-and-interpolation.md), [Wavetables](wavetables.md), [Hot patching](hot-patching.md).
- **Code:** not built yet. The interpolation is the one the delay line uses, in `delay.rs` in `loom-dsp`.

## For musicians

A recording is a long list of numbers, one for each moment, taken many thousands of times a second. To play it, a module reads the numbers back in order. A phase says where to read: 0 is the start of the part you chose, and 1 is its end.

- **With no cable,** the reader moves through the recording at the speed it was made, so it sounds as it was recorded. Pitch moves it faster or slower, and it sounds higher or lower, as a tape does.
- **With a clock's phase,** one cycle of the clock is one pass through the recording. Set the clock to one bar and a one-bar drum loop stays with the tempo. Change the tempo, and the loop plays faster or slower to fit, so its pitch moves with it.
- **Where the loop starts again,** the end of the recording meets its start. Unless they match, you hear a click. A short crossfade blends the two, so the seam is smooth.

## Reading by phase

A reader turns a phase $\varphi$ from 0 to 1 into a place in the recording. With a start $s$ and an end $e$, in samples, it reads at

$$p = s + \varphi\,(e - s).$$

When the phase wraps from 1 back to 0, the reader goes back to $s$. So a loop is not a special mode: any phase that keeps wrapping loops, and a phase that stops at 1 plays once.

How fast the reader moves through the audio depends only on how fast the phase moves. If the phase steps by $\Delta\varphi$ each sample, the reader moves $\Delta\varphi\,(e - s)$ samples each sample. A step of 1 sample per sample plays the audio at its own speed. Twice that plays it an octave higher and twice as fast; half plays it an octave lower and half as fast. Speed and pitch go together, as on a tape or a record. Changing one without the other is time stretching, which is another kind of module.

This is why a loop on a clock follows the tempo by changing pitch. The clock fixes how long a cycle lasts, so it fixes the speed. A drum loop recorded at 120 BPM and played on a one-bar clock at 126 BPM plays 5% faster, almost a semitone higher. For drums, that is often fine, and it is how loops on tape and on early samplers behaved.

A reader with no cable runs its own phase, at the step that plays the audio at its own speed:

$$\Delta\varphi = \frac{2^{\,10 v}}{e - s},$$

where $v$ is the pitch at 0.1 per octave ([pitch](pitch.md)), 0 being the recording's own speed. Its phase lives in the module, as an oscillator's does ([phase and cycles](phase-and-cycles.md)).

## Reading between samples

A read place $p$ is rarely a whole number. At the audio's own speed it is, but a pitch of a few cents moves it by a fraction each sample. Reading the nearest sample instead steps the wave in small jumps, which sounds like a fine grit. Drawing a straight line between the two neighbours dulls the highs, more at some fractions than others, so a slow sweep of pitch sounds like a slow wobble of tone.

LoomDSP reads between samples with the same 4-point cubic that the delay line uses: a curve through the two neighbours that also follows the slope on each side. [Delays and interpolation](delays-and-interpolation.md) explains it. It needs one sample before the read place and two after, so a reader near the ends of the audio reads past them. Those samples are taken as silence, or, inside a loop, from the other side of the seam.

## Why a recording played faster can sound harsh

A recording made at 48 kHz holds every frequency up to 24 kHz, half its rate. Played an octave up, every frequency doubles. A cymbal's 15 kHz becomes 30 kHz, which a 48 kHz output cannot hold. It folds back below 24 kHz as a tone that was never in the recording, and that has no musical relation to it. This is aliasing, the same problem a [wavetable](wavetables.md#why-reading-fast-aliases) has when it is read fast.

The wavetable reader stops it by keeping copies of each frame with fewer harmonics, and reading the copy that fits the pitch. A long recording would need such copies too, which costs memory and time at every load, and filtering on the fly costs time on every sample. So a plain reader does neither: played higher than its own speed, a recording with a lot of treble aliases. Played at its own speed or lower, it does not, because no frequency rises. A recording without much treble, such as a bass note or a voice, can go up several semitones before it is heard.

## Why the loop clicks

At the end of a loop the reader jumps from $e$ back to $s$. The output goes from the sample at $e$ to the sample at $s$ in one step. Unless those two samples, and the slopes around them, happen to match, the step is a sudden jump in the wave. A jump has energy at every frequency, so it sounds as a click, once per loop.

Cutting the loop where the wave crosses zero helps, but only a little. The values match, but the slopes usually do not, so the wave bends sharply, and that is still heard. In a full mix the loop points rarely fall on zero in both channels at once.

## What a crossfade does

A crossfade hides the seam by playing both sides of it for a short time. Over the last stretch of the loop, of length $L$, the reader plays the audio before $e$, as usual, and also the audio before $s$, which is the audio that would lead into the start. It fades the first out and the second in. By the time it reaches $e$, it plays only the audio leading into $s$, so the jump back to $s$ continues the same sound with no step.

Two curves are common.

- **Equal gain:** the weights add to 1, as in $(1 - w)\,a + w\,b$. When the two sides are alike, moving in step, the level stays even.
- **Equal power:** the weights are $\cos$ and $\sin$ of a quarter turn, so their squares add to 1. When the two sides are unlike, they add as power, not in step: equal gain would dip by about 3 dB in the middle, and equal power keeps the level even.

The two sides of a loop seam are two different moments of a recording. In a drum loop or a pad they are rarely in step: a hit is starting on one side and ringing out on the other, and the phases of a held note do not match. So the Buffer Reader uses equal power. On the rare seam where the two sides are alike, such as a steady tone cut at whole cycles, equal power swells by up to 3 dB in the middle of the fade, which is gentle. Equal gain on unlike sides dips by as much, and a dip at every loop is easy to hear as a pulse. Equal power for unlike signals and equal gain for alike ones are rules of thumb; a fade can also be matched to how alike the two sides really are (Fink, Holters, and Zölzer, 2016).

A crossfade needs audio on the far side of the seam. When there is enough before $s$, the fade is at the end of the loop, as above. When the loop starts at the very beginning of the recording, the reader can use the audio after $e$ instead, at the start of the loop. When the loop is the whole recording, there is neither: the reader fades the tail out and the head in over the same time, so the level dips at the seam instead of clicking.

A crossfade cannot be longer than half the loop. Otherwise the fade into the start would begin before the last fade has ended, and the loop would fade over itself.

## Things to know when you make a loop

- **Cut on the beat.** A loop whose length is a whole number of beats stays with a clock. One cut a few milliseconds long or short drifts by that much every cycle, and the clock pulls its pitch to fit.
- **Leave some audio before the start, or after the end.** It gives the crossfade something to fade in.
- **Short fades for drums, longer for pads.** A 10 ms fade hides a click without smearing a drum hit. A sustained sound can take a fade of 50 ms or more, which also hides a slow change in tone across the seam.
- **Watch the treble when you go up.** See above.

## Compare

| System | How a recorded loop is played |
|---|---|
| Tape loops | A loop of tape on a machine. The tape speed sets both tempo and pitch. The splice is the seam, and it is cut on a slant so it fades a little. |
| Hardware samplers | A sample with a start, an end, and loop points, played from a key or a trigger, usually with a loop crossfade. |
| Eurorack | Sampler modules start a sample on a trigger, and many take a voltage for the start or the loop points. |
| Bitwig Grid | A sampler module is driven by a phase input, so a clock's phase plays it in time. |

## Further reading

- Udo Zölzer (editor), *DAFX: Digital Audio Effects*, 2nd edition, Wiley, 2011: interpolation and sample-rate conversion.
- Curtis Roads, *The Computer Music Tutorial*, MIT Press, 1996: sampling, looping, and loop crossfades.
- Olli Niemitalo, *Polynomial Interpolators for High-Quality Resampling of Oversampled Audio*, 2001: the 4-point cubic and its error.
- Marco Fink, Martin Holters, and Udo Zölzer, "Signal-Matched Power-Complementary Cross-Fading and Dry-Wet Mixing", *Proceedings of the 19th International Conference on Digital Audio Effects (DAFx-16)*, 2016: when equal-power and equal-gain fades fit, and a fade matched to the signals.
