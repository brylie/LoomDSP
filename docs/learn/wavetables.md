# Wavetables

What a wavetable is, why reading one fast makes tones that are not in the wave, how copies with fewer harmonics stop that, and what that costs. For musicians who want to know what Position does, and for developers who work on the reader.

- **Kind:** explainer.
- **Used by:** [wavetables specification](../design/wavetables.md), [ADR-0065](../adr/0065-wavetables-are-band-limited-by-levels-built-at-load.md).
- **Code:** not built yet. The reader and the levels go in `loom-dsp`.

## A cycle in a table

An oscillator makes one shape over and over. A sine oscillator works the shape out with a formula each sample. A **wavetable** stores the shape instead: one cycle of the wave, as a row of samples. A row of 2,048 samples is common.

To play it, a [phase](phase-and-cycles.md) runs from 0 to 1 once per cycle, and the reader looks up the sample at that point. At 0.5 it reads sample 1,024. At 440 Hz the phase goes round 440 times a second, so the row is read 440 times a second. Any shape you can store, you can play: a cycle cut from a recording, a shape you drew, or one made from a sum of sines.

A table usually holds more than one cycle. Each cycle is a **frame**, and a table of 256 frames is common. **Position** picks the frame: 0 is the first and 1 the last. Between two frames, the reader mixes them. Turn Position slowly and the sound morphs from one frame to the next. Move it with an envelope or an LFO and the tone moves on its own.

## Harmonics

Any cycle is a sum of sines, its **harmonics**: one at the pitch, one at twice the pitch, one at three times, and so on. A sine has only the first. A ramp has all of them, each quieter than the one before (harmonic h at 1/h). A square has only the odd ones.

