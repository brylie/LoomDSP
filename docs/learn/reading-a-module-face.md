# Reading a module face

A filter's knobs say what you asked for: a cutoff of 1.2 kHz, a resonance of 0.40. They do not say what that does to the sound. A **face** draws it: the filter's response curve, the dashed curve its inputs sweep, and the handles that move it. Arithmetic modules draw a number line instead, and phase modules a ring. This explainer teaches how to read each, and why each is drawn the way it is.

The spec is [module faces](../design/module-faces.md). The code is `kudelma-canvas/src/face.rs` (drawing), `kudelma-app/src/faces.rs` (what a face shows), and each filter's `magnitude_db` in `kudelma-dsp`.

## What the curve is

Play a sine through a filter and measure how loud it comes out. Do it at every frequency, and plot the gain in decibels against the frequency. That plot is the filter's **magnitude response**, and it is the curve on the face.

- **0 dB** means the sine comes out as loud as it went in.
- **−6 dB** is half the amplitude. **−12 dB** is a quarter.
- **Above 0 dB** means the filter makes that frequency louder, as a resonant peak or an EQ boost does.

For a low-pass filter the curve is flat below the cutoff and falls above it. For a high-pass it is the mirror image. A band-pass has a hill at the cutoff, and a notch has a dip.

## Why the axes are bent

**The frequency axis is logarithmic.** Each octave, a doubling of frequency, takes the same width: 20 Hz to 40 Hz is as wide as 10 kHz to 20 kHz. That is how we hear pitch: an octave sounds like the same step anywhere. On a straight axis, everything below 1 kHz, where most notes live, would be squeezed into the left twentieth of the face. The faint vertical lines are the octaves.

**The level axis is in decibels.** A decibel scale is logarithmic too, so a filter's slope is a straight line. A one-pole low-pass falls 6 dB for each octave above its cutoff; SVF's two-pole outputs fall 12 dB per octave; Ladder at 24 dB slope falls 24 dB per octave. On the face, those are lines of three different steepnesses, which you can compare at a glance. On a linear axis they would all look like a cliff into zero.

The filters draw from −48 to +24 dB. EQ draws ±24 dB, because its sections boost and cut by the same amounts. Where a curve leaves the graph, at the bottom or at the top, its line ends at the edge. The face draws no line along the edge, which would show a level that is not there. A curve exactly at the edge, such as an EQ shelf at its highest gain, is still on the graph, so it is drawn.

## What resonance does to the curve

Resonance feeds the filter's output back into itself. Near the cutoff the feedback adds in step with the input, so that frequency comes out louder: a peak. More resonance makes the peak taller and narrower. At high resonance a ladder filter's peak is so tall that it rings, and at the top it sings on its own ([How a ladder filter sings](ladder-filter.md)).

That is why the handle's height is resonance, not the curve's height. The handle sits at the cutoff across, and at the resonance knob's place up and down. The curve's peak and the handle meet at moderate resonance and part at high resonance, which is a reminder that the knob's value and the peak's height are different things.

## Why the curve is exact, not a sketch

Each curve is drawn from the module's own maths: `magnitude_db` in `kudelma-dsp` takes the parameters and a frequency and gives the gain the code really applies. A test plays a sine through each filter and checks that what comes out matches the curve. So the face never shows a textbook shape that the module does not have.

This matters most near the top of the range. A digital filter's response depends on the sample rate: close to half of it, a bell gets narrower and a cutoff behaves differently from its analogue model ([Filters near half the sample rate](filters-near-half-the-sample-rate.md)). A face drawn from an analogue formula would be wrong there. One drawn from the module's own maths is right, so the curve moves a little when the sample rate changes, as the sound does.

## The dashed curve: what the filter does now

A cable into the cutoff input, or a modulation assignment on the cutoff, moves the frequency the filter really uses. The solid curve stays where the knobs put it, and a second, **dashed curve** in the modulation colour shows the response at the values in use now. An LFO into the cutoff makes the dashed curve sweep, and an assignment on the resonance makes its peak grow and shrink.

The module publishes the cutoff it used as a display value, about 30 times a second. So the dashed curve shows where the cutoff goes, not every sample: a very fast modulation shows as a curve that jumps about its range. The face's description says the same in words: "Cutoff input moves the cutoff 1.2 to 1.8 kHz."

