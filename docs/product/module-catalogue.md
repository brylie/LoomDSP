# Module Catalogue

The module catalogue lists every kind of module LoomDSP plans to have, in our own words. It is the plan for the module library: what to build, in which phase, and for which requirement. It also lists the shared **traits** that many modules use, and the **roles** that let parts of an abstraction be swapped.

Status: **Draft** (2026-10-17). Open for discussion.

- **Decision behind it:** [ADR-0017](../adr/0017-primitives-traits-and-abstractions.md) (primitives, traits, and open abstractions).
- **How it was written:** [ADR-0018](../adr/0018-clean-room-module-development.md) (clean-room development).
- **The theory the modules share:** the [theory catalogue](theory-catalogue.md), held in `loom-theory` ([ADR-0067](../adr/0067-music-theory-lives-in-loom-theory.md)).
- **Evidence it rests on:** the [prior-art survey](../research/2026-10-prior-art-survey.md), a dated snapshot of 15 other environments. The [VCV collections survey](../research/2026-11-vcv-collections-survey.md) of 2026-11-28 checked the catalogue against eleven more collections. The sentences marked "Proposed" and the entries with the status Idea come from that survey's gap list, from a check against other environments' kinds of module, and from the [living systems brainstorm](../research/2026-11-living-systems-brainstorm.md).

## How to read it

Each entry is a **module type**, not a module ID. A type says what a module does. A built module has an ID such as `loom.osc.sine`. IDs never change after the first release (AGENTS.md, hard rule 5); before it, a rename that improves the design is allowed.

