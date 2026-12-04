# Wavetables

What a wavetable is, why reading one fast makes tones that are not in the wave, how copies with fewer harmonics stop that, and what that costs. The first section is for musicians who want to know what Position does. The rest is for anyone who wants to know how the reader works.

- **Kind:** explainer.
- **Used by:** [wavetables specification](../design/wavetables.md), [ADR-0065](../adr/0065-wavetables-are-band-limited-by-levels-built-at-load.md).
- **Code:** the levels and the built-in tables are in `loom-dsp`, in its `wavetable` module. The reader is not built yet, and goes there too.

## For musicians

- **Position picks the frame.** A table holds several cycles of a wave, one after another. Position 0 plays the first, and 1 the last. Between two of them, you hear a mix of both. Turn Position, or move it with an envelope or an LFO, and the tone moves.
- **An empty slot plays Basic:** a sine, a triangle, a ramp, and a square. Two more tables come with the app, Harmonics and Pulse width.
- **If a loaded table plays an octave too high,** with a rough tone under it, its frame length is wrong. Choose another one in the Frame length list. The status bar says which length was chosen when the file loads.
- **A loaded table plays as it is stored.** A quiet file plays quietly, and one that sits above 0 plays that offset.

## A cycle in a table

An oscillator makes one shape over and over. A sine oscillator works the shape out with a formula each sample. A **wavetable** stores the shape instead: one cycle of the wave, as a row of samples. A row of 2,048 samples is common.

To play it, a [phase](phase-and-cycles.md) runs from 0 to 1 once per cycle. The reader looks up the sample at that point: at 0.5 it reads sample 1,024. At 440 Hz the phase goes round 440 times a second, so the row is read 440 times a second. Any shape you can store, you can play: a cycle cut from a recording, a shape you drew, or a sum of sines.

A table usually holds more than one cycle. Each cycle is a **frame**, and a table of 256 frames is common. **Position** picks the frame, and between two frames the reader mixes them.

## Harmonics

Any cycle is a sum of sines, its **harmonics**. The first is at the pitch, the second at twice the pitch, the third at three times, and so on. A sine has only the first. A ramp has all of them, each quieter than the one before: harmonic h is at 1/h. A square has only the odd ones.

