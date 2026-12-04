# ADR-0065: Wavetables are band-limited by levels built at load

- **Status:** Accepted
- **Date:** 2026-12-04
- **Related requirements:** FR-LIB-02, FR-LIB-04
- **Related decisions:** [ADR-0035](0035-pure-dsp-algorithms-in-loom-dsp.md) (pure DSP algorithms, and determinism within one build on one target), [ADR-0042](0042-unpatched-phase-inputs-are-wired-for-the-player.md) (the own phase), [ADR-0060](0060-loaded-audio-keeps-its-original.md) (loaded audio keeps its original), [ADR-0064](0064-audio-in-a-patch-has-hard-limits.md) (hard limits)
- **Specification:** [Wavetables](../design/wavetables.md)
- **Background:** [Wavetables](../learn/wavetables.md)

## Context

A wavetable holds one cycle of a wave, or several cycles that a position moves between. A frame of 2,048 samples can hold harmonics up to 1,023. Read at a pitch of f, harmonic h sounds at h·f. Any harmonic above half the sample rate folds back as a tone that is not in the wave. At 48 kHz, a full frame folds from 23.5 Hz up, which is the lowest A on a piano. So a reader that only steps through the frame aliases at almost every pitch a player uses.

The Saw and Pulse oscillators smooth their edges with a short correction at each jump (BLEP). A wavetable has no known jumps: it is any shape the player loads. So the band limit must come from the table itself.

The limit must also hold:
- on the audio thread, with no allocation (hard rule 1);
- at every block size (hard rule 2);
- bit for bit for the same patch (hard rule 3);
- within the memory limits of a patch's audio (ADR-0064).

## Options considered

**How to remove what would fold.**

1. **Oversample** each voice by 4 or 8, then filter and decimate. This costs a filter on every voice at every pitch. A dense table at a high pitch still folds, because 8 times is not enough for harmonic 1,023 above 190 Hz.
2. **Levels per pitch range** (mip-maps). Copies of each frame are built ahead of time, each with fewer harmonics. The reader picks the copy whose top harmonic stays below half the sample rate. The cost is memory, and work at load time.
3. **Both together.** This costs the most, and gains little over option 2.

**How far apart the levels are.** A reader blends two neighbouring levels, so a pitch sweep has no step. The blend is **strict**: both levels it blends are free of aliasing. The model measured a looser blend, where the lower level may fold a little, at -17 to -23 dB, which is plain to hear. Under the strict blend, a harmonic between the two levels' tops plays at the weight of the higher level only, so the top of the band dips, and the dip moves with pitch.

1. **An octave apart** (11 levels for a frame of 2,048). The top band dips by up to 6 dB from 0.177 of the sample rate (8.5 kHz at 48 kHz).
2. **Half an octave apart** (19 levels). The dip from the blend is at most 1.5 dB up to 0.264 of the sample rate (12.7 kHz at 48 kHz), 3 dB from 0.277, and 6 dB from 0.297.
3. **A third of an octave apart** (about 28 levels). The dip is at most 1.5 dB up to 0.327 of the sample rate. It needs about 1.5 times the memory of option 2.

**How long each level is.** A cubic reads between samples. Its images, not the band limit, set the alias floor: what matters is how many samples a level has for each cycle of its top harmonic.

1. **Every level at full length.** This is the cleanest, and costs 18 extra frames for each frame at half-octave spacing.
2. **16 samples for each cycle of the top harmonic,** in a power of two from 64 to 2,048. This costs 9 extra frames.
3. **The same rule, from 128 samples, and up to 4,096 for the levels whose top is 256 or less,** with the higher levels at 2,048. This costs 11.06 extra frames.

**When the levels are built.**

1. **When the table loads,** off the audio thread, as the conversion of audio to another rate runs today.
2. **On the audio thread** as a pitch first needs a level. That needs an FFT inside `process`, which breaks hard rule 1.

## Decision

Option 2 (levels per pitch range), spacing option 2 (half an octave), length option 3, and building at load (option 1).

- **Levels are built from each frame's spectrum.** Every frame is brought to 2,048 samples through its DFT, and level k keeps harmonics up to its top. A frame of another length has its Nyquist bin set to 0 before it is resized, as Smith does before zero padding. The tops are 1,024 (level 0), 724, 512, 362, 256, 181, 128, 90, 64, 45, 32, 22, 16, 11, 8, 5, 4, 2, and 1. Every level keeps the frame's mean, so it does not step as the levels blend. The cut is brick-wall, as is conventional: harmonics above the top are removed and those below are kept whole.
- **Level 0 is the frame as stored,** when the frame has 2,048 samples. Then a still phase on a whole sample reads back exactly the stored sample.
- **The reader picks the level from the phase step,** using the shortest wrapped step, as the BLEP shapes do (oscillators rule 7). It blends two neighbouring levels by the step's place between them, strictly.
- **The reader is a cubic** within a frame (Catmull-Rom), with a straight crossfade between two frames by position.
- **The FFT is our own,** in `loom-dsp`, with a fixed order of operations and no dispatch on CPU features. *Why:* so the levels are the same bit for bit within one build on one target (ADR-0035).
- **The built-in tables** are made from their harmonic sums, cut at each level's top, with no FFT.

