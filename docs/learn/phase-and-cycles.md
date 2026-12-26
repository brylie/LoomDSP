# Phase and Cycles

What a phase signal is, how Kudelma finds the end of a cycle, and why the obvious ways to do it fail. For musicians and developers who are new to phase-driven patching.

- **Kind:** explainer.
- **Used by:** [clock and transport specification](../design/clock.md) (the trigger of a phase module, Clock Divide), [arrangement specification](../design/arrangement.md), [ADR-0007](../adr/0007-polymorphic-signal-model.md) (signal model), [ADR-0012](../adr/0012-arrangement-from-phase-driven-primitives.md) (arrangement from phase).
- **Code:** `kudelma_core::signal::WrapDetector`, `core.phase.generator`.

## What a phase is

A phase says *where you are in a cycle*. It is a number that rises from 0.0 to 1.0 and then wraps back to 0.0. At 0.25 you are a quarter of the way through the cycle; at 0.5, halfway.

It helps to picture a circle, like a clock face. The phase is the position of the hand. Going past 1.0 is the same as going past 12 o'clock: you are back at the start. On a scope, a phase that runs forward at a steady speed looks like a sawtooth: a steady rise, then a drop.

Many things in a modular patch are phases:

| Thing | Its phase |
|---|---|
| An oscillator | Where it is in one wave. An Oscillator on Sine turns the phase into a sine shape. |
| The transport | Where it is in the bar (bar phase) or the beat (beat phase). |
| A looper or clip | Its read position: which part of the audio or MIDI to play now. |
| An LFO | Where it is in one slow wave. |

