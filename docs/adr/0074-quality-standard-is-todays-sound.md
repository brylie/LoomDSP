# ADR-0074: Quality has two levels, Standard is today's sound, and no level adds latency

- **Status:** Accepted
- **Date:** 2026-12-08
- **Related requirements:** FR-LIB-06, NFR-SND-02, NFR-RT-01
- **Specification:** [DSP algorithms, Quality](../design/dsp-algorithms.md#quality) holds the rules for every module with the Quality trait. [Delay](../design/delay.md) says what each level does to the Delay Line and the All-Pass.
- **Trait:** TR-06 in the [module catalogue](../product/module-catalogue.md#traits).

## Context

The module catalogue gives the Quality trait (TR-06) to the Delay Line, the All-Pass, the Ladder, and several modules not yet built. Until now no module had it. The Delay Line and the All-Pass always read between samples with the 4-point Catmull-Rom cubic, and [delay.md](../design/delay.md) left the choice to "a library-wide design".

A Quality choice trades CPU for cleaner sound. There are two ways to get the cleaner sound:

- **A better read between samples.** A higher-order interpolator keeps more of the top octave on a sweeping delay. It adds no latency.
- **Oversampling.** A filter that runs at twice the rate or more cuts aliasing in a nonlinear module such as the Ladder or a shaper. Its filters add latency: linear-phase ones about 34 samples at 2×, and minimum-phase ones a few samples that vary with frequency. Either comb-filters against a parallel dry path. [Shapers](../design/shapers.md) rules oversampling out until latency compensation exists (#538).

## Options considered

1. **Three levels: Fast, Standard, High.** Fast reads linearly, Standard is the Catmull-Rom cubic, High the 6-point, 5th-order Lagrange polynomial. We benched Fast before building it, with criterion, in 128-frame blocks of seeded noise, with the delay sweeping ±20% around 480 samples so that no read lands on a sample. The load average was about 3 to 7 while it ran.

   | Read alone, a 128-frame block | Fast (linear) | Standard (Catmull-Rom) | High (Lagrange-6) |
   |---|---|---|---|
   | Delay Line | 447 ns | 602 ns | 951 ns |
   | All-Pass | 451 ns | 776 ns | 1146 ns |

   The whole graph around the Delay Line (noise, the Delay Line, an LFO, and a join; `modulation/delay_time` in `crates/loom-modules/benches/engine.rs`) takes 3.78 µs a block with the time still, and 4.67 µs with the LFO sweeping it. Fast saves 155 ns a block, about 3 to 4% of those graphs. We set the bar before the bench: Fast had to save at least 25% of the Delay Line module's time at Standard to earn a place. For that, the module could cost at most 620 ns a block, which is the bare read with nothing around it. Fast falls far short, and the All-Pass the same. It would cost a choice on every panel and a test matrix for about 1 ns a sample.
2. **Two levels: Standard and High.** Standard is today's Catmull-Rom. High is the 6-point Lagrange read. Pros: every saved patch sounds as before; a level that costs more is clearly cleaner; one test matrix of two. Cons: no level saves CPU.
3. **High as an all-pass (Thiran) interpolator.** It keeps every frequency at full level. Cons: it has state, and under a moving delay that state carries a transient that rings, which suits a fixed tuning, not a sweep.
4. **High as a windowed sinc.** Cons: a windowed sinc gains little at a length near the 6-point read: an 8-tap design that stays at or below 1 keeps -4.1 dB at 0.4 of the rate halfway between samples, against -5.3 dB. To be flat to 0.4 of the rate it needs about 16 taps and a table of coefficients. The 16-tap designs we tried rise slightly above 1, so the All-Pass would need a bounded design. It needs 7 samples newer than the read point, so its shortest delay rises from 3 to 8 samples. We did not measure its cost.

## Decision

Option 2.

1. **Two levels, Standard and High,** with the same names and order in every module with the Quality trait. A module may give the two the same meaning, but High always costs more and is cleaner.
2. **Standard is today's sound.** It is the default, also for a patch saved before a module had Quality, so no saved patch changes.
3. **No level adds latency** until latency compensation exists (#538). A level that needs oversampling filters waits for #538. The Ladder's Quality waits for it.
4. **Quality takes no modulation.** It is a setting, not a sound to play, and a change crossfades over 5 ms. A MIDI mapping can still drive it, so a player can put it on a button.

## Consequences

- The Delay Line and the All-Pass get a Quality select list in the same place on both panels. High costs about +58% on the Delay Line's read and +48% on the All-Pass's, a small share of a module graph.
- `ParamOptions::unmodulated` marks a choice that takes no modulation but can be MIDI-mapped. Every later Quality uses it.
- The Ladder, the oscillators, the Buffer Reader, and the shapers adopt the same two levels when they are built or when #538 lands, with nothing else to decide.
- If a cheaper level is ever wanted, it needs a bench that clears the 25% bar on the module it is offered for, and a new ADR.
