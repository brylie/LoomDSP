# ADR-0065: Wavetables are band-limited by levels built at load

- **Status:** Accepted
- **Date:** 2026-12-04
- **Related requirements:** FR-LIB-02, FR-LIB-04
- **Related decisions:** [ADR-0035](0035-pure-dsp-algorithms-in-loom-dsp.md) (pure DSP algorithms, and determinism within one build on one target), [ADR-0042](0042-unpatched-phase-inputs-are-wired-for-the-player.md) (the own phase), [ADR-0060](0060-loaded-audio-keeps-its-original.md) (loaded audio keeps its original), [ADR-0064](0064-audio-in-a-patch-has-hard-limits.md) (hard limits)
- **Specification:** [Wavetables](../design/wavetables.md)
- **Background:** [Wavetables](../learn/wavetables.md) (explainer), [Wavetable aliasing](../research/2026-12-wavetable-aliasing.md) (the measurements behind the numbers here)

## Context

A wavetable holds one cycle of a wave, or several cycles that a position moves between. A frame of 2,048 samples can hold harmonics up to 1,023. Read at a pitch of f, harmonic h sounds at h·f, and any harmonic above half the sample rate folds back as a tone that is not in the wave. At 48 kHz, a full frame folds from 23.5 Hz up. So a reader that only steps through the frame aliases at almost every pitch a player uses.

The Saw and Pulse oscillators correct each of their jumps (BLEP). A wavetable is any shape the player loads, with no known jumps, so the band limit must come from the table itself. It must also hold on the audio thread with no allocation, at every block size, bit for bit (hard rules 1 to 3), and within the memory limits of a patch's audio (ADR-0064).

## Options considered

**How to remove what would fold.**

1. **Oversample** each voice and filter. It costs a filter on every voice at every pitch, and 8 times is still not enough for a full frame above 190 Hz.
2. **Levels per pitch range.** Copies of each frame are built ahead of time, each with fewer harmonics, and the reader picks one whose top harmonic stays below half the sample rate. The cost is memory, and work at load time.
3. **Both together.** It costs the most, and gains little over option 2.

**How far apart the levels are.** The reader blends two neighbouring levels, so a pitch sweep has no step, and both levels must be free of aliasing. A looser blend measured -17 to -23 dB of aliasing. Under the strict blend the top of the band dips, and the dip moves with pitch.

1. **An octave apart** (11 levels). The top band dips 6 dB from 0.177 of the sample rate.
2. **Half an octave apart** (19 levels). The blend dips 1.5 dB from 0.264 of the sample rate.
3. **A third of an octave apart** (about 28 levels). The blend dips 1.5 dB from 0.327 of the sample rate, for about 1.5 times the memory of option 2.

**How long each level is.** The cubic reader's images, not the band limit, set how much a level aliases, so what counts is a level's samples per cycle of its top harmonic.

1. **Every level at 2,048 samples:** 18 extra frames for each frame.
2. **16 samples per cycle of the top harmonic,** from 64 to 2,048: 9 extra frames. A frame with full-band content aliased at -55 dB near 97 Hz.
3. **The same rule from 128 samples, with up to 4,096 for a top of 256 or less:** 11.06 extra frames.

**When the levels are built.**

1. **When a table loads,** off the audio thread.
2. **On the audio thread,** when a pitch first needs a level. That puts an FFT inside `process` and breaks hard rule 1.

## Decision

Levels per pitch range, half an octave apart, with length option 3, built when a table loads.

- Each frame is brought to 2,048 samples through its spectrum, its Nyquist bin set to 0 first, and level k keeps the harmonics up to its top. Level 0 is the frame as stored when it has 2,048 samples, so a still phase reads it back exactly.
- The reader picks two levels from the phase step and blends them strictly, with a cubic within a frame and a crossfade between frames.
- The FFT is our own, in `loom-dsp`, as hard rule 6 requires of that crate, with a fixed order of operations so the levels are the same bit for bit within one build on one target (ADR-0035).

*Why half an octave:* with octave spacing a saw at middle C loses up to 6 dB in its top octave, and the loss moves with pitch. Half an octave keeps the top band within 1.5 dB up to 12.7 kHz at 48 kHz, for less memory than a third of an octave.

*Why these lengths:* they meet the specification's criteria at about 25 MB per table. The floor of 128 samples moves the saw's worst case at the top levels from -76 dB to below -91 dB, for 0.2 MB more per table.

**Not taken:** levels 1 to 3 at 4,096 samples, for about 6 MB more per table. They lower, but do not remove, the aliasing of a frame with full-band content at low notes: -24 dB at 20.5 Hz against -16 dB, and -56 dB at 50 Hz against -36 dB. The levels are never saved, so a later change of lengths changes no patch file. But longer levels count more memory, so a patch near the limit could then be refused.

## Consequences

A table costs memory: about 25 MB of levels for a full table of 256 frames, counted with the originals, since the levels do not depend on the engine's rate. Audio past the limit is refused when it is added, so every patch within the limits still plays whole.

Most pitches play cleanly, and two ranges do not. Below about 66 Hz at 48 kHz, a frame with loud high harmonics aliases at -14 to -35 dB, where a frame like a saw stays below -71 dB. Below about 17 Hz, level 0 plays alone, with its top harmonics dulled by the cubic. Hard sync and position moved at audio rate are not band-limited.

A loaded table plays only once its levels are built: the old table plays meanwhile, and the new one ramps in over 5 ms. A host that does not run in real time builds them first, so a render never depends on timing. A change of engine rate builds nothing again.