With [reduced motion](reduced-motion.md) there is no dashed curve. A pink **band** behind the solid one shows the range of the last second and the knob's frequency, as a still shape: every place the cutoff reached in that second.

## Which line is which output

SVF has four outputs. The face draws each patched output's response, all in the Audio colour, because they all carry audio. They differ by **line style**: the first output is a solid line, the second is dashes, the third is dots, and the fourth is dashes and dots. An output keeps its style whatever else is patched, so a dotted line on SVF is always the high-pass. Line style also works with no colour at all, so the face reads the same in greyscale and with any colour vision.

Under the graph is a **legend**: a short sample of each line, then its output's name. A name shows only while its curve is drawn, and always in the same place. Nothing is written in the graph itself, so no name hides a curve. The handle is on top of every curve, so you can always see the part you drag. A module with one output, such as Ladder, needs no legend.

## The number line: adding is walking

Add, Subtract, Divide, Clamp, the constants, Scale, Convert, Macro, and Phase Wrap and Fold draw a **number line**: values now, on an axis in the ports' units. Arithmetic has two pictures. A time trace shows what happens over time; a number line shows where the values are now, and that is what arithmetic is about.

- **Adding is walking.** Add starts at 0, walks A, then B, and lands on its output's dot. Subtract walks B backwards. A is a solid arrow in the signal's colour and B a dashed one in a lighter tint, so you tell them apart by the line, not by a second colour. Red is never an input on a face: red means a warning.
- **The axis** is the input's usual range, from −1 to 1 for a modulation input, widened to include 0, so you always see which side of zero a value is on. A knob with a range switch widens it to the range you chose. A value past an end stays at that end with an arrow pointing out, because a dot that slid off the face would say nothing.
- **Divide** cannot divide by zero, so it outputs 0 while B is very close to it. That zone is a billionth wide: no axis could show it, and a face never draws a zone the module does not have. So the face draws a red line at zero and counts each time B came close enough, and each time a result was too large to store. A count counts events, not samples, so a B held at 0 counts once.
- **Two rulers.** Scale and Convert map one unit onto another, so they draw the input's ruler above and the output's below, with a line from one dot to the other. Convert's output ruler is its input ruler bent by the conversion: from pitch to Hz, each octave on the pitch ruler is the same width, and the Hz ticks under it bunch up toward the left, because each octave doubles the frequency.
- **Phase Wrap and Fold** is a number line, not a ring: it acts on values outside 0 to 1, which a ring cannot show. The shaded zone is 0 to 1, where every output lands.

## The phase ring: where a cycle is

Phase, Clock, Transport, the phase modules, Phase Trigger, and Euclidean Rhythm draw a **phase ring**: a phase is a place in a cycle, from 0 to 1, so the face draws it as a clock's hand, from 0 at the top, clockwise, with an arc filled from 0 to the hand. Background: [Phase and cycles](phase-and-cycles.md).

- **One ring or two.** A module that makes a phase, as Phase or Clock does, draws one ring: the phase it makes. A module that changes a phase, as Phase Scale or Phase Shift does, draws two: the phase it reads outside, thin and light, and the phase it makes inside, thick and full violet. The two differ by width and lightness, not by a second colour.
- **Where a phase comes from.** A phase input with no cable reads the transport's bar phase, so its ring turns once a bar, and the spoken line says "input: bar phase". Clock's and Transport's phases are the transport's too, so they are never called "own phase": that is an oscillator's free phase.
- **Events on the ring.** Phase Trigger fires each time its phase wraps, so it marks the top of its ring in Gate yellow and lights the lamp in the middle when it fires. Euclidean Rhythm marks each of its steps round the ring, hits filled and rests hollow, and lights the step it is on in white, keeping a yellow centre on a hit and a dark one on a rest, so its colour is never the only way to tell.
- **Where two phases meet.** Phase Scale at 3 over 2 runs three cycles while its input runs two, so both are at 0 together every 2 input cycles: every 2 bars on the bar phase. Its spoken line says so.
- **With reduced motion,** a ring the transport drives moves once per beat, so it ticks like a clock's second hand on the beat instead of sweeping. A ring whose cycle is a beat or shorter would seem to stand still that way, so it steps every 250 ms, as every other ring does. So does every ring when a beat is shorter than 250 ms, such as at 300 BPM in 4/4: once per beat would move more often than reduced motion allows. A beat is the note value of the time signature's bottom number, so an eighth note in 6/8.

