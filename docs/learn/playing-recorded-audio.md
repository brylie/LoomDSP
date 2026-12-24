# Playing recorded audio

How a module plays a recording from a phase, why a loop that follows the clock changes its pitch, why a loop clicks where it starts again and what a crossfade does there, and why a recording played faster can sound harsh. The first section is for musicians. The rest is for anyone who wants to know how a reader works.

- **Kind:** explainer.
- **Used by:** the Buffer Reader's specification ([#836](https://github.com/brylie/Kudelma/issues/836)).
- **Related:** [Audio in a patch](audio-in-patches.md), [Phase and cycles](phase-and-cycles.md), [Delays and interpolation](delays-and-interpolation.md), [Wavetables](wavetables.md), [Hot patching](hot-patching.md).
- **Code:** the read, the seam, and the fades are `SampleRead`, in `sample_read.rs` in `kudelma-dsp`. Its interpolation is the one the delay line uses, `interpolate::catmull_rom`. The module is not built yet.

## For musicians

A recording is a long list of numbers, one for each moment, taken many thousands of times a second. To play it, a module reads the numbers back in order. A phase says where to read: 0 is the start of the part you chose, and 1 is its end.

- **With no cable,** the reader moves through the recording at the speed it was made, so it sounds as it was recorded. Pitch moves it faster or slower, and it sounds higher or lower, as a tape does.
- **With a clock's phase,** one cycle of the clock is one pass through the recording. Set the clock to one bar and a one-bar drum loop stays with the tempo. Change the tempo, and the loop plays faster or slower to fit, so its pitch moves with it.
- **Where the loop starts again,** the end of the recording meets its start. Unless they match, you hear a click. A short crossfade blends the two, so the seam is smooth.

## Reading by phase

A reader turns a phase $\varphi$ from 0 to 1 into a place in the recording. With a start $s$ and an end $e$, in samples, it reads at

$$p = s + \varphi\,(e - s).$$

When the phase wraps from 1 back to 0, the reader goes back to $s$. So a loop is not a special mode: any phase that keeps wrapping loops. A phase that rises once and then stops plays the audio once, and then reads one place over and over: a constant, not silence. A phase that stops at 1 reads the place of 0, as 1 and 0 are the same place in a cycle, so it holds the sample at $s$. For a sound that ends in silence, the Buffer Reader's One shot mode plays once from a trigger and then stops.

How fast the reader moves through the audio depends only on how fast the phase moves. If the phase steps by $\Delta\varphi$ each sample, the reader moves $\Delta\varphi\,(e - s)$ samples each sample. A step of 1 sample per sample plays the audio at its own speed. Twice that plays it an octave higher and twice as fast; half plays it an octave lower and half as fast. Speed and pitch go together, as on a tape or a record. Changing one without the other is time stretching, which is another kind of module.

This is why a loop on a clock follows the tempo by changing pitch. The clock fixes how long a cycle lasts, so it fixes the speed. A drum loop recorded at 120 BPM and played on a one-bar clock at 126 BPM plays 5% faster, almost a semitone higher. For drums, that is often fine, and it is how loops on tape and on early samplers behaved.

A reader with no cable runs its own phase, at the step that plays the audio at its own speed:

$$\Delta\varphi = \frac{2^{\,10 v}}{e - s},$$

where $v$ is the pitch at 0.1 per octave ([pitch](pitch.md)), 0 being the recording's own speed. Its phase lives in the module, as an oscillator's does ([phase and cycles](phase-and-cycles.md)).

## Reading between samples

A read place $p$ is rarely a whole number. At the audio's own speed it is, when the loop starts on a whole sample, which is why the Buffer Reader puts its markers on whole samples. A pitch of a few cents moves it by a fraction each sample. Reading the nearest sample instead steps the wave in small jumps, which sounds like a fine grit. Drawing a straight line between the two neighbours dulls the highs, more at some fractions than others, so a slow sweep of pitch sounds like a slow wobble of tone.

Kudelma reads between samples with the same 4-point cubic that the delay line uses: a curve through the two neighbours that also follows the slope on each side. [Delays and interpolation](delays-and-interpolation.md) explains it. It needs one sample before the read place and two after, so a reader near the ends of the audio reads past them. Past the ends of the recording those samples are silence. Inside a loop with a crossfade, each of the two reads takes its own real neighbours, as the fade covers the seam. In a loop with no crossfade, the neighbours come from the other side of the seam, so the loop reads as one cycle.

A phase cable carries 32-bit numbers, which place a read only to within about one part in 16 million of the loop. In a minute of audio at 48 kHz, that is about a sixth of a sample, and at 192 kHz about two thirds. The reader's own phase uses 64-bit numbers and has no such limit. A long recording driven by a cable can carry a faint grain of noise from it, most easily heard on a pure tone.

