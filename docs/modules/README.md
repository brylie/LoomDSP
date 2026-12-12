# Module help pages

<!-- Generated from the module's descriptor by `loom modules --markdown`. Edit the descriptor, not this part. -->

One page for each built-in module and slot role, made from its descriptor. After you change a descriptor, run `mise run help-pages` and commit the pages. Longer notes and example patches go below the marker line at the end of a page. See the [help pages specification](../design/help-pages.md).

## Sources

| Module | ID | Description |
|---|---|---|
| [Noise](loom.osc.noise.md) | `loom.osc.noise` | White, pink, or brown noise. The same Seed value repeats the same noise sequence. |
| [Pulse](loom.osc.pulse.md) | `loom.osc.pulse` | A pulse wave at the pitch, with a set width and smoothed edges for clean high notes. A Phase module on the Phase input drives it with a cable, and Phase mod moves where the wave is read. |
| [Saw](loom.osc.saw.md) | `loom.osc.saw` | A sawtooth wave at the pitch, with every harmonic and smoothed edges for clean high notes. A Phase module on the Phase input drives it with a cable, and Phase mod moves where the wave is read. |
| [Sine](loom.osc.sine.md) | `loom.osc.sine` | A sine wave at the pitch. A Phase module on the Phase input drives it with a cable, and Phase mod moves where the wave is read. |
| [Triangle](loom.osc.triangle.md) | `loom.osc.triangle` | A triangle wave at the pitch, with few harmonics and smoothed corners for clean high notes. A Phase module on the Phase input drives it with a cable, and Phase mod moves where the wave is read. |

## Filters and effects

| Module | ID | Description |
|---|---|---|
| [All-Pass](loom.filter.all-pass.md) | `loom.filter.all-pass` | A delay-based filter that passes every frequency at the same level but smears their timing. Chains of them build reverbs and diffusers. |
| [All-Pass Stage](loom.filter.all-pass-stage.md) | `loom.filter.all-pass-stage` | Passes every frequency at the same level and shifts their phase around a chosen frequency, which pitch can move. Chain several and mix with the dry signal for a phaser. |
| [Biquad](loom.filter.biquad.md) | `loom.filter.biquad` | A general two-pole, two-zero filter set by its five coefficients, for filters you design yourself or read from a book. |
| [Bit Reducer](loom.distort.reducer.md) | `loom.distort.reducer` | Lowers the bit depth and the sample rate for digital grit, like a bit crusher. |
| [Comb Filter](loom.filter.comb.md) | `loom.filter.comb` | A short tuned delay that boosts or cuts a series of harmonics; with feedback near 100% it rings like a string. The frequency input adds pitch: each +0.1 raises it one octave. |
| [Crossover](loom.filter.crossover.md) | `loom.filter.crossover` | Splits a signal into two or three frequency bands that sum to a flat level. |
| [Delay](loom.fx.delay.md) | `loom.fx.delay` | Echoes a sound in time with the music or in seconds, clean, like a tape, smeared into a wash, dark and rough like a chain of storage cells, backward, or moved in pitch, and bounces the repeats between the sides. |
| [Delay Line](loom.fx.delay-line.md) | `loom.fx.delay-line` | Plays its input back after a set time, for echoes, chorus, and feedback. The time input adds seconds to the time knob. |
| [Drive](loom.distort.drive.md) | `loom.distort.drive` | Six kinds of drive, from gentle saturation to fuzz: pick a Mode, then set how hard to push it. |
| [Dynamics](loom.fx.dynamics.md) | `loom.fx.dynamics` | Compresses, limits, expands, gates, or ducks a signal, with a sidechain that can come from another signal. |
| [EQ](loom.filter.eq.md) | `loom.filter.eq` | Shapes the balance of frequencies with two cuts, two shelves, and a mid band. |
| [Filter Bank](loom.filter.bank.md) | `loom.filter.bank` | Many band-pass filters in parallel, spaced evenly, on a harmonic series, or on the notes of the patch scale. With high resonance it rings as a bank of resonators. |
| [Hilbert Pair](loom.filter.hilbert.md) | `loom.filter.hilbert` | Splits a signal into two outputs with the same level and a phase 90 degrees apart, for frequency shifting and for an envelope that does not ripple. |
| [Ladder](loom.filter.ladder.md) | `loom.filter.ladder` | A resonant low-pass with a 12, 18, or 24 dB slope; high resonance thins the bass and, at 18 and 24 dB, sings on its own. The cutoff input adds pitch: each +0.1 raises the cutoff one octave. |
| [Low-Pass Gate](loom.filter.low-pass-gate.md) | `loom.filter.low-pass-gate` | Closes a low-pass filter and an amplifier together with one control, so a sound gets darker as it gets quieter. Strike it with a trigger for a pluck. |
| [One-Pole](loom.filter.one-pole.md) | `loom.filter.one-pole` | A gentle 6 dB per octave filter with low-pass and high-pass outputs; low cutoffs smooth control signals. The cutoff input adds pitch: each +0.1 raises the cutoff one octave. |
| [Reverb](loom.fx.reverb.md) | `loom.fx.reverb` | Places a sound in a space: a small room, a large hall, a bright, dense plate, a slowly drifting cloud, a bouncing spring, or a hall whose tail climbs in pitch. |
| [SVF](loom.filter.multimode.md) | `loom.filter.multimode` | A resonant multimode filter with low-pass, band-pass, high-pass, and notch outputs, all four running at once. The cutoff input adds pitch: each +0.1 raises the cutoff one octave. |
| [Shaper](loom.distort.shaper.md) | `loom.distort.shaper` | Bends a signal through a curve to add harmonics. |
| [Slope Filter](loom.filter.slope.md) | `loom.filter.slope` | A low-pass, high-pass, or all-pass filter with a steepness from 6 to 48 dB per octave and no resonance peak. The cutoff input adds pitch: each +0.1 raises the cutoff one octave. |
| [Subharmonic](loom.fx.subharmonic.md) | `loom.fx.subharmonic` | Follows the pitch of a single-note input and adds a sine at a half, a third, or a smaller fraction of it. |