## The taps face: when a sound comes back

The Delay, the Delay Line, and the All-Pass take a **taps** face, designed in [module faces](../design/module-faces.md#the-taps-face) and built with [#951](https://github.com/brylie/Kudelma/issues/951). A bare delay line changes when a sound arrives, not which frequencies pass, so its face draws time. (The Delay effect mixes the dry sound with the delayed one, and that mix does change frequency levels: with no feedback and a 0.25 s delay at equal levels, 100 Hz adds up and 102 Hz cancels. Its face still draws time, since time is what its knobs set.) Each face draws a stem for each echo, placed at the time it comes back, and as tall as it is loud. The time axis is logarithmic, as the Time knob is, so 1 ms, 10 ms, 100 ms, and 1 s are evenly spaced.

- **The All-Pass** passes every frequency at the same level, so a response curve would be a flat line. Its face shows when its echoes arrive instead. With a positive gain, one stem comes at once, below the axis, then echoes above it that fade by the gain. With a negative gain, the first stem stands above the axis, and the echoes alternate above and below it, the first above. At a gain of 0 it is a plain delay: one stem at the time.
- **The Delay** draws its repeats: with one tap, the first stem at the time, then each later one lower by the feedback, in a dimmer colour. With taps, each repeat has a stem per tap, spread evenly across it: with 4 taps the first stem is at a quarter of the time and the last of the first repeat at the time itself. Small ticks hanging below the axis, shorter than the labelled ones, mark the beat, from a sixteenth note to a bar, so you can see where a repeat falls against the tempo. Time moves the stems along; Feedback is a handle you lift. Reverse and Shimmer change each repeat as it passes, so the face draws only the first stem and a hollow ring where the second would be.
- **In Tape mode** the Delay's face draws a loop of tape. Here the axis is linear, because on a tape distance is time: a read head 375 ms down the tape plays what was written 375 ms ago. A block at the left is the write head, and a white block at each tap is a read head. When a sound comes in, a mark is written at the write head and rides the tape to the heads; at the last head the delay writes it back, lower by the feedback, so you watch the repeats die away. When you turn Time, the heads glide to the new time as the pitch bends, and with Wobble up they swing as the tape's speed drifts. The real swing is a few milliseconds, too small to see, so it is drawn larger, and the face says "Swing not to scale".
- **Many echoes** crowd toward the right end of a log axis, so stems that would touch merge into one dashed falling line through their tops. The spoken line counts the repeats, drawn or merged, whose level from the feedback alone is above minus 60 dB. It gives that count only below 100%, and not in Reverse or Shimmer, whose repeats change as they pass.

## Reading it without the picture

The picture is one way in. The same facts are words: a screen reader reads the face's name ("SVF response curve") and then its description, the responses, the settings, and what moves the cutoff. **S** on a focused face puts the whole state in the status line, once per press, so it is spoken without talking over the music. Each handle is a slider that moves exactly as its knob does ([Reading a patch by ear](reading-a-patch-by-ear.md)).

## Prior art

Most graphic equalisers and many synthesizer filters draw a response curve over a log-frequency grid. Bitwig's EQ devices, for example, draw the summed curve with a draggable point per band. A Eurorack filter module draws nothing; its panel holds only knobs, and the player learns the response by ear. A face aims for the first while keeping the second: every handle has a knob, and every picture has words.

## Sources

- Julius O. Smith III, *Introduction to Digital Filters with Audio Applications*, CCRMA, Stanford (online book), chapters on frequency response and the bilinear transform.
- Robert Bristow-Johnson, *Cookbook formulae for audio EQ biquad filter coefficients* (the "Audio EQ Cookbook"), for the bell and shelf responses and their frequency warping.
- Udo Zölzer (ed.), *DAFX: Digital Audio Effects*, 2nd ed., Wiley, 2011, chapter 2, on filters and their magnitude responses.
