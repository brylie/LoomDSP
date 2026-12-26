# Routing Modules Specification

Modules that choose where a signal goes: the Distributor, Mute, the Matrix, and Send and receive.

- **Kind:** living specification.
- **Status:** Agreed, M3: the Distributor and Mute (navigator, 2026-12-08), the Matrix and Send and receive (navigator, 2026-12-13).
- **Decision behind it:** [ADR-0083](../adr/0083-send-and-receive-are-cables-resolved-when-the-graph-compiles.md) for Send and receive, [ADR-0036](../adr/0036-a-seeded-route-keeps-both-sides-together.md) for the Distributor's seed on a stereo cable, and [ADR-0043](../adr/0043-unpatched-means-normalled.md) for Mute's gate, a switched input. It follows [ADR-0007](../adr/0007-polymorphic-signal-model.md) (signals) and [ADR-0018](../adr/0018-clean-room-module-development.md) (clean room).
- **Use case and requirements:** FR-LIB-30, NFR-SND-04. Catalogue: MT-ROUTE-02, MT-ROUTE-03, MT-ROUTE-04, MT-ROUTE-05.
- **Background:** [Triggers and gates](../learn/triggers-and-gates.md), [Repeatable randomness](../learn/repeatable-randomness.md), [Stereo cables](../learn/stereo-cables.md).
- **Prior art:** none named. Each module is designed from its purpose.
- **Issues:** [#992](https://github.com/brylie/LoomDSP/issues/992), [#1009](https://github.com/brylie/LoomDSP/issues/1009).
- **Code:** `crates/kudelma-modules/src/route.rs` (Selector), `route/picker.rs` (the picking that Selector and the Distributor share), `route/distributor.rs`, `route/mute.rs`, `route/matrix.rs`, `route/ramp.rs` (the fade they share), `route/link.rs` (Send and Receive), and `kudelma-core/src/link.rs` (joining links before the graph compiles). The Matrix's crossings are the Mixer's strips (`mix.rs`).

## Goal

> One sequencer line plays four synth voices in turn: a Distributor sends each note's gate to the next voice. On stage I mute the drums on the downbeat with a button, and the fade is short enough that nothing clicks.

## Rules for all modules here

The [rules for M1 modules](p1-modules.md#rules-for-all-modules-here) apply: IDs by category, a label and description for every port and parameter, choices with names, the module checklist with reference tests at block sizes 1, 77, and 512, and ADR-0037 for overflows. Gate inputs switch with hysteresis ([ADR-0068](../adr/0068-gate-inputs-switch-with-hysteresis.md)), and triggers are rising edges.

## Distributor (MT-ROUTE-02)

`core.route.distributor`: sends one input to one of up to eight outputs. It is [Selector](p2-modules.md#selector-mt-route-01) turned around, and it picks in the same three ways.

| | |
|---|---|
| Inputs | `in` (audio, default 0). `clock` (gate, default 0), `select` (modulation, range 0 to 1, default 0), and `reset` (gate, default **transport reset**), each downmixed |
| Outputs | `out1` to `out8` |
| Parameters | `mode`, `count`, `fade`, `allow_repeats`, and `seed`, with Selector's ranges, defaults, and choices: Step, Select, Random; 2 to 8, default 4; 0 to 1 s, default 0.005 s, on the time mapping; Off, On |
| Panel | Selector's turned around: the inputs at the top left, under them a column with a select list for `mode`, a number for `count`, and a knob for `fade`, and the lamp column beside the outputs on the right ([module faces](module-faces.md#the-lamp-column)). `allow_repeats` and `seed` in the inspector only |
| Displays | Selector's: `picked`, `fading`, and `mix`, for the outputs |

- **Picking is Selector's, rule for rule.** Step waits on output 1 after a start or a `reset`. Select picks `floor(select × count)`, clamped, and holds on a value that is not finite. Random avoids the current output unless `allow_repeats` is on. A `reset` comes before a `clock` on the same frame. A modulated `seed` restarts the sequence. Lowering `count` moves to the last output in use. A change of `mode` keeps the output and the wait. The two modules share one picker in code. *Why:* a player who learns one knows the other, and one picker cannot drift into two behaviours. Each module draws from its own random streams, keyed by its ID ([p2 modules](p2-modules.md), rule 1), so a Distributor and a Selector on the same seed make different picks.
- **Fade.** Each output has a gain that moves in a linear ramp toward 1 (the chosen output) or 0 (the others) over `fade` seconds. Output `k` is `in × gain_k / Σ gain`. At `fade` 0 the switch is instant. *Why divide by the sum:* the outputs then always add up to the input, also when switches come faster than the fade, so a Distributor that feeds a Mixer changes nothing.
- **An output that is not chosen gives 0,** not the last value it had. An output at gain 0 is exactly 0, even for an infinite input. *Why:* an output that holds would keep a gate open on a voice the Distributor has left. A Sample and Hold after an output gives a held value where one is wanted.
- **Stereo.** The Distributor is the second seeded route of ADR-0036. Its channel stays out of its seed, and a new right side copies the left side's random stream, so both sides of a stereo signal go to the same output ([stereo](stereo.md), rules 15 and 27). `clock`, `select`, and `reset` downmix, so a stereo cable on them cannot part the sides.
- **Face:** the lamp column, as Selector's, beside the outputs: a cell beside each output up to `count`, lit for `picked`, and the fade as two partly lit cells. The outputs draw no names; each keeps its name as hover text. Spoken: "Distributor, Random mode. 4 outputs. Out 3 gets the input." During a fade: "Fading from Out 1 to Out 3." *Why turned around:* a player who knows the Selector's tile reads the Distributor's at once.

## Mute (MT-ROUTE-03)

`core.route.mute`: silences a signal on a button, or on a gate while one is connected, with a fade out and a fade in so it never clicks.

| | |
|---|---|
| Inputs | `in` (audio, default 0). `gate` (gate, downmixed), labelled "Mute gate": a switched input. While a cable is in it, high mutes and low plays |
| Output | `out` |
| Parameters | `mute`: Off (default), On. `fade_out` ("Fade out") and `fade_in` ("Fade in"): each 0 to 30 s, default 0.005 s, on the time mapping |
| Display | `muted`: 1 while it mutes, by its button or its gate |
| Panel | A toggle for `mute`, captioned "Mute", on the knobs' row and level with their captions, as on Audio In. Knobs for `fade_out` and `fade_in`, in that order |

- **While a cable is in the gate, the gate decides; when it is pulled, `mute` decides.** High mutes and low plays, whatever the button says. The gate is a switched input ([ADR-0043](../adr/0043-unpatched-means-normalled.md), decision 3), as Transport's `run` is: a gate jack on a switch decides over the switch while it is connected. A voice past the end of a narrower gate cable reads the default, so for that voice the gate counts as pulled and the button decides ([ADR-0043](../adr/0043-unpatched-means-normalled.md), decision 1). When a cable goes in, the gate decides from its first frame. *Why:* every module reads "a gate jack on a switch" one way, so a player who knows Transport's Run knows Mute.
- **The button shows what decides.** While a cable is in the gate, the button shows the gate's state and takes no press ([a toggle a cable drives](panel-widgets.md#a-toggle-a-cable-drives)). It changes with the gate, before the fade ends.
- **The fade** has a progress `p` from 0 (muted) to 1 (playing) that moves in a straight line: down over `fade_out` seconds while muted, and up over `fade_in` seconds while playing. The progress moves at one whole fade per fade time, using the linear ramp that Selector and the Distributor use (`route/ramp.rs`). *Why two times:* a performer often wants a quick cut and a slow swell back, or the other way round. *Why the time mapping:* its knob travel is logarithmic from 1 ms, so the few milliseconds that remove a click are as easy to set as a 30 s swell.
- **The gain follows a sine law:** `gain = sin(p × π/2)`, and `out = in × gain`. This is the fade-in weight of the sine and cosine fade pair, used here on one signal ([Fink, Holters, and Zölzer, 2016](#sources)). *Why a sine:* it leaves silence with a slope, so a fade in is heard at once, and it meets full gain with no slope, so the end of a fade has no corner. It is not an equal-power law, which is a crossfade between two signals. A fade's middle is at `sin(π/4)`, about −3 dB.
- **A fade that turns back** starts from the current progress, so the gain never jumps, and takes the time for the distance left, which depends on the way it goes. From progress `p`, a fade down takes `p × fade_out` seconds and a fade up takes `(1 − p) × fade_in` seconds.
- **At a fade time of 0** the change is instant: the ramp takes the whole step in one frame, as Selector's and the Distributor's do. On audio it clicks. *Why allowed:* a hard cut is what a player wants when they chop a signal with a fast gate, and a floor would take that away. Both times default to 5 ms, so a new Mute never clicks.
- **On its first frame**, after it is added, loaded, or reset, the progress takes its target at once, so a Mute that starts muted, by its button or by a gate high from the start, is silent from the first frame ([live patching](live-patching.md), rule 7).
- **While the gain is exactly 0, the output is exactly 0,** so an infinite input does not leak as NaN.
- **Face:** levels, which shows the mute state, when that archetype is built.

## Matrix (MT-ROUTE-04)

`core.route.matrix`: connects four inputs to four outputs, with a level and a mute at each crossing, and turns the whole routing by one output on a trigger.

| | |
|---|---|
| Inputs | `in1` to `in4` (audio, default 0, each side of a stereo cable on its own). `rotate` (gate, default 0, downmixed). `reset` (gate, default **transport reset**, downmixed) |
| Outputs | `out1` to `out4` |
| Parameters | For each crossing, `in<i>_to_out<o>`, "In *i* to out *o*": the Mixer's level, 0 to 2 on the decibel mapping, smoothed over 5 ms. The default is 1 where *i* = *o* and 0 elsewhere. `mute_in<i>_to_out<o>`, "Mute in *i* to out *o*": the Mixer's mute, Off (default) or On. `fade`: 0 to 1 s, default 0.005 s, on the time mapping, as the Distributor's |
| Panel | The [crossing grid](panel-widgets.md#crossing-grid): four rows (inputs) by four columns (outputs), each cell a crossing's level and mute, with "Out 1" to "Out 4" over the columns and "In 1" to "In 4" beside the rows. `fade` is in the inspector only |

- **A crossing is a Mixer strip.** Output *o* is the sum over the inputs of `in_i × level × open`, where `open` fades from 1 to 0 over 5 ms when the crossing is muted. The levels and mutes behave as the Mixer's, rule for rule, and the module uses the Mixer's strips in code. *Why:* a player who knows the Mixer knows each column of the Matrix, and one strip cannot drift into two behaviours.
- **A new Matrix passes each input straight to its own output.** In 1 reaches Out 1, and so on; every other crossing is at 0.
- **Rotation.** A rising edge on `rotate` moves every input's row of crossings one output to the right, wrapping from Out 4 to Out 1. After one step, the crossing set as "In 1 to out 1" feeds Out 2, the one set as "In 4 to out 4" feeds Out 1, and so on. Four steps come back to the start. A rising edge on `reset` goes back to no rotation, and comes before a `rotate` edge on the same frame, as on the Distributor. The parameters never change: the rotation is where each row lands, not its settings. *Why the Matrix holds four outputs rather than being four Mixers:* one rotation moves every crossing at once, and four separate Mixers cannot turn together.
- **A rotation fades.** Each of the four rotations has a weight that moves in a straight line toward 1 (the current rotation) or 0 (the others) over `fade` seconds, with the Distributor's ramp (`route/ramp.rs`). A crossing's gain is the sum, over the rotations, of the weight times the gain that rotation puts there, divided by the sum of the weights. *Why divide:* the weights then always add up to 1, also when steps come faster than the fade. At `fade` 0 the step is instant, which clicks on audio.
- **A crossing at gain exactly 0 adds nothing,** so an infinite input that reaches no output through an open crossing does not leak into another output as NaN. Through an open crossing, a finite sum that overflows holds at the largest finite value, and a non-finite input passes, as on the Mixer (ADR-0037).
- **After it is added, loaded, or reset,** the rotation is 0 with no fade, and the levels and mutes take their targets at once.
- **Stereo.** `rotate` and `reset` downmix, so both sides of a stereo cable turn together. A new right side copies the rotation of the left side (ADR-0022).
- **Set-ups.** Three example patches show the uses the catalogue names: a plain multiple (`matrix-multiple.ron`, one input to all four outputs), a mutable multiple (`matrix-mutable-multiple.ron`, the same with a mute at each output), and a rotating router (`matrix-rotating-router.ron`, four notes of a chord that move one output on each beat). They become module presets with [#667](https://github.com/brylie/LoomDSP/issues/667).
- **Face:** none. The crossing grid shows the routing, so the module has the control alone ([module faces](module-faces.md)). It shows what passes each crossing now, and turns with the rotation ([panel widgets](panel-widgets.md#crossing-grid)).
- **Displays:** `rotation`, 0 to 3; `fading`, the rotation a fade leaves; and `mix`, how far the fade to `rotation` has gone, from 0 to 1, and 1 when no fade runs. In a fade, `fading` is the loudest other rotation still sounding, as on the Selector, so a new turn in the middle of a fade shows the two loudest layouts. With no fade, `fading` equals `rotation` (navigator, 2026-12-23). *Why not 0 for no fade, as the Selector's `fading`:* the Selector counts its places from 1, so 0 is free to mean none, but rotation 0 is a real rotation. The displays never change the audio.

## Send and receive (MT-ROUTE-05)

A Send and a Receive with the same name pass a signal as a cable would, with no cable drawn. One clock, or one bus, reaches many far places by name. The decision is [ADR-0083](../adr/0083-send-and-receive-are-cables-resolved-when-the-graph-compiles.md).

| | Send (`core.route.send`) | Receive (`core.route.receive`) |
|---|---|---|
| Inputs | `in` (audio, any signal) | none |
| Outputs | none | `out` (audio, any signal) |
| Parameters | none | none |
| Data | `name`: a Text slot of at most 32 characters. A new Send's name is `send` | `name`: a Text slot of at most 32 characters. A new Receive's name is `send` |
| Panel | A readout of the name, 12 units wide and captioned "Name", with its status line in the row under it and a unit of room on each side (12 by 3: a row for the caption, the name, and the status). *Why the caption:* a new Send reads "Send ... send", and nothing else says that the second one is a name you can change | The same |

### Rules

1. **A link is a cable.** When the graph compiles, the control thread makes a wired copy of it. Each cable out of a Receive starts, in the copy, at the output that feeds its Send's `in`. So does each assignment whose source is the Receive. The Send and the Receive keep no cables in the copy, and neither runs. A probe on the Receive's output reads that output too, so a probe or a cable's level there shows the signal. *Why:* the compiler then orders the modules, breaks loops, fades changed sources, and infers stereo and voices as for any cable, with no new engine code (ADR-0083).
2. **One level.** A Receive matches a Send with the same name on the same level: the top level, one sub-patch, or one copy of a stack. Names never match across a sub-patch boundary, in either direction. Each graph node knows its level, its *scope*: the ids of the instances it is inside, empty at the top level. Loading a patch sets it from the patch, and the app sets it before each commit from the hierarchy.
3. **Names match exactly.** Case and spaces count. An empty name matches nothing.
4. **One Send per name.** Where two Sends on one level share a name, the one with the lowest id is the Send. The other carries nothing, and its tile says so.
5. **An unmatched Receive plays its normal, 0.** With no Send of its name on its level, the Receive keeps its own cables, runs, and outputs 0. The same holds for a Send with nothing at its `in`: the link has nothing to carry.
6. **Chains are followed, loops carry nothing.** A Receive whose Send is fed by another Receive follows that one's link, and so on. A chain that comes back to itself carries nothing, and its Receives output 0.
7. **A loop through a link is a real loop.** A patch whose cables, joined by links, make a loop breaks it with a one-sample delay as ADR-0002 does for any loop.
8. **A change is a cable change.** Adding a Receive, renaming a Send, or deleting one changes the sources of the wired copy, so each changed input fades over 5 ms ([live patching](live-patching.md), rule 9).
9. **Renaming follows.** Renaming a Send in the inspector renames the Receives on its level that matched it, in the same undo step, so the links hold.
10. **Words.** The box shows the name and nothing else, at both ends. A status line under it says what is wrong, in the warning text style, or confirms the link, in muted text. A screen reader hears the two together: "Name: drums. No Send with this name". *Why:* with the state in the box, the name was hidden exactly when it was needed to find the fault (navigator, 2026-12-14).
    - Send status: `2 Receives` (`1 Receive`) in muted text while Receives play it, the one place on the tile that confirms the link. As warnings: `No Receive with this name` with none, and `Another Send uses this name` for a second Send of a name. The spoken line: `Send drums: 3 receives`, `Send drums: 1 receive`, or `Send drums:` and the status.
    - Receive status: `No Send with this name`, a warning, with no Send on its level, and nothing when joined, since its name already says where it plays from. The spoken line: `Receive drums`, or `Receive drums:` and the status.
    - An empty name leaves the box empty, and the status says `No name`.
    - A name longer than the readout is cut with "…". The hover text and the spoken line have it whole.

## Acceptance criteria

- [x] Distributor: every picking rule of Selector holds, through one shared picker, and Selector's reference renders are bit-identical after the picker moved out. Tests: `route::distributor_tests`; references `selector_step`, `selector_random`, `distributor_step`, `distributor_random`.
- [x] Distributor: the outputs add up to the input during switches faster than the fade, and an output that is not chosen is exactly 0, even for an infinite input. Tests: `parts_always_sum_to_the_input_during_fast_switches`, `an_unchosen_output_is_exactly_zero_even_for_infinite_input`.
- [x] Distributor: both sides of a stereo signal go to the same output (strict state-copy check). Tests: `a_stereo_distributor_sends_both_sides_to_the_same_output`, the seeded-sides list in the copy-state check.
- [x] Mute: a connected gate decides over the toggle, and a pulled gate gives the toggle back; the fade out and the fade in each follow the sine law over their own times, a fade turns back without a jump and takes the time for the distance left, and a muted output is exactly 0. Tests: `mute_fades_out_and_in_along_the_sine_law`, `the_sine_law_meets_its_ends_exactly`, `a_turned_fade_takes_the_time_for_the_distance_left`, and the rest of `route::mute_tests`; reference `mute`.
- [x] Mute: while a cable is in the gate, the button shows what the gate sets, a gate that falls included, and takes no press; pulled, it shows its own choice. Tests: `route::mute_tests::the_display_shows_what_decides_now`, `mutes_button_follows_a_cable_in_its_gate`.
- [x] Matrix: a new Matrix passes each input to its own output, and each crossing's level and mute behave as the Mixer's. Tests: `route::matrix_tests`.
- [x] Matrix: a `rotate` edge moves every row one output to the right and four come back to the start; `reset` goes back to no rotation and comes before `rotate` on the same frame. Tests: `route::matrix_tests`.
- [x] Matrix: a rotation fades linearly over `fade` with gains that sum as the weights do, and is instant at 0; a crossing at gain 0 keeps an infinite input off its output. Tests: `route::matrix_tests`; reference `matrix_rotate`.
- [x] Matrix: both sides of a stereo signal rotate together. Tests: `route::matrix_tests`, the copy-state check.
- [x] Matrix: the `rotation`, `fading`, and `mix` displays follow the rotation and its fade, and change no output sample, allocate nothing, and give the same output at every block size. Tests: `route::matrix_tests::the_displays_follow_the_rotation_and_its_fade`; `no_alloc` `every_module_never_allocates`; reference `matrix_rotate`, unchanged.

- [x] Send and receive: a Receive plays what feeds its Send, bit for bit as a cable would, at block sizes 1, 77, and 512. Test: `link_tests::a_link_plays_as_a_cable` (kudelma-patch).
- [x] Send and receive: a Receive with no Send, an empty name, or a Send with nothing at its `in` outputs 0, and names match exactly. Test: `an_unjoined_receive_outputs_zero`.
- [x] Send and receive: a Send in a sub-patch never feeds a Receive on the level above, or the other way, and each copy of a stack keeps its own links. Tests: `a_link_never_crosses_a_sub_patch`, `each_stack_copy_keeps_its_own_links`.
- [x] Send and receive: of two Sends of one name, the lowest id is the Send. Test: `the_lowest_send_of_a_name_wins`.
- [x] Send and receive: a chain of links is followed, and a loop of links carries nothing. Test: `chains_are_followed_and_loops_carry_nothing`.
- [x] Send and receive: a loop through a link is broken with a one-sample delay. Test: `a_loop_through_a_link_is_broken`.
- [x] Send and receive: a Receive used as a modulation source modulates as its Send's source would. Test: `a_receive_modulates_as_its_source`.
- [x] Send and receive: joining a Receive by its name, renaming a Send, and deleting a Send in a live graph each change the wiring with the 5 ms fade, and a Receive added live joins. Tests: `live_edits_change_the_wiring_with_a_fade`, `a_receive_added_live_joins`.
- [x] Send and receive: a probe on a joined Receive's output reads what it plays. Test: `a_probe_on_a_receive_reads_its_signal`.
- [x] Send and receive: renaming a Send in the inspector renames the Receives joined to it, and no other, in one undo step. Test: `inspector::link_tests::a_send_renamed_takes_its_receives` (kudelma-app).
- [x] Send and receive: each tile's readout and spoken line say the words above. Tests: `route::link::tests::a_send_says_its_receives`, `a_receive_names_its_send`.

## Out of scope

- A Matrix larger than four by four. Two Matrices, or a Matrix into a Mixer, give more. *Why:* sixteen crossings are already 32 parameters, and eight by eight would be 128.
- Send and receive: dashed lines from a Send to its Receives, and a list of the level's Sends to pick a Receive's name from. A name is typed.
- Faces: each module names its archetype here, and the face is drawn with [#951](https://github.com/brylie/LoomDSP/issues/951).

## Sources

- M. Fink, M. Holters, and U. Zölzer, "Signal-Matched Power-Complementary Cross-Fading and Dry-Wet Mixing", *Proceedings of the 19th International Conference on Digital Audio Effects (DAFx-16)*, Brno, Czech Republic, 2016. The sine and cosine fade weights. Mute uses the sine weight alone, as a fade curve for one signal.