*Why separate timing from shape:* one phase can drive any shape, and you can bend time before it becomes sound. Speed a phase up, slow it down, reverse it, or curve it, and everything it drives follows. A [Fugue Machine](https://alexandernaut.com/fugue-machine-classic/)-style patch is one clip read by several phases at different speeds and directions.

*Why you rarely patch a phase by hand:* a module whose phase input has no cable still gets one. An oscillator runs its own phase from its pitch, and an LFO or sequencer follows the transport's bar phase ([clock](../design/clock.md#default-inputs)). So a note into an oscillator plays at once, and a phase cable is only needed to share a phase or to bend it ([oscillators](../design/oscillators.md)).

This is a **normalled** input, in Eurorack terms: the jack is wired inside the module to a default source, and a cable breaks that link. A cable into an oscillator's phase input therefore *replaces* its own phase. It does not add to it. Adding a signal to a running phase is phase modulation, which many Eurorack VCOs offer on a separate PM input. Kudelma's oscillators have one too, `phase_mod`, so a shared or bent phase stays exactly what you patched until you patch `phase_mod` ([ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md), [ADR-0071](../adr/0071-phase-modulation-in-cycles-after-the-phase-is-chosen.md), [phase modulation and FM](phase-modulation.md)).

**In Eurorack** a phase is just a ramp or sawtooth voltage. **In Bitwig Grid**, phase is a signal type of its own, with a whole family of modules that change it (the Ø modules: shift, reverse, mirror, bend, and others). Kudelma follows Grid here: everything is a number on a cable, and phase is one way to read that number.

### Which phase source?

| You want a phase that follows | Use |
|---|---|
| A pitch | [Phase](../modules/core.phase.generator.md) |
| A slow rate in Hz | The **Phase** output of the [LFO](../modules/core.mod.lfo.md) |
| A note length, such as 1/4 | [Clock](../modules/core.clock.clock.md) |
| The bar or the beat | [Transport](../modules/core.clock.transport.md), or no cable: many phase inputs follow the bar by themselves |
| Triggers from somewhere else | [Clock to Phase](../modules/core.phase.from-clock.md) |

## A phase on a cable is a list of samples

The engine does not see a smooth line. It sees one number per sample, 48,000 times a second at 48 kHz. A 440 Hz phase moves about 0.009 per sample, so the numbers around a wrap look like this:

| Sample | 1 | 2 | 3 | 4 | 5 |
|---|---|---|---|---|---|
| Phase (about) | 0.976 | 0.985 | 0.994 | 0.003 | 0.012 |

The phase passed 0 *between* samples 3 and 4. No sample is exactly 0. This is normal, and it is the root of every problem below.

## Finding the end of a cycle

Many modules need to know when a cycle ends: a clock that fires on each beat, a looper's end trigger, a divider that counts bars. Kudelma uses one rule for all of them:

> A cycle ends where the phase **jumps by more than half a cycle** (0.5) from one sample to the next, in either direction.

In the table above, sample 3 to sample 4 is a jump of 0.991. That can only be a wrap.

### Why "more than 0.5"

A phase moving normally changes by a small amount per sample. It only moves 0.5 or more per sample if it runs faster than half the sample rate (24 kHz at 48 kHz). At that speed the samples cannot show its direction anyway (this is the Nyquist limit). So any phase we can follow moves less than 0.5 per sample, and a bigger jump must be a wrap.

The Phase generator keeps to this limit itself, and so does every oscillator's own phase, which is the same code. Its largest step is 0.49 per sample, just under Nyquist, and any higher pitch runs it at that speed. Not exactly 0.5: then it would read 0, 0.5, 0, 0.5, and no jump would be more than half a cycle, so its wraps would never be seen. This also protects a patch from very high pitch. Pitch is exponential, so a pitch of 20 (200 octaves) is more hertz than a 32-bit float can hold. Without the limit the phase would become "not a number" (NaN) and stay that way, and the patch would be silent until reloaded ([#121](https://github.com/brylie/Kudelma/issues/121)).

### Why not "the phase equals 0"?

Because, as the table shows, it almost never does. A rule of "fire when the phase is 0" would miss nearly every cycle. A phase that *stays* at 0 is also common (a stopped transport, an unconnected input), and that rule would then fire on every sample.

### Why not "the phase went down"?

Because phases can run backward. A reversed phase goes 0.5, 0.25, 0.0, then wraps *up* to near 1.0. It goes down all the time, and its wrap is a jump *up*. With "more than 0.5 in either direction", forward and backward phases both work.

### When it fires

The trigger fires on the **first sample of the new cycle** (sample 4 above). That sample is also the end of the old cycle, so "start of cycle" and "end of cycle" are the same moment. Eurorack modules call this output **EOC** (end of cycle); the Make Noise Maths is a well-known example.

### The first sample

When a module starts, there is no earlier sample to compare with. Kudelma fires on the first sample only if the phase is exactly 0. A phase that starts on a bar line (the transport starts at exactly 0) marks bar 1. A module added halfway through a bar does not fire a trigger as if a bar had just started.

### Every case at a glance

| Before | After | Fires? | Why |
|---|---|---|---|
| 0.994 | 0.003 | Yes | A forward wrap. |
| 0.004 | 0.997 | Yes | A backward wrap. |
| 0.8 | 0.0 | Yes | A reset that jumps more than half a cycle looks like a wrap on the cable. |
| 0.3 | 0.0 | No | A reset, but the cycle did not finish. Use the trigger that caused the reset if you need an event. |
| 0.45 | 0.55 | No | A normal step, or a small wobble. |
| (none) | 0.0 | Yes | The first sample, on a bar line. |
| (none) | 0.37 | No | The first sample, halfway through a cycle. |
| 0.0 | 0.0 | No | A phase standing still. |

## Phases that never wrap

Some phases move smoothly back and forth and never jump:

- **Ping-pong.** The phase goes 0 to 1 to 0 to 1. Phase Mirror makes one. Bitwig Grid has a module for this too, Ø Mirror. A looper set to ping-pong reads its clip this way.
- **Scrubbing.** An LFO, envelope, or knob moves a read position back and forth over part of a clip, like scratching a record.
- **Holding.** The phase stops, or drifts slowly.

A sawtooth phase goes *around* the circle. These go back and forth along *part* of it. They never pass the point where 1 meets 0, so the wrap rule never fires. That is correct: nothing wrapped. But you may still want an event. There are two useful ones.

### Crossing a point: shift, then detect

To fire when the phase passes a position *p*, shift the phase by *-p* and then look for a wrap. The point *p* moves to 0, and passing it becomes a wrap.

Example with *p* = 0.3. A scrub moves from 0.29 to 0.31. After shifting by -0.3 (and wrapping into 0 to 1), it moves from 0.99 to 0.01. That is a jump of 0.98, so it fires. It works in both directions, and for phases that never go all the way around.

So a "crossing detector" is not a new idea. It is a phase shift, and the shifted phase's wrap. Phase Shift has a Trigger that fires there.

### Turnarounds: look upstream

A ping-pong phase turns around at the ends. A turnaround is not a jump, so the wrap rule does not see it. Looking for "the direction changed" does not work either: a scrubbing LFO changes direction in the middle of a clip, and the detector cannot tell the two apart.

The answer is to look at what *makes* the ping-pong. A mirror is driven by an ordinary sawtooth phase. Its output turns around at the bottom when the input wraps, and at the top when the input passes 0.5. So:

- A wrap of the mirror's **input** marks the bottom turnaround. Phase Mirror's Trigger fires there.
- A wrap of the input shifted by 0.5 marks the top one. Phase Shift's Trigger fires there.

In a phase-driven patch there is almost always a plain wrapping phase upstream. Take events from it, not from the shaped output.

## Bending a phase

A phase moves at one speed from 0 to 1. Bend it, and the same cycle has a fast part and a slow part. Draw the old phase along the bottom and the new one up the side: a straight line changes nothing, and a curve moves time.

| Shape | What it does to time | Use it to |
|---|---|---|
| Bend | One end is slow, the other is fast | Make a pattern rush or drag across a bar |
| S-curve | The middle is fast and the ends slow, or the other way | Ease a sweep in and out |
| Skew | The first half is longer than the second, or the other way | Swing two steps |
| Mirror | Up, then back. Its Turn says where in the cycle it turns, so at one end it only runs backward | Play a pattern or a clip forward, then backward, or only backward |

Three rules keep a bent phase a phase:

- **It starts at 0 and ends at 1, and only rises.** Then the cycles still line up, and a trigger from its wrap fires at the same moment. A curve that went down for a moment would play a piece backward. Mirror does that on purpose, so it does not wrap at all.
- **It never gets too steep.** The wrap rule asks for a jump of more than half a cycle. Where a curve runs 100 times as fast as its input, two samples in the middle of the cycle can be that far apart, and the jump at the end can be shorter than that. So our curves stop at 8 times.
- **It never reaches 1.** The place 1 is the place 0. A value just below 1 can round up to 1, so a reader would be at the wrong end of the cycle for a sample. Our curves hold the last number below 1 instead.

On an oscillator's phase, the same curves change the tone, because the wave is read unevenly. This is the idea behind phase distortion.

### Swing

Swing is a skew over two steps. Take two eighth notes as one pair: played straight, each takes half of the pair. Swung, the first takes more and the second less, so the second note comes late. The share of the pair that the first note takes says how much: 50% is straight, about 67% is the triplet feel, or 2:1, and 80% is 4:1.

Musicians do not play one fixed ratio. Measurements of jazz drummers found ratios near 1:1 at fast tempi, rising to about 3.5:1 at slow ones. The usual 2:1 holds only around medium tempi (Friberg and Sundström, 2002; Honing and de Haas, 2008). So the Clock gives a knob, not one fixed swing, and its range reaches 80%.

Swing is about pairs, so it needs a rule for where a pair starts. Count from each bar line: the first two steps of the bar are a pair, then the next two. When a bar holds an odd number of steps, as 3/4 holds three quarter notes, the last one has no partner in the bar, and it plays straight. So every bar line stays where it was, and swing never drags a downbeat late.

A swung phase is still a phase: within a pair, it only rises, and each step still runs from 0 to 1. A trigger from its wrap fires on each swung step, and an envelope on its gate plays late in the same way.

## Restarting and spreading a cycle

Two things players often want from an LFO are about where its cycle starts, not about its shape.

**Restarting.** An LFO in Hertz runs on its own, so each note meets the wave at a different place. A rising gate on the LFO's `reset` input sets its phase back to Start, 0% unless you change it, on that frame, so every note starts the wave from the same place. This is retrigger, or key sync. An LFO that follows a note length, or a phase on a cable, restarts too. The phase it follows belongs to someone else, so the LFO does not move it: it only remembers where the phase was at the reset, and counts its own cycle from there. The wave starts on the note and still goes at the tempo. When the song returns to bar 1, an LFO that follows a note length is in line with it again. To restart a phase for several modules at once, put the Phase Generator in its path, and cable the gate to its Reset. In a polyphonic patch each voice has its own LFO and its own gate, so each voice restarts on its own note.

**Spreading.** Several copies of one wave, each a fixed part of a cycle ahead of the one before, give a chorus of LFOs: four voices that swell one after another, or a stereo field that turns. A phase makes this a sum. Take one phase, add an offset in cycles, and wrap: the copy reads the same wave, that much ahead. Phase Shift does the adding.

- **A few fixed offsets.** The LFO has outputs a quarter, a half, and three quarters of a cycle ahead of `out`. Two of them, `out` and `out90`, are the sine and cosine that a quadrature pan or a circle on an XY scope needs.
- **One offset per voice.** Run one LFO at its own rate and take its `phase` output. Give each voice its own offset with Voice Spread in Series mode, add it with Phase Shift, and feed the result to a second LFO's `phase` input. For N voices 1/N of a cycle apart, set Voice Spread's amount to (N - 1)/N: Series steps from 0 up to the amount, so the last voice sits one step short of a full cycle, which would be the first voice again. Give Voice Spread the voice gate from MIDI Note. The [LFO Phase Spread](../../patch-library/patches/lfo-phase-spread.ron) example patch is built this way, with 8 voices an eighth of a cycle apart. Voice Spread needs a cable of 8 voices to know there are 8, and the gate is one. It adds its offset to what is on its input. A gate is 0 or 1, and 1 is a whole cycle, which Phase Shift wraps away. So pressing or releasing a key never moves a voice's wave.

*Why the LFO has no spread knob:* the offset is an ordinary signal on a cable. It can come from Voice Spread, a knob, a random value per note, or another LFO, and every one of them works the same way, through Phase Shift.

## A count read back from a phase

A phase can also carry a whole number. The Counter counts triggers and gives *count ÷ steps*. After 7 triggers of 10, that is 0.7. A reader with 10 steps multiplies by 10 and drops the fraction, to get 7 back.

But 0.7 has no exact `f32`. The nearest one is a hair too low, and dropping the fraction then gives 6:

| How 0.7 is rounded | The `f32` (about) | Times 10 | Read back |
|---|---|---|---|
| To the nearest | 0.69999999 | 6.9999999 | 6, one step early |
| Up | 0.70000005 | 7.0000005 | 7 |

So Kudelma rounds a count **up**, to the smallest `f32` that is not below the true fraction (`kudelma_dsp::phase::fraction`). The error is far too small to reach the next step. A phase made by counting samples, as in Clock to Phase, is rounded up for the same reason: rounded to the nearest, many hits of a multiplied clock would come one sample late.

## Who should report the end of a cycle

The module that *makes* the motion knows best when its cycle ends. A looper knows when it has played its length; an LFO knows its own cycle. Such modules should have their own end trigger, as the Maths has its EOC output, and they use the same rule inside (`WrapDetector`), so they all agree on where a cycle ends.

The modules that make or change a phase have a Trigger for the same reason. For any other phase, such as one you made yourself or a place in a sound file, patch it into the Phase Generator and take its Trigger.

Such a trigger answers the phase, not the player. If you turn a phase shift's knob while the phase stands still, the output moves past the start of its cycle, but nothing has gone round. So the module compares where the *input* was and where it is now, both with the same knob setting, and fires only for that.

## From triggers to a phase

A drum machine, or a pulse from another module, gives a clock as triggers only. A trigger says "now", and nothing about the time between. To play four hits for each trigger, you need to know how long the gap is.

Eurorack clock multipliers answer this by measuring. They time the gap between two triggers and expect the next gap to be the same. **Clock to Phase** does the same, and gives the answer as a phase: 0 on each trigger, then a steady rise that arrives at 1 when the next one should come. From there every phase tool works. Multiply it with Phase Ratio, and take the Trigger beside the phase.

The guess can be wrong, because nobody knows the next gap yet:

- **The trigger is late.** The phase waits just below 1. Wrapping early would make a hit that the clock never asked for.
- **The trigger is early.** The phase goes back to 0 from where it is, so the last hits of that gap are skipped. If the clock has doubled its speed, the phase goes back from less than 0.5. That jump is too small to be a wrap, so a module that reads only the phase does not see that one trigger. Clock to Phase's own Trigger reads the clock, so it does. Catching up slowly instead would leave the two clocks apart for a while.
- **No trigger comes.** After two gaps the clock counts as stopped.

So it needs a steady clock. Add swing after the phase, not before it.

## Triggers, in short

The event that marks the end of a cycle is a **trigger**. In Kudelma a trigger output is high for exactly one sample, and trigger inputs count rising edges (a sample where the input goes high, above 0.2, after a low one; [triggers and gates](triggers-and-gates.md)). *Why one sample:* two triggers close together never merge, so a counter never misses one. See [ADR-0007](../adr/0007-polymorphic-signal-model.md#triggers).

## In Kudelma

| Piece | What it does |
|---|---|
| `kudelma_dsp::phase::Phasor` | The running phase and its step limit, usable outside a patch. |
| `core.phase.generator` | Makes a phase at a pitch, with a `Phasor`, to share or to bend. With a cable, follows a phase and restarts its own copy. |
| `core.osc.oscillator` | Runs the same phase from its own pitch while its phase input has no cable ([oscillators](../design/oscillators.md)). |
| `kudelma_dsp::oscillator` | Shapes from a phase. A function takes the true step, and a struct works it out from the last phase. |
| `core.phase.from-clock` (Clock to Phase) | A phase from triggers, by measuring the time between them. |
| `core.clock.divide` (Clock Divide) | Passes on the first trigger after a reset, then every Nth. |
| `kudelma_core::signal::WrapDetector` | The wrap rule, shared by every module that marks the end of a cycle. |
| `kudelma_core::signal::EdgeDetector` | Finds rising edges on trigger and gate inputs. |
| `core.phase.ratio`, `core.phase.wrap` | Multiply and divide a phase, and wrap or fold a signal into one. |
| `core.phase.shift` | Moves a phase along its cycle. |
| `core.phase.warp` (Phase Warp), `core.phase.mirror` (Phase Mirror) | Bend a phase inside its cycle, and run it up and back, or only backward. |
| `kudelma_dsp::phase::warp` | The curves of both, usable outside a patch. |

## Further reading

- A. Friberg and A. Sundström, "Swing Ratios and Ensemble Timing in Jazz Performance: Evidence for a Common Rhythmic Pattern", *Music Perception* 19(3), 2002, pages 333 to 349, [doi 10.1525/mp.2002.19.3.333](https://doi.org/10.1525/mp.2002.19.3.333). How far jazz drummers swing at each tempo.
- H. Honing and W. B. de Haas, "Swing Once More: Relating Timing and Tempo in Expert Jazz Drumming", *Music Perception* 25(5), 2008, pages 471 to 476, [doi 10.1525/mp.2008.25.5.471](https://doi.org/10.1525/mp.2008.25.5.471). The swing ratio changes with the tempo.

- [Bitwig Grid phase modules](https://polarity.me/topics/grid-phase-modules/), a tour of Grid's Ø modules by Polarity.
- [VCV Rack voltage standards](https://vcvrack.com/manual/VoltageStandards), how VCV Rack treats triggers, gates, and clocks.
