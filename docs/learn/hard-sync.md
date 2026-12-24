# Hard sync

Why restarting one oscillator from another gives a bright, vocal sound with the other's pitch, why the restart must fall between samples, and why a synced wave plays two samples late. For players who patch a sync cable and wonder what it does, and for module authors.

- **Kind:** explainer.
- **Used by:** [oscillators, hard sync](../design/oscillators.md#hard-sync), [DSP algorithms, hard sync](../design/dsp-algorithms.md#hard-sync).
- **Related:** [Phase and cycles](phase-and-cycles.md), [Distortion and aliasing](distortion-and-aliasing.md), [Phase modulation and FM](phase-modulation.md).
- **Code:** `kudelma_dsp::hard_sync`, `kudelma_dsp::decimate`.

## What it does

Two oscillators run at their own pitches. Each time the first, the **master**, starts a new cycle, the second, the **slave**, starts its cycle again too, from wherever it was. So the slave's wave repeats at the master's rate: the sound has the master's pitch. But inside each repeat, the slave runs at its own speed, so the slave's pitch sets how many of its cycles fit before the restart, and where it is cut off.

Sweep the slave's pitch and the pitch you hear stays put while the colour moves, as a vowel does. That sweep is the classic sync sound.

## Where in the sample the restart falls

The master wraps between two samples, not on one. Its phase tells where: if it moved 0.05 of a cycle in the last sample and is now at 0.03, it passed 1 three-fifths of a sample ago. The slave then restarts at that moment, so by now it has already moved three-fifths of its own step.

Rounding the restart to the next whole sample would be simpler, but at 48 kHz one sample is 21 µs. A 1 kHz master has 48 samples a cycle, so a restart that lands up to a sample late makes each cycle a little longer or shorter than the last. That wobble is heard as roughness. This is why Kudelma's `sync` input takes a phase, which carries the fraction, and not a trigger, which carries only the sample.

## Why the jump aliases

A restart is a jump: the wave goes from wherever it was to where it starts. A jump has harmonics all the way up, and those above half the sample rate fold back as tones that do not belong ([distortion and aliasing](distortion-and-aliasing.md)).

A saw that runs free can avoid them: its wave is known ahead of time, so it can be stored with only the harmonics that fit. A synced wave cannot. Its cut falls somewhere else as soon as either pitch moves, so there is nothing to store.

## Make it faster, then filter

The answer is the one a digital camera or a recorder uses. Look at the wave far more often than needed, then take out what the slower rate cannot hold.

1. **Make the plain wave many times per sample.** Kudelma cuts each sample into 4 cells. Where the wave jumps, each cell is the mean of 16 points, so the jump keeps its place to 1/64 of a sample. Where the wave is smooth, one point per cell is enough.
2. **Filter the whole of it.** A low-pass filter takes out what lies above the band, and one sample in four is kept.

Nothing in this looks at what the wave was doing. A jump, a corner, and a sine cut part way up its slope all take the same path.

**The points matter.** With only 8 points a sample, each jump lands up to 1/8 of a sample from its place. That small wobble is a hiss of false tones, flat across the band. Each doubling of the points takes about 6 dB off it.

## Why two samples late

A filter that treats every frequency alike needs to see as far ahead as behind. It cannot see ahead, so it waits. The longer it waits, the sharper it cuts:

- **One sample late:** more is lost at the top of the band, and more folds back.
- **Two samples late:** Kudelma's choice. The top of the band is 1 dB down at 12 kHz and 2.8 dB at 16 kHz.
- **Three samples late:** brighter at the very top. Below 15 kHz it is no cleaner.

Two samples are 42 µs at 48 kHz, far too short to hear as a delay. It matters when the synced wave is mixed with an unsynced copy of itself: the two are out of step, and they cancel most near 12 kHz. Sync both, or neither, to avoid it. The oscillators play on time again when the sync cable is pulled, after a fade of less than a millisecond.

## Further reading

- E. Brandt, "Hard Sync Without Aliasing", ICMC 2001: why the restart must fall between samples, and another way to keep it clean.
