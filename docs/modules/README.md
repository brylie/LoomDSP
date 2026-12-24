# Module help pages

<!-- Generated from the module's descriptor by `kudelma modules --markdown`. Edit the descriptor, not this part. -->

One page for each built-in module and slot role, made from its descriptor. After you change a descriptor, run `mise run help-pages` and commit the pages. Longer notes and example patches go below the marker line at the end of a page. See the [help pages specification](../design/help-pages.md).

## Sources

| Module | ID | Description |
|---|---|---|
| [Additive](core.osc.additive.md) | `core.osc.additive` | A tone made of up to 64 sine partials, shaped by Slope, Balance, Stretch, and Drift. |
| [Bars](core.acoustic.bars.md) | `core.acoustic.bars` | Struck bars and plucked tines, calculated as you play: marimba, xylophone, vibraphone, glockenspiel, celesta, and kalimba. |
| [Bells](core.acoustic.bells.md) | `core.acoustic.bells` | A tubular bell and a singing bowl, calculated as you play. Their modes come in pairs that beat. |
| [Bowed String](core.acoustic.bowed-string.md) | `core.acoustic.bowed-string` | A bowed string and the body it is tied to, calculated as you play: violin, viola, cello, double bass, viola da gamba, and erhu. A moving arm plays it. |
| [Chaotic Source](core.osc.chaotic.md) | `core.osc.chaotic` | A tone at the pitch from a chaotic system: two maps, Lorenz's flow, or a wandering wave. Chaos takes it from steady, through lower octaves, into noise. |
| [Cymbal](core.acoustic.cymbal.md) | `core.acoustic.cymbal` | Thin metal plates that are struck, calculated as you play: a hi-hat that a pedal opens and closes. |
| [Drum](core.acoustic.drum.md) | `core.acoustic.drum` | A struck skin, calculated as you play: timpani, tom, bass drum, snare drum, frame drum, hand drum, and the kick drum of a drum kit. |
| [Modal Resonator](core.osc.modal.md) | `core.osc.modal` | A bank of tuned modes that rings like a string, a bar, a plate, a drum skin, or a tube when it is struck or fed a sound. |
| [Noise](core.osc.noise.md) | `core.osc.noise` | White, pink, or brown noise. The same Seed value repeats the same noise sequence. |
| [Plucked String](core.acoustic.plucked-string.md) | `core.acoustic.plucked-string` | A plucked string and the body it is tied to, calculated as you play: guitars, harp, lute, koto, and kora. |
| [Pulse](core.osc.pulse.md) | `core.osc.pulse` | A pulse wave at the pitch, with a set width and every harmonic that fits, so high notes stay clean. A Phase cable drives it, Phase mod moves where the wave is read, and Sync restarts it when another phase wraps. |
| [Saw](core.osc.saw.md) | `core.osc.saw` | A sawtooth wave at the pitch, with every harmonic that fits, so high notes stay clean. A Phase cable drives it, Phase mod moves where the wave is read, and Sync restarts it when another phase wraps. |
| [Shaker](core.acoustic.shaker.md) | `core.acoustic.shaker` | Many small hits, calculated as you play: maracas, shaker, tambourine, and sleigh bells. A moving hand plays them. |
| [Sine](core.osc.sine.md) | `core.osc.sine` | A sine wave at the pitch. A Phase module on the Phase input drives it with a cable, Phase mod moves where the wave is read, and Sync restarts it each time another phase wraps. |
| [String Section](core.acoustic.string-section.md) | `core.acoustic.string-section` | Two to twelve bowed strings that play one part, each a whole instrument with a player of its own. It costs as much as that many Bowed Strings. |
| [Swept Sine](core.osc.sweep.md) | `core.osc.sweep` | A sine whose frequency moves from Start to End over a set time, for test signals, risers, and effects. |
| [Triangle](core.osc.triangle.md) | `core.osc.triangle` | A triangle wave at the pitch, with few harmonics and smoothed corners for clean high notes. A Phase cable drives it, Phase mod moves where the wave is read, and Sync restarts it when another phase wraps. |
| [Wavetable](core.osc.wavetable.md) | `core.osc.wavetable` | Plays a wavetable from its list at the pitch, clean on high notes, with Position picking the cycle. A Phase cable drives it, Phase mod moves where it reads, and a Phase Reset restarts it. |

