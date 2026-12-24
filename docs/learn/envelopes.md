# Envelopes

What an envelope's stages are, why delay and hold exist, why each stage keeps its time from any start level, and why a looping envelope is a shaped LFO that follows a gate. For musicians who shape notes, and for developers who change the Envelope.

- **Kind:** explainer.
- **Used by:** [Envelope specification](../design/envelope.md).
- **Related:** [Triggers and gates](triggers-and-gates.md), which explains the gate an envelope follows.
- **Code:** `kudelma_dsp::envelope`, `crates/kudelma-modules/src/env.rs`.

## What an envelope is

A note does not switch on and off. A plucked string is loudest at once and dies away; a bowed string swells in, holds while the bow moves, and fades when it stops. An **envelope** is a level from 0 to 1 that draws that shape over time. Patch it into an amplifier's level and it shapes loudness; patch it into a filter's cutoff and it shapes brightness.

A **gate** starts it. While a key is held, the gate is high; when the key is let go, the gate goes low. The envelope turns those two moments into a shape.

## The stages

The classic envelope has four stages, ADSR:

- **Attack:** the rise from where it is to 1, when the gate goes high.
- **Decay:** the fall from 1 to the sustain level.
- **Sustain:** a level, not a time. The envelope stays there while the gate is high.
- **Release:** the fall to 0, when the gate goes low.

Two more stages make it six. The SoundFont standard for sample players names all six in this order: delay, attack, hold, decay, sustain, release.

- **Delay** is a wait between the gate rising and the attack. Two envelopes on two layers of one sound, one with a delay, make the second layer swell in after the first: a pad that blooms, or a strummed chord where each string starts a little later.
- **Hold** keeps the level at 1 for a time after the attack, before the decay. A drum hit or a brass stab stays at full level for a moment, so it punches before it falls.

Not every sound needs all six. **AD** is a one-shot: it rises and falls once, whatever the gate does next, so a trigger, a gate one sample long, plays it all. **AR** rises while the gate is high, stays at 1, and falls when it goes low: an organ key, or a sound that fades in and out with the gate. AHD is AD with a hold, and the full six-stage envelope is ADSR with a delay and a hold.

## Why a stage keeps its time from any level

A new note can arrive before the last one has died away: a retrigger. The envelope is then somewhere in the middle, at 0.4 in its release, say.

The obvious answer is to start the attack from 0. That jumps from 0.4 to 0 in one sample, and a jump in a level is a click you can hear.

So the attack starts from where the level is, and rises to 1. That raises a second question: how long does it take? If the attack were a *rate*, "rise by 1 in 10 ms", a rise from 0.4 would take only 6 ms, and the attack knob would mean something different on every note. In Kudelma each stage takes its set time from any start level. The attack from 0.4 takes the full 10 ms, and the knob always means what it says.

The same idea runs through the rest:

- A delay that starts during a decay or a release lets it go on falling, instead of freezing it in mid-air, and the attack starts from wherever it has fallen to.
- A change of mode while the envelope plays starts the stage again from the present level, towards the new end, so the level never jumps.

## A looping envelope is a shaped LFO

With **loop** on, the end of the decay starts the attack again, for as long as the gate is high. The envelope keeps cycling: from 0 to 1 and back in AD, or between the sustain level and 1 in ADSR.

That is an LFO, a low-frequency oscillator, but with two differences that make it useful:

- **It follows a gate.** It starts when a key goes down, in step with the note, and stops when the key comes up. An LFO runs all the time and lands wherever it happens to be.
- **Its shape is set by stage times.** A short attack and a long decay give a sawtooth that falls; a long attack and a short decay one that rises; a hold gives it a flat top. The curve bends each side.

So a looping envelope gives a tremolo or a filter wobble that begins with each note, at a shape the attack and decay knobs draw.

## In Kudelma

- The Envelope has three modes, ADSR, AD, and AR, with a delay, a hold, a loop, and one curve that bends every timed stage ([Envelope specification](../design/envelope.md)).
- Delay and hold are counted in whole samples, and a time of 0 takes none, so an envelope with neither sounds exactly as it did before they existed.
- A delay that starts while the level is falling, in a decay or a release, lets the fall go on, so a retrigger never freezes the level in mid-air.
- Below 0, the curve is the mirror of the shape above 0, a slow start whose slope stays finite at the end, so no stage ends with a jump, and a loop repeats no click.
- An Envelope used as a voice's envelope fills the Envelope role: its attack and release are what a voice needs.

## Further reading

- E-mu Systems, *SoundFont Technical Specification*, version 2.04, 2006, section 9.1.7, Envelope Generators: the six stages in order.