## Modulation

| Module | ID | Description |
|---|---|---|
| [Bounce](loom.phys.bounce.md) | `loom.phys.bounce` | A ball that keeps a share of its height at each bounce. Its bounces come faster and faster until it rests. |
| [Brownian](loom.phys.brownian.md) | `loom.phys.brownian` | A particle that wanders smoothly between two walls: random pushes move it, and drag slows it. The seed makes it repeatable. |
| [Envelope](loom.mod.envelope.md) | `loom.mod.envelope` | A level from 0 to 1 that a gate starts: ADSR and AR follow the gate and AD runs once, so a trigger also starts it, with an optional delay, hold, and loop. |
| [Envelope Follower](loom.mod.envelope-follower.md) | `loom.mod.envelope-follower` | Follows how loud a sound is and gives the level out as a control signal, with a gate while it is above a threshold. |
| [Fractal Noise](loom.mod.fractal-noise.md) | `loom.mod.fractal-noise` | Smooth random curves in layers, each twice as fast and half as tall as the last. One layer drifts; several make a jagged ridge. |
| [Function Generator](loom.mod.function-generator.md) | `loom.mod.function-generator` | A rise to 1 and a fall back to its input, started by a trigger or looped, that smooths its input while nothing runs. |
| [LFO](loom.mod.lfo.md) | `loom.mod.lfo` | A slow wave. Free mode runs at a rate in Hz, synced mode follows the bar phase, and a cable in the phase input drives it in either mode. |
| [Note Values](loom.mod.note-values.md) | `loom.mod.note-values` | Reads every voice of a chord: how many keys are held, and a gate for each note name they are on. |
| [Random](loom.mod.random.md) | `loom.mod.random` | A new random value on each trigger, within a range, or a random walk. The seed makes it repeatable. |
| [Sample and Hold](loom.mod.sample-hold.md) | `loom.mod.sample-hold` | Takes the input's value on a trigger and holds it. With noise on the input, it makes stepped random values. |

## Time and rhythm