## Filters and effects

| Module | ID | Description |
|---|---|---|
| [All-Pass](core.filter.all-pass.md) | `core.filter.all-pass` | A delay-based filter that passes every frequency at the same level but smears their timing. Chains of them build reverbs and diffusers. |
| [All-Pass Stage](core.filter.all-pass-stage.md) | `core.filter.all-pass-stage` | Passes every frequency at the same level and shifts their phase around a chosen frequency, which pitch can move. Chain several and mix with the dry signal for a phaser. |
| [Biquad](core.filter.biquad.md) | `core.filter.biquad` | A general two-pole, two-zero filter set by its five coefficients, for filters you design yourself or read from a book. |
| [Bit Reducer](core.distort.reducer.md) | `core.distort.reducer` | Lowers the bit depth and the sample rate for digital grit, like a bit crusher. |
| [Buffer Repeat](core.fx.buffer-repeat.md) | `core.fx.buffer-repeat` | Loops a slice of the sound while its Repeat gate is high, forwards or backwards, and slows the sound to a halt while its Stop gate is high. |
| [Comb Filter](core.filter.comb.md) | `core.filter.comb` | A short tuned delay that boosts or cuts a series of harmonics; with feedback near 100% it rings like a string. The frequency input adds pitch: each +0.1 raises it one octave. |
| [Crossover](core.filter.crossover.md) | `core.filter.crossover` | Splits a signal into two or three frequency bands that sum to a flat level. |
| [Delay](core.fx.delay.md) | `core.fx.delay` | Echoes a sound in time with the music or in seconds, clean, like a tape, smeared into a wash, dark and rough like a chain of storage cells, backward, or moved in pitch, and bounces the repeats between the sides. |
| [Delay Line](core.fx.delay-line.md) | `core.fx.delay-line` | Plays its input back after a set time, for echoes, chorus, and feedback. The time input adds seconds to the time knob. |
| [Drive](core.distort.drive.md) | `core.distort.drive` | Six kinds of drive, from gentle saturation to fuzz: pick a Mode, then set how hard to push it. |
| [Dynamics](core.fx.dynamics.md) | `core.fx.dynamics` | Compresses, limits, expands, gates, or ducks a signal, with a sidechain that can come from another signal. |
| [EQ](core.filter.eq.md) | `core.filter.eq` | Shapes the balance of frequencies with two cuts, two shelves, and a mid band. |
| [Filter Bank](core.filter.bank.md) | `core.filter.bank` | Many band-pass filters in parallel, spaced evenly, on a harmonic series, or on the notes of the patch scale. With high resonance it rings as a bank of resonators. |
| [Formant](core.filter.formant.md) | `core.filter.formant` | A few resonant peaks spread evenly around a centre frequency, for the coloured, vowel-like body of a voice. The center input adds pitch: each +0.1 raises every peak one octave. |
| [Hilbert Pair](core.filter.hilbert.md) | `core.filter.hilbert` | Splits a signal into two outputs with the same level and a phase 90 degrees apart, for frequency shifting and for an envelope that does not ripple. |
| [Ladder](core.filter.ladder.md) | `core.filter.ladder` | A resonant low-pass with a 12, 18, or 24 dB slope; high resonance thins the bass and, at 18 and 24 dB, sings on its own. The cutoff input adds pitch: each +0.1 raises the cutoff one octave. |
| [Low-Pass Gate](core.filter.low-pass-gate.md) | `core.filter.low-pass-gate` | Closes a low-pass filter and an amplifier together with one control, so a sound gets darker as it gets quieter. Strike it with a trigger for a pluck. |
| [Modulated Delay](core.fx.modulated-delay.md) | `core.fx.modulated-delay` | A short delay whose time sweeps, mixed with the dry sound: chorus, ensemble, flanger, vibrato, and doubling. |
| [One-Pole](core.filter.one-pole.md) | `core.filter.one-pole` | A gentle 6 dB per octave filter with low-pass and high-pass outputs; low cutoffs smooth control signals. The cutoff input adds pitch: each +0.1 raises the cutoff one octave. |
| [Phaser](core.fx.phaser.md) | `core.fx.phaser` | Sweeps a chain of all-pass stages and mixes it with the dry sound, so notches move up and down through it. |
| [Reverb](core.fx.reverb.md) | `core.fx.reverb` | Places a sound in a space: a small room, a large hall, a bright, dense plate, a slowly drifting cloud, a bouncing spring, or a hall whose tail climbs in pitch. |
| [Ring Modulator](core.fx.ring.md) | `core.fx.ring` | Multiplies the input by a second signal, from tremolo to metallic ring tones. |
| [SVF](core.filter.multimode.md) | `core.filter.multimode` | A resonant multimode filter with low-pass, band-pass, high-pass, and notch outputs, all four running at once. The cutoff input adds pitch: each +0.1 raises the cutoff one octave. |
| [Shaper](core.distort.shaper.md) | `core.distort.shaper` | Bends a signal through a curve to add harmonics. |
| [Slope Filter](core.filter.slope.md) | `core.filter.slope` | A low-pass, high-pass, or all-pass filter with a steepness from 6 to 48 dB per octave and no resonance peak. The cutoff input adds pitch: each +0.1 raises the cutoff one octave. |
| [Subharmonic](core.fx.subharmonic.md) | `core.fx.subharmonic` | Follows the pitch of a single-note input and adds a sine at a half, a third, or a smaller fraction of it. |
| [Tape](core.fx.tape.md) | `core.fx.tape` | The colour of analogue tape: soft saturation, the wow and flutter of an unsteady motor, hiss, and dropouts. |

