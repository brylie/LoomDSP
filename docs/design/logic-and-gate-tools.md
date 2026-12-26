# Logic and Gate Tools Specification

Five modules for building patterns and decisions from gates and values: Function, Shift Register, State Machine, Repeater, and the Euclidean rings built-in.

- **Kind:** living specification.
- **Status:** Agreed with the navigator on the plan for [#993](https://github.com/brylie/LoomDSP/issues/993) (2026-12-08). Each section gives its own status.
- **Decision behind it:** [ADR-0017](../adr/0017-primitives-traits-and-abstractions.md) (one module when the ports and the tile are the same), [ADR-0043](../adr/0043-unpatched-means-normalled.md) (unpatched means normalled), [ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md) (gate thresholds), [ADR-0075](../adr/0075-one-set-of-rules-for-module-ids-categories-and-names.md) (names).
- **Requirements:** FR-LIB-05 (math), FR-LIB-22 (state machine), and the catalogue entries MT-MATH-02, MT-LOGIC-06, MT-LOGIC-07, MT-GATE-03, and MT-GATE-04.
- **Background:** [Triggers and gates](../learn/triggers-and-gates.md), [Repeatable randomness](../learn/repeatable-randomness.md), [Euclidean rhythms](../learn/euclidean-rhythms.md).
- **Issues:** [#993](https://github.com/brylie/LoomDSP/issues/993).
- **Code:** `kudelma-modules/src/math/function.rs`, `logic/shift_register.rs`, `logic/state_machine.rs`, `gate/repeater.rs`; the built-in `kudelma-app/library/Euclidean rings.ron`.

## Goal

A player wants to bend a control signal through a curve, loop a short rhythm that slowly changes, move a patch between sections on events, roll a drum hit into a fast burst, and play four interlocking rhythms from one place. Each of these is one module, or one built-in sub-patch, with the same rules for gates, normals, and timing as the rest of the library.

## Rules for all modules here

1. **Edges and seeds follow the rules for P2 modules** ([p2 modules](p2-modules.md#rules-for-all-modules-here), rules 1 to 3). An input marked *trigger* (`clock`, `reset`, `event1` to `event4`) is a gate port read for its rising edges, with the thresholds of ADR-0068: high above 0.2, low again below 0.1. The first frame counts as following a low one, so an input that is high on the first frame is an edge. A seeded module takes `seed` and restarts its stream on `reset`.
2. **No parameter is smoothed.** Each is read at an edge or at a repeat, as the module's section says, so a turned knob changes the next event and never cuts one in half.
3. **Every module gives the same output at every block size,** after a reset, and after a state copy (live-patching, ADR-0022).

## Function (MT-MATH-02)

**Status:** Implemented. Code: `core.math.function` in `kudelma-modules/src/math/function.rs`.

Applies one chosen function to A, and to B where the function takes two values.

| | |
|---|---|
| Inputs | `a` (signal, default 0), `b` (signal, default **1**) |
| Output | `out` |
| Parameters | `function` ("Function"): a choice from the table below, default Power. |
| Panel | A select list for `function`. |

| Choice | Output | Uses B |
|---|---|---|
| Power | sign(A) × \|A\|^B; 0 at A = ±0, and 0 when B is below 0 and A is within 1e-9 of 0 | yes |
| Root | sign(A) × \|A\|^(1/B); 0 when B is within 1e-9 of 0, 0 at A = ±0, and 0 when B is below 0 and A is within 1e-9 of 0 | yes |
| Exponential | e^A | no |
| Logarithm | ln(A), with A below 1e-9 read as 1e-9, so never below −20.73 | no |
| Round | A to the nearest multiple of B, halves away from 0; A itself when B is within 1e-9 of 0 | yes |
| Round down | the multiple of B at or below A | yes |
| Round up | the multiple of B at or above A | yes |
| Absolute | \|A\| | no |
| Sign | −1, 0, or 1 | no |
| Minimum | the smaller of A and B | yes |
| Maximum | the larger of A and B | yes |
| Mean | (A + B) / 2 | yes |
| Sine | sin(2π A): A in cycles, as a phase | no |
| Cosine | cos(2π A) | no |

- **Power and Root keep A's sign.** *Why:* a bipolar signal stays bipolar, and a negative A never gives NaN.
- **`function` is read on each frame,** so an assignment on it changes the function from that frame.
- **sign(0) is 0,** for both zeros, in Power, Root, and Sign. With a negative exponent, an A within 1e-9 of 0 gives 0, the same guard as Divide ([MT-MATH-01](p1-modules.md#arithmetic-mt-math-01)). *Why:* an LFO crossing 0 into Power with B = −1 would otherwise jump between the largest numbers of each sign.
- **B's normal is 1.** So Power and Root pass A until B is patched, the roundings go to whole numbers, and Mean is the midpoint of A and 1.
- **The base of Exponential and Logarithm is e,** the mathematical functions. Convert does pitch and decibels.
- **Rounding uses B as its step,** and a negative B rounds as its size does.
- **No infinity reaches a cable.** Every result goes through `hold_finite` (ADR-0037). A NaN on an input gives what IEEE gives, as Add does.
- **Sums run in `f64`,** rounded to `f32` last.
- **B's description names the functions that do not use it,** so the hover and the inspector say so.
- **It is stateless,** so every block size gives the same output, with no latency.
- *Why one module:* every choice has the same ports and the same tile, so one type holds them (ADR-0017), as Convert holds its conversions. It has no fixed scale or offset, which ADR-0072 removes from the arithmetic modules.

## Shift Register (MT-LOGIC-06)

**Status:** Implemented. Code: `core.logic.shift-register` in `kudelma-modules/src/logic/shift_register.rs`.

Passes gates or values down a chain of stages on each clock. Theory: a chain of stages, each taking the state of the one before on a clock; fed back from a stage to the first, it repeats with the length of that loop (S. W. Golomb, *Shift Register Sequences*, 1967, chapters 1 to 3; P. Horowitz and W. Hill, *The Art of Electronics*, 3rd ed., 2015, shift registers and the weighted-sum converter).

| | |
|---|---|
| Inputs | `in` (signal, default 0), `clock` (trigger, default 0), `reset` (trigger, default **transport reset**) |
| Outputs | `out1` to `out8` (stages 1 to 8), `stepped` |
| Parameters | `mode` ("Mode"): Gates (default) or Values. `source` ("Source"): Loop (default) or Input. `length` ("Length"): whole number 1 to 16, default 8. `change` ("Change"): a share, saved 0 to 1 and shown as a percent, default 10%. *Why 10%:* a loop that slowly changes is what the module is for; at 0 it repeats its seeded start for ever. `seed` ("Seed"): in the inspector only. |
| Display | `stages`: stages 1 to 8 as one readout. In Gates mode it reads stages 1 to 8 as eight bits, 1 for a high stage and 0 for a low one, stage 1 first, in two groups of four: "1011 0010" is stages 1, 3, 4, and 7 high. Stages 9 to 16 are not shown. In Values mode it reads the stepped value with three decimals. |
| Panel | 17 by 7 units: the `stages` readout, 14 wide and 3 high, with the knob for `change` beside it, then a row of two-way boxes for `mode` and `source` and a number for `length`. A unit stays free between the knob and that row, so the names Change and Length do not read as one. *Why Change stands above:* it hides when `source` is Input, and a row closes up when a control in it hides. The row with Source has nothing that hides, so Source stays under the pointer while a player clicks it back and forth. No face yet: it takes the Event lanes face ([#951](https://github.com/brylie/LoomDSP/issues/951)), which shows each stage. |

- **Sixteen stages.** On each rising edge of `clock`, every stage takes the value of the one before, and stage 1 takes a new value:
  - **Input:** the input. In Gates mode it is read as a gate, high or low with the gate thresholds (ADR-0068). In Values mode it is the input's value. `change` is not used.
  - **Loop:** stage `length`, the last stage of the loop. With a chance of `change` it changes on the way round: it flips in Gates mode, and becomes a new seeded value from 0 to 1 in Values mode. `in` is not used. *Why:* a change of 0 gives a fixed loop `length` steps long, a little gives a loop that slowly changes, and 1 in Gates mode gives a loop that inverts each time round, so it repeats every 2 × `length` steps.
- **All sixteen stages always shift,** whatever `length` is. So when `source` is Loop, `out1` to `out8` past a short loop are delayed copies of the loop.
- **In Gates mode a stage outputs 1 or 0.** A stage keeps its value across a change of mode: Gates mode reads a stage as high from 0.5, and Values mode outputs the value it holds.
- **A NaN on `in`** in Values mode is stored as IEEE gives, as Function passes it.
- **`stepped`** is the sum of stages 1 to 8, stage k weighted 2^−k. In Gates mode it is the eight stages read as a binary number from 0 to 255/256, with stage 1 the highest bit.
- **At the start and on `reset`,** every stage gets a seeded value (in Gates mode, high or low with even odds), and the random stream starts again from the seed (rule 1). *Why:* a Gates loop with a change of 0 that started all low would stay silent forever.
- **In Input mode, the start, a reset, and a new seed fill every stage with the input instead,** on that frame: its value in Values mode, the gate read from it in Gates mode. The random stream still starts again from the seed. *Agreed with the navigator on Brylie's handover of 2026-12-13.* *Why:* in Input mode the stages are a delay line of the input, and a delay line starts with what it is given. Seeded values from 0 to 1 played as pitch were up to 8.7 octaves above the line ([practitioner review](../research/2026-12-13-practitioner-review-listening-voices.md), stuck item 2). The reason above for seeding is about Loop, and Loop keeps it.
- **A changed seed** refills every stage and restarts the stream on the frame it changes, as a reset does, with the mode in use on that frame.
- **On one frame,** `reset` comes before `clock`, so that clock shifts the new state.
- **Each voice and each side has its own stream,** with the voice and the side mixed into the seed ([polyphony](polyphony.md#the-voice-count), rule 16; [stereo](stereo.md), rule 27).
- **A state copy keeps every stage.** Only its stream starts again from the seed, for the copy's own voice and side (stereo rule 27). *Why:* a swap must not change the pattern that plays. A reset or a new seed that reaches the copy before it runs refills its stages for its own voice and side, as a fresh module's are.
- **Unused controls hide:** `change` shows only when `source` is Loop (ADR-0030). The `in` description says it is read only when `source` is Input.

## State Machine (MT-LOGIC-07)

**Status:** Implemented. Code: `core.logic.state-machine` in `kudelma-modules/src/logic/state_machine.rs`.

Moves between numbered states on events, with one gate out per state. Theory: a Moore machine, a finite set of states whose outputs depend on the state alone, moved by a function of the state and the input (E. F. Moore, "Gedanken-experiments on Sequential Machines", 1956; J. E. Hopcroft, R. Motwani and J. D. Ullman, *Introduction to Automata Theory, Languages, and Computation*, chapter 2).

| | |
|---|---|
| Inputs | `event1` to `event4` (trigger, default 0), `reset` (trigger, default **transport reset**) |
| Outputs | `gate1` to `gate8` (gate), `state` (phase: the state as a count), `changed` (trigger) |
| Parameters | `states` ("States"): whole number 2 to 8, default 4. For each state s and event e, `state{s}_event{e}` ("State s, event e"): Stay, or State 1 to State 8. |
| Displays | `state`: the current state, counted from 1. `changed`: a trigger light. |
| Panel | The lamp column beside `gate1` to `gate8`, lit for the state it is in ([module faces](module-faces.md#the-lamp-column)), a number for `states` across the row, and a lamp beside Changed ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)). The gate outputs draw their labels, "State 1" to "State 8", beside their lamps, so a lamp does not read as the Event input's on its row. The lamps show the state, so it has no readout. The 32 moves are in the inspector. |

- **The defaults make a cycle:** event 1 moves to the next state, and from the last state to State 1. Events 2 to 4 Stay.
- **A target above `states`** counts as State 1.
- **At the start and on `reset`,** the machine is in State 1.
- **When States is lowered below the current state,** the machine is in State 1, without `changed`.
- **A move to the state it is in** is no change: `changed` does not fire. It still uses up its frame, so a later event on that frame is not used.
- **On one frame:** a state above `states` goes to State 1, then `reset`, then the events in order. The first event that rises and does not Stay moves the machine; the other events on that frame are not used. *Why:* one move per frame gives the same result at any block size, and the result does not depend on the order cables were added.
- **`changed`** fires on a move, not on a reset.
- **`gate{s}`** is high while the machine is in state s. Gates above `states` stay low. Each one's jack and name are dim, and its hover text says why: "Not in use: States is 4. Stays low." ([module faces](module-faces.md#the-lamp-column), Past the count).
- **`state`** is the state as a count, `fraction(s − 1, states)`, by the Counter's rule ([arrangement](arrangement.md#counter-details)), so Step Select reading `states` steps reads the same state.
- **Conditions are patched.** A Logic AND of an event and a gate gives an event that counts only while the gate is high: "go to the ending only when the loop has played". The help page shows it.
- *Why numbered states and not named ones:* no kind of module data holds a table yet. Named states wait for a table kind.

## Repeater (MT-GATE-03)

**Status:** Implemented. Code: `core.gate.repeater` in `kudelma-modules/src/gate/repeater.rs`.

Repeats a gate while it is high, or splits one gate into a quick run, a ratchet.

| | |
|---|---|
| Inputs | `gate` (gate, default 0), `reset` (trigger, default 0) |
| Outputs | `trigger`, `gate`, `end` |
| Parameters | `mode` ("Mode"): While high (default) or Burst. `time_mode` ("Time mode"): Seconds (default), Notes, or Fit. `time` ("Time"): the spacing, 0.001 to 2 s, default 0.125 s, on a logarithmic mapping. `note` ("Note length"): the spacing as one of the Clock's 24 rates ([clock](clock.md)), default 1/16. `count` ("Count"): whole number 1 to 64, default 4. `width` ("Width"): a share of the spacing, saved 0 to 1 and shown as a percent, default 0.5. |
| Displays | `fired`: a trigger light. |
| Panel | Select lists for `mode` and `time_mode`; a knob for `time` and one for `note`, of which one shows by `time_mode`, both captioned "Time" (ADR-0030); a number for `count`, shown in Burst mode and in Fit, where the row closes up and it takes the place of the time; a knob for `width`; and the `fired` lamp beside the Trigger jack ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)). No face yet: it takes the Event lanes face ([#951](https://github.com/brylie/LoomDSP/issues/951)). |

- **The first repeat fires on the input's rising edge,** with no latency.
- **Repeat times are kept in `f64` samples.** Each repeat is due at the last repeat's exact time plus the gap after it, and fires on the first frame at or after it, within a tolerance. *Why:* rounding errors never add up, and the frames are the same at every block size.
- **The tolerance** is a millionth of the time since the edge plus a millionth of a frame, and at most half a frame, which it reaches about 500,000 frames after the edge, about 10 s at 48 kHz. *Why:* a time knob is an `f32`, so 12.5 ms is 0.012500000186 s, and at 48 kHz each gap is a hair over 600 frames. The error grows with each repeat, so the tolerance does too. Uncapped, the tolerance would pass a whole frame after a million frames, about 21 s at 48 kHz, and a repeat due on a whole frame would fire a frame early. *The cost of the ceiling:* once the tolerance is large, a repeat whose due time lies less than it past a frame fires on that frame, so at the ceiling a repeat lands on its nearest frame and not the first at or after it. And after about 8 million frames of one run, about 3 minutes at 48 kHz, the `f32` error of a time can pass half a frame, so a repeat can land a frame late.
- **The gap after a repeat is the spacing on the frame it fires,** and the gate length, `width` of that spacing rounded to whole frames, is fixed with it. A turned knob changes the next gap, not the one that runs.
- **The spacing is at least two frames,** one high and one low. A NaN time takes that floor, a NaN count reads as 1, and a NaN width gives a one-frame gate.
- **`mode` is read at the rising edge** and holds until the next edge, as Gate Shaper's gates keep their settings ([p2 modules](p2-modules.md#gate-shaper-mt-gate-01)).
- **Fit** spaces the repeats by the [time between gates](#the-time-between-gates) divided by `count`. So a `count` of 4 on a steady gate plays four even repeats, and the next gate comes where a fifth would.
  - The time between gates is taken at the rising edge and holds for that run.
  - The first gate, with nothing measured yet, uses `time`.
  - In Burst the run has `count` repeats. In While high it stops when the gate falls, so a short gate plays only the repeats that fall inside it.
  - When the gates speed up, the new gate replaces a Burst run that is not finished, with no `end`. In While high the fall before it has already stopped the run, with its `end`. When the gates slow down, a gap is left.
  - The floor of two frames holds here too, so with very fast gates fewer than `count` repeats play. *Why:* the gate has to fall between repeats, or nothing after it sees them.
- **`count` is read at each due repeat.** Lowered to or below the repeats already fired, the burst ends at its next due time with `end` and no repeat.
- **While high:** repeats go on while the input is high, and stop at its fall. `end` fires once per run, on the frame of the fall, and only if a repeat fired since the rise. A run that `reset` stopped has no repeat left to end, so its fall fires nothing.
- **Burst:** `count` repeats from the edge, whatever the input does after it. `end` fires with the last repeat.
- **On one frame:** `reset`, the input's fall, its rise, then a repeat that is due. An input that is high at a reset must fall and rise again. A new edge drops the running repeats without `end`.
- **`gate`** is high for `width` of each spacing, rounded to whole frames, with two guards: it is high for at least one frame, so a Width of 0 still gives a one-frame gate, and low for at least one frame before the next repeat, so a Width of 1 still gives a gap. The spacing is never shorter than two frames. In While high mode, the input's fall ends a high `gate` at once.
- **A new rising edge** restarts the repeats from that edge, in both modes. A `gate` that is still high then stays high with no gap, as Gate Shaper's Restart does ([p2 modules](p2-modules.md#gate-shaper-mt-gate-01)): `trigger` marks the new start.
- **Notes** take the tempo and the time signature at each repeat. Like Gate Shaper's notes, they use the tempo and not the moving position, so they work while the transport is stopped.
- **`reset`** stops the repeats and lowers `gate`. `end` does not fire.
- **Unused controls hide:** `count` shows in Burst mode or in Fit ([either of two conditions](panels.md#either-of-two-conditions)), `time` in Seconds, and `note` in Notes (ADR-0030).

### The time between gates

Repeater's Fit and [Gate Shaper's Percent](p2-modules.md#gate-shaper-mt-gate-01) share one measure: the frames from one rising edge of the gate to the next. Code: `gate/interval.rs`.

- **Every rising edge is measured, in every mode,** so a switch of mode finds a measure ready. A trigger on `reset` keeps the measure.
- **It is the last time, not the next one.** A module cannot know when the next gate comes, so after a change of tempo the first gate uses the old time.
- **Before two gates have come,** the module uses its setting in seconds.
- **A pause is not a rhythm.** A time more than four times the last measure is left out once. If the next one is long too, it counts. *Why:* the first gate after a pause of a minute is otherwise stretched over a minute.

## Euclidean rings (MT-GATE-04)

**Status:** Implemented. A built-in abstraction: `crates/kudelma-app/library/Euclidean rings.ron`, listed in `builtin.rs` ([sub-patches](sub-patches.md#built-in-abstractions-agreed-2026-11-14)).

Four Euclidean rhythms read from one phase, each with its own steps, hits, rotation, and gate length. Source: G. Toussaint, "The Euclidean Algorithm Generates Traditional Musical Rhythms", BRIDGES 2005.

- **Inside:** four Euclidean Rhythm modules (`core.gate.euclidean`) in Phase mode. A Sub-patch Input `phase` feeds the `phase` input of all four. With no cable in it, the Sub-patch Input is removed as the patch flattens, and each ring reads its normal, the bar phase, so all four still read one phase ([sub-patches, Flattening](sub-patches.md#flattening), rule 2; ADR-0043). A Sub-patch Output carries `trigger1` to `trigger4` and `gate1` to `gate4`.
- **On its surface:** the `steps`, `hits`, `rotation`, and `length` of each ring, in ring order: 16 controls, named `ring 1 steps`, `ring 1 hits`, `ring 1 rotation`, `ring 1 length`, and so on to `ring 4 length`. Each `length` works as on [Euclidean Rhythm](p2-modules.md#euclidean-rhythm-mt-gate-02) and defaults to 100%. The rings' `accent` is not exposed.
- **Defaults:** ring 1 16 steps, 4 hits; ring 2 16 steps, 2 hits, rotation 4; ring 3 16 steps, 7 hits; ring 4 16 steps, 3 hits, rotation 2. Four layers of one bar.
- **Why the hits line up:** all four read one phase, so rings with the same steps share their step lines, and a hit of one ring lands on a step line of the others.
- **Its panel:** a designed panel saved with the definition. Each ring has one row in its own frame, titled `Ring 1` to `Ring 4`, with `Steps`, `Hits`, and `Rotation` as numbers and `Length` as a knob, in that order. *Why:* the derived panel flows 16 controls without a break between rings, so a caption cannot be matched to its ring.
- **Its look:** a built-in shows the sub-patch tile. The picture of four rings under one hand ([module faces](module-faces.md)) shows on Euclidean Rhythm only, until a sub-patch can show a face.

## Acceptance criteria

- [x] Function gives each choice's value at chosen points, with the guards at 0, negative values, 1e-9, huge values, and NaN, and never infinity (`function` tests).
- [x] Function ignores B for the functions that do not use it.
- [x] Function's Power and Root give 0 at A = ±0, and at A within 1e-9 of 0 with B below 0 (`power_and_root_at_zero_give_zero`).
- [x] Function follows an assignment on `function` on each frame (`a_modulated_function_applies_on_its_frame`).
- [x] Shift Register with `source` Loop at change 0 repeats with period `length` for 1000 clocks.
- [x] Shift Register with `source` Input puts the input on `out{k}` k clocks later.
- [x] Shift Register's `stepped` equals its eight stages as bits.
- [x] Shift Register's changes come at the chance set, and the same seed gives the same output.
- [x] Shift Register: a reset and a clock on one frame shift the new state.
- [x] Shift Register's `in` uses the gate thresholds in Gates mode, and the stages start seeded.
- [x] Shift Register: in Input mode the stages start with the input, and a reset refills them from it (`input_mode_starts_with_the_input`, `a_reset_in_input_mode_refills_from_the_input`).
- [x] Shift Register: a new seed refills with the mode in use, which an assignment may move (`a_new_seed_refills_with_the_mode_in_use`).
- [x] Shift Register: a state copy with `source` Input keeps every stage on the copy's own side (`a_copy_keeps_its_stages`), draws its changes from its own stream (`a_copy_draws_changes_from_its_own_stream`), and refills for its own side after a reset or a new seed before it runs (`a_reset_copy_refills_for_its_own_side`, `a_new_seed_on_a_copy_refills_for_its_own_side`).
- [x] Repeater fires repeat k at k spacings from the edge, at block sizes 1, 77, and 512, with a spacing that is not a whole number of frames.
- [x] Repeater: a burst of N gives N triggers and `end` with the last; While high stops at the fall, with `end` on the fall; a new edge restarts and fires no `end` for the run it drops.
- [x] Repeater: `reset` stops the repeats without `end`, and an input high at a reset must fall and rise again.
- [x] Repeater: the gate keeps one frame high at Width 0 and one frame low at Width 1.
- [x] Repeater: the spacing is read at each repeat.
- [x] Repeater: a Count lowered below the repeats fired ends the burst at its next due time with `end` and no repeat (`a_lowered_count_ends_the_burst_at_its_next_due_time`).
- [x] Repeater at 48 kHz with a time of 12.5 ms fires 100 repeats each on its exact frame, at block sizes 1, 77, and 512 (`a_hundred_repeats_land_on_their_exact_frames`).
- [x] Repeater in While high mode, at block sizes 1, 77, and 512: a fall during a gate ends it at once and fires `end`; a fall between gates fires `end`; a run stopped by `reset` fires no `end` at its fall; and `end` fires once per run (`while_high_ends_once_per_run`).
- [x] Repeater in Notes mode spaces repeats by the note length at the tempo, while stopped too.
- [x] Repeater in Fit, with a gate every 12,000 frames and a Count from 1 to 64, spreads the repeats evenly, each on the first frame at or after its share, and none falls on the next gate; the first gate uses `time` (`fit_spreads_the_count_over_the_time_between_gates`).
- [x] Repeater in Fit stops at the fall in While high, keeps two frames a repeat, and finds its measure ready after a switch of mode and a reset (`fit_while_high_stops_at_the_fall`, `a_fitted_run_keeps_two_frames_a_repeat`, `the_measure_is_ready_before_fit`; reference `repeater_fit`).
- [x] A pause of one minute between steady gates changes no spacing after it (`a_pause_does_not_stretch_a_fitted_run`, `one_long_gap_is_a_pause`).
- [x] State Machine at its defaults walks State 1 to `states` and back to State 1 on event 1.
- [x] State Machine moves by its table; two events on one frame move once, by the first.
- [x] State Machine resets to State 1 without `changed`; a target above `states` goes to State 1.
- [x] State Machine: a move to the same state gives no `changed` and uses up the frame (`a_same_state_move_uses_up_the_frame`).
- [x] State Machine: States lowered below the state goes to State 1 without `changed`, and the gates above `states` stay low (`lowering_states_goes_to_state_1`).
- [x] Euclidean rings loads, flattens, and gives the same triggers and gates as four Euclidean Rhythms, on the bar phase it reads unpatched and on a phase in a cable, at block sizes 1, 77, and 512.
- [x] Each ring of Euclidean rings has its own `length`, and a ring's gate falls as a Euclidean Rhythm's does with the same `length` (`each_ring_has_its_own_length`).
- [x] Each module has a reference render, checked at block sizes 1, 77, and 512, after a reset, and after a state copy.

## Out of scope

- A face for each module. Function's number line face and the Event lanes face ([#951](https://github.com/brylie/LoomDSP/issues/951)) come later.
- Named states and a table editor for the State Machine: they wait for a table kind of module data.
- A Shift Register with more than eight outputs.
- A light per stage or per state, which joins the [#951](https://github.com/brylie/LoomDSP/issues/951) face list. A module publishes at most eight display values (`MAX_DISPLAYS`), so the Shift Register and the State Machine each show one readout; the Event lanes face shows each stage and state.