## Why a recording played faster can sound harsh

A recording made at 48 kHz holds every frequency up to 24 kHz, half its rate. Played an octave up, every frequency doubles. A cymbal's 15 kHz becomes 30 kHz, which a 48 kHz output cannot hold. It folds back below 24 kHz as a tone that was never in the recording, and that has no musical relation to it. This is aliasing, the same problem a [wavetable](wavetables.md#why-reading-fast-aliases) has when it is read fast.

The wavetable reader stops it by keeping copies of each frame with fewer harmonics, and reading the copy that fits the pitch. A long recording would need such copies too, which costs memory and time at every load, and filtering on the fly costs time on every sample. So a plain reader does neither: played higher than its own speed, a recording with a lot of treble aliases. Played lower, no frequency rises, so nothing folds back. But reading between samples is not perfect either: a 4-point cubic leaves faint images of the audio's highs at any speed other than its own (Niemitalo, 2001), well below the sound and rarely heard. A recording without much treble, such as a bass note or a voice, can go up several semitones before aliasing is heard.

## Why the loop clicks

At the end of a loop the reader jumps from $e$ back to $s$. The output goes from the sample at $e$ to the sample at $s$ in one step. Unless those two samples, and the slopes around them, happen to match, the step is a sudden jump in the wave. A jump has energy at every frequency, so it sounds as a click, once per loop.

Cutting the loop where the wave crosses zero helps, but only a little. The values match, but the slopes usually do not, so the wave bends sharply, and that is still heard. In a full mix the loop points rarely fall on zero in both channels at once.

## What a crossfade does

A crossfade hides the seam by playing both sides of it for a short time. Over the last stretch of the loop, of length $F$, the reader plays the audio before $e$, as usual, and also the audio before $s$, which is the audio that would lead into the start. It fades the first out and the second in. By the time it reaches $e$, it plays only the audio leading into $s$, so the jump back to $s$ continues the same sound with no step.

Two curves are common.

- **Equal gain:** the weights add to 1, as in $(1 - w)\,a + w\,b$. When the two sides are alike, moving in step, the level stays even.
- **Equal power:** the weights are $\cos$ and $\sin$ of a quarter turn, so their squares add to 1. When the two sides are unlike, they add as power, not in step: equal gain would dip by about 3 dB in the middle, and equal power keeps the level even.

The two sides of a loop seam are two different moments of a recording. In a drum loop or a pad they are rarely in step: a hit is starting on one side and ringing out on the other, and the phases of a held note do not match. So the Buffer Reader uses equal power. On the rare seam where the two sides are alike, such as a steady tone cut at whole cycles, equal power swells by up to 3 dB in the middle of the fade, which is gentle. Equal gain on unlike sides dips by as much, and a dip at every loop is easy to hear as a pulse. Equal power for unlike signals and equal gain for alike ones are rules of thumb; a fade can also be matched to how alike the two sides really are (Fink, Holters, and Zölzer, 2016).

A crossfade needs audio on the far side of the seam. With audio before $s$, the fade is at the end of the loop, as above. With audio after $e$ instead, the fade is at the start of the loop: the audio after $e$ fades out while the audio after $s$ fades in. The Buffer Reader takes the side with more room. With less room than the crossfade asks for, the fade is shorter.

When the loop is the whole recording, there is no room on either side, and the loop jumps from end to start with no fade. That is what a player wants from a loop that was cut to loop in another program: its first beat stays whole. A fade into silence would take the attack off the downbeat at every pass. A recording that was not cut to loop then clicks, until a marker moves in and leaves room for a fade.

The first pass from the start is not faded in, so a loop starts with its own first sample.

A crossfade cannot be longer than half the loop. Otherwise the fade into the start would begin before the last fade has ended, and the loop would fade over itself.

## Things to know when you make a loop

- **Cut on the beat.** A loop whose length is a whole number of beats stays with a clock. One cut a few milliseconds long or short drifts by that much every cycle, and the clock pulls its pitch to fit.
- **Leave some audio before the start, or after the end.** It gives the crossfade something to fade in. A loop cut exactly to its beats in another program needs none: leave the markers at 0% and 100%, and it wraps with no fade.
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
- Olli Niemitalo, *Polynomial Interpolators for High-Quality Resampling of Oversampled Audio*, 2001: the 4-point cubic, its error, and its images.
- Marco Fink, Martin Holters, and Udo Zölzer, "Signal-Matched Power-Complementary Cross-Fading and Dry-Wet Mixing", *Proceedings of the 19th International Conference on Digital Audio Effects (DAFx-16)*, Brno, 2016, in the [DAFx paper archive](https://dafx.de/paper-archive/details/gUO-U6xEDk0Z_m4S-PivJQ): when equal-power and equal-gain fades fit, and a fade matched to the signals.