## Modulation

| Module | ID | Description |
|---|---|---|
| [Attractor](core.pattern.attractor.md) | `core.pattern.attractor` | A point that moves on a strange attractor, Lorenz's or Hénon's, and never repeats or leaves the shape. Chaos moves it from still, through cycles, into chaos. |
| [Bounce](core.phys.bounce.md) | `core.phys.bounce` | A ball that keeps a share of its height at each bounce. Its bounces come faster and faster until it rests. |
| [Brownian](core.phys.brownian.md) | `core.phys.brownian` | A particle that wanders smoothly between two walls: random pushes move it, and drag slows it. The seed makes it repeatable. |
| [Curve](core.mod.curve.md) | `core.mod.curve` | Plays a curve you draw, once each cycle of its phase: a drawn LFO shape, or a rise and fall over a bar. |
| [Envelope](core.mod.envelope.md) | `core.mod.envelope` | A level from 0 to 1 that a gate starts: ADSR and AR follow the gate and AD runs once, so a trigger also starts it, with an optional delay, hold, and loop. |
| [Envelope Follower](core.mod.envelope-follower.md) | `core.mod.envelope-follower` | Follows how loud a sound is and gives the level out as a control signal, with a gate while it is above a threshold. |
| [Escape-Time Fractal](core.pattern.escape-time.md) | `core.pattern.escape-time` | Moves a point over the Mandelbrot set or a Julia set and steps its orbit. Gives how many steps the orbit takes to escape, a trigger when it does, and where the orbit is. |
| [Fractal Noise](core.mod.fractal-noise.md) | `core.mod.fractal-noise` | Smooth random curves in layers, each twice as fast and half as tall as the last. One layer drifts; several make a jagged ridge. |
| [Function Generator](core.mod.function-generator.md) | `core.mod.function-generator` | A rise to 1 and a fall back to its input, started by a trigger or looped, that smooths its input while nothing runs. |
| [Iterated Map](core.pattern.iterated-map.md) | `core.pattern.iterated-map` | Applies the logistic map once per cycle of its phase and holds each new value. Chaos moves it from one settled value, through cycles of 2, 4, and 8, into chaos. |
| [LFO](core.mod.lfo.md) | `core.mod.lfo` | A slow wave: Free mode runs at a rate in Hz, Synced mode follows the bar phase, and a phase cable drives it in either mode. Its Wavetable shape reads a table from its list, with Position choosing the frame. |
| [Note Values](core.mod.note-values.md) | `core.mod.note-values` | Reads every voice of a chord: how many keys are held, and a gate for each note name they are on. |
| [Pendulum](core.phys.pendulum.md) | `core.phys.pendulum` | Two arms hinged end to end, swinging under gravity. Released low they swing almost regularly; released high they tumble and never repeat. |
| [Random](core.mod.random.md) | `core.mod.random` | A new random value on each trigger, within a range, or a random walk. The seed makes it repeatable. |
| [Sample and Hold](core.mod.sample-hold.md) | `core.mod.sample-hold` | Takes the input's value on a trigger and holds it. With noise on the input, it makes stepped random values. |
| [Segment Envelope](core.mod.segment-envelope.md) | `core.mod.segment-envelope` | A drawn envelope that a gate plays over a set length, holding at a point or looping between two while the gate is high. |
| [Slope Detector](core.mod.slope.md) | `core.mod.slope` | Says whether a signal is rising, falling, or still, with a gate for each, and how fast it moves. |
| [Voronoi Field](core.field.voronoi.md) | `core.field.voronoi` | A plane divided into cells around seed points that wander. A probe reads which cell it is in and how far it is from the edge, and fires a trigger when it crosses into another cell. |