| Module | ID | Description |
|---|---|---|
| [Chance](loom.gate.chance.md) | `loom.gate.chance` | Four lanes that pass each trigger or gate to output A with a set chance, and to output B otherwise. |
| [Clock](loom.clock.clock.md) | `loom.clock.clock` | A phase, trigger, and gates at musical rates, locked to the transport's bar 1. |
| [Clock Divide](loom.clock.divide.md) | `loom.clock.divide` | With Offset 0 it fires on the first clock after the start or a reset, then once every Division clocks. Offset makes each firing later: with Division 4 and Offset 3 it fires on the 4th, 8th, and 12th clock. |
| [Clock to Phase](loom.phase.from-clock.md) | `loom.phase.from-clock` | Turns a steady clock's triggers into a phase, one cycle per trigger. Patch Phase Scale and Phase Trigger after it to multiply the clock. |
| [Counter](loom.clock.counter.md) | `loom.clock.counter` | Moves one step on each trigger and starts again after the last, and after a reset the first trigger plays step 1. The phase gives the step to Step Select, a sequencer, or any module that reads a phase. |
| [Coupled Phases](loom.phase.coupled.md) | `loom.phase.coupled` | Four phases at their own rates that pull one another forward each time one wraps. With no pull they drift apart; with more, they fall into step. |
| [Euclidean Rhythm](loom.gate.euclidean.md) | `loom.gate.euclidean` | Spreads a number of hits as evenly as possible over a number of steps, driven by a phase or a clock. A cable in the phase input drives it in either mode. |
| [Gate Shaper](loom.gate.shaper.md) | `loom.gate.shaper` | Gives each gate a set length, delays it, or both. It also fires when the gate starts and when it ends. |
| [Phase](loom.phase.generator.md) | `loom.phase.generator` | A phase generator: a ramp from 0 to 1 at a pitch, to share between oscillators or to bend. |
| [Phase Mirror](loom.phase.mirror.md) | `loom.phase.mirror` | Runs a phase forward in the first half of its cycle and backward in the second, at twice the speed. |
| [Phase Reset](loom.phase.reset.md) | `loom.phase.reset` | Restarts a phase at zero on a trigger. After that, the phase moves at the input's speed. |
| [Phase Reverse](loom.phase.reverse.md) | `loom.phase.reverse` | Runs a phase backward, at the same speed. An input of 0 stays 0, so the cycles still line up. |
| [Phase Scale](loom.phase.ratio.md) | `loom.phase.ratio` | Runs a phase at a ratio of its speed, multiply / divide, locked to the input. With no cable it follows the bar. |
| [Phase Shift](loom.phase.shift.md) | `loom.phase.shift` | Moves a phase along its cycle, at the same speed. Put it before a Phase Trigger to fire at a chosen point. |
| [Phase Split](loom.phase.split.md) | `loom.phase.split` | Divides each cycle of a phase into equal parts, and gives each part a phase of its own that runs from 0 to 1 across it. With no cable it splits the bar. |
| [Phase Trigger](loom.phase.trigger.md) | `loom.phase.trigger` | Fires a trigger each time the phase wraps, forward or backward. |
| [Phase Warp](loom.phase.warp.md) | `loom.phase.warp` | Speeds a phase up and slows it down inside its cycle. The cycles still line up. |
| [Phase Wrap and Fold](loom.phase.wrap.md) | `loom.phase.wrap` | Brings any signal into the phase range, 0 to 1. Wrap goes round the edge; fold turns back at the edges. |
| [Quantise to Clock](loom.clock.quantise.md) | `loom.clock.quantise` | Holds a trigger or a gate until the next grid point, so a launch lands on time. In Phase mode with no phase cable, the grid is the bar line, or each part of the bar set by Steps. |
| [Repeater](loom.gate.repeater.md) | `loom.gate.repeater` | Repeats a gate at a set spacing while it is high, or fires a burst of a set count from each rising edge. The first repeat fires on the edge itself. |
| [Span Phase](loom.phase.span.md) | `loom.phase.span` | A phase that runs once across a number of bars, counted from bar 1, so it has the same value at the same place in the song after any stop, jump, or reset. |
| [Start and Reset Hub](loom.clock.start-reset.md) | `loom.clock.start-reset` | Turns a run gate and a reset into start, stop, and reset triggers for many modules, and resets them all once, a set time after the patch opens. With no cables it follows the transport. |
| [Step Select](loom.gate.step-select.md) | `loom.gate.step-select` | Divides a phase into equal steps, with one gate for each. Exactly one gate is high at a time, or none while it is not enabled. |
| [Transport](loom.clock.transport.md) | `loom.clock.transport` | The patch's tempo, time signature, and play state. Every patch has exactly one. |

## Notes and pitch