A row of 2,048 samples can hold harmonics up to 1,023. Harmonic 1,024 would need exactly two samples per cycle, and that is the limit of what samples can show ([Smith, *Mathematics of the DFT*](https://ccrma.stanford.edu/~jos/mdft/)).

## Why reading fast aliases

Play the table at f Hz, and harmonic h sounds at h × f. Samples can only show tones below half the sample rate. A tone above that does not vanish: it **folds back** and sounds at a pitch that has nothing to do with the note. This is **aliasing**. It sounds like a whistle that moves the wrong way when you bend the note.

At 48 kHz, half the rate is 24 kHz. A frame with 1,023 harmonics folds from 24,000 / 1,023 = 23.5 Hz up. That is the lowest A on a piano. So a reader that only looks up samples aliases at almost every note you would play.

The Saw and Pulse oscillators avoid it another way: they know where their jumps are, and smooth each one with a short correction ([DSP algorithms](../design/dsp-algorithms.md)). A wavetable can be any shape, with no known jumps, so that trick does not work here.

## Levels: fewer harmonics for higher notes

The answer is to remove the harmonics that would fold, before they are played. When a table loads, the app makes copies of each frame with fewer and fewer harmonics. These copies are the **levels**. Level 0 is the frame itself. Each level above it keeps fewer harmonics, and the top level keeps only the first, a sine.

| Level | 0 | 1 | 2 | 3 | 4 | ... | 17 | 18 |
|---|---|---|---|---|---|---|---|---|
| Top harmonic | 1,024 | 724 | 512 | 362 | 256 | ... | 2 | 1 |

To remove harmonics, the app takes the frame's spectrum with a Fourier transform, sets every harmonic above the level's top to zero, and turns the rest back into samples. Nothing below the top changes.

The reader looks at how far the phase moves in one sample, the **step**. A step of 0.01 means 100 samples per cycle, so 480 Hz at 48 kHz. Harmonic h then moves h × 0.01 of a cycle per sample, and it folds once that is more than 0.5. So the reader picks the first level whose top harmonic times the step is at most 0.5. Every harmonic in that level stays below half the sample rate.

Reading the step, not the pitch, is on purpose. A phase that comes in on a cable has no pitch, only a speed, and a phase that runs backwards has a speed too.

## Why the levels blend, and why the top dips

If the reader jumped from one level to the next as the pitch rose, a slow pitch sweep would step: a group of harmonics would switch off at once. So the reader mixes two neighbouring levels, and moves the mix smoothly as the step grows.

Both levels it mixes must be free of aliasing. The model tried a looser mix, where the lower level is allowed to fold a little, and heard aliasing at -17 to -23 dB, which is loud. With the strict mix, a harmonic that only the lower level holds plays at that level's share of the mix. As the pitch rises, those harmonics fade out before they could fold. So the top of the band dips a little, and the dip moves with the pitch.

How deep it dips depends on how far apart the levels are:

| Levels apart | Dip of 1.5 dB from | Dip of 6 dB from |
|---|---|---|
| An octave (11 levels) | 0.14 of the sample rate (6.7 kHz at 48 kHz) | 0.18 (8.5 kHz) |
| **Half an octave (19 levels)** | 0.26 (12.7 kHz) | 0.30 (14.3 kHz) |
| A third of an octave (about 28 levels) | 0.33 (15.7 kHz) | |

With levels an octave apart, a saw at middle C would lose up to 6 dB from 8.5 kHz, and the loss would move as you play. That is a tone control nobody asked for. LoomDSP uses half an octave.

## Reading between samples

The phase rarely lands on a sample. The reader works out a value between them from the four nearest samples, with a smooth curve (a cubic, with the Catmull-Rom weights; [delays and interpolation](delays-and-interpolation.md) explains them).

A straight line between two samples is cheaper, but it bends the wave a little at each sample. That bending makes copies of the upper harmonics that fold back too. In the model, the cubic was 10 to 50 dB cleaner than a straight line.

A cubic still dulls a harmonic that has few samples per cycle. In a row of 2,048, harmonic 1,023 has only two, and the cubic plays it 6 dB down. So the higher levels are stored longer than they need, with 16 samples per cycle of their top harmonic. That keeps the cubic clean, and it is where most of the memory goes.

## What it costs

- **Memory.** A full table of 256 frames of 2,048 samples is 2.1 MB. Its levels take 23 MB more. A patch's [limits](../design/module-data.md#limits) count them with the memory of the originals. That memory has room for about 40 full tables, but the limit on the size of a patch's audio files is usually reached first.
- **Time.** The levels are built when a table loads, off the audio thread, in well under a second. Until they are ready, the old table keeps playing, and then the new one fades in over 5 ms. A render that runs faster than real time builds them first, so its output never depends on how fast the computer is.
- **Low notes alias more.** To save memory, the levels for low notes have few samples per cycle of their top harmonics. Below about 66 Hz at 48 kHz, a frame full of loud high harmonics can alias at -14 to -18 dB in the deepest bass. A frame like a saw, whose harmonics get quieter as they go up, stays below -71 dB. Longer levels would lower it, for about 6 MB more per table.
- **The slowest notes.** Below about 17 Hz at 48 kHz, the reader plays level 0, the frame as stored. That is what lets a frame read back exactly, sample for sample. At those pitches a frame is mostly an LFO, and the dulled top harmonics (above) do not matter much.

## The frame length

A file is only a row of samples. Nothing in it says where one frame ends and the next begins, and the common tools write that mark in a format with no published specification, so LoomDSP does not read it. You choose the frame length when you load a file.

Choosing wrong does not fail: it plays wrong. A table of 1,024-sample frames read as 2,048 puts two cycles in each frame. It plays an octave up, with a rough sub-octave where the two cycles differ, and Position reaches only every other frame. Change the frame length, and the table plays as it should.

Inside, every frame is brought to 2,048 samples through its spectrum, so all tables read the same way. A frame is one cycle of a repeating wave, so its harmonics describe it exactly, and changing the number of samples changes none of them. The one exception is the harmonic at exactly two samples per cycle of the frame you loaded. With only two samples, its phase cannot be told, so it is dropped, as is usual before a spectrum is padded. Only a frame that is already 2,048 samples long reads back its own samples bit for bit.

## Things to know when you make a table

- **Position mixes, it does not morph.** Half-way between two frames you hear half of each. If a harmonic is up in one frame and down in the next, the two cancel there. A table whose frames line up, each rising through the middle at the same point, morphs smoothly.
- **A jump overshoots.** A jump in a frame, like the drop of a ramp, rings a little in every level above 0: about 9% of the jump. A ramp from -1 to 1 peaks near ±1.18. Any wave with its top harmonics removed does this. It is called the Gibbs effect.
- **A frame whose end does not meet its start clicks** once per cycle, but only at the slowest pitches, where level 0 plays. Every other level smooths it away.
- **Moving Position at audio rate is not band-limited.** It makes new tones, as any fast modulation does, and those can fold. It is a sound, not a fault.
- **Hard sync is not band-limited.** A jump in the phase looks to the reader like one very fast sample.
- **DC plays.** If a frame sits above or below 0, the table plays that offset, as it is stored. An LFO can use it. At the speaker, output safety blocks it.

## The built-in tables

Three tables come with the app and cost no file. Each frame is made from its sum of harmonics, so it is free of aliasing by construction.

| Table | Frames | From first to last |
|---|---|---|
| Basic | 4 | A sine, a triangle, a ramp, and a square. An empty slot plays it. |
| Harmonics | 64 | A sine that gains one harmonic per frame, up to a ramp of 64 harmonics. |
| Pulse width | 64 | A square that narrows to a pulse high for 1/32 of the cycle. |

- **Every frame rises at phase 0,** as the LFO's shapes do, so frames line up when they mix. The ramp therefore jumps at the half-way point, half a cycle away from the Saw oscillator's ramp, which jumps at 0.
- **Every frame peaks at 1,** so an LFO that reads them stays within -1 to 1. Frames with the same peak are not equally loud, though. Against a sine, the triangle is 1.8 dB quieter, the ramp 3.2 dB quieter, and the square 1.6 dB louder, so Basic and Harmonics stay within about 5 dB. A narrow pulse holds little energy: the narrowest frame of Pulse width is 12.7 dB quieter than a sine.
- **The pulses have no DC.** A pulse that is high for a short time has an average below 0, and that average moves as the width moves. Moved fast, that is a loud low thump. So these frames have their average taken out. The Pulse oscillator keeps its average; the table does not.

## Further reading

- D. C. Massie, "Wavetable Sampling Synthesis", in Kahrs and Brandenburg (eds.), *Applications of Digital Signal Processing to Audio and Acoustics*, Kluwer, 1998. The classic account of tables per pitch range.
- J. O. Smith, [*Mathematics of the Discrete Fourier Transform*](https://ccrma.stanford.edu/~jos/mdft/), 2nd ed., 2007. Harmonics, the DFT, and why padding a spectrum with zeros resizes a periodic wave.
- [Reading a spectrum](reading-a-spectrum.md), for what an FFT gives.
- [Delays and interpolation](delays-and-interpolation.md), for reading between samples.
