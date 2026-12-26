# Clock and Transport Specification

How musical time reaches every module: the patch transport, inputs that follow it without cables, and the modules that put time on cables and divide it.

- **Kind:** living specification.
- **Status:** Sections have their own status. **Implemented** for the engine slice ([#72](https://github.com/brylie/LoomDSP/issues/72)): the transport fields, signals derived from the transport, default inputs, rules 1 to 6, and engine and API. Also **Implemented**: the Transport ([#73](https://github.com/brylie/LoomDSP/issues/73)), Clock ([#74](https://github.com/brylie/LoomDSP/issues/74)), Clock Divide ([#48](https://github.com/brylie/LoomDSP/issues/48)), and the trigger of a phase module, and rules 10 and 11. Phase Ratio ([#31](https://github.com/brylie/LoomDSP/issues/31)) is **Implemented**; its `phase` input defaults to the bar phase. [Clock to phase](#clock-to-phase) ([#116](https://github.com/brylie/LoomDSP/issues/116)) is **Implemented**. The Clock's swing ([#1027](https://github.com/brylie/LoomDSP/issues/1027)) is **Implemented**. Its gates 2 to 4 are removed, decided by Brylie on 2026-12-13 ([One gate](#one-gate)). The Button's hold moves to a transient parameter (see Button details). The clock mark on ports is Implemented ([panels](panels.md#clock-mark-on-transport-inputs)). The rest is Draft.
- **Decision behind it:** [ADR-0015](../adr/0015-one-transport-per-patch.md) (one transport per patch). Builds on [ADR-0007](../adr/0007-polymorphic-signal-model.md) (phase and gate signals) and [ADR-0012](../adr/0012-arrangement-from-phase-driven-primitives.md) (arrangement from phase).
- **Requirements:** FR-LIB-07, FR-LIB-16, FR-LIB-22, FR-LIB-25 to FR-LIB-27, FR-MIDI-07.
- **Background:** [Phase and cycles](../learn/phase-and-cycles.md) explains phase signals and how the end of a cycle is found. [Triggers and gates](../learn/triggers-and-gates.md) explains why a trigger is one sample.
- **Prior art:** VCV Rack clock modules (run and reset on the panel and as inputs), Bitwig's Button modulator.
- **Issues:** [#41](https://github.com/brylie/LoomDSP/issues/41) (transport and clock), [#72](https://github.com/brylie/LoomDSP/issues/72) (engine transport and default inputs), [#73](https://github.com/brylie/LoomDSP/issues/73) (Transport module), [#48](https://github.com/brylie/LoomDSP/issues/48) (Clock Divide), [#36](https://github.com/brylie/LoomDSP/issues/36) (LFO), [#47](https://github.com/brylie/LoomDSP/issues/47) (triggers).

## Goal

> I set the tempo to 96. My LFOs, sequencers, and loops all follow it, and I never patched a clock cable. Then I patch a half-speed phase into one sequencer, and it plays against the others.

## The transport

**Status:** Implemented ([#73](https://github.com/brylie/LoomDSP/issues/73)). See Transport details for what was settled while building it.

The engine keeps one transport per patch.

| Field | Range | Default | Notes |
|---|---|---|---|
| Tempo | 20 to 300 BPM | 120 | Quarter notes per minute, in every time signature. In 6/8 a beat is an eighth note, so Beat runs twice as fast as Tempo. |
| Time signature | 1 to 32 over 1, 2, 4, 8, 16 | 4/4 | Sets the length of a bar and of a beat: the top number counts beats, and the bottom number says the beat's note value. |
| Running | on, off | on | Saved in the patch. See rule 6. |
| Position | quarter notes, double precision | 0 | Quarter notes since bar 1. |
| Source | internal, host, MIDI clock | internal | Host in plugins; MIDI clock in M2. |

### Controls live on the Transport module

Every patch has exactly one **Transport** module, as it has one audio output. Its panel is the transport's control surface, as a clock module is in VCV Rack:

- a **Run** toggle, a **Reset** button, a **tempo** [number](panel-widgets.md#number) with a typed value, and the time signature;
- a **run** input (gate) and a **reset** input (trigger), so anything in the patch can start and stop time.

There are no transport controls in the app toolbar. The Space key toggles Run when no text field is focused and no panel control is focused, as a shortcut to the same control. A toggle, a select list, a button, or a part inside a range uses Space itself ([panels](panels.md#keyboard-without-a-mouse)).

*Why on a module:* it follows ADR-0011 and ADR-0013. Time is controlled where you see it, it can go on a front panel, and it can be patched. Starting the clock from a pad, a sequencer, or a logic module is ordinary patching.

### Starting and stopping

| How | What happens |
|---|---|
| Click Run on the Transport panel, or press Space when no text field is focused and no panel control is focused | Toggles running. |
| A gate into the run input | High runs, low stops. While the input is connected, it decides, and the Run toggle shows its state. |
| A trigger into reset, or the Reset button | Returns to bar 1 and fires the jump and reset triggers. While stopped, the next start begins at bar 1. |

A **Button** module (FR-LIB-12) gives a performance control for this. Its panel has one large button, and its output is a gate. In toggle mode, each press flips the gate, like Bitwig's Button modulator; in momentary mode, the gate is high while held. Patch a toggle Button into the run input, put the Button on the front panel, and the performer starts and stops the piece from there.

*Why the run input is a gate, not a trigger:* a level cannot drift out of step. After a patch reload or a missed pulse, a toggle trigger could leave the clock stopped when the pad shows "on". With a gate, the input is always the truth.

## Signals derived from the transport

**Status:** Implemented. The rate phase row is the Clock module's phase ([#74](https://github.com/brylie/LoomDSP/issues/74)), through `TransportInfo::phase_at`.

| Signal | Value |
|---|---|
| Beat phase | `fract(position / beat_length)`, with `beat_length = 4 / denominator` quarter notes |
| Bar phase | `fract(position / quarters_per_bar)`, with `quarters_per_bar = numerator × 4 / denominator` |
| Rate phase | `fract(position / rate_in_quarters)`, for a Clock module's rate |
| Playing | gate: 1.0 while playing, 0.0 while stopped |

A beat is the note value of the bottom number: a quarter note in 4/4 and 3/4, an eighth note in 6/8 and 7/8, a half note in 2/2. So a bar always holds the top number of beats (`beats`), and the beat phase wraps that many times in each bar. *Why:* it is what the time signature says, and what a musician counts. A beat of a fixed quarter note would give 3.5 beats to a bar of 7/8 and a beat light that drifts off the bar line. The tempo stays in quarter notes in every time signature, as MIDI clock and most hosts count it, so changing the bottom number changes how fast the beats come, not how fast quarter notes do.

**The beats of a bar fall in groups** (module designer, 2026-12-18, for the Transport's bar face). `TimeSignature::starts_group` gives the first beat of each group:

- Over 2 or 4, and every signature the rules below leave out: each beat on its own.
- Over 8 or 16, a top number of 6 or more that 3 divides is compound, in groups of 3: 6/8 is 3 + 3, 9/8 three 3s, 12/16 four 3s.
- Over 8 or 16, another odd top number of 5 or more is additive, in 2s with one 3 at the end: 5/8 is 2 + 3, 7/8 is 2 + 2 + 3, 11/8 is 2 + 2 + 2 + 2 + 3.

*Why:* these are the usual defaults a musician counts, and a sixteenth pulse groups as an eighth does. A meter grouped another way, such as 7/8 as 3 + 2 + 2, would need a grouping parameter of its own, which the Transport does not have.

Every phase is computed from the absolute position, never by adding up steps. *Why:* phases stay aligned with bar 1 after a stop, a tempo change, or a host jump, and two modules that compute the same rate always agree.

Phases are computed in `f64` and converted to `f32` last. A phase that rounds to 1.0 in `f32` becomes 0.0. *Why:* a phase is always in [0, 1). The wrap then comes less than one `f32` step early, far less than one sample.

## Default inputs

**Status:** Implemented, including the clock mark ([#103](https://github.com/brylie/LoomDSP/issues/103)).

A module can declare a **default** for any input. The default is used while nothing is connected.

| Default | Meaning |
|---|---|
| Value | A fixed number. Most inputs use 0. |
| Bar phase, beat phase | The transport's phase. |
| Playing | The transport's play gate. |
| Transport reset | A trigger on the first frame after the transport returns to bar 1 by a reset or a MIDI Start, on the same frames as the Transport's `reset` output ([Transport details](#transport-details)). A `reset` input reads it ([below](#an-unpatched-reset-follows-the-song)). *Why:* a transport reset is a reading of the transport, like the other transport defaults, so an unpatched input follows it with no hidden cable (ADR-0043). |
| Own phase | The module runs its own phase. An oscillator does this from its pitch ([oscillators](oscillators.md), rule 8). |

- Connecting a cable replaces the default for that module. Removing the cable brings it back.
- An input that is following the transport shows a small clock mark next to the port ([the mark](panels.md#clock-mark-on-transport-inputs)). *Why:* behaviour without a cable must still be visible.
- The engine computes each transport signal once per block into a shared buffer, and points unconnected inputs at it. *Why:* hundreds of synced modules cost one buffer, not hundreds.
- The default is part of the module's static descriptor. It does not change with the module's parameters. A module whose mode picks another source, such as Euclidean Rhythm's Clock mode, ignores the default in that mode; a cable in that input still drives the module in every mode ([ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)). *Why:* the compiler binds inputs when the patch changes, not when a parameter moves, so binding stays off the audio thread.
- `PortIo::is_connected` still reports cables only. An input that follows its default reports false. *Why:* a module can still tell whether the user patched something, for example to show it or to pick a different behaviour.

Examples: Audio Cycle and Phrase Sequencer default their bar phase input to the transport (FR-LIB-20). [Note Cycle](note-cycle.md) runs its own phase, one turn for each phrase, in time with the transport. Phase Ratio defaults its phase input to bar phase (see Phase Ratio details).

### An unpatched Reset follows the song

**Status:** Agreed (Brylie, 2026-12-24, [ADR-0105](../adr/0105-an-unpatched-reset-follows-the-song.md)). Built.

- **The default of a `reset` input is the transport reset** on every module that steps through a pattern, counts, or draws from a seeded sequence. So a return to bar 1 starts them all again, with no cable. *Why:* a song that starts from the top then plays the same each time.
- **The Start and Reset Hub reads it too,** and passes it on.
- **A sub-patch's own `reset` jack, with no cable, does what the jacks behind it do** ([flattening rule 8](sub-patches.md), [ADR-0043](../adr/0043-unpatched-means-normalled.md)).
- **Five modules keep a default of 0:**
  - **Phase Generator and LFO.** Each is heard as it moves, so a restart in the middle of a cycle clicks. An LFO that follows the bar is in line with bar 1 already.
  - **Clock Quantise, Repeater, and Gate Shaper.** Each holds events, and a restart drops them. A launch made while the song is stopped must still play on bar 1.
- The Transport's own `reset` is a switch jack: a cable takes over from its button (ADR-0076).
- **To keep a module going over a return to bar 1,** patch a Constant at 0 into its `reset`. Note Cycle and Phrase Sequencer go back all the same, because their place is the song's position ([Phrase Sequencer](phrase-sequencer.md#the-place), rule 4).
- **Only a return to bar 1 resets.** A new time signature or a new song position does not, though both are jumps.
- **The reset comes before a trigger on the same frame,** so a clock on bar 1 plays the first step, not the second ([edges](p2-modules.md#rules-for-all-modules-here)).
- **A new module with a `reset` input follows this rule,** and its spec gives the reason when it does not. A test lists every `reset` input with its default (`every_reset_input_has_a_decided_default`).

Acceptance criteria:

- [x] Every `reset` input in the registry reads the transport reset, or is listed with the reason it does not (`every_reset_input_has_a_decided_default`).
- [x] With no cable, each of these modules plays over a return to bar 1 exactly what it plays with a trigger on that frame in `reset`, at block sizes 1, 77, and 512 (`a_return_to_bar_1_is_a_trigger_in_reset`).
- [x] A Counter, a Clock Divide, and a Random on a beat clock play the same from bar 1 after a return as they did from the first start, and a Constant at 0 in `reset` keeps the Counter going (`a_song_from_the_top_plays_the_same`).
- [x] A new time signature resets none of them (`a_new_time_signature_resets_nothing`).
- [x] An empty `reset` jack on a sub-patch tile does what the empty jacks behind it do, so Scale Melody and Changing Melody play their line again from bar 1 (`an_unpatched_reset_on_the_tile_follows_the_song`).

## Modules

**Status:** Clock ([#74](https://github.com/brylie/LoomDSP/issues/74)), Clock Divide ([#48](https://github.com/brylie/LoomDSP/issues/48)), the trigger of a phase module, Button ([#75](https://github.com/brylie/LoomDSP/issues/75)), Phase Ratio ([#31](https://github.com/brylie/LoomDSP/issues/31)), Transport ([#73](https://github.com/brylie/LoomDSP/issues/73)), Phase Split, Phase Span, Clock Quantise, and Start and Reset Hub ([#989](https://github.com/brylie/LoomDSP/issues/989)) are Implemented. See their details below the table.

| Module | Inputs | Outputs | Parameters | Behaviour |
|---|---|---|---|---|
| **Transport** `core.clock.transport` | run (gate), reset (trigger) | bar phase, beat phase, playing (gate), bar (trigger), beat (trigger), jump (trigger), reset (trigger) | tempo, numerator, denominator, run, reset (transient) | Exactly one per patch, and cannot be deleted. Its panel controls the transport (see above). Jump fires when the position moves by anything other than normal playback (a reset, a host loop). Reset fires only when the transport returns to bar 1 by a reset or a MIDI Start. |
| **Clock** `core.clock.clock` | none | phase, trigger, gate | note length, gate width, swing | A phase at a musical rate: 4 bars, 2 bars, 1 bar, 1/2, 1/4, 1/8, 1/16, 1/32, each straight, dotted, or triplet. Trigger fires on each wrap. Gate is high for the first part of each cycle (gate width, 1 to 99 percent). Swing makes the second cycle of each pair late. |
| **Button** `core.control.button` | none | gate | mode (toggle, momentary), on, hold (transient) | A large button. Toggle flips `on` on each press and the gate is `on`. Momentary holds `hold` high while the button is held and the gate is `hold`. |
| **Clock Divide** `core.clock.divide` | trigger, reset (transport reset) | trigger | N (1 to 64), offset (0 to N minus 1) | Counts rising edges. With Offset 0 it fires on the first trigger after the start or a reset, then every N: triggers 1, N + 1, 2N + 1. Offset makes each firing later: with N 4 and Offset 3 it fires on the 4th, 8th, and 12th trigger. Offset N minus 1 fires on the Nth trigger, once per whole group. |
| **Phase Ratio** `core.phase.ratio` | phase (bar phase), reset (transport reset) | phase, trigger | multiply (1 to 16), divide (1 to 16) | Scales a phase by multiply ÷ divide, and stays locked to it. Divide counts the input's wraps from the first cycle or the last reset, so a divide of 2 wraps once every two input cycles. With no cable it follows the bar and counts bars. |
| **Clock Quantise** `core.clock.quantise` | trigger, phase (bar phase), clock, reset | trigger, gate | source (Notes, Phase, Clock), note length, steps (1 to 64) | Holds an event until the next grid point: a note length, a step of a phase, or a clock. See Clock Quantise details. |
| **Phase Split** `core.phase.split` | phase | part phase, part, phase 1 to 8, trigger | parts (2 to 8) | Divides each cycle into equal parts, with a phase for each part that runs 0 to 1 across it and reads 0 outside it. See Phase Split details. |
| **Phase Span** `core.phase.span` | start | phase, trigger, end, bar | mode (Repeat, Once), bars (1 to 64) | A phase over a number of bars, again and again from bar 1, or once from a trigger, with a trigger at each start and end and the bar inside the span. See Phase Span details. |
| **Start and Reset Hub** `core.clock.start-reset` | run (play gate), reset (transport reset) | run, start, stop, reset | delay (0 to 10 s) | Turns a run gate and a reset into start, stop, and reset triggers for many modules, and resets them all once, a set time after it starts. See Start and Reset Hub details. |

*The `phase` input of Phase Ratio reads the bar phase when unpatched.* Why: a phase input held at 0 never wraps, so the module would do nothing on its own. On the bar phase, it makes a cycle locked to the bar, and its Trigger gives several triggers per bar.

*Why both Clock Divide and Phase Ratio:* triggers are events, for counting and arrangement logic (ADR-0012). Phases are continuous, for anything that should move smoothly and in sync: LFOs, sequencers, cycles. Each domain needs its own divider. Phase Ratio also gives polyrhythm: multiply 3, divide 2 plays three against two.

*Why a phase module has a Trigger:* it is how to multiply a clock. Phase Ratio multiplies a phase, and its Trigger fires at the start of each cycle of the result, for example to drive a Clock Divide or an envelope. A multiplier that reads triggers would have to measure the time between them and guess when the next one comes. It would stumble on the first trigger and whenever the tempo changes. A multiplied phase is computed from the input, so it never guesses and stays locked.

Trigger outputs are high for one sample, and trigger inputs count rising edges ([ADR-0007](../adr/0007-polymorphic-signal-model.md#triggers)).

### Transport details

**Status:** Implemented ([#73](https://github.com/brylie/LoomDSP/issues/73)). Code: `core.clock.transport` in `kudelma-modules/src/transport.rs`; `TRANSPORT_MODULE`, `TRANSPORT_GRID`, and `TransportRequest` in `kudelma-core/src/transport.rs`; `ModuleRole::Transport` and the registry check for its Run gate input. The engine reads the role and calls `Module::transport_request`. `Controller` and `Patch::load_into` enforce the singleton rules. These details were settled while building the module.

- **Names.** Inputs `run` (gate) and `reset` (gate, rising edges). Outputs `bar_phase` (label "Bar phase"), `beat_phase` ("Beat phase"), `playing`, `on_bar` ("On bar"), `on_beat` ("On beat"), `jump`, and `reset` ("Reset"). *Why the full labels:* a key and its label use the same words (ADR-0076). Parameters `tempo` (20 to 300 BPM, default 120, not smoothed), `beats` (label "Beats per bar", 1 to 32, default 4), `beat_unit` (label "Beat unit", a choice: 0 "1", 1 "2", 2 "4", 3 "8", 4 "16"; default 2, so 4/4), `run` (0 or 1, default 1), and `reset` (0 or 1, transient). *Why a choice for the denominator:* only powers of two up to 16 are valid, and a choice cannot hold another value.
- **Panel** (Brylie's decision, 2026-12-18, with the module designer's brief). 12 by 10 grid units, beside the ports: the bar face on top, 4 units high ([module faces](module-faces.md#the-bar-form)); under it the Run button, 3 units wide, and the tempo number, 9 units wide; under them a number for beats per bar, a select list for the beat unit, and the Reset button, 4 units each. It has no Beat light: the bar face shows the beat. The face stands for the `beat` display, so the exposure picker still offers it, and a surface draws it as a light. On the tile the beats per bar number and the beat unit list are [joined boxes](panel-widgets.md#joined-boxes): one caption, "Time", over both, with "/" between them, so they read "4 / 4" as a musician says it (module designer, 2026-12-19); the hover text, the inspector, and a screen reader keep the whole labels, "Beats per bar" and "Beat unit". Reset is a button with no mode parameter, `Widget::momentary`: it is always momentary, and holds its own parameter. *Why a new widget form:* the Button module's widget needs a mode parameter, and a reset that could latch would never fire again. Display values: `running` (1 while the transport runs), `beat` (a trigger, which the face stands for), and `place`, which the bar face reads: the bar from 0, plus the bar phase, at the block's last frame. *Why one value:* each display value is its own atomic, so a bar number and a phase read apart could come from two blocks, and at a bar line the face would show the new bar with the old phase. In `f32` the phase keeps 1/512 of a bar up to bar 16384, which is hours of music at any tempo.
- **How it drives the engine.** Before each block, the engine asks the module for a `TransportRequest` and applies it: time signature, tempo, running, then reset. The module asks only for changes, so a new module asks for all of its settings once (a loaded patch sets the transport), and later only what moved. *Why changes only:* a cable removed from `run` must leave the transport as it was, and `Controller::set_tempo` and its siblings still work for a patch without a Transport.
- **Parameters apply at the next buffer,** as any parameter does. Edges on the inputs wait for the grid: a block on the grid ([`TRANSPORT_GRID`], 32 frames) applies them (rule 11). Only base values count: an assignment on a Transport parameter does nothing yet.
- **Reset** fires on the press (0 to 1), not on release. A rising edge on the `reset` input does the same, on the grid.
- **Run.** While `run` has a cable, its level decides: the first frame after connecting, and each change after it, are applied on the grid. Changes to the Run parameter are not sent then. A new Transport module (a loaded patch, or an engine rebuilt for another device) with a cable on `run` stops the transport before its first block, and the gate then starts it on the grid. *Why:* the module has not read the gate yet, and running until the first grid step would move the position and fire bar 1 with the gate low. The engine tells the module about the cable through `Module::transport_request`. The Run toggle shows the `running` display value while the cable is there. When the cable goes, the app sets Run to the state the input left, so the toggle shows the truth and the next click starts or stops. Space flips Run (an undo step, like a click), and does nothing while a cable drives it.
- **Bar and beat triggers** use `WrapDetector` on the bar and beat phases, as the Clock does: they fire only while playing, and a stop or a jump starts the rule afresh, so a reset fires bar 1 once and a jump fires no skipped bars (rule 8). In normal playback they fire on the same frames as the Trigger of a phase module that reads the phase outputs. **Jump** fires on the first frame of a call that `jumped`, running or stopped. **Reset** fires on the first frame of a call that `was_reset`, running or stopped: a reset (the Reset button, the `reset` input, `Controller::reset_transport`) or a MIDI Start, which plays from the top. A MIDI Continue plays on from where it stopped, so it fires neither. A time signature change, a Song Position Pointer, and a resync after clock loss fire Jump only. *Why a trigger of its own:* a patch that should start again from its first part on Reset, such as an arrangement, cannot tell a reset from a new time signature by Jump alone.
- **One per patch.** `Controller::add_module` refuses a second (`SecondTransport`), and `remove_module` refuses the one there is (`TransportCannotBeRemoved`). `Patch::load_into` fails on two, naming both, and adds one to a patch that has none, with a load note. A new or generated patch in the app gets one. Copy, cut, and duplicate leave it out, and Delete skips it. All example patches have one.
- **A panic** keeps the transport and the module's settings; it clears only the edge detectors and the beat trigger.

### Clock details

**Status:** Implemented ([#74](https://github.com/brylie/LoomDSP/issues/74); swing, [#1027](https://github.com/brylie/LoomDSP/issues/1027); one gate, decided by Brylie on 2026-12-13). Code: `core.clock.clock` in `kudelma-modules/src/clock.rs`, `TransportInfo::phase_at` and `TransportInfo::swing_at` in `kudelma-core`, and `warp::skew_at_corner` in `kudelma-dsp`. These details were settled while building the module.

- **Parameters.** `note` (label "Note length") is a choice of 24, the shared note lengths, in this order from 0: 4 bars, 2 bars, 1 bar, 1/2, 1/4, 1/8, 1/16, 1/32, each as straight, then dotted, then triplet ("4 bars", "4 bars dotted", "4 bars triplet", "2 bars", and so on). The default is 1/4 (12). `width` (label "Width", since "Gate width" is cut under a knob) is a share from 0.01 to 0.99, shown as 1 to 99 percent, default 0.5, not smoothed. *Why one choice, not a length and a feel:* the table lists two parameters, and one knob reaches every rate. `swing` (label "Swing") is a share from 0.5 to 0.8, shown as 50 to 80 percent, default 0.5, not smoothed (see Swing below). Both are saved as shares (ADR-0076, rule 1), so the Clock is at version 2.
- **Lengths in quarter notes.** A bar rate is a number of bars, so it follows the time signature: 1 bar in 7/8 is 3.5 quarter notes. A note rate is a fraction of a whole note and does not: 1/4 is one quarter note in any metre. Dotted is 3/2 of straight, triplet 2/3.
- **Phase** is `TransportInfo::phase_at(i, rate_in_quarters)`: the rate phase above, counted from position 0. *Why from position 0:* every rate meets bar 1, and a 1-bar Clock gives the bar phase bit for bit.
- **Trigger** uses `WrapDetector` on the phase, so the Trigger of a Phase Generator that follows the Clock's phase fires on the same frames. It fires only while the transport runs. When the transport is stopped, when the position jumps (a reset or a time signature change, rule 10), or when the rate changes, the detector starts afresh: the next playing frame fires only when its phase is exactly 0. So:
  - a reset fires once on bar 1, whether it came while playing or while stopped (then it fires on the first frame after the start);
  - starting again where a stop left off, in the middle of a cycle, fires nothing;
  - a jump or a rate change that lands in the middle of a cycle fires nothing, even when the phase moves by more than half a cycle. *Why:* rule 8, and a knob turn must not fire a stray beat.
- **Gate.** The `gate` output rises only on a frame where the wrap detector fires: a playing frame where the phase wraps, or the first playing frame at exactly 0 after a reset, a start, a jump, or a change of rate. It falls on the first later frame where its phase is at least the gate width, and on the first stopped frame. So the gate is high on its wrap frame even when the cycle is so short that the phase is already past the width there, and a short cycle still gives a gate of at least one frame. While the transport is stopped the gate is low, and the Fired light does not flash for the fall. The phase output keeps its stopped position.
  - *Why:* a gate that went high in the middle of a cycle, after a start, a jump, or a turn of a knob, would give a stray note to the envelope it drives (rule 8). From bar 1 the gate gives the same frames as the earlier rule, "high while the phase is below the width".
  - *Why a stop lowers the gate:* a stop is a note-off. An envelope on a gate held high through a stop would sit in its sustain, and get no new note when the transport starts again. With the gate low, the first playing frame at bar 1 is a real rise, as a sequencer's stop and a hardware clock's stop give.
- <a id="one-gate"></a>**One gate.** The Clock has one gate, and no gates at other rates. Decided by Brylie on 2026-12-13: "I believe the clock gates 2 to 4 can be split out, and we have a clock divider. And since we have a multi-out, we don't need multiple outputs. Like I can run multiple wires from one output of the clock, I think." *Why:* a module does its job once ([ADR-0081](../adr/0081-a-module-does-its-job-once.md)), and every Clock counts from the same bar 1, so copies are already locked to one another. One output feeds any number of cables. Other rates come from other modules:
  - a gate every N beats: the trigger into Clock Divide;
  - a faster rate: a second Clock at a shorter Note length, with its own swing;
  - any whole-number ratio, such as 5 times or 1/3: Phase Ratio on the Clock's phase, and its Trigger.
- **Swing.** The swing is the share of each pair of cycles that the first cycle takes: 50 is even, two thirds (about 67) is 2:1, the triplet feel, and 80 is 4:1.
  - *Pairs.* The cycle grid counts from position 0, with or without swing. Only the numbering of the pairs restarts at each bar line: the cycles that start inside a bar are numbered 0, 1, 2, and so on from the first one, and cycles 0 and 1 form a pair, then 2 and 3. A cycle whose partner would start in the next bar plays straight. So every bar line on the cycle grid stays on it, the third quarter note of a bar of 3/4 is straight, and a cycle of a bar or longer is never swung. A time signature change is a jump, so the numbering follows the new bars at once.
  - *The phase.* Across a pair, a place `u` runs from 0 to 1. With a swing share `s`, the first cycle's phase is `u / s`, and the second's is `(u - s) / (1 - s)`. This is the Warp module's skew with its corner at `s` (`kudelma_dsp::phase::warp::skew_at_corner`), so a swung Clock and Warp's skew agree. The sums are in `f64` and the phase is rounded to `f32` once, last. A straight cycle's phase is the rate phase above.
  - *Bit for bit at 50.* While the swing is exactly 50, the phase is the rate phase from `TransportInfo::phase_at`, the same call as without swing, so a Clock with no swing gives what it gave before swing existed.
  - *Held per pair.* The Clock reads its swing once, on the first frame of each pair, and holds it for the pair. It reads it again on the first frame after a jump or a change of rate. While the transport is stopped, it reads the swing on every frame, so the phase output follows the Swing knob, and the first playing frame reads it again. *Why:* within a pair the phase then only rises, an LFO on swing gives exactly one wrap per cycle, and the frames are the same at any block size. A change of swing never re-arms the wrap detector.
  - *Under a limit.* When the transport holds its position below the next MIDI clock pulse, a swung phase is held below 1 as the rate phase is (`TransportInfo::swing_at`).
  - *A fixed ratio.* Players swing less at fast tempi and more at slow ones. The Clock keeps the ratio the knob sets at every tempo; a modulated swing can follow the tempo.
  - *Sources:* A. Friberg and A. Sundström, "Swing Ratios and Ensemble Timing in Jazz Performance: Evidence for a Common Rhythmic Pattern", *Music Perception* 19(3), 2002, pages 333 to 349: jazz drummers' ratios run from near 1:1 at fast tempi to about 3.5:1 at slow ones, and are near 2:1 only at medium tempi, hence a range up to 4:1. H. Honing and W. B. de Haas, "Swing Once More", *Music Perception* 25(5), 2008, pages 471 to 476: the ratio changes with the tempo. The explainer is [Phase and cycles](../learn/phase-and-cycles.md#swing).
- **Panel.** 12 by 7 grid units: the phase ring, then a row with the Note length, Width, and Swing knobs, and the `fired` trigger lamp beside the Trigger jack, as on Clock Divide ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)). The Note length knob is captioned "Note" on the tile, which has no room for the whole label; the hover text, the inspector, and a screen reader keep "Note length". Display value: `fired` (label "Fired"), a trigger light that flashes on each trigger.
- **No phase input.** Clock always reads the transport. To follow a bent or scaled phase, patch it into Phase Ratio, and take its Trigger ([#110](https://github.com/brylie/LoomDSP/issues/110)).

#### Acceptance criteria: swing and one gate

- [x] With the swing at 50, the phase is `TransportInfo::phase_at` bit for bit, at many positions and rates, in 4/4, 3/4, and 7/8 (`swing_50_is_phase_at_bit_for_bit`).
- [x] A swing share of exactly two thirds starts the second cycle of each pair at two thirds of the pair (`a_swing_of_two_thirds_is_two_to_one`).
- [x] In 3/4 at 1/4 the third beat of each bar is straight, and every bar line stays on the grid; the same holds in 7/8 at 1/8 and at a triplet rate (`swing_pairs_restart_at_each_bar_line`).
- [x] An LFO on `swing` gives exactly one trigger and one gate rise per cycle over 30 bars at 1/16, on the same frames at block sizes 1, 77, and 512 (`modulated_swing_gives_one_wrap_per_cycle`, `clock_swing` reference render).
- [x] A rate change and a jump in the middle of a cycle raise no gate, even when the phase moves by more than half a cycle (`a_change_mid_cycle_raises_no_gate`).
- [x] A swing change in the middle of a pair leaves the phase as it is until the next pair's first frame, and moves it from there (`a_swing_change_waits_for_the_next_pair`).
- [x] At a cycle under 17 frames, not a whole number of frames, with a width of 1 percent, the gate is high on its wrap frame and low on the next frame where the phase is at least the width (`short_cycles_still_give_a_gate`).
- [x] The Clock has three outputs and one light, and its tile is 12 by 7 (`the_descriptor_entries_are_as_the_spec_says`). The `clock_swing` reference render keeps the phase, trigger, and gate it had with four gates, bit for bit.
- [x] Under a transport limit, a swung phase holds below 1 (`a_swung_phase_holds_below_one_at_a_limit`).
- [x] The existing `clock` reference render is unchanged.

### Clock Divide details

These details were settled while building the module.

- **Names.** The input is `clock` ("Clock"), as every input that moves a count one step (ADR-0075). The parameters are `division` ("Division", default 2) and `offset` (default 0). Both are whole numbers. Below, N is the Division.
- **The first clock fires.** Counting from 0 at the first clock after the start or a reset, clock `k` fires when `k >= offset` and `k - offset` is a multiple of N. *Why:* every module a clock moves one step at a time plays its first step on the first clock after a reset (Counter, Selector, Euclidean Rhythm, Scale and Tuning), so a divided clock lines up with the downbeat, as is usual for clock dividers.
- **Offset above N minus 1.** The `offset` parameter ranges from 0 to 63, because a parameter's range is fixed in the descriptor. An offset of N or more counts as N minus 1. *Why:* Offset N minus 1 fires on the Nth trigger, so it counts whole groups ("loop twice, then move on"); lowering N keeps that meaning.
- **Reset and trigger on the same frame.** The reset comes first, so that trigger is the first one after the reset; at Offset 0 it fires. *Why:* a loop's end trigger and a section reset often arrive together, and the new section must start counting at once.
- **Changing N.** The module counts every trigger since the reset, not the count modulo N. So after changing N, it fires as if N had been set at the reset.
- **No latency.** The output fires on the same frame as the input trigger.
- **The face** shows the group as a row of cells with the clock that goes through in yellow, and the clock it counted last ([module faces](module-faces.md#counting-pulses)). The panel is 12 by 7 grid units: the face, then the Division and Offset numbers. *Why:* two numbers do not show that one clock of each group goes through, or which.

### The trigger of a phase module

**Status:** Implemented ([#1349](https://github.com/brylie/Kudelma/issues/1349)). Code: `CycleStart` in `kudelma-modules/src/phase/cycle.rs`.

Every module that gives a phase has a `trigger` output, "Trigger", with a lamp beside its jack. It fires on the first frame of each cycle.

- **One rule.** The trigger fires when the phase coming in carries the output past the start of its cycle, forward or backward. A turned knob, a changed choice, or a modulated setting never fires it. *Why:* a trigger plays a note, and a player who moves a setting asked for a new shape, not for a note.
- **How it tells the two apart.** The input of the frame before and the input of this frame both go through this frame's settings, and the wrap rule compares the two results. So a setting that moves changes both alike. *The cost:* a setting that itself sweeps past the start, such as Phase Shift's Offset, can skip or repeat one trigger.
- **What counts as a wrap.** The phase jumps by more than 0.5 from one frame to the next, in either direction. *Why:* a phase moving at any rate below half the sample rate changes by less than 0.5 per frame, so only a wrap can jump that far. A small wobble does not fire.
- **Both directions.** A phase running forward wraps from near 1 to near 0. One running backward wraps from near 0 to near 1. Both start a new cycle, so both fire.
- **No latency.** The trigger is on the same frame as the output's first value of the new cycle. That frame is also the end of the old cycle, so this is the same frame an end-of-cycle trigger marks.
- **The first frame** fires only when the phase is exactly 0. *Why:* a phase that starts on a bar line marks bar 1, but a module added halfway through a cycle must not fire. A cable that goes in or out makes a first frame too.
- **Jumps.** A reset to 0 from above 0.5, or any other jump of the input by more than half a cycle, looks the same on the cable as a wrap, and fires once. A smaller jump does not fire.
- **A phase that is not finite** fires nothing, and the next good phase is compared with the last good one.
- **With no cable, it marks the bars.** The `phase` input of Phase Ratio, Phase Shift, Phase Warp, Phase Mirror, and Phase Split reads the bar phase. While the transport is stopped, the trigger stays low. After a stop or a jump, wrap detection starts afresh, as the Transport's own bar trigger does (rule 8). So at their defaults, all of these but Phase Split fire on exactly the frames of the Transport's `on_bar`. With a cable, none of this applies: the module watches whatever phase it gets, running or stopped.
- **Each voice has its own trigger.** *Why:* each voice of a phase cable starts its cycles at its own time.
- **Crossings and turnarounds.** To fire when a phase passes another position *p*, set Phase Shift's Offset to *-p* and use its Trigger. A ping-pong phase never wraps, so Phase Mirror's Trigger comes from its input. [Phase and cycles](../learn/phase-and-cycles.md#phases-that-never-wrap) explains both with examples.
- **A phase with no trigger beside it,** such as the LFO's `phase` or a sound file's position, goes into the [Phase Generator](oscillators.md#the-phase-generator), whose Trigger fires on its wraps.
- **Shared rule.** The wrap rule lives in `kudelma_core::signal::WrapDetector`. Every trigger that marks the end of a cycle uses it. *Why:* they must all agree on where a cycle ends.

| Module | Its trigger fires when | Note |
|---|---|---|
| Phase | its phase wraps, and on each Reset | A reset starts a cycle |
| Phase Ratio | its output wraps | A Reset on a wrap of the input starts a cycle. One in the middle of a cycle fires nothing by itself |
| Phase Shift | its output wraps | Offset is the place in the input's cycle where it fires |
| Phase Warp | its output wraps, on the same frame as the input | |
| Phase Mirror | its **input** wraps | The output comes back to where it began, so it never wraps. The input's wrap is where the way out starts, at any Turn |
| Phase Split | `part_phase` wraps: each part starts | The input's own cycle has a trigger where it was made |
| Clock to Phase | a clock trigger starts a cycle: every one from the second on | It fires even when the clock doubles its speed, where the wrap rule alone would miss it |
| Phase Wrap and Fold | the input passes a whole number | A jump in Wrap, a bounce in Fold. It never fires on the first frame, so an unpatched module is silent |

Clock, Phase Span, and Transport have the jack too, by their own rules. Coupled Phases has one per phase, Fire 1 to Fire 4. The LFO has none: it is a modulator, and its `phase` goes into the Phase Generator.

### Phase Ratio details

**Status:** Implemented ([#31](https://github.com/brylie/LoomDSP/issues/31)). Code: `core.phase.ratio` in `kudelma-modules/src/phase.rs`.

- **Default input.** The `phase` input defaults to bar phase. Unpatched, Phase Ratio runs with the transport, and its Trigger fires at the start of each scaled cycle. *Why:* a constant phase never wraps, so a value default would make an unpatched Phase Ratio output a flat 0 at every ratio.
- **With no cable, Divide counts bars from bar 1.** While `phase` reads its default, on the module's first frame, on a jump (frame 0 of a call that jumped: a transport reset or a time signature change), and on the frame a cable is pulled, the count of wraps takes the transport's bar number, from 0 for bar 1 (`TransportInfo::bar_at`), and the next frame is compared with this one's phase only. The bar number and the bar phase come from one `f64` quotient, so they agree at a bar line. The `reset` input still starts the count at 0. *Why:* the output then lines up with the song position: 0 right after a transport reset, and the same as a Clock of `divide` bars when the module is added mid-song or the time signature changes. Counting from the module's first frame would put a module added in bar 7 half a cycle away from one that was there from bar 1.

### Clock Quantise details

**Status:** Implemented ([#989](https://github.com/brylie/LoomDSP/issues/989), MT-CLOCK-04). Code: `core.clock.quantise` in `kudelma-modules/src/clock/quantise.rs`; its Notes grid is the Clock's, and its Phase grid is Euclidean Rhythm's step rule, shared in `gate/step_follower.rs`.

Holds an event until the next grid point, so a launch lands on the beat or the bar.

| | |
|---|---|
| Inputs | `trigger` (gate, default 0): the event to hold. `phase` (phase, default **bar phase**): the grid in Phase mode. `clock` (gate, default 0): the grid in Clock mode. `reset` (gate, default 0). |
| Outputs | `trigger`, `gate` |
| Parameters | `source` ("Source"): 0 Notes (default), 1 Phase, 2 Clock. `note` ("Note length"): one of the Clock's 24 note lengths, default 1 bar. `steps` ("Steps"): grid points per cycle of the phase, whole number 1 to 64, default 1. The module is at version 2 ([ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md)). |
| Panel | 15 by 3 grid units: a select list for `source`, then a select list for `note` in Notes or a number for `steps` in Phase, in one place ([a shared place](panels.md#a-shared-place)), and neither in Clock, and a `waiting` light, with the trigger lamp `fired` beside the Trigger jack ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)). *Why Waiting stays on the panel:* no output is high while an event waits, so beside a jack it would say something false. *Why Note length is a list:* a note length is a named choice, and a list and a number are both boxes, so the captions stand on one side and Source does not move up or down when the mode changes (module designer, 2026-12-25). No face yet: it takes the Event lanes face ([#951](https://github.com/brylie/LoomDSP/issues/951)). |

- **Notes.** A grid point is each frame where a Clock at that note length, with no swing, fires its trigger. So an event held at 1/8 lands with a Clock at 1/8. The grid follows the transport: it has no point while stopped, and after a stop or a jump the first playing frame is one only at exactly the start of a note. A change of `note`, or of `source`, makes no grid point by itself. *Why Notes is the default:* "to the next quarter note" is how a player says it, and 4 steps of the bar give that only in 4/4. At 1 bar the grid is the bar line.
- **A grid point in Phase and Clock.** In Phase mode, a grid point is a frame that enters one of the phase's `steps` steps, `floor(phase × steps)`, by Euclidean Rhythm's rule ([Euclidean rhythm](p2-modules.md#euclidean-rhythm-mt-gate-02)). So with no cable and `steps` 1 the grid is the bar line, and `steps` 4 in 4/4 is each beat. With no cable, there is no grid point while the transport is stopped, and after a stop or a jump the first playing frame is a grid point only at bar phase exactly 0. In Clock mode, each rising edge on `clock` is a grid point.
- **A cable in `phase` wins over Source.** It sets the grid in every mode, with `steps` ([ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)), as on Euclidean Rhythm. Source then still shows its choice, and the inspector, the hover, and the screen reader say "Not used while a phase cable is connected" for Source, Note length, and Clock, as for every switched input. In Notes and Clock the tile hides Steps, which then plays, and the inspector still lists it, as on the LFO with Cycles. *Why:* which controls show follows the saved choice, which cannot see a cable. Source picks the grid only while `phase` has no cable.
- **The output gate is the input sampled at grid points.** At each grid point, `gate` becomes high if the input is high now or rose since the last grid point, and low otherwise. Between grid points it holds. *Why:* one rule covers a short trigger, which is never lost and gives one grid step of gate, and a held launch button, whose end lands on the grid too.
- **`trigger`** fires at a grid point when the input rose since the last one, or when `gate` rises. So two launches in two grid steps give two triggers, while `gate` stays high across both.
- **An event on a grid frame passes at once**, with no wait. Several rises before one grid point give one trigger.
- **On one frame:** `reset`, then the input's edge, then the grid point. So a reset and a new trigger on one frame still hold the new trigger.
- **`reset`** drops a held event and sets `gate` low, with no trigger.
- **While stopped,** a held event stays held, since the bar phase does not move, and passes on the first grid point after the start. So a launch pressed while stopped plays on bar 1 after a reset. `gate` holds while stopped.
- **Timing** comes from the phase, and with no cable from the transport's position through `position_at` (rule 5), so the frames are the same at every block size, across a tempo change too.
- **Lights.** `waiting` is lit while an event waits. `fired` flashes with `trigger`.

### Phase Split details

**Status:** Implemented ([#989](https://github.com/brylie/LoomDSP/issues/989), MT-PHASE-06). Code: `core.phase.split` in `kudelma-modules/src/phase/split.rs`.

Divides each cycle of a phase into equal parts, and gives each part a phase of its own.

| | |
|---|---|
| Inputs | `phase` (phase, default **bar phase**) |
| Outputs | `part_phase` ("Part phase"), `part_number` ("Part number"), `phase1` to `phase8` ("Phase 1" to "Phase 8"), all phases, and `trigger` ("Trigger"), the start of each part |
| Parameters | `parts` ("Parts"): whole number 2 to 8, default 4 |
| Panel | The phase ring, and a number for `parts`. |

- **The part.** With `p` the input wrapped to 0 to 1 and `N` the parts, the part is `k = floor(p × N)`, at most N − 1. A phase that is not finite reads as 0.
- **The part's phase** is `p × N − k`, worked out in `f64` and rounded to `f32` last. A value that rounds to 1 becomes 0. It goes to `part_phase` always, and to output `phase{k + 1}`.
- **Every other output reads 0**, and so do the outputs above `parts`. *Why 0:* a wrap detector on `phase{k}`, such as the Trigger of a Phase Generator that follows it, then fires once per cycle, on the frame the next part starts, which is the end of part `k`. It never fires at the part's start, because the output goes from 0 to a small value there. The one exception is its first frame: it reads a first 0 as a wrap, as it does on any phase that starts at 0. A phase has no 1 to rest at.
- **`part_number`** is `k / N`, rounded up (`kudelma_dsp::phase::fraction`), so a reader with N steps, such as Step Select, reads the right part ([a count read back from a phase](../learn/phase-and-cycles.md#a-count-read-back-from-a-phase)).
- **Only the trigger has state.** A jump in the input moves every other output with it, and there is no latency.
- **Face.** One phase ring in parts: the input goes round it, the part that plays is lit, and its number stands in the middle ([module faces](module-faces.md#the-phase-ring-as-built)). Spoken: "Phase Split. 4 parts. Input: bar phase 0.37, part 2 plays." Its handle is `parts`, at the end of the first part, and the number is its twin.
- *Why at most 8 parts:* eight outputs fit the tile. For more, Phase Ratio multiplies the phase and Step Select gives a gate per step.

### Phase Span details

**Status:** Implemented ([#989](https://github.com/brylie/LoomDSP/issues/989), MT-PHASE-07). Code: `core.phase.span` in `kudelma-modules/src/phase/span.rs`.

A phase that runs across a number of bars, again and again from bar 1, or once from a trigger.

| | |
|---|---|
| Inputs | `start` (trigger, default 0), used in Once |
| Outputs | `phase` (phase), `trigger` (trigger), `end` (trigger), `bar_number` ("Bar number", phase) |
| Parameters | `mode` ("Mode"): 0 Repeat (default), 1 Once. `bars` ("Bars"): whole number 1 to 64, default 4 |
| Panel | 13 by 7 grid units: the phase ring (one ring), a select list for `mode` and a number for `bars`, and the trigger lamps `fired` and `ended` beside the Trigger and End jacks ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)). The panel is 2 units wider than the ring needs, so "Bar number" keeps its whole word beside the lamp. |

In Repeat:

- **The phase** is `TransportInfo::phase_at(i, bars × quarters_per_bar)`: a function of the position alone, counted from position 0, as the Clock's phase is. So it has the same value at the same position after any stop, jump, or reset, and a Phase Span of 1 bar gives the bar phase bit for bit.
- **`bar_number`** is the bar inside the span, `floor(phase × bars)`, as a count rounded up (`fraction`), so Step Select with `bars` steps reads it. The phase and the bar come from one quotient (`TransportInfo::span_at`), so the bar reads 0 on the frame the span starts. *Why:* two quotients, one for the span and one for the bar, can round apart at a span start, and the bar would read the last bar for one frame while the trigger fires. Inside a span the bar follows the span's phase, so where two quotients round apart it can change one frame before a bar clock's bar line.
- **`trigger`** follows the Clock's trigger rules: it fires only while playing, and a stop, a jump, or a change of `bars` starts the wrap rule afresh, so the next playing frame fires only at exactly 0. A module added in the middle of a span does not fire.
- **`end`** fires on the frame where one span ends and the next begins, with `trigger`. At the first start after a stop or a jump no span ends, so only `trigger` fires.
- **A time signature change** is a jump (rule 10): spans are counted again from position 0 in the new bars, as the Clock's are.

In Once:

- **A rising edge on `start` starts one run** of `bars` bars, and `trigger` fires. The phase rises from 0. When the run is over, `end` fires once, and the phase waits at the last value below 1. *Why below 1:* 1 is the same place as 0, so a reader jumps back to the beginning. Before the first start the phase is 0.
- **It runs from where it started,** so a start in the middle of a bar still lasts the full number of bars. To start on a bar line, put Clock Quantise before Start.
- **The length is fixed at the start:** `bars` and the time signature are read there.
- **It moves with the transport.** The run's place is the transport's position less its position at the start, read on each frame and never added up, so a tempo change does not matter. While the transport is stopped the phase holds. A jump that is not a return to bar 1, such as a new time signature or a song position from MIDI, moves the start by the same amount, so the run goes on from where it was.
- **A start while the transport is stopped** waits at 0. The run begins, and `trigger` fires, when the transport starts.
- **A start during a run** begins it again. `trigger` fires and `end` does not. On the frame where a run is over, a start fires both.
- **A return to bar 1** (`TransportInfo::was_reset`) drops the run: the phase is 0 and waits for a start, and `end` does not fire. A start on the same frame counts. *Why:* a song that starts from the top must sound the same each time.
- **`bar_number`** counts the bars of the run, and stays at the last one.

In both:

- **A change of `mode`** fires nothing. Once then waits at 0 for a start.
- **Face.** One ring, from the transport. Spoken: "Phase Span. Span phase 0.31, from the transport."
- *Why a module of its own:* Phase Ratio with no cable and a divide of N counts bars from bar 1 too, but it counts wraps of whatever is patched into it. In Repeat, Phase Span has no count to disagree, reaches 64 bars, and gives the bar inside the span.

### Start and Reset Hub details

**Status:** Implemented ([#989](https://github.com/brylie/LoomDSP/issues/989), MT-CLOCK-05). Code: `core.clock.start-reset` in `kudelma-modules/src/clock/start_reset.rs`.

One run gate and one reset, turned into start, stop, and reset triggers for many modules, with one reset for all a set time after the module starts.

| | |
|---|---|
| Inputs | `run` (gate, normal: the play gate), `reset` (gate, normal: the transport reset) |
| Outputs | `run` (gate), `start` (trigger), `stop` (trigger), `reset` (trigger) |
| Parameters | `delay` ("Delay"): 0 to 10 s, default 0, on the time mapping |
| Panel | A number for `delay`. Each output has a lamp beside its jack ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)): `run`, a level lit while Run is high, and the trigger lamps `started`, `stopped`, and `reset`. No face. |

- **The wait.** From the module's first frame until `delay` has passed, rounded once to whole frames on the first frame, the outputs stay low and nothing fires. On the first frame after the wait, `reset` fires once; then, if `run` is high, the `run` output rises and `start` fires on the same frame. With a delay of 0 that is the first frame. *Why:* everything a hub feeds starts from its first step, together, once the patch has settled.
- **What starts the wait:** a new module instance (a loaded patch, a module added from the browser, an engine rebuilt for another device) and `Module::reset`. A live edit keeps the running instance and its state (ADR-0022), so it neither waits nor fires again. A module cannot tell a load from a device rebuild, so both wait. Panic resets every module (`Module::reset`), so after a panic the hub holds `run` low for `delay` again, then fires `reset` and, if `run` is high, `start`.
- **After the wait**, the `run` output follows the `run` input. `start` fires on its rise and `stop` on its fall. `reset` fires on each rising edge of the `reset` input.
- **On one frame**, `reset` comes before `start`, so a module that a reset sends to its first step starts there.
- **Unpatched**, `run` reads the play gate and `reset` the transport reset ([Default inputs](#default-inputs)), so with no cables the hub fires `start` and `stop` as the transport starts and stops, and `reset` on each return to bar 1. A cable in either input replaces that normal (ADR-0043).
- It never changes the transport (ADR-0015): it only reads it, through its normals.
- Reads are per frame from the inputs, so its triggers land on the same frames at every block size.

#### Acceptance criteria: clock and phase tools ([#989](https://github.com/brylie/LoomDSP/issues/989))

- [x] Clock Quantise holds a trigger to the next grid point, moves both edges of a gate to grid points, drops a waiting event on reset, steps on the clock in Clock mode, and plays a launch made while stopped on bar 1 (`a_trigger_waits_for_the_next_grid_point`, `a_held_gate_starts_and_ends_on_the_grid`, `a_reset_drops_what_waits`, `clock_mode_uses_the_clock`, `a_launch_while_stopped_plays_on_bar_one`). Its reference `quantise` runs across a tempo change, a stop and a start, and a change to 3/4, at block sizes 1, 77, and 512.
- [x] Clock Quantise's `phase` is a switched input: a cable there sets the grid in every mode (`every_mode_source_input_is_switched`).
- [x] Clock Quantise in Notes: for all 24 note lengths, in 4/4, 3/4, and 7/8, the grid points are the frames of a Clock's trigger at the same length with no swing, at block sizes 1, 77, and 512 (`a_note_length_is_the_grid_of_a_clock`). The defaults give the bar line (`the_defaults_are_the_bar_line`). A new note length or source releases nothing by itself, and neither does a jump (`a_new_note_length_releases_nothing`, `a_jump_is_no_grid_point`), and a stopped transport has no grid point (`notes_wait_while_stopped`).
- [x] Phase Split's part outputs each run 0 to 1 across their own part and read 0 outside it, a wrap detector on a part fires at its end, `part_number` reads back as its part, and a bad or large phase stays in range (`each_output_runs_across_its_own_part_only`, `a_part_wraps_at_its_end`, `the_part_reads_back_as_its_number`, `a_bad_or_large_phase_is_held_in_range`; reference `phase_split`).
- [x] Phase Span of 1 bar is the bar phase bit for bit, its value depends on the position alone, its trigger fires only at span starts and never while stopped, and `bar_number` agrees with its phase on every frame, 0 at each start (`one_bar_is_the_bar_phase`, `the_value_depends_only_on_the_position`, `the_trigger_fires_only_at_span_starts`, `a_stopped_transport_holds_and_does_not_fire`, `the_bar_agrees_with_the_phase_at_every_span_start`; reference `span_phase` across a tempo change, a stop and a start, and 3/4).
- [x] Phase Span in Once: a run of 4 bars started at bar 2, beat 3 fires `end` at bar 6, beat 3, to the frame, at block sizes 1, 77, and 512, and after it the phase never wraps by itself (`a_run_lasts_its_bars_from_where_it_started`). It keeps its length in bars across a tempo change, a stop, a turn of `bars`, and a jump (`a_run_follows_a_tempo_change`, `a_stop_holds_a_run`, `a_run_keeps_its_length`, `a_run_goes_on_over_a_jump`). A return to bar 1 drops it with no `end` (`a_return_to_bar_one_drops_a_run`), a new start begins it again (`a_new_start_begins_again`), and a start while stopped waits (`a_start_while_stopped_waits_for_the_transport`). Reference `span_once`.
- [x] Phase Span: `end` in Repeat fires with each `trigger` but the first, and a change of mode fires nothing (`repeat_ends_each_span_where_the_next_begins`, `a_change_of_mode_fires_nothing`).
- [x] The Start and Reset Hub resets and starts at once with no delay, waits `delay` and then resets and starts, passes Run and Reset on with start and stop triggers, and does not wait again after a live edit (`no_delay_resets_and_starts_at_once`, `a_delay_waits_then_resets_and_starts`, `run_and_reset_pass_through`, `a_copy_does_not_wait_again`). Its reference `start_reset` has no cables, so it plays through both normals: a stop, a start, a transport reset, and a tempo change, at block sizes 1, 77, and 512.
- [x] The transport reset default reads 1 on the first frame after a return to bar 1 and 0 otherwise, never on a time signature change, at every block size and in a feedback loop (`transport_signals_do_not_depend_on_block_size` in kudelma-core; `the_transport_reset_default_fires_once_on_a_reset` in kudelma-test).

### Button details

**Status:** Agreed ([#75](https://github.com/brylie/LoomDSP/issues/75)). Code: `core.control.button` in `kudelma-modules/src/ui.rs`, and `WidgetKind::Button` and `ButtonMode` in `kudelma-core`.

- **Parameters.** `mode` is a choice: 0 Toggle (the default), 1 Momentary. `on` is a whole number, 0 or 1, default 0, and is saved: it is the toggle's latch. `hold` is a whole number, 0 or 1, default 0, and is [transient](transient-params.md): it is never saved. The output `gate` is `on` in Toggle mode and `hold` in Momentary mode. `process` reads `mode`. *Why:* the gesture decides which parameter changes, and the module decides which one counts. Keeping the hold out of the file means a patch saved while a button is held loads with the gate low. The registry requires `mode` to be a choice from 0 to 1, and `on` and `hold` to be different parameters from it and from each other.
- **No extra threshold.** A whole-number parameter is rounded after the clamp ([modulation](modulation.md), rule 5), so the module only sees 0 or 1. The gate is that value, with no smoothing.
- **Panel.** One button, 6 by 3 grid units, bound to `on` and `hold` (the widget writes the one that its `mode` says). Its fill shows the gate. Its caption is the name of its mode, "Toggle" or "Momentary", since the jack already says Gate. `mode` stays in the inspector. *Why:* mode is a setup choice. A control for it on the tile would be easy to hit by mistake on a front panel.
- **The canvas reports the gesture.** A press, a release, or an arrow. It does not read `mode`. `ButtonMode` turns that report into a value. *Why:* the canvas reports input (ADR-0010). The same button widget can serve any module, including a later Transport reset.
- **Toggle.** A press flips `on`. Space or Enter presses it. Arrow keys set 0 or 1, as for a toggle. A release changes nothing. A double-click is two presses, not a reset. *Why press, not release:* the gate should land on the beat. Waiting for release would add the length of the press as delay.
- **Momentary.** A press sets `hold` to 1. A release sets it to 0, including after the pointer has left the button, when another mouse button is pressed, or when the window loses focus. Releasing a mouse button other than the left one does not end a hold the left button is still keeping. Space and Enter are separate holds: each keeps the button high while that key is down, releasing one leaves it high while the other is still down, and pressing either on a different button releases the button that key was holding. The pointer counts as a hold too, so lifting it leaves the gate high while a key is still down, and releasing a key leaves the gate high while the pointer is still down. Arrow keys do nothing. *Why the extra releases:* otherwise the gate stays high with nobody holding it.
- **The button does not drag the tile.** In both modes, pointer down on the button leaves the tile where it is. Drag the tile from its header.
- **Key repeat is ignored.** A held key does not flip the gate again.
- **Switching mode needs no clearing.** The two modes use different parameters, so a latched `on` does not show as a hold, and a hold does not change the latch. The gate follows the mode at once. *Why:* the old rule (clear `on` when the mode becomes Momentary) existed only because both modes shared one saved parameter ([#161](https://github.com/brylie/LoomDSP/issues/161)).
- **Space.** A focused control that uses Space acts on it and does not toggle Run: a toggle, a select list, a button, or a part inside a range. On a focused knob, fader, number, XY pad, or ungrabbed range, Space leaves Run unchanged. A text field with focus keeps Space too ([panels](panels.md#keyboard-without-a-mouse)). Otherwise Space toggles Run: the canvas reports `ToggleRun` and the app calls `Controller::set_running`. A repeated Space does not toggle again. Enter with nothing focused does nothing. *Why:* if both ran, a focused Button patched into run would be asked to change twice. The focused control is the one being played. The canvas consumes the key, so Run's handler, when the Transport module is built ([#73](https://github.com/brylie/LoomDSP/issues/73)), must not also see it.
- **A hold is never saved.** `hold` is transient, so a patch saved while a button is held loads with the gate low, and a hold does not mark the patch changed. A press and a release that land in the same buffer are applied in order, so a very short tap can be missed by the module; this is the commands queue's order and is out of scope.

## Rules

**Status:** rules 1 to 6, 10, and 11 are Implemented; run state is saved as the Transport's `run` parameter ([#73](https://github.com/brylie/LoomDSP/issues/73)). Rule 8 holds for the jumps M1 has (a reset and a time signature change). Rule 7 is Agreed for MIDI clock ([MIDI clock](#midi-clock), 2026-11-01) and Draft for the plugin host. Rules 8 and 9 are Draft.

1. **One transport, owned by the engine.** Modules read it; only the transport source changes it, and Locate from the Automation dock's ruler, which asks the source through the `Controller` ([automation lanes](automation-lanes.md#locate); not built yet, M3.5). *Why:* every synced module must agree on where the bar starts.
2. **Position is double precision.** Phases are converted to `f32` only at the end. *Why:* in `f32`, position loses sample accuracy after a few minutes. An hour-long set must stay in step.
3. **Tempo changes keep the position.** A new tempo changes the speed from the next block on; phases never jump. *Why:* changing tempo while playing must not glitch loops or sequencers.
4. **The transport updates at block starts.** Inside a block, position advances by a fixed amount per sample. *Why:* blocks are at most `max_block` frames (2.7 ms at 48 kHz with 128), well under what anyone hears, and modules can compute phases in a tight loop.
5. **Nothing depends on block size.** The derived signals at a given sample are the same, bit for bit, for any block size. *Why:* block-size invariance (AGENTS.md hard rule 2). To make this hold, position is computed from an anchor, not by adding a step per block (see Engine and API).
6. **Run state is part of the patch.** A new patch starts running. Stopping holds the position, and synced modules hold their phase. Running again continues from there; Reset returns to bar 1. A Locate while stopped moves the held position, and running continues from there. *Why:* a patch opens the way it was saved. Holding when stopped matches hardware clocks in VCV Rack and Eurorack: no clock, no movement, so stopping really stops the music.
7. **A host or MIDI clock source replaces the internal one completely.** Tempo, play state, and position come from it. *Why:* in a DAW, the patch must follow the song.
8. **Position jumps fire no skipped triggers.** When the position jumps, bar and beat triggers do not fire for the bars that were skipped, and the jump trigger fires once. *Why:* a host looping four bars must not burst out dozens of triggers.
9. **Sub-patches share the patch transport.** A sub-patch can take a different phase through an input. *Why:* one time base, but time can still be bent by patching.

10. **A time signature change is a jump, applied at once.** The engine applies it at the start of the next buffer, like any transport change. The position does not move; the bar grid does, so bar phase changes. The change counts as a jump: `jumped` is true for one call, the `jump` trigger fires once, and rule 8 applies, so no skipped bar triggers burst out. A stopped transport takes the change the same way. *Why:* it is the simplest rule that keeps every module honest. A module watching bar phase is told, instead of seeing a silent step. Applying it at the next bar line, as DAWs do, needs the engine to change the grid in the middle of a buffer, which breaks rule 4. A "wait for the bar" option can come later, from the control thread.
11. **Run and reset inputs are read on a fixed grid.** When the Transport's `run` or `reset` input has a cable, the engine splits every block at multiples of 32 frames, counted from engine start, and handles the transport at the start of each segment of at most 32 frames. The module reads the inputs during a segment, and an edge it finds takes effect at the start of the next segment. So an edge takes effect 1 to 32 frames later (0.7 ms at 48 kHz), at any block size, and every phase is bit-identical at block sizes 1, 32, and 1024. With neither input connected, the engine does not split. *Why not split at the edge:* the edge is not known until the modules that make it have run, and those modules may read the transport. *Why a fixed grid:* the delay depends on the frame count, not on the buffer, so rule 5 holds. *Why not a longer grid:* a stop must feel immediate on stage.

## Clock to phase

**Status:** Implemented, M3 ([#116](https://github.com/brylie/LoomDSP/issues/116)). Code: `core.phase.from-clock` in `kudelma-modules/src/phase/from_clock.rs`. Decides how Kudelma multiplies a clock that arrives only as triggers: turn it into a phase, then multiply the phase as usual with Phase Ratio, whose Trigger is the multiplied clock. *Why:* every clock tool in Kudelma works in the phase domain ([phase and cycles](../learn/phase-and-cycles.md)); this module is the one place that has to measure time.

`core.phase.from-clock` (MT-PHASE-09):

| | |
|---|---|
| Input | `clock` (trigger, default 0) |
| Outputs | `phase` (0 to 1 per clock period), `running` (gate), `trigger` (trigger) |
| Parameters | none |
| Panel | 11 by 4 grid units: a phase ring face on `phase` ([module faces](module-faces.md#which-phase-ring-is-which)), a level lamp on `running` beside the Running jack, and the trigger lamp `fired` beside the Trigger jack ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)) |

- **Period:** the number of samples between the last two triggers. Until the second trigger there is no period: `phase` stays 0 and `running` is low.
- **On each trigger,** `phase` snaps to 0 and the period becomes the latest measured one at once. *Why snap:* the output stays aligned with the input; a gradual correction would drift for a while after every change.
- **It needs a steady clock,** because the last gap stands for the next one. A clock that speeds up reaches its trigger before the phase reaches the end, so a multiplied clock misses its last steps there. A swung clock, or one that drops a trigger, waits and misses by turns. *Why accept it:* the module cannot know the next gap, and staying aligned with the input matters more.
- **Between triggers,** `phase` rises by `1 / period` per sample: sample *k* after a trigger gives *k* / period, rounded up to the next `f32` and held just below 1 (`kudelma_dsp::phase::fraction`). *Why up:* rounded to the nearest, many points of a multiplied clock come one sample late ([why a count is rounded up](../learn/phase-and-cycles.md#a-count-read-back-from-a-phase)). If it reaches the end before the next trigger (the clock slowed down), it holds just below 1 until the trigger. *Why hold:* wrapping early would fire a multiplied trigger the input never asked for.
- **Stopped:** after 2 periods with no trigger, `running` goes low and `phase` holds. The next trigger starts a new measurement, as at the start. A trigger exactly 2 periods after the last one is in time. *Why a limit in periods:* it suits slow and fast clocks alike.
- **Two triggers close together,** as from a switch that bounces, measure a tiny period. `running` goes low 2 of those later, and the next trigger starts a new measurement, so the phase is 0 for one whole period.
- **`trigger`** fires on each clock trigger that starts a cycle: on every one from the second on. After a stop, the next clock trigger starts a new measurement, so it does not fire, and the one after it does.
- **A clock that doubles its speed, or more, sends the phase back from below 0.5,** and a jump of half a cycle or less is not a wrap ([phase and cycles](../learn/phase-and-cycles.md#why-more-than-05)). `trigger` fires there all the same, as it reads the clock and not the phase. A module after this one sees no wrap on that one trigger, and a Phase Ratio with a Divide counts one cycle too few, so it is a cycle behind from then on. A clock that speeds up by less is not affected.
- **`running` is low before the second trigger, too.** The face says "Stopped." then, so the word also covers a clock that has not started yet (navigator, 2026-12-03).
- All timing is counted in samples, so the output is the same at any block size.

## MIDI clock

**Status:** Implemented, M2 ([#77](https://github.com/brylie/LoomDSP/issues/77), 2026-11-01). Requirements: FR-MIDI-07, FR-LIB-25.

> I play with a drum machine. In Preferences I set the clock source to it. The Transport tile says "Following TR clock", my sequencers follow its tempo and its Start and Stop, and the Kudelma clock goes on to my synth.

### Following an external clock

- **The source is a preference** (settled). Preferences > MIDI has **Clock source**: Internal (default), or one open MIDI input. *Why:* which device sends the clock is part of the rig and its cables, like the devices themselves ([preferences](preferences.md#audio-and-midi-devices)). A patch opened on another rig never follows a device that is not there.
- **It replaces the internal transport completely** (rule 7). The Transport tile shows `Following <input> clock` and disables its tempo number and Run toggle; the `run` and `reset` inputs are ignored while following.
- **Messages:** Start sets the position to bar 1 and runs. Continue runs from the current position. Stop stops and holds. Song Position Pointer sets the position in sixteenth notes, as a jump (rule 8).
- **Tempo** is measured over the latest 24 pulse intervals (one quarter note), shown on the tile. See [Measuring tempo and losing pulses](#measuring-tempo-and-losing-pulses) for arrival timestamps and startup.
- **Position** follows the pulse count: each pulse is 1/24 of a quarter note, in every time signature. Between pulses the position moves at the smoothed tempo, and it never passes the next pulse's position before that pulse arrives. Position is still computed from an anchor (rule 5); each pulse moves the anchor.
- **Clock loss** (settled): after 2 quarter notes with no pulse and no Stop, the transport keeps running at the last tempo, and the status bar says `MIDI clock from "<input>" stopped. Running at 122.0 BPM.` When pulses return, it locks to them again at the next pulse, as a jump if the position differs by more than one pulse. *Why:* a loose cable must not stop the music on stage.
- If the chosen input disconnects, the same rule applies, and the source returns to the input when it connects again ([device changes](device-changes.md)).

### Sending clock

- Preferences > MIDI lists MIDI outputs, each with a **Send clock** switch, off by default.
- Each checked output gets 24 pulses per quarter note from the transport, Start on a run from bar 1, Continue on a run from elsewhere, Stop on a stop, and Song Position Pointer on every jump. It sends what the transport plays, also while following an external clock, so devices can be chained.
- The engine computes each pulse's frame and writes it to a fixed-size queue; a host thread sends it at that time, offset by the output latency. *Why:* the audio thread does no I/O (AGENTS.md rule 1).
- MIDI output devices, and sending notes and control changes, are FR-MIDI-04; this section opens outputs for clock only.

### MIDI clock timing details

**Status:** Agreed ([#77](https://github.com/brylie/LoomDSP/issues/77)). This section defines the timing details for the rules above. The acceptance checks here are additions to the MIDI clock checks below.

#### Choosing and changing the source

- Selecting a different MIDI input holds the current position, stops playback, and uses the current tempo until there is a measurement from the new input. Clear the old input's pulse history. Only messages from the selected input affect the transport. Pulses can measure tempo while stopped. Start or Continue begins playback.
- A saved input that is absent when the app starts leaves the transport on Internal until the input opens. Keep the saved choice. If an input disappears after it has taken over, keep the current play state and apply the clock loss rule. Reopening that same input retains the pulse count and last tempo, but starts a fresh interval history. Turning the input off in Preferences counts as a disconnect.
- Choosing Internal keeps the current position and restores the patch's local tempo and Run settings. If the run input has a cable, its gate takes over on the next transport grid step. The switch itself does not fire a jump. The local settings are kept separately from the followed values, so saving while following preserves them.
- While following, ignore local tempo, Run, and Reset requests. Time signature stays local. MIDI Clock and Song Position Pointer use quarter notes and sixteenth notes in every time signature.

#### Applying incoming messages

- Process messages in arrival order, including when several land on one audio frame. Stop holds the position at the frame it is applied. Song Position Pointer sets the exact position and fires a jump on its application frame, whether playing or stopped. It preserves the play state.
- Start and Continue take effect on the next Timing Clock pulse, including a pulse later in the same buffer. Until then, hold the current position with playback stopped. Start starts at zero and fires a jump that is a reset, so the Transport's reset trigger fires too. Continue resumes from the held position. A Song Position Pointer after Start or Continue and before that pulse supplies the starting position and fires its jump when received. Fire a jump at the first pulse only if it moves the position or applies a Start that has not received a pointer. A Stop before the first pulse cancels the pending run.
- The first pulse marks the starting position. Each subsequent pulse adds 1/24 quarter note. In 4/4, the bar wraps on the pulse 96 intervals after a Start from zero. This defines the origin for the 96th-pulse acceptance check below.
- After a Song Position Pointer during playback, the next pulse marks the new position. Between an anchor and the next pulse, hold just below the next pulse position if the estimate reaches it early. The phase must not round to a wrap before the pulse. Normal pulse anchors do not fire a jump.

#### Measuring tempo and losing pulses

- Measure intervals from monotonic MIDI arrival timestamps when the host provides them. Live messages still take effect at the start of an audio buffer. For a host or test with no arrival timestamps, use the sample positions where messages take effect. This keeps buffer jitter out of the measurement when the host has better timing, without changing when the patch hears live input.
- Keep the previous tempo until there is a measurable interval. After that, use the mean of the available intervals, up to the latest 24. Retain the measured tempo across Start, Stop, Continue, and Song Position Pointer. Stop clears the interval history so a pause in incoming pulses does not lower the next estimate. For pulses with identical timestamps, count every pulse for position and use the elapsed time across the history divided by the number of intervals. If the whole history spans zero time, hold the previous estimate. Omit the gap across clock loss or disconnection from the estimate.
- While playing, start free running two quarter notes after the last pulse at the last measured tempo. Resume movement from the held position and show the clock loss message once. A Stop cancels free running. The first returning pulse clears the loss status and anchors to the next counted position. Mark it as a jump if the difference from the free running position exceeds 1/24 quarter note. Use the last tempo until the new interval history gives an estimate.

#### Sending clock and recovering an output

- While playing, send one Timing Clock pulse per crossed 1/24 quarter note. A jump skips the intervening pulses. Send Start before the first pulse of a run from zero. For a run from elsewhere, send Song Position Pointer, then Continue, then the first pulse. On a jump during playback, send the pointer before the next pulse. On a stopped jump, send the pointer and wait for playback. When a stop and a jump occur on the same frame, send Stop before the pointer.
- Song Position Pointer carries an unsigned 14-bit count of sixteenth notes, with zero at bar 1. On output, round down to the preceding sixteenth and saturate at 16,383. The transport and output pulse timing keep their full precision. A receiver that relies on the pointer can only locate within this range and resolution. See the [MIDI Association message summary](https://midi.org/summary-of-midi-1-0-messages).
- When an output first opens, or reopens after a disconnect, send its current transport state at the next available playback deadline. While stopped, send Stop and the current pointer. While playing, use the same sequence as a new run from the current position. When the player turns Send clock off, send Stop before closing an output that is still reachable. Keep the saved setting on a disconnect and reopen the port if it returns.
- The host schedules messages against audio playback time. If a deadline is late by less than one pulse interval, send the message promptly in order. If a pulse is at least one interval late or the queue overflows, discard the stale backlog, report the timing failure once per incident, and resync from the current transport state. Send Stop first on a still-open output, then the same state sequence as on reconnect. A slow or missing MIDI output does not hold up audio.

#### Portable MIDI crate

[ADR-0047](../adr/0047-portable-midi-protocol.md) puts short MIDI message encoding and decoding, clock units, and fixed-size interval calculations in `kudelma-midi`. The crate takes timestamps from its callers and can build for `wasm32-unknown-unknown`. `kudelma-core` owns input selection, the patch transport, and scheduled clock events. `kudelma-host-desktop` owns device connections, timestamps, and timed sending.

#### Acceptance checks: timing details

- [ ] Clock from a second input leaves the selected source's tempo and position alone. Selecting a source while playing holds position until Start or Continue and its first pulse. Returning to Internal restores the patch settings without a jump.
- [ ] Irregular audio buffers and several messages on the same frame keep message order and pulse count. With uniform arrival timestamps at 120 BPM, the estimate is within 0.1 BPM after 24 intervals, even when messages share an application frame.
- [ ] Start plus a first pulse gives bar 1. In 4/4, the pulse 96 intervals later wraps the bar exactly once. A late pulse never causes an early wrap. Stop before the first pulse cancels a pending run. Song Position Pointer followed by Continue resumes from the requested position.
- [ ] With identical sample positions and message order, follows, jumps, and scheduled output frames agree across block sizes 1, 77, and 512. Loss and reconnection omit the missing interval from the tempo estimate.
- [ ] A fake output records the ordered messages for initial enable, running and stopped jumps, disable, and reconnect. It verifies pointer rounding and saturation, that an overflow or a missed deadline does not replay a burst, and that sending resumes in sync within the pointer's range and resolution.

### Acceptance criteria: clock to phase

- [x] Triggers every 1000 samples give a phase that rises by 0.001 per sample and wraps on each trigger from the third on; the Trigger of a Phase Ratio ×4 after it fires every 250 samples (test).
- [x] Before the second trigger, `phase` is 0 and `running` is low; after 2 periods with no trigger, `running` goes low (test).
- [x] `trigger` fires on every clock from the second on, also when the clock doubles its speed. The phase does not wrap there, and Phase Ratio at Divide 2 counts from the next one (test).
- [x] A late trigger leaves `phase` held below 1, with no early wrap (test).
- [x] The output is the same at block sizes 1, 77, and 512 (reference test).

### Acceptance criteria: MIDI clock

- [ ] A fake input sending pulses at 120 BPM gives a transport tempo of 120 within 0.1 BPM after one quarter note; Start, Stop, Continue, and Song Position Pointer act as above (tests with the fake host).
- [ ] Following a clock, the bar phase reaches 0 within one buffer of the pulse 96 intervals after the starting pulse (test).
- [ ] Pulses that stop without a Stop leave the transport running at the last tempo, with the status message; returning pulses lock it again (test).
- [ ] With Send clock on, a running transport at 120 BPM sends 48 pulses per second, and Start, Stop, Continue, and Song Position Pointer follow the transport (test with a fake output).
- [ ] Following and sending add no allocation on the audio thread (`no_alloc` test).
- [ ] Manual check with a hardware drum machine or a second app, in and out.

## Engine and API

**Status:** Implemented ([#72](https://github.com/brylie/LoomDSP/issues/72), and the patch format with [#73](https://github.com/brylie/LoomDSP/issues/73)).

### Transport state

- The engine owns the transport. It is not part of the schedule, so editing the patch never moves it. *Why:* adding a module while playing must not restart the bar.
- A new engine starts running, at 120 BPM, in 4/4, at position 0.
- The control thread changes the transport through the `Controller`: set tempo, set time signature, set running, reset, and `locate` (a position in beats; not built yet, M3.5). Each change goes through the command queue, like a parameter change, and takes effect at the start of the next buffer. *Why:* no locks, and one path for every change. The Transport module ([#73](https://github.com/brylie/LoomDSP/issues/73)) and the app will use the same calls.
- Tempo is clamped to 20 to 300 BPM, as a parameter is. A time signature out of range is refused with an error, and the transport does not change. *Why:* a clamped tempo is still a sensible tempo. There is no sensible nearest value for 7/3. `TransportInfo::new`, the constructor for testing modules alone, panics on an invalid time signature for the same reason; a NaN bar phase would hide the mistake.

### Position

- `beats_per_sample = tempo / 60 / sample_rate`, in quarter notes, in `f64`.
- Position at a sample is `anchor_position + (sample - anchor_sample) × beats_per_sample`. `sample` counts frames since the engine started, as an integer. *Why:* adding a step per block rounds differently at different block sizes. With an anchor, a given sample gets the same position for any block size, bit for bit (rule 5), and rounding does not build up over an hour (rule 2).
- The anchor moves to the current sample and position whenever the tempo changes, the transport starts or stops, or the position is reset. So a tempo change keeps the position (rule 3).
- While stopped, the position does not move (rule 6).

### Jumps

- The jumps are a reset, a time signature change (rule 10), and a Locate (below; not built yet, M3.5). Starting, stopping, and tempo changes are not jumps.
- A reset sets the position to 0. It counts as a jump at the first frame of the next buffer, whether the transport is running or stopped. A stopped transport stays stopped, and starts from bar 1 later.
- **Locate** sets the position to a chosen beat, from the Automation dock's ruler. Like a reset, it moves the anchor to the first frame of the next buffer and counts as a jump there, running or stopped, so the position after it is computed from the anchor, never summed. `Controller::locate(beats)` asks for it. With a host or MIDI clock source it does nothing. Agreed, not built: M3.5 ([automation lanes](automation-lanes.md#locate), ADR-0077).

### `ProcessContext`

Every call to `Module::process` gets the transport:

| Field | Type | Meaning |
|---|---|---|
| playing | `bool` | True while the transport runs. |
| tempo | `f64` | Quarter notes per minute. |
| position | `f64` | Position, in quarter notes, at the first frame of this call. |
| beats per sample | `f64` | How far the position moves per frame in this call, in quarter notes. 0 while stopped. |
| quarters per bar | `f64` | `numerator × 4 / denominator`. |
| beat length | `f64` | `4 / denominator`: one beat, in quarter notes. |
| jumped | `bool` | True when the position jumped at the first frame of this call. |
| was reset | `bool` | True when that jump was a return to bar 1 by a reset or a MIDI Start. A reset is always also a jump. |

- Inside a feedback loop, each call is one frame. Position and jumped then describe that frame. Only the call for the first frame of the block can see `jumped`. *Why:* a module then sees the same values for any grouping of frames (rule 5).
- For the position at frame `i` of a call, a module uses `TransportInfo::position_at(i)` (or `bar_phase_at`, `beat_phase_at`). These compute from the anchor, exactly as the engine's shared buffers do. *Why:* adding `i × beats_per_sample` to the position rounds differently at different block sizes, which would break rule 5 inside the module.
- *Why beats per sample is 0 while stopped:* any position computed from it then holds still with no special case, as rule 6 asks.
- `ProcessContext::new`, used to test modules alone, gives a stopped transport at position 0, 120 BPM, 4/4. Tests can set another transport.

### `PortSpec` default

- A `PortSpec` gains a default: a value (`f32`), bar phase, beat phase, playing, or transport reset.
- The default default is the value 0. *Why:* every existing module keeps its behaviour.

### Schedule

- The compiler lists the transport signals that at least one unconnected input uses, and gives each one buffer. The engine fills these buffers at the start of each block, before any module runs. *Why:* a signal that nothing uses costs nothing.
- An input with a value default other than 0 reads a constant buffer, one per distinct value, filled once when the schedule is compiled. Inputs with default 0 keep sharing the zero buffer.
- Filling the buffers is real-time safe: no allocation, no locks.

### Patch format

The Transport module's parameters (tempo, time signature, run) are saved like any module's ([#73](https://github.com/brylie/LoomDSP/issues/73)). `reset` is transient and never saved.

## M1 slice

### Acceptance criteria: engine ([#72](https://github.com/brylie/LoomDSP/issues/72))

"Block size" below means both the buffer length passed to `Engine::process` and `max_block`.

- [x] After one hour at 120 BPM and 48 kHz, bar phase at the last sample matches the exact value within one sample. The exact value comes from integer arithmetic on the sample count.
- [x] Changing tempo while playing keeps the position continuous: no jump in any phase.
- [x] The beat phase follows the bottom number: it wraps six times in a bar of 6/8 and twice in a bar of 2/2, and the beat trigger fires with it (`the_beat_follows_the_bottom_number`).
- [x] The bar phase, beat phase, and playing buffers are bit-identical at block sizes 1, 32, and 1024, over a run that includes a tempo change, a stop, a start, and a reset at the same samples.
- [x] An unconnected input with a bar phase default reads bar phase. A cable overrides it; removing the cable returns to the transport. `is_connected` is false while it follows the default.
- [x] An unconnected input with a value default reads that value.
- [x] Stopping holds the position and every phase. Starting continues from there.
- [x] Reset sets the position to 0, and `jumped` is true for exactly one call per module: the one that covers the first frame after the reset.
- [x] Out-of-range tempo is clamped. An out-of-range time signature is refused and changes nothing.
- [x] Many inputs that follow the same transport signal read one shared buffer.
- [x] The allocation tests (`kudelma-core/tests/transport_no_alloc.rs`, `kudelma-modules/tests/no_alloc.rs`) cover a patch with transport defaults and transport changes.

### Acceptance criteria: modules and UI (Draft)

- [x] Clock at 1/4 in 4/4 fires four triggers per bar, in line with the bar phase wrap, at block sizes 1, 32, and 1024.
- [x] Clock Divide with N = 2, offset 0, fires on triggers 1, 3, 5. Offset 1 fires on 2, 4, 6. Offset N minus 1 fires on the Nth trigger. Reset starts the count again, and a trigger on the reset frame is the first (`logic/tests.rs`, `first_step.rs`).
- [ ] Phase Ratio with divide 2 wraps once per two input wraps, aligned with the input's bar. Multiply 3, divide 2 wraps three times per two input wraps.
- [x] For Phase Generator, Phase Ratio, Phase Shift, Phase Warp, and Phase Split, on one voice with a cable, the trigger is high on exactly the frames where a wrap detector on the output fires, for a phase that rises, falls, jumps, or starts in the middle, at block sizes 1 and 77 and in one block (`the_trigger_fires_where_the_output_wraps`, `it_fires_on_each_wrap`).
- [x] A setting that moves while the phase stands still fires nothing (`a_moved_setting_never_fires`, `a_sweeping_offset_fires_nothing_by_itself`).
- [x] With no cable, Phase Ratio at 1 to 1, Phase Warp, Phase Shift at 0, and Phase Mirror fire on the bar, through a stop and a start (`with_no_cable_it_fires_on_the_bar`).
- [x] Phase Mirror fires once per input cycle at a Turn of 0%, 1%, 50%, 99%, and 100%, forward and backward (`a_mirror_fires_once_per_input_cycle`).
- [x] A graph swap in the middle of a cycle changes no trigger (`a_swap_goes_on`).
- [x] Phase Ratio ([#31](https://github.com/brylie/LoomDSP/issues/31)) with multiply 4 fires four triggers per input cycle. The first is on the input's wrap. The output is the same at block sizes 1, 32, and 1024 (`multiply_four_fires_four_triggers_per_cycle`).
- [ ] A Phase Ratio with nothing connected to `phase` follows bar phase. A cable overrides it; removing the cable returns to the transport.
- [x] An unpatched Phase Ratio with Divide 4 reads 0 right after a transport reset and 0.25 a bar later, and one added in the middle of bar 7 reads the same as a Clock of 4 bars (`follows_the_bar.rs`).
- [ ] An LFO in sync mode with nothing connected follows bar phase. A cable overrides it; removing the cable returns to the transport.
- [x] Ports that follow the transport show the clock mark.
- [x] Every patch has one Transport module. It cannot be deleted, and a second one cannot be added.
- [x] Run on the Transport panel toggles running. Space does the same when no control is focused. A focused control that uses Space takes it for itself. Stopping holds synced phases; running continues from there.
- [x] Every Button gate sample is 0 or 1, and a toggle press flips `on`.
- [ ] The gate is `on` in Toggle mode and `hold` in Momentary mode. A momentary press sets `hold` to 1, and release sets it to 0, including when the pointer has left the button, when another mouse button is pressed, or when the window loses focus. Switching `mode` changes neither `on` nor `hold`. A patch saved while a momentary button is held loads with the gate low (needs [transient parameters](transient-params.md)).
- [x] Reset returns to bar 1 and fires the jump trigger.
- [x] The reset trigger fires on a reset, running or stopped, and on a MIDI Start, and not on a time signature change, a Song Position Pointer, or a MIDI Stop and Continue, at block sizes 1, 77, and 512 (`the_reset_trigger_fires_only_on_a_reset`, `midi_start_fires_the_reset_trigger_and_a_song_position_does_not`).
- [x] A toggle Button patched into run starts and stops the transport. While connected, the Run toggle follows the input.
- [x] Run state, tempo, and time signature survive save and load. `reset` is not saved.
- [x] A patch without a Transport gets one on load, with a report. A patch with two fails with an error that names both. A second cannot be added, and the only one cannot be deleted.
- [x] With a cable on `run` or `reset`, bar phase, beat phase, and playing are bit-identical at block sizes 1, 32, and 1024, and an edge takes effect 1 to 32 frames later (rule 11).
- [x] A time signature change while playing sets `jumped` for one call, fires `jump` once, and fires no skipped bar triggers (rule 10), at block sizes 1, 32, and 1024.
- [x] Removing a cable from `run` leaves the transport as it was, and the toggle works again.

### Out of scope for M1

- Host transport (with plugin export, later; FR-LIB-25 covers it once export exists).
- MIDI clock in and out. Now [MIDI clock](#midi-clock), M2.
- Swing and shuffle.
- Tempo changes over time, such as modulation curves over bars (FR-LIB-16, M3).
- Tap tempo.

## Open points

- How tempo goes on a cable, if at all (a scale for BPM in the signal range).
- A "change at the next bar" option for the time signature, set from the control thread (rule 10).