*Why half an octave:* with octave spacing, a saw at middle C loses up to 6 dB in its top octave, and the loss moves as the pitch moves. That is a tone control nobody asked for. Half an octave keeps the top band within 1.5 dB up to 12.7 kHz at 48 kHz, for less memory than a third of an octave.

*Why at least 128:* with 64, the level whose top is harmonic 4 has only 16 samples per cycle of it, and a saw read there reached -76.2 dB, near its criterion. 128 samples move it to -95 dB, for 0.2 MB more per full table.

*Why these lengths:* they meet the criteria below at 23.2 MB for a full table, near the 24 MB that was set as the budget. Every level at full length costs 38 MB and gains nothing that can be heard above 70 Hz.

**Not taken, and why:**

- **Levels a third of an octave apart** keep the top band within 1.5 dB up to 0.327 of the sample rate, for about 35 MB per full table. Half an octave already reaches 12.7 kHz at 48 kHz.
- **Levels 1 to 3 at 4,096 samples** would lower the aliasing of low notes (below) for about 6 MB more per full table. In the model, a frame with full-band content then aliased at -24 dB at 20.5 Hz, -38 dB at 26 Hz, and -56 dB at 50 Hz, against -16, -18, and -36 dB with the lengths chosen. A later version can take it without changing a patch, as the levels are never saved.

## Consequences

**What is measured.** These numbers come from a model of the reader, and the specification's acceptance criteria test them in the code. A step is the part of a cycle that the phase moves in one sample.

- **Aliasing,** relative to the fundamental, from 0 to 20 kHz:
  - A saw frame (harmonics at 1/h) stays below -78 dB from a step of 1/1,680 (28.6 Hz at 48 kHz) up to 10 kHz. At every step, the worst is -71.6 dB.
  - A frame with all 1,023 harmonics equal, which is the hardest case, stays below -64 dB from a step of 1/724 (66 Hz at 48 kHz, 61 Hz at 44.1 kHz).
- **Low notes alias more.** Below a step of 1/724, levels 1 to 3 have only 2.8 to 5.7 samples per cycle of their top harmonic. A frame with full-band content then aliases at -14 to -18 dB near 20 to 26 Hz (about MIDI notes 15 to 20), and at up to -40 dB by 56 Hz. A frame like a saw stays below -71.6 dB. This is the cost of the 25 MB budget. Levels 1 to 3 at 4,096, above, would lower it.
- **The loss in the top band.** From the blend alone, the dip reaches 1.5 dB at 0.264 of the sample rate, 3 dB at 0.277, and 6 dB at 0.297. Every harmonic up to 0.26 of the sample rate plays within 1.0 dB from a step of 1/1,396 (34 Hz at 48 kHz), and within 1.5 dB from a step of 1/1,975. Two causes add up: the strict blend, and the cubic, which droops a harmonic that has few samples per cycle in its level.
- **The slowest pitches.** Below a step of 1/2,897 of a cycle (16.6 Hz at 48 kHz), level 0 plays alone. The cubic plays its harmonic 1,023 6.1 dB down, and harmonic 724 1.9 dB down. A frame whose end does not meet its start clicks there once per cycle. Every higher level is band-limited, so the click is gone from a step of 1/2,048.
- **A jump in the phase,** as from hard sync, gives one sample with a large step. That sample reads a high level, which holds only the first few harmonics. Hard sync is not band-limited.
- **A jump in a frame overshoots** by about 9% of the jump in every level above 0, as any series cut at a top harmonic does. A saw frame from -1 to 1 then peaks near ±1.18.
- **Position moved at audio rate is not band-limited.** Its sidebands fold, as audio-rate modulation of any parameter does (modulation rule 1).

**Resizing loses one harmonic.** A frame whose length is not 2,048 loses the harmonic at its own Nyquist bin, whose phase that length cannot tell.

**Memory.** For each frame of 2,048, the levels take 11.06 more frames of 2,048. A frame of any other length also needs level 0 as a copy, so 12.06. For a full table of 256 frames, that is 23.2 MB, or 25.3 MB, beside the original. The levels do not depend on the engine's rate, so they count with the memory of the originals, and are refused when audio is added past that limit (ADR-0064). Every patch within the limits still plays whole at the lowest rate of its audio.

**Time.** A loaded table is playable only once its levels are built. The old table, or the default, plays until then, and the new one fades in over 5 ms. A host that does not run in real time, such as `loom render` and the tests, builds every level before the first block, so a render never depends on timing.

**Rate.** The levels are the same at every engine rate. A change of rate builds nothing again.