## Time and rhythm

| Module | ID | Description |
|---|---|---|
| [Automaton](core.seq.automaton.md) | `core.seq.automaton` | Plays a row of steps as gates, and each time round grows the next row from it by a rule over each step and its two neighbours. Some rules give order, some look random, and some build moving shapes. |
| [Chance](core.gate.chance.md) | `core.gate.chance` | Passes each trigger or gate to output A with a set chance, and to output B otherwise. |
| [Clock](core.clock.clock.md) | `core.clock.clock` | A phase, trigger, and gate at a musical rate, locked to the transport's bar 1. For a gate at another rate, patch the trigger into Clock Divide, or add a second Clock: every Clock counts from the same bar 1. |
| [Clock Divide](core.clock.divide.md) | `core.clock.divide` | With Offset 0 it fires on the first clock after the start or a reset, then once every Division clocks. Offset makes each firing later: with Division 4 and Offset 3 it fires on the 4th, 8th, and 12th clock. |
| [Clock to Phase](core.phase.from-clock.md) | `core.phase.from-clock` | Turns a steady clock's triggers into a phase, one cycle per trigger. Patch Phase Scale and Phase Trigger after it to multiply the clock. |
| [Counter](core.clock.counter.md) | `core.clock.counter` | Moves one step on each trigger and starts again after the last, and after a reset the first trigger plays step 1. The phase gives the step to Step Select, a sequencer, or any module that reads a phase. |
| [Coupled Phases](core.phase.coupled.md) | `core.phase.coupled` | Four phases at their own rates that pull one another forward each time one wraps. With no pull they drift apart; with more, they fall into step. |
| [Euclidean Rhythm](core.gate.euclidean.md) | `core.gate.euclidean` | Spreads a number of hits as evenly as possible over a number of steps, driven by a phase or a clock. A cable in the phase input drives it in either mode. |
| [Gate Shaper](core.gate.shaper.md) | `core.gate.shaper` | Gives each gate a set length, delays it, or both. It also fires when the gate starts and when it ends. |
| [Markov](core.seq.markov.md) | `core.seq.markov` | Plays a line in the patch scale that moves as melodies do, each note picked from a style (Folk, Hymn, Song, or Wide) and from what you teach it. What it learns is not saved yet: reopening or Panic forgets it. |
| [Multi-Lane Sequencer](core.seq.lanes.md) | `core.seq.lanes` | Four rows of steps, each with its own length and rate, that drift against each other and line up again. |
| [Phase](core.phase.generator.md) | `core.phase.generator` | A phase generator: a ramp from 0 to 1 at a pitch, to share between oscillators or to bend. |
| [Phase Mirror](core.phase.mirror.md) | `core.phase.mirror` | Runs a phase forward in the first half of its cycle and backward in the second, at twice the speed. |
| [Phase Reset](core.phase.reset.md) | `core.phase.reset` | Restarts a phase at zero on a trigger. After that, the phase moves at the input's speed. |
| [Phase Reverse](core.phase.reverse.md) | `core.phase.reverse` | Runs a phase backward, at the same speed. An input of 0 stays 0, so the cycles still line up. |
| [Phase Scale](core.phase.ratio.md) | `core.phase.ratio` | Runs a phase at a ratio of its speed, multiply / divide, locked to the input. With no cable it follows the bar. |
| [Phase Shift](core.phase.shift.md) | `core.phase.shift` | Moves a phase along its cycle, at the same speed. Put it before a Phase Trigger to fire at a chosen point. |
| [Phase Split](core.phase.split.md) | `core.phase.split` | Divides each cycle of a phase into equal parts, and gives each part a phase of its own that runs from 0 to 1 across it. With no cable it splits the bar. |
| [Phase Trigger](core.phase.trigger.md) | `core.phase.trigger` | Fires a trigger each time the phase wraps, forward or backward. |
| [Phase Warp](core.phase.warp.md) | `core.phase.warp` | Speeds a phase up and slows it down inside its cycle. The cycles still line up. |
| [Phase Wrap and Fold](core.phase.wrap.md) | `core.phase.wrap` | Brings any signal into the phase range, 0 to 1. Wrap goes round the edge; fold turns back at the edges. |
| [Quantise to Clock](core.clock.quantise.md) | `core.clock.quantise` | Holds a trigger or a gate until the next grid point, so a launch lands on time. In Phase mode with no phase cable, the grid is the bar line, or each part of the bar set by Steps. |
| [Repeater](core.gate.repeater.md) | `core.gate.repeater` | Repeats a gate at a set spacing while it is high, or fires a burst of a set count from each rising edge. The first repeat fires on the edge itself. |
| [Span Phase](core.phase.span.md) | `core.phase.span` | A phase that runs once across a number of bars, counted from bar 1, so it has the same value at the same place in the song after any stop, jump, or reset. |
| [Start and Reset Hub](core.clock.start-reset.md) | `core.clock.start-reset` | Turns a run gate and a reset into start, stop, and reset triggers for many modules, and resets them all once, a set time after the patch opens. With no cables it follows the transport. |
| [Step Select](core.gate.step-select.md) | `core.gate.step-select` | Divides a phase into equal steps, with one gate for each. Exactly one gate is high at a time, or none while it is not enabled. |
| [Transport](core.clock.transport.md) | `core.clock.transport` | The patch's tempo, time signature, and play state. Every patch has exactly one. |

