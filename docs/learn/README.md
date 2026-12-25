# Learn

Explainers: the theory behind how Kudelma works. Each one teaches an idea from modular sound design, such as phase or triggers, and shows how Kudelma uses it.

Kudelma is also a way to learn modular sound design, for musicians and for the people who build it ([product principle 11](../product/vision.md#product-principles)). A specification says *what* a feature does. An explainer says *why it has to work that way*: what the signal really is, why the obvious approach fails, and how Eurorack, VCV Rack, and Bitwig Grid handle the same problem.

## Index

| Explainer | Teaches |
|---|---|
| [Chorus and flanging](chorus-and-flanging.md) | Why a delay whose time moves bends the pitch, why a short swept delay mixed with the dry sound flanges and a longer one choruses, and what through-zero means. |
| [Phase and cycles](phase-and-cycles.md) | What a phase is, how to find the end of a cycle, crossings and turnarounds. |
| [Automation over song time](automation-over-song-time.md) | Why a curve over a whole piece follows the song's position and not a phase, why a lane holds its value before and after its points, and why each lane is an output. |
| [Stereo cables](stereo-cables.md) | Why stereo is inferred and not on every cable, why most modules run as copies, and how each signal type is downmixed to mono. |
| [Output safety](output-safety.md) | Why DC harms speakers, why a hard clip is not enough, what a limiter's lookahead costs, and why audio fades in. |
| [Hot patching](hot-patching.md) | Why a new cable into a running patch can click, what state must carry over, and why a crossfade does not hide a cold start. |
| [Endless pitch](endless-pitch.md) | Why a tone made of octaves under a fixed window seems to rise forever, and why the window must be fixed. |
| [Stutter and tape stop](stutter-and-tape-stop.md) | How a stutter loops what just happened, why its seams need a splice that sums to 1, and how a tape stop is a read whose speed falls. |
| [Plucked strings](plucked-strings.md) | How a loop one period long turns a burst of noise into a string, why higher notes die sooner, how the pick point and a harder pluck change the tone, and why a guitar's body can come before its string. |
| [How struck things ring](how-struck-things-ring.md) | What a mode is, why the ratios of a few sines tell a bar from a bell from a skin, how the place and the mallet choose among them, and how many small hits make a maraca. |
| [How a bow sticks and slips](how-a-bow-sticks-and-slips.md) | Why a steady bow makes a string swing, why the string and not the bow keeps time, what too much weight does, and why a bow's end shapes music. |
| [Feedback loops and the unit delay](feedback-loops.md) | Why a loop needs a one-sample delay, why loops run one sample at a time, and where the compiler puts the delay. |
| [Reading a patch by ear](reading-a-patch-by-ear.md) | Why a screen reader needs an overview before details, why the outline lists modules in signal-flow order, and why it handles its own keys. |
| [Phase modulation and FM](phase-modulation.md) | Why phase modulation keeps the pitch and exponential FM detunes, what the index means in cycles and radians, where the sidebands go, and where the sound starts to alias. |
| [Why feedback FM turns to noise](feedback-fm.md) | Why pitch feedback swings by octaves, why the loop turns chaotic, how aliasing adds noise, and why phase feedback is tamer. |
| [Triggers and gates](triggers-and-gates.md) | Why a trigger is one sample, why inputs count rising edges, and why a 1 ms pulse was rejected. |
| [Envelopes](envelopes.md) | What the six stages are, why delay and hold exist, why each stage keeps its time from any level, and why a looping envelope is a shaped LFO. |
| [Pitch at 0.1 per octave](pitch.md) | How pitch relates to 1 V per octave, why 20 octaves fit in -1 to 1, and how to convert to Hz and MIDI notes. |
| [Equal divisions and just intonation](equal-divisions-and-just-intonation.md) | What a tuning is, how cents measure an interval, why 12 equal steps are a compromise, and why 19 or 31 equal steps still sound in key. |
| [Block-size invariance](block-size-invariance.md) | Why a module must sound the same at any block size, what breaks it, and how the harness checks it. |
| [Hardware controls and decibel faders](hardware-controls.md) | Why a mapped knob jumps and how pickup stops it, why an endless encoder sends steps and has three encodings, why a level control has a floor, and why a time that reaches 0 has one too. |
| [Real-time safety](real-time-safety.md) | Why the audio thread must not allocate, lock, or wait, and how Kudelma keeps to that. |
| [Modulation without cables](modulation-without-cables.md) | Why depth is a share of the knob, how polarity remaps a source, the stored-value trap, and why assignments are delayed before cables. |
| [Stopping a stream without a click](stopping-a-stream.md) | Why the engine fades out, why the host waits for silent buffers, and why a new sample rate paused a stream on macOS. |
| [How a dynamics processor hears a level](dynamics-detection.md) | Peak and RMS, why the curve is in decibels, why smoothing goes after it, why a gate needs two thresholds, how to compare levels fairly, and why a limiter's ceiling is not a safety feature. |
| [How a ladder filter sings](ladder-filter.md) | Why inverted feedback through stages makes a peak, why four stages sing at the cutoff and two never do, how a loop runs with no unit delay, and how to change the slope without a burst. |
| [Delays and interpolation](delays-and-interpolation.md) | How a circular buffer works, why linear interpolation dulls sweeps and loops, why the all-pass needs two samples of delay, and how to tune a loop. |
| [Echoes and reverberation](echoes-and-reverberation.md) | How a delay that feeds itself becomes an echo, why the loop needs a limit, how ping-pong crosses the sides, how an effect is mixed at equal power, how many delays feeding each other become a reverb, what a decay time means, and why high sounds fade inside the loop. |
| [Filters near half the sample rate](filters-near-half-the-sample-rate.md) | Why a digital bell gets narrower near the top of the range, why a filter's curve depends on the sample rate, and what can fix it. |
| [Formants: why a vowel keeps its colour](formants.md) | How a voice is a source and a filter, why a vowel stays the same on every note, the formants of real vowels, and why Formant uses evenly spaced bells. |
| [Poles, zeros, and the biquad](poles-and-zeros.md) | What the five numbers of a biquad do, where poles and zeros come from, why some settings blow up and how the stability triangle stops that, and why the same numbers give another filter at another sample rate. |
| [Licences for shared patches](patch-licences.md) | What a licence on a patch says, why two questions pick a Creative Commons licence, how SPDX expressions combine, and why the licence filters treat unknown terms as no. |
| [Polymeter](polymeter.md) | Why loops of different lengths make a pattern that keeps changing, when they meet again, and how a rate per loop changes that. |
| [Euclidean rhythms](euclidean-rhythms.md) | How to spread hits evenly with one line of arithmetic, why so many traditional rhythms come out of it, and why a clocked pattern waits for its first clock. |
| [Cellular automata](cellular-automata.md) | How a row of steps grows the next row from its neighbours, why one number from 0 to 255 names every rule, and why some rules give order and others look random. |
| [Markov chains](markov-chains.md) | How a table of what followed what plays a line that sounds like the one it learned from but never quite repeats, and why counting moves fills the table. |
| [Why a triggered scope holds still](triggered-scope.md) | How the trigger anchors a wave, why sample points slide along it, and why the line reaches past both edges. |
| [Reading an XY scope](reading-an-xy-scope.md) | What one signal against another shows, why a circle means a quarter cycle, what stereo width looks like, and why samples must be paired. |
| [Reading a spectrum](reading-a-spectrum.md) | What an FFT gives, why a window is needed, why low columns hold no bin, and why the line falls slowly. |
| [Repeatable randomness](repeatable-randomness.md) | Why a random part plays the same after a reload, why a small seed needs mixing, why each lane has its own stream, and why a walk bounces. |
| [Chaos and sensitivity](chaos-and-sensitivity.md) | Why some simple systems never repeat, why a tiny change grows, and how chaotic modules still sound the same on every machine. |
| [Coupled oscillators](coupled-oscillators.md) | How separate rhythms fall into step when each nudges the others, and how to hear it with Coupled Phases. |
| [Voices and polyphony](voices-and-polyphony.md) | What a voice is, why a bundle's width is inferred from the source, why a polysynth steals and which voice it takes, why a stolen note is one sample late, why a chord change keeps its shared notes, how notes from a sequencer reach many voices, and why there is no event cable. |
| [Unison: copies, spread, and why a stack sums at 1/√N](unison.md) | Why identical copies add 6 dB and different ones 3 dB, why a stack scales by 1/√N and a layer does not, why spread is a share of the knob built from modulation, the constant-power pan law, and how a select's fade turns back without a click. |
| [Flattening](flattening.md) | How a sub-patch becomes plain modules before the engine sees it, why a box that runs a box was rejected, and why flat ids come from a table keyed by path. |
| [Normals: what an input reads when nothing is patched](normals.md) | Why every input reads its port default with no cable, why a module must not make its own, which inputs switch instead, and why an empty filter or effect slot passes its input through. |
| [Abstraction: roles, slots, and swapping](abstraction.md) | Why a swap needs a written contract, why role parameters have kinds and may be optional, why a sound source takes a phase, why a swap crossfades with equal power over 10 ms, when a linear fade fits better, and why the fade is an ordinary module. |
| [How the UI layer works](how-the-ui-layer-works.md) | Why one loop calls the app once per message, why effects are values, why nothing reads the clock, how a panel knows to rebuild, how the canvas fits in as a custom element, how focus moves, and why a screen reader hears a meter at most four times a second. |
| [Colour roles and colour vision](colour-roles-and-colour-vision.md) | Why colour belongs to signals and state, how contrast and ΔE are measured, how colour vision is simulated, and why every colour has a second cue that is not colour. |
| [Reading a module face](reading-a-module-face.md) | What a filter's response curve is, why its axes are logarithmic, what resonance does to it, why the curve is drawn from the module's own maths, and what the dashed curve and the pink band show. |
| [Reduced motion](reduced-motion.md) | Who it is for, why it stills motion without hiding a value, why 250 ms, why a trigger light holds, why the band is a range, why a snapshot says its age, and why the sound never changes. |
| [Audio in a patch](audio-in-patches.md) | Why audio sits in a folder beside the patch, what its 24 bits can hold, why it keeps the sample rate of its file, why a wavetable is never resampled, why a save never writes over audio, and why undo can run out of it. |
| [Wavetables](wavetables.md) | What a wavetable and its frames are, why reading one fast aliases, how levels with fewer harmonics stop it, why the top of the band dips, why the frame length must be chosen, and what to know when you make a table. |
| [Playing recorded audio](playing-recorded-audio.md) | How a reader plays a recording from a phase, why a loop on a clock changes pitch, why the seam clicks and what an equal-power crossfade does, and why a recording played faster can sound harsh. |
| [Notes and chords in a patch](notes-and-chords.md) | Why a clip is a list of notes and not small steps, why ends come before starts, how a note is held across the loop point, why no note is left on, and why a chord is a symbol. |
| [Chords and voicings](chords-and-voicings.md) | What inversion and spread do, why a chord change keeps the notes it shares with the chord before, why a stolen note stays silent, and how a Rest differs from an empty step. |
| [Chord changes, three ways](chord-changes-three-ways.md) | One goal at three levels: chords in a fixed order, chosen by chance, and chosen by a loop that remembers and slowly changes, and how to let a change wait until it cannot be heard. |
| [How FLAC works](how-flac-works.md) | How a sound takes less space and comes back exactly, what a predictor, a residual, and a Rice code are, why noise does not shrink and silence does, and why a file from a stranger needs so many checks. |
| [Distortion and aliasing](distortion-and-aliasing.md) | Why a curve adds harmonics, why symmetry decides odd or even, why harmonics above half the sample rate fold back, how the antiderivative method cuts it, why oversampling waits, and how a Chebyshev curve picks one harmonic. |
| [Ring and amplitude modulation](ring-modulation.md) | Why multiplying two sines gives their sum and difference, why ring modulation removes the input's pitch and amplitude modulation keeps it, and why a slow modulator is tremolo and a fast one metallic. |
| [Phasing and flanging](phasing-and-flanging.md) | Why a sound plus a shifted copy has notches, why a phaser's notches are uneven and a flanger's even, how many notches a chain of all-pass stages makes, and what feedback does. |
| [Hard sync](hard-sync.md) | Why restarting one oscillator from another keeps the master's pitch, why the restart must fall between samples, and why a synced wave is made faster, filtered, and plays two samples late. |

## Reading for module authors

Free books and papers to design a module from. The clean-room rule ([ADR-0018](../adr/0018-clean-room-module-development.md)) says not to read other audio projects' source code, so this list says what to read instead. Every link was opened on 2026-12-03. For what our own code is built on, see [algorithms and sources](../design/dsp-algorithms.md#algorithms-and-sources).

| Read | When you are building |
|---|---|
| J. O. Smith, [Mathematics of the Discrete Fourier Transform](https://ccrma.stanford.edu/~jos/mdft/), 2nd ed., 2007 | Anything with a spectrum. Start here for sines, decibels, and complex numbers. |
| J. O. Smith, [Introduction to Digital Filters](https://ccrma.stanford.edu/~jos/filters/), 2007 | A filter, when you want to know where its response comes from. |
| J. O. Smith, [Physical Audio Signal Processing](https://ccrma.stanford.edu/~jos/pasp/), 2010 | A delay, a reverb, a string, or a room. |
| J. O. Smith, [Spectral Audio Signal Processing](https://ccrma.stanford.edu/~jos/sasp/), 2011 | A spectrum display, a window, or noise. |
| S. W. Smith, [The Scientist and Engineer's Guide to Digital Signal Processing](https://www.dspguide.com/) | A first look at any DSP idea, with little maths. |
| V. Zavalishin, [The Art of VA Filter Design](https://www.discodsp.net/VAFilterDesign_2.1.2.pdf), revision 2.1.2, 2020 | A filter whose cutoff moves at audio rate. |
| [Audio EQ Cookbook](https://www.w3.org/TR/audio-eq-cookbook/), W3C Working Group Note, 2021 | An equaliser section. |
| [DAFx paper archive](https://www.dafx.de/paper-archive/) | An effect or an oscillator. Papers from the digital audio effects conference, free to read. |
| G. Marsaglia, [Xorshift RNGs](https://doi.org/10.18637/jss.v008.i14), 2003 | A source of random values. |
| G. Toussaint, [The Euclidean Algorithm Generates Traditional Musical Rhythms](https://archive.bridgesmathart.org/2005/bridges2005-47.html), 2005 | A rhythm or a pattern. |
| D. Benson, [Music: A Mathematical Offering](https://homepages.abdn.ac.uk/d.j.benson/pages/html/maths-music.html), 2006, chapters 4 to 6 | A scale, a tuning, or a pitch quantiser. |
| [The `.scl` tuning file format](https://www.huygens-fokker.org/scala/scl_format.html) | Anything that reads or writes a tuning file. |

A module whose maths is your own needs no book. Say "our own derivation", and show the steps in a few lines.

## Writing one

- **When:** a feature rests on an idea that a newcomer to modular would not know, or an edge case took real thought to settle. If you had to explain it in a review or a chat, it belongs here.
- **Start from the signal.** Show real sample values, a table, or a small example patch. Readers learn from cases, not from rules alone.
- **Show the wrong turns.** Say which obvious approach fails, and why. That is what stops the next person from "fixing" the code back.
- **Compare with other systems.** Name how Eurorack, VCV Rack, or Bitwig Grid does it, where that helps.
- **Link both ways.** Link the spec, ADR, and code from the explainer, and link the explainer from them.
- **Keep it true.** An explainer is living. Update it in the same change as the behaviour it explains.
- **Keep decisions out.** The options and the choice go in an ADR, and the exact rules go in a spec. The explainer teaches the idea behind them.
