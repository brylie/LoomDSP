# Modulation Specification

How any output modulates any parameter without a cable, and how users make, see, and edit those assignments.

- **Kind:** living specification.
- **Status:** The inspector's one Add modulation button and its chooser are Implemented with [#948](https://github.com/brylie/LoomDSP/issues/948) (2026-11-30). Editing and display [slice 1](#slice-1-make-see-and-edit) (make, see, and edit) and its [undo rules](#undo) are Agreed ([#70](https://github.com/brylie/LoomDSP/issues/70), [#20](https://github.com/brylie/LoomDSP/issues/20)). [Slice 2](#slice-2-live-value-and-lines) (live value, lines, arc drag) is Agreed and built ([#151](https://github.com/brylie/LoomDSP/issues/151), [#172](https://github.com/brylie/LoomDSP/issues/172)). The [inspector drop](#inspector-drop) is Agreed and built ([#188](https://github.com/brylie/LoomDSP/issues/188)). [Slice 3](#slice-3-the-modulation-matrix) (the matrix) is Agreed and built ([#71](https://github.com/brylie/LoomDSP/issues/71)); its nested sub-patch test waits for sub-patches. The [engine rules](#rules), [engine and API](#engine-and-api), and [engine acceptance criteria](#acceptance-criteria-engine) are Agreed and built ([#19](https://github.com/brylie/LoomDSP/issues/19)). [Parameter mapping](#parameter-mapping) is Agreed. Assignment changes glide over 5 ms ([#762](https://github.com/brylie/LoomDSP/issues/762)), Agreed on the plan for #762 (2026-11-15) and built.
- **Decision behind it:** [ADR-0014](../adr/0014-modulation-without-cables.md) (modulation without cables). Builds on [ADR-0013](../adr/0013-modules-carry-their-own-panel.md) (panels) and [ADR-0007](../adr/0007-polymorphic-signal-model.md) (signals).
- **Background:** [Modulation without cables](../learn/modulation-without-cables.md): why depth is a share of the knob, how polarity remaps a source, the stored-value trap, and why assignments are delayed before cables. See also [Pitch at 0.1 per octave](../learn/pitch.md).
- **Requirements:** FR-MOD-01 to FR-MOD-08, FR-LIB-12, FR-GRAPH-05.
- **Issues:** [#19](https://github.com/brylie/LoomDSP/issues/19) (built-in modulation), [#20](https://github.com/brylie/LoomDSP/issues/20) (range arcs and dots), [#66](https://github.com/brylie/LoomDSP/issues/66) (parameter mapping), [#70](https://github.com/brylie/LoomDSP/issues/70) (making and editing assignments), [#71](https://github.com/brylie/LoomDSP/issues/71) (matrix), [#151](https://github.com/brylie/LoomDSP/issues/151) and [#172](https://github.com/brylie/LoomDSP/issues/172) (slice 2), [#12](https://github.com/brylie/LoomDSP/issues/12) (undo), [#762](https://github.com/brylie/LoomDSP/issues/762) (assignment changes glide).

## Goal

> Two LFOs, an envelope, and a macro knob shape the filter, the oscillator mix, and the delay time. The patch still shows the audio path clearly, and I can see at a glance what moves what.

## Terms

| Term | Meaning |
|---|---|
| **Assignment** | One link from an output (the source) to a parameter (the target), with a depth and a polarity. |
| **Base value** | The parameter's value set by its control, before modulation. |
| **Depth** | How far the source moves the parameter, from -1 to 1, as a share of the control's full range. |
| **Modulation matrix** | A table of every assignment in the current patch or sub-patch. |

## Behaviour

The editing and display work ships in three slices, so each one can be built and tried on its own. All three slices are Agreed.

| Slice | What it adds | Status | Issues |
|---|---|---|---|
| 1. Make, see, and edit | Drag an output onto a tile control, add from the inspector, edit in the inspector, see what each output drives in the inspector, a range arc on tile knobs, a badge on the source | **Agreed** | [#70](https://github.com/brylie/LoomDSP/issues/70) (making and editing), [#20](https://github.com/brylie/LoomDSP/issues/20) (arcs and dots) |
| 2. Live value and lines | The live value dot, lines on hover and pinned from the badge, dragging an arc to change depth | **Agreed** | [#172](https://github.com/brylie/LoomDSP/issues/172), decided in [#151](https://github.com/brylie/LoomDSP/issues/151) |
| 3. Matrix | The modulation matrix, with the keyboard path | **Agreed and built** | [#71](https://github.com/brylie/LoomDSP/issues/71) |

*Why slices:* slice 1 needs no engine change and no new kind of canvas drawing. Its range arcs, modulation dots (on toggles, select lists, and knobs whose arc has zero length or whose assignments are all off), and count badges use the arcs, round markers, and labels the canvas already draws. The live dot needs the engine to publish modulated values, and the matrix is a new panel. Neither should hold back the first way to make a patch with modulation.

### Slice 1: make, see, and edit

**Status:** Agreed and built ([#70](https://github.com/brylie/LoomDSP/issues/70), [#20](https://github.com/brylie/LoomDSP/issues/20)).

#### Making an assignment

| Action | Result |
|---|---|
| Drag from an output port and drop on a control on a tile | Creates an assignment with the default depth (below), polarity following the source, and on. The new assignment is added after the others on that parameter. Dropping on an input port still makes a cable. Dropping anywhere else does nothing. |
| While that drag is over a control | The control is highlighted the way an input port is highlighted for a cable, so the user can see where the drop will go. |
| Inspector: **Add modulation…**, then pick a parameter and a source | Creates the same assignment as a drop. One **Add modulation…** button for the module, at the end of the parameter list, opens one chooser: a list of the parameters that take a new assignment, with the last edited row's chosen, or with no edit the last focused row's, then the source list for it: every output at the tile's patch level as "module name #id: output label", in module id order, then port order. Outputs that already drive the chosen parameter are greyed out and cannot be picked, by the same rule as a drop on a control. After a pick the focus goes to the new assignment's depth box ([visual system, The inspector](visual-system.md#the-inspector), the assignment chooser). **Keys:** the button is a disclosure ([WAI-ARIA APG, Disclosure](https://www.w3.org/WAI/ARIA/apg/patterns/disclosure/)) that reads Cancel while open; each list is a single-select listbox with one stop ([WAI-ARIA APG, Listbox](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/)): Up and Down move the choice and stop at the ends, Home and End go to the first and the last, Enter or Space picks a source, a greyed source can be highlighted and is said as unavailable but cannot be picked, and Escape closes the chooser from anywhere in it. The chooser is not modal, so Tab moves on past it (Implemented with [#948](https://github.com/brylie/LoomDSP/issues/948), 2026-11-30). |

- Any control bound to a parameter accepts a drop: knobs, faders, numbers, toggles, select lists, XY pads, and ranges. A control with two parameters gives the drop to the nearest edge or handle, and highlights it during the drag ([XY pad](panel-widgets.md#xy-pad), [Range](panel-widgets.md#range)). Whole-number parameters round after the clamp (rule 5). A control bound to a display value (a light or meter) does not. Nor does a control bound to a parameter that changes the patch's structure, such as Note input's voice count, which no assignment can target. *Why:* a drop there would be refused, so the control must not offer it. A control with two parameters takes a drop only when both of them do. A tile control, a sub-patch surface control, an inspector row, and the matrix's **Add** list all ask one rule in `kudelma-core`, `control_takes_modulation` (#431).
- The source can be on the same module as the target. That makes a self-loop, which is valid (rule 8).
- In MIDI learn mode, a drop on a control makes no assignment ([Inspector drop](#inspector-drop)).
- A drop that matches an assignment that already exists (same output, same parameter) adds nothing. The status bar says the assignment exists. *Why:* a second link from the same output only adds its depth to the first, so it is never needed, and two rows that look the same are confusing. The engine and the patch format still accept duplicates, so files written by hand keep loading.
- **Default depth:** 0.25, a quarter of the knob, or one step of a whole-number parameter if that is larger. One step is `1 / (max - min)` in the control's 0 to 1 range, so a toggle gets depth 1, a select list with 3 options gets 0.5, and one with 8 options keeps 0.25. *Why:* 0.25 is large enough to hear on a continuous parameter and small enough not to slam to a limit. On a whole-number parameter it is not enough: the value rounds after the clamp (rule 5), so a toggle moved by 0.25 never changes, and the drop would seem to do nothing. One step lets a source at its peak move the value one step, with the change at half way. The 0.25 is one constant in the app, so it is easy to change after trying it with users.
- A unipolar assignment with a positive depth, on a control already at its maximum, only pushes into the clamp, so nothing moves. This holds for a toggle that is on. Set a negative depth to move it down. A bipolar assignment swings both ways, so it still moves the control. The spec does not flip the sign for the user, because the same drop must give the same assignment whatever the knob position.

#### Seeing assignments

- **On a tile knob:** one extra arc, in the modulation colour, shows the furthest the assignments can reach from the base. The knob's value arc and pointer still show the base value. The range runs from `base + low` to `base + high`, clamped to 0 to 1, where each enabled assignment adds to `low` and `high`:

  | Assignment uses | Adds to `low` | Adds to `high` |
  |---|---|---|
  | unipolar, depth `d` | `min(0, d)` | `max(0, d)` |
  | bipolar, depth `d` | `-abs(d)` | `abs(d)` |

  This is the most the assignments can reach, for sources inside their declared range (rules 2, 4, and 5). Two sources reach the ends together only when they peak at the same time. A source outside its range, such as a hot audio signal, can reach further before the clamp. The arc does not show that. On a whole-number parameter, each end is rounded the way the engine rounds the value: map the end back to the parameter with `ParamSpec::denormalize`, then to the control's range with `ParamSpec::normalize`. For a parameter from 0 to 10 with base 5 and one unipolar assignment at depth 0.25, the end is 8 (position 0.8), not position 0.75. *Why:* the engine rounds after the clamp (rule 5), so an unrounded arc would stop short of where the knob can go. The arc shows the parameter before any module input adds to it (rule 12).
- The keyboard focus ring and the MIDI learn ring go outside the range arc, never over it. *Why:* a keyboard user adjusting a modulated knob must still see where it can go.
- *Why one arc and not one per assignment:* a tile knob is small, and several arcs on it cannot be told apart. The combined range answers the question on stage: where can this knob go? The inspector shows each assignment.
- **On toggles and select lists:** no arc. A small dot in the modulation colour, next to the control, shows that it has at least one enabled assignment. A button bound to a parameter shows the same dot, because a patch file can assign to it even though a drop cannot.
- **When a knob's arc has zero length:** the knob shows the filled dot instead, not the ring. This happens when its enabled assignments cannot move it: depth 0, a depth too small to reach the next value of a whole-number knob (0 to 10 at base 5 with depth 0.04 still rounds to 5), or a unipolar assignment pushing into the clamp. *Why:* users set depth 0 to compare (rule 9), and the knob must not then look unmodulated.
- **When every assignment on a control is off:** a knob shows no range arc, and any control (knob, list, or toggle) shows a hollow ring in place of the dot: the same size and the same modulation colour, but not filled. *Why:* turning assignments off is how users compare with and without modulation. The control must still say it has assignments, or they are easy to forget and hard to find again. *Why a ring and not a dimmed dot:* a dot faded far enough to look different falls below 3:1 contrast with the tile (WCAG 2.1, 1.4.11), so it is easy to miss. The ring keeps the full contrast and differs by shape, which also works for colour-blind users. Filled for on and hollow for off is a common convention.
- **On the source:** an output port that drives at least one assignment shows a small label with the number of assignments, next to the port, counting those that are off. It does not cover the port or its cable. *Why:* the badge says where routing starts, so it must not hide routing that is only switched off.
  - **Where the badge goes** ([#249](https://github.com/brylie/LoomDSP/issues/249)). Above the port, just outside the tile's right edge. If another tile comes within one grid unit of that place, the badge moves inside its own tile: at the same height, ending just left of the port. *Why:* the badge must not hide routing on a neighbouring tile either, such as an input port on that tile's left edge or the cable running into it. Inside its own tile it covers no cable, because cables run behind tiles. The auto layout leaves four grid units between columns, so there the badge stays outside.
  - **Its number shows whenever port labels show.** Zoomed out further, the pill alone shows. *Why:* with a threshold of its own, the badge could show as an empty pill beside readable labels.
  - **An output's hover text goes above its badge,** not only above the port, so the box does not cover the count.
- **In the inspector:** under each parameter's value, one row per assignment, in the order the engine applies them. Each row is a card like the matrix's ([#457](https://github.com/brylie/LoomDSP/issues/457)): an on switch with no word beside it, named "Modulation on", the source ("module name #id: output label"), and the × that removes it, named "Remove modulation from" and the source; a polarity choice with three options, **Follow source (bipolar)**, with the source's own polarity in brackets, **Unipolar**, and **Bipolar**; and at the right of the polarity, the depth as a signed percentage in a value box, as a parameter's value is ([panel widgets, Number](panel-widgets.md#number)), from -100% to 100% with 0 in the middle, to a tenth of a percent when it is not whole, as Shift and an arrow key move it a tenth (Brylie's decision, 2026-11-27, #905). A whole depth shows no tenths: "+25%", "+25.3%". A drag up or down, the arrow keys (1%, 0.1% with Shift), and a screen reader change it, a double-click sets 0, and Enter, a still click, or a typed character opens it for typing, as a parameter's box does: Enter commits, Escape drops the draft, and leaving the box commits it, or keeps the depth and says why in the status line. A true minus sign types as a hyphen. A screen reader hears a slider in percent, and its typed text sets the depth as Enter would. Under the box, a bar in the assignment colour pictures the depth ([visual system, The inspector](visual-system.md#the-inspector), Modulation).
- **What an output drives:** when the source module is selected, the inspector shows **Drives** under its parameters, one group per output that drives at least one assignment. Each line names the target and its depth, as "module name #id: parameter label, +25%", in the order the assignments were added. A line for an assignment that is off is dimmed and ends with "(off)". *Why the word:* dimmed text alone can fall below the contrast small text needs (WCAG 1.4.3), and the state must not rest on colour alone. Clicking a line selects the target module. Depth and the other settings are edited on the target's rows, not here. *Why:* the badge says how many targets an output has, but not which. Without this list, slice 1 has no way to find them from the source side. Editing stays in one place, so the two views cannot disagree.

#### Editing and removing

- Depth, polarity, and on/off are edited in the inspector row. They take effect at the next buffer and do not recompile (engine rule, see [Engine and API](#engine-and-api)). The change fades over 5 ms: the old setting blends into the new one while the source keeps playing, so turning an assignment off is as click-free as removing it, and a depth drag glides ([live patching](live-patching.md), rule 9). The range arc and ring show the new setting at once. The live dot shows what plays, so it follows the fade, though 5 ms is shorter than one drawn frame. Turning off a knob's last enabled assignment removes its dot at once ([No dot](#live-value)). The accessibility tree sends live values at most every 250 ms, so a screen reader hears no change from the fade.
- The remove button removes that assignment. It is the inspector's small **×** button ([removing an item](panels.md#removing-an-item)).
- Deleting a module removes the assignments it is part of. Its badge counts and arcs update.
- Saving writes assignments into the patch, as the engine already does.

#### Undo

Undo ([#12](https://github.com/brylie/LoomDSP/issues/12), [undo.md](undo.md)) is built. Undo restores assignments with the module that held them, with their old ids. For the slice 1 edits, these rules apply:

- Adding, removing, and changing depth, polarity, or on/off are each an undo step. One depth drag is one step, not one per value, like a knob drag, and a typed depth is one step.
- Undoing the removal of an assignment, or of a module with assignments, brings each assignment back in its old place in the order. *Why:* several assignments on one parameter are added in id order, and float sums depend on that order (see [Engine and API](#engine-and-api)). Restoring at the end of the list could change the sound in the last bits. The controller needs a way to put an assignment back with its old id.

*Why not wait:* undo covers every edit, and building it was its own piece of work. Modulation did not wait for it.

### Slice 2: live value and lines

**Status:** Agreed ([#151](https://github.com/brylie/LoomDSP/issues/151)) and built ([#172](https://github.com/brylie/LoomDSP/issues/172), [#197](https://github.com/brylie/LoomDSP/issues/197), [#407](https://github.com/brylie/LoomDSP/issues/407)).

#### Live value

A dot on a modulated knob shows the value the engine gives the parameter (FR-MOD-04).

- **The engine publishes one value per modulated parameter per block** into a latest-value table, the same pattern as display values (ADR-0013). The table is a set of atomics, allocated once with the engine. After each block the engine stores each value in its cell. The UI loads it with `Controller::modulated(module, param)` when it draws. Nothing waits and nothing allocates on the audio thread. *Why not a telemetry queue:* a queue suits streams such as scope chunks. A dot needs only the latest number, and a queue would drop records when the UI is slow and make the UI keep its own map. *Why not compute it in the app:* the app would copy the engine's maths, and get it wrong inside feedback loops, during smoothing, and where the compiler delays an assignment.
- **Fixed size.** The table has a fixed number of cells, set in the engine config next to `max_modules`. The default is 256. The compiler gives each modulated parameter a cell when it builds the schedule. If a patch has more modulated parameters than cells, the extra ones still sound right but show no dot, and the compiler reports it as a warning. **The app shows the warning when the patch goes from within the table to over it, and again after it has been within the table in between.** It does not repeat on each compile while the patch stays over. Opening another patch starts afresh. *Why:* repeating the same warning after every structural edit teaches the player to ignore the status bar. A test compiles a patch of 257 modulated parameters twice and sees one warning, then removes one, adds one, and sees a second. *Why:* the table is allocated once, so no schedule swap allocates for it. 256 is far more than a stage patch uses. This is why no ADR is needed: it stays a copy of the display table pattern.
- **Owner check.** Each cell stores the module ID and parameter index that own it, checked before and after reading, as display values do. *Why:* after a recompile a cell may move to another parameter, and the old knob must not show the new value.
- **Which frame.** The last frame of the block. *Why:* it is the value the parameter has when the block ends, which matches display values. An average would hide fast sources, and a peak would show values the parameter only touches. At audio rate the dot jumps from frame to frame. That is honest, and the range arc already shows the span.
- **Which value.** The value after step 1 of rule 12, mapped to the control's 0 to 1 position with `ParamSpec::normalize`. So the dot is the engine's modulated value before any module input adds to it, the same thing the range arc shows.
- **Drawing.** The UI reads the values once per drawn frame, for knobs with enabled assignments, while the patch has one. The dot positions go into the canvas's `PanelValues` buffer, so a moving dot never rebuilds tiles, ports, or cables (ADR-0010). A read-only shape preview reads the same values, for its [live shape](panel-widgets.md#read-only-shape-preview).
- **A choice.** The live value of a parameter with named choices changes at most every 250 ms in every motion setting, wherever a mark shows it ([a live choice](module-faces.md#a-live-choice)).
- **Reduced motion.** Every refresh reads one table of positions, taken at each 250 ms boundary, so every dot and live shape steps together ([module faces](module-faces.md#reduced-motion)). A parameter the engine has no value for shows none at once. A parameter missing from the table is read once, then held. Positions read from one engine are never shown for another.
- **No dot** when every assignment on the knob is off, when the parameter has no cell, or before the engine has run a block with the cell. *Why the last one:* without an audio device the engine applies edits but runs no blocks (#220), and a dot at 0 would show a value the parameter never has. Toggles and select lists show no live value: their modulation dot already says they are modulated, and a flickering state on a small control is hard to read.

#### Lines

- **On hover:** pointing at an output port that drives assignments, at its badge, or at a modulated control draws thin dashed lines between the source port and its targets, and highlights the tiles. They disappear when the pointer leaves. Hovering a port still shows its hover text. Selecting a module shows its lines too, following the same focus rules as cables.
- **Pinned lines:** clicking a badge keeps that output's lines visible after the pointer leaves. Clicking the badge again, or pressing Escape, hides them. The badge shows that it is pinned. Only one output is pinned at a time: clicking another badge moves the pin. Escape hides pinned lines before anything else, except a drag in progress ([Inspector drop](#inspector-drop)), a grabbed part of a composite widget ([rule 4](panel-widgets.md#shared-rules)), or while a part of the matrix has the focus, whose Escape is its own ([Slice 3](#slice-3-the-modulation-matrix)). Only when nothing is pinned does it do what it does today. *Why the badge and not the port:* pressing an output port starts dragging a cable or an assignment, so a click there must not also mean something else. *Why one pin:* the pinned source also picks which assignment an arc drag changes (below), so it must be unambiguous.
- **Which tiles are outlined.** When lines are drawn because the pointer is on an output, its badge, or a modulated control, or because a badge is pinned, the tiles at both ends are outlined in the modulation colour. Each target tile gets one outline. The source tile gets a double outline: two rings, one just outside the other. A tile that is both a source and a target of the lines shown gets the double outline. Lines drawn only because a module is selected or hovered outline nothing, as today. *Why outline the source:* the user who points at a knob needs to find where its modulation comes from, and a line alone can be hard to follow across a busy patch. *Why a different shape:* the outlines must say which way the modulation flows. A double ring differs from a single ring by shape, not only by colour or strength, as the spec requires elsewhere (WCAG 1.4.11), and it is built from the same rounded rectangles as every other outline, so the canvas needs no new shader (ADR-0010). Decided in [#407](https://github.com/brylie/LoomDSP/issues/407).
- **Lines for assignments that are off** are drawn thinner (half the weight) and at 40% strength, with the same dashes. *Why:* the ring on the control is dimmed when its assignments are off, and the line should say the same thing: it is there, but nothing flows. Not drawing it would hide the routing that the player might want to turn back on.
- **Drawing.** The canvas draws the lines as cable-like strips. It rebuilds them when the hovered or pinned source, the selection, the assignments, or a module position changes, and never every frame. Pan and zoom only update the camera, like cables (ADR-0010).

#### Arc drag

Dragging the range arc on a tile knob changes the depth of one assignment.

- **Which assignment.** In this order:
  1. The pinned source's assignment on this knob, if it has one.
  2. Otherwise, if exactly one output of the selected module drives this knob, that assignment.
  3. Otherwise, if the knob has exactly one enabled assignment, that one.
  4. Otherwise the drag changes nothing, and the status bar says "Several sources: pin one with its badge, or use the inspector".

  If step 1 or 2 finds the source but it has more than one assignment on this knob, the drag changes nothing, and the status bar says to use the inspector. This only happens in patch files written by hand, because a drop never makes a duplicate (slice 1).

  *Why:* pinning already means "show me this source's targets", so it is the natural way to say which source a drag is about, and the pinned lines run to this knob, so the user can see the choice. *Why not the last added:* nothing on the knob says which one that is. *Why not scale them all:* with mixed signs and polarities the result is hard to predict, and a depth at 0 never moves.
- **Where to grab.** The ring around the knob where the range arc is drawn, on any knob with at least one enabled assignment. This includes a knob whose arc has zero length and shows a dot. Pressing the knob's body still sets the base value. *Why:* depth 0 is a common setting (rule 9), and the user must be able to drag back out of it.
- **The gesture.** Vertical drag, like the knob: up raises the depth, down lowers it, through 0 to negative. Shift gives fine steps, at the same ratio as the knob's fine drag. Depth is clamped to -1 to 1. While dragging, the status bar shows the source and the depth as a signed percentage, and the arc shows only the assignment being changed, so the user sees what moves.
- **Undo.** One drag is one undo step, like a depth drag in the inspector ([Undo](#undo)).
- **Toggles and select lists** have no arc, so there is nothing to drag. Their depth is set in the inspector.

#### Not in slice 2

- **Dropping an output on an inspector control.** Agreed, but built after slice 2, in [#188](https://github.com/brylie/LoomDSP/issues/188). See [Inspector drop](#inspector-drop).
- **Modulate mode.** See [Not planned for M1](#not-planned-for-m1).

### Inspector drop

**Status:** Agreed and built in [#188](https://github.com/brylie/LoomDSP/issues/188), after slice 2. The [spike in #186](https://github.com/brylie/LoomDSP/issues/186#issuecomment-6252045730) showed that the drag works.

Dropping an output on a parameter row in the inspector makes an assignment, the same as a drop on a tile control. *Why:* the inspector shows every parameter, including ones that are not on the tile, and dragging is faster than picking from the **Add modulation** list.

- **What a drop makes.** The same as a drop on a tile control ([Making an assignment](#making-an-assignment)): the default depth, polarity following the source, on, and added after the others on that parameter. A drop that matches an assignment that already exists adds nothing, and the status bar says so. The drop is one undo step.
- **Which rows accept a drop.** The rows of parameters that a tile drop accepts: knobs, faders, numbers, XY pads, ranges, toggles, and select lists. A normal parameter shown only in the inspector also accepts a drop. A parameter bound only to a tile button does not, nor does one that changes the patch's structure, nor a [transient](transient-params.md) one, nor a setting that takes no modulation, such as a Quality ([ADR-0074](../adr/0074-quality-standard-is-todays-sound.md)): its parameter is `unmodulated`, and the controller refuses an assignment to it, though a MIDI mapping can still drive it. Other rows do not highlight and ignore the drop. *Why:* the two drop targets must agree, or a parameter could be modulated from one place and not the other.
- **While dragging.** The row under the pointer is highlighted, the way a tile control is highlighted. Only one row is highlighted at a time. A drop anywhere else in the inspector does nothing. A drop on an input port still makes a cable, and a drop on a tile control follows slice 1.
- **The drag line.** The dragged cable is drawn across the whole window with the same shader as on the canvas, so it looks the same over the inspector. The canvas element draws it a second time in the frame, above the Panels layer and below every overlay, cut to the window and not to the canvas ([UI layer](ui-layer.md), section 9, rule 8, drawing above a layer; `kudelma-app/src/drawing.rs`). That drawing takes no input, so the panels below keep their cursor and events. *Why a second drawing:* a custom element's own drawing is cut to its bounds, so the canvas could not draw the cable over the inspector otherwise. *Why the same shader:* a line that changes look at the canvas edge reads as two different gestures. The layer's GPU data changes only while a drag is in progress, never every frame when nothing is dragged (ADR-0010).
- **Escape cancels any drag from an output**, a cable or an assignment, and so does the window losing focus. Nothing is made. A drag in progress takes Escape before anything else, such as pinned lines. *Why:* today Escape does not cancel a cable drag, so the only way out is to drop somewhere harmless. A drag the user can always back out of is safer on stage.
- **Release outside the window** makes nothing.
- **In MIDI learn mode**, dropping an output on a tile control or an inspector row makes no assignment, and nothing highlights. A drag from an output can still make a cable. *Why:* in learn mode, touching a control or row arms it for mapping ([MIDI learn](midi-learn.md)). A drop that also makes an assignment would give one gesture two meanings.

### Slice 3: the modulation matrix

**Status:** Agreed and built ([#71](https://github.com/brylie/LoomDSP/issues/71)). The nested sub-patch test waits for sub-patches.

A panel beside the inspector, with one card per assignment showing: on, source (module and output), target (module and parameter), depth, polarity. Sort and filter by module, or show only the selected module. Every cell can be edited by keyboard (NFR-UX-01). **Add**, then pick a source and a target, creates an assignment. Delete removes the selected row.

Details settled for the build:

- **Where.** A tab in the right-hand column next to **Inspector**, 280 px wide. The window shows one of them at a time. The open tab has a fill and a border; the other is plain dim text, so the two differ by shape as well as colour ([visual system](visual-system.md)). It remembers the last tab for the session only. *Why:* the window is already full; a tab costs no space.
- **Cards** ([#456](https://github.com/brylie/LoomDSP/issues/456)). One card per assignment, in the order the engine applies them (rule 12), grouped by target when sorted by target. Each card has three lines, read in this order, which is also the order Left and Right move through its cells:
  1. **On** (a switch), **Source** ("Module name #id: Output label"), and the **×** that removes it.
  2. An arrow, **Target** ("Module name #id: Parameter label"), and **Polarity** (the same choices as the inspector).
  3. **Depth**: a value box at the card's left, from −100 to 100 percent, dragged up or down, typed, or reset to 0 with a double-click, with the modulation bar under it, as the inspector card's depth (visual-system.md, The inspector). A depth shows its sign: "+20%", and a true minus for a negative one, "−20%" (U+2212), the width of the plus and the same sign as the range line's (designer, 2026-12-19). Typing takes either the minus or the hyphen. The box's steps are the open field's: 1 point, and a big step of 10, here and on the inspector's card (`a_box_takes_the_big_step_it_is_given`).

  Source and target use the inspector's form, so two modules with one name stay apart. Each cell is the control it edits: On a switch, the track alone, since the source beside it says what it turns on, named "Modulation on"; Source, Target, and Polarity selects drawn as sunk boxes, as a tile draws one (in `surfaces.well`, shaded inside the top edge, no outline, 32 px high), and Depth a value box with its bar under it, as the inspector card's, with no word beside it, since the card shows no titles (#456); a screen reader names it Depth. A card's lines are On, Source, and ×; an arrow and Target; Polarity on a line of its own, since its longest choice does not fit beside Target at 14 px; and Depth. The × is a quiet icon button, the row icon in `chrome.quiet` padded to a target of 24 px or more, in the Plain role as the inspector header's Help is, named in full: "Remove LFO: Out to Multimode Filter: Cutoff" (designer, 2026-12-19; `a_screen_reader_meets_a_list_of_cards`). A card has no outline: its fill groups its parts. The focused cell has the focus ring, outside the control and 2 px clear of it, so it cuts through no word, and the selected card has a 2 px line at its left in the text colour, as the Outline's current row does, never orange, which marks the player's hand (visual-system.md, The sidebar). Every card fits the column, so nothing scrolls sideways. *Why:* the earlier one-line table was 600 px wide in a 280 px column, so Depth and Polarity, the cells changed most, were off screen. Cards match how the inspector shows an assignment.
- **Sort.** A **Sort by** list picks engine order (the default) or one of on, source, target, depth, or polarity. Picking a new one sorts ascending; a small arrow button beside it reverses the order.
- **Filter.** A text field matches the module or parameter name. A switch **Selected module only** shows rows whose source or target is the selected module. Filters hide rows; they never change assignments.
- **Visible target and range (Agreed, #834).** Name the endpoint at the current patch level. When a sub-patch surface exposes the parameter, show the tile and exposed control names and keep the inner parameter as context. Search can find either name. Selected module only matches the visible endpoint. Next to the editable depth percentage, show the span this assignment alone adds at the current base value. Work it out as for the knob arc, including polarity, clamping, and the control's curve, and name the ends in the target's units. The accessible depth control reports the same span.
- **Editing a source.** Keep the row's current source in the editor, including a sub-patch or slot output. Place it in module and port order, so the Source select's list opens on it for the keyboard and for a screen reader alike. Choosing the current source changes nothing and adds no undo step. Add and Edit offer the modules' outputs and the sub-patch output endpoints visible at this level. Two endpoints that resolve to the same flat output share one choice.
- **Add.** The **Add** button opens two pick lists (source output, target parameter) with the same rules as a drop on an inspector row ([Which rows accept a drop](#inspector-drop)): the target list holds every parameter a row would take a drop on, so a parameter with no control on its tile is offered too; the depth is the default depth; a duplicate adds nothing and the status bar says so. Add puts the focus on the form's source pick. Create, Cancel, and Escape in the form close it and put the focus back on **Add**, as the APG Dialog pattern returns the focus to the element that opened it.
- **Remove.** The **×** button of [Removing an item](panels.md#removing-an-item), or Delete on the selected row.
- **Keyboard (Agreed, 2026-11-27; the WAI-ARIA data grid pattern).** The cards are a grid by their keys, and one Tab stop: the chosen cell. Tab into the grid lands on the cell last chosen while its row shows, otherwise on On in the first row; Tab from any cell leaves the grid. The focus moves from cell to cell, and the cell it lands on is chosen and scrolled into view by the smallest distance needed. Entering the grid (Tab, Shift+Tab, Ctrl+Tab, or a press on the Matrix tab) chooses its entry cell and leaves the canvas selection as it was, and so does a move within a row: moving the focus past the matrix never changes what is selected (Brylie's decision, 2026-11-27; WCAG 2.2, 3.2.1 On Focus). Only a move to another row (Up, Down, Page Up, Page Down, Ctrl+Home, Ctrl+End, or a press on a row) selects that row's target module on the canvas. Sorting and filtering constrain navigation to the displayed rows. Selection and scrolling are session-only and do not add undo steps.

  | Key | What it does |
  |---|---|
  | Up, Down | The row above or below, in the same column, stopping at the ends |
  | Left, Right | The cell before or after, in the order above, stopping at the row's ends |
  | Home, End | The row's first or last cell |
  | Ctrl+Home, Ctrl+End (Cmd on macOS) | The first or last row, in the same column |
  | Page Up, Page Down | Ten rows up or down, stopping at the ends |
  | Enter or F2 | Edits the cell: On toggles, by either key, as the APG data grid has Enter or F2 act on a cell's widget; Depth opens its box for typing, the field taking its place with the depth's text selected; Source, Target, and Polarity open their select |
  | Space | Toggles On, and does nothing on another cell, so it never scrolls the cards |
  | Delete | Removes the row (Brylie's decision, 2026-11-27). The focus goes on to the same column of the row that takes its place, or the row above at the end, or **Add** when none is left |
  | Escape | With nothing open, gives the keys back to the canvas |

  **Editing a cell** is the pattern's widget in a cell. On the Depth cell the arrows, Home, End, Page Up, and Page Down stay the grid's, so Enter or F2 hands the keys to the box, as the pattern hands them to a cell's widget: in the open field Up and Down step the depth by 1% and Page Up and Page Down, or Ctrl or Cmd with Up and Down on a keyboard without Page keys, by 10%, while Left, Right, Home, and End move the caret (`the_open_depth_field_steps_live_with_the_arrows_and_page_keys`). A digit, a minus sign, or a decimal point typed on the box, or a still click, opens it too, as a value box does (`a_cards_depth_is_a_value_box_the_grid_types_into`). Each step plays at once, so the player hears it, and the field shows it. The steps are one gesture: Enter, or leaving the field, makes them one undo step, and Escape takes them back to the depth the field opened with, adding no step (navigator, 2026-12-19). Only Escape takes steps back. Any other way of leaving the field (Tab, a press on the canvas or another tab) keeps the last depth the player heard, as one undo step, and drops only text that is no depth, with the reason on the status line. In the Depth field, Enter applies the typed depth and Escape cancels; both put the focus back on the cell, and every other key is the field's. Moving the focus out of the field any other way, by Tab or a press elsewhere, commits what was typed, as Enter does; text that is not a depth commits nothing, the depth stays as it was, and the status line says why. An overlay taking the focus is not leaving: the draft waits. *Why:* Brylie's rule for every value field (the [UI layer](ui-layer.md) decisions row of 2026-11-25, "Tab from an inspector value field": next stop, commits). In a select, the list's keys are a select's ([UI layer](ui-layer.md), section 6, rule 12): Up and Down move the highlight, Enter chooses and applies at once, as one undo step, and Escape closes it, back on the cell. A closed select in a cell leaves the arrows, Home, End, Page Up, Page Down, Space, and type-ahead to the grid. With a screen reader, a row's select is opened and chosen through its own actions, not stepped by a retarget per step ([UI layer](ui-layer.md), the decisions row of 2026-11-27 on the matrix's selects).
- **Filter focus.** The filter is a field of its own, before the grid, and its own Tab stop, so Tab from it moves to the next stop, as from any stop. While it has the focus, every key it uses is its own: Up, Down, Enter, and Delete change no row or cell, and no tile on the canvas. Typing changes the filter and leaves the focus in the field. Escape gives the keys back to the canvas; Tab moves to the next part of the matrix. *Why:* a key pressed while typing a filter must not change a row the player cannot see changing. *Fixed (#871):* a change of filter used to give the arrows to the canvas, which moved the selected tile.
- **Selection.** Selecting a row (a move to another row, or a press on it; not entering the grid) selects the target module on the canvas and shows the assignment's line (as if pinned) without pinning it. Selecting a module on the canvas does not move the selected row.
- **Edits** go through the controller and undo like the inspector's: a depth drag is one step ([Undo](#undo)).
- **Changing a source or target** keeps the assignment's id, place in engine order, depth, polarity, and on/off state. It is one undo step. The new endpoint must exist and may not duplicate another assignment; otherwise the row stays unchanged and the status bar explains why.
- **Rows follow the graph.** A row for a deleted module disappears; undo brings it back in place.
- **Level.** Only the current patch level is listed (below).
- **Redraw.** The panel redraws only when assignments, filters, or the selection change. Live values are not shown here.

The matrix shows the assignments of the current patch level only. Assignments inside a sub-patch are not listed. *Why:* an assignment never crosses a patch level (rule 10), so the ones inside a sub-patch belong to it. Open the sub-patch to see them, as with its cables.

*Why a matrix as well as arcs:* arcs are best for one control, the matrix for the whole patch. It is also the place to check for hidden routing, and the keyboard path for people who do not use a mouse.

### Not planned for M1

- **Modulate mode (select a module, press M, drag controls).** Drag and drop and the inspector already cover the mouse path, and the matrix covers the keyboard path. A mode also changes what every knob drag means, which is risky on stage, where a wrong drag is heard at once. Decided in [#151](https://github.com/brylie/LoomDSP/issues/151). Pinning a source gives most of the benefit without a mode. After trying slice 2, decide whether an arc drag on a knob that the pinned source does not drive yet should create that assignment.

## Rules

1. **Any output can be a source.** LFOs, envelopes, macros, sequencers, MIDI values, and audio oscillators alike. *Why:* "patch anything to anything" (ADR-0007). Audio-rate modulation is a sound, not a mistake.
2. **Modulation works in the control's range.** The engine maps the base value to the control's 0 to 1 range, adds `depth × source` for each assignment, clamps to 0 to 1, and maps back. *Why:* depth 0.1 means "a tenth of the knob" on every parameter. On a logarithmic parameter such as cutoff, that is a musical interval, not a few hertz. The arc on the knob shows the range the engine can reach.
3. **One mapping, shared.** Whether a parameter is linear, logarithmic, or in decibels is part of its `ParamSpec`, not guessed by the app. The inspector, panel controls, and engine all use the same mapping functions in `kudelma-core`. *Why:* if they disagreed, the arc would lie.
4. **Polarity comes from the source's range, unless the user overrides it.** An output is unipolar when its nominal range has `min >= 0`, and bipolar otherwise ([port ranges](port-ranges.md), Tier 1). Envelopes, gates, and phases are unipolar; LFOs, audio, and pitch are bipolar. Only the polarity is used, not the span: a 0 to 5 source is treated like a 0 to 1 source. An assignment can force either, and the engine then remaps the source sample `s` before applying depth:

   | Source declares | Assignment uses | Value used |
   |---|---|---|
   | same as the assignment | (no override) | `s` |
   | bipolar | unipolar | `(s + 1) / 2` |
   | unipolar | bipolar | `2s - 1` |

   The range arc on the knob follows the value used: a unipolar assignment reaches from the base to `base + depth`, a bipolar one from `base - depth` to `base + depth`, and the arc combines them ([Seeing assignments](#seeing-assignments)). Sources are never clamped; only the final parameter value is (rule 5). *Why:* an envelope should push a cutoff up from its base, an LFO should swing around it. A fixed, simple remap keeps the arc honest.
5. **Sum, then clamp.** Several assignments on one parameter add up before the clamp (FR-MOD-03). Whole-number parameters are rounded after the clamp. *Why:* predictable, and the clamp keeps filters stable.
6. **Per sample, only where needed.** A parameter with at least one assignment gets a per-sample buffer. Others stay one value per block. *Why:* modulation must be smooth at audio rate (FR-MOD-03), but most parameters are still most of the time.
7. **Smoothing applies to the base value only.** When a parameter has assignments and its `ParamSpec` sets a smooth time, the engine smooths the base in the control's 0 to 1 position, then adds the modulation unsmoothed (FR-MOD-05). The module reads that buffer and does not smooth it again. A parameter with no assignments keeps the smoothing it already had inside the module, so a knob that is not modulated sounds the same as before. The time lives on `ParamOptions`, set with `ParamSpec::smooth`. Built-in times: the filter cutoff and resonance are 10 ms; Depth and Offset's depth and offset, the constant value, and wavetable `position` ([wavetables](wavetables.md)) are 5 ms. Every other parameter is unsmoothed. *Why:* a sharp envelope or audio-rate source must stay sharp. Smoothing it would change the sound. Keeping the old path for unmodulated knobs means existing patches do not change.
8. **Assignments are graph edges.** The compiler orders the source before the target, and treats a loop through an assignment like any feedback loop: it inserts a one-sample delay where needed (ADR-0002). When a cycle must be broken, it delays the assignment before it delays a cable, so a modulation loop does not slip the audio path. A cycle of cables only still needs a cable delay, so the compiler breaks those first. Then it does not delay an assignment that the cable delay has already taken out of the loop. A module assigned to its own parameter is a self-loop and runs one sample at a time. *Why:* the engine has one way to schedule, and feedback through modulation is a valid patch.
9. **Depth 0 adds nothing.** On a patch where the assignment does not insert a delay on a cable, the output is bit-identical to the same patch without that assignment, as long as the knob is not gliding. While a smoothed knob glides, the engine glides it in the control's 0 to 1 position (rule 7), and the module glides an unmodulated knob in its own units. For most built-in modules both follow the same curve, but rounding can differ in the last bits until the glide ends. A parameter in decibels is the exception: the module glides in linear gain and the engine glides in dB, so they differ during the glide. *Why accepted:* the glide lasts 5 ms, and changing the module's smoother would change the unmodulated sound. When the first assignment on a parameter is added during a glide, the engine starts its glide from the value the module reports through `Module::param_glide`, so the parameter does not step. A module that does not report it steps to the knob's new value. A whole-number parameter reports no glide. The module fades on its own smoother and reads the fill only for the state it wants. A fill started part-way would round to the old state and reverse the fade. *Why:* users set depth to 0 to compare, and expect silence from it. A depth changed to 0 reaches this after the 5 ms ramp ([live patching](live-patching.md), rule 9).
10. **Assignments stay inside their patch level.** Source and target must be in the same patch or sub-patch. To reach inside a sub-patch, expose the parameter (FR-ENCAP-03). *Why:* a sub-patch must work the same wherever it is used.
11. **Assignments are part of the patch.** They are saved, undone, copied with their modules (when both ends are copied), and exported. *Why:* they change the sound.
12. **Inputs and assignments add up, in a fixed order.** Some modules have an input for the same quantity as a parameter, such as the filter's cutoff input for keyboard tracking. The order is:
    1. The engine computes the modulated value: base, plus assignments in the 0 to 1 range, clamped, mapped back, rounded for whole numbers (rules 2 and 5).
    2. The module applies its input to that value, then clamps to the parameter range again.

    A **parameter's jack** is an input that changes a parameter ([ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md)):

    - **It adds, in the unit of the quantity.** A frequency's jack takes pitch, 0.1 per octave, so equal steps are equal intervals: a full-swing LFO, ±1, moves it 10 octaves each way. A time's jack adds seconds, on a straight line, even where the knob turns on a curve. A share's jack adds in shares of 0 to 1: a jack at 0.25 adds 25 points to a percent knob. A dB parameter's jack adds dB. Any other parameter's jack adds in the parameter's own unit.
    - **A jack that does anything other than add has a name of its own,** not the parameter's. The Amplifier's Level jack multiplies by a linear factor; an oscillator's Pitch sets the frequency, and Tune and Octave add to it.
    - **A gate jack on a switch decides over the switch while it is connected,** as Transport's Run does.
    - **Phase, gate, and trigger inputs follow their own rules** ([ADR-0043](../adr/0043-unpatched-means-normalled.md), [ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)), not this one.

    The module's help page states how its inputs apply. *Why:* both are common, and neither should silently replace the other. A fixed order means the same base, cable, and assignments give the same value in every module.

## Parameter mapping

**Status:** Agreed ([#66](https://github.com/brylie/LoomDSP/issues/66)). The decibel mapping is Agreed, M2 ([#99](https://github.com/brylie/LoomDSP/issues/99), 2026-11-01). Amplifier gain and Audio In gain in decibels: Agreed ([#646](https://github.com/brylie/LoomDSP/issues/646), 2026-12-05). Effect outputs in decibels: Agreed (ADR-0076, 2026-12-08). The time mapping: Agreed (module audit A-28, 2026-12-08).

Every parameter maps between its value and its control's position, from 0 to 1. Rules 2 and 3 use this mapping.

| Mapping | Position `t` to value | Use |
|---|---|---|
| Linear (the default) | `min + t × (max - min)` | Most parameters. Whole-number parameters are always linear. |
| Logarithmic | `min × (max / min)^t` | Frequencies and times. Equal steps of the control give equal ratios, so a tenth of a 20 Hz to 20 kHz knob is about one octave anywhere on it. |
| Decibels ([why](../learn/hardware-controls.md)) | 0 at `t = 0`; otherwise the gain of `floor + t × (dB(max) − floor)` dB | Gains and levels. The value stays a linear gain; the control turns and reads in dB, with −∞ at the bottom. `floor` is −60 dB unless the parameter sets another. 0 dB on a 0 to 2 level then sits at about 91% of the travel, and one 7-bit MIDI step is about 0.52 dB. *Why this simple formula:* it is a deliberate choice, though many hardware faders put 0 dB lower, because one straight line is easy to read and to explain. |
| Time ([why](../learn/hardware-controls.md#why-a-short-time-has-a-floor-too)) | 0 at `t = 0`; otherwise `floor × (max / floor)^t` | Times that must reach 0, such as a fade, a glide, or a pre-delay. `floor` is 1 ms: it is the first stop above 0, and the travel jumps from 0 to it. Then each step of the control gives an equal ratio, as on a logarithmic time. On Smoothing, 0 to 0.5 s, the default of 5 ms sits at about 26% of the travel and 10 ms at about 37%. *Why:* on a linear knob the short times a player wants, 1 to 30 ms, get a sliver of the travel, and a logarithmic knob cannot reach 0. |

- **The mapping is part of `ParamSpec`.** A `ParamSpec` with `ParamOptions::DEFAULT` is linear; `.logarithmic()` makes it logarithmic. Nothing is guessed from the unit. *Why:* the module author knows how the parameter should feel. A guess can be wrong, and then the arc lies.
- **`kudelma-core` has the two functions:** `ParamSpec::normalize(value)` gives the position, and `ParamSpec::denormalize(position)` gives the value. The inspector and panel controls use only these. Code that maps every sample, as the engine's modulation does, keeps `ParamSpec::mapper()`: it works out what does not change once, and `denormalize` uses it too, so both give the same bits. A logarithmic mapping is within 1e-6 of its formula for a range of up to 32 octaves (20 Hz to 20 kHz is 10). *Why:* rule 3, and one logarithm for each sample costs more than the rest of the mapping.
- **Every result is valid.** `normalize` clamps the value into range and returns a position from 0 to 1. `denormalize` clamps the position to 0 to 1 and returns the value as `ParamSpec::clamp` gives it: in range, and rounded for whole numbers. NaN in either becomes the default value. *Why:* callers never need to clamp again.
- **The logarithm and the power of 2 are exact.** The logarithmic and time mappings take the span in octaves from `kudelma_dsp::exact::log2` and `2^x` from `kudelma_dsp::exact::exp2_wide`, and the decibel and fader mappings take dB from `decibels::gain_to_db` and the gain from `decibels::db_to_gain`, which use them. `normalize` uses the same logarithms, so a base position is exact too. These are built only from `+`, `-`, `*`, `/`, `floor`, and exponent bits, never from the platform's `exp2`, `log2`, or `log10`. A modulated value is then the same bits on every target, WebAssembly included: IEEE 754 and the WebAssembly specification fix every operation they use, and `mise run same-bits` runs their golden bits under WebAssembly in CI. The power is the `f32` nearest the `f64` power on a dense grid, the logarithm is within a few `f64` ulp of the platform's, and golden bits pin both. Each costs a few nanoseconds more per call than the platform's. Pitch to Hz and back use them too. *Why:* IEEE 754 does not fix `exp2` or the logarithms, so the platform's may differ in its last bit between machines. A chaotic module with a modulated rate grows that difference into a different sound, and hard rule 3 asks for the same output on every machine.
- **The registry refuses impossible mappings:** a logarithmic parameter that is a whole number, or whose minimum is 0 or less. *Why:* there is no logarithm of 0, and whole numbers must step evenly, one value per step.
- **The decibel mapping stores a linear gain** (settled). Patches and modules see the same gain as before; only how the control turns and what it shows change. The value text is in dB ("−6.0 dB", "−∞ dB"), and a typed "-6 dB" sets the gain 0.501 ([typing a value](panel-widgets.md#typing-a-value)). A plain typed number is in dB too, so "0" means 0 dB. "-inf" and "−∞" set 0. A gain below the floor stays exactly as stored or typed and shows its real dB, with the control at the bottom. *Why:* gain modules keep multiplying, saved patches keep their numbers, and `normalize` and `denormalize` stay the one path.
- **The registry refuses impossible decibel mappings:** a minimum other than 0, a maximum of 0 or less, a whole-number parameter, or [control ranges](control-ranges.md) on it.
- **A time below its floor is 0.** `ParamSpec::clamp` snaps a value between 0 and the floor to 0, so 0.0005 s shows "0 ms", plays as 0, and saves as 0. The first stop above 0 is 1 ms, and the floor itself stays the floor. A typed "0.5 ms" sets 0, and modulation below the bottom position gives 0. *Why:* unlike a gain below the decibel floor, which stays as stored, a time between 0 and 1 ms has no place on the knob, and a knob at 0 that reads "0.5 ms" would lie. The snap only compares, so the engine can clamp with it.
- **An assignment's range on a time is a share of the travel**, as on every mapping: a depth of 0.2 from 0 reaches the time at 20% of the travel, not 20% of the maximum. The floor sits at position 0 too, so a base of exactly 1 ms with an assignment at rest plays 0: the assignment works from the base's position, and position 0 is 0. Without an assignment, 1 ms plays as 1 ms.
- **A narrowed range uses the whole travel.** When a sub-patch's surface narrows a time or a decibel parameter ([sub-patches](sub-patches.md#exposing)), position 0 gives the range's low end and the travel above it is logarithmic from the larger of that end and the floor. So 10 to 100 ms runs evenly in ratio from 10 ms, and 0.01 to 0.1 s puts 0.0316 s at the middle. A range whose high end is at or below the floor maps in a straight line. *Why:* starting the curve at the floor would leave the travel below the low end doing nothing.
- **The registry refuses impossible time mappings:** a minimum other than 0, a floor of 0 or less or not below the maximum, a default between 0 and the floor, a whole-number parameter, or [control ranges](control-ranges.md) on it. *Why the default:* it would snap to 0 the first time it is set, so the descriptor would say one thing and the knob another. `range_text` names it: "0, or 1 ms to 1 s, logarithmic".
- **The Mixer's `level1` to `level4` use the decibel mapping:** 0 to 2, shown as −∞ to +6.0 dB. Their default, 1, is 0 dB.
- **Amplifier `gain` and Audio In `gain` use the decibel mapping too.** The Amplifier's is 0 to 2, shown as −∞ to +6.0 dB, and Audio In's is 0 to 4, shown as −∞ to +12.0 dB. Both default to 1, 0 dB, which sits at about 91% of the Amplifier's travel and 83% of Audio In's. Audio In's range stays 0 to 4, for +12 dB of headroom on quiet sources. *Why:* both are fixed level trims, set by ear, like a Mixer level. Depth and Offset's `depth` and the Diffuser's `feedback` stay linear: they go below 0, and Depth and Offset also scales control signals, where equal steps should be equal amounts.
- **Every effect's `output` uses the decibel mapping:** 0 to 3.98, shown as −∞ to +12.0 dB, on Delay, Reverb, Drive, Wave Shaper, and Bit Reducer; 0 to 15.85, shown as −∞ to +24.0 dB, on Dynamics. All default to 1, 0 dB ([saved values](port-and-parameter-text.md#levels-and-saved-values)).
- **Stepped values are choice names.** A whole-number parameter with choice names ([panels](panels.md#choice-names)) already gives named steps, shown as a select list. A module whose steps are numbers, such as filter slopes of 6, 12, 18, and 24 dB, names them and maps the index itself. *Why no new mapping:* an index with names covers every case FR-PANEL-04 asks for, and patches stay stable if the numbers are renamed.
- **Built-in parameters in Hz or seconds are logarithmic:** the filter cutoff and the envelope's attack, decay, and release times. The times that must reach 0 use the time mapping: Selector `fade`, Controller `smoothing`, Random `glide`, Gate Shaper `delay`, and Reverb `pre_delay`, and Start-Reset Hub `delay`. The Envelope's `delay` and `hold` also reach 0, but stay linear with a range switch ([envelope](envelope.md)). The Mixer's levels, Amplifier gain, Audio In gain, and every effect's Output are in decibels. All others are linear.
- **The mapping is not saved in patch files.** Patches store values, not positions. *Why:* changing a parameter's mapping later never changes how a saved patch sounds, unless a modulation assignment or the engine's glide moves that parameter, because those work in position.

### Acceptance criteria: parameter mapping

- [x] `denormalize(normalize(v))` returns `v` (within 1e-4, relative) at the minimum, default, and maximum of linear and logarithmic parameters.
- [x] A logarithmic mapping over up to 32 octaves is within 1e-6 (relative) of `min × (max / min)^t` in double precision, and its ends are exactly the bounds (unit tests, and every built-in logarithmic parameter).
- [x] For cutoff (20 Hz to 20 kHz), position 0.5 is about 632 Hz, and each step of 0.1 multiplies the value by about 2.
- [x] Whole-number parameters round, and step one value at a time across the whole range.
- [x] Out-of-range values, positions, and NaN give valid results.
- [x] The registry refuses a logarithmic whole-number parameter and a logarithmic parameter with a minimum of 0 or less.
- [x] Every built-in parameter in Hz or seconds is logarithmic.
- [x] The inspector uses `normalize` and `denormalize`. The app no longer guesses a mapping.
- [x] Decibels: `denormalize(0)` is 0; `normalize(1.0)` on a 0 to 2 level is the position of 0 dB; `denormalize(normalize(v))` returns `v` within 1e-4 dB for gains above the floor (unit tests).
- [x] The registry refuses a decibel mapping with a minimum above 0, on a whole number, or with control ranges (test).
- [x] The Mixer's levels read "+0.0 dB" at their default and "−∞ dB" at 0 on the tile; the value field and the help page read "0.0 dB" (test).
- [x] Amplifier gain and Audio In gain read "0.0 dB" at a gain of 1 and "−∞ dB" at 0 (`level_trims_read_in_decibels`).
- [x] Time: `denormalize(0)` is 0 and `denormalize(1)` is exactly the maximum; the mapping rises strictly; `denormalize(normalize(v))` returns `v` within 2e-6, relative, from just above the floor to the maximum, for maxima of 0.25, 0.5, 1, 2, and 5 s; 0.0005 s clamps and normalises to 0, and the floor stays the floor (unit tests). *Why 2e-6:* the round trip goes through a logarithm and back in single precision, which costs a few units in the last place.
- [x] A narrowed time range of 0.01 to 0.1 s gives position 0 at 0.01 s and 0.0316 s at the middle; a narrowed decibel range does the same in dB (unit tests).
- [x] The registry refuses a time mapping with a minimum above 0, a floor of 0 or not below the maximum, a default between 0 and the floor, on a whole number, or with control ranges (test).
- [x] Every time that reaches 0 is on the time mapping; Fade's and Smoothing's defaults sit between 10% and 50% of the travel, and 10 ms sits at 20% or more on each of them (`times_that_reach_0_use_the_time_mapping`).

### Out of scope

- Skewed or custom curves.
- The engine's modulation itself ([#19](https://github.com/brylie/LoomDSP/issues/19)). It will use these functions.

## Engine and API

**Status:** Agreed ([#19](https://github.com/brylie/LoomDSP/issues/19)).

- The graph holds a list of assignments: source `OutputRef`, target module and parameter index, depth (-1 to 1), optional polarity override, enabled. Each assignment has a stable id. Several assignments on one parameter are applied in id order. Patch files keep assignments in that order, and loading gives them ids in file order, so a reloaded patch adds them the same way. Float sums depend on order.
- Each output's polarity comes from its nominal `range` on its `PortSpec` ([port ranges](port-ranges.md)): unipolar when `min >= 0`, bipolar otherwise. Gate and phase conventions are 0 to 1. Audio, pitch, and modulation conventions are bipolar. An envelope output and a MIDI velocity output declare 0 to 1. Until port-ranges Tier 1 is built, outputs declare `polarity` directly on `PortSpec`, with the same results. The engine remaps a source sample only when the assignment overrides that declaration (rule 4).
- The compiler gives each modulated parameter a buffer of `max_block` samples, allocated with the schedule. No allocation on the audio thread.
- Before a target module runs, the engine fills its modulated parameter buffers from the base value (smoothed in control space when the parameter has a smooth time) and the source buffers. Inside a feedback loop the fill is one frame; otherwise it is the whole block. A delayed assignment reads the one-sample tap, not the live output.
- Modules read a modulated parameter through `PortIo` as a per-sample slice. A parameter with no assignments stays the value from `set_param`, one per block.
- A module reads a parameter with a fallback to its own value: `io.param(index)` once per call gives a `Param`, and `param.at_or(frame, base)` gives the modulated value at that frame, or `base` when the parameter has no assignment. `Param::map_or` does the same for a value the module keeps in another form, such as a whole number or a pitch. `PortIo::param_at_or(index, frame, base)` is the one-off form. *Why:* the module never handles the slice or an `Option`, so it cannot write a modulated value into a field that `set_param` owns and keep it after the assignment is removed. `Param` does not borrow the `PortIo`, so it works after `PortIo::split`, and reading it costs one branch, the same as matching on the slice by hand. `PortIo::modulated` still gives the raw slice.
- A modulated parameter value is always finite and inside the parameter's range, even when a source outputs NaN or infinity. The engine maps each sum through the parameter's mapper (`ParamSpec::denormalize`), which turns NaN into the parameter's default and clamps infinity. *Why:* cables are never clipped (ADR-0007), so a bad source value would otherwise reach every module's parameter maths. Modules then need to guard only their inputs. `crates/kudelma-core/tests/modulation_non_finite.rs` pins this.
- A module that smooths a continuous parameter reports the value it is gliding through with `Module::param_glide`, or `None` once it has settled. The engine reads it on the audio thread when a schedule swap gives that parameter its first assignment, and starts its own glide there (rule 9). `crates/kudelma-modules/tests/param_glide.rs` checks every module, so the first assignment on a smoothed parameter does not step.
- Adding or removing an assignment recompiles the graph. Changing depth, polarity, or enabled takes effect at the next buffer, like a parameter change, and does not allocate on the audio thread. The old setting blends into the new one over 5 ms while the source keeps playing, so a depth change glides the depth exactly, and off and on fade the live modulation out and in ([live patching](live-patching.md), rule 9). A whole-number or choice parameter switches. *How:* each setting is a straight-line map of the source sample, `depth · remap(x) = g·x + h`. After a batch of commands, the engine starts a ramp in every fill the assignment feeds, from the map that was playing (or from where a running blend is) to the new setting. Each ramp uses a slot the compiler prepared, so the audio thread allocates nothing. A batch that ends on the setting already playing starts no ramp. Undo and redo of a setting, which reach the engine as a schedule swap, blend the same way. The design and its edge cases are in [live patching, How rule 9 handles assignment changes](live-patching.md#how-rule-9-handles-assignment-changes-and-phase-cable-changes-agreed-on-the-plan-for-762-2026-11-15).
- Deleting a module removes the assignments it is part of.
- Patch format (RON), using the same `(module id, port or parameter name)` pairs as cables. Old files omit `modulation` and still load. `polarity` is omitted when the assignment follows the source. `enabled: false` is written only when the assignment is off. The format stays at version 1. *Why:* Kudelma is a pre-release alpha, so no released build needs to refuse the new field. The cost: an older build loads a modulated patch without its assignments and plays it unmodulated. If that build then saves the file, the assignments are gone for good, because it writes only the fields it knows. Open modulated patches only in builds that support modulation. Bump the version for format changes once Kudelma has a release.

```ron
modulation: [
    (source: (1, "out"), target: (2, "cutoff"), depth: 0.25),
    (source: (3, "out"), target: (2, "cutoff"), depth: 0.4, polarity: Unipolar),
]
```

## Example: a macro

A **Macro** module (FR-LIB-12) has one knob on its panel and one output equal to that knob. Assign its output to cutoff, resonance, and drive with different depths. One knob now opens the whole sound, and it can go on the front panel.

## M1 slice

### Acceptance criteria: engine

**Status:** Agreed ([#19](https://github.com/brylie/LoomDSP/issues/19)).

- [x] A constant source of 1.0 with depth 0.5 on a linear parameter with base 0 gives the middle of the range.
- [x] Depth 0.1 on cutoff (20 Hz to 20 kHz, logarithmic) moves it by a tenth of the knob, about one octave.
- [x] Two assignments sum before the clamp. The result never leaves the parameter range. Whole-number parameters stay whole.
- [x] Depth 0 output is bit-identical to no assignment, on a patch where the assignment does not delay a cable.
- [x] Output is the same at any block size, with assignments present.
- [x] Adding and removing assignments during playback allocates nothing on the audio thread (`no_alloc` test).
- [x] A loop through an assignment gets a one-sample delay and plays.
- [x] Assignments survive save and load. A patch saved before modulation still loads.
- [x] Deleting a source or target module removes its assignments.
- [x] Turning an assignment off or on, or changing its depth or polarity, blends the old setting into the new one over 5 ms while a moving source keeps playing, with no allocation on the audio thread (test; live-patching rule 9, [#762](https://github.com/brylie/LoomDSP/issues/762)). (`kudelma-modules/tests/cable_fade.rs`, `turning_an_assignment_off_and_on_and_changing_it_blends_the_setting` and `a_depth_drag_glides_through_the_exact_sequence_of_blends`; `no_alloc.rs`, `assignment_changes_never_allocate`.)

### Acceptance criteria: slice 1

**Status:** Agreed. [#70](https://github.com/brylie/LoomDSP/issues/70), and [#20](https://github.com/brylie/LoomDSP/issues/20) for the arc and dot criteria.

- [x] Dragging an output onto a tile control creates an assignment that follows the source's polarity, with depth 0.25 on a continuous parameter. Dropping on an input port still makes a cable.
- [x] A drop on a toggle gives depth 1, and on a select list with 3 options depth 0.5. With the toggle off, a unipolar source at 1 turns it on (test).
- [x] Dropping the same output on the same parameter again adds nothing, and the status bar says why.
- [x] **Add modulation…** in the inspector creates the same assignment as a drop. Its source list holds only outputs at the tile's patch level, and outputs that already drive the chosen parameter are greyed out (`inspector::chooser` tests).
- [x] The inspector lists each parameter's assignments in engine order. Depth, polarity, and on/off can be changed there, and the remove button removes the assignment.
- [x] A modulated tile knob shows one range arc. For a given base and set of assignments, the arc's ends match the table in [Seeing assignments](#seeing-assignments) (unit test on the arc geometry), including the clamp at 0 and 1, leaving out disabled assignments, and rounding the ends of a whole-number parameter (0 to 10, base 5, unipolar depth 0.25 ends at position 0.8).
- [x] A modulated toggle or select list shows the modulation dot.
- [x] A knob with enabled assignments whose arc has zero length (depth 0, a whole-number knob from 0 to 10 at base 5 with depth 0.04, or a unipolar assignment at the maximum) shows the filled dot, not the ring, and no arc.
- [x] With every assignment on a control turned off, the control shows the hollow ring and no arc.
- [x] Selecting a source module lists, under **Drives**, every assignment its outputs drive, with target and depth, dimming those that are off. Clicking a line selects the target module.
- [x] An output that drives assignments shows their number, counting those that are off. The number updates when an assignment is added or removed, or a module is deleted.
- [x] With another tile within one grid unit of a badge's usual place, the badge sits inside its own tile and covers none of the other tile's ports. Moved apart, it goes back outside (test, [#249](https://github.com/brylie/LoomDSP/issues/249)).
- [x] Changing depth, polarity, or on/off does not rebuild tiles, ports, or cables on the GPU (ADR-0010). Adding or removing an assignment may.
- [x] Save, then load: the same assignments appear in the inspector, in the same order.

### Acceptance criteria: slice 2

<a id="acceptance-criteria-slices-2-and-3"></a>

**Status:** Agreed ([#151](https://github.com/brylie/LoomDSP/issues/151)). Checked in [#172](https://github.com/brylie/LoomDSP/issues/172): engine tests in `kudelma-modules/tests/modulation.rs`, canvas tests in `kudelma-canvas/src/widget/tests.rs` and `controls/tests.rs`, app tests in `kudelma-app/src/tests.rs` and `scene/tests.rs`.

- [x] Modulated knobs show the live value: the last frame of the block, before module inputs.
- [x] Publishing and reading live values does not allocate or wait on the audio thread (`tests/no_alloc.rs`).
- [x] A patch with more modulated parameters than table cells sounds the same, shows no dot on the extra knobs, and reports one warning.
- [x] After a recompile moves a cell to another parameter, the old knob never shows the new parameter's value.
- [x] Hovering an output port, its badge, or a modulated control draws the lines. Clicking the badge pins them until it is clicked again, another badge is clicked, or Escape is pressed.
- [x] Hovering or pinning a source outlines each target tile once and the source tile twice (a double ring). Hovering a modulated control does the same for its sources and its own tile. Selecting a module draws its lines and outlines nothing (canvas test, [#407](https://github.com/brylie/LoomDSP/issues/407)).
- [x] Dragging the arc changes the pinned source's assignment, then the selected module's, then the only enabled one. With several and none in focus, it changes nothing and the status bar says why.
- [x] An arc drag works on a knob whose arc has zero length.
- [x] One arc drag is one undo step.

### Acceptance criteria: inspector drop

**Status:** Agreed and built. [#188](https://github.com/brylie/LoomDSP/issues/188).

- [x] Dropping an output on a continuous parameter row makes an assignment with depth 0.25 that follows the source's polarity (test).
- [x] Dropping on a toggle parameter row gives depth 1 (test).
- [x] Dropping the same output on the same row again adds nothing, and the status bar says why (test).
- [x] Rows of parameters that a tile drop refuses do not highlight and ignore a drop (test).
- [x] Only the row under the pointer is highlighted during the drag (test and manual visual check).
- [x] The dragged cable looks the same over the canvas and over the inspector, and nothing is rebuilt on the GPU every frame when nothing is dragged (manual visual check and frame meter).
- [x] Escape and window focus loss cancel a cable drag and an assignment drag, and make nothing (test).
- [x] A release over empty canvas or outside the window makes nothing (test; manual check outside the window on macOS, Windows, and Linux remains).
- [x] In MIDI learn mode, a drop on a tile control or a row makes no assignment (test).
- [x] The drop is one undo step (test).

### Acceptance criteria: slice 3

**Status:** Agreed and built. [#71](https://github.com/brylie/LoomDSP/issues/71).

- [x] The matrix lists every assignment in the current patch level, and every cell can be edited by keyboard (a test drives it with keys alone).
- [x] Sorting by each column, the text filter, and **Selected module only** show the right rows and change no assignment (test).
- [x] Every cell of every card, including a 24-character source, shows inside the 280 px column, and moving between cells never scrolls sideways (test, [#456](https://github.com/brylie/LoomDSP/issues/456)).
- [x] The snapshot reports the open tab, and the open tab differs from the other by its border as well as its colour (test and [visual system](visual-system.md)).
- [x] **Add** makes an assignment with the default depth; a duplicate adds nothing and the status bar says so (test).
- [x] Editing on, depth, or polarity, and removing a row, are undo steps like the inspector's; undo restores a removed row in place (test).
- [x] Selecting a row selects its target module and shows its line without pinning (test).
- [ ] Assignments inside a sub-patch are not listed (test).
- [x] With the matrix open and nothing changing, the app draws no frames (manual check, `--measure-idle --no-audio --no-midi`: 0 fps after opening commands; repeated for #434 with the frame count unchanged at 21 for the last five reports).

The nested sub-patch test is deferred until sub-patch navigation exists. The matrix reads only the current graph.

### Acceptance criteria: undo

**Status:** Agreed. The third was tested when [#12](https://github.com/brylie/LoomDSP/issues/12) was built, in `kudelma-app/src/undo/tests.rs`. The first two are tested since [#70](https://github.com/brylie/LoomDSP/issues/70), in `kudelma-app/src/tests.rs`: `a_drop_assigns_once_and_is_one_undo_step` and `inspector_rows_edit_and_remove_assignments`.

- [x] Undo removes an assignment that was just made. Redo brings it back.
- [x] One depth drag is one undo step.
- [x] Undo restores the assignments removed by deleting a module, in their old order, and the output is bit-identical to before the delete.

### Out of scope for M1

- Modulating an assignment's depth (FR-MOD-02, M3).
- Per-voice modulation (with polyphony, M2).
- Response curves on assignments (for example exponential depth).
- Assignments across sub-patch boundaries. Not planned: expose the parameter instead.
- MIDI learn. It maps a controller to a base value, a separate feature ([MIDI learn](midi-learn.md), [#24](https://github.com/brylie/LoomDSP/issues/24)).

## Open points

- Should an assignment be able to target another assignment's depth directly, or through a "depth" parameter on a gain module? Not needed for M1. Decide with FR-MOD-02 (M3).
- Try the default depth of 0.25 with users once slice 1 is built.