## Notes and pitch

| Module | ID | Description |
|---|---|---|
| [Arpeggiator](core.note.arpeggiator.md) | `core.note.arpeggiator` | Plays the held notes one at a time, in a pattern, at a rate. |
| [Chord](core.note.chord.md) | `core.note.chord` | Plays a progression of chords from its own lane, as notes on several voices. |
| [Note Filter](core.note.filter.md) | `core.note.filter` | Passes notes inside a pitch and velocity range on one gate, and the rest on another. |
| [Note Hold](core.note.hold.md) | `core.note.hold` | Sets or scales how long notes last, or keeps them sounding after the keys are released. |
| [Note Repeat](core.note.repeat.md) | `core.note.repeat` | Repeats notes as fading echoes, at a steady rate while held, or faster or slower each time like a bouncing ball. |
| [Note Variation](core.note.variation.md) | `core.note.variation` | Small random changes to each note: whether it plays, how late it starts, its velocity, and its pitch. |
| [Pitch Constant](core.pitch.constant.md) | `core.pitch.constant` | Outputs a fixed pitch, set in semitones from middle C. |
| [Pitch Math](core.pitch.math.md) | `core.pitch.math` | Moves a pitch by scale steps, octaves, semitones, or a ratio, adds a second pitch, and gives a pair spread around it. |
| [Pitch Quantiser](core.pitch.quantise.md) | `core.pitch.quantise` | Snaps a pitch to the nearest note of a scale, and pulses when the note changes. |
| [Scale and Tuning](core.pitch.scale.md) | `core.pitch.scale` | Holds the patch's tuning and up to eight scales, and switches the active scale on a trigger. Pitch modules that follow the patch scale use the new scale on the same sample. |
| [Strum](core.note.strum.md) | `core.note.strum` | Spreads the notes of a chord in time, from low to high or high to low. |