| Module | ID | Description |
|---|---|---|
| [Arpeggiator](loom.note.arpeggiator.md) | `loom.note.arpeggiator` | Plays the held notes one at a time, in a pattern, at a rate. |
| [Chord](loom.note.chord.md) | `loom.note.chord` | Plays a progression of chords from its own lane, as notes on several voices. |
| [Note Filter](loom.note.filter.md) | `loom.note.filter` | Passes notes inside a pitch and velocity range on one gate, and the rest on another. |
| [Note Hold](loom.note.hold.md) | `loom.note.hold` | Sets or scales how long notes last, or keeps them sounding after the keys are released. |
| [Note Repeat](loom.note.repeat.md) | `loom.note.repeat` | Repeats notes as fading echoes, at a steady rate while held, or faster or slower each time like a bouncing ball. |
| [Note Variation](loom.note.variation.md) | `loom.note.variation` | Small random changes to each note: whether it plays, how late it starts, its velocity, and its pitch. |
| [Pitch Constant](loom.pitch.constant.md) | `loom.pitch.constant` | Outputs a fixed pitch, set in semitones from middle C. |
| [Pitch Math](loom.pitch.math.md) | `loom.pitch.math` | Moves a pitch by scale steps, octaves, semitones, or a ratio, adds a second pitch, and gives a pair spread around it. |
| [Pitch Quantiser](loom.pitch.quantise.md) | `loom.pitch.quantise` | Snaps a pitch to the nearest note of a scale, and pulses when the note changes. |
| [Scale and Tuning](loom.pitch.scale.md) | `loom.pitch.scale` | Holds the patch's tuning and up to eight scales, and switches the active scale on a trigger. Pitch modules that follow the patch scale use the new scale on the same sample. |
| [Strum](loom.note.strum.md) | `loom.note.strum` | Spreads the notes of a chord in time, from low to high or high to low. |

## Logic and math

| Module | ID | Description |
|---|---|---|
| [Add](loom.math.add.md) | `loom.math.add` | Adds two signals. To add a fixed amount, use Scale's offset or a Constant. |
| [Compare](loom.logic.compare.md) | `loom.logic.compare` | Compares signals A and B: a gate while A is above, below, equal to, or near B, or one short pulse when A crosses B, with hysteresis to stop chatter. |
| [Constant](loom.math.constant.md) | `loom.math.constant` | Outputs a constant value. Useful for pitch offsets, gates, and testing. |
| [Convert](loom.math.convert.md) | `loom.math.convert` | Converts between decibels and level, and between pitch and frequency in Hz. |
| [Divide](loom.math.divide.md) | `loom.math.divide` | Divides signal A by signal B. Outputs 0 while B is near zero. |
| [Function](loom.math.function.md) | `loom.math.function` | Applies one chosen function to A, and to B where it takes two values: power, root, exponential, logarithm, rounding, absolute value, sign, minimum, maximum, mean, sine, or cosine. |
| [Logic](loom.logic.logic.md) | `loom.logic.logic` | Combines up to four gates with And, Or, or Xor; only inputs with a cable count. Invert gives Nand, Nor, Xnor, and Not. |
| [Memory](loom.logic.memory.md) | `loom.logic.memory` | Remembers a gate, in set and reset, toggle, or data mode, where it takes A on each rising edge of B, as a D flip-flop does. In set and reset or toggle mode, reset wins a tie. |
| [Multiply](loom.math.multiply.md) | `loom.math.multiply` | Multiplies two signals, for ring modulation or to shape one signal by another. For loudness use Amplifier; to scale by a fixed amount use Scale, or set an assignment's depth. |
| [Shift Register](loom.logic.shift-register.md) | `loom.logic.shift-register` | Passes gates or values down a chain of stages on each clock, and adds the first eight into a stepped value. In a loop the last stage feeds the first, and Change sets the chance that it changes on the way round. |
| [State Machine](loom.logic.state-machine.md) | `loom.logic.state-machine` | Moves between numbered states when an event rises, by a table of moves, with one gate out per state. At first, event 1 steps through the states in turn. |
| [Subtract](loom.math.subtract.md) | `loom.math.subtract` | Subtracts signal B from signal A. |

## Level and routing

