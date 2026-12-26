# M2 Module Ports and Parameters Specification

The ports, parameters, ranges, defaults, and behaviour of the M2 modules that bring no new engine rules, so each can be built from its catalogue entry without guessing.

- **Kind:** living specification.
- **Status:** Implemented for Random, Chance, Phase shift, warp, and mirror, Macro, Euclidean rhythm, Gate shaper, Selector, and Spectrum, Pitch quantiser, Chord Sequencer (renamed from Chord, with voice leading, by [ADR-0082](../adr/0082-chord-makes-one-chord.md)), and Chord. Agreed, M3, for Multi-lane sequencer (2026-11-01; its rate per lane, outputs, length control, steps past the length, and line-up readout agreed with the navigator on Brylie's handover of 2026-12-13), which is ready to build. Other M2 modules are added here as they are agreed.
- **Decision behind it:** [ADR-0036](../adr/0036-a-seeded-route-keeps-both-sides-together.md) for Selector on a stereo cable. [ADR-0045](../adr/0045-a-seeded-value-of-a-voice-is-the-same-on-both-sides.md) for Voice spread's seed on a stereo voice (rule 1). Otherwise none. It follows [ADR-0007](../adr/0007-polymorphic-signal-model.md) (signals), [ADR-0014](../adr/0014-modulation-without-cables.md) (modulation without cables), [ADR-0016](../adr/0016-ports-and-parameters-carry-their-own-text.md) (port and parameter text), and [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room).
- **Use case and requirements:** FR-LIB-01, FR-LIB-08, FR-LIB-12, FR-LIB-13, FR-LIB-14, FR-LIB-19, FR-LIB-22, FR-LIB-29, FR-LIB-30, NFR-SND-04.
- **Background:** [Phase and cycles](../learn/phase-and-cycles.md), [Repeatable randomness](../learn/repeatable-randomness.md), [Euclidean rhythms](../learn/euclidean-rhythms.md), [Triggers and gates](../learn/triggers-and-gates.md), [Voices and polyphony](../learn/voices-and-polyphony.md), [Chords and voicings](../learn/chords-and-voicings.md).
- **Prior art:** none named. Every module is designed from its purpose. The Euclidean rhythm follows published theory: G. Toussaint, "The Euclidean Algorithm Generates Traditional Musical Rhythms", BRIDGES 2005, pages 47 to 56. The random streams are xorshift (G. Marsaglia, "Xorshift RNGs", 2003), started through the 32-bit finaliser of MurmurHash3 (A. Appleby). Chord Sequencer's shapes, inversions, and common tones between chords are standard tonal harmony: E. Aldwell, C. Schachter, and A. Cadwallader, *Harmony and Voice Leading*, 5th edition (2019); S. Kostka, D. Payne, and B. Almén, *Tonal Harmony*, 8th edition (2018), chapter 3.
- **Issues:** [#304](https://github.com/brylie/LoomDSP/issues/304) (Random), [#305](https://github.com/brylie/LoomDSP/issues/305) (Chance), [#306](https://github.com/brylie/LoomDSP/issues/306) (Euclidean rhythm), [#310](https://github.com/brylie/LoomDSP/issues/310) (Selector), [#111](https://github.com/brylie/LoomDSP/issues/111) (Phase shift), [#576](https://github.com/brylie/LoomDSP/issues/576) (Phase warp and mirror), [#78](https://github.com/brylie/LoomDSP/issues/78) (Macro), [#308](https://github.com/brylie/LoomDSP/issues/308) (Pitch quantiser), [#307](https://github.com/brylie/LoomDSP/issues/307) (Multi-lane sequencer), [#679](https://github.com/brylie/LoomDSP/issues/679) (Chord Sequencer), [#109](https://github.com/brylie/LoomDSP/issues/109) (Spectrum), [#521](https://github.com/brylie/LoomDSP/issues/521) (Gate shaper). Pitch modules follow [Scale and tuning](scale-and-tuning.md).
- **Code:** `crates/kudelma-modules/src/rand.rs`, `phase.rs`, `ui.rs`, `gate.rs`, and `route.rs` for the modules built so far.

## Goal

> A steady clock drives my patch. A Chance module lets three of every four hats through, a Random module picks a new filter cutoff on each bar, and a reset restarts my bar-length LFO when the chorus starts. When I reload the patch, the "random" parts play exactly as before.

## Rules for all modules here

The [rules for M1 modules](p1-modules.md#rules-for-all-modules-here) apply: IDs by category, a label and description for every port and parameter, 5 ms smoothing for parameters that change a value over time, starting at non-default values, choices with names, and the module checklist with reference tests at block sizes 1, 77, and 512. In addition:

1. **Random modules are seeded** (TR-07). A `seed` parameter, a whole number from 1 to 65535, default 1, is kept in the inspector, as on Noise. The same seed gives the same output on every load and at every block size (NFR-SND-04). A right-hand stereo copy mixes its channel into the seed, as Noise does ([stereo](stereo.md), rule 27). Selector and Voice spread are the exceptions (see [Selector](#selector-mt-route-01), and [Voice spread](polyphony.md#voice-spread-mt-voice-03), [ADR-0045](../adr/0045-a-seeded-value-of-a-voice-is-the-same-on-both-sides.md)). *Why:* a patch varies while it plays, but sounds the same each time it loads.
   - **Each module has its own streams.** A module that draws random numbers declares its streams beside its descriptor (`rand::Streams`), with the number of lanes it uses, numbered from 0. A stream starts from a 64-bit word: a key from the module's ID in the top half, and the seed, side, lane, and voice in the bottom half, folded to 32 bits. At every module's default seed, no two streams of any modules, voices, sides, or lanes start alike, and a test checks it. A seed the user changes is mixed with the key, so two streams then start alike only by chance, about 1 in 2^32 for any pair, as with any seeded generator. The key leaves out the prefix `core.` that every built-in ID has, and starts from a fixed number instead ([ADR-0100](../adr/0100-built-in-ids-start-with-core.md)). Renaming the rest of a module's ID changes its streams. *Why:* a module picks its lanes without a shared list of stream numbers, so two new random modules never edit the same line.
   - **Each copy the app places gets a seed of its own.** Agreed with the navigator on Brylie's handover of 2026-12-13. When the app adds, duplicates, or pastes a seeded module and another module of the same kind in the patch already uses its seed, the new module takes the lowest seed that none of them uses. A seed that no other module of the kind uses is kept, so a paste keeps a seed the player chose. The seed is a parameter value, so the patch saves it and a load gives it back. The descriptor default stays 1, a patch file's seeds load as written, and the modules inside a pasted sub-patch keep their seeds. A slot's current part is placed with its slot, so a duplicated slot's part gets a seed of its own. *Why:* streams are keyed by kind, so two copies at one seed play the same values, and a player who adds a second Random expects a second source, not an echo of the first.
2. **A `reset` trigger restarts the random sequence from the seed.** A reset and a trigger on the same frame act in that order: reset first, so the trigger gets the first value of the sequence. *Why:* a bar or phrase clock on `reset` makes a random phrase repeat every N bars. Voice spread ([polyphony](polyphony.md#voice-spread-mt-voice-03)) has no `reset`: its offsets are one draw per voice, not a sequence, so there is nothing to restart.
3. **Triggers count rising edges** ([OQ-19](../product/open-questions.md#resolved)): a frame where the input goes high (above 0.2) after a low one; it goes low again below 0.1 ([ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md)). The first frame counts as following a low one.

## Random (MT-RAND-01)

`core.mod.random`: a new random value on each trigger, within a range, or a random walk.

| | |
|---|---|
| Inputs | `trigger` (trigger, default 0), `reset` (trigger, default **transport reset**) |
| Outputs | `out` |
| Parameters | `mode`: 0 Step (default), 1 Walk. `low`: −10 to 10, default 0. `high`: −10 to 10, default 1. `shape`: 0 Uniform (default), 1 Centred. `step`: 0 to 1, default 0.1. `glide`: 0 to 5 s, default 0, on the [time mapping](modulation.md#parameter-mapping). `seed` (rule 1) |
| Panel | Its [time trace](module-faces.md#the-time-trace) across the top. Under it select lists for `mode` and `shape`, then `low` and `high` on one [range](panel-widgets.md#range) widget and knobs for `step` and `glide`. `seed` in the inspector only. |

- **Position inside the range.** The module keeps the output's position `u` from 0 to 1, and outputs `low + u × (high − low)`. If `low` is above `high`, the two are swapped. *Why:* a moved or modulated range rescales the output at once, and a walk can never leave it.
- `low` and `high` have the [control ranges](control-ranges.md) −1 to 1 (default) and −10 to 10, and [share one selected range](control-ranges.md#ranges-on-a-range-widget).
- **One output.** Decided by Brylie on 2026-12-13: "Similarly with random out 2, we can just use 2 random modules." For two unrelated values on one trigger, such as a pitch and a velocity, patch the trigger into two Randoms: the second starts on a seed of its own (rule 1). Copies set to the same `seed` play the same values. To send one value to several places, drag several cables from one output. *Why:* a module does its job once ([ADR-0081](../adr/0081-a-module-does-its-job-once.md)).
- **Step mode:** on each trigger, `u` gets a new draw.
- **Walk mode:** on each trigger, `u` moves by a draw from −`step` to +`step`. `step` is a fraction of the range.
- **Edges bounce** (settled). A move past 0 or 1 reflects back by the overshoot. *Why:* values stay spread over the whole range and never stick to an edge, as they would if they stopped there.
- **Shape** (settled). Uniform: every value equally likely. Centred: the mean of two uniform draws, so values near the middle are more likely (a triangle shape). In walk mode, the shape applies to each step's size.
- **Glide** (settled). With `glide` above 0, the output moves to its new value in a linear ramp over `glide` seconds. A trigger during a glide starts a new glide from where the output is. At 0 the output steps. When the Smoothing trait (TR-11, FR-SDK-07) exists, `glide` moves onto it.
- **Start:** the position starts at the middle (0.5). The output holds until the first trigger.
- **Reset** (rule 2) restarts the generator from the seed. In walk mode it also puts the position back at the middle at once, ending any glide, so the same walk replays. In step mode a running glide finishes, and the output then holds until the next trigger.

## Chance (MT-RAND-03)

`core.gate.chance`: passes a trigger or gate to output A with a set chance, and to output B otherwise.

| | |
|---|---|
| Inputs | `trigger` (trigger, default 0), `reset` (trigger, default **transport reset**) |
| Outputs | `a`, `b` |
| Parameters | `chance`: 0 to 1, default 0.5, shown as a percent, "50%", and on hover and to a screen reader as "50% A". `latch`: Off (default) or On. `seed` (rule 1) |
| Displays | `a` and `b`, Gates, high while that output is; `choice`, a Level: 0 before any choice, 1 for A, 2 for B |
| Panel | The fork face among the port rows ([module faces](module-faces.md#the-fork-form)), a gate lamp beside A and B, and a toggle for `latch` beside one knob, `chance`. `seed` in the inspector only. |

- **One choice per module** ([ADR-0081](../adr/0081-a-module-does-its-job-once.md)). More choices take more Chance modules, each with its own seed. *Why:* one input and two outputs is the whole job, and four Chance modules on one trigger give what four lanes gave, so lanes were built-in copies (ADR-0081, rule 2); a module that does one thing is easier to read on the canvas and to learn, and several lanes in one tile added a rule for unpatched lanes (an empty lane follows the one above) that a learner had to discover.
- **The choice is made on the rising edge.** A draw `r` from 0 up to (not including) 1 picks A when `r < chance`, and B otherwise. So a chance of 0 never picks A, and 1 always does. Use only A for a probability gate.
- **With Latch off, the chosen output follows the input** (settled). From the rising edge until the input goes low (below 0.1, [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md)), the chosen output carries the input's value; the other output is 0. *Why:* a trigger stays a trigger and a gate keeps its length, so Chance works on clocks and on note gates alike.
- **Latch holds the choice** (agreed with the maintainer on the practitioner review, 2026-12-12). With Latch on, the chosen output goes to 1 on the rising edge and stays at 1 until the next rising edge makes a new choice; the other output is 0. Before the first edge both outputs are 0. *Why:* one slow clock then says "play" or "rest" for a whole phrase, which a generative patch needs for a voice that comes and goes. With Latch off it would take a Memory as well. The choices are the same either way; only what the outputs carry between edges differs.
- **One stream**, from the seed and the module's key (rule 1). A trigger with no cable gets nothing.
- **Modulation** of the chance is through assignments (ADR-0014), not extra inputs.
- **Reset** (rule 2) restarts the stream from the seed, so a bar or section trigger replays the same choices (kept, agreed with the maintainer, 2026-12-12). With Latch on it also sets both outputs to 0 until the next rising edge.
- **The last choice** (`choice`) is for the face. It stays after the gate ends, until the next choice. A reset with Latch on sets it to 0 at once. A reset with Latch off during a held gate keeps it until that gate ends, then sets it to 0; with no gate held, at once (navigator, 2026-12-24). *Why:* the face must never say "No choice yet" beside a lit way. It survives a schedule swap, and the module's own reset sets it to 0.

## Euclidean rhythm (MT-GATE-02)

`core.gate.euclidean`: spreads a number of hits as evenly as possible over a number of steps, with rotation.

| | |
|---|---|
| Inputs | `phase` (phase, default **bar phase**), `clock` (trigger, default 0), `reset` (trigger, default **transport reset**) |
| Outputs | `trigger`, `gate`, `accent` |
| Parameters | `source`: 0 Phase (default), 1 Clock. `steps`: whole number 1 to 32, default 16. `hits`: whole number 0 to 32, default 4. `rotation`: whole number 0 to 31, default 0. `length`: 0.01 to 1, shown as 1% to 100%, default 1 (100%) |
| Panel | A [two-way box](panel-widgets.md#two-way-box) for `source` ([panels](panels.md), rule 6), numbers for `steps`, `hits`, and `rotation`, and a knob for `length`. Its [face](panel-widgets.md#face), a phase ring, shows the pattern and the current step. |

- **The pattern.** Step `i` (from 0) of the unrotated pattern is a hit when `(i × hits) mod steps < hits`. `hits` above `steps` counts as `steps`. Rotation moves the pattern later: step `i` plays pattern step `(i − rotation) mod steps`. *Why this rule:* it is a closed form of the Euclidean spread. It gives the published patterns up to rotation (3 in 8 is `x..x..x.`), and it fixes which rotation is 0, so tests are exact.
- **Source** picks where the steps come from while `phase` is unplugged. **A cable in `phase` drives the module in either mode** ([ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)), by the Phase rule below, and `clock` and `reset` are then ignored. A voice past a narrower phase cable counts as unplugged, so it keeps its mode: in Clock mode it still uses `clock`, and the "Not used" line below describes the module as a whole. *Why:* a patched jack always does something, as on the LFO ([M1 modules](p1-modules.md#lfo-mt-mod-01)). The `phase` input has a default, so the cable cannot pick the mode; it overrides it. With no cable in Clock mode, the inspector, the port's hover text, and the screen reader say "Not connected, steps on each clock.". With a cable, the port says it "drives the module in every mode", and `source`, `clock`, and `reset` say "Not used while a phase cable is connected".
- **Phase:** the current step is `floor(phase × steps)`, clamped to `steps − 1`, after the phase is wrapped to 0 to 1. With nothing on `phase`, the pattern fills one bar and follows the transport as the trigger of a phase module does ([clock](clock.md#the-trigger-of-a-phase-module)). On a stopped frame, no step is held and every output is low. On a jump (frame 0 of a call that jumped), the step is cleared, and if the transport runs, that frame is judged as a first running frame: it fires only at bar phase exactly 0. The first running frame after a stop is judged the same way. Bar phase is exactly 0 after a reset; anywhere else the frame takes its step silently and the pattern fires from the next step boundary, so a jump into the middle of a step fires nothing. The jump frame's phase is kept, so a bar that starts on the next frame fires, and the frames after it in the same call step as usual. *Why:* a gate held while stopped would keep a note sounding, and a hit in the middle of a step is a note out of time. `clock` and `reset` are ignored, as they are in Clock mode while a cable is in `phase`. A wrap with an unchanged step number counts as entering the step, so 1 hit in 1 step fires once per cycle. A wrap and a step change on one frame are one entry. A non-finite phase holds the current step.
- **Clock:** the module starts waiting before step 0, and `reset` returns it to that wait. The next `clock` enters step 0, and each later `clock` moves one step, wrapping. If the next step is at or past a lowered `steps`, it wraps to 0: from step 14 with `steps` lowered to 8, the next step is 0. While waiting, all outputs are low. A `reset` and a `clock` on the same frame enter step 0. An unplugged `phase` is ignored. *Why:* a new engine's transport starts running, so a clock can land on frame 0, but a reset that arrives ahead of a clock, a module added during playback, and a clock patched in later do not. Without the wait, step 0 fires at the wrong moment, and the next clock moves to step 1, so the pattern runs one clock ahead. Stopping and starting the transport does not return to the wait. *The cost:* a reset alone no longer fires at once, and a Clock mode pattern is silent until its first clock.
- **Changing Source:** Clock to Phase enters the phase's step on the next frame if it differs. With nothing on `phase`, that entry is silent, as the first running frame is, and the pattern fires from the next step boundary. Phase to Clock stays on the current step, with no wait. Plugging a phase cable in Clock mode is a change from Clock to Phase, and pulling it is a change back. Pulling it in Phase mode hands the module to the bar, silently, in the same way.
- **Rotation** goes round the pattern, so a value at or above `steps` still plays.
- **Outputs.** `trigger` is high for one sample on entering a hit step, from either direction. `gate` rises on entering a hit step and falls after `length` of the step (rule below), or on leaving the step, whichever comes first. `accent` is a trigger on entering the step that holds pattern step 0, the pattern's first hit. With 0 hits, nothing fires.
- **Length** is the share of a step the gate stays high. Only the module knows how long its step is, so the share is set here and not on a gate module after it. `trigger` and `accent` do not depend on it. The gate is high on the frame that enters the hit, at any length, so it is never shorter than one frame. Once it falls, it stays low until the next hit.
  - **At 100%**, which is every value that reads 100% on the knob, from 0.995 up, the gate never falls inside the step: it is high until the step is left, exactly as with no `length`. Two hits next to each other then give one unbroken gate, as a tie does, and `trigger` marks each hit. *Why:* the default keeps every patch and reference render as it was. To play each hit as its own note, set a length below 100%, or start the envelope from `trigger`. Below 100%, two adjacent hits are two gates only when the fall comes at least one frame before the next hit; on a step a few frames long, such as 99% of 10 frames, they still join, so use `trigger` there.
  - **Phase:** the gate falls on the first frame where the phase has moved `length` of a step away from where it entered the step, in either direction, measured with the steps the step was entered with. *Why:* the position comes from the phase, so the fall is exact at any tempo, as the tempo changes, and when the phase runs backwards.
  - **Clock:** the step's length is taken as the time between the last two clocks. The gate falls on the first frame at or past `length` × that time after the clock that entered the step. The time counts from that clock alone: a later clock that enters no step, as after a change to Phase mode, does not restart it. Before the module has seen two clocks there is no measurement, and the gate stays high for the whole step. Every rising edge on `clock` counts, in every mode, and a `reset` does not clear the measurement. *Why:* a reset on each bar is common, and clearing the measurement would make the first hit of every bar a whole step long. The gate always falls when it leaves the step, so a stale measurement, such as one taken before a long pause in the clock, never holds a gate past its step. *The cost:* when the clock slows, a gate below 100% falls by the old, shorter time; when it speeds up, the next clock ends the step first.
  - **Changes apply at the next step**, as for the pattern: `length` is read when a hit step is entered, and it does not glide. *Why:* an LFO on `length` then sets each hit's length, and a gate's fall cannot step audibly.
- **Changes apply at the next step.** The pattern for a step is taken when the step is entered, so turning a knob never cuts a step in half.
- In Phase mode, the first frame counts as entering its step (rule 3), so a pattern that starts on a hit fires at once. With nothing on `phase`, that is so only at the very start of a bar, which is where a new engine's transport starts.
- [Euclidean rhythms](../learn/euclidean-rhythms.md) explains the spread and the wait.

## Gate shaper (MT-GATE-01)

`core.gate.shaper`: gives each gate a set length, delays it, or both. It fires when the shaped gate starts and when it ends.

| | |
|---|---|
| Inputs | `gate` (gate, default 0), `reset` (trigger, default 0) |
| Outputs | `gate`, `start`, `end` |
| Parameters | `length_mode`, "Length mode": 0 Seconds (default), 1 Notes, 2 From input, 3 Percent. `delay_mode`, "Delay mode": 0 Seconds (default), 1 Notes, 2 Off. With Off, each gate starts at once. `retrigger`: On (default) or Off. In seconds: `length`, 0.001 to 10 s, default 0.01 s, logarithmic, and `delay`, 0 to 2 s, default 0, on the [time mapping](modulation.md#parameter-mapping). In notes: `note`, one of the Clock's rates, default 1/16, and `delay_note`, one of the Clock's rates, default 1/16. In percent: `percent`, "Length percent", 1% to 100%, default 50%. The Gate Shaper is at version 2: "no delay" is the mode Off, not a note ([ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md)) |
| Panel | Select lists for `length_mode` and `delay_mode`, and a toggle for `retrigger`. Knobs for the two times, each in the unit of its mode, captioned "Length" and "Delay" in all of them ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)). Everywhere else they are "Note length", "Note delay", and "Length percent", so a list of all five tells them apart. With From input, no length knob shows. A [gate lamp](module-faces.md#a-lamp-beside-one-jack) beside the `gate` jack, of the Gate kind, since a gate can start and end inside one block. Each knob stands under its mode list: Length under Length mode, Delay under Delay mode. The names "Length mode" and "Delay mode" (Brylie, 2026-12-03) keep the lists apart from the knobs, "Length" and "Delay" |

- **A rising edge on `gate` starts one shaped gate**, after the delay. So a trigger and a held gate work alike.
- **Seconds and Notes:** the gate lasts the length, whatever the input does. **From input:** it lasts as long as the input was high, so the whole gate moves later by the delay.
- **Percent:** the gate lasts `percent` of the [time between gates](logic-and-gate-tools.md#the-time-between-gates), rounded to whole samples and at least one. The first gate, with nothing measured yet, lasts `length`, the Seconds length. A delay does not change it. At 100% and a steady tempo each gate lasts until the next, so they join into one: `start` still fires for each, but an envelope on `gate` sees no new edge.
- **Each time has its own mode**, so a length in seconds can go with a delay in notes. *Why:* a length from the input has no unit, so one unit for both times left a setting that did nothing (Brylie, 2026-12-03).
- **A gate keeps its settings.** The modes, the length, and the delay are read on the frame of the rising edge, and later changes reach the next gate. *Why:* a turned knob never cuts a gate in half, and a tempo change never stretches one.
- **Whole samples.** A time is rounded to the nearest sample, once. A length is at least one sample. *Why:* the count is the same at every block size.
- **Notes** are the Clock's note lengths ([clock](clock.md)) at the tempo and the time signature of the input's rising edge. They come from the tempo, not from the moving position, so they also work while the transport is stopped.
- **`retrigger`** says what a gate does when its start comes while another plays. Restart: the new one takes over, `start` fires, and the output stays high with no gap, so `end` fires only once, for the new gate. Ignore: the new one is dropped. This is judged when the gate is due, not when its edge came, with the setting of that frame.
- **`start` fires on a gate's first frame. `end` fires on the frame after its last.** When one gate ends on the frame another starts, both fire, and the output stays high. The next module then sees one long gate. *The cost:* a gate with a set length as long as its period never goes low. A shorter length leaves a gap.
- **On one frame** the order is: `reset`, the fall of the input, the end of the gate that plays, gates that are due, then the rise of the input.
- **`reset`** ends the gate that plays and drops every gate that waits. `end` does not fire. *Why:* nothing ended by itself, and a patch that runs something on `end` must be able to stop. An input that is high at the reset must fall and rise again.
- **Up to 512 gates wait**, in order of their starts. With more, the gate that would start last is dropped, and that can be the new one. When a From input gate is dropped while its input is still high, its fall does nothing. *Why the last:* the gates that play first stay right. A 2 s delay holds 256 gates per second. The longest delay in notes, 6 bars of 4/4 at 20 BPM, is 72 s and holds 7 per second.
- **Memory and time.** The queue takes 8 KB per voice, and the module about 8.3 KB. Nothing is allocated while it plays. A gate finds its place in at most 10 steps, and moves the gates before it or those after it, whichever are fewer: at most 256, and with a steady delay none. Measured at 48 kHz on an Apple M1 Pro with `cargo bench -p kudelma-modules --bench engine -- gate-shaper-burst`, 16 voices with about 23,500 gates per second each, which the benchmark checks, in From input mode, per block of 128 samples, which lasts 2,667 µs: a median of 52 µs with one delay for every gate, 72 µs with a random delay, where each gate goes among the others, and 68 µs with a falling delay, where for its first 0.36 s each gate goes to the front of a full queue. The delay is on the time mapping: the random delay is noise at depth 0.1 around 20 ms, about 9 to 43 ms, and the falling delay a ramp at depth 0.5 from 2 s down to about 45 ms. The load average was 75 to 85 on 10 cores, so other programs held up some blocks: the slowest block of the falling delay took 41 ms, and of the other two at most 82 µs.
- `length` and `delay` are not smoothed: each is read once per gate.
- Its face waits for the Event lanes ([#951](https://github.com/brylie/LoomDSP/issues/951)).
- [Triggers and gates](../learn/triggers-and-gates.md#when-a-pulse-must-be-longer) explains why a pulse sometimes must be longer.

## Selector (MT-ROUTE-01)

`core.route.selector`: picks one of up to eight inputs.

| | |
|---|---|
| Inputs | `in1` to `in8` (default 0), `step` (trigger, default 0), `select` (default 0), `reset` (trigger, default **transport reset**) |
| Output | `out` |
| Parameters | `mode`: 0 Step (default), 1 Select, 2 Random. `count`: whole number 2 to 8, default 4. `fade`: 0 to 1 s, default 0.005 s, on the [time mapping](modulation.md#parameter-mapping). `allow_repeats`: Off (default) or On. `seed` (rule 1) |
| Panel | The lamp column beside the inputs ([module faces](module-faces.md#the-lamp-column)), then one row: a select list for `mode` ([panels](panels.md), rule 6), a number for `count` (principle 11), and a knob for `fade`. `allow_repeats` and `seed` in the inspector only. |
| Displays | `picked`: the input in use, counted from 1. `fading`: the input a fade leaves, counted from 1, and 0 when no fade runs. `mix`: the picked input's share of the gains, 0 to 1, and 1 when no fade runs |

- **Mode** is a setting, not chosen by which input has a cable ([M1 modules, Sample and hold](p1-modules.md#sample-and-hold-corerandsample-hold)).
- **Step:** the module starts on input 1 and passes it through. After start or `reset`, the first `step` stays on input 1, and later ones move to the next input, wrapping after `count`. A `reset` and a `step` on the same frame give input 1. *Why:* a bar clock on `reset` and a beat clock on `step` then start each bar on input 1, as on [Euclidean rhythm](#euclidean-rhythm-mt-gate-02).
- **Select:** the input is `floor(select × count)`, with `select` clamped to 0 to 1 and the result to `count − 1`; so 0.6 with 4 inputs picks the third. `select` is a phase (range 0 to 1), the same "which one of N" as Scale and Tuning's `scale` output, so that output picks the input of the same number. A non-finite `select` holds the current input. A `step` is ignored, and does not change the wait.
- **Random:** each `step` trigger picks an input at random from the first `count`. With `allow_repeats` off, it never picks the current one again. `reset` restarts the sequence and goes to input 1. The next `step` takes the first draw and can move, because waiting only applies to Step mode. A `reset` and a `step` on the same frame also take that first draw. Only a pick in Random mode draws a number, so Step and Select do not use them up.
- `reset` goes to input 1 and restarts the random sequence in every mode (rule 2), so a later switch to Random is repeatable. A modulated `seed` restarts the sequence too. The module starts on input 1. A change of `mode` keeps the current input and the wait.
- **Stereo.** Both sides make the same picks unless a stereo modulation source is assigned to a Selector parameter. Its channel stays out of its seed, and a new right side copies the left side's random stream ([ADR-0036](../adr/0036-a-seeded-route-keeps-both-sides-together.md)). `step`, `select`, and `reset` downmix, so a stereo cable on them cannot part the sides. A stereo modulation source can, because each copy gets its own side ([stereo](stereo.md), rule 17).
- Lowering `count` below the current input moves to the last input in use.
- **Fade.** Each input has a gain that moves in a linear ramp toward 1 (the chosen input) or 0 (the others) over `fade` seconds. The output is the sum of each input times its gain over the sum of the gains. An input at gain 0 is left out, so an infinite one not in use cannot make NaN. At 0 the switch is instant. *Why:* an instant switch clicks on audio; a linear ramp never overshoots, so the output stays between the inputs, and dividing by the sum keeps the level steady when switches come faster than the fade.
- **Face:** the lamp column. A cell beside each input up to `count`, lit for `picked`; during a fade the picked cell fills by `mix` and the `fading` cell by the rest. The inputs draw no names; each keeps its name as hover text. `fading` names the input with the largest gain other than the picked one, and `mix` is the picked input's share of the gains, so a new pick in the middle of a fade shows the two loudest inputs. *Why only two:* a module has at most eight display values, so a gain for each input does not fit beside `picked`. Spoken: "Selector, Step mode. 4 inputs. In 2 passes." During a fade: "Fading from In 1 to In 2."

## Phase shift (MT-PHASE-05)

A built form of the Phase warp type (ADR-0017): small, cheap, and the way to fire at a chosen point of a cycle ([phase and cycles](../learn/phase-and-cycles.md#crossing-a-point-shift-then-detect)). The other forms are [Phase warp and Phase mirror](#phase-warp-and-phase-mirror-mt-phase-05).

`core.phase.shift`:

| | |
|---|---|
| Inputs | `phase` (phase, default **bar phase**), `offset` (default 0) |
| Outputs | `phase`, `trigger` ([the trigger of a phase module](clock.md#the-trigger-of-a-phase-module)) |
| Parameter | `offset`: −1 to 1, default 0 |
| Panel | A knob for `offset` |

- The output is `fract(phase + offset parameter + offset input)`.
- A non-finite `offset` input reads as 0, and a non-finite `phase` gives 0. *Why:* a phase module must not pass NaN on to oscillators.

## Phase warp and Phase mirror (MT-PHASE-05)

Two more forms of the Phase warp type. They move time inside the cycle, and leave the length of the cycle alone. [Phase and cycles](../learn/phase-and-cycles.md#bending-a-phase) explains the idea.

`core.phase.warp`:

| | |
|---|---|
| Input | `phase` (phase, default **bar phase**) |
| Outputs | `phase`, `trigger` ([the trigger of a phase module](clock.md#the-trigger-of-a-phase-module)) |
| Parameters | `shape`: 0 Bend (default), 1 S-curve, 2 Skew. `amount`: −1 to 1, default 0, smoothed |
| Panel | A read-only [preview](panel-widgets.md#read-only-shape-preview) of the curve, a select list for `shape`, a knob for `amount`, and two readouts, "At 0.25" and "At 0.75": the output where the input is a quarter and three quarters through its cycle |

- **Bend:** with a positive amount slow at first, then fast. With a negative one, fast at first.
- **S-curve:** with a positive amount slow at both ends and fast in the middle. With a negative one, the other way round. The middle stays in the middle.
- **Skew:** two straight lines that meet where the output is one half. With a positive amount the first half takes longer, with a negative one the second half does.
- **Why one module for three shapes:** they have the same one knob, so a player can turn through the shapes and keep the amount. Mirror goes back to where it began, which none of the three does, so it is its own module.
- **At 0 the phase passes through** bit for bit. At −1 and 1, the fastest part runs at 8 times the input's speed. For Bend and S-curve the slowest runs at one eighth of it. For Skew it is 8/15: its two lines each cover half of the output, and the fast one takes 1/16 of the cycle, so the slow one takes the other 15/16. *Why 8:* it is a strong bend, and the output still crosses a wrap in one jump of more than half a cycle, which is how a reader tells a wrap from a step ([phase and cycles](../learn/phase-and-cycles.md#why-more-than-05)).
- **Each shape starts at 0 and only rises,** so cycles still line up: the output wraps on the same sample as the input. This holds while the amount is steady and the input moves less than 1/16 of a cycle per sample.
- **The opposite amount undoes Bend and S-curve,** so two in a row give the phase back, to within rounding. Skew has no such pair.
- **Never 1.** A result that would round up to 1 is the last value below it. The place 1 is the place 0, and a reader would be a whole cycle wrong for a sample.
- A non-finite phase gives 0.
- **The readouts and the preview.** The readouts follow what plays, so they move with modulation. They are text, which a screen reader reads and the curve is not. The preview shows the knobs.
- The curves are in `kudelma_dsp::phase::warp` ([DSP algorithms](dsp-algorithms.md)). Bend and S-curve are the bias and gain of C. Schlick, "Fast Alternatives to Perlin's Bias and Gain Functions", Graphics Gems IV, 1994, pages 401 to 403.
- Its face, a transfer curve, waits for its archetype ([#951](https://github.com/brylie/LoomDSP/issues/951)).
- **Out of scope:** smoothing the output phase. It delays the phase, and no use needs it. The amount is smoothed, as the table says.

`core.phase.mirror`: runs a phase to its end and back within one cycle.

| | |
|---|---|
| Input | `phase` (phase, default **bar phase**) |
| Outputs | `phase`, `trigger` ([the trigger of a phase module](clock.md#the-trigger-of-a-phase-module)) |
| Parameter | `turn` ("Turn"): 0% to 100%, saved 0 to 1, default 50%, smoothed over 5 ms |
| Panel | A [waveform face](module-faces.md#the-waveform-face), the phase out over the phase in, with a handle for `turn`, and a knob for it. The display `phase_now` is the phase that comes in |

- **Turn is the place in the cycle where the phase turns back.** With input `p` and turn `t`, the output is `p / t` while `p < t`, and `(1 − p) / (1 − t)` from there. Both parts always reach from end to end, so a shorter part runs faster. At 50% both run at twice the input's speed.
- **At 100% the phase only runs forward:** the output is the input. **At 0% it only runs backward:** the output is `fract(1 − p)`. *Why `fract`:* an input of 0 then gives 0 and not 1, so the cycles still line up.
- **Three places are exact, bit for bit.** At 50% the output is `1 − |2p − 1|`, at 100% it is the wrapped input, and at 0% it is `fract(1 − p)` in `f32`. *Why:* the general form rounds differently, and a phase that only passes through or only turns round must not change.
- **It never wraps** between 0% and 100% while its input moves smoothly. A jump of the input is still a jump. So its trigger comes from its input ([turnarounds](../learn/phase-and-cycles.md#turnarounds-look-upstream)).
- A steep part can move more than half a cycle in one frame, which a reader takes for a wrap. It needs a part shorter than two frames.
- **Its top is the last value below 1.** *Why:* 1 is the place 0, so a reader would be a whole cycle wrong for a sample.
- The curve is `kudelma_dsp::phase::warp::turn`.

## Macro (MT-UI-02)

`core.control.macro`: one knob whose value is a signal. Assign its output to many parameters with different depths, so one knob shapes a whole sound ([modulation, Example: a macro](modulation.md#example-a-macro)).

| | |
|---|---|
| Inputs | none |
| Output | `out` |
| Parameters | `value`: 0 to 1 on "0 to 1", -1 to 1 on "-1 to 1", default 0. `range`: "0 to 1" (default), "-1 to 1" |
| Panel | The number line, the Value knob, and the Range list |

- The output is `value`, smoothed over 5 ms (M1 rule 3).
- **Range** sets the span of both `value` and `out` ([ADR-0095](../adr/0095-a-port-range-may-follow-a-choice.md)). On "-1 to 1", `out` is bipolar: its number line is centred on 0, and the knob's arc starts at the top, at 0 ([visual system, Knobs](visual-system.md#knobs)). A patch saved before Range existed loads with "0 to 1" and sounds the same. *Why a list, when each assignment can set its own polarity:* a player who wants one knob to push some sounds up and others down from the middle needs to see that middle on the knob and the line, and an assignment's polarity does not show on the Macro.
- **A change of Range keeps the value where it can.** On "-1 to 1", a value from 0 to 1 stays. On "0 to 1", a value below 0 is clamped to 0, and the output glides there over the 5 ms smoothing, so it never steps. This is the rule of [control ranges](control-ranges.md), rule 6: the knob always shows the real value.
- Range is graph-shaping: a change recompiles the patch, so every assignment from `out` takes the new polarity ([modulation](modulation.md), rule 4). It is not a modulation or MIDI target.
- The ID is in the Control category (`control`), with Button (MT-UI-01).

## Pitch quantiser (MT-PITCH-02)

`core.pitch.quantise`: snaps a pitch signal to the nearest note of a scale.

| | |
|---|---|
| Inputs | `in` (pitch, default 0), `trigger` (trigger, default 0) |
| Outputs | `out` (pitch), `changed` (trigger) |
| Parameters | `mode`: 0 Continuous (default), 1 On trigger. `scale`: 0 Patch (default), 1 Own ([TR-08](scale-and-tuning.md#following-the-scale)) |
| Data | `scale`: a one-lane gate pattern, one cell per pitch class (Own only). A slot never set has every class in. |
| Panel | The [pitch line](module-faces.md#the-pitch-line) across the top, 14 × 4. Under it select lists for `mode` and `scale`. With Own, a [step grid in the keys layout](panel-widgets.md#step-grid) captioned "Own scale", with the note held as the playing cell (the display value `note`, a step of the tuning counted from 1, and 0 while no note is held). With several voices it is the first voice's, as [display values](polyphony.md#rules) are. Own's scale counts no steps from a root, so it has no root mark. |

- **Snapping:** `out` is the note of the scale nearest to `in` in pitch, in any octave of the tuning ([scale and tuning](scale-and-tuning.md#tunings)). A scale with no notes in gives `out = in`.
- **Numbers.** `in` becomes cents as `f64::from(in) × 12000`, which is exact, and every comparison (the nearest note, a tie, the hysteresis thresholds) is made in those cents against the tuning's classes. `out` is the note's pitch as the tuning gives it, so every module that snaps to a note gets the same value. *Why:* in 32 bits, a pitch such as 0.05 rounds onto the midpoint between F and G and picks the wrong one.
- **Hysteresis:** to move from the current note to a neighbour, `in` must pass the midpoint between them by 10% of the gap. Each side uses its own gap, so in a just tuning the thresholds below and above a note differ. *Why:* a slow or noisy input near a midpoint never flickers between two notes. A jump past several notes goes straight to the nearest one.
- **The first frame** after a reset (a load, Panic, or a new voice copy) snaps `in` to the nearest note, the lower one on an exact tie, and fires no `changed`. *Why:* a reset never makes a sound by itself.
- **A key change** (Continuous): if the held note is no longer in the scale, the next frame snaps afresh, as on the first frame, and fires `changed` if the note differs. If it is still in, it stays the current note, and hysteresis goes on against its new neighbours, so it can still move on that frame. Holding D with `in` at 290 cents, C major to C minor moves the note to Eb, because the threshold up is now 260 cents, not 320.
- **A tuning change** forgets the note: the next snap is a first-frame snap, and it fires `changed` if the pitch differs. *Why:* a note is a class of the tuning, and class 7 is 700 cents in 12 equal but about 442 cents in 19 equal.
- **An empty scale** (no class in): `out = in`, a NaN included, and `changed` stays low. In On trigger mode, each edge holds the input as it is. The current note is forgotten, so the first note once the scale has notes again is a first-frame snap, and it fires `changed`. For Own, a slot never set has every class in; a lane with every cell off is empty.
- **Input that is not a number:** a NaN or infinite `in` holds `out` and fires no `changed`; before the first note, `out = in`. With an empty scale, `out = in`, a NaN included. A huge finite `in` still gives a note.
- **Mode** is a setting, not chosen by a cable on `trigger`. Continuous: `out` follows `in` all the time. On trigger: sample and hold. On each rising edge of `trigger` (rule 3), `in` is snapped to the nearest note, the lower one on a tie, with no hysteresis, and held. Before the first edge, `out` is the first finite frame's snap. Between edges nothing moves, a key or tuning change included; an edge on the sample the scale changes uses the new scale.
- **`changed`** is a one-sample trigger whenever `out` moves to another note, including after a key change. *Why:* it can fire an envelope, so a quantiser plays notes by itself.
- Snapping to the notes being held is not in this version. Held notes arrive as per-voice gates and pitches ([polyphony](polyphony.md), ADR-0038), so a later version can read them from a polyphonic input.

## Multi-lane sequencer (MT-SEQ-01)

`core.seq.lanes`: four lanes of stored steps, each with its own length, for gates, pitches, or values.

| | |
|---|---|
| Inputs | `phase` (phase, default **bar phase**), `clock` (trigger, default 0), `reset` (trigger, default **transport reset**), `select` (default 0) |
| Outputs | Grouped by row: `gate1`, `value1`, `accent1`, then the same for rows 2 to 4, labelled "Row 1 gate", "Row 1 value", "Row 1 accent", and so on, the name a screen reader hears and the hover text shows over each band's symbol (`the_bands_symbols_have_full_names_in_the_tree`) |
| Parameters | `read`: 0 Phase (default), 1 Clock, 2 Select. `division`: whole number 1 to 64, default 16 (Phase mode, or any mode with a phase cable). `steps1` to `steps4`: whole number 1 to 64, default 16. `rate1` to `rate4`: 0 ×¼, 1 ×⅓, 2 ×½, 3 ×1 (default), 4 ×2, 5 ×3, 6 ×4. `type1` to `type4`: 0 Gate, 1 Pitch, 2 Value; defaults Gate, Pitch, Value, Gate. `length`: 0.05 to 1, default 0.5. `scale`: 0 Patch (default), 1 Own. `root`: whole number 0 to 63, default 0 (Own only). `seed` (rule 1) |
| Data | `pattern`: 4 lanes of up to 64 steps, with step attributes ([data kinds](panel-widgets.md#data-kinds)). `scale`: a one-lane gate pattern (Own only) |
| Displays | `step1` to `step4`: the step each lane plays, from 1; 0 before its first. `cycle`: the place in the line-up cycle, 0 to 1. `cycle_length`: the line-up cycle's length in bars, or in clocks in Clock mode; 0 when there is none to show (see The line-up readout). |
| Panel | Beside the outputs ([beside the ports](panels.md#tile-layout-68)), 44 × 17, and 43 until [the row's type](#the-rows-type) is built. On top, centred: a select list for `read`, a Number for `division` (counts are Numbers, module audit A-30), and the attribute picker. Under them, a step grid (rows layout) for `pattern`, every lane drawn as a lane of both, 16 steps across, scrolling to 64. A column left of the cells has a select list for each lane's `type<i>`, with the lane's number: "2 Pitch" ([lane names](panel-widgets.md#step-grid), [the row's type](#the-rows-type)). Each lane's outputs stand in a [band](panels.md#output-bands) at the right, joined to the lane by a dotted thread, and the lane's progress shows on its playing step. Right of the grid stand its length `steps<i>` as a Number and `rate<i>` as a select list, each box [level with the lane's cells](panels.md#tile-layout-68). The two columns have one heading each, "Steps" and "Rate", over the first lane; each control's accessible name stays its own, "Steps 2". Under the grid, centred: the line-up readout, as two readouts with their own text, "Line-up" 14 wide and "Now" 6 wide with a [strip](panel-widgets.md#readout), and a knob for `length`. `type1` to `type4`, `scale`, `root`, and `seed` in the inspector. |

#### The row's type

**Status:** Agreed. **Not built yet:** the type is set in the inspector, the tile is 43 units wide, and its column of names takes no press.

- **The label is the control.** A click on "2 Pitch" opens a list: Gate, Pitch, Value. With the lists, the tile is 44 units wide.
- **The steps stay.** A row stores its gates and its values apart, so a new type changes only what the Value output means. Going back gives the same row. The change is one undo step, and is heard from the next step the row enters.
- **A row that nobody has edited takes the new type's starting steps.** *Why:* Pitch and Value rows start with every step on, and Gate rows with every step off. Without this, rows 2 and 3 of a new sequencer would play on every step as soon as they become drums. A row still counts as not edited when its steps equal its type's starting steps.
- **The jacks and cables stay.** Every row has Gate, Value, and Accent outputs, whatever its type. A cable from Value then carries another kind of value, and a Pitch input reads a level of 0 to 1 as up to 10 octaves. The jack's hover text says what it sends: "Row 2 value: a note of the scale".
- **Spoken:** "Row 2 type, Pitch, combo box". The row's group is "Row 2, Pitch".

Acceptance criteria:

- [ ] A change of type and back gives the same steps, and each change is one undo step (test).
- [ ] A row with its starting steps takes those of the new type, and a row with one edit keeps every step (test).
- [ ] The list opens and chooses with the keys of a select list, and a reader hears the row, the type, and the new choice (headless `Ui` test).
- [ ] No cable is removed when a type changes (test).

**Settled:** four fixed lanes, each with its own length, so lanes can run in polymeter. *Why four:* ports are static in a descriptor. *Why own lengths from the start:* a 5-step lane against a 16-step lane is one of the quickest ways to make a pattern that keeps changing; so own lengths ship with the first sequencer, in M3 (FR-LIB-14). Per-lane rate ships with it (below). Per-lane direction comes later (FR-LIB-14).

**Reading** (`read` picks the source while `phase` is unplugged): **a cable in `phase` drives every lane by the Phase rule, whatever `read` says, Select included** ([ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)). `clock` and `select` are then ignored, and `reset` works as the Phase rule says. A voice past a narrower phase cable counts as unplugged, so it still uses `clock` or `select`, and the "Not used" line below describes the module as a whole. Plugging the cable enters the phase's step on the next frame where it differs. Pulling it in Clock mode stays on the current count until the next clock, as on [Euclidean rhythm](#euclidean-rhythm-mt-gate-02); in Select mode the lanes enter the steps `select` points at. While the cable is in, `read`, `clock`, and `select` say "Not used while a phase cable is connected", in the inspector, the hover text, and to a screen reader, as on [Euclidean rhythm](#euclidean-rhythm-mt-gate-02).

- **Phase:** `division` sets one step length for all lanes, as steps per phase cycle. With a cable in `phase`, the module counts the cable's cycles (a forward wrap is a fall of more than 0.5, as in [phase and cycles](../learn/phase-and-cycles.md#finding-the-end-of-a-cycle), and counts up; a backward wrap is a rise of more than 0.5, such as 0.01 to 0.99, and counts down). The step count is `cycles × division + floor(phase × division)`, and lane `i` plays step `count mod steps_i`. Plugging the cable starts `cycles` at 0, so the count is `floor(phase × division)`, and a lane enters that step on the next frame where it differs. *Why:* a true polymeter. Lanes share a pulse and drift against each other: 5 steps against 16 line up again every 80 steps.
- **With nothing in `phase`, Phase mode counts from the transport's position:** the count is the position in bars times `division`, rounded down. So a transport Reset goes to step 1, a jump lands on the step for its position, and only a cable's wraps are counted. A change of time signature is a jump ([clock](clock.md), rule 10). A stopped transport holds the step.
- **Clock:** the module starts waiting before the first step, and `reset` returns it to that wait, as on [Euclidean rhythm](#euclidean-rhythm-mt-gate-02). The next `clock` makes the count 0, and each later `clock` adds one. Lane `i` plays `count mod steps_i`.
- **Select:** lane `i` plays step `floor(select × steps_i)`, with `select` clamped to 0 to 1 and the result to `steps_i − 1`.
- In Phase and Select modes, `reset` makes the current frame step 0 in every lane, and the module starts at step 0. In Phase mode a reset stores the source's place (cycles plus phase, or the transport's bars), and later counts are `floor(place × division) − floor(stored × division)`: with `division` 4, a reset at phase 0.3 makes phase 0.5 count 1, as the steps are whole quarters of the cycle. A transport jump clears a stored reset only while nothing is in `phase`; a cable's reset stays. On a frame with both a jump and a reset edge, the jump clears first and the reset then stores, so that frame is step 0.
- **A change of `division` reaches each lane at its own next count move.** The lane judges that move with the division it entered with, then takes the new one, so a turn of the knob never cuts a step short. A lane with `steps` 1 never changes its step number, but its count still moves, so it takes the new division the same way.
- A lane **enters a step** when its step number changes. In Phase and Select modes it also enters on the first frame (rule 3). In Clock mode the first entry is the first clock. Edits to the pattern or the parameters apply when a step is entered, never mid-step. Each rule here is for a lane that reads by its mode; a cable in `phase` makes every mode read by the Phase rule (see Reading above).

**Rate:** each lane moves `rate<i>` steps for each step of the shared count.

- In Phase mode, lane `i`'s count is `floor(place × division × rate_i)`, where `place` is the cycles plus the phase, or the transport's bars, and it plays step `count_i mod steps_i`. A stored reset is measured the same way: `floor(place × division × rate_i) − floor(stored × division × rate_i)`. So lanes at ×1 and ×2 meet on every step of the ×1 lane.
- In Clock mode, a lane at ×1 moves one step per clock. A lane at ×n (2, 3, or 4) lands its count on `clocks × n` at each clock, and moves through the steps between at equal parts of the last interval between clocks. A clock that comes early cuts the steps still to come and lands on `clocks × n`; a clock that comes late leaves the lane on its last step between until it comes. So the lane never drifts from the clock. Before the second clock there is no interval, so it moves one step per clock. A lane at ×½, ×⅓, or ×¼ moves one step every second, third, or fourth clock, counted from the first clock.
- In Select mode with no phase cable the rate is not used. A phase cable overrides the mode and uses the rate in every mode, so the four rate lists always show on the tile, and their description says when they apply: in Phase and Clock modes, and whenever a phase cable is plugged in. A rate set in Select mode is kept. *Why not hide them:* hiding on the stored mode would hide a control that a phase cable makes change the sound, the worse error.
- A change of rate reaches the lane at its next count move, as a change of `division` does.

*Why per lane:* a lane at ×2 against one at ×1 of the same length is a pattern and its double-time variation, and lengths alone cannot make it (Brylie, 2026-12-13). *Why fixed ratios, not a free number:* each lane lands on the shared count often enough for the line-up readout to have an answer, and ×⅓ and ×3 give triplet feels.

**Outputs:** every lane has a gate, a value, and an accent output, whatever its type. *Why:* one row can drive both a pitch and an envelope (Brylie, 2026-12-13).

- `gate<i>`: a cell whose gate is on and that plays sets the output high for `length` of the step, then low. Repeat splits it. A cell whose gate is off is a rest, and leaves the gate low. This holds on every lane type. In Phase mode, and in any mode while a cable is in `phase`, the time within a step comes from the phase. In Clock mode the step is the last interval between clocks divided by the rate, in samples: half the interval at ×2, two intervals at ×½. Before the second clock, the gate stays high for the whole step. Once a step has run its length while a clock is late, the gate stays low until the clock comes. In Select mode a gate is high while its cell is selected.
- `value<i>`: what the lane's type makes of the cell's value (below). On a gate lane it is the cell's value, 0 to 1, so a gate lane can still set a level. On a rest, or on a step that chance skips, it holds its last value.
- `accent<i>`: as under Step attributes.
- A new module's pattern has every gate on in its Pitch and Value lanes (lanes 2 and 3), so they play every step until a rest is made, and every gate off in its Gate lanes (`DataDefault::Gates`).

**Lane types:** a lane stores its gates and its values apart ([patterns](module-data.md#patterns)), so changing its type loses nothing. The type changes what `value<i>` means, not what the cells hold: the grid draws every lane as a lane of both.

- **Gate:** `value<i>` is the cell's value, 0 to 1.
- **Pitch:** each cell is a scale degree. Its value from 0 to 1 picks a degree over two octaves above the scale's root (rounded to the nearest of the scale's notes in those two octaves). `value<i>` is that note's pitch. A key change moves the notes with it from the next step the lane enters, as an edit does; a switch on the same frame as a step entry uses the new key. *Why degrees:* a pattern stays in key when the scale changes.
- **Value:** each cell is a value from 0 to 1, output on `value<i>` as is. Scale it with modulation depth or a Depth and Offset module.

**Step attributes** (settled, included now):

- **Chance** (0 to 1, default 1): on entering a step, the lane draws a random number; the step plays only if it is below the chance. A step that does not play leaves its gate low and holds its value at the last one. Each lane has its own stream from the seed, and draws on every step it enters, whether or not it needs the draw. *Why:* changing one step's chance never changes what the other steps do. `reset` restarts the streams (rule 2).
- **Repeat** (whole number 1 to 4, default 1): a step's gate is split into that many equal parts, each with a gate for `length` of its part, on every lane type. The value is set once, at the step.
- **Accent** (on or off, default off): `accent<i>` is high with the same timing as a gate on lane `i`, on accented steps that play. *Why separate outputs:* gates stay plain gates, and accent can drive a level, a filter, or a second envelope.

**Length:**

- Beside each lane, its length `steps<i>` is a Number ([Number](panel-widgets.md#number)). It is the way to lengthen a row.
- A row ends at its length: the steps past it are not drawn, as on every step grid with a length parameter ([Step grid](panel-widgets.md#step-grid)), and the tile keeps its width. They keep their data, so lengthening a row finds its values still there (Brylie, 2026-12-13 and 2026-12-18).

**The line-up readout:** under the grid, captioned "Rows line up again after", it says "N bars", with a strip along its bottom showing where the whole cycle is now. The screen shows no bar number (Brylie, 2026-12-17); a screen reader hears the place, "Bar k of N", in the tile's description.

- A lane's cycle is `steps_i / rate_i` steps of the shared count. The whole cycle is the least common multiple of the four lanes' cycles. It is counted in twelfths of a step, so every rate gives a whole number: `L = lcm over i of (12 × steps_i / rate_i)` twelfths. Then `N = L / (12 × division)` bars.
- N is written as a whole number, or with ½, ⅓, or ¼ where it is one ("2½ bars"), else to one decimal. Above 999 bars it says "More than 999 bars" and shows no strip, and `cycle_length` reads 0.
- In Phase mode with a cable in `phase`, it counts the cable's cycles: "N cycles". In Clock mode it counts clocks: "N clocks", with `L / 12` clocks. In Select mode it says "No cycle: Select leads" and shows no strip.
- The place in the cycle is the `cycle` display: the count since the start or the last reset, modulo `L`, over `L`. Its strip moves at the panel's light rate; with reduced motion it moves once a bar.
- The readout is one readout, "Rows line up again after", whose text is the length, and a screen reader reads it as text: "Rows line up again after: 5 bars". The place, "Bar 2 of 5" ("Clock k of N", "Cycle k of N"), is the tile's spoken description (`place_text`), empty where the readout shows no strip. The place is not announced as it moves. *Why:* the strip shows the place at a glance without a number to read, and a screen reader still finds it on asking.

**Per-lane phase ring:** a small [ring](panel-widgets.md#ring) beside each lane shows the lane's place in its own cycle, `(step<i> − 1) / steps_i`, so it moves once a step, with reduced motion too. It has the phase ring's look ([module faces](module-faces.md)) and is an image named "Row 2 cycle", whose value is "step 5 of 12". *Why once a step:* the step is what the lane plays, and no display carries the fraction within it.

## Chord Sequencer (MT-SEQ-07)

`core.seq.chords`: plays a row of chords from a lane of its own, as notes on its own voices, and moves each note of a chord to a near note of the next. It is a source ([polyphony](polyphony.md#rules), rules 18 to 28), so it replaces Note input in front of a synth. It was named Chord until [ADR-0082](../adr/0082-chord-makes-one-chord.md) gave that name to a module that makes one chord.

| | |
|---|---|
| Inputs | `phase` (phase, default **bar phase**), `clock` (trigger, default 0), `reset` (trigger, default **transport reset**), `select` (default 0), `gate` (gate, default **play gate**), `velocity` (modulation, default 1), `level` (modulation, `Channels::Voices`, default 0). Every input but `level` is `Downmix`. |
| Outputs | `pitch`, `gate`, `velocity`, `pressure`, `timbre` (`Channels::Voices`) |
| Parameters | `read`: 0 Phase (default), 1 Clock, 2 Select. `division`: whole number 1 to 64, default 1 (Phase mode, or any mode with a phase cable). `steps`: whole number 1 to 64, default 4. `octave`: whole number −4 to 4, unit `oct`, default 0. `inversion`, labelled "Invert": whole number 0 to 3, default 0, for steps set to Auto. With Voice leading on, it reaches only the first chord of the lane, and its description says so. *Why "Invert":* it does not share a name with the step's Inversion list, and with Voice leading on it does not invert all the chords. `spread`: whole number 0 to 3, default 0. `voice_leading`, labelled "Voice leading": Off or On, default **On**. `voices`: 1 to 16, default **8**. `mode` ([polyphony](polyphony.md#rules), rule 20), default Oldest. `scale`: 0 Patch (default), 1 Own. `root`: whole number 0 to 63, default 0 (Own only) |
| Data | `chords`: one [chord lane](module-data.md#chords) of up to 64 steps. `scale`: a one-lane gate pattern (Own only) |
| Panel | A [step grid](panel-widgets.md#step-grid) of one chord row for `chords`, 8 steps across, which scrolls through the 64 steps, with a [+ cell](panel-widgets.md#step-grid) that adds a step, in a ninth place, and a unit of room above it for the focus ring. Under it the chord picker: the Root and Shape lists side by side, 9 units wide each, then the Inversion list, 15 wide, beside the `gate` light. Then a row of `read` as a select list, and `division`, `steps` and `voices` as numbers, 4 wide each; then `octave` and `inversion` as numbers, the `voice_leading` switch, and `mode` as a select list. The panel is 18 × 18. `spread`, `scale` and `root` are in the inspector. *Why Spread moves to the inspector:* Voice leading is the module's main idea, and the row has room for four controls. |

- **`voices` defaults to 8, and `mode` to Oldest.** Chord is the one source whose count does not start at 1 (polyphony, rule 12). *Why:* a chord needs voices; at 1 it plays one note of each chord.
- `voices` is described as "With fewer voices than notes, the oldest note is stolen first, often the 7th." The [explainer](../learn/chords-and-voicings.md#voices-and-stolen-notes) says when a stolen note sounds again.
- `gate` is described as "A rise strikes the chord of the step and a fall releases it, so to strike a chord again, send a new gate. With no cable it follows play."

### Reading

`read` picks the source while `phase` is unplugged. A cable in `phase` drives the lane by the Phase rule, whatever `read` says ([#707](https://github.com/brylie/LoomDSP/issues/707#issuecomment-7402551671)): `clock` and `select` are then ignored, and `reset` works as the Phase rule says. Otherwise the lane is read as one lane of the [multi-lane sequencer](#multi-lane-sequencer-mt-seq-01), with its rules for the transport's position, `reset`, and a change of `division`: Phase counts `division` steps per phase cycle, Clock waits for its first clock and then moves one step per clock, and Select plays step `floor(select × steps)`. With the defaults, one chord plays per bar and the lane repeats every 4 bars.

- **Chord enters a step** each time its count moves in Phase and Clock modes, and each time its step number changes in Select mode. It also enters on the first frame in Phase and Select modes, and in those modes `reset` makes the current frame step 0. A constant `select` or a stopped clock never enters a step. *Why the count:* with `steps` 1, the one chord is entered again on every step, so a scale switch still reaches it.
- **A step plays its own entry, or the last entry at or before it in the lane, wrapping round the lane.** An entry is a chord or a **Rest** ([chord lane](module-data.md#chords)). An empty step, and a step whose chord this build does not know, go on with that entry. A lane with no entry is silent. *Why by lane order:* the rule keeps no state, so Select mode, a phase that runs backward, and `reset` all give the same answer; and a progression is written as the chord changes, as on a chord chart, so four chords in eight steps last two steps each (UC10).
- **On entering a step, its entry is resolved again,** and only the difference is sent: note-offs for the pitches that left, then note-ons for the pitches that arrived ([polyphony](polyphony.md#rules), rule 23). The difference is taken against the pitches Chord holds: those it sent a note-on for and no note-off since. The same chord on two steps is held, not struck again. A Rest sends note-offs for every held pitch. Edits to the lane, `octave`, `inversion`, and `spread` apply when a step is entered, never mid-step.
- **A scale-step chord follows a scale switch at the next step it enters** ([polyphony](polyphony.md#a-chord-sequencer-into-the-same-synth-m3), item 5). The new scale reaches Chord on the switch's sample ([scale and tuning](scale-and-tuning.md#following-the-scale)), and Chord uses it from its next step entry. A switch on the same frame as a step entry uses the new scale. A chord written by name with an interval shape does not change; a `scale3` or `scale7` chord counts scale steps from any root, a name included, so it follows the switch too. *Why at the entry:* a chord that changes its notes in the middle of a step sounds like a mistake, and the patch already chooses where steps start.
- **`gate` decides when chords sound.** Its fall sends note-offs for every held pitch, and while it is low no note sounds. Its rise sends note-ons for the whole entry of the current step. While it stays high, step changes follow rule 23. The first frame, and the first frame after `reset()`, with `gate` already high count as a rise.
- **With nothing in `gate`, it reads the play gate,** so stopping the transport releases the chord and starting it strikes it again. *The cost:* in Clock or Select mode, or with a cable in `phase`, a stopped transport also means silence, though the steps could still move. *Why:* eight voices that drone until Panic are worse.
- **The `gate` light** names its state: "Lane is empty" when the lane has no entry, "Waiting for play" when `gate` has no cable and the transport is stopped, and otherwise "On" while a note is held and "Off" when none is. "Lane is empty" wins over the others. The first two draw the light dark, as Off does.
- **The order within a frame:** first the step entry, resolved with the scale of that frame (`ctx.scale_at(i)`), then the `gate` edge. On a frame with a `gate` edge, the step entry only chooses the entry; the edge sends the notes (a rise strikes the new entry, a fall releases every held pitch). So a rise on the frame a step is entered strikes only the new step's chord, and a fall on that frame sends no note-on. *Why:* a square LFO at the step rate, or a gate that ends where a step starts, puts the edge and the step on one frame.
- In Clock mode the module waits for its first clock, with no note, as the sequencer does.

### Resolving a chord

The fields are those of the [chord lane](module-data.md#chords). Each step is resolved on its own, with the tuning and the active scale of that moment ([scale and tuning](scale-and-tuning.md)).

1. **The root.** `Name("C")` is a 12-note pitch: C is 0 cents above class 0, C# 100 cents, up to B at 1,100 cents, in octave `octave`. `Degree(n)` is the `n`th note of the active scale counted up from the scale's root in octave `octave`, the root being 1. Past the scale's last note, the count goes on in the next octave. A scale with no notes in counts as chromatic. Octave 0 holds class 0 at pitch 0.0, middle C in a 12-note tuning, so every name root lies from C4 to B4 at `octave` 0. `octave` moves the chord by whole periods of the tuning, an octave in a 12-note tuning.
2. **The shape.** An interval shape adds its semitones (`major` 0 4 7, and so on, [chord lane](module-data.md#chords)) as 100 cents each, to the root's 12-note cents for a name, or to its class's cents for a degree. Then each note, the root included, moves to the nearest class of the tuning, the lower one on an exact tie, as in the [pitch quantiser](#pitch-quantiser-mt-pitch-02). In a 12-note equal tuning nothing moves. An interval shape ignores the scale, so a major chord on the third degree of C major is E, G#, B.
3. **`scale3` and `scale7`** are the root and the 3rd and 5th scale notes counted up from it, the root being the 1st; `scale7` adds the 7th. When the root is not in the scale, the count starts from the nearest scale note below it, and the root keeps its own pitch. In C major, `Name("Bb")` with `scale3` is Bb, C, E (counted from A), and `Name("C#")` with `scale7` is C#, E, G, B (counted from C).
4. **Inversion.** With Voice leading on, the inversion of every chord after the first is chosen as [Voice leading](#voice-leading) says, unless the step writes its own. Otherwise the lowest `k` notes move up one period (an octave in a 12-note tuning), where `k` is the step's `inversion`, or the module's when the step leaves it out, at most one less than the chord's notes. C major with inversion 1 is E4, G4, C5. *Inversion smooths leaps:* every name root lies in one octave, so A minor is above C major and F major below A minor; inverting a chord puts its notes near the chord before it, so shared pitches stay.
5. **Spread** opens the voicing. With the notes after inversion, lowest first and counted from 0, note `i` of `n` moves up `(i mod 2) + floor(i × (s − 1) / (n − 1))` periods for `s` of 1 or more, where `s` is the step's `octave_spread`, or the module's `spread` when the step leaves it out. Spread 0 moves nothing. Spread 1 is the open voicing of tonal harmony: every second note up an octave.

    | Spread | C major (C4 E4 G4) | C dominant 7 (C4 E4 G4 Bb4) |
    |---|---|---|
    | 0 | C4 E4 G4 | C4 E4 G4 Bb4 |
    | 1 | C4 G4 E5 | C4 G4 E5 Bb5 |
    | 2 | C4 E5 G5 | C4 G4 E5 Bb6 |
    | 3 | C4 E6 G6 | C4 E5 G5 Bb7 |

    *Why this formula:* each step of `spread` opens the chord more than the step before, and the lowest note stays where it is.
6. **The pitch range.** A note above pitch 0.5 moves down by whole periods until it is at or under 0.5, and a note below −0.5 moves up the same way. A period wider than that span (above 12,000 cents) cannot always land a note inside it: then the note takes the whole-period place nearest the span, moving the fewer periods on a tie. *Why −0.5 to 0.5:* it is the span that [port ranges](port-ranges.md) declare for pitch, and Chord uses it for its own voicing; a range never limits a cable (port ranges, rule 1). *Why move by periods:* the note keeps its name, so `octave` 4 with spread 3 stays a chord, not a cluster at the top.
7. **Duplicates merge among the final pitches,** after item 6, so a pitch that is in the chord twice sounds once. `n` in item 5 counts the notes before they merge.
8. **Note-ons go from the highest pitch to the lowest.** With `voices` 1 in Legato, last-note priority then plays the lowest note that arrived, which is usually the bass: from G major (G4 B4 D5) to C major (C4 E4 G4), G4 stays, E4 and C4 arrive in that order, and C4 sounds.
9. A shape or a name this build does not know is played as a Continue step: the entry before it goes on ([chord lane](module-data.md#chords)).

### Voice leading

With `voice_leading` On, each chord after the first is voiced from the chord before it in the lane, so its notes move as little as they can. Keeping the notes two chords share and moving the others by the smallest steps is the voice leading that tonal harmony teaches. The window and the measure of movement below are this module's own.

- **The first chord of the lane is the anchor.** It is the first step, counted from step 1, that holds a chord. It is voiced by its own inversion, or the module's `inversion` when it leaves it out.
- **Each later chord is voiced from the chord before it in the lane,** not from the chord that played last. Rests, empty steps, and chords this build does not know are passed over, so the chord after a Rest is voiced from the chord before the Rest. *Why the lane:* the voicing of a step then depends only on the lane, so Select mode, a phase that runs backward, a jump, and `reset` give the same notes each time (ADR-0082; AGENTS.md hard rule 3). *The cost:* a change to one chord can change the voicing of those after it.
- **The step back from the last chord to the first is not smoothed.** The anchor keeps its own voicing every time round, because a circle has no first chord to start from.
- **The candidates** for a later chord are its inversions in close position, from root position to one less than its notes. A step that writes its own inversion keeps it, and only its place moves.
- **The window.** Each candidate moves by whole periods until the mean of its pitches lies from half a period below the anchor's mean to half a period above it, the top end left out. Each inversion then has one place, and every chord's mean stays within half an octave of the anchor's, so a long row of falling fifths does not walk down the keyboard.
- **Movement** is the sum, over the new chord's notes, of the distance from each note to the nearest note of the chord before, plus the same sum the other way round, in cents. A note the two chords share costs 0, and chords of different sizes compare fairly, such as a triad and a seventh chord.
- **The least movement wins,** the lower inversion on a tie.
- **`octave`, spread, the pitch range, and the merge** apply as in [Resolving a chord](#resolving-a-chord): `octave` before the choice, the rest after it. Movement is measured on the close voicings, before spread, so `spread` opens every chord alike and does not change the choice.
- **A scale switch** voices the row again from the anchor, with the new scale, at the next step entry, as a scale-step chord follows a switch.
- **The cost.** The module keeps the row before each step, in a fixed store of 64 made on the control thread, and fills it as steps are entered: an entry voices only the steps from the last one voiced to the one entered, so no entry voices more than the lane from the anchor, at most 64 chords of 4 candidates each, with no allocation. The store is kept with the whole numbers of `octave` and `inversion`, the tuning and the scale it was voiced with, and a change of any of them voices again from the anchor at the next entry; an edit of step k voices again from step k. Spread is not in it, because the choice is measured before spread. `reset` empties it, and a schedule swap hands it over with the rest of the state. *Why:* voiced from the anchor at every entry, a 64-chord lane read by noise near its end took about 12.4 µs a frame, 60% of real time at 48 kHz. *The cost:* noise on `select` with an `octave` or `inversion` cable whose whole number changes on nearly every frame still voices from the anchor at each entry, as it did before; no patch plays that.

Worked example: C major, A minor, F major, and G 7 in a 12-note tuning, all written in root position. The window is −233 to 967 cents, around the anchor's mean of 367 cents above C4.

| Step | Chord | Voiced | Movement from the chord before | Kept |
|---|---|---|---|---|
| 1 | C major, the anchor | C4 E4 G4 | | |
| 2 | A minor | C4 E4 A4, first inversion | 200 + 200 = 400 cents | C4, E4 |
| 3 | F major | C4 F4 A4, second inversion | 100 + 100 = 200 cents | C4, A4 |
| 4 | G 7 | B3 D4 F4 G4, first inversion | 500 + 300 = 800 cents | F4 |

With `voice_leading` Off, every chord plays its own inversion or the module's, as written.

### Voices and the other inputs

- More notes than voices steal by `mode` (rule 25). The module runs as one instance, as Voice assigner does.
- **A stolen pitch stays silent** while Chord holds it, as on Voice assigner: it is not sent again when the next step keeps it, and it sounds again at the next `gate` rise. *Why:* a returning note would sound like a new note the player did not play.
- `level` is read per output voice, for Quietest (rule 20). Every other input is `Downmix` and read from its first voice, so a polyphonic cable into `phase` or `gate` drives the whole module from voice 1.
- `velocity` is read at each note-on, clamped to 0 to 1, and the voice keeps it until its next note (rule 24). A non-finite `velocity` or `select` reads its port default. `pressure` and `timbre` are always 0, and their descriptions say so. *Why five outputs:* every source gives the same five (rule 28), so Chord replaces Note input cable for cable.
- A voice that has never had a note writes what Note input writes for one, from the same shared constant (polyphony, Voice assigner).

### The chord picker

- **The grid** shows one cell per step, up to `steps`. A cell shows its chord's root with the sign of its shape under it, a Rest bar, or a tie from the entry before it ([step grid cells](panel-widgets.md#step-grid)). The selected cell, the one the lists edit, has a ring: step 1 until another is selected. A module the player adds starts with C major in step 1, so it sounds at once. That chord is data written when the module is added: the slot's default is empty, so a file with an empty row opens with it empty, and sounds as it did. An empty grid says "Pick a root for step 1" in the empty row under its cells, the step being the selected cell's, and a screen reader hears "Tab to the lists below, choose a root." in the grid's description, until the lane has an entry.
- **Adding a chord.** The "+" cell after the last step raises `steps` by one, up to 64, and puts a copy of the last chord there, with the keys on the Root list, as one undo step ([step grid, the + cell](panel-widgets.md#step-grid)). `steps` set by number, by a cable, or from a copy of its knob on a front panel works the same way.
- **Taking a chord out.** **Remove step**, first in a cell's menu, takes the step out of the row, and the later chords move up ([step grid, context menu](panel-widgets.md#step-grid)). Delete keeps the step and clears its chord.
- **Picking a chord.** Arrow keys move between cells, as in a grid ([WAI-ARIA grid pattern](https://www.w3.org/WAI/ARIA/apg/patterns/grid/)), and a click selects one. Delete on a chord cell clears it, as Continue does, and says what it plays now: "Cleared, continues A minor". Delete on an empty cell does nothing. Three select lists below the grid edit the selected cell, by keys alone or by pointer. Each list's name says its field and the step it edits, "Root, step 4", so a reader knows which cell it changes. On a closed list Up and Down step and edit at once, as on any select list on the canvas ([select list keys](panel-widgets.md#select-list), which lists the departure from the WAI-ARIA select-only combobox), and each step is announced. The steps on one cell and one list join one undo step; a move to another cell or list ends it. Space, Enter, or Alt with Down opens the list.
  - **Root:** Continue, Rest, then C, C#, D, Eb, E, F, F#, G, Ab, A, Bb, B, then Scale step 1 up to the number of notes in the scale the module plays in: the patch's active scale while `scale` is Patch, the module's own while it is Own. A scale step above that number, written in the patch file or left by a scale change, keeps a choice of its own at the end of the list. Continue clears the cell, so it goes on with the entry before it. Choosing Continue announces what the cell now plays in Delete's words, such as "Cleared, continues A minor", at once, and focus stays in the list. On an empty cell with no entry before it, Root shows "No chord", to a screen reader too, since "Continue" would name a chord that is not there; its current choice is still Continue, and Continue stays a choice.
  - **Shape:** Major, Minor, Diminished, Augmented, Sus2, Sus4, Dominant 7, Major 7, Minor 7, Diminished 7, Minor 7 flat 5, 6, Scale triad, Scale seventh.
  - **Inversion:** Auto, then Root position, First inversion, Second inversion, and Third inversion, up to one less than the shape's notes. Auto leaves the field out, so the module decides: its Invert number, or with Voice leading on, the chord before ([Voice leading](#voice-leading)). *Why "Auto":* with Voice leading on, the module's setting does not decide, so "Module setting" would not be true.
  - **A root picked on an empty cell or a Rest** takes the shape and the inversion of the chord before the cell, so stepping through Continue and Rest keeps the chord's shape. With no chord before it, the shape is Major and the inversion Auto. A root picked on a chord keeps the rest of the chord.
  - **With Root set to Continue or Rest,** Shape and Inversion are read-only and their boxes say "Not used". Why is their hover text's value line and their screen reader description: "Continue uses the chord before it", "Pick a root first" on an empty cell with no entry before it (where Root says "No chord"), or "A rest has no shape". They draw no down mark, keep their place in the Tab order, and open no list, so a reader reaches them and hears "Not used" and the reason ([app list](panel-widgets.md#select-list)). *Why not disabled:* a disabled control is no focus stop, and the reason would be lost. *Why the reason is not in the box:* it does not fit beside the other lists at every zoom.
- **A screen reader** reads a cell as its step, then the three lists as they show it: "step 3, A minor, first inversion"; "step 2, C dominant 7, auto"; a scale step, "step 3, scale step 4, scale triad, root position"; a name with a scale shape, "step 6, D scale seventh, auto"; "step 4, continues A minor"; or "step 5, rest". For Auto it says "auto" and does not work out the inversion the module gives, because the module decides it.
- **One vocabulary.** The lists, the hover text, and the screen reader take their words from one table, so they never name a chord two ways. Every word choice in a list is in sentence case, so the three lists side by side match. A cell's line joins the same words, lowercase after its first ("C major, auto"), and the hover text writes it. A named root and its shape are always joined by a space: lead sheets write C6, but the picker writes "C 6", because "C6" reads as a note in this app. A screen reader says a name's sign as a word ("B flat"), "sus2" and "sus4" as "suspended 2" and "suspended 4", "6" as "major 6", and a Rest as "rest"; every other word as it is written.
- **An empty cell says what it plays:** "continues A minor" after a chord, also for steps before the first entry, which continue the last one by the wrap; "plays nothing, after a rest" after a Rest; and "plays nothing, no chord before it" only when the lane has no entry. A chord this build does not know is passed over, as when it plays, and its own cell says what plays: "unknown chord, continues A minor", or "unknown chord, plays nothing" when no chord comes before it. The words follow the base `steps` value, so while a modulation moves `steps` they may name another entry than the one playing.
- **A smaller shape lowers the inversion** to the shape's highest ("second inversion" for a triad), and the pick says so politely: "Inversion lowered to second inversion". Undo restores both fields in one step. Picking the larger shape again does not bring the old inversion back.
- **Each pick is one undo step**, as any edit to module data is ([module data](module-data.md#undo)). While the engine is too busy to take the pattern, a pick waits and holds its undo step, as a step grid edit does; a pick or a Delete on the same slot as a waiting edit joins its step ([undo](undo.md)). A pick from a list whose choices or cell changed while it was open is dropped, so it never writes a choice the player did not see.
- The picker's spellings are one per pitch class. A name written another way in the patch file (A#) keeps its spelling there and shows as written; the open list highlights its pitch's choice (Bb). A pick of another field keeps the spelling, and keeps a shape this build does not know.

### The example patch

`patch-library/patches/chord-sequencer.ron` plays the worked example's four chords into the 8-voice synth of the polysynth, one a bar: `steps` 8 and `division` 2, so eight steps are four bars, each chord written by name in root position, two steps each, with Voice leading on. *Why names:* a patch with no Scale and Tuning module is chromatic, where `scale3` gives three notes a whole tone apart, so a progression of scale steps would sound wrong until the player adds one. There is no library item for it: a row of chords is this module's own job.

### Patches from before the rename

The rename breaks patches that name `core.note.chord` (ADR-0082). A patch moves by hand: its `core.note.chord@1` becomes `core.seq.chords@1`, with `"voice_leading": "Off"` in its parameters, which keeps the notes it played.

## Chord (MT-NOTE-02)

`core.pitch.chord`: one pitch in, a chord out. Feed it a root from a keyboard or a sequencer, and one gate plays all its notes. It has no lane and no timing, and it does not read the scale. It is not a source: it makes pitches, as Pitch Math does. A row of chords over time is the [Chord Sequencer](#chord-sequencer-mt-seq-07) ([ADR-0082](../adr/0082-chord-makes-one-chord.md)).

| | |
|---|---|
| Inputs | `root` (pitch, switched: with no cable, `note` and `octave` give the root), `gate` (gate, default 1). Both `Downmix`. |
| Outputs | `pitch` (pitch, 4 voices), `gate` (gate, 4 voices) |
| Parameters | `note`: a select list C, C#, D, Eb, E, F, F#, G, Ab, A, Bb, B, default C. `octave`: whole number −4 to 4, unit `oct`, default 0. `shape`: the twelve interval shapes of the [chord lane](module-data.md#chords), Major to 6, default Major. `inversion`: whole number 0 to 3, default 0. `drop`: None (default), Drop 2, Drop 3, Drop 2 and 4. `spread`: whole number 0 to 3, default 0. |
| Read-out | Six words: the root's pitch, the count of notes, and the four pitches of `pitch`, voice 1 first ([telemetry](telemetry.md#module-read-outs)). |
| Panel | The keyboard face, then `note`, `octave`, and `shape`, then `inversion`, `drop`, and `spread`. The face is 18 units wide. |

### The root

- **`root` is a switched input** ([ADR-0043](../adr/0043-unpatched-means-normalled.md), rule 3), as Transport's `run` is. With no cable, the root is the note `note` names in octave `octave`, where octave 0 holds middle C. A cable takes their place while it is connected. While a cable is connected, `note` and `octave` keep their values, and the inspector, the hover text, and the screen reader say "Not used while a root cable is connected", as for every switched input. The normals test lists `root` with this reason. *Why not a sum:* a list of note names that moves a cable's pitch reads as a key, not as a transpose. Pitch Math before `root` transposes a cable.
- **A cable with several voices into `root` or `gate`** is read from its first voice. Chord has outputs of a fixed width, so it runs as one and is never copied ([polyphony](polyphony.md#rules), rules 3 and 4), and its inputs are `Downmix`. *Why:* one chord comes from one root. A player who wants a chord on each held note puts a Voice Split before it, one Chord for each voice.
- **The tuning, never the scale.** The chord follows the patch's tuning ([scale and tuning](scale-and-tuning.md)). With no cable, the root is a 12-note name and resolves as a name root of the Chord Sequencer does ([Resolving a chord](#resolving-a-chord), items 1 and 2). With a cable, Chord takes the class of the tuning nearest to the cable's pitch, the lower one on an exact tie. It builds the chord on that class as on a scale step: each interval as 100 cents above the class's cents, then each note to its nearest class. Then it moves the whole chord by the cable's distance from that class. In 12 equal steps, a root at D +14 cents gives D, F#, and A, each 14 cents sharp. *Why:* on an exact note it gives the Chord Sequencer's notes, and vibrato, bends, and glides stay smooth, because the root itself is never snapped. In an uneven tuning, the intervals can step a little when the root passes halfway between two classes, as the chord is then built on the other class.
- **Input that is not a number.** A NaN or infinite `root` holds the chord, as the pitch quantiser holds its note. Before the first finite frame, the root is pitch 0. A NaN on `gate` reads as 0. A huge finite root still gives a chord, which the pitch range folds.

### The voicing

The order is shape, then inversion, then drop, then spread, then the pitch range, then the merge of equal pitches. The code is in `kudelma-theory`, and the Chord Sequencer uses the same code, so a chord has the same notes in both ([Resolving a chord](#resolving-a-chord); ADR-0082, item 4). For a cable root, the move by the cable's distance comes before the pitch range.

- **Drop voicings** need four notes. From the voicing after inversion, counted from the top, Drop 2 moves the second note down one period, Drop 3 the third note, and Drop 2 and 4 the second and the fourth. Drop 2 on a triad moves its middle note down. On a triad, Drop 3 and Drop 2 and 4 do nothing, and the list says "Needs four notes" beside them. "Needs four notes" counts the shape's notes, not what is left after a merge, so the words never flicker as the root moves. *Why keep them in the list:* hiding them would move the list's choices under the pointer when the shape changes. *Why drop voicings:* they open a close chord the way an arranger does for four voices, with the top note kept, which spread does not do.

    | Drop | C major (C4 E4 G4) | C dominant 7 (C4 E4 G4 Bb4) |
    |---|---|---|
    | None | C4 E4 G4 | C4 E4 G4 Bb4 |
    | Drop 2 | E3 C4 G4 | G3 C4 E4 Bb4 |
    | Drop 3 | C4 E4 G4 | E3 C4 G4 Bb4 |
    | Drop 2 and 4 | C4 E4 G4 | C3 G3 E4 Bb4 |

- **Spread** counts the notes after the drop, lowest first, with the Chord Sequencer's formula ([Resolving a chord](#resolving-a-chord), item 5).

### The outputs

- **The outputs are always 4 voices wide,** the most notes a shape has. *Why fixed:* a width found from `shape` would make `shape` a setting that changes the graph, so it could not be modulated, and a triad and a seventh chord could not share a cable. The fixed width is a core rule of its own ([polyphony](polyphony.md#rules), rule 5).
- **The notes take voices 1 to n, lowest first,** where n is the count after the merge. `gate` is the incoming gate on voices 1 to n, and 0 on every voice above n, where `pitch` repeats the top note. With nothing in `gate`, it is 1 on voices 1 to n. So a triad holds G4 on voices 3 and 4 of `pitch`, and 0 on voice 4 of `gate`, and it never sounds a fourth note. Chord Parts reads the same pair. *Why repeat the top note:* a module that reads `pitch` alone, such as an oscillator on voice 4, plays a note of the chord, not pitch 0.
- **A held chord changes with no new attack.** When the root, `shape`, or the voicing changes, each voice moves to its new pitch at once. The voices are sorted by pitch, so a note shared by the two chords stays on its voice while its rank does not change. *Why:* the module makes pitches, not notes. Striking a voice whose pitch moved is a separate job, for any pitch source.
- **Nothing is smoothed.** A pitch that steps is the point.
- **The read-out** changes its version only when one of its six words changes, so a held chord costs the face nothing. It runs with nothing connected, as every module with a read-out does.

### The face

A keyboard of whole octaves, C to C, ending on a C, with the chord's notes lit in pitch orange, R in a row above the root's own key, lit or not, and the C names in a row under the keys. The white keys are grey (`faces.keys.chord_white`, #4E5157) and the black keys `surfaces.slot`. The keys take about 336 px of the face's 18 units. [The chord keyboard](module-faces.md#the-chord-keyboard) gives the colours and rows.

- **Width.** S is the semitones from the lowest note to the highest. The keyboard is W octaves wide: the smallest whole number, 2 or more, with 12 × W ≥ S + 11, at most 6. W comes from the set values of `shape`, `inversion`, `drop`, and `spread` only, never from `root`, so a sequencer in `root` never changes the keyboard's scale. The widest set voicing, Drop 2 and 4 with Spread 3 on a seventh chord, spans 58 semitones and fits six octaves.
- **While a modulation stands on any of those four,** W is the largest of the set values' W, the W the tile showed, and the W the chord playing now needs, read from the read-out, at most 6: the keyboard may widen but never narrows. When no modulation stands on any of them, W follows the set values again. This state belongs to the tile in the app. It is not saved and never reaches the module, and it starts from the set values, so a module sheet draws the same picture each time.
- **Position.** It starts at C3. It stays while every note and R are on it. When one leaves it, its first C becomes the C at or under the lowest of the notes and R, if every note then fits, and otherwise the C at or under the lowest note, and the C names follow. R past an end stands at that end with an arrow pointing out. A note still past the right end lights no key, and the face's description says so: "1 note off the keys".
- **Words.** The face's description, which a screen reader says and the face does not draw, says the chord in the Chord Sequencer's words ([The chord picker](#the-chord-picker)), with the same code: "C major, first inversion, drop 2". With no cable, the root is a note name. With a cable, it is the nearest 12-note name, with its cents when it is off by more than 1 ("D +14¢"). The notes follow: "C4, E4, G4".

## Spectrum (MT-VIEW-03)

`core.display.spectrum`: shows the frequency content of a signal.

| | |
|---|---|
| Input | `in` (audio, default 0) |
| Output | `out` (passes `in` through, sample for sample) |
| Parameters | `tilt`: 0 Off (default), 1 On, +4.5 dB per octave. `hold`: 0 Off (default), 1 On |
| Panel | A [spectrum](panel-widgets.md#spectrum) widget bound to `out`. `tilt` and `hold` in the inspector. Growable tile. |

- On a stereo cable it shows the mean of the two sides ([panel widgets](panel-widgets.md#spectrum)). *Why a pass-through:* probes read outputs, and the module can sit inline or hang off an output without changing the sound, as the Level Meter and Scope do.
- The parameters change only the drawing, never the sound (panel widgets rule 6).

## Acceptance criteria

Random:

- [x] The same seed gives the same values at block sizes 1, 77, and 512 (reference test).
- [x] Two Randoms added from the browser get different seeds, a duplicate and a paste get seeds of their own, and a save and load keeps every seed (`kudelma-app`, `seeds_tests.rs`).
- [x] Over 100,000 triggers in step mode with Uniform, each tenth of the range gets 10% of the values, within 1 percentage point (test).
- [x] Centred puts more values in the middle fifth than in either outer fifth (test).
- [x] Walk mode never leaves the range, including while the range is modulated (test).
- [x] A reset replays the same values from the start, in step and walk mode (test).
- [x] With `glide` 0.1 s, a new value is reached after 0.1 s in a linear ramp (test).

Chance:

- [x] Chance 0 never sends to A, and 1 always does (test).
- [x] Over 10,000 triggers at 0.3, between 28% and 32% go to A (test).
- [x] A gate of 100 frames chosen for A gives 100 frames on A and none on B (test).
- [x] One clock on lane 1 drives lanes 2 to 4 when they have no cable. With the same clock cabled to lane 3, lane 3's choices are the same whether or not lane 2 has its own cable (test).
- [x] The same seed gives the same choices at block sizes 1, 77, and 512 (reference test).
- [x] Before any trigger nothing is lit and `choice` is 0; with Latch off a way is lit while its gate is high, and a one-sample trigger still lights it; with Latch on it stays lit (test).
- [x] With Latch off a reset during a held gate keeps its choice until the gate ends; with it on a reset darkens both ways and the choice at once (test).
- [x] The last choice survives a schedule swap, and the module's reset clears it (test).

Spectrum:

- [x] The output equals the input, sample for sample (test). The widget checks are in [panel widgets](panel-widgets.md#acceptance-criteria).

Euclidean rhythm:

- [x] 3 hits in 8 steps gives `x..x..x.`; 5 in 8 and 5 in 16 match the published patterns up to rotation, and rotation moves them later (unit tests).
- [x] Driven by a phase, a hit lands on the same sample at block sizes 1, 77, and 512 (reference test).
- [x] Changing `hits` mid-step takes effect at the next step (test).
- [x] In Clock mode, a reset and a clock on the same frame give step 0 (test).
- [x] In Clock mode, the first clock after start or reset plays step 0, whenever it comes, and nothing fires before it (test).
- [x] A phase cable drives Clock mode as it drives Phase mode; plugging it enters the phase's step and pulling it stays on that step until the next clock; a voice past a narrower phase cable keeps Clock mode (`a_phase_cable_drives_clock_mode`, `plugging_and_pulling_follow_the_source_rules`, `a_voice_past_a_narrower_phase_cable_keeps_its_mode`).
- [x] With nothing on `phase`: no hit while the transport is stopped, the first on the start frame; a stop in the middle of a hit step drops the gate, and Run fires nothing until the next hit's boundary; a 4/4 to 3/4 change fires nothing mid-step; a jump one frame before a bar fires on the bar, and a boundary later in the jump's call fires, at block sizes 1, 77, and 512; a reset while running fires once, on the reset frame (`follows_the_bar.rs`). A change of source, or a pulled cable in Phase mode, enters its step silently (`a_change_of_source_follows_the_spec`, `pulling_the_cable_in_phase_mode_waits_for_the_next_boundary`).
- [x] At `length` 100% the outputs equal those without `length`, sample for sample, in both modes, and two adjacent hits give one unbroken gate (`the_default_length_holds_the_whole_step`, `adjacent_hits_join_only_at_full_length`, `a_length_that_reads_100_percent_joins_adjacent_hits`; the reference renders do not change).
- [x] In Phase mode, the gate falls on the frame where the phase has moved `length` of a step from where it entered the step, at block sizes 1, 77, and 512, with the phase running forwards and backwards (`a_phase_gate_falls_at_its_length`, `a_backwards_phase_gate_falls_at_its_length`, `a_gate_that_starts_mid_step_falls_from_where_it_started`, `a_bad_phase_holds_the_gate`).
- [x] In Clock mode, the gate falls `length` × the time between the last two clocks after the clock that entered the step; before two clocks it stays high for the whole step; a `reset` keeps the measurement; after a long pause, fast clocks still end each gate at its step; clocks that enter no step, after a change to Phase, do not restart the time (`a_clock_gate_falls_at_its_length_of_the_last_clock_time`, `the_clock_time_is_the_whole_spacing`, `a_reset_and_a_clock_together_keep_the_clock_time`, `a_long_pause_never_holds_a_gate_past_its_step`, `a_clock_gate_keeps_its_time_after_a_change_to_phase`).
- [x] At 99% of a 100-frame step, two adjacent hits give two gates with a drop between them (`adjacent_hits_join_only_at_full_length`).
- [x] `length` is read on entering a hit step, so turning it mid-step changes the next hit (`a_change_of_length_waits_for_the_next_hit`).
- [x] Its ports follow `source` as it is set on the tile, and with a phase cable, `source`, `clock`, and `reset` say they are not used, in the inspector, the hover text, and to a screen reader (`euclids_ports_follow_its_source_and_a_phase_cable`). A cabled Clock mode ring reads the cable (`a_cable_into_a_clock_mode_euclid_reaches_its_ring`).

Selector:

- [x] With 4 inputs in Select mode, 0.6 picks the third input; −1 and 2 clamp to the first and fourth (test).
- [x] With a fade, no step in the output is larger than the step between the inputs at that moment (test).
- [x] Random with Avoid never picks the current input twice in a row over 10,000 steps (test).
- [x] Stepping and random picks are the same at block sizes 1, 77, and 512 (reference test).
- [x] The first `step` after start or reset stays on input 1, and the second moves to input 2 (test).
- [x] Both sides of a stereo signal make the same picks, loaded as stereo and turning stereo during playback (engine test).

Phase shift:

- [x] The trigger of a shift by −0.3 fires when a slow phase passes 0.3, rising and falling (test).

Phase warp and Phase mirror:

- [x] Each shape plays its curve, and amount 0 passes the phase bit for bit (test).
- [x] The wraps stay on the same samples at every shape, at amounts −1, −0.5, 0.5, and 1, on a rising and a falling phase (test).
- [x] A Warp after a Warp with the opposite amount gives the phase back, for Bend and S-curve (test).
- [x] No output is 1: one half into Mirror, and the last values below 1 into Warp at −1 and −0.5 among others (test).
- [x] The amount glides over 5 ms, and the readouts follow it (test).
- [x] Mirror goes up and back, and its output never wraps while its input moves smoothly (test).
- [x] At a Turn of 50% the output is `1 − |2p − 1|`, at 100% the wrapped input, and at 0% the input run backward, bit for bit (`the_ends_of_turn_are_exact`).
- [x] The output at the turn is the top of the cycle, and it stays inside the cycle for every Turn from 0% to 100%. A turned knob glides (`turn_glides_inside_the_cycle`).
- [x] Mirror's ring says its line, and under reduced motion its hand steps once per beat (test).
- [x] The outputs are the same at block sizes 1, 77, and 512 (reference tests).

Macro:

- [x] The output equals the knob, and one Macro assigned to three parameters moves all three (test).
- [x] On "-1 to 1", `out` declares -1 to 1 and is bipolar, the knob reaches -1, and an assignment from it remaps as bipolar after the change; on "0 to 1", a negative value is clamped to 0 (tests).
- [x] A change of Range glides over the 5 ms smoothing with no step, the same at block sizes 7 and 512 (test).
- [x] A patch without `range` loads as "0 to 1", and the choice saves by its name (test).

Pitch quantiser:

- [x] In C major, every output is a scale note. A pitch rising from C moves to D only after it passes the C to D midpoint by 10% of the gap, and falling back moves to C only after passing the midpoint by 10% the other way (unit tests: `every_output_is_a_scale_note_and_moves_past_the_margin` in `crates/kudelma-modules/src/pitch/quantise/tests.rs`).
- [x] A slow ramp across one octave in C major gives exactly 7 `changed` triggers after the first frame, which fires none (test: `a_ramp_over_one_octave_gives_seven_changes_after_the_first_frame`).
- [x] On trigger mode holds between rising edges (tests: `on_trigger_samples_and_holds`, and `each_voice_holds_on_its_own_edges` in `crates/kudelma-modules/tests/quantise.rs`).
- [x] Output is the same at block sizes 1, 77, and 512 (reference tests: `pitch_quantise` and `pitch_quantise_on_trigger` in `crates/kudelma-modules/tests/reference/`).

Multi-lane sequencer:

- [x] Driven by the bar phase with division 16, each step starts on the same sample at block sizes 1, 77, and 512 (reference test: `seq_lanes_phase` and `seq_lanes_clock` in `crates/kudelma-modules/tests/reference/seq_set.rs`; `an_edit_applies_at_the_next_step` plays from the transport's bar).
- [x] A 5-step lane and a 16-step lane line up again after 80 steps, in Phase and Clock modes (test: `five_and_sixteen_steps_line_up_after_eighty` in `crates/kudelma-modules/tests/seq_lanes.rs`).
- [x] Rate: lanes of one length at ×1 and ×2 meet on every step of the ×1 lane; ×⅓ against ×1 meets every 3 × `steps`; in Clock mode ×2 splits the last interval, an early clock lands it on `clocks × 2`, and ×½ moves every second clock; at block sizes 1, 77, and 512 (test: `rates_meet_on_the_shared_count_in_phase_mode`, `rates_split_the_clock_interval`).
- [x] Every lane gives its gate, value, and accent; a rest leaves the gate low and holds the value; a gate lane's value is the cell's value (test: `every_lane_gives_its_gate_value_and_accent`).
- [x] The line-up length: lanes of 5 and 16 steps at ×1, the others 16 at ×1, give 80 steps, 5 bars at division 16; lanes of 7 at ×2 and 12 at ×½, the others 16 at ×1, give 336 steps, 21 bars; above 999 bars, `cycle_length` is 0 (test: `the_line_up_length_is_the_lcm_of_the_lanes`, `the_line_up_cycle_is_the_lcm_of_the_lanes`; the readout's words: `the_readout_says_when_the_rows_line_up_in_bars`, `each_source_counts_in_its_own_unit`, `a_cycle_past_999_bars_is_said_as_more` in `crates/kudelma-modules/src/seq/lanes/text/tests.rs`).
- [x] A row ends at its length, the tile keeps its width, and the steps past it come back unchanged when the row lengthens (`Ui` harness: `a_short_row_ends_at_its_length_and_keeps_its_steps` in `crates/kudelma-app/src/ui_test/lanes_face_tests.rs`).
- [x] The length's keys follow the spin button rules ([Number](panel-widgets.md#number)) (`the_spin_button_keys_reach_the_app`, `a_number_of_whole_steps_is_one_spin_button`).
- [x] A phase cable drives the lanes in Clock and Select modes by the Phase rule; a voice past a narrower phase cable keeps its mode (test: `a_phase_cable_wins_in_every_mode`; `a_sequencer_voice_past_a_narrower_phase_cable_keeps_its_mode` in `crates/kudelma-modules/tests/polyphony.rs`).
- [x] Editing a step while it plays does not allocate (`no_alloc` test: `sequencer_lanes_never_allocate`) and applies at the next step (test: `an_edit_applies_at_the_next_step`).
- [x] A pitch lane plays scale degrees, and a key change moves them at the next step entered, not before (test: `a_pitch_lane_follows_the_key_from_its_next_step`, `a_pitch_value_spans_two_octaves_of_the_scale`).
- [x] A step with chance 0 never plays and 1 always does; changing one step's chance leaves the other steps' choices unchanged (test: `chance_0_never_plays_1_always_does_and_one_change_moves_no_other_step`).
- [x] Repeat 3 gives three gates in the step; accent outputs follow accented steps only (test: `repeat_3_gives_three_gates_and_the_accent_follows_them`).
- [x] The pattern with attributes saves, reloads unchanged, and each edit is one undo step (test, with [module data](module-data.md): `the_pattern_saves_reloads_and_undoes_one_edit_at_a_time` in `crates/kudelma-app/src/ui_test/lanes_face_tests.rs`).

Chord Sequencer:

- [x] With Voice leading off, the first change of the old library item's progression, C major in second inversion (G4 C5 E5) to A minor (A4 C5 E5): C5 and E5 keep their voices with their gates high, G4 gets a note-off, and A4 takes the voice free longest (test: `shared_pitches_keep_their_voices` in `crates/kudelma-modules/tests/chord.rs`).
- [x] The same chord on two steps, an empty step, and a step with an unknown shape send no note-off and no note-on; a Rest sends a note-off for every held pitch (test: `only_a_change_sends_events`).
- [x] An empty step plays the last entry at or before it in the lane, wrapping round, in Select mode, after `reset`, and under a backward phase (test: `an_empty_step_plays_the_entry_before_it`).
- [x] `Degree(5)` with `scale7` changes nothing before the next step entry after a scale switch and follows it at the entry; a switch on the same frame as an entry uses the new scale; a chord written by name with an interval shape does not change (tests: `a_scale_step_follows_the_scale_at_its_entry` and `scale_steps_follow_the_scale_and_names_do_not`).
- [x] In C major, `Name("Bb")` with `scale3` gives Bb, C, E and `Name("C#")` with `scale7` gives C#, E, G, B; inversion 1 on C major gives E4 G4 C5; spread 0 to 3 on C major and C dominant 7 gives the table's voicings; in 19 equal divisions each note of C major is the class nearest its 12-note pitch; a note above pitch 0.5 moves down by octaves, and two notes that land on one pitch after that sound once (unit tests in `crates/kudelma-theory/src/chord/tests.rs`).
- [x] With `voices` 1 in Legato, G major to C major sounds C4 (test: `one_legato_voice_plays_the_bass`).
- [x] C dominant 7 into 3 voices in Oldest mode: C4 steals Bb4, and a next step of G minor (G4 Bb4 D5) sounds G4 and D5, with Bb4 silent until the next `gate` rise (test: `a_stolen_pitch_stays_silent_until_a_rise`).
- [x] A `gate` fall releases every note and a rise strikes the whole chord; a `gate` high on the first frame strikes; a rise on the frame a step is entered strikes only the new chord; a fall on the frame a step is entered sends no note-on; stopping the transport with `gate` unplugged releases the chord (tests: `the_gate_strikes_and_releases` and `stopping_the_transport_releases_the_chord`).
- [x] Clock mode waits for its first clock and moves one step per clock; Select mode plays `floor(select × steps)`; a cable in `phase` wins over Clock and Select, and `reset` then makes step 0 (test: `each_source_picks_the_step`).
- [x] A 4-voice cable into `phase` is read from voice 1 (test: `a_bundle_into_phase_is_read_from_voice_one`).
- [x] `velocity` is taken at each note-on; a non-finite `velocity` or `select` reads its port default; a pitch that is twice in a chord sounds once (tests: `velocity_is_taken_at_each_note_on` and `a_pitch_twice_in_a_chord_sounds_once`).
- [x] By keys alone, a player picks a root, a shape, and an inversion for a cell; a screen reader reads each kind of cell as listed, including a scale step, a scale shape on a name, and "auto"; choosing Continue announces "Cleared, continues A minor" and keeps focus in the list; with Continue or Rest, Shape and Inversion are read-only, say "Not used", and give the reason as their description and hover text; a new module says "Pick a root for step 1"; each pick is one undo step; the lane saves and reloads unchanged (tests in `crates/kudelma-app/src/chord_lists/picker_tests.rs`: `the_keys_alone_write_a_minor_first_inversion_at_step_3`, `a_screen_reader_reads_each_kind_of_cell_in_the_lists`, `continue_by_keys_says_what_plays_and_keeps_the_focus`, `an_inert_list_is_read_only_and_named_by_its_step`, `an_empty_grid_asks_for_a_chord`, `arrows_on_a_closed_list_edit_join_one_step_and_keep_the_shape`, `a_lane_edited_by_the_lists_saves_and_loads_unchanged`; the busy engine in `delete_then_a_pick_on_a_full_queue_join_one_step` and its siblings; the words and the module agree in `every_cell_plays_what_its_words_name` in `crates/kudelma-modules/tests/chord.rs`).
- [x] With a filled lane, a chord change allocates nothing (`chord_changes_never_allocate` in `tests/no_alloc.rs`), and the output is the same at block sizes 1, 77, and 512 (reference test: `note_chord` in `tests/reference/`, with Voice leading off).
- [x] With Voice leading on, the kept rows play the pitches the lane gives voiced from the anchor, across a jump, an edit of one step, a Rest, and a new octave, inversion, tuning and scale; an unchanged lane is voiced once; an edit sets the rows back only to the step that changed (unit tests in `crates/kudelma-modules/src/note/chord/rows/tests.rs`). The led reference render is unchanged at block sizes 1, 77 and 512 (`note_chord_led`).
- [x] With Voice leading on, the worked example plays the pitches its table lists, and the notes two chords share keep their voices (unit test: `the_worked_example_keeps_the_notes_the_chords_share` in `crates/kudelma-theory/src/chord/lead/tests.rs`; module test: `the_worked_example_plays_its_voicings` in `crates/kudelma-modules/tests/chord_leading.rs`; reference test, the same at block sizes 1, 77, and 512: `note_chord_led` in `tests/reference/`).
- [x] Movement sums the nearest distances both ways, a tie goes to the lower inversion, the anchor and a step's own inversion are kept, spread applies after the choice, and a row of falling fifths stays in the window (unit tests in `crates/kudelma-theory/src/chord/lead/tests.rs`).
- [x] Select mode plays each step with the same notes as a run from the first step; a Rest is passed over; the loop starts again at the anchor; with Voice leading off each chord plays as written (tests: `a_jump_plays_the_same_notes_as_a_run`, `a_rest_is_passed_over`, `the_loop_starts_again_at_the_anchor`, `off_plays_each_chord_as_written`).
- [x] A full lane of 64 chords with Voice leading on allocates nothing at each step entry (`a_full_lane_with_voice_leading_never_allocates` in `tests/no_alloc/chord_leading.rs`).
- [x] The example patch plays its four chords over four bars, voice-led, keeping the voices of shared notes (test: `the_example_plays_its_progression`).

Chord:

- [x] Each shape, with each inversion, drop, and spread, gives the notes `kudelma-theory` gives the Chord Sequencer for the same chord, and the drop table above holds (test, values worked out by hand).
- [x] In 12 equal steps, a root cable at D +14 cents gives D, F#, and A, each 14 cents sharp; a glide across a halfway point between two classes moves every note with no jump; an uneven tuning builds the chord on the nearest class (tests).
- [x] A triad sets voice 4 of `gate` to 0 and repeats its top note on voice 4 of `pitch`; a seventh chord passes the incoming gate on all four voices; a merge frees the voices above the count (tests).
- [x] With a cable in `root`, `note` and `octave` change nothing, and the inspector, hover text, and screen reader say so (tests).
- [x] Modulating `shape` from a triad to a seventh chord changes no cable's width and recompiles nothing (test).
- [x] A change of root moves every voice on the same frame, at block sizes 1, 77, and 512 (test).
- [x] A NaN or infinite root holds the chord (test).
- [x] The keyboard is W octaves wide by the rule above, from the set values only; it never narrows while a modulation stands on a voicing setting, and follows the set values again when none does; a root from a sequencer never changes its width (tests).
- [x] The keyboard ends on a C, so a chord of span 13 from a B lights both its end notes on two octaves (test).
- [x] The keyboard moves by whole octaves to fit the notes, and R where the notes leave room, and the C names follow; R past an end stands at that end with an arrow (tests).
- [x] The read-out's version changes only when a word changes, and the module runs with nothing connected (tests).

Gate shaper:

- [x] A one-sample trigger becomes a gate of the length, in whole samples, at 44.1, 48, and 96 kHz (test).
- [x] A length and a delay in notes match the Clock's note lengths, with the transport running and stopped, and a tempo change while a gate waits or plays does not stretch it (test).
- [x] The length and the delay each have their own unit (`length_and_delay_have_their_own_units`).
- [x] From input keeps the input's length with a delay, and a gate keeps the length mode of its rise (test).
- [x] Percent: with a gate every 12,000 frames, 25% lasts 3,000 frames from the second gate on, and the first lasts `length` (`percent_is_a_share_of_the_time_between_gates`). A change of tempo changes the length one gate later, and a pause changes nothing (`a_new_tempo_changes_the_length_one_gate_later`). At 100% the gates join, and `start` fires for each (`at_all_of_the_time_gates_join`).
- [x] Restart and Ignore do what the rule says, judged when a gate is due (test).
- [x] `start` and `end` fire on the stated frames, and gates that meet join (test).
- [x] A reset drops the gate that plays and the ones that wait, with no `end` (test).
- [x] A full queue drops the gate that starts last, and the fall of a dropped gate does nothing, also while another gate plays (test).
- [x] `end` drives a loop of steps, each on its exact frame (`steps_follow_each_other_in_a_loop`).
- [x] Gates put in at every place keep the order of their starts (test).
- [x] Hidden knobs are no focus stops and no nodes, and the note knobs have their whole names (`gate_shapers_hidden_times_are_not_reached`).
- [x] The worst burst allocates nothing (test), and its time is measured (benchmark).
- [x] The output is the same at block sizes 1, 77, and 512 (reference test).

## Out of scope

- Gate shaper: several delayed copies on separate outputs, and a rest time after each gate. They are proposed in the catalogue, with no agreed rules.
- The Smoothing trait itself (TR-11). Random uses a plain `glide` until it exists.
- Distributions other than Uniform and Centred.
- More than four lanes in Chance or the sequencer, or more than eight inputs in Selector.
- Per-lane rate and direction in the sequencer (M3, FR-LIB-14).
- A mode that adds notes to incoming notes, and a chord shape from a control input. Both come later.
- A Chord that strikes a voice whose pitch moved. Striking is a separate job, for any pitch source.
- Drop voicings in the Chord Sequencer's lane. Its chords keep their fields.
- A setting for the voice-leading window. The window has no setting of its own.
- Smoothing the output phase of Phase warp. It delays the phase, and no use needs it. Its amount is smoothed.

## Open points

None.