## Logic and math

| Module | ID | Description |
|---|---|---|
| [Add](core.math.add.md) | `core.math.add` | Adds two signals. To add a fixed amount, use Scale's offset or a Constant. |
| [Bits to Number](core.logic.from-bits.md) | `core.logic.from-bits` | Turns one gate per bit into a number from 0 to 1: the code of the high bits, divided by 2 to the power of the bits. |
| [Compare](core.logic.compare.md) | `core.logic.compare` | Compares signals A and B: a gate while A is above, below, equal to, or near B, or one short pulse when A crosses B, with hysteresis to stop chatter. |
| [Constant](core.math.constant.md) | `core.math.constant` | Outputs a constant value. Useful for pitch offsets, gates, and testing. |
| [Convert](core.math.convert.md) | `core.math.convert` | Converts between decibels and level, and between pitch and frequency in Hz. |
| [Divide](core.math.divide.md) | `core.math.divide` | Divides signal A by signal B. Outputs 0 while B is near zero. |
| [Function](core.math.function.md) | `core.math.function` | Applies one chosen function to A, and to B where it takes two values: power, root, exponential, logarithm, rounding, absolute value, sign, minimum, maximum, mean, sine, or cosine. |
| [Logic](core.logic.logic.md) | `core.logic.logic` | Combines up to four gates with And, Or, or Xor; only inputs with a cable count. Invert gives Nand, Nor, Xnor, and Not. |
| [Memory](core.logic.memory.md) | `core.logic.memory` | Remembers a gate, in set and reset, toggle, or data mode, where it takes A on each rising edge of B, as a D flip-flop does. In set and reset or toggle mode, reset wins a tie. |
| [Multiply](core.math.multiply.md) | `core.math.multiply` | Multiplies two signals, for ring modulation or to shape one signal by another. For loudness use Amplifier; to scale by a fixed amount use Scale, or set an assignment's depth. |
| [Number to Bits](core.logic.to-bits.md) | `core.logic.to-bits` | Turns a number from 0 to 1 into one gate per bit: the code is the number times 2 to the power of the bits, rounded down. |
| [Shift Register](core.logic.shift-register.md) | `core.logic.shift-register` | Passes gates or values down a chain of stages on each clock, and adds the first eight into a stepped value. In a loop the last stage feeds the first, and Change sets the chance that it changes on the way round. |
| [State Machine](core.logic.state-machine.md) | `core.logic.state-machine` | Moves between numbered states when an event rises, by a table of moves, with one gate out per state. At first, event 1 steps through the states in turn. |
| [Subtract](core.math.subtract.md) | `core.math.subtract` | Subtracts signal B from signal A. |
| [Value Stack](core.logic.value-stack.md) | `core.logic.value-stack` | Stores values on a trigger and gives them back on another, oldest first or newest first. On one frame it clears, then pops, then pushes. |

## Level and routing