| Module | ID | Description |
|---|---|---|
| [1-Sample Delay](loom.route.one-sample-delay.md) | `loom.route.one-sample-delay` | Delays the input by one sample. Marks where a feedback loop is broken. |
| [Amplifier](loom.level.amplifier.md) | `loom.level.amplifier` | Scales a signal by a control signal, with a linear or exponential response. |
| [Clamp](loom.level.clamp.md) | `loom.level.clamp` | Limits a signal to the range between two limits. NaN becomes 0 first, so Clamp makes a signal safe. |
| [Crossfade](loom.mix.crossfade.md) | `loom.mix.crossfade` | Blends two signals. Equal power keeps the loudness of audio steady; linear is exact for control signals. |
| [Join](loom.mix.join.md) | `loom.mix.join` | Combines two signals into a stereo cable. |
| [Level Constant](loom.level.constant.md) | `loom.level.constant` | Outputs a fixed level, set in decibels. 0 dB is a factor of 1. |
| [Mixer](loom.mix.mixer.md) | `loom.mix.mixer` | Adds four signals, each with its own level and mute. For pan, use Stereo Mixer. |
| [Remap](loom.level.remap.md) | `loom.level.remap` | Maps a range of input values onto a range of output values; with the defaults it turns bipolar into unipolar. |
| [Scale](loom.level.factor-offset.md) | `loom.level.factor-offset` | Multiplies a signal by a factor and adds an offset: an attenuverter, which is a depth knob that can also flip a signal. To map one range onto another, use Remap. |
| [Selector](loom.route.selector.md) | `loom.route.selector` | Picks one of up to eight inputs: the next on a trigger, the one a value points at, or one at random. |
| [Slew](loom.level.slew.md) | `loom.level.slew` | Limits how fast a signal can rise and fall. Times are per 1.0 of change: the same speed on any signal; a larger jump takes longer. |
| [Split](loom.mix.split.md) | `loom.mix.split` | Separates a stereo cable into its two sides. |
| [Stereo Mixer](loom.mix.stereo.md) | `loom.mix.stereo` | Adds four signals into a stereo mix, each with its own level, mute, and pan, which balances a stereo input. For a mix with no pan, use Mixer. |
| [Voice Assigner](loom.voice.assign.md) | `loom.voice.assign` | Gives notes from any source to this module's own voices, with unison. |
| [Voice Merge](loom.voice.merge.md) | `loom.voice.merge` | Sums or averages voices, or follows one voice selected by its gate. |
| [Voice Split](loom.voice.split.md) | `loom.voice.split` | Takes the voices of a bundle out on separate outputs, from voice First on. For the two sides of a stereo cable, use Split. |
| [Voice Spread](loom.voice.spread.md) | `loom.voice.spread` | Gives each voice its own offset from one control. On a one-voice cable it does nothing. |

## Interface

| Module | ID | Description |
|---|---|---|
| [Audio In](loom.io.audio-in.md) | `loom.io.audio-in` | Brings a pair of channels from the selected audio input into the patch. |
| [Audio Out](loom.io.audio-out.md) | `loom.io.audio-out` | Sends a mono or stereo signal to the audio output. |
| [Button](loom.control.button.md) | `loom.control.button` | Sends a gate from a large button. Toggle keeps it on; Momentary is high only while held. |
| [Level Meter](loom.display.meter.md) | `loom.display.meter` | Shows the peak and RMS level of its input. Passes the input through unchanged. |
| [MIDI Controller](loom.io.midi-controller.md) | `loom.io.midi-controller` | Turns a MIDI controller, the pitch bend, or channel aftertouch into a signal. Controllers and aftertouch go from 0 to 1, bend from -1 to 1. |
| [MIDI Note](loom.io.midi-note.md) | `loom.io.midi-note` | Allocates MIDI notes to voices, with pitch bend, pressure, and timbre. |
| [Macro](loom.control.macro.md) | `loom.control.macro` | One knob whose value is a signal. Assign it to many parameters, so one knob shapes a whole sound. |
| [Number](loom.display.number.md) | `loom.display.number` | A readout that shows its input as a number: a value, a pitch as a note or in Hz, or a level in dB. Passes the input through unchanged. |
| [Patch Input](loom.struct.input.md) | `loom.struct.input` | An input port of a sub-patch. Inside a sub-patch, cables into the port continue from here; at the top level it outputs silence. |
| [Patch Output](loom.struct.output.md) | `loom.struct.output` | An output port of a sub-patch. Inside a sub-patch, the cable into it continues out of the port; at the top level it does nothing. |
| [Scope](loom.display.scope.md) | `loom.display.scope` | Shows its input over time. Passes the input through unchanged. |
| [Spectrum](loom.display.spectrum.md) | `loom.display.spectrum` | Shows the frequency content of its input. Passes the input through unchanged. |
| [XY Scope](loom.display.xy.md) | `loom.display.xy` | Shows one signal against another. Passes both inputs through unchanged. |

## Slot roles

| Role | ID | Description |
|---|---|---|
| [Effect](loom.role.effect.md) | `loom.role.effect` | Processes audio. |
| [Envelope](loom.role.envelope.md) | `loom.role.envelope` | Makes a level that rises when a gate goes high and falls when it goes low. |
| [Filter](loom.role.filter.md) | `loom.role.filter` | Shapes the spectrum of a signal around a cutoff frequency. |
| [Modulator](loom.role.modulator.md) | `loom.role.modulator` | Makes a moving level to modulate parameters with. |
| [Shaper](loom.role.shaper.md) | `loom.role.shaper` | Distorts a signal. |
| [Sound source](loom.role.source.md) | `loom.role.source` | Makes a sound. An oscillator plays at its pitch, or follows a phase cable, and phase mod moves where its wave is read. |
| [Voice](loom.role.voice.md) | `loom.role.voice` | Plays one note from a pitch, a gate, and a velocity. |
