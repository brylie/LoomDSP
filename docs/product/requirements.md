# Functional Requirements

Priorities: **Must**, **Should**, **Could**, **Won't (now)**. Phases refer to the [roadmap](roadmap.md):

- M0 Engine foundations
- M1 Desktop patcher and live basics
- M2 Encapsulation and polyphony
- M2.5 Design system (one style definition, applied to the app and the built modules)
- M3 Living systems (a module baseline first, ready for the stage, then loopers, groups, logic, scenes, sequencers, and the module catalogue)
- M3.5 Studio and polish (performance mode, presets, and set lists, studio processing modules, readable and findable patches, and measuring)
- M4 Sharing and ecosystem
- Later: not scheduled. Plugin and standalone export, and the web target. Revisit after M3.

Each requirement has a short rationale. If the rationale stops being true, the requirement should be reviewed.

---

## 1. Signal model (`SIG`)

See ADR-0007 for the full signal model.

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-SIG-01 | All cables carry 32-bit float samples at the engine sample rate. There is no separate control rate. | Must | M0 | Any output can drive any input without conversion. This is the basis of free patching. |
| FR-SIG-02 | Every port has a signal type: Audio, Modulation, Pitch, Phase, Gate. Each type has a colour, a jack shape, and a documented, normalised value range. | Must | M1 | Types help users read a patch and let modules pick sensible defaults. The colour and the range are built in M1. The shape, so the type never rests on colour alone (NFR-UX-03), is built in M2.5: added on 2026-11-29 with [#943](https://github.com/brylie/LoomDSP/issues/943) ([ADR-0052](../adr/0052-signal-colour-and-shape.md)); agreed at the M2.5 plan sign-off. |
| FR-SIG-03 | Signals are polymorphic: any output connects to any input with no conversion module. Ranges are chosen so that cross-type connections give musically useful results. | Must | M1 | "Patch anything to anything", as in Eurorack and Bitwig Grid. |
| FR-SIG-04 | Phase signals wrap to the range 0.0 to 1.0. Oscillators and sequencers can be driven by an external phase input. | Must | M1 | Separating timing from wave shape enables phase distortion, sync, and step indexing with one concept. |
| FR-SIG-05 | Pitch signals use Kudelma's own documented scale (proposal: 0.1 per octave, 0.0 at a reference note). Helpers convert to and from Hz and MIDI note numbers. | Must | M1 | 0.1 per octave keeps 20 octaves inside the normalised -1 to 1 range, so pitch can modulate anything and anything can modulate pitch. |
| FR-SIG-06 | A gate input goes high above 0.2 and low again below 0.1. A trigger output is high for one sample; trigger inputs count rising edges (ADR-0007, ADR-0068). | Must | M1 | Simple, documented thresholds: a 5 V gate is high, and a slow or noisy signal does not chatter. Any signal can act as a trigger. |
| FR-SIG-07 | Channel count (mono or stereo) is inferred per cable when the graph is built. Stereo flows only where a stereo source exists. Mono inputs receiving stereo are handled per module (sum or process both channels). | Must | M1 | Stereo matters mainly for audio. Computing two channels on every modulation cable wastes CPU. |
| FR-SIG-08 | Cables can carry a polyphonic bundle (one value per active voice). | Must | M2 | Polyphony is required for most instruments. A bundle is an inferred cable width, as stereo is (ADR-0038, [polyphony](../design/polyphony.md)). |
| FR-SIG-09 | Every port declares a nominal range (for example 0 to 1 or -1 to 1), by default its signal type's convention. The range is a hint: it is shown to the player, and never enforced or clipped. | Should | M1 | Players need to know what a cable usually carries. Modulation also needs each output's polarity ([port ranges](../design/port-ranges.md)). |

## 2. DSP graph and engine (`GRAPH`)

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-GRAPH-01 | The engine runs a directed graph of modules that can change at runtime (add, remove, connect, disconnect) while audio plays. | Must | M0 | Live patching is the main interaction. |
| FR-GRAPH-02 | Graph changes are applied at a buffer boundary, with no audible dropout. | Must | M0 | Edits during performance must be safe. |
| FR-GRAPH-03 | The graph may contain cycles. Each cycle must pass through at least one single-sample delay. The engine inserts one automatically if the user does not, and shows where. | Must | M1 | Feedback is essential for FM, physical models, and filters. See ADR-0002. |
| FR-GRAPH-04 | Feedback loops are sample-accurate (one-sample delay), not one-buffer. | Must | M1 | Buffer-size feedback changes the sound when the buffer size changes. |
| FR-GRAPH-05 | New, moved, or removed connections, and modulation assignments that are added, removed, turned on or off, or changed in depth or polarity, fade over a short time (for example 5 ms) to avoid clicks. A phase still switches exactly; the sound it drives fades instead. | Should | M2 | Hard switches create clicks on stage. To a player, turning a modulation off and removing it are the same gesture, so both must be click-free and both must end on exactly nothing. With an audio-rate source they differ slightly during the fade. Spec: [live patching](../design/live-patching.md), rule 9. |
| FR-GRAPH-06 | The engine can render offline, faster than real time, to a file or buffer. | Must | M0 | Needed for tests, sound parity checks, and bouncing. |
| FR-GRAPH-07 | The engine supports sample rates from 44.1 kHz to 192 kHz and any host buffer size. | Must | M0 | Plugins and audio interfaces vary. |
| FR-GRAPH-08 | Modules can report their latency. The engine sums path latency and reports total latency to the host. | Should | Later | Hosts need it for delay compensation. |
| FR-GRAPH-09 | Modules that are not connected to an output are not processed. | Should | M1 | Saves CPU in large patches. |

## 3. Polyphony and voices (`VOICE`)

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-VOICE-01 | A patch or sub-patch can be marked polyphonic with a voice count. | Must | M2 | Standard instrument need. Met by a voice count on the module that allocates voices: a patch or sub-patch is polyphonic wherever a bundle flows ([polyphony](../design/polyphony.md#the-voice-count), rule 12). |
| FR-VOICE-02 | Voice allocation supports at least oldest-steal, quietest-steal, and mono/legato modes. | Must | M2 | Different instruments need different behaviour. [Polyphony](../design/polyphony.md#allocation), rule 20. Voice assigner (MT-VOICE-04, [#676](https://github.com/brylie/LoomDSP/issues/676)) brings the same modes to notes from any source, handed to its own voices, and adds unison: one note on several voices. |
| FR-VOICE-03 | A module exists to merge voices into one signal. A mono cable feeds every voice of a polyphonic module. | Must | M2 | Users need to mix voices and share global modulation. Voice merge (MT-VOICE-01); the fan-out needs no module ([polyphony](../design/polyphony.md#bundles), rule 6). Reworded with the polyphony spec: the original asked for a module to send one signal to all voices. |
| FR-VOICE-04 | Per-voice values for MIDI note, velocity, pressure, and MPE dimensions are available as signals. | Should | M2 | Expressive control is a key reason to build custom instruments. [Polyphony](../design/polyphony.md#allocation), rule 28. |
| FR-VOICE-05 | A patch can give each voice of a polyphonic chain its own value from one control (evenly spread, in a series, or seeded at random), and can take single voices out of a bundle as separate signals. | Should | M2 | A detune or a spread of filter settings makes stacked voices sound like an ensemble rather than one note copied. Taking a voice out lets a patch treat one note on its own. Voice spread (MT-VOICE-03) and Voice split (MT-VOICE-02) ([polyphony](../design/polyphony.md#voice-modules-m2)). Added on 2026-11-14 with [#675](https://github.com/brylie/LoomDSP/issues/675): the catalogue listed Voice spread as New, and FR-VOICE-03, which Voice split was traced to, asks only for merging and fan-out. |

## 4. Modulation (`MOD`)

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-MOD-01 | Every module parameter has a base value plus zero or more modulation sources, each with its own depth. | Must | M1 | Removes the need for many attenuator and mixer modules. Keeps the canvas readable. |
| FR-MOD-02 | Modulation depth can itself be modulated (for example velocity scales envelope depth). | Should | M3 | Common expressive pattern. |
| FR-MOD-03 | Modulation is evaluated per sample and the final value is clamped to the parameter range. | Must | M1 | Prevents unstable filters and keeps behaviour predictable. |
| FR-MOD-04 | Parameter knobs show the live modulated value and the modulation range. | Must | M1 | Users must see what modulation does. |
| FR-MOD-05 | Parameter changes from the UI and MIDI are smoothed to avoid zipper noise. | Must | M1 | Audible artefacts are unacceptable on stage. |
| FR-MOD-06 | Any output can modulate any parameter in the same patch level through a modulation assignment, without a cable. To reach inside a sub-patch, expose the parameter (FR-ENCAP-03). Made by dragging an output onto a control; shown as a depth arc on the control and a badge on the source (ADR-0014). | Must | M1 | Keeps the cables for the signal path, so patches stay readable. |
| FR-MOD-07 | A modulation matrix lists every assignment in a patch or sub-patch, editable by mouse and keyboard. | Must | M1 | One place to see and fix all routing, including routing without cables. |
| FR-MOD-08 | Modulation depth is applied in the control's 0 to 1 range, using the parameter's own linear, logarithmic, or decibel mapping. | Must | M1 | Depth means the same on every control, and the arc shows what the engine does. |
| FR-MOD-09 | Wide linear parameters, such as Depth and Offset's depth, offer a choice of ranges (for example -0.1 to 0.1 or 0 to 10). The player picks one per module in the inspector. Controls and modulation work inside it, and patches save it. | Should | M1 | One knob over -10 to 10 is too coarse for fine jobs such as FM depth. A smaller range makes the knob precise and safe ([control ranges](../design/control-ranges.md)). |
| FR-MOD-10 | A parameter that offers ranges can suggest the range that fits what its module's output feeds. The player applies it with one click. Ranges and values never change automatically when cables change. | Could | M3.5 | Helps the player pick a safe range, without making a patch's sound depend on what is connected ([port ranges](../design/port-ranges.md)). |

## 5. Module library (`LIB`)

The first library should be small and composable. Phase 1 needs enough to build a full subtractive synth from primitives.

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-LIB-01 | Phase: phase generator, phase scaler, phase wrap/fold. Phase reset (MT-PHASE-04) comes in M2. Phase warp and Phase mirror (MT-PHASE-05) come in M3. | Must | M1 | Core of the phase-driven model. The tutorial does not need phase reset, so it waits for M2 (#155). |
| FR-LIB-02 | Oscillators/shapers: sine, saw, pulse, triangle (band-limited), wavetable reader, noise. | Must | M1 | Basic sound sources. |
| FR-LIB-03 | Filters: state variable filter (LP/HP/BP/notch), one-pole, ladder-style lowpass. | Must | M1 | Basic subtractive synthesis. |
| FR-LIB-04 | Envelopes and LFOs: ADSR, AD, LFO (phase driven), sample and hold, slew. | Must | M1 | Basic modulation. |
| FR-LIB-05 | Math and logic: add, multiply, mix, crossfade, clamp, scale/offset, compare, AND/OR/NOT, flip-flop, counter. | Must | M1 | Building blocks for anything else. |
| FR-LIB-06 | Delay and time: one-sample delay, delay line with interpolation, allpass. | Must | M1 | Needed for feedback, effects, and physical models. |
| FR-LIB-07 | I/O: audio in/out, MIDI note/CC/pitch bend, transport and clock (tempo, position; see FR-LIB-25 to 27). | Must | M1 | Connects the patch to the outside world. |
| FR-LIB-08 | Sequencing: step sequencer, Euclidean generator. (Clock Divide is FR-LIB-27.) | Should | M2 to M3 | Common in performance patches. Built in M2: the Euclidean rhythm. The step sequencer is M3 (#307). |
| FR-LIB-09 | Effects: reverb, chorus, distortion/waveshaper, compressor. | Should | M2 to M3 | Users expect usable effects out of the box. Built in M2: the compressor (Dynamics). Reverb, chorus, and the waveshaper are M3. |
| FR-LIB-10 | Spectral: FFT-based modules. | Could | M3.5 | Higher complexity and latency. |
| FR-LIB-11 | Every built-in module has a help page with a short description, port list, and example patch. | Must | M1 | Discoverability is essential for learners. |

### Library scope: everything is a module (ADR-0011)

Kudelma is a grid for building living musical systems: patches that play, evolve, and arrange themselves through modulation, randomness, texture, sequencing, looping, and logic. The long-term library is planned in the [module catalogue](module-catalogue.md): our own list of module types, traits, and roles, each with a stable ID and a phase. It is built from primitives, shared traits, and open abstractions (ADR-0017), designed from first principles (ADR-0018). It grows by phase and through the module SDK.

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-LIB-12 | Modulators as modules, covering these families: audio-driven (envelope follower, audio-rate), envelopes (ADSR, AHDSR, drawn multi-segment curves, ramps), interface (macros, buttons, XY and vector pads), LFOs (tempo-synced, drawn curves, random, wavetable), modifiers (math, quantise, sample and hold, curve shaping), note-driven (expressions, note counter, keytracking, per-pitch-class), and sequence (step, per-step parameter sequences, multi-stage loops). | Must | M2 to M3 | Modulation and randomness are how living systems move. As modules, every modulator connects like anything else. |
| FR-LIB-13 | Note and MIDI effects as modules: arpeggiator, strum, echo, harmonise, humanise, randomise, latch, note length, note repeats, quantise, transpose and transpose maps, velocity curve, multi-note, and novel ones such as bouncing-ball and stepwise generators. | Should | M3 | Note effects are central to generative and live work. Notes travel as per-voice signals (OQ-16, ADR-0038, [polyphony](../design/polyphony.md)). |
| FR-LIB-14 | Sequencers as modules. The step sequencer has one lane, with its own length, rate, and direction, and patterns stored as module data. Polymetric patterns come from several sequencers on one clock or phase, or from a sub-patch. A multi-lane sequencer, with lanes that work together, may be added later on top of the one-lane sequencer (ADR-0081, rule 4). One lane with its own length comes in M3 with MT-SEQ-01; rates and directions in M3. | Must | M3 | Polymetric sequencing is a core way to build evolving patterns. One lane per module keeps the primitive small, and copies give as many lanes as a patch needs (ADR-0081). |
| FR-LIB-15 | Device-style processors as modules: EQ, dynamics (compressor, limiter, gate, transient control), reverb, delays, modulation effects (chorus, flanger, phaser, tremolo), distortion, filters (comb, resonator bank), pitch and frequency shifting, spectral splitting, sampler, granular. | Should | M2 to M3.5 | Users expect finished-sounding tools, not only primitives. Some are built from primitives, others as optimised single modules. Transient control, multiband dynamics, pitch and frequency shifting, and spectral splitting are M3.5 ([#1011](https://github.com/brylie/LoomDSP/issues/1011), [#1013](https://github.com/brylie/LoomDSP/issues/1013), [#1014](https://github.com/brylie/LoomDSP/issues/1014)); the rest are M2 to M3. |
| FR-LIB-16 | Modulation curves that run over bars or sections, built on the M1 transport and clock modules (FR-LIB-25 to 27), so patches can shape themselves over time. There is no arranger of clips or tracks. | Must | M3 | Arrangement happens inside the grid (ADR-0011). In plugins, the host transport drives the clock. Curves over a whole piece are FR-LIB-31. |
| FR-LIB-17 | Display modules: oscilloscope, spectrum, level meter, XY scope, value readout, drawn live inside the module on the canvas. | Should | M1 to M2 | Seeing signals is part of patching. Bitwig's Grid shows small live displays inside modules. |
| FR-LIB-18 | A module declares its panel as data: controls bound to parameters, and displays (scope, light, step grid, Euclidean ring, envelope shape, looper waveform) fed by engine telemetry, display values, or module data. Uses the same widgets and format as front panels (ADR-0013). | Must | M1 | Rich module views are what make the grid feel like an instrument. Infrastructure first (M1), individual views follow their modules. |
| FR-LIB-19 | Modules can store data beyond parameters (patterns, loops, wavetables, samples). It is saved in the patch, covered by undo, and handed to the engine without breaking real-time rules. | Must | M3 | Sequencers, loopers, and samplers cannot work without it (OQ-17, ADR-0032). Audio from files, curves, patterns, and notes are built, and no built-in module uses them yet: the first is the Buffer Reader ([#836](https://github.com/brylie/LoomDSP/issues/836), [spec](../design/buffer-reader.md)) or the wavetable reader in FR-LIB-02. How large it may be is FR-FILE-11. Recording is not built: it comes with the buffer writer ([#311](https://github.com/brylie/LoomDSP/issues/311)). See [module data](../design/module-data.md). |
| FR-LIB-20 | Note and audio cycles (loopers) as modules: they follow the clock's position, play a stored pattern or loop that is a set number of bars long, start from their beginning or join in sync when their play gate rises, and output an end trigger when their loop ends (while playing). A note cycle can also play its phrase once for each trigger, or along any phase. Recording, overdub, and clear come with OQ-15. | Must | M3 | Phase-driven loops stay in sync and change tempo together, and their end triggers drive arrangement logic (ADR-0012). |
| FR-LIB-21 | Groups and next actions as built-in abstractions made from primitives (ADR-0012): a Looper Group rotates through its cycles (round robin, random, or by input), with N loops each, and outputs a trigger when a round completes. Users can open and change it. For notes, a Phrase Sequencer (ADR-0111) plays up to eight phrases in turn on one set of voices, and any patched rule chooses the next. | Must | M3 | Like the clip launcher's next actions, but patchable and open, so any rule can be built. |
| FR-LIB-22 | Counters and arrangement logic as modules: Counter (counts triggers and outputs a phase, so step sequencers can follow it), Step Select (one gate high per step, with an enable input), comparators, and probability gates. They work with Clock Divide (FR-LIB-27, M1). Example: play group A round robin, each loop twice; after two rounds, play group B the same way. | Must | M3 | This form of arrangement is not possible in a timeline or a fixed clip launcher. It is what makes Kudelma grid-centred from the start (ADR-0012). The logic modules are small and can be built in M1. |
| FR-LIB-23 | Scenes as modules: a scene stores the state of a chosen set of modules (parameters, active groups, sequencer patterns) and recalls it on a trigger, with an optional morph time. | Should | M3 | Scenes change sections of a piece in one move, and logic can trigger them. |
| FR-LIB-24 | Built-in abstractions ship as open patches made from primitives (for example Looper Group, Part, Song Sequencer). They work as one module, can be opened to learn from or change, and use the same format as user abstractions. | Must | M3 | Keeps users close to their musical ideas without hiding how things work. Users' own saved abstractions grow the same library (ADR-0012). |
| FR-LIB-25 | One transport per patch: tempo, time signature, run state, and position, from the app in M1; MIDI clock in M2 (FR-MIDI-07) and a plugin host with export (FR-NATIVE-*) use the same transport (ADR-0015). Its controls (Run, Reset, tempo) live on one Transport module, with run and reset inputs. | Must | M1 | Every synced module must agree on where the bar starts. |
| FR-LIB-26 | Inputs can default to transport signals (bar phase, beat phase, playing) while unconnected. A cable overrides the default. | Must | M1 | Synced modules work without clock cables, and time can still be bent by patching. |
| FR-LIB-27 | Clock modules: Transport (the patch's one transport, with Run and Reset on its panel and as inputs; bar and beat phase, play gate, triggers), Button (toggle or momentary gate), Clock (phase and trigger at musical rates), Clock Divide (triggers), and Phase Ratio (multiply and divide a phase, locked). Every module that gives a phase has a trigger at the start of each cycle. Clock to Phase (MT-PHASE-09: a phase from a clock that arrives as triggers) comes in M3. | Must | M1 | Puts time on cables for patching, counting, and polyrhythm. |
| FR-LIB-28 | Generators as modules: melodies and rhythms from a chosen, seeded algorithm (random notes in a scale, a random walk, a looping pattern that slowly mutates, Markov chains, and rule systems such as L-systems and cellular automata), following the patch scale (MT-SEQ-04). | Should | M3 | Living systems need material that varies but repeats when the patch loads (NFR-SND-04). |
| FR-LIB-29 | A patch-wide scale and tuning (equal divisions, just ratios, imported tuning files) that pitch quantisers, sequencers, generators, and note effects follow unless overridden, and that a trigger can change live (MT-PITCH-03, trait TR-08). | Should | M3 | One place to change key keeps every part of a patch in tune together. |
| FR-LIB-30 | Routing modules pick one of several inputs, or send one input to one of several outputs: stepped by a trigger, chosen by a control value, or at random, with a short crossfade. | Should | M2 to M3 | Switching between sources is how a patch changes its mind without a performer (MT-ROUTE-01, MT-ROUTE-02). Built in M2: the Selector. The Distributor is M3. |
| FR-LIB-31 | Automation lanes: values drawn over the song's position for a whole piece, many lanes (64 or more) seen together in a dock along the bottom of the window, each with a label the player writes and a height the player drags freely or steps through large, small, and collapsed. Each lane reaches the patch through an output, by a cable or an assignment. | Should | M3.5 | UC12. A lane is module data of an Automation module (MT-MOD-14), so there is still no arranger of clips or tracks (ADR-0011, ADR-0077). [Spec](../design/automation-lanes.md). |
| FR-LIB-32 | Acoustic instruments as modules, calculated with no recorded audio: strings, reeds, flutes, brass, bars and bells, drums, and more. Each plays from notes, and each thing a player moves (bow speed, breath, where a string is plucked) is a control any signal can move. Playing techniques can be switched while playing. | Should | M4 | UC13. Sampled instruments take gigabytes and only replay a recording. [Spec](../design/physical-instruments.md), [instrument catalogue](instrument-catalogue.md). |

## 6. Encapsulation (`ENCAP`)

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-ENCAP-01 | Any selection of modules can be collapsed into a sub-patch. Connections crossing the boundary become ports. | Must | M2 | Main tool for managing complexity. |
| FR-ENCAP-02 | Sub-patches can nest to any depth. | Must | M2 | Real instruments have several levels (voice, oscillator, filter). |
| FR-ENCAP-03 | A sub-patch can expose items from its inside on its own surface: a parameter, with a new name and range, or a display. | Must | M2 to M3 | Lets a sub-patch behave like a built-in module. Built: parameters (M2) and displays (M3, #701). Renaming is M3 (#76). |
| FR-ENCAP-04 | Users can open, inspect, and edit any sub-patch. | Must | M2 | Learning and debugging. |
| FR-ENCAP-05 | A sub-patch can be saved to the user library and reused in other patches. | Must | M2 | Reuse is the point of encapsulation. |
| FR-ENCAP-06 | Library sub-patches can be linked (updates propagate) or copied (independent). The user chooses. | Should | M2 | Both workflows are common. |
| FR-ENCAP-07 | Encapsulation has no runtime cost. The engine flattens sub-patches before execution. | Must | M2 | Users should not trade clarity for CPU. |
| FR-ENCAP-08 | An abstraction can mark a place as a slot for a role (ADR-0017). The user swaps what fills the slot from the tile or panel. Cables stay connected, values carry across by role parameter name, and values the new part does not have stay stored, so swapping back restores them. The swap is click-free. | Must | M2 | Familiar devices become open and adaptable without new DSP: change the filter, keep the rest. |
| FR-ENCAP-09 | Any sub-patch, including a user's own, can declare the roles it fills, so it can fill matching slots in any abstraction. | Should | M2 | The community extends abstractions without writing code. |
| FR-ENCAP-10 | Sub-patch modes: single; layer (all members run and are mixed); select (one member runs, chosen by a control); stack (N copies, each with its own spread values). | Should | M2 | Layers, switchable sections, and unison are one feature for every kind of module, not a feature of each oscillator. |

## 7. Patching canvas (`CANVAS`)

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-CANVAS-01 | A zoomable, pannable canvas where users add, move, and delete modules. | Must | M1 | Basic interaction. |
| FR-CANVAS-02 | Connect ports by dragging. Cables are coloured by signal type. | Must | M1 | Basic interaction. |
| FR-CANVAS-03 | Module browser with search and categories. Add modules by typing a name at the cursor. | Must | M1 | Fast patching for experienced users. |
| FR-CANVAS-04 | Undo and redo for every edit, including parameter changes. | Must | M1 | Users experiment. Mistakes must be cheap. |
| FR-CANVAS-05 | Copy, paste, and duplicate, including across patches. | Must | M1 | Basic editing. |
| FR-CANVAS-06 | Keyboard navigation and shortcuts for common actions. | Should | M1 | Speed, and part of accessibility. |
| FR-CANVAS-07 | Comments and colour groups on the canvas. | Should | M3 | Documentation inside the patch. |
| FR-CANVAS-08 | Insert a module onto an existing cable by dropping it there. | Could | Later | Common workflow in Bitwig Grid. |
| FR-CANVAS-09 | Our own canvas widget (ADR-0010): compact module tiles on a snap grid, ports on tile edges, signal flowing left to right. | Must | M1 | The canvas is the centre of the product. Its look and speed must be ours to control. |
| FR-CANVAS-10 | Each tile shows its module's panel: controls and displays, edited directly on the canvas (ADR-0013). An inspector shows every parameter of the selected module, for exact values and settings that do not fit on the tile. | Must | M1 | Direct manipulation: users edit things where they see them, as in Bitwig's Grid and Eurorack. |
| FR-CANVAS-11 | Level of detail: when zoomed out, modules draw as simpler tiles: first with their faces reduced to a main mark, then farthest out as a header and jacks only, with no controls or live views. | Should | M1 | Large patches stay fast and readable. With M2.5 ([#944](https://github.com/brylie/LoomDSP/issues/944), [#945](https://github.com/brylie/LoomDSP/issues/945)) the farthest step keeps the header and the jacks: the family icon while it is at least 8 px across on screen, and the module name as text while it is readable, then as a bar, because zoomed out a player reads which modules are there ([visual system, Level of detail](../design/visual-system.md#level-of-detail)). Changed on 2026-11-30; agreed at the M2.5 plan sign-off. On a patch's canvas the farthest step is now [icons view](../design/zoom-to-icons.md): each module as its icon, in a tightened layout of the player's places (Brylie, 2026-12-18). |
| FR-CANVAS-12 | Cable styles show meaning: colour by signal type, thicker for stereo and polyphonic signals, a visible mark where the engine inserted a 1-sample delay. | Should | M2 | Users should read signal flow from the cables alone. |
| FR-CANVAS-13 | A patch map: a small drawing of the whole level being edited, with every module named and every connection shown, but no controls. It marks the part shown on the canvas, and a click or drag on it pans the canvas there. The same model gives the screen reader outline of NFR-UX-07. | Should | M2 | Large patches need a map to find your way, and one model for the map and the outline keeps them from disagreeing. Spec: [canvas accessibility](../design/canvas-accessibility.md). |
| FR-CANVAS-14 | A module tile shows a face between its ports and its controls: a picture of what the module does with its settings and signals, such as which frequencies pass or where a cycle is. Faces come from a small shared set of kinds (ADR-0053), so a player learns each kind once. A handle on a face edits a parameter that also has a knob, and keys move it. | Should | M2.5 to M3 | Controls say what is set; a face says what it means (principles 11 and 13). Spec: [module faces](../design/module-faces.md). Added on 2026-11-29 with [#946](https://github.com/brylie/LoomDSP/issues/946) and [#947](https://github.com/brylie/LoomDSP/issues/947), which build the first three kinds in M2.5: the response curve, the number line, and the phase ring. The other nine kinds are in [#951](https://github.com/brylie/LoomDSP/issues/951). |

## 8. Visual feedback (`VIS`)

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-VIS-01 | Ports show whether they carry signal, as a steady state updated a few times a second. Cables do not pulse or change brightness with the signal. | Should | M1 | Shows where signal flows without constant motion, which tires the eyes and hides what matters. |
| FR-VIS-02 | A scope module, plus a one-step "Add scope" on any cable or output that places one already connected. | Must | M1 | Core debugging tool. As a module it saves with the patch and can go on a front panel (ADR-0013). |
| FR-VIS-03 | Spectrum analyser and level meter modules. | Should | M1 (level meter), M2 (spectrum) | Common sound design need. |
| FR-VIS-04 | Visual data reaches the UI without blocking the audio thread and without allocation. | Must | M1 | See NFR-RT-01. |
| FR-VIS-05 | The app estimates the range each port receives or sends, from cables, parameters, and nominal ranges, and shows it in the inspector. It warns about likely mistakes, such as a gate input that never goes above 0.2, without blocking anything. | Could | M3.5 | Shows what a cable carries without a scope, and teaches why a patch misbehaves ([port ranges](../design/port-ranges.md)). |

## 9. Front panels (`PANEL`)

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-PANEL-01 | Each patch and sub-patch can have a front panel, separate from the cable view, designed with the same editor. | Must | M3 | Hides complexity. Core of performance mode. Built: a front panel filled from the inspector and played in the Panel pane (M3, #795), and arranged in its Edit mode (M3, #76). |
| FR-PANEL-02 | Panel widgets, grouped by the kind of value they edit (ADR-0024): knob, fader (horizontal or vertical), number, toggle, select list, button, XY pad, range, light, readout, meter, scope, XY scope, spectrum, curve, step grid, waveform, label. | Must | M2 to M3 | Covers common instrument controls. Built in M2: every listed widget except curve, step grid, waveform, and label, which are M3 (#281, #287, #288, #76). Built in M3: label (#76). |
| FR-PANEL-03 | Widgets bind to exposed items: parameters and displays. One parameter can have several widgets. | Must | M2 to M3 | Flexible layout. Built: several controls on tiles and sub-patch surfaces (M2), displays on surfaces (M3, #701), and front panels (M3, #795). |
| FR-PANEL-04 | Widgets support value mappings: linear, logarithmic frequency, decibels, stepped/enumerated. | Must | M2 | Controls must feel right. A linear cutoff knob is unusable. |
| FR-PANEL-05 | Panel editor with grid snapping, alignment, grouping, and resizing. | Must | M3 | Panels must look tidy without pixel-pushing. Built: the Panel pane's Edit mode, a widget's inspector rows, and exposing by drag (M3, #76). |
| FR-PANEL-06 | Global themes: colours, fonts, and contrast, the same for every panel. Light and dark defaults. No per-module or per-patch widget styles (ADR-0025). | Should | M2 to M3 | Stage visibility. Built in M2: one dark theme from the style tokens. In M2.5 every colour and size the app and the canvas draw moves into one style definition, so a theme becomes a change of data, not of code (NFR-OSS-09, [#942](https://github.com/brylie/LoomDSP/issues/942), [#948](https://github.com/brylie/LoomDSP/issues/948)). The light theme is M3. |
| FR-PANEL-07 | Vector rendering that scales cleanly on high-DPI screens. No custom images as backgrounds or widget skins (ADR-0025). | Should | M2 | Professional look. |
| FR-PANEL-08 | A sub-patch panel can be embedded in its parent panel. | Should | M3 | Panels compose the same way patches do. |
| FR-PANEL-09 | One panel model: module tiles, sub-patch tiles, and patch front panels use the same widgets, the same layout format, and the same panel editor. | Must | M2 to M3 | Users learn one vocabulary. Abstraction feels the same at every level (ADR-0013). Built: tiles and sub-patch tiles share widgets and layout (M2), and so do front panels (M3, #795). The Panel pane arranges sub-patch and front panels (M3, #76). |
| FR-PANEL-10 | A sub-patch's front panel is what its tile shows in the parent patch. | Must | M2 to M3 | A finished sub-patch looks and works like a built-in module. Built: the derived surface (M2), and a tile that shows a designed panel from its file (M3). The editor is M3 (#76). |
| FR-PANEL-11 | A widget can bind to a slot's role parameter, so it keeps working after the slot's contents change. Parameters only one part has appear in a sub-panel that follows the slot. | Must | M2 to M4 | A Cutoff knob on a front panel should not break when the user tries a different filter (ADR-0017). Built in M2: surface controls bound to role parameters. The front-panel sub-panel is M4: it has no spec yet. |

## 10. Live performance (`PERF`)

Live performance is the top priority after the core patcher works.

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-PERF-01 | Performance mode: shows only the panel, locks editing, uses large controls. | Must | M3.5 | Prevents accidental edits on stage. |
| FR-PERF-02 | Presets (snapshots of parameter values) with click-free switching. | Must | M3.5 | Song changes during a set. |
| FR-PERF-03 | Preset morphing between two snapshots. | Could | M4 | Expressive performance tool. |
| FR-PERF-04 | CPU load meter and dropout counter visible at all times. | Must | M1 | Performers need warning before problems become audible. |
| FR-PERF-05 | A "panic" action silences all voices and resets stuck notes immediately. Mappable to a MIDI control. | Must | M1 | Stuck notes happen on stage. Recovery must be one press. |
| FR-PERF-06 | A set list: an ordered list of patches and presets. Switching between them is click-free and loads in the background. | Should | M3.5 | A live set uses several instruments. |
| FR-PERF-07 | Several patches can run at once (layers or splits across the keyboard). | Should | M3.5 | Common live setup, for example bass on the left hand and pad on the right. |
| FR-PERF-08 | The final output passes a safety stage (DC blocker, limiter below full scale, fade-in) that is on by default and adds no latency by default. The player can choose a cleaner mode with a little latency, or turn it off ([output safety](../design/output-safety.md)). | Should | M1 | Patching anything to anything makes DC, full-scale noise, and sudden jumps easy to create by accident, often on stage through a PA. |

## 11. MIDI and control input (`MIDI`)

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-MIDI-01 | Receive MIDI notes, CC, pitch bend, and aftertouch from hardware (standalone) or host (plugin). | Must | M1 | Basic instrument need. |
| FR-MIDI-02 | MIDI learn for any parameter: touch a control, move a knob, done. | Must | M1 | Fast controller mapping is central to live use. |
| FR-MIDI-03 | MPE support. | Should | M2 | Expressive controllers are common among the target audience. |
| FR-MIDI-04 | Send MIDI out from a patch (notes, CC, clock). | Should | M2 to M3 | Live rigs drive other gear from sequencers. Built in M2: clock out. Notes and controllers are M3 (#510). |
| FR-MIDI-05 | OSC input. | Could | M4 | Common in live coding and installation work. |
| FR-MIDI-06 | Controller mappings are saved per device, separate from patches, and restored when the device connects. | Must | M3 | The same controller is used across many patches. Remapping every time is slow. |
| FR-MIDI-07 | Sync tempo to incoming MIDI clock, and send MIDI clock. | Should | M2 | Playing with drum machines and other performers. |
| FR-MIDI-08 | MIDI devices can connect and disconnect while the app runs, without a restart. | Must | M1 | Cables get unplugged on stage. |
| FR-MIDI-09 | Mapping modes for relative encoders, value pickup (soft takeover), and value scaling/inversion. | Should | M2 | Prevents parameter jumps when a knob position does not match the current value. |

## 12. Desktop application (`APP`)

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-APP-01 | Desktop app for macOS, Windows, and Linux with audio device and MIDI device selection. | Must | M1 | The main product. |
| FR-APP-02 | Browser version of the app, with patching, example patches, and sub-patch inspection. | Could | Later | Lets educators share a link so students can patch with no install (Sanna, the educator). Pursue only if the UI framework and WASM build perform well in browsers. |
| FR-APP-05 | Open a patch from a URL in the browser version. | Could | Later | Teachers share example patches as links. |
| FR-APP-03 | Audio input processing (use Kudelma as a live effect). | Must | M1 | Effects are half of the use cases. |
| FR-APP-04 | Audio device loss (unplugged interface) is handled without a crash. The app shows a clear message and can reconnect. | Must | M1 | Hardware problems happen on stage. |

## 13. Files and patch format (`FILE`)

See ADR-0008.

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-FILE-01 | Patches save as RON (Rusty Object Notation), a human-readable text format. | Must | M0 | Keeps Rust enums and structs exact through Serde. Works with git. |
| FR-FILE-02 | The format has a version number. Older patches load in newer versions through migrations. | Must | M0 | Users must not lose work after upgrades. Applies in full from 1.0.0 (ADR-0097). In the 0.x beta releases, a migration is written where it is cheap; otherwise the release notes say how to move a patch by hand, or which release still opens it. Until the first release the format stays at version 1 and old patches may stop loading. |
| FR-FILE-03 | The format is documented. | Should | M4 | Enables third-party tools. |
| FR-FILE-04 | Patches reference modules by stable ID and version, not by display name. | Must | M0 | Renaming a module must not break patches. A display name can change at any time. During the early alpha the ID itself may also change, and then old patches may stop loading. |
| FR-FILE-05 | Loading a patch with an unknown module shows a placeholder and keeps the data. | Should | M1 | Graceful handling of missing modules from newer versions. |
| FR-FILE-06 | A patch can embed assets (wavetables, samples, panel images) or reference them. Samples and wavetables are saved with the patch, within the sizes of FR-FILE-11. | Should | M4 | Exported plugins and shared patches must be self-contained. |
| FR-FILE-07 | A JSON export of the patch format, for tools outside the Rust world. | Could | M4 | Only if third-party tools ask for it. |
| FR-FILE-08 | A patch lists its authors, one per entry, in credit order. A preference sets the user's own name for new patches. | Should | M2 | Sharing needs credit, and most licences require it. Several authors must stay distinct. See the [patch metadata spec](../design/patch-metadata.md). |
| FR-FILE-09 | A patch has tags: short lowercase words joined by hyphens, stored in the file. | Should | M2 | People find their patches again by what they are, not by file name. One spelling per idea makes filters match. |
| FR-FILE-10 | A patch states its licence as an SPDX expression. A chooser of plain questions picks a Creative Commons licence, and a preference sets a default. | Should | M2 | Shared patches need clear terms that tools can read. Musicians need plain questions, not a list of licences (ADR-0023). |
| FR-FILE-11 | A patch's audio has hard limits, the same on every computer. The app never makes a patch past them: audio that would go past a limit is refused before the patch changes. A patch file past a limit is refused before any audio is decoded. Audio that does not fit at the device's rate is silent, with a message. | Must | M3 | A patch can come from anyone, and a small file can state hours of audio (ADR-0064). See [module data](../design/module-data.md#limits). |

## 14. Native export (`NATIVE`), deferred

Not scheduled (phase "Later"). Kudelma first focuses on generative live performance and sharing patches, as VCV Rack does. Plugin and standalone export will be revisited after living systems (M3) are proven. The requirements below record the intent for when they are.

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-NATIVE-01 | Export a patch as a CLAP instrument or effect for macOS, Windows, and Linux. | Must | Later | CLAP is an open, permissively licensed standard. |
| FR-NATIVE-02 | Export a patch as a VST3 plugin. | Must | Later | VST3 has the widest DAW support. The SDK is MIT-licensed since 3.8. We build our own adapter (FR-SDK-06). |
| FR-NATIVE-03 | Exported plugins expose parameters, report latency, support state save/restore, and receive MIDI. | Must | Later | Basic plugin contract. |
| FR-NATIVE-04 | Exported plugins show the patch front panel as their GUI. | Must | Later | The panel is the product. |
| FR-NATIVE-05 | Export does not require a Rust toolchain on the user's machine. | Must | Later | Most users are not developers. See ADR-0004. |
| FR-NATIVE-06 | A Kudelma host plugin can load any patch inside a DAW. | Should | Later | Lets users patch directly inside their DAW. |
| FR-NATIVE-07 | AU (Audio Unit) export. | Won't (now) | | Possible later via a CLAP-to-AU wrapper. |
| FR-NATIVE-08 | Export a patch as a standalone app that opens straight into its front panel. | Should | Later | Lets performers use an instrument without learning Kudelma. |
| FR-NATIVE-09 | Exported plugins include the Apache-2.0 licence and NOTICE for the runtime. The patch author chooses the licence for their patch. | Must | Later | Meets Apache-2.0 attribution terms. Patch authors keep their rights. |

## 15. Web export (`WAM`)

Deferred; see the roadmap and ADR-0003. It will ship, as a first-class target (Brylie's decision, 2026-11-19), so its requirements hold without a condition: their priorities apply now, and only their phase waits. How well it must perform in browsers is set by NFR-WEB-02 (audio stays glitch-free), NFR-WEB-03 (the engine's size), and NFR-PORT-04 (the browsers): targets to meet, not a condition for whether it exists.

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-WAM-01 | Export a patch as a WAM2 package: descriptor, JS glue, AudioWorklet processor, WASM engine, patch data, and panel GUI. | Must | Later | Opens the browser plugin ecosystem. Must since Brylie's decision of 2026-11-19, as web export will ship; the roadmap sets when. |
| FR-WAM-02 | The whole patch runs inside one AudioWorkletProcessor and one WASM instance. | Must | Later | Separate Web Audio nodes add 128-sample delays and break feedback. |
| FR-WAM-03 | Exposed panel parameters become WAM2 parameters. MIDI and automation events are sample-accurate. State save/restore works. | Must | Later | Basic WAM2 contract. |
| FR-WAM-04 | Works without cross-origin isolation, with reduced visual update quality. | Should | Later | Many hosts cannot set COOP/COEP headers. |

## 16. Sharing (`SHARE`)

The sharing model follows VCV Rack: patches are files that people swap, and an ecosystem of modules grows around the core. No accounts or hosted marketplace in v1 (see the vision's non-goals).

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-SHARE-01 | A patch can be saved as one self-contained file that includes its assets (loops, samples, wavetables, panel images). | Must | M4 | Sharing a living system means sharing its recorded loops too. One file is easy to send, post, and archive. |
| FR-SHARE-02 | Opening a patch that uses modules this build does not have lists the missing modules, with their version and where they come from, and keeps their data (FR-FILE-05). | Must | M4 | Shared patches will travel between people with different module sets. |
| FR-SHARE-03 | Record the live output to an audio file while performing. | Should | M3 | Sharing results matters as much as sharing patches. Recording must not risk the audio thread. |
| FR-SHARE-04 | Browse and open example and community patches from inside the app, and save a copy as the player's own. The library is a folder in this public git repository, published as static files on the project site, so there are no accounts and no server. The app never writes to it (ADR-0084). | Could | M3.5 | Lowers the barrier to learning from others. A git repository is free to host and easy to contribute to. |
| FR-SHARE-05 | Third-party modules can be distributed and installed without rebuilding Kudelma from source. | Should | M4 | VCV Rack's ecosystem depends on this. How to do it safely is open (OQ-18). |
| FR-SHARE-06 | Browse the user's own patches on this computer, with search and filters by author, tag, and licence. | Should | M2 | A growing collection of patches is hard to find by file name alone. |
| FR-SHARE-07 | The example and community library (FR-SHARE-04) filters by author, tag, and licence in the same way as FR-SHARE-06. | Should | M3.5 | One way of finding patches everywhere. Licence filters show what a player may reuse. |
| FR-SHARE-08 | A patch can credit a real person or group whose published work its idea came from, with a link to that work, separately from its authors. Wherever the credit is shown, it says that person did not make the patch and does not endorse Kudelma. | Should | M3.5 | Credits the idea without claiming they made the patch or approve of Kudelma (ADR-0085). |
| FR-SHARE-09 | Each library patch has a small picture of its modules and cables, with a description in words, on the site and in the app's library browser. | Could | M3.5 | A player sees the shape of a patch before opening it, and a screen reader user hears it. |

## 17. Module SDK and published crates (`SDK`)

| ID | Requirement | Priority | Phase | Rationale |
|---|---|---|---|---|
| FR-SDK-01 | A public Rust trait for modules: describe ports and parameters, process a block, process one sample, reset, report latency. | Must | M0 | Built-in modules use the same API. This keeps it honest. |
| FR-SDK-02 | A test harness: render a module with given inputs and compare to reference output. | Must | M1 | Quality and regression safety. |
| FR-SDK-03 | Module template, examples, and contributor guide. | Must | M4 | Lowers the barrier for module developers. |
| FR-SDK-04 | Third-party modules can be compiled into the main build from source, at least until OQ-18 is decided. | Must | M4 | The simplest safe and portable way to start an ecosystem. |
| FR-SDK-05 | Import Faust DSP code as a module. | Could | M4 | Large existing library of DSP code. Check Faust's licence terms for generated code first. |
| FR-SDK-06 | Reusable primitives are separate crates with their own docs and semver, and are published to crates.io when stable. Candidates: DSP algorithms (`kudelma-dsp`, ADR-0035), audio file formats (`kudelma-codecs`, ADR-0061), real-time queues, VST3 adapter, CLAP adapter, plugin GUI embedding, node-graph widget extensions, and our own UI layer, `kudelma-ui` (window shell, widgets, accessibility; [UI layer spec](../design/ui-layer.md)). | Should | Later | Gives back to the Rust audio ecosystem and gives contributors smaller, self-contained projects. |
| FR-SDK-07 | Traits: shared parameter sets and behaviour (such as timebase, retrigger, seed, spread, character, and smoothing) are defined once in the SDK and declared by modules (module catalogue, TR-01 to TR-11). | Should | M2 to M3 | Users learn an option once, it looks the same everywhere, and a fix reaches every module that uses it (ADR-0017). Built in M2: the shared seed parameter. The other traits are M3. |
| FR-SDK-08 | Modules and sub-patches can declare the roles they fill. The registry checks that they have the ports and parameters each role requires. | Must | M2 | Slots can only be trusted if every part that claims a role really fits it (ADR-0017). |