| Module | ID | Description |
|---|---|---|
| [1-Sample Delay](core.route.one-sample-delay.md) | `core.route.one-sample-delay` | Delays the input by one sample. Marks where a feedback loop is broken. |
| [Amplifier](core.level.amplifier.md) | `core.level.amplifier` | Scales a signal by a control signal, with a linear or exponential response. |
| [Clamp](core.level.clamp.md) | `core.level.clamp` | Limits a signal to the range between two limits. NaN becomes 0 first, so Clamp makes a signal safe. |
| [Crossfade](core.mix.crossfade.md) | `core.mix.crossfade` | Blends two signals. Equal power keeps the loudness of audio steady; linear is exact for control signals. |
| [Distributor](core.route.distributor.md) | `core.route.distributor` | Sends one input to one of up to eight outputs: the next on a trigger, the one a value points at, or one at random. |
| [Join](core.mix.join.md) | `core.mix.join` | Combines two signals into a stereo cable. |
| [Level Constant](core.level.constant.md) | `core.level.constant` | Outputs a fixed level, set in decibels. 0 dB is a factor of 1. |
| [Matrix](core.route.matrix.md) | `core.route.matrix` | Connects four inputs to four outputs, with a level and a mute at each crossing. A trigger turns every input one output on. |
| [Mid/Side Join](core.mix.mid-side-join.md) | `core.mix.mid-side-join` | Makes a stereo cable from a mid part and a side part: left is mid plus side, right is mid minus side. |
| [Mid/Side Split](core.mix.mid-side-split.md) | `core.mix.mid-side-split` | Turns a stereo cable into its mid part, what both sides share, and its side part, how they differ. |
| [Mixer](core.mix.mixer.md) | `core.mix.mixer` | Adds four signals, each with its own level, mute, and solo. For pan, use Stereo Mixer. |
| [Mute](core.route.mute.md) | `core.route.mute` | Silences a signal while its button is on, with a fade out and a fade in so it never clicks. While a cable is in the gate, the gate decides instead. |
| [Pan](core.mix.pan.md) | `core.mix.pan` | Places a sound between left and right, keeping its loudness. A stereo cable is balanced instead. |
| [Receive](core.route.receive.md) | `core.route.receive` | Plays the input of the Send of the same name on this level of the patch, as a cable would. With no Send of its name, it outputs 0. |
| [Remap](core.level.remap.md) | `core.level.remap` | Maps a range of input values onto a range of output values; with the defaults it turns bipolar into unipolar. |
| [Scale](core.level.factor-offset.md) | `core.level.factor-offset` | Multiplies a signal by a factor and adds an offset: an attenuverter, which is a depth knob that can also flip a signal. To map one range onto another, use Remap. |
| [Selector](core.route.selector.md) | `core.route.selector` | Picks one of up to eight inputs: the next on a trigger, the one a value points at, or one at random. |
| [Send](core.route.send.md) | `core.route.send` | Passes its input, with no cable, to every Receive of the same name on this level of the patch. The name is set in the inspector. |
| [Slew](core.level.slew.md) | `core.level.slew` | Limits how fast a signal can rise and fall. Times are per 1.0 of change: the same speed on any signal; a larger jump takes longer. |
| [Split](core.mix.split.md) | `core.mix.split` | Separates a stereo cable into its two sides. |
| [Stereo Mixer](core.mix.stereo.md) | `core.mix.stereo` | Adds four signals into a stereo mix, each with its own level, mute, and pan, which balances a stereo input. For a mix with no pan, use Mixer. |
| [Voice Assigner](core.voice.assign.md) | `core.voice.assign` | Gives notes from any source to this module's own voices, with unison. |
| [Voice Merge](core.voice.merge.md) | `core.voice.merge` | Sums or averages voices, or follows one voice selected by its gate. |
| [Voice Split](core.voice.split.md) | `core.voice.split` | Takes the voices of a bundle out on separate outputs, from voice First on. For the two sides of a stereo cable, use Split. |
| [Voice Spread](core.voice.spread.md) | `core.voice.spread` | Gives each voice its own offset from one control. On a one-voice cable it does nothing. |
| [Width](core.mix.width.md) | `core.mix.width` | Makes a stereo sound narrower or wider, keeping what both sides share where it is. A mono cable passes unchanged. |

