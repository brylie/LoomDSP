# Wavetables Specification

How a wavetable is held, made ready, and read without aliasing, by the Wavetable oscillator and by the LFO's Wavetable shape.

- **Kind:** living specification.
- **Status:** Agreed, 2026-12-04. Not built yet.
- **Decision behind it:** [ADR-0065](../adr/0065-wavetables-are-band-limited-by-levels-built-at-load.md) (band-limited levels built at load). It builds on [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md) (the own phase), [ADR-0032](../adr/0032-module-data-in-typed-slots.md) and [ADR-0060](../adr/0060-loaded-audio-keeps-its-original.md) (audio in typed slots, which keeps its original), [ADR-0064](../adr/0064-audio-in-a-patch-has-hard-limits.md) (hard limits), and [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (pure algorithms).
- **Use case and requirements:** FR-LIB-02 (the wavetable reader), FR-LIB-04 (the LFO), FR-LIB-19 (module data). Catalogue entries [MT-SRC-01 and MT-MOD-01](../product/module-catalogue.md), the "wavetable" choice of trait TR-01 (shape source).
- **Builds on:** [Oscillators](oscillators.md) (the phase rules), [Module data](module-data.md) (buffer slots, files, limits, undo), [LFO](p1-modules.md#lfo-mt-mod-01), [Panel widgets: Waveform](panel-widgets.md#waveform) (the frames view), [Modulation](modulation.md).
- **Background:** [Wavetables](../learn/wavetables.md) explains what a wavetable is, why reading one fast aliases, and how levels stop it. [Phase and cycles](../learn/phase-and-cycles.md) explains the phase.
- **Prior art:** many hardware and software synthesizers read single cycles from a table and move a position through several of them. Tables of 256 frames of 2,048 samples are a common size in today's tools. We take that convention, not any tool's design, names, or tables.
- **Issues:** [#1027](https://github.com/brylie/LoomDSP/issues/1027) (the wavetable shape of MT-SRC-01 and MT-MOD-01). The frames view is [#315](https://github.com/brylie/LoomDSP/issues/315).
- **Code:** not built yet. The FFT, the level builder, and the reader go in `loom-dsp`; the module in `crates/loom-modules/src/osc.rs`, beside the other oscillators; the LFO shape in `lfo.rs`; the built-in tables beside the reader.

## Goal

> I add a Wavetable oscillator and play a note: it sounds at once, a sine. I turn Position and it moves through a triangle, a ramp, and a square. I load a table I made, turn Position again, and hear it morph. I play it from the lowest note to the highest, and it never whistles with tones that are not in the wave.

> On an LFO I pick the Wavetable shape and load the same table, so a slow sweep follows a shape I drew.

## Behaviour

### The Wavetable oscillator

`loom.osc.wavetable` ("Wavetable") is one more module of the Oscillator type (ADR-0017), beside Sine, Saw, Pulse, and Triangle. It has their ports, their knobs, and their rules ([oscillators](oscillators.md#rules)): an own phase with no cable, a phase cable that replaces it, and the Sound source role.

| | Name | Signal | With no cable | What it does |
|---|---|---|---|---|
| Input | `pitch` | pitch | 0, middle C | Sets the frequency, at 0.1 per octave. |
| Input | `phase` | phase | own phase | Position in the cycle, from 0 to 1. A cable replaces the own phase. |
| Output | `out` | audio | | The wave, as the table holds it. |

| Knob | Range | Default | What it does |
|---|---|---|---|
| `tune` | -48 to 48 semitones | 0 | As on the other oscillators. |
| `octave` | -10 to 10 octaves | 0 | As on the other oscillators. |
| `position` | 0 to 1 | 0 | Which frame plays: 0 is the first, 1 the last, and between them two neighbours are mixed. |

| Data slot | Kind | What it holds |
|---|---|---|
| `table` | buffer, mono, in frames | The wavetable. With nothing loaded, it plays the built-in table **Basic**. |

- **The panel** shows the Waveform widget with its frames ([#315](https://github.com/brylie/LoomDSP/issues/315)), bound to `table` with `position` as its marker, then Tune, Octave, and Position.
- **A display value,** `position`, gives the frame that is read now, from 0 to 1, with modulation. The frames view draws it as the thin line on its strip.
- **`position` is smoothed over 5 ms,** the default for a parameter ([P1 modules](p1-modules.md), rule 3). Modulation is added unsmoothed ([modulation](modulation.md), rule 7).

### The LFO's Wavetable shape

The LFO's `shape` gains a sixth choice, 5 Wavetable, after Square.

- With it come a `table` slot and a `position` knob, as on the oscillator. The panel shows the knob and the frames view only for this shape ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)). The slot keeps its table when another shape is chosen.
- The LFO's phase stays its own: Free or Synced, with bar phase as the input's default. It has no own phase in the sense of ADR-0042.
- `out90` reads the same table at `fract(p + 0.25)`, as for the other shapes.
- It uses the same reader and the same level pick as the oscillator. At LFO rates that is level 0 almost always, so the table plays as stored. From about 17 Hz at 48 kHz it blends in level 1, and at 50 Hz it reads levels 3 and 4.
- An LFO's output is bipolar, from -1 to 1, when the table is. A loaded table plays as stored, so it can pass 1. The built-in tables peak at 1.

### The table

A table is a list of **frames**. Each frame is one cycle of a wave. A table has 1 to 256 frames, all of one length.

- **Built-in tables** are made by the app and cost no file. A slot holds one by its name.
- **A loaded table** comes from a FLAC or WAV file, as any [buffer](module-data.md#loading-audio-into-a-slot). Stereo is mixed to mono as it is read.

| Built-in table | Frames | Frame j |
|---|---|---|
| Basic | 4 | A sine, a triangle, a ramp, and a square, in that order. |
| Harmonics | 64 | Harmonics 1 to j + 1 at `1/h`: a sine that gains one harmonic per frame, up to a saw of 64 harmonics. |
| Pulse width | 64 | A pulse that is high for a part `w` of the cycle, from `w = 1/2` at frame 0 to `w = 1/32` at frame 63, in equal steps, with its mean removed. |

### Frame length

A file holds no mark that says how long its frames are, so the player says it. The slot row of a table in the inspector has a **Frame length** select list, shown when a file is loaded.

| Choice | Frames of |
|---|---|
| One cycle | The whole file is one frame. |
| 256, 512, 1,024, 2,048, 4,096 | That many samples. The file is cut to whole frames, up to 256 of them, as for any [slot with a frame length](module-data.md#limits). |

- **The default** is One cycle for a file shorter than 2,048 samples, and 2,048 for any other.
- **Only choices that hold at least one frame** of the file are in the list. One cycle is in the list for a file of 2 to 65,536 samples.
- **A change** builds the table again from the original, and is one undo step: **change frame length of Wavetable**. *Why:* a wrong length plays an octave off, or a sub-octave, with nothing to warn. The player can hear that and fix it in one step.
- **The patch stores the length with the file:** `Buffer(file: "Song.audio/a-6-table.1.flac", frame_length: Some(1024))`. Loading uses that length, not one that the slot declares. When the patch names no length, it is 2,048. A length outside 2 to 65,536, or longer than the file, makes it a file that [cannot be read](module-data.md#the-look): the slot plays Basic, and its row says `Could not read`.
- **The original is kept as it was loaded** ([ADR-0060](../adr/0060-loaded-audio-keeps-its-original.md)). Only the levels are made at 2,048 (rule 4).

### In the inspector

| The slot holds | Its row says |
|---|---|
| Nothing loaded | `Basic, 4 frames` |
| A built-in table | `Harmonics, 64 frames` |
| A file | `64 frames of 2,048, mono`, and the Frame length list |
| A file whose levels are being built | `Building 64 frames` |
| A built-in table this build does not know | `Unknown table "wobble": plays Basic` |

- **A Table select list** offers Basic, Harmonics, and Pulse width. While a file is loaded, its first entry is `From file`. Choosing a built-in table replaces the file, and is one undo step: **change table of Wavetable**, in the phrasing of the other steps ([undo](undo.md)). *Why a list:* a player picks one of a few named tables ([select lists](panel-widgets.md#select-list)).
- **The Load audio file button** works as for any buffer slot.

### In the patch file

- A slot with Basic is at its default, and is not written.
- A slot with another built-in table writes its name, and no file: `"table": Buffer(builtin: "harmonics")`. The names are `basic`, `harmonics`, and `pulse_width`. They are IDs, as a module's are.
- A name that this build does not know keeps its text, as [data this build does not know](module-data.md#in-the-patch-file) does, and the slot plays Basic. Its row says `Unknown table "wobble": plays Basic`, and choosing a table or loading a file replaces it.

## Rules

### Reading

1. **The phase comes from `phase`,** with the own phase as its default (ADR-0042, the [oscillators](oscillators.md#rules)' rules 1 to 8). The LFO reads its used phase. *Why:* phase drives everything, and one reader serves both.
2. **Within a frame, the reader is a 4-point cubic** with Catmull-Rom weights, as `DelayLine` uses. Between two frames it is a straight crossfade by position: the frame index is `position × (frames - 1)`, and its whole part and the next frame are mixed by its fraction. *Why cubic:* a straight line between samples leaves images of the upper harmonics that fold back, 10 to 50 dB louder than the cubic's in the model. *Why a crossfade:* it is the convention. It is no spectral morph: two frames whose harmonics are out of phase cancel half-way between, so a table should hold frames that line up.
3. **Position at audio rate is not band-limited.** Its sidebands fold, as audio-rate modulation of any parameter does ([modulation](modulation.md), rule 1). *Why:* modulation is a sound, and a band limit for it would cost a reader per sideband.

### Levels

4. **Each frame is brought to 2,048 samples through its spectrum.** Its DFT is cut, or padded with zeros, to harmonics 0 to 1,023. When the frame's length is even, its harmonic at half its length (its Nyquist bin) is set to 0 first, as Smith does before zero padding. *Why:* a frame is one period of a periodic wave, and its harmonics are that wave exactly. Resizing them changes no harmonic that both lengths hold (Smith, zero padding). *What is lost:* that one harmonic, whose phase a frame of that length cannot tell, so a frame of 2 samples keeps only its mean. *Why not resample:* a frame has no sample rate, only a cycle.
5. **Levels** are copies of each frame with fewer harmonics. Level k keeps every harmonic up to its top, and nothing above it:

   | Level | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 |
   |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
   | Top harmonic | 1,024 | 724 | 512 | 362 | 256 | 181 | 128 | 90 | 64 | 45 | 32 | 22 | 16 | 11 | 8 | 5 | 4 | 2 | 1 |
   | Samples | 2,048 | 2,048 | 2,048 | 2,048 | 4,096 | 4,096 | 2,048 | 2,048 | 1,024 | 1,024 | 512 | 512 | 256 | 256 | 128 | 128 | 128 | 128 | 128 |

   - The tops are half an octave apart, rounded down. The lengths give 16 samples for each cycle of a level's top harmonic, as a power of two from 128 to 4,096, and at most 2,048 for a top above 256.
   - *Why:* see ADR-0065.
6. **Level 0 is the frame as stored,** when the frame has 2,048 samples, and shares its memory. For any other length it is the resized frame of rule 4.
7. **Every level keeps the frame's mean** (harmonic 0). *Why:* the table plays as stored, DC included, and a mean that changed between levels would step as they blend.
8. **The cut is brick-wall.** *Why:* it is the convention, and the blend of rule 10 already tapers the top. A jump in a frame then overshoots by about 9% of the jump in every level above 0, as any series cut at a top harmonic does: a ramp from -1 to 1 peaks near ±1.18.
9. **The FFT is our own,** in `loom-dsp`: radix 2, with a fixed order of operations, no dependency, and no dispatch on CPU features. A frame whose length is not a power of two (only One cycle gives one) has its DFT computed directly, for the harmonics it keeps. *Why:* levels must be the same bit for bit within one build on one target ([ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md)).

### The level pick

10. **The level comes from the phase step.** The step is the shortest wrapped distance between this sample's phase and the last one, `min(dt, 1 - dt)` with `dt = fract(phase - last)`, as the band-limited shapes use ([oscillators](oscillators.md), rule 7).
    - The reader finds the first level `a` whose top `h(a)` keeps `h(a) × step ≤ 1/2`, so its top harmonic stays below half the sample rate.
    - It mixes level `a` with level `a + 1`, by a weight `t` that moves in a straight line with the logarithm of the step: 0 where level `a - 1` stops being free of aliasing, and 1 where level `a` stops. For level 0, the start is a step `h(1) / h(0)` times lower than where level 0 stops.
    - **The blend is strict:** both levels it mixes are free of aliasing. *Why:* a blend where the lower level may fold a little measured -17 to -23 dB of aliasing.
    - *Why from the step:* a cable and the own phase at the same speed then play the same, and a phase that runs backwards is band-limited too.
11. **Guards.** A step of 0, or one that is not a number, plays level 0. A step past the last level's limit plays the last level alone. *Why:* a still phase reads the table exactly, and a wild phase cannot reach past the levels.
12. **A jump in the phase** gives one sample with a large step, which reads a high level. Hard sync and a phase cable that jumps are not band-limited. *Why:* the step is all the reader knows. A band limit for jumps belongs to sync ([#547](https://github.com/brylie/LoomDSP/issues/547)).

### Building and swapping

13. **Levels are built when a table loads,** never in `process`. They are built off the UI thread, one table at a time, and can be stopped, as the conversion of audio is ([module data](module-data.md#another-sample-rate)). Places that name the same file, with the same frame length, share one build and its memory.
14. **While a new table's levels are built, the old table plays,** or Basic when there was none. Then the new table fades in over 5 ms, as a cable change does ([live patching](live-patching.md), rule 9). *Why:* a swap at any phase steps the wave and clicks. This departs from the rule that converted audio is [silent until converted](module-data.md#another-sample-rate), because a wavetable always has a table to play.
15. **A host that does not run in real time,** such as `loom render` and the tests that run the engine with `App::process`, builds every table's levels before the first block. *Why:* a render must not depend on how fast the levels build (hard rule 3).
16. **The levels are the same at every engine rate.** A change of rate builds nothing again, and a table is never silent for a rate.

### Built-in tables

17. **A built-in table's levels are made from its harmonic sums,** each cut at the level's top, in `f64`, then rounded to `f32`. The sines come from one table of the level's length, read at `h × n mod length`. There is no FFT. *Why:* no rounding of a transform touches them, and the sum is the definition.
18. **Every frame rises through its middle at phase 0.** The sine, the triangle, the ramp, and the harmonic frames cross 0 going up there, and the square and the pulses jump up there. *Why:* frames that morph then line up (rule 2), and the LFO's shapes follow the same rule. The ramp is then half a cycle away from the Saw oscillator's, which jumps at phase 0, because the Saw follows the convention of an oscillator's ramp, and a table follows the LFO's.
19. **Each frame peaks at 1** at level 0: its harmonic sum is scaled by one factor, the same for all its levels. *Why:* the LFO reads these tables, and a target it drives must not see more than ±1. The cost: frames differ in loudness. In RMS, Basic and Harmonics stay from 3.2 dB below a sine to 1.6 dB above it (the square). Pulse width falls from 1.6 dB above a sine to 12.7 dB below it at its narrowest pulse, as a narrow pulse holds little energy.
20. **The frames of Pulse width have their mean removed.** The Pulse oscillator keeps its DC; these frames do not. *Why:* a position sweep would move the DC with the width, and under audio-rate modulation of position that is a loud sub-bass.
21. **The formulas,** for a phase `p` from 0 to 1 and harmonics up to 1,023:

    | Frame | Sum |
    |---|---|
    | Sine | `sin 2πp` |
    | Triangle | `(8/π²) Σ odd h (-1)^((h-1)/2) sin(2πhp) / h²` |
    | Ramp | `(2/π) Σ h (-1)^(h+1) sin(2πhp) / h` |
    | Square | `(4/π) Σ odd h sin(2πhp) / h` |
    | Harmonics, frame j | `Σ h = 1 to j+1 sin(2πhp) / h` |
    | Pulse width, frame j | `w = 1/2 - j × (1/2 - 1/32) / 63`; `Σ h (2(1 - cos 2πhw) / (πh)) sin 2πhp + (2 sin(2πhw) / (πh)) cos 2πhp` |

22. **Basic is made when the app starts.** Harmonics and Pulse width are made the first time a slot names them, as a loaded table is (rule 13): off the audio thread, and once for the app, so they count against memory once (rule 27). A host that does not run in real time makes every built-in table that the patch names before the first block (rule 15). *Why:* an empty slot must play at once, and the other two take about 13 MB that most patches never use.

### Output

23. **A table plays as stored.** Nothing scales it, and no DC is removed. *Why:* the player hears what they loaded, and DC can mean something to the LFO. [Output safety](output-safety.md) blocks DC at the speaker, and cables are never clipped.
24. **The slowest pitches play level 0 alone,** below a step of 1/2,897 of a cycle (16.6 Hz at 48 kHz). The cubic then plays harmonic 1,023 of the frame 6.1 dB down, and harmonic 724 1.9 dB down. A frame whose end does not meet its start clicks once per cycle there. Every higher level is band-limited, so the click is gone from a step of 1/2,048. *Why accepted:* level 0 is what makes the read-back exact, and at those pitches a frame is mostly an LFO.
25. **Low notes alias more than high ones.** Below a step of 1/724 of a cycle (66 Hz at 48 kHz), levels 1 to 3 have only 2.8 to 5.7 samples per cycle of their top harmonic. A frame with full-band content then aliases at -14 to -18 dB near 20 to 26 Hz (about MIDI notes 15 to 20), and at up to -40 dB by 56 Hz. A frame like a saw, whose harmonics fall as `1/h`, stays below -71.6 dB at every step. *Why accepted:* it is the cost of the memory budget ([ADR-0065](../adr/0065-wavetables-are-band-limited-by-levels-built-at-load.md)). Levels 1 to 3 at 4,096 samples would lower it, to -24 dB at 20.5 Hz and -38 dB at 26 Hz in the model, for about 6 MB more per full table. A later version can take that without changing a patch.

### Memory

26. **The levels count with the memory of the originals** ([one count](module-data.md#one-count)): for each frame, 11.06 frames of 2,048 samples at 4 bytes each, or 12.06 when the frame is not 2,048 long. A full table of 256 frames of 2,048 takes 23.2 MB of levels beside its 2.1 MB original. *Why with the originals:* the levels do not depend on the engine's rate. Counted there, audio past the limit is refused when it is added ([ADR-0064](../adr/0064-audio-in-a-patch-has-hard-limits.md)), and every patch within the limits still plays whole.
27. **A built-in table counts its levels once,** however many places play it, Basic too. It counts no file and no place.

## Determinism

- A loaded frame of 2,048 samples read at level 0 is exact on every target: no arithmetic touches it.
- The other levels and the built-in tables use `sin` and `cos`. They are the same bit for bit within one build on one target. Across targets they can differ only through the last bit of those functions ([ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md)).
- The reader keeps no state but the last phase and the smoothed position, so it gives the same output at every block size.

## Sources

The marks are those of the [DSP algorithms specification](dsp-algorithms.md#sources). These rows move there when the code is built.

| Part | Source | Mark | What was checked |
|---|---|---|---|
| Wavetables, levels per pitch range | D. C. Massie, "Wavetable Sampling Synthesis", in M. Kahrs and K. Brandenburg (eds.), *Applications of Digital Signal Processing to Audio and Acoustics*, Kluwer, 1998, chapter 9, pages 311 to 341 | Record | Publisher record, DOI 10.1007/0-306-47042-X_8. We found no open copy of the text. Tests check the aliasing |
| Wavetables | R. Bristow-Johnson, "Wavetable Synthesis 101, A Fundamental Perspective", AES 101st Convention, 1996, paper 4400 | Record | The AES library record. We could not open the text. Background only |
| The level pick, the strict blend, and the lengths | None | No citation | Levels per pitch range are a known method, and we found no text that states these rules and that we could open. The model measured them, and tests check the aliasing and the gain of the top harmonics |
| Resizing a frame through its spectrum | J. O. Smith, *Mathematics of the Discrete Fourier Transform (DFT)*, second edition, W3K Publishing, 2007, ISBN 978-0-9745607-4-8 | Read | The Zero Padding page, whose definition of zero padding requires the value at the Nyquist bin to be 0 for an even length, and the page "Periodic Interpolation (Spectral Zero Padding)", where zeros added to a spectrum interpolate a periodic signal in time. A test resizes a band-limited frame and back |
| The FFT | J. W. Cooley and J. W. Tukey, "An Algorithm for the Machine Calculation of Complex Fourier Series", Mathematics of Computation 19(90), 1965, pages 297 to 301 | Record | Publisher record, DOI 10.1090/S0025-5718-1965-0178586-1. Tests compare it with a direct DFT |
| The cubic | E. Catmull and R. Rom, as `DelayLine` cites | Record | As there |
| The built-in formulas | None | First principles | The Fourier series of each shape. Tests compare each frame with its shape away from its edges |

## Acceptance criteria

A step is the part of a cycle that the phase moves in one sample. Aliasing is the loudest part of the output, from 0 to 20 kHz, that is not a harmonic of the pitch, relative to the fundamental. Each check runs at 44.1 and 48 kHz.

- [ ] **A saw frame** (harmonics 1 to 1,023 at `1/h`) aliases below -75 dB from a step of 1/1,600 of a cycle up to 10 kHz, and below -68 dB at every step.
- [ ] **A flat frame** (harmonics 1 to 1,023 all equal) aliases below -60 dB from a step of 1/720 up to 10 kHz.
- [ ] **The top band:** from a step of 1/1,400, every harmonic up to 0.26 of the sample rate plays within 1.5 dB of its level in the frame. A dense sweep of the step checks it.
- [ ] **A pitch sweep** has no jump: at every change of level pair, the weight reaches 1 on the last level of one pair exactly where the next pair starts at 0, so both sides play the same mix. A test checks the weight on both sides of each change.
- [ ] **Read back bit for bit:** a frame of 2,048, at a position on a whole frame, gives exactly the stored samples: with a held phase on each sample `n/2048`, and with a step of 1/4,096 on every second output, the ones whose phase lands on a sample.
- [ ] **Block sizes 1, 77, and 512** give the same output, bit for bit, for the oscillator with its own phase, with a phase cable, with `position` modulated at audio rate, and for the LFO's Wavetable shape (`loom-test` harness).
- [ ] **No allocation** in `process`, also while a table is swapped in and faded (`tests/no_alloc.rs`).
- [ ] **The own phase:** the Wavetable oscillator moves with no cable (`tests/own_phase.rs`), and with a slot left empty it plays Basic's sine.
- [ ] **Levels:** each level of a random frame holds exactly its harmonics: those above its top are below -140 dB, those below it are within 1e-6 of the frame's, and its mean equals the frame's.
- [ ] **Resizing:** a band-limited frame of 256, 512, 1,024, and 4,096 samples, and one of 600, brought to 2,048, holds the same harmonics within 1e-6. A frame of 256 with energy at harmonic 128, its Nyquist bin, has none there once resized (below -140 dB). A frame of 2 samples, `[1, -1]`, becomes silence, and `[1, 0]` its mean, 0.5.
- [ ] **The FFT** equals a direct DFT within 1e-9 in `f64`, for every power of two from 2 to 4,096, and gives the same bits on two runs.
- [ ] **The guards:** a step of 0, and a phase that is not a number, play level 0. A step of 0.49 plays the last level alone.
- [ ] **The built-in tables:** every frame has nothing at harmonic 1,024, peaks at 1 within 1e-6 at level 0, and rises through its middle at phase 0. More than 64 samples from its jumps and corners, each frame of Basic and of Pulse width is within 4e-3 of its shape, once scaled. The mean of every Pulse width frame is below 1e-9.
- [ ] **A swap:** a new table fades in over 5 ms after its levels are built, with no step larger than the wave's own. While they are built, the old table plays.
- [ ] **A render** with a loaded table gives the same bits however long the build takes (`loom render`, twice, with the build slowed in one run).
- [ ] **Memory:** a table of 256 frames of 2,048 counts 2.1 MB for its original and 23.2 MB for its levels. One of 256 frames of 1,024 counts 1.05 MB and 25.3 MB. Audio that would pass the limit for originals is refused when it is added, with the words for memory.
- [ ] **Frame length:** a file of 1,500 samples loads as One cycle, and its list offers One cycle, 256, 512, and 1,024. A file of 64 × 1,024 samples loads as 32 frames of 2,048. Choosing 1,024 gives 64 frames, as one undo step, and the patch writes `frame_length: Some(1024)`.
- [ ] **The patch file:** Basic is not written; Harmonics writes `Buffer(builtin: "harmonics")`; an unknown name keeps its text, plays Basic, and its row says so.
- [ ] **The LFO:** shape 5 shows Position and the frames view, and the other shapes hide them. `out90` reads a quarter cycle ahead. Synced to the bar phase, it follows the transport.

## Out of scope

- **A drawn curve as a wave shape,** the other choice of trait TR-01. It reads curve data, not a table, and gets its own section of this specification when it is planned.
- **Spectral morphing** between frames, and frames made from a spectrum the player draws.
- **Reading a frame length from a file's marker.** The one marker in common use has no published specification, so it is not read (ADR-0018).
- **Stereo tables,** and a table that a module writes while it plays.
- **A band limit for hard sync,** which is [#547](https://github.com/brylie/LoomDSP/issues/547).
- **Interpolation of higher order** than cubic, and a Quality choice (trait TR-06) for the reader.
- **More built-in tables.** A new one is one more row of rule 21 and of the table above.

## Open points

None.