A row of 2,048 samples can hold harmonics up to 1,023. Harmonic 1,024 would have exactly two samples per cycle, and that is the limit of what samples can show ([Smith, *Mathematics of the DFT*](https://ccrma.stanford.edu/~jos/mdft/)).

## Why reading fast aliases

Play the table at f Hz, and harmonic h sounds at h × f. Samples can only show tones below half the sample rate. A tone above that does not vanish. It **folds back**, and sounds at a pitch that has nothing to do with the note. This is **aliasing**. It sounds like a whistle that moves the wrong way when you bend the note.

At 48 kHz, half the rate is 24 kHz. A frame with 1,023 harmonics folds from 24,000 / 1,023 = 23.5 Hz up. That is a little below the lowest key of a piano. So a reader that only looks up samples aliases at almost every note you would play.

The Saw and Pulse oscillators avoid it another way. They know where their jumps are, and smooth each one with a short correction ([DSP algorithms](../design/dsp-algorithms.md)). A wavetable can be any shape, with no known jumps, so that trick does not work here.

## Levels: fewer harmonics for higher notes

The answer is to remove the harmonics that would fold, before they are played. When a table loads, the app makes copies of each frame with fewer and fewer harmonics. These copies are the **levels**. Level 0 is the frame itself, brought to 2,048 samples if it had another length. Each level above it keeps fewer harmonics, and the top level keeps only the first, a sine.

| Level | 0 | 1 | 2 | 3 | 4 | ... | 17 | 18 |
|---|---|---|---|---|---|---|---|---|
| Top harmonic | 1,024 | 724 | 512 | 362 | 256 | ... | 2 | 1 |

To remove harmonics, the app takes the frame's spectrum with a Fourier transform. It sets every harmonic above the level's top to zero, and turns the rest back into samples. Nothing below the top changes. This sharp cut, where each harmonic is either kept whole or removed, is called **brick-wall**.

The reader looks at how far the phase moves in one sample, the **step**. A step of 0.01 means 100 samples per cycle, so 480 Hz at 48 kHz. Harmonic h then moves h × 0.01 of a cycle per sample, and it folds once that is more than 0.5. So the reader picks the first level whose top harmonic times the step is at most 0.5. Every harmonic in that level stays below half the sample rate. We call such a level **free of aliasing** at that step.

Reading the step, not the pitch, is on purpose. A phase that comes in on a cable has no pitch, only a speed. A phase that runs backwards has a speed too.

## Why the levels blend, and why the top dips

If the reader jumped from one level to the next as the pitch rose, a slow pitch sweep would step: a group of harmonics would switch off at once. So the reader mixes two neighbouring levels, and moves the mix smoothly as the step grows.

Both levels it mixes must be free of aliasing. In our measurements, a looser mix, where the lower level may fold a little, aliased at -17 to -23 dB, which is loud. With the strict mix, a harmonic that only the lower level holds plays at that level's share of the mix. As the pitch rises, those harmonics fade out before they could fold. So the top of the band dips a little, and the dip moves with the pitch.

How far up the dip starts depends on how far apart the levels are:

| Levels apart | Number of levels | Dip of 1.5 dB from |
|---|---|---|
| An octave | 11 | 0.140 of the sample rate (6.7 kHz at 48 kHz) |
| Half an octave | 19 | 0.264 of the sample rate (12.7 kHz at 48 kHz) |
| A third of an octave | about 28 | 0.327 of the sample rate (15.7 kHz at 48 kHz) |

With levels an octave apart, the dip is 6 dB from 8.5 kHz at 48 kHz. A saw at middle C would lose that much in its top octave, and the loss would move as you play: a tone control nobody asked for. Closer levels cost more memory. [ADR-0065](../adr/0065-wavetables-are-band-limited-by-levels-built-at-load.md) says which spacing LoomDSP uses, and why.

## Reading between samples

The phase rarely lands on a sample. So the reader works out a value between samples from the four nearest ones, with a smooth curve. The curve is a cubic with the Catmull-Rom weights ([delays and interpolation](delays-and-interpolation.md) explains them).

A straight line between two samples is cheaper. But it bends the wave a little at each sample. That bending makes copies of the upper harmonics, and those fold back too. In our measurements, the cubic was 10 to 50 dB cleaner than a straight line.

A cubic still dulls a harmonic that has few samples per cycle. In a row of 2,048, harmonic 1,023 has only two, and the cubic plays it 6 dB down. So the higher levels are stored longer than they need to be, with 16 samples per cycle of their top harmonic. That keeps the cubic clean. It is also where most of the memory goes.

## What it costs

- **Memory.** A full table of 256 frames of 2,048 samples is 2.1 MB. Its levels take about 23 MB more. A patch's [limits](../design/module-data.md#limits) count them with the memory of the originals. That memory has room for about 40 full tables. But a patch's audio files may take only 10 MB in all, and that limit is usually reached first.
- **Time.** The levels are built when a table loads, off the audio thread. We expect that to take well under a second for a full table. Until they are ready, the old table keeps playing. Then the new one fades in over 5 ms. A render that runs faster than real time builds them first, so its output never depends on how fast the computer is.
- **Low notes alias more.** To save memory, the levels for low notes have few samples per cycle of their top harmonics. Below about 66 Hz at 48 kHz, a frame full of loud high harmonics can alias at -14 to -18 dB in the deepest bass. A frame like a saw, whose harmonics get quieter as they go up, stays below -71 dB.
- **The slowest notes.** Below about 17 Hz at 48 kHz, the reader plays level 0, the frame at 2,048 samples. That is what lets a frame of 2,048 read back exactly, sample for sample. At those pitches a frame is mostly an LFO, and the dulled top harmonics (above) matter little.

## The frame length

A file is only a row of samples. Nothing in it says where one frame ends and the next begins. Some tools write that in a marker, but the marker has no published specification, so LoomDSP does not read it. You choose the frame length when you load a file.

Choosing wrong does not fail. It plays wrong. Say the frames are 1,024 samples long and you read them as 2,048. Then each frame holds two cycles, and the table plays an octave up. Where the two cycles differ, you also hear a rough sub-octave. Position then reaches only every other frame. Change the frame length, and the table plays as it should.

Inside, every frame is brought to 2,048 samples through its spectrum, so all tables read the same way. A frame is one cycle of a repeating wave. Its harmonics describe it exactly, so changing the number of samples changes none of them. There are two exceptions. The harmonic with exactly two samples per cycle of the frame you loaded is dropped: with only two samples, its phase cannot be told. And a frame longer than 2,048 samples loses every harmonic above 1,023, which only a note below about 23 Hz could play. Only a frame that is already 2,048 samples long reads back its own samples bit for bit.

## Things to know when you make a table

- **Position mixes, it does not morph.** Half-way between two frames you hear half of each. If a harmonic goes up in one frame and down in the next, the two cancel there. A table whose frames line up, each rising through the middle at the same point, morphs smoothly.
- **A jump overshoots.** Take a frame with a jump in it, like the drop of a ramp. Every level above 0 rings a little at the jump, by about 9% of its size. A ramp from -1 to 1 peaks near ±1.18. Any wave whose top harmonics are cut off does this. It is called the **Gibbs effect**.
- **A frame whose end does not meet its start clicks** once per cycle, but only at the slowest pitches, where level 0 plays. Every other level smooths it away.
- **Moving Position at audio rate is not band-limited.** It makes new tones, as any fast modulation does, and those can fold. It is a sound, not a fault.
- **Hard sync is not band-limited.** A jump in the phase looks to the reader like one very fast sample.
- **DC plays.** DC is a constant offset: the average of the wave, the part that does not move. If a frame sits above or below 0, the table plays that offset as it is stored. An LFO can use it. At the speaker, output safety blocks it.

## The built-in tables

Three tables come with the app and cost no file. Each frame is made from its sum of harmonics, so no harmonic is above its top.

| Table | Frames | From first to last |
|---|---|---|
| Basic | 4 | A sine, a triangle, a ramp, and a square. An empty slot plays it. |
| Harmonics | 64 | A sine that gains one harmonic per frame, up to a rising ramp of 64 harmonics. |
| Pulse width | 64 | A square that narrows to a pulse that is high for 1/32 of the cycle. |

- **Every frame rises at phase 0,** as the LFO's shapes do, so frames line up when they mix. The ramps rise, as the Saw oscillator's does. But they jump at the half-way point, half a cycle away from the Saw's, which jumps at 0.
- **Every frame's samples peak at 1,** so a slow LFO that reads them stays near -1 to 1. Between samples, and in the higher levels that a faster LFO reads, a frame can pass 1 a little: the square's top level, a sine, reaches 1.08. Frames with the same peak are not equally loud, though. Against a sine, the triangle is 1.8 dB quieter, the ramp 3.2 dB quieter, and the square 1.6 dB louder. A narrow pulse holds little energy: the narrowest frame of Pulse width is 12.7 dB quieter than a sine.
- **The pulses have no DC.** A pulse that is high for a short time has an average below 0, and that average moves as the width moves. Moved fast, that is a loud low thump. So these frames have their average taken out. The Pulse oscillator keeps its average; the table does not.

## Further reading

- D. C. Massie, "Wavetable Sampling Synthesis", in Kahrs and Brandenburg (eds.), *Applications of Digital Signal Processing to Audio and Acoustics*, Kluwer, 1998, chapter 8. Background on wavetable synthesis.
- J. O. Smith, [*Mathematics of the Discrete Fourier Transform*](https://ccrma.stanford.edu/~jos/mdft/), 2nd ed., 2007. Harmonics, the DFT, and why padding a spectrum with zeros resizes a periodic wave.
- [Wavetable aliasing](../research/2026-12-wavetable-aliasing.md), the measurements behind the numbers on this page.
- [Reading a spectrum](reading-a-spectrum.md), for what an FFT gives.
- [Delays and interpolation](delays-and-interpolation.md), for reading between samples.