## Interface

| Module | ID | Description |
|---|---|---|
| [Audio In](core.io.audio-in.md) | `core.io.audio-in` | Brings a pair of channels from the selected audio input into the patch. |
| [Audio Out](core.io.audio-out.md) | `core.io.audio-out` | Sends a mono or stereo signal to the audio output. |
| [Button](core.control.button.md) | `core.control.button` | Sends a gate from a large button. Toggle keeps it on; Momentary is high only while held. |
| [Key State](core.io.key-state.md) | `core.io.key-state` | Reports whether one key is held on the MIDI input, whether any key is, and how many are. |
| [Keyboard](core.control.keyboard.md) | `core.control.keyboard` | A piano keyboard on the tile. Pressing keys plays notes on its own voices. |
| [Level Meter](core.display.meter.md) | `core.display.meter` | Shows the peak and RMS level of its input. Passes the input through unchanged. |
| [MIDI Controller](core.io.midi-controller.md) | `core.io.midi-controller` | Turns a MIDI controller, the pitch bend, or channel aftertouch into a signal. Controllers and aftertouch go from 0 to 1, bend from -1 to 1. |
| [MIDI Note](core.io.midi-note.md) | `core.io.midi-note` | Allocates MIDI notes to voices, with pitch bend, pressure, and timbre. |
| [Macro](core.control.macro.md) | `core.control.macro` | One knob whose value is a signal. Assign it to many parameters, so one knob shapes a whole sound. |
| [Note Monitor](core.display.note-monitor.md) | `core.display.note-monitor` | Shows the last note and the last controller the MIDI input sent, to check a setup. |
| [Number](core.display.number.md) | `core.display.number` | A readout that shows its input as a number: a value, a pitch as a note or in Hz, or a level in dB. Passes the input through unchanged. |
| [Patch Input](core.struct.input.md) | `core.struct.input` | An input port of a sub-patch. Inside a sub-patch, cables into the port continue from here; at the top level it outputs silence. |
| [Patch Output](core.struct.output.md) | `core.struct.output` | An output port of a sub-patch. Inside a sub-patch, the cable into it continues out of the port; at the top level it does nothing. |
| [Scope](core.display.scope.md) | `core.display.scope` | Shows its input over time. Passes the input through unchanged. |
| [Spectrum](core.display.spectrum.md) | `core.display.spectrum` | Shows the frequency content of its input. Passes the input through unchanged. |
| [XY Pad](core.control.xy-pad.md) | `core.control.xy-pad` | A point on a square: its X and Y, and four corner levels that blend at a steady loudness. |
| [XY Scope](core.display.xy.md) | `core.display.xy` | Shows one signal against another. Passes both inputs through unchanged. |

## Slot roles

| Role | ID | Description |
|---|---|---|
| [Effect](core.role.effect.md) | `core.role.effect` | Processes audio. |
| [Envelope](core.role.envelope.md) | `core.role.envelope` | Makes a level that rises when a gate goes high and falls when it goes low. |
| [Filter](core.role.filter.md) | `core.role.filter` | Shapes the spectrum of a signal around a cutoff frequency. |
| [Modulator](core.role.modulator.md) | `core.role.modulator` | Makes a moving level to modulate parameters with. |
| [Shaper](core.role.shaper.md) | `core.role.shaper` | Distorts a signal. |
| [Sound source](core.role.source.md) | `core.role.source` | Makes a sound. An oscillator plays at its pitch, or follows a phase cable; phase mod moves where its wave is read, and sync restarts it. |
| [Voice](core.role.voice.md) | `core.role.voice` | Plays one note from a pitch, a gate, and a velocity. |
