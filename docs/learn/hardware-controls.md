# Hardware controls and decibel faders

A knob on a MIDI controller sends a number from 0 to 127. It sounds simple to turn that number into a parameter value, but two problems appear on stage: the knob and the screen disagree, and some knobs do not send a position at all. A third problem is on the screen: what a level control's travel should mean.

## Why a mapped knob jumps

A hardware knob stays where you left it. A patch does not know that. You load a patch with the filter cutoff low, but the knob on your controller is at the top. The first small move of that knob sends a value near 127, and the cutoff leaps from low to high. In a performance, that is a loud mistake.

**Pickup** solves it by ignoring the knob until it reaches the parameter. Turn the knob down, and nothing happens until the knob passes the cutoff's position. From there, the knob and the parameter move as one. Nothing jumps, because at the moment they join, they are in the same place.

The catch is that the player cannot see where the knob is. So while a pickup waits and its knob moves, Kudelma draws a hollow ghost mark at the knob's position. You turn the knob until the ghost reaches the value.

Three details took some thought.

- **The first move.** With no earlier position there is nothing to cross, so a pickup can only catch when the first value lands within one step of the parameter. The second value can then cross it.
- **A value the knob can never reach.** If a mapping covers only part of the travel, the parameter may sit outside that part. The knob could never cross it, and the mapping would never work. So it catches at the nearest end of its span instead.
- **Who keeps the position.** The comparison has to use the value that plays, so it happens in the engine. A module does not report its parameter back, so the engine keeps its own record of each mapped control's position.

## Why an endless encoder is different

A potentiometer has two ends, so it can send a position. An endless encoder turns forever, so it has no position to send. It sends a step instead: "up by 2", "down by 1".

Seven bits must hold both a direction and a size, and hardware makers settled on three ways of writing that:

| Encoding | Up | Down | Why it exists |
|---|---|---|---|
| Offset 64 | 65 is up 1, 66 is up 2 | 63 is down 1, 62 is down 2 | 64 means no move, so the numbers read around a centre. |
| Two's complement | 1 is up 1, 2 is up 2 | 127 is down 1, 126 is down 2 | The same way computers write negative numbers. |
| Sign bit | 1 is up 1, 2 is up 2 | 65 is down 1, 66 is down 2 | The top bit says "down", and the rest is the size. |

The same byte means opposite things: 65 is up in Offset 64 and down in Sign bit, so the mode has to be chosen for each encoder.

A step also breaks something that was true before. With a position, you can work out the value again from the byte at any time. With a step, you cannot: a step applied twice moves twice as far. So the engine reports the exact value it set, and nothing else works it out again.

There is one more trap. On a whole-number parameter, a small step rounds back to the same number, so if each step started from the rounded value, an encoder would never move it. The engine keeps the unrounded position, so small steps add up.

## Why a level control is in decibels

Hearing follows ratios. Doubling a gain sounds like the same change at any level, so a level control should give equal changes for equal travel in ratio, which is what decibels measure. A linear fader puts most of the useful range in a small part of its travel.

A decibel scale has a problem at the bottom: silence is a gain of 0, and 0 is minus infinity in decibels. No straight line reaches it. So a decibel control picks a **floor**, here −60 dB. The bottom of the travel is exactly silence, and the very next position is the floor. Below −60 dB the step to silence is too small to matter.

Kudelma's mapping is one straight line in dB from the floor to the top. On a Mixer level from 0 to 2, that puts 0 dB at about 91% of the travel, and one MIDI step is about 0.52 dB. Many hardware faders put 0 dB lower and bend the scale, so more of the travel sits near unity. We kept the straight line because it is easy to read and to explain, and we may revisit it.

The stored value stays a linear gain. A module still multiplies by it, and a saved patch keeps its numbers. Only how the control turns and reads changes.

Modulation does work in position, so it does change: a modulated level now swings evenly in dB, not in gain. That is the better behaviour, and it is the one case where a new mapping changes how a saved patch sounds.

## Why a short time has a floor too

Times are heard as ratios too: 5 ms against 10 ms is as big a change as 50 ms against 100 ms. So a time knob, like an attack, is logarithmic, and equal travel gives equal ratios. But some times must reach 0: a fade, a glide, or a pre-delay of 0 means "none", and it is a common setting. A logarithmic knob cannot reach 0, and a linear one gives the short times almost none of its travel: on a 0 to 1 s knob, 1 to 30 ms is the first 3%.

The time mapping solves it as the decibel mapping does. The bottom of the travel is exactly 0, and the very next position is a **floor** of 1 ms. Above it the knob is logarithmic up to its top. On a 0 to 0.5 s Smoothing knob, 10 ms then sits at about 37% of the travel.

A time between 0 and 1 ms has no place on such a knob, so it becomes 0, where a gain below the decibel floor keeps its value. A knob at 0 that read "0.5 ms", or played it, would say one thing and do another. Below 1 ms a fade or a glide is a click anyway.

One arrow key step up from 0 gives about 1.1 ms. With Shift the steps are 10 times finer, so the first few above 0 all read "1.0 ms": they are 1.006, 1.013, and so on, and the text shows one decimal. That is expected.

Modulation works in position, so a modulated time sweeps evenly in ratio, not in seconds. Type 5 ms, not 5: a plain number is in seconds. The Envelope's Delay and Hold keep a range switch instead ([envelope](../design/envelope.md)).

## Where this lives

- Specification: [MIDI learn: Mapping modes](../design/midi-learn.md#mapping-modes-fr-midi-09), [Modulation: Parameter mapping](../design/modulation.md#parameter-mapping).
- Code: `ControlState` in `crates/kudelma-core/src/midi_map.rs`, and `ParamMapping::Decibels` and `ParamMapping::Time` in `crates/kudelma-core/src/descriptor/param.rs`.