- One type can be built as more than one module. For example, the Oscillator type is built today as `loom.osc.sine`, `loom.osc.saw`, `loom.osc.pulse`, and `loom.osc.triangle`. A cheap special-purpose module is often worth keeping next to a general one.
- **A built module's ID prefix is its category's slug,** from the table in [Module IDs and categories](../design/port-and-parameter-text.md#module-ids-and-categories). A job becomes a category once this catalogue holds three entries for it, so a new module finds its prefix there (ADR-0075).
- **Catalogue IDs** look like `MT-FILTER-02` (MT for "module type"). They are stable, like requirement IDs: if an entry is dropped, mark it **Withdrawn** instead of reusing the ID. Issues say "Implements MT-FILTER-02", so the link survives renames.
- **Primitive** entries are modules with one job. **Abstraction** entries are open patches made from primitives (FR-LIB-24): they work as one module, and you can open and change them.
- **Traits** are shared options, listed by name. They are defined in [Traits](#traits).
- **Phase** follows the use case the type unblocks: M1 for the subtractive tutorial (UC1), M2 for sub-patches and polyphony, M3 for panels and live play (UC2, UC3), self-arranging sets, sequencing chords and note clips (UC8, UC10), and the rest of the catalogue, M3.5 for studio processing (pitch, spectral, convolution, and dynamics), and M4 for sharing and OSC. A phase is not a design: before a module is built, its behaviour is agreed ([Ready to build](../design/README.md#ready-to-build)) and its tile is designed ([checklist](../design/visual-system.md#checklist-for-a-new-module)).
- **Req.** links to the requirement that covers the type, or says **New** when no requirement covers it yet.
- **Status** is **Built** (with its module IDs), **Built in part** (some of the described behaviour is built; the status names what is missing), **Specified** (in a design specification), **Planned**, or **Idea**. An idea is named and described but not yet designed, and nothing is promised, even though it has a phase. It becomes Planned when backlog refinement has settled its design.
- **Proposed:** a sentence that starts with "Proposed:" is a suggested addition to an entry. It is not specified and not built, and it does not change the entry's status. Backlog refinement decides whether it stays.

Why types and not modules: a plan written as module IDs would fix names and port lists before anyone designs them. A type fixes only the job, so the design stays open until its specification is written.

## Changing the catalogue

- Add or change an entry in a pull request, in the same style: a plain name and one sentence on what the module does.
- Write descriptions from first principles. Do not copy or paraphrase another product's documentation (ADR-0018).
- Before adding a type, check whether an existing type, a trait, or an abstraction already covers it. The merge rule is in [ADR-0017](../adr/0017-primitives-traits-and-abstractions.md#decision).
- When a type is built, update its status with the module IDs.

---

## Time, transport, and phase

Timing is phase-driven: a ramp from 0 to 1 sets where in a cycle a module is ([Phase and cycles](../learn/phase-and-cycles.md)).

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-CLOCK-01 | Transport | The patch's one transport: run, reset, and tempo on its panel; bar phase, beat phase, play gate, and bar and beat triggers as outputs. | | M1 | FR-LIB-27 | Built (`loom.clock.transport`) |
| MT-CLOCK-02 | Clock | A phase, trigger, and gate at musical rates, with swing, and more gate outputs, each with its own division, multiplication, and swing. | Timebase | M1 to M3 | FR-LIB-27 | Built (`loom.clock.clock`, [spec](../design/clock.md#clock-details): swing, and gates 2 to 4 at their own ratio and swing) |
| MT-CLOCK-03 | Clock divide | With Offset 0 it fires on the first trigger after the start or a reset, then every N. Offset makes each firing later: with N 4 and Offset 3 it fires on the 4th, 8th, and 12th trigger. | | M1 | FR-LIB-27 | Built (`loom.clock.divide`) |
| MT-CLOCK-04 | Quantise to clock | Holds a trigger until the next clock pulse or bar line, so launches land on time. | | M3 | New | Built (`loom.clock.quantise`, [spec](../design/clock.md#quantise-to-clock-details)) |
| MT-CLOCK-05 | Start and reset hub | Sends one start, stop, and reset to many modules, with an optional delay after a patch loads. | | M3 | New | Built (`loom.clock.start-reset`, [spec](../design/clock.md#start-and-reset-hub-details)) |
| MT-PHASE-01 | Phasor | A rising 0 to 1 ramp at a pitch. Proposed: a mode that runs a set number of cycles on a trigger and then stops. | Retrigger | M1 | FR-LIB-01 | Built (`loom.phase.generator`, rate set by pitch, [spec](../design/oscillators.md#the-phase-module)). Musical divisions are Clock's (MT-CLOCK-02), and slow rates the LFO's. The run-and-stop mode is proposed, not built |
| MT-PHASE-02 | Phase scale | Runs a phase faster or slower by a whole-number ratio, and stays locked to it. Divide counts the input's wraps from the first cycle or the last reset. With no cable it follows the bar and counts bars. | | M1 | FR-LIB-27 | Built (`loom.phase.ratio`) |
| MT-PHASE-03 | Phase trigger | Fires a trigger each time a phase wraps. | | M1 | FR-LIB-27 | Built (`loom.phase.trigger`) |
| MT-PHASE-04 | Phase reset | Restarts a phase at zero on a trigger. Proposed: a hold input that freezes the phase where it is. | | M2 | FR-LIB-01 | Built (`loom.phase.reset`); the hold input is proposed, not built |
| MT-PHASE-05 | Phase warp | Changes how a phase moves within each cycle without changing its period: offset, bend, S-curve, skew, reverse, and mirror. Proposed: repeating part of a cycle (a stutter), a small seeded change of slope each cycle to loosen the timing, and swing as a named preset. | | M2 to M3 | FR-LIB-01 | Built (`loom.phase.shift`, `loom.phase.reverse`, `loom.phase.warp`, `loom.phase.mirror`, [spec](../design/p2-modules.md#phase-warp-and-phase-mirror-mt-phase-05)); the proposed additions are not planned |
| MT-PHASE-06 | Phase split | Divides one cycle into N parts and outputs a phase for each part. | | M3 | New | Built (`loom.phase.split`, [spec](../design/clock.md#phase-split-details)) |
| MT-PHASE-08 | Phase wrap and fold | Brings any signal into the 0 to 1 phase range, by wrapping it around or by folding it back at the edges. | | M1 | FR-LIB-01 | Built (`loom.phase.wrap`) |
| MT-PHASE-07 | Span phase | A phase that covers N bars and is anchored to bar 1, so it has the same value at the same musical time after any jump. | | M3 | New | Built (`loom.phase.span`, [spec](../design/clock.md#span-phase-details)) |
| MT-PHASE-09 | Clock to phase | Turns a clock that arrives as triggers into a phase, by measuring the time between them, so it can be multiplied and divided like any phase. Proposed: a looseness setting, so it leans toward the incoming clock over several beats in place of locking at once. | | M3 | FR-LIB-27 | Built (`loom.phase.from-clock`, [spec](../design/clock.md#clock-to-phase)); the looseness setting is proposed, not built |
| MT-PHASE-10 | Coupled phases | Several phases, each at its own rate, that pull toward one another each time one of them wraps. With no coupling they drift apart; with more, they fall into step, as many natural oscillators do. Each phase has a trigger output. | Timebase, Seed | M3 | New | Built (`loom.phase.coupled`, [spec](../design/living-systems.md#coupled-phases-mt-phase-10)); the Timebase trait's synced and phase-driven modes are not built |
| MT-PHASE-11 | Seasons (abstraction) | A slow cycle that changes the depth and rate of a faster one, nested two or three deep. Made from phase modules. | | M3 | New | Idea |

## Sound sources

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-SRC-01 | Oscillator | A band-limited periodic wave with pitch, phase, and phase modulation inputs (phase modulation in place of linear FM, [ADR-0071](../adr/0071-phase-modulation-in-cycles-after-the-phase-is-chosen.md)), hard sync, and a sub output. The shape comes from the shape source trait. Can be read by an external phase, so it also works as a lookup table. | Shape source, Timebase, Retrigger, Quality | M1 to M3 | FR-LIB-02 | Built in part (`loom.osc.sine`, `loom.osc.saw`, `loom.osc.pulse`, `loom.osc.triangle`: pitch, phase, and phase modulation (`phase_mod`) inputs, tune and octave, [oscillators](../design/oscillators.md); hard sync, the sub output, and wavetable and drawn-curve shapes to come; `loom.osc.wavetable` Agreed in [wavetables](../design/wavetables.md), not built yet) |
| MT-SRC-02 | Noise | White, pink, and other noise colours. Proposed: random impulses at a set density, alone or in clusters, or from a crowd of units that each fire once, so the impulses thin out. | Seed | M1 | FR-LIB-02 | Built (`loom.osc.noise`: white, pink, and brown); impulses are proposed, not built |
| MT-SRC-03 | Additive oscillator | Builds a tone from many sine partials, with level control per partial and per group. | Quality | M3 | New | Planned |
| MT-SRC-04 | Chaotic source | Signals from chaotic systems, such as iterated maps, attractors, and stochastic waveforms, at audio rate as sound sources. The slow modulators MT-MOD-06 (Attractor) and MT-MOD-11 (Iterated map) may share their algorithms. | Seed | M3 | New | Planned |
| MT-SRC-05 | Swept sine | Sweeps a sine between two frequencies, for tests, risers, and effects. | Timebase | M3 | New | Planned |
| MT-SRC-06 | Modal resonator | A bank of tuned resonant modes that rings like a bar, plate, or membrane when excited. | Character | M3 | FR-LIB-15 | Planned |
| MT-SRC-07 | FM operator (abstraction) | An oscillator with a phase modulation input, its own envelope, and its own level, for building FM voices. | | M3 | New | Planned (the oscillators' `phase_mod` input is built, [oscillators](../design/oscillators.md#phase-modulation)) |
| MT-SRC-08 | Synth voice (abstraction) | A subtractive voice with slots for oscillators, a filter, an amplitude envelope, and a modulation envelope. Stackable for unison. | | M2 | FR-ENCAP-08 | Built (`crates/loom-app/library/Synth voice.ron`, a built-in; [sub-patches](../design/sub-patches.md#the-synth-voice-mt-src-08)) |
| MT-SRC-09 | Drum voice (abstraction) | One template for kick, snare, hat, and percussion: slots for an exciter (oscillator, noise, or sample), a shaper, a filter, and an envelope. | | M3 | New | Planned |
| MT-SRC-10 | String model (abstraction) | A plucked or bowed string from a tuned delay line, a filter, and feedback. Proposed: a tube in place of the string. | | M3 | New | Planned |
| MT-SRC-11 | Endless glissando (abstraction) | A tone that seems to rise or fall forever, from octave-spaced partials with level shaped by position. | | M3 | New | Planned |
| MT-SRC-12 | Cross-modulated pair (abstraction) | Two oscillators that sync, frequency-modulate, and ring-modulate each other. | | M3 | New | Planned |

## Samples, buffers, and loops

Sampling is built from small parts, so one set of primitives covers one-shot playback, multi-samples, slicing, and granular sound.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-SAMPLE-01 | Buffer | Holds audio in memory. It can be loaded from a file, recorded into, and shared by readers. Saved with the patch, within its sizes (FR-FILE-11). Every cable carries the same kind of signal, so a buffer can also hold a recorded control signal. | | M3 | FR-LIB-19 | Specified ([Buffer Reader](../design/buffer-reader.md)): the reader's own slot, until recording needs a module (ADR-0069) |
| MT-SAMPLE-02 | Buffer reader | Reads a buffer by phase or by position, at a pitch, with loop points and a crossfade at the loop. | Timebase, Retrigger, Quality | M3 | FR-LIB-15 | Specified ([Buffer Reader](../design/buffer-reader.md)) |
| MT-SAMPLE-03 | Buffer writer | Records a signal into a buffer, with overdub and clear, into memory allocated before recording starts. | | M3 | FR-LIB-20 | Planned |
| MT-SAMPLE-04 | Slice map | Turns a slice number into the start and end of a slice, so a reader plays one slice per trigger. | | M3 | New | Planned |
| MT-SAMPLE-05 | Zone map | Picks a buffer by pitch and velocity range, for multi-sampled instruments. | | M3 | FR-LIB-15 | Planned |
| MT-SAMPLE-06 | Grain engine | Plays many short, overlapping, windowed reads of one buffer, with control over size, position, density, spread, and pitch. Reading a buffer that is still recording gives live granulation. Its face shows the recent audio and the zone the grains read from (working name on the design canvas: Grain buffer). | Seed, Quality | M3 | FR-LIB-15 | Planned |
| MT-SAMPLE-07 | Time stretch | Changes speed and pitch of a buffer independently. | Quality | M3 | New | Planned |
| MT-SAMPLE-08 | File streamer | Streams a long audio file from disk in step with the transport, through a buffer filled on a control thread. It is the way to play audio that is too large for a patch. | | M3 | New | Planned |
| MT-SAMPLE-09 | Recorder | Captures a signal to a file while it passes through, without risk to the audio thread. | | M3 | FR-SHARE-03 | Planned |
| MT-SAMPLE-10 | Sampler (abstraction) | A playable sampler with slots for a zone or slice map, a reader or grain engine, a filter, and an envelope. | | M3 | FR-LIB-15 | Planned |

## Filters

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-FILTER-01 | State variable filter | A resonant filter with low-pass, high-pass, band-pass, and notch outputs at once. | Character | M1 | FR-LIB-03 | Built (`loom.filter.multimode`: low-pass, band-pass, high-pass, and notch outputs) |
| MT-FILTER-02 | Ladder low-pass | A resonant low-pass built from up to four stages, with a selectable slope and saturation in its feedback path. | Character, Quality | M1 to M3 | FR-LIB-03 | Built in part (`loom.filter.ladder`, [M1 modules](../design/p1-modules.md#ladder-low-pass-loomfilterladder); its Quality is oversampling, which waits for #538) |
| MT-FILTER-03 | One-pole filter | First-order low-pass and high-pass, for smoothing and gentle tone control. | | M1 | FR-LIB-03 | Built (`loom.filter.one-pole`) |
| MT-FILTER-04 | Slope filter | Low-pass, high-pass, or all-pass with a selectable steepness. Proposed: blending its stages to give further response shapes. | | M3 | FR-LIB-03 | Built (`loom.filter.slope`, [spec](../design/filters.md)) |
| MT-FILTER-05 | Comb filter | A tuned delay with feedback that boosts or cuts a harmonic series. | | M3 | FR-LIB-15 | Built (`loom.filter.comb`, [spec](../design/filters.md)) |
| MT-FILTER-06 | Low-pass gate | A filter and an amplifier closed together by one control, for plucked and percussive tones. | Character | M3 | New | Built (`loom.filter.low-pass-gate`, [spec](../design/filters.md)) |
| MT-FILTER-07 | Crossover | Splits a signal into two or three frequency bands that sum to a flat level. | | M2 | New | Built (`loom.filter.crossover`) |
| MT-FILTER-08 | Formant filter | Shapes a sound toward vowel sounds, with a morph between vowels. | | M3 | New | Planned |
| MT-FILTER-09 | Filter bank | Many band-pass filters in parallel, fixed or tuned. With high resonance it is a resonator bank. | | M3 | FR-LIB-15 | Built (`loom.filter.bank`, [spec](../design/filters.md)) |
| MT-FILTER-10 | Hilbert pair | Splits a signal into two outputs 90 degrees apart, for frequency shifting and envelope detection. | Quality | M3 | New | Built (`loom.filter.hilbert`, [spec](../design/filters.md)) |
| MT-FILTER-11 | Biquad | A general two-pole, two-zero filter set by coefficients, for building custom filters in a patch. | | M3 | New | Built (`loom.filter.biquad`, [spec](../design/filters.md)) |
| MT-FILTER-12 | All-pass stage | A first- or second-order all-pass filter tuned by pitch, for phasers and phase dispersion. | | M3 | FR-LIB-15 | Built (`loom.filter.all-pass-stage`, [spec](../design/filters.md)) |

## Shapers and distortion

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-SHAPE-01 | Shaper | Bends a signal through a transfer curve to add harmonics. Curves include soft and hard clipping, saturation, folding, rectifying, polynomial curves that pick a harmonic of a sine, and a user-drawn curve. | Character, Quality, Mix and output | M3 | FR-LIB-09 | Built in part (`loom.distort.shaper`: every curve but the user-drawn one, which waits for #281, [shapers](../design/shapers.md); oversampling, the Quality trait, waits for #538) |
| MT-SHAPE-02 | Bit and rate reducer | Lowers bit depth and sample rate on purpose, for digital grit. | Mix and output | M3 | New | Built (`loom.distort.reducer`, [shapers](../design/shapers.md#bit-reducer-mt-shape-02)) |
| MT-SHAPE-03 | Ring and amplitude modulator | Multiplies two signals, with a blend from dry through amplitude modulation to ring modulation. | | M3 | New | Planned |
| MT-SHAPE-04 | Subharmonic generator | Derives tones at whole-number fractions of the input frequency. | | M3 | New | Built (`loom.fx.subharmonic`, [spec](../design/subharmonic.md)) |

## Level, mixing, and routing

Modulation assignments already scale and offset any parameter (ADR-0014), so these modules are for shaping signals that feed several places or a switch.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-LEVEL-01 | Constant | Outputs a fixed value in a chosen unit: a plain number, decibels (as a level), or pitch. Built as one module per unit. Proposed: the sample rate as a value, for patches that work out their own coefficients. | Smoothing | M1 | FR-LIB-05 | Built (`loom.math.constant`: a plain number; `loom.level.constant`: decibels; `loom.pitch.constant`: semitones; see [M1 modules](../design/p1-modules.md#constant-family-mt-level-01)). Ratio is withdrawn from this entry; the sample rate value is proposed, not built |
| MT-LEVEL-02 | Amplifier | Scales a signal by a control signal, with linear or exponential response. | | M1 | FR-LIB-05 | Built (`loom.level.amplifier`) |
| MT-LEVEL-03 | Scale | Multiplies by a factor from -10 to +10 (a negative factor inverts) and adds an offset, or maps one range onto another, including bipolar to unipolar and back. | | M1 to M3 | FR-LIB-05 | Built (`loom.level.factor-offset` for factor and offset; `loom.level.remap`, which maps one range onto another, [M1 modules](../design/p1-modules.md#remap-loomlevelremap)) |
| MT-LEVEL-04 | Slew | Limits how fast a signal can rise or fall, with separate times for each direction. | | M1 | FR-LIB-04 | Built (`loom.level.slew`) |
| MT-LEVEL-05 | Clamp | Keeps a signal between a lower and an upper limit. | | M1 | FR-LIB-05 | Built (`loom.level.clamp`) |
| MT-MIX-01 | Mixer | Sums several inputs, with level, pan, and mute per channel. At unity gain it is a quick merge. The mono Mixer has level and mute; the Stereo Mixer adds a pan per channel, a balance for a stereo input. | | M1 to M3 | FR-LIB-05 | Built (`loom.mix.mixer`, `loom.mix.stereo`) |
| MT-MIX-02 | Crossfade | Blends two signals by a control, with an equal-power or linear law. | | M1 | FR-LIB-05 | Built (`loom.mix.crossfade`) |
| MT-MIX-03 | Stereo tool | Pans, sets width, converts between left/right and mid/side, and splits or joins channels. M1 builds join and split. Pan, width, and mid/side come later. | | M1 to M3 | FR-SIG-07 | Built in part (`loom.mix.join`, `loom.mix.split`, [stereo](../design/stereo.md); pan, width, and mid/side to come) |
| MT-MIX-04 | Channel mixer (abstraction) | A mixer whose channels each have tone controls, a pan, and sends to shared effects, with a master section. | | M3 | New | Idea |
| MT-ROUTE-01 | Selector | Picks one of N inputs. It steps to the next on a trigger, jumps to the input a control value points at, or picks at random. | Seed, Smoothing | M2 | FR-LIB-30 | Built (`loom.route.selector`) |
| MT-ROUTE-02 | Distributor | Sends one input to one of N outputs, with the same three ways to choose. | Seed | M3 | FR-LIB-30 | Planned |
| MT-ROUTE-03 | Mute | Silences a signal on a button or gate, with a short fade so it never clicks. | | M3 | New | Planned |
| MT-ROUTE-04 | Matrix | Connects N inputs to M outputs with a level and a mute at each crossing. Presets cover a plain multiple, a mutable multiple, and a router that rotates by one place on each trigger. | | M3 | New | Planned |
| MT-ROUTE-05 | Send and receive | Passes a signal by name without a cable. Needs a decision first, because hidden routing makes patches harder to read (ADR-0014 weighed the same risk). | | M3 | New | Planned |

## Voices

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-VOICE-01 | Voice merge | Turns a polyphonic signal into one signal: sum, average, last voice, lowest, or highest, with a gate for the voice it picks, or for any voice when it sums. | | M2 | FR-VOICE-03 | Built (`loom.voice.merge`) |
| MT-VOICE-02 | Voice split | Separates the voices of a polyphonic signal into outputs. Copying one signal to every voice needs no module: a mono cable feeds every voice. | | M2 | FR-VOICE-05 | Built (`loom.voice.split`) |
| MT-VOICE-03 | Voice spread | Gives each voice a different value from one control, by an even spread, a series, or a seeded random set. | Spread, Seed | M2 | FR-VOICE-05 | Built (`loom.voice.spread`) |
| MT-VOICE-04 | Voice assigner | Redistributes notes across voices, or doubles them into unison voices. | | M2 | FR-VOICE-02 | Built (`loom.voice.assign`) |

## Envelopes and modulation sources

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-ENV-01 | Envelope | Shapes a level from a gate or trigger: AD, AR, AHD, ADSR, and ADSR with delay and hold, with curve control and an optional loop. Proposed: the character trait, for plucked and slow, lagging responses. | Timebase, Character | M1 to M3 | FR-LIB-04 | Built (`loom.mod.envelope`: ADSR, AD, and AR modes with delay, hold, loop, and curve, [Envelope](../design/envelope.md)); the proposed character trait is not built and has no spec |
| MT-ENV-02 | Segment envelope | An envelope drawn as any number of points, with a hold point or a loop between two points. Uses the shared curve data. | Timebase, Retrigger | M3 | FR-LIB-12 | Planned |
| MT-ENV-03 | Function generator | A rise and a fall that can be triggered once, looped, or used to slew an input. | Timebase | M3 | New | Built (`loom.mod.function-generator`, [spec](../design/modulation-sources.md#function-generator-mt-env-03)) |
| MT-ENV-04 | Envelope follower | Outputs the loudness of an audio signal as a control signal. | Sidechain | M3 | FR-LIB-12 | Built (`loom.mod.envelope-follower`, [spec](../design/modulation-sources.md#envelope-follower-mt-env-04)) |
| MT-ENV-05 | Slope detector | Outputs whether a signal is rising, falling, or still. Proposed: also output the size of the change as a value, because patches made of small building blocks need it. | | M3 | New | Planned |
| MT-MOD-01 | LFO | A slow periodic signal, free or synced, with extra outputs at fixed phase offsets. The shape comes from the shape source trait. Proposed: a fade-in, a one-shot mode, and a random shape. | Shape source, Timebase, Retrigger, Spread | M1 to M3 | FR-LIB-04 | Built in part (`loom.mod.lfo`, [M1 modules](../design/p1-modules.md#lfo-mt-mod-01): outputs at 0, 90, 180, and 270 degrees, and a reset input in Free mode (Retrigger). Spread is met for voices by a route through Phase Shift, not for the sides of a stereo pair ([Phase and cycles](../learn/phase-and-cycles.md#restarting-and-spreading-a-cycle)). Wavetable and drawn-curve shapes to come; the Wavetable shape Agreed in [wavetables](../design/wavetables.md), not built yet); the proposed parts are not built |
| MT-MOD-02 | Curve reader | Reads the shared curve data in one of two ways: by phase (it repeats), or by value (it maps an input to an output). This one type covers drawn LFOs, section curves, velocity curves, and keytracking curves. Long curves over the song's time are Automation (MT-MOD-14); a curve that runs once over seconds is the Segment envelope (MT-ENV-02). Several lanes, each its own output; read by phase, it follows the bar when its phase input is unpatched, so a span phase gives curves many bars long. Edited in a docked editor below the canvas ([module faces](../design/module-faces.md#the-curve-modules-docked-editor)). Working name: Curve. Proposed: a seeded variation that changes the curve a little on each pass, and one-knob bend and S-curve presets for shaping a value such as velocity. | Timebase, Retrigger | M3 | FR-LIB-12, FR-LIB-16 | Planned |
| MT-MOD-03 | Note values | Turns the notes held into control signals: note count and one gate per pitch class. Keytracking: patch the pitch through Factor and Offset (`loom.level.factor-offset`), once per voice. | | M3 | FR-LIB-12 | Built (`loom.mod.note-values`, [spec](../design/modulation-sources.md#note-values-mt-mod-03)) |
| MT-MOD-04 | Vibrato (abstraction) | An LFO with a delay and a fade-in, scaled by mod wheel or pressure. | | M3 | FR-LIB-12 | Built (the built-in `Vibrato`, [spec](../design/modulation-sources.md#vibrato-mt-mod-04)) |
| MT-MOD-05 | Bounce | A falling body that keeps a fixed share of its height at each bounce. It fires a trigger on each bounce and outputs its height, so the gaps shrink by a steady ratio: a natural speeding up that settles. | Timebase, Retrigger | M3 | New | Built (`loom.phys.bounce`, [spec](../design/living-systems.md#bounce-mt-mod-05)); the Timebase trait's synced and phase-driven modes are not built |
| MT-MOD-06 | Attractor | A point that moves on a strange attractor, either a continuous system such as Lorenz's or a two-dimensional map stepped on a clock. Its coordinates are values, and a gate says which side of the shape it is on. It never repeats and never leaves the shape. Proposed: more systems, such as a single spiral that sometimes flips outward, a pair of spirals with jumps between them, and three linked amounts that cycle in turn. | Timebase | M3 | New | Planned |
| MT-MOD-07 | Pendulum | A double pendulum. Its two angles are phases and its tip position is a value. Released from low it swings almost regularly; from high it tumbles. | Timebase, Retrigger | M3 | New | Planned |
| MT-MOD-08 | Brownian | A particle that wanders smoothly: random pushes move it, and its velocity is pulled back toward rest. Its position and its velocity, signed by direction, are values. Proposed: a cooling mode that starts wild and settles, and reheats on a push. | Seed, Timebase | M3 | New | Built (`loom.phys.brownian`, [spec](../design/living-systems.md#brownian-mt-mod-08)); the cooling mode is proposed, not built, and the Timebase trait's synced and phase-driven modes are not built |
| MT-MOD-09 | Voronoi field | A probe that moves through a plane divided into cells around drifting seed points. The cell number is a stepped value, the distance to the nearest edge a smooth one, and crossing an edge fires a trigger. X and Y inputs can steer the probe. | Seed, Timebase | M3 | New | Planned |
| MT-MOD-10 | Fractal noise | Smooth random curves stacked in layers, each twice as fast and half as tall as the last. One layer drifts; several make a jagged ridge. | Seed, Timebase | M3 | New | Built (`loom.mod.fractal-noise`, [spec](../design/living-systems.md#fractal-noise-mt-mod-10)); the Timebase trait's synced and phase-driven modes are not built |
| MT-MOD-11 | Iterated map | Applies a one-line rule, such as the logistic map, once per trigger, and outputs each new value. One setting moves it from settling on one value, through cycles of 2, 4, and 8, into chaos. Proposed: a two-dimensional map, and the rule that halves an even number and triples an odd one. | | M3 | New | Planned |
| MT-MOD-12 | Escape-time fractal | Moves a point over the Mandelbrot set or a Julia set. It outputs how many steps the point's orbit takes to escape, fires a trigger when it does, and gives the orbit's position. X and Y inputs can steer the point. | | M3 | New | Planned |
| MT-MOD-13 | Tides (abstraction) | Several slow cycles whose lengths share no common multiple, summed, so the result rises and falls but never repeats. Made from LFO (MT-MOD-01). | | M3 | New | Idea |
| MT-MOD-14 | Automation | Lanes of values drawn over the song's time, in bars and beats from the transport, for a long piece such as a track for an album. Eight lanes, each with its own output and a label the player writes; more lanes are more Automation modules. Every lane of every Automation module is seen and edited together in a dock along the bottom of the window, where Add lane makes a new module when the last is full ([automation lanes](../design/automation-lanes.md), [ADR-0077](../adr/0077-a-modules-lanes-over-song-time-edited-in-a-bottom-dock.md)). Working name: Automation. | | M3.5 | FR-LIB-16, FR-LIB-31 | Specified ([automation lanes](../design/automation-lanes.md)) |

## Randomness

All random modules take a seed, so a patch sounds the same each time it loads (NFR-SND-04).

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-RAND-01 | Random | A new random value on each trigger, within a range, on two independent outputs. In walk mode each moves by small steps instead. Proposed: a pick among set values, each with its own chance, and a deal mode that gives every value once before any repeats; a walk with mostly small steps and rare long jumps; and a pool of values copied with random loss until one is left; and chance spread across a bar in stripes, likely in some places and never in others. | Seed, Smoothing | M2 | FR-LIB-12 | Built (`loom.mod.random`); the proposed modes are not built |
| MT-RAND-02 | Sample and hold | Captures the input on a trigger and holds it, or follows the input while a gate is high. | | M1 | FR-LIB-04 | Built (`loom.mod.sample-hold`) |
| MT-RAND-03 | Chance | Passes each trigger with a set probability, or sends it to output A or B by chance. Several lanes in one module. Proposed: routing any signal, such as a phase, the same way. | Seed | M2 | FR-LIB-22 | Built (`loom.gate.chance`); routing other signals is proposed, not built |
| MT-RAND-04 | The box | Two inputs. While the box is closed, the output is a blend that drifts from one input toward the other. A look trigger settles it on one of them, by the odds at that moment, and two gates say which. A linked pair settles two outputs at once, always opposite or always alike. | Seed | M3 | New | Idea |
| MT-RAND-05 | Sharp or sure | One control trades how exactly a note's pitch is fixed against how exactly its time is fixed. | | M3 | New | Idea |

## Math and logic

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-MATH-01 | Arithmetic | Adds, subtracts, multiplies, or divides two or more signals. | | M1 | FR-LIB-05 | Built (`loom.math.add`, `loom.math.subtract`, `loom.math.multiply`, `loom.math.divide`, none with a parameter: a fixed scale or offset is MT-LEVEL-03, [ADR-0072](../adr/0072-math-modules-are-single-purpose.md); Divide outputs 0 while B is within 1e-9 of zero) |
| MT-MATH-02 | Function | Applies one chosen function: power, root, exponential, logarithm, rounding, absolute value and sign, minimum, maximum, mean, or trigonometry. | | M3 | FR-LIB-05 | Built (`loom.math.function`, [spec](../design/logic-and-gate-tools.md#function-mt-math-02)) |
| MT-MATH-03 | Convert | Converts between units: linear and decibels, frequency and pitch. Proposed: between a pair of X and Y values and an angle with a distance, with the angle as a phase. | | M1 | FR-SIG-05 | Built (`loom.math.convert`: dB, level, pitch, Hz; limits are -120 to 120 dB, 0.001 Hz, and pitch 1.0); the X and Y conversion is proposed, not built |
| MT-MATH-04 | Expression | Evaluates a short typed formula on its inputs. The formula is data, parsed and checked when the patch loads, never run as code (vision, principle 7). | | M3 | New | Planned |
| MT-LOGIC-01 | Compare | Outputs a gate when one signal is above, below, or equal to another, inside a window, or on a rising or falling edge. Proposed: a soft threshold that a signal below it sometimes passes, less often the further below it is. | | M1 to M3 | FR-LIB-05 | Built (`loom.logic.compare`, with above, below, equal, window, and edge modes, [M1 modules](../design/p1-modules.md#compare-loomlogiccompare)) |
| MT-LOGIC-02 | Logic | AND, OR, NOT, XOR, and their inverses, on two or more gates. | | M1 | FR-LIB-05 | Built (`loom.logic.logic`) |
| MT-LOGIC-03 | Memory | Stores a gate state: set and reset, toggle, and data on a clock. The latch that cycles through N states is Counter (MT-LOGIC-04), with Step Select for a gate per state. | | M1 to M3 | FR-LIB-05 | Built (`loom.logic.memory`; the N-state latch is `loom.clock.counter`) |
| MT-LOGIC-04 | Counter | Counts triggers from 0 to N-1, outputs the count as a phase, and fires when it wraps. Covers countdowns and "after N times". | | M3 | FR-LIB-22 | Built (`loom.clock.counter`, [spec](../design/arrangement.md#counter-details)) |
| MT-LOGIC-05 | Step select | N gate outputs, one high at a time, chosen by a phase. | | M3 | FR-LIB-22 | Built (`loom.gate.step-select`, [spec](../design/arrangement.md#step-select-details)) |
| MT-LOGIC-06 | Shift register | Passes values or gates down a chain of stages on each clock. In a loop, the last stage feeds the first, and each bit may flip as it comes round, with a set chance: none gives a fixed loop, a little gives a loop that slowly changes. The first eight stages also give a stepped value. | Seed | M3 | New | Built (`loom.logic.shift-register`, [spec](../design/logic-and-gate-tools.md#shift-register-mt-logic-06)) |
| MT-LOGIC-07 | State machine | Moves between numbered states on triggers and conditions, with one gate out per state. Named states wait for a table kind of module data. | | M3 | FR-LIB-22 | Built (`loom.logic.state-machine`, [spec](../design/logic-and-gate-tools.md#state-machine-mt-logic-07)) |
| MT-LOGIC-08 | Value stack | Stores values and gives them back first-in-first-out or last-in-first-out. | | M3 | New | Planned |
| MT-LOGIC-09 | Binary code | Converts a number to one gate per bit, and back. | | M3 | New | Planned |
| MT-LOGIC-10 | Sorter | Sends the high values of a stream one way and the low ones another, with a limit on how long it can go on before it must forget. | | M3 | New | Idea |

## Gates and rhythm

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-GATE-01 | Gate shaper | Sets the length of a gate, delays it, or turns its start or end into a trigger. Proposed: several delayed copies on separate outputs, and a rest time after each gate during which new ones are ignored. | Timebase | M3 | New | Built (`loom.gate.shaper`, [spec](../design/p2-modules.md#gate-shaper-mt-gate-01)); the proposed parts are not built |
| MT-GATE-02 | Euclidean rhythm | Spreads N hits as evenly as possible over M steps, with rotation. | | M2 | FR-LIB-08 | Built (`loom.gate.euclidean`) |
| MT-GATE-03 | Repeater | Repeats a gate at a rate while it is high, or fires a quick burst of N triggers from one trigger. | Timebase | M3 | New | Built (`loom.gate.repeater`, [spec](../design/logic-and-gate-tools.md#repeater-mt-gate-03)) |
| MT-GATE-04 | Euclidean rings (abstraction) | Four Euclidean rhythms read from one phase, each with its own hits, steps, and rotation, so the hits that land together line up. | | M3 | New | Built (built-in `Euclidean rings`, [spec](../design/logic-and-gate-tools.md#euclidean-rings-mt-gate-04)) |

## Pitch and scale

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-PITCH-01 | Pitch math | Moves a pitch by octaves, semitones, scale steps, or a frequency ratio; adds a second pitch; and spreads a pair around the result. Proposed: keeping a pitch inside a chosen register, by moving it in octaves or by scaling. | Scale awareness | M3 | FR-LIB-13 | Built (`loom.pitch.math`, [spec](../design/note-effects.md#pitch-math-mt-pitch-01)) |
| MT-PITCH-02 | Pitch quantiser | Snaps a pitch signal to the nearest note of a scale, or of the notes being held. A slowly wandering value sampled on a clock and quantised makes a melody that stays in key. Working name on the design canvas: Quantizer. Proposed: a mode that holds a level until the input has moved far enough, then jumps, and sends a trigger whose size is the jump. | Scale awareness | M3 | FR-LIB-29 | Built (`loom.pitch.quantise`; [spec](../design/p2-modules.md#pitch-quantiser-mt-pitch-02)); the keys grid for its own scale is not built |
| MT-PITCH-03 | Scale and Tuning | Sets the patch-wide scale and tuning (equal divisions, just ratios, imported tuning files) that pitch modules follow. Can be changed live by a trigger. | | M3 | FR-LIB-29 | Built (`loom.pitch.scale`, built-in tunings; [spec](../design/scale-and-tuning.md)); the keys grid and Scala import are not built |
| MT-PITCH-04 | Pitch tracker | Estimates the pitch of incoming audio. Proposed: a rough, cheap estimate from zero crossings as a first mode. | | M3.5 | New | Planned |

## Sequencers and generators

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-SEQ-01 | Multi-lane sequencer | Steps through stored values in one or more lanes. Each lane has a type (value, gate, pitch, or curve), a length, a direction, and a read mode: by clock, by phase, or by a control value that points at a step. Steps can carry accent, chance, and repeat. The first version builds four lanes, each with its own length (polymeter), with step attributes (FR-LIB-08). Per-lane rate and direction come later in M3 (FR-LIB-14). With lanes of different lengths and rates, the face says after how many bars they line up again (working name for this form: Polymeter). Proposed: several stored patterns with a chain that steps through them, and recording steps live from notes or a button. | Timebase, Retrigger, Seed, Scale awareness | M3 | FR-LIB-08, FR-LIB-14 | Specified in part ([M2 modules](../design/p2-modules.md)) |
| MT-SEQ-02 | Parameter sequencer | Each step sets its own group of parameter values elsewhere in the patch. | Timebase | M3 | FR-LIB-12 | Planned |
| MT-SEQ-03 | Piano roll | Part of the Note cycle (MT-ARR-01), which has the same stored notes and the same tile ([#681](https://github.com/brylie/LoomDSP/issues/681)). The piano roll is that module's editor. | | M3 | New | Withdrawn |
| MT-SEQ-04 | Generator | Makes melodies or rhythms from a chosen algorithm: random notes in a scale, a random walk, a looping pattern that slowly mutates (for gates and values alone, the Shift register MT-LOGIC-06 does this), or rule systems such as L-systems. Markov chains (MT-SEQ-10) and cellular automata (MT-SEQ-09) are types of their own. | Seed, Scale awareness, Timebase | M3 | FR-LIB-28 | Planned |
| MT-SEQ-05 | Note file player | Plays a stored note file in step with the transport. | Timebase | M3.5 | New | Planned |
| MT-SEQ-06 | Style generator (abstraction) | A bass line, chord part, or drum part from a seed and a style setting, built from a generator and sequencer lanes. | Seed | M3.5 | FR-LIB-28 | Planned |
| MT-SEQ-07 | Chord sequencer (library item) | Steps through a progression of chords and plays every note of each. A step names its chord (C major, A minor 7) or a step of the patch scale (the fourth chord), with a voicing: inversion and octave spread. A library item of one Chord module (MT-NOTE-02), with a progression written. | Timebase, Scale awareness | M3 | New | Built (the `Chord sequencer` library item; [spec](../design/p2-modules.md#the-chord-sequencer-mt-seq-07)); its chords are edited with Chord's picker |
| MT-SEQ-08 | Fugue | Plays one stored phrase with several playheads. Each has its own direction (forward, backward, or back and forth), rate, and transposition, so one subject becomes a canon, read backward or at half speed. One pitch and gate output per playhead. | Timebase, Scale awareness | M3 | New | Planned |
| MT-SEQ-09 | Automaton | Grows a row of steps from the last one by a rule over each step and its two neighbours, one row per bar or clock, and plays the newest row as gates. Some rules give order, some look random, some build structures. | Seed, Timebase | M3 | New | Planned |
| MT-SEQ-10 | Markov | Picks each next note from a table of chances for what follows the current note, so a melody keeps its character but never quite repeats. | Seed, Scale awareness, Timebase | M3 | New | Planned |
| MT-SEQ-11 | Rewriting | A sequence that grows by replacing each symbol with a short string, read as notes, steps, or turns. Presets give rhythms that never repeat yet are never random, and a bar divided by removing its middle again and again. A mode splits or merges one step each bar. | | M3 | New | Idea |
| MT-SEQ-12 | Seed spiral | Each trigger places the next point, turned by the golden angle from the last. The angle is a phase and the distance a value, so a pattern spreads without bunching. | | M3 | New | Idea |
| MT-SEQ-13 | Step order | Points round a circle, each joined to a set multiple of itself. Following the lines gives a new order for the steps of any sequence. | | M3 | New | Idea |
| MT-SEQ-14 | Settling phrase | Every step of a phrase starts able to be any note. Rules for which notes may be neighbours are learned from a phrase the player gives. Each trigger settles the step with the fewest choices left, which narrows its neighbours. Steps can be pinned, and the rest fills in to fit. | | M3 | New | Idea |
| MT-SEQ-15 | Evolving melody | A set of melodies that each change a little every bar. The player keeps or skips what plays, and later melodies take after the ones kept. | Seed | M3 | New | Idea |
| MT-SEQ-16 | Letter strands | A stored string of four letters read as notes. A second voice always plays the partner letter. A copy trigger rewrites the string with rare mistakes. | Seed | M3 | New | Idea |

## Note effects

Notes travel as per-voice signals ([ADR-0038](../adr/0038-notes-travel-as-per-voice-signals.md)): a gate, a pitch, a velocity, and expression, one value per voice in a polyphonic bundle. Every type here gives notes in that form, and every one but Chord, a source, takes them too. Each allocates voices with the shared allocator ([polyphony](../design/polyphony.md#allocation)).

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-NOTE-01 | Arpeggiator | Plays held notes one at a time in a pattern. | Timebase, Seed | M3 | FR-LIB-13 | Built (`loom.note.arpeggiator`, [spec](../design/note-effects.md#arpeggiator-mt-note-01)) |
| MT-NOTE-02 | Chord | A source first: plays a progression of chords from a lane of its own, as notes on several voices. Each step holds a chord written by name or as a step of the patch scale, with a voicing. Later, a mode that adds notes at set intervals, or scale steps, to each incoming note, with the shape from a control input. | Timebase, Scale awareness | M3 | FR-LIB-13 | Built (`loom.note.chord`; [spec](../design/p2-modules.md#chord-mt-note-02)), with its step grid and chord picker ([spec](../design/p2-modules.md#the-chord-picker)) |
| MT-NOTE-03 | Strum | Spreads the notes of a chord in time. | Seed | M3 | FR-LIB-13 | Built (`loom.note.strum`, [spec](../design/note-effects.md#strum-mt-note-03)) |
| MT-NOTE-04 | Note repeat | Repeats notes: as fading echoes, at a steady rate while held, or speeding up or slowing down like a bouncing ball. It repeats the notes it is given; Bounce (MT-MOD-05) makes the triggers and a height value itself. | Timebase, Scale awareness | M3 | FR-LIB-13 | Built (`loom.note.repeat`, [spec](../design/note-effects.md#note-repeat-mt-note-04)) |
| MT-NOTE-05 | Note variation | Small random changes to timing, velocity, and pitch, and a chance that a note plays at all. | Seed, Scale awareness | M3 | FR-LIB-13 | Built (`loom.note.variation`, [spec](../design/note-effects.md#note-variation-mt-note-05)) |
| MT-NOTE-06 | Note hold | Sets or scales note lengths, or holds notes after the keys are released. | Timebase | M3 | FR-LIB-13 | Built (`loom.note.hold`, [spec](../design/note-effects.md#note-hold-mt-note-06)) |
| MT-NOTE-07 | Note filter and split | Passes or routes notes by pitch or velocity. A voice's MIDI channel is not on a note bundle, so one Note input per channel routes by channel. Proposed: dropping a note that repeats one still sounding. | | M3 | New | Built (`loom.note.filter`, [spec](../design/note-effects.md#note-filter-mt-note-07)) |

## Time effects

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-DELAY-01 | One-sample delay | Delays by exactly one sample, to close feedback loops. | | M0 | FR-LIB-06 | Built (`loom.route.one-sample-delay`) |
| MT-DELAY-02 | Delay line | An interpolated delay with a modulated time, for building effects and models. | Quality | M1 to M3 | FR-LIB-06 | Built (`loom.fx.delay-line`, with Quality: Standard reads Catmull-Rom, High the 6-point Lagrange; [delay](../design/delay.md)) |
| MT-DELAY-03 | All-pass | A delay line with feedback and feed-forward that passes every frequency at equal level, for building reverbs and diffusers. | Quality | M1 to M3 | FR-LIB-06 | Built (`loom.filter.all-pass`, with Quality, as the Delay line; [delay](../design/delay.md)) |
| MT-DELAY-04 | Delay | A finished delay with several taps, feedback, filtering, ping-pong, and time in seconds or notes. Modes are Clean, Tape, Analog, Diffuse, Reverse, and Shimmer. Where the mode does not decide it, there is a choice of how the delay reacts when its time changes: a pitch glide or a crossfade. | Timebase, Character, Mix and output | M3 | FR-LIB-15 | Built in part (`loom.fx.delay`: all six modes, with up to four taps, [delay](../design/delay-effect.md); the Taps face to come) |
| MT-DELAY-05 | Modulated delay | Short delays moved by an LFO. Planned modes are Chorus, Ensemble, Flanger, Through-zero flanger, Vibrato, and Doubler. | Spread, Mix and output | M3 | FR-LIB-09 | Planned |
| MT-FX-01 | Reverb | A reverb from a network of delays and diffusers. Modes are Room, Hall, Plate, Spring, Shimmer, and Cloud. | Character, Mix and output | M3 | FR-LIB-09 | Built (`loom.fx.reverb`: all six modes, [reverb](../design/reverb.md); the Taps face to come) |
| MT-FX-02 | Phaser | Swept all-pass stages that move notches through the sound. | Mix and output | M3 | FR-LIB-15 | Planned |
| MT-FX-03 | Tremolo and auto-pan (abstraction) | An LFO moving level or stereo position. Planned modes are Tremolo, Harmonic tremolo, and Auto-pan. | | M3 | FR-LIB-15 | Planned |
| MT-FX-04 | Buffer repeat | Captures a short slice of the input and repeats it, with reverse and a tape-stop slowdown. A live performance tool. | Timebase, Mix and output | M3 | New | Planned |
| MT-FX-05 | Frequency shifter | Moves every partial up or down by a fixed number of hertz. | Mix and output | M3.5 | FR-LIB-15 | Planned |
| MT-FX-06 | Pitch shifter | Changes pitch without changing length. | Quality, Mix and output | M3.5 | FR-LIB-15 | Planned |
| MT-FX-07 | Varispeed | Changes playback speed and pitch together, with tape-style wobble. | Mix and output | M3.5 | New | Planned |
| MT-FX-08 | Freeze | Holds the current sound as an endless texture. | Mix and output | M3.5 | New | Planned |
| MT-FX-09 | Convolution | Applies a recorded impulse response, for real spaces and unusual filters. | Mix and output | M3.5 | New | Planned |
| MT-FX-10 | Spatialiser | Moves a sound around a stereo or multichannel field. | | M3.5 | New | Planned |
| MT-FX-11 | Rotary speaker (abstraction) | The pitch wobble, level change, and filtering of a spinning speaker. | | M3.5 | New | Planned |
| MT-FX-12 | Amp and cabinet (abstraction) | Amplifier-style drive followed by speaker colouring. | | M3.5 | New | Planned |
| MT-FX-13 | Exciter (abstraction) | Adds brightness by shaping the high part of a signal and mixing it back in. | Mix and output | M3 | New | Idea |
| MT-FX-14 | Drive | A finished effect for overdrive, distortion, fuzz, tube, tape, and warm saturation, in one Mode list, with filters before and after and automatic level match. | Character, Quality, Mix and output | M3 | FR-LIB-09 | Built (`loom.distort.drive`, [shapers](../design/shapers.md#drive-mt-fx-14); oversampling, the Quality trait, waits for #538) |
| MT-FX-15 | Envelope filter (abstraction) | A filter that opens with how loud you play (auto-wah), or by a pedal (wah). | | M3 | New | Planned |
| MT-FX-16 | Harmoniser (abstraction) | Adds pitch-shifted voices that follow the patch scale. | Scale awareness | M3.5 | New | Planned |
| MT-FX-17 | Pitch correction | Moves a sung or played pitch to the nearest note of the scale, softly or hard. Needs the pitch tracker (MT-PITCH-04). | Scale awareness | M3.5 | New | Planned |

## Dynamics, EQ, and spectral

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-DYN-01 | Dynamics | Compresses, limits, gates, expands, or ducks, with a sidechain input that can come from another signal. Proposed: Limit with lookahead, and a filter on the detector. | Sidechain, Mix and output | M2 | FR-LIB-09 | Built (`loom.fx.dynamics`); the proposed parts are not built |
| MT-DYN-02 | Transient shaper | Raises or lowers the attack and sustain of hits. | Mix and output | M3.5 | FR-LIB-15 | Planned |
| MT-DYN-03 | Multiband dynamics (abstraction) | A crossover with a dynamics slot on each band. | | M3.5 | FR-LIB-15 | Planned |
| MT-DYN-04 | De-esser (abstraction) | Turns down sharp "s" sounds only. Dynamics with a filter on its detector. | | M3.5 | New | Planned |
| MT-DYN-05 | Level split | Splits a sound into quiet and loud parts that add back to the input. | | M3.5 | New | Planned |
| MT-EQ-01 | EQ | A bell, two shelves, and two cuts. Presets give a one-knob tilt and a three-band cut. | | M2 to M3 | FR-LIB-15 | Built in part (`loom.filter.eq`: no presets yet) |
| MT-SPEC-01 | Spectral filter | Filters and reshapes sound in the frequency domain. | Quality, Mix and output | M3.5 | FR-LIB-10 | Planned |
| MT-SPEC-02 | Spectral freeze and blur | Holds or smears spectral frames over time. | Mix and output | M3.5 | FR-LIB-10 | Planned |
| MT-SPEC-03 | Spectral split | Separates tonal from noisy parts, or attacks from sustain. | | M3.5 | FR-LIB-15 | Planned |
| MT-SPEC-04 | Vocoder (abstraction) | Puts the spectrum of one signal onto another, with two filter banks and envelope followers. | Sidechain | M3.5 | New | Planned |

## Displays and controls

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-VIEW-01 | Probe | Shows signals on the tile: over time (scope), one against another (XY), or as a number in chosen units. A family of three display modules: Scope, XY, and Number. Proposed: several traces on one scope. | | M1 to M3 | FR-LIB-17 | Scope built (`loom.display.scope`, [panels](../design/panels.md#scope-module)); trace drawing specified in [panels](../design/panels.md#drawing-the-scope-trace). XY built (`loom.display.xy`, [panel widgets](../design/panel-widgets.md#xy-scope)). Number built (`loom.display.number`, [panel widgets](../design/panel-widgets.md#number-module)). Several traces are proposed, not built. |
| MT-VIEW-02 | Level meter | Shows peak and average level, and the level over the last seconds. | | M1 | FR-LIB-17 | Built (`loom.display.meter`) |
| MT-VIEW-03 | Spectrum | Shows the frequency content of a signal. | | M2 | FR-LIB-17 | Built (`loom.display.spectrum`, [M2 modules](../design/p2-modules.md#spectrum-mt-view-03)) |
| MT-VIEW-04 | Note monitor | Shows incoming notes and controller values, for checking a setup. | | M3 | New | Planned |
| MT-VIEW-05 | Tuner | Shows the pitch of a signal against the nearest note. | | M3.5 | New | Planned |
| MT-VIEW-06 | Response analyser | Sends a swept sine through any chain and shows the level that comes back at each frequency, so the real response of a patch can be seen. | | M3 | New | Idea |
| MT-UI-01 | Button | A large button that outputs a toggle or momentary gate. | | M1 | FR-LIB-27 | Built (`loom.control.button`) |
| MT-UI-02 | Macro | A knob or slider whose value is a signal. One macro can drive many parameters through modulation assignments. | Smoothing | M2 | FR-LIB-12 | Built (`loom.control.macro`) |
| MT-UI-03 | XY and vector pad | A two-axis control, or one point that blends between several sources. Planned outputs are X, Y, and four corner levels that always blend to a steady loudness. A one-axis view is a crossfader with A and B outputs. Proposed: several outputs, each rising as the point nears its own place on the surface. | Smoothing | M3 | FR-LIB-12 | Planned |
| MT-UI-04 | Keyboard | Plays notes from the canvas or a front panel. | | M3 | New | Planned |
| MT-UI-05 | Pad bank | A bank of pads. Each pad sends its own stored value, and a gate while it is pressed. | Smoothing | M3 | New | Idea |

## Structure, arrangement, and state

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-STRUCT-01 | Sub-patch | A group of modules collapsed into one, with its own ports and panel. Modes: single, layer (all members run and mix), select (one member runs, chosen by a control), and stack (N copies, each with its own spread values). | Spread | M2 | FR-ENCAP-01, FR-ENCAP-10 | Built: the file format, flattening, the editor (collapse, dissolve, open, breadcrumb, undo across levels), exposed parameters and displays on the surface, designed panels in the file, the library with linked items, copies on the clipboard, roles and slots, and the layer, select, and stack modes with spread and stereo spread ([sub-patches](../design/sub-patches.md)); the panel editor follows ([#76](https://github.com/brylie/LoomDSP/issues/76)) |
| MT-STRUCT-02 | Patch input and output | Ports inside a sub-patch that become its outer ports. | | M2 | FR-ENCAP-01 | Built (`loom.struct.input`, `loom.struct.output`) |
| MT-STRUCT-03 | Slot | A place that holds any module or sub-patch that fills a given role. Swapped from a menu, with cables kept and a 10 ms crossfade. | | M2 | FR-ENCAP-08 | Built (`loom.struct.slot`, with the hidden `loom.struct.fade`; [sub-patches](../design/sub-patches.md#slots)) |
| MT-STRUCT-04 | Effect chain (abstraction) | Several effect slots in series, each with its own mix. | | M2 | FR-ENCAP-08 | Built (`crates/loom-app/library/Effect chain.ron`, a built-in; [sub-patches](../design/sub-patches.md#the-effect-chain-mt-struct-04)) |
| MT-ARR-01 | Note cycle | Plays stored notes of any length and pitch, drawn or recorded, in a loop that is N bars long, and fires an end trigger. It is read by a phase, which follows the bar when unpatched, so phase modules play the same notes faster, backward, or later. The play gate counts as high when unpatched, so a cycle with nothing patched is a plain sequencer. Its editor is a piano roll. | Timebase, Scale awareness | M3 | FR-LIB-20 | Specified ([arrangement](../design/arrangement.md), with its notes in [module data](../design/module-data.md#notes). Its editor, playing backward, and how chance is drawn are not specified yet) |
| MT-ARR-02 | Audio cycle | Plays a stored audio loop that is N bars long, read from the bar phase, and fires an end trigger. | | M3 | FR-LIB-20 | Specified ([arrangement](../design/arrangement.md)) |
| MT-ARR-03 | Looper group (abstraction) | Rotates through its cycles, N loops each, and fires a trigger when a round completes. | | M3 | FR-LIB-21 | Specified ([arrangement](../design/arrangement.md)) |
| MT-ARR-04 | Part (abstraction) | A looper group plus a rounds counter. | | M3 | FR-LIB-24 | Specified ([arrangement](../design/arrangement.md)) |
| MT-ARR-05 | Song sequencer (abstraction) | Steps through parts as each one finishes. | | M3 | FR-LIB-24 | Specified ([arrangement](../design/arrangement.md)) |
| MT-ARR-06 | Fade controller (abstraction) | Fades the whole patch in or out on cue, and can start and stop a recorder. | | M3 | New | Planned |
| MT-ARR-07 | Conductor (abstraction) | A list of sections with lengths in bars. Each section switches sequencer patterns and recalls scenes. | | M3 | New | Planned |
| MT-ARR-08 | Canon looper (abstraction) | Plays several copies of a live loop, each delayed or at a different speed. | | M3 | New | Planned |
| MT-STATE-01 | Scene | Stores the state of chosen modules and recalls it on a trigger, with an optional morph time. | | M3 | FR-LIB-23 | Planned |
| MT-STATE-02 | Scene morph | Places stored scenes on a line or a 2D surface and blends them by position. | | M3 | FR-LIB-23, FR-PERF-03 (presets, M4) | Planned |
| MT-MULTI-01 | Split processors (abstraction) | A family of four built-in patches. Each splits a sound, has an effect slot on each part, and adds the parts again. The splits are by frequency, left and right, mid and side, and quiet and loud. Proposed: a fifth split, attack and sustain, which waits for MT-SPEC-03. | | M3.5 | FR-ENCAP-08 | Planned |

## Physical systems

Modules that follow the laws of motion: things that swing, bounce, collide, and settle. Bounce (MT-MOD-05) and Pendulum (MT-MOD-07) are of this kind. Ideas and sources: [living systems brainstorm](../research/2026-11-living-systems-brainstorm.md).

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-PHYS-01 | Spring | Follows its input like a weight on a spring, with an overshoot and a wobble that dies away. It may become a mode of Slew (MT-LEVEL-04). | | M3 | New | Idea |
| MT-PHYS-02 | Mass chain | A row of linked masses. A push at one end travels along the row as a wave and reflects, and each mass is an output. At audio rate it rings as a resonator. | | M3 | New | Idea |
| MT-PHYS-03 | Orbits | Bodies that circle a centre and pull on each other. Each angle is a phase, and a body speeds up when it is close in. Presets give ratios that drift in and out of step, and the flower shape drawn between two orbits. | | M3 | New | Idea |
| MT-PHYS-04 | Charged particle | A particle that circles in a field at a rate set by the field's strength, and bounces between two strong ends while it spirals. Its angle is a phase. | | M3 | New | Idea |
| MT-PHYS-05 | Billiards | A ball in a shaped table that fires a trigger at each wall. A round table gives a steady rhythm; other shapes never repeat. | | M3 | New | Idea |
| MT-PHYS-06 | Stick and slip | A level that builds slowly, then lets go in a jump of uneven size. | | M3 | New | Idea |
| MT-PHYS-07 | Driven oscillator | A simple oscillator pushed by an input. At a low push it locks to the input; at a high push it stumbles and turns chaotic. Presets: a stiff spring, a pulse that builds and snaps back like a heartbeat, and a dripping tap. | | M3 | New | Idea |
| MT-PHYS-08 | Wind chimes (abstraction) | Gusty noise swings several pendulums, which fire when they touch. Made from Noise, Pendulum (MT-MOD-07), and Compare. | Seed | M3 | New | Idea |
| MT-PHYS-09 | Pulse and breath (abstraction) | A heartbeat pulse with a slower cycle that speeds it and slows it. Made from Driven oscillator and LFO. | | M3 | New | Idea |

## Fields and patterns

A surface or a flat pattern, read at a point the patch can move. Voronoi field (MT-MOD-09) and Escape-time fractal (MT-MOD-12) are of this kind.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-FIELD-01 | Ripple surface | A water surface. Each trigger drops a stone, and a reading point gives the height of the water where it sits. | | M3 | New | Idea |
| MT-FIELD-02 | Reaction field | Two substances that spread and react into spots and stripes. A reading point gives the amount of one of them. | | M3 | New | Idea |
| MT-FIELD-03 | Landscape walker | A reading point walks a fractal landscape. Height is a value, slope is another, and crossing a contour fires a trigger. Built on Fractal noise (MT-MOD-10). | | M3 | New | Idea |
| MT-FIELD-04 | Pattern field | A flat pattern made of regions, read at a point: which region, the distance to the nearest edge, and a trigger on crossing one. Kinds: tilings that repeat and tilings that never do, circles packed inside a circle, the still lines of a vibrating plate, two gratings sliding over each other, the field round a set of charges, and the counting numbers wound in a spiral with the primes marked. It has the same ports as Voronoi field (MT-MOD-09). | | M3 | New | Idea |
| MT-FIELD-05 | Grid automaton | A two-dimensional grid of cells that follow a local rule on each step. Presets: cells that live or die by their neighbours, one walker that turns by the colour of its cell, and grains that pile up and slide in avalanches of every size. It may become modes of Automaton (MT-SEQ-09). | | M3 | New | Idea |

## Living things

Modules that behave like living things: they adapt, seek, tire, grow, and act in groups. Coupled phases (MT-PHASE-10) is of this kind.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-LIFE-01 | Flock | Many bodies that steer by their neighbours: keep apart, line up, and stay together. Each body is one voice of the output. A mode lets groups fall into step, split, and rejoin. | | M3 | New | Idea |
| MT-LIFE-02 | Cell network | Cells that charge from their inputs, fire when full, rest, and nudge their neighbours. One cell alone is a bucket that fills, leaks, and fires. A ring of them carries a travelling pulse. A mode strengthens the links between cells that fire together. | | M3 | New | Idea |
| MT-LIFE-03 | Tiring | Each trigger gets a weaker response than the last. Left alone, it recovers. | | M3 | New | Idea |
| MT-LIFE-04 | Regulator | Watches a level and slowly moves its output to bring that level back to a target, so a patch leans back when it is pushed. | | M3 | New | Idea |
| MT-LIFE-05 | Population | Amounts that grow, compete, feed on each other, and fade. Presets: a hunter and its prey rising in turn, three kinds that each beat the next, and two that live only while the other does. It may become modes of Attractor (MT-MOD-06). | | M3 | New | Idea |
| MT-LIFE-06 | Life span | One long gesture that grows, matures, and declines over minutes. A push at any point changes how it ends. A preset swells and fades once from a trigger. | | M3 | New | Idea |
| MT-LIFE-07 | Trail walkers | Walkers cross a Figure from node to node and leave a fading mark on each edge. They prefer marked edges, so the routes used most win, and a blocked route is replaced. A mode grows a net and thins it to the busiest routes. Built on Figure. | | M3 | New | Idea |
| MT-LIFE-08 | Forager | A walker that searches an input or a field for high values, lingers where they are, uses them up, and moves on. | | M3 | New | Idea |
| MT-LIFE-09 | Seeker | Moves straight, then turns at random. It turns less often while things improve, so it drifts toward more of its input. | Seed | M3 | New | Idea |
| MT-LIFE-10 | Gait | Four gates for four legs. As speed rises the pattern changes by itself, from a walk to a run. | | M3 | New | Idea |
| MT-LIFE-11 | Division | One voice becomes two slightly changed copies, which divide again up to the voice limit, while old voices fade. | Seed | M3 | New | Idea |
| MT-LIFE-12 | Voices that lean | Pulls each voice's value toward its neighbours' values. One control goes from independent to unison. | | M3 | New | Idea |
| MT-LIFE-13 | Call and answer (abstraction) | Two voices that avoid sounding at once: each waits for the other to finish, then replies. Made from two cells of Cell network. | | M3 | New | Idea |

## Geometry

Figures read as signals. A phase traces a figure or walks its nodes, and the figure's positions, angles, crossings, and ratios become modulation, phases, gates, and pitch.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-GEO-01 | Path | A figure traced by a phase, with X, Y, the angle as a phase, the distance from the centre, and a trigger at each marked point. Presets: a flower shape set by one ratio, two swings at right angles, a wheel rolling on a wheel, polygons and stars, a path wound round a ring, and a curve that visits every cell of a square. A drawn path uses the shared curve data, and a chain of turning circles can draw any closed shape. The two-dimensional sibling of Curve reader (MT-MOD-02). | | M3 | New | Idea |
| MT-GEO-02 | Figure | A figure of nodes, edges, and regions, walked by a phase. It gives the point's position and distance, its angle as a phase, how many of the figure's shapes cover it, the pitch of the node last reached, gates at nodes, and one phase per shape as voices. Pitch comes from the ratios of the figure's lengths, from its counts read as harmonics, or from notes set on each node. Presets: overlapping circles on a six-sided grid, in rings; stars; nested triangles; a labyrinth; and a tree of nodes. | | M3 | New | Idea |
| MT-GEO-03 | Turning solid | A regular solid turns in space, and each corner is one voice with its own X and Y. | | M3 | New | Idea |
| MT-GEO-04 | Kaleidoscope | Takes an X and Y pair and gives several copies, turned or mirrored round the centre. | | M3 | New | Idea |
| MT-GEO-05 | Polariser | Passes only the part of an X and Y pair that lies along a chosen angle. | | M3 | New | Idea |
| MT-GEO-06 | Tone lattice | Notes laid out so that a step in one direction is a fifth and in another a third. A walk across it gives chords, and each small move changes one note. | | M3 | New | Idea |

## Numbers

Patterns from the counting numbers and the primes.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-NUM-01 | Zeta curve | A phase moves along the critical line of the zeta function. The output is the height of the curve, with a trigger at each nontrivial zero. It needs stored zeros and stored values of the curve between them. A second use, finding tunings from the curve's peaks, rests on a claim that is still to be checked. | | M3 | New | Idea |
| MT-NUM-02 | Prime staircase | A staircase that steps at every prime, beside the smooth curve made by adding waves one at a time. | | M3 | New | Idea |
| MT-NUM-03 | Prime steps | A counter that fires on prime-numbered steps and gives the gap since the last one as a value. A mode gives, for each even number, how many ways it is a sum of two primes. | | M3 | New | Idea |
| MT-NUM-04 | Factors | Each count plays one voice for every prime that divides it, so primes play alone. | | M3 | New | Idea |
| MT-NUM-05 | Prime sieve (abstraction) | A stack of clock dividers, one per prime. A step is a prime if it is one of the dividers' own primes, or if no divider hits it and it lies above 1 and below the square of the next prime that has no divider. At that square the rule first goes wrong, and step 1 is not a prime. Made from Clock divide (MT-CLOCK-03) and Logic (MT-LOGIC-02). | | M3 | New | Idea |

## Input and output

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-IO-01 | Audio output | Sends a signal to an interface channel or host output. | | M0 | FR-LIB-07 | Built (`loom.io.audio-out`) |
| MT-IO-02 | Audio input | Brings audio from an interface channel or host input into the patch. | | M1 | FR-LIB-07 | Specified (`loom.io.audio-in`, [audio input](../design/audio-input.md)) |
| MT-IO-03 | Note input | Turns incoming notes into gate, pitch, and velocity signals, per voice. | | M0 | FR-LIB-07 | Built (`loom.io.midi-note`: up to 16 voices, stealing modes, pressure, and timbre; [polyphony](../design/polyphony.md#note-input-mt-io-03)) |
| MT-IO-04 | Controller input | Outputs a chosen MIDI controller, pitch bend, or aftertouch as a signal. | Smoothing | M1 | FR-LIB-07 | Built (`loom.io.midi-controller`, [M1 modules](../design/p1-modules.md#controller-input-mt-io-04)) |
| MT-IO-05 | Expression input | Outputs per-note pressure, timbre, and slide as signals. | | M2 | FR-VOICE-04 | Built as outputs of Note input, `pressure` and `timbre` (slide is the same MPE dimension), so that expression follows the same voices as the notes ([polyphony](../design/polyphony.md#note-input-mt-io-03), rule 28). No separate module. |
| MT-IO-06 | Note output | Builds outgoing notes from gate, pitch, and velocity signals. | | M3 | FR-MIDI-04 | Planned |
| MT-IO-07 | Controller output | Sends a signal out as a MIDI controller value. | | M3 | FR-MIDI-04 | Planned |
| MT-IO-08 | Key state | Reports whether a given key is held, or how many keys are held. | | M3 | New | Planned |
| MT-IO-09 | OSC input and output | Receives or sends values over Open Sound Control. | | M4 | FR-MIDI-05 | Planned |
| MT-IO-10 | Hardware CV | Exchanges DC-coupled control voltages with modular hardware through an audio interface. | | M3 | New | Planned |

---

## Traits

A trait is a set of parameters and behaviour defined once in the module SDK and declared by any module that needs it (FR-SDK-07). Users learn a trait once, and it looks and behaves the same on every module.

Why traits: many module types differ only in an option that many other types also have, such as "synced to the bar or free". Building that option once keeps the library small and the controls consistent, and it means a fix or an improvement reaches every module at once.

| ID | Trait | What it adds |
|---|---|---|
| TR-01 | Shape source | A choice of wave shape: the basic shapes, a blend of them, a wavetable, or a drawn curve. Proposed: window shapes, for grains and fades. |
| TR-02 | Timebase | How rate or time is set: in hertz or seconds, in musical divisions locked to the transport, or by an external phase input. |
| TR-03 | Retrigger | What restarts the module: nothing (free running), each new note, a gate, or the transport. |
| TR-04 | Spread | A different value of any chosen parameter for each copy in a stack, each voice, or each side of a stereo pair. |
| TR-05 | Character | A choice of response model, such as clean, analog-style, tape-style, or slow and lagging. |
| TR-06 | Quality | How clean the module's sound is, traded against CPU: a better read between samples, or oversampling. Two levels, Standard and High; Standard is the default and no level adds latency ([ADR-0074](../adr/0074-quality-standard-is-todays-sound.md), [DSP algorithms, Quality](../design/dsp-algorithms.md#quality)). |
| TR-07 | Seed | A stored random seed, so random results repeat when the patch loads (NFR-SND-04). |
| TR-08 | Scale awareness | Follows the patch-wide scale and tuning (MT-PITCH-03) unless overridden. |
| TR-09 | Sidechain | A second input that drives detection instead of the main input. |
| TR-10 | Mix and output | Dry and wet balance and output level, with an equal-loudness option. |
| TR-11 | Smoothing | Glides between output values, so changes do not step or click. |

### Proposed traits

Shared parts seen in several of the ideas above. A proposed trait has no ID. It becomes a trait above when three built or specified modules share it, so its shape is known before it is fixed.

| Proposed trait | What it adds | Seen in |
|---|---|---|
| Push | An input that disturbs the state: a kick, a drop, a gust. | Driven oscillator, Ripple surface, Mass chain, Flock |
| Energy | One main control from calm to wild. Where a system has several real controls, they stay visible. | Iterated map, Driven oscillator, Bounce |
| Reading point | Where in a field the outputs read from, as X and Y inputs. | Voronoi field, Pattern field, Ripple surface, Reaction field |
| Coupling | How strongly the parts pull on each other. | Coupled phases, Flock, Cell network, Voices that lean |
| Damping | How fast it settles after a push. | Spring, Mass chain, Bounce |
| Count | How many bodies, cells, or walkers, up to a fixed limit. | Flock, Orbits, Cell network, Trail walkers |
| Look | The output is settled only when a trigger asks. | The box, Settling phrase, the jump mode proposed for Pitch quantiser; Sample and hold already works this way |
| Trail | What is used grows stronger, and what is left alone fades. | Trail walkers, Cell network, Tiring |
| Copy with error | Each copy differs a little from its source. | Letter strands, Division, Evolving melody |
| Seek | It moves toward more of something on an input. | Seeker, Forager, Regulator, Clock to phase with looseness |

## Roles

A role is a contract: a set of port names and core parameter names that a module or sub-patch promises to have (ADR-0017). A slot in an abstraction accepts anything that fills its role, so the user can swap it and keep the cables and the main settings. Role names and versions are settled (OQ-20, [sub-patches](../design/sub-patches.md#roles)): a role is `loom.role.<name>@<version>`, and each port and parameter is required or optional. A part fits a role when it has every required port and parameter, of the role's kind. Optional ones carry across when both parts have them.

| Role | Inputs | Outputs | Core parameters | Declared on |
|---|---|---|---|---|
| Sound source `loom.role.source` | `pitch` (pitch, optional), `phase` (phase, optional), `phase_mod` (modulation, optional) | `out` (audio) | `tune` (st, optional), `octave` (oct, whole, optional) | Sine, Saw, Pulse, Triangle, Noise. Later: Buffer reader, Grain engine, String model |
| Filter `loom.role.filter` | `in` (audio), `cutoff` (pitch, optional) | `out` (audio) | `cutoff` (Hz), `resonance` (optional), `drive` (optional) | SVF, One-pole, Ladder. Later: Comb filter, Formant filter |
| Shaper `loom.role.shaper` | `in` (audio) | `out` (audio) | `drive`, `mix` (optional) | Shaper, Drive |
| Envelope `loom.role.envelope` | `gate` (gate) | `out` (modulation) | `attack` (s), `release` (s), `decay` (s, optional), `sustain` (optional) | Envelope. Later: Segment envelope, Function generator |
| Modulator `loom.role.modulator` | none | `out` (modulation) | `rate` (Hz, optional) | LFO. Later: Curve reader |
| Effect `loom.role.effect` | `in` (audio) | `out` (audio) | `mix` (optional) | Delay line, All-pass, Dynamics, EQ, Bit Reducer, Reverb, Drive. Later: Modulated delay, Ring and amplitude modulator |
| Voice `loom.role.voice` | `pitch` (pitch), `gate` (gate), `velocity` (modulation, optional) | `out` (audio) | `level` (optional) | User sub-patches. Later: Synth voice, Drum voice, Sampler |

Sound source takes a pitch, a phase that replaces the source's own, and a `phase_mod` that moves where the wave is read: an oscillator plays at its pitch with no phase cable, any phase can drive it, and `phase_mod` adds to whichever phase it reads ([oscillators](../design/oscillators.md)). All three are optional, because Noise has none of them. Voice takes the per-voice signals of ADR-0038 in place of a "note in". Most core parameters are optional because the built-in modules do not all have them, and every one has a built-in part behind it. Modulator has no inputs, so only a module that moves with nothing patched fills it: Random, which moves on a trigger, does not ([sub-patches](../design/sub-patches.md#roles)).

A user's own sub-patch can declare a role and then fill any matching slot (FR-ENCAP-09).

---

## Summary

| Phase | Types | Of which new (no requirement yet) |
|---|---|---|
| M0 | 3 | 0 |
| M1 | 35 | 0 |
| M2 | 21 | 1 |
| M3 | 187 | 125 |
| **Total** | **246** | **126** |

53 of the M3 types are ideas. Plus 11 traits and 7 initial roles. The 10 proposed traits are not counted. The summary is counted from the tables above; update it when entries change.
