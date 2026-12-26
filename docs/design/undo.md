# Undo and Redo Specification

How a user takes back and replays edits on the canvas, the inspector, and the panels, so that experiments are cheap.

- **Kind:** living specification.
- **Status:** Implemented
- **Decision behind it:** none of its own yet. Builds on [ADR-0001](../adr/0001-lock-free-control-audio-boundary.md) (all edits go through `Controller`). A short ADR is needed only if the `kudelma-core` change under [Engine support](#engine-support) turns out larger than a few small methods (see [Open points](#open-points)).
- **Use case and requirements:** FR-CANVAS-04. Related: FR-LIB-19 (module data is covered by undo).
- **Background:** none.
- **Prior art:** every editor has undo. The only conventions we use are the common shortcuts and "one drag is one step".
- **Issues:** [#12](https://github.com/brylie/LoomDSP/issues/12). Rules this spec collects from elsewhere: [modulation undo](modulation.md#undo), [MIDI learn](midi-learn.md) (out of scope list), [removing an item](panels.md#removing-an-item).
- **Code:** `crates/kudelma-app/src/undo.rs` (snapshots, steps, history; tests in `undo/tests.rs`), `undo/audio.rs` (the audio a step holds, and its limit; tests in `audio_data/tests/undo.rs`), `edits.rs` (the edit and gesture being recorded, and recording off after a failed commit; tests in `edits/tests.rs`), and the edit wiring in `editing.rs`. `Controller::restore_assignment` and `Controller::free_module_slots` in `kudelma-core`. `CanvasEvent::GestureStart` and `GestureEnd` in `kudelma-canvas`.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

> I drag a cable into the wrong input, delete three modules by mistake, and turn the cutoff knob too far. I press undo three times and the patch is as it was. I press redo and my last change comes back. A long knob drag is one step, not fifty.

## Terms

| Term | Meaning |
|---|---|
| **Edit** | One change to the patch that the user makes: add a module, turn a knob, and so on. |
| **Step** | One entry in the history. Undo takes back one step; redo replays one step. A step can hold several changes that the user sees as one action. |
| **Gesture** | A user action that sends many events and ends at a known moment: a knob drag, a depth drag, a module move drag, a held arrow key. One gesture is one step. |
| **History** | The list of steps, with a position. Steps before the position can be undone; steps after it can be redone. |

## Behaviour

### Commands

| Action | Result |
|---|---|
| **Ctrl+Z** (**Cmd+Z** on macOS) | Undo the last step. |
| **Ctrl+Shift+Z** (**Cmd+Shift+Z**), or **Ctrl+Y** on Windows and Linux | Redo the step that was undone last. |
| **Undo** and **Redo** buttons in the toolbar, as icons | The same. A button is disabled when there is nothing to do, and its hover text says why. Otherwise its name and its hover text name the step, "Undo Add Mixer" (see [Step names](#step-names)). |
| Make any new edit after undoing | The steps that could be redone are dropped. |
| Press Undo or Redo during an Authors edit, an inspector slider or value box edit, or a released arrow group | The edit becomes a step before the command runs. |
| Press Undo or Redo with a text still typed in a field of a panel's label, frame, or widget | The text becomes a step first, so Undo takes it back alone, and stays on its level. Its hover text names it ("Undo: edit label", or "Undo: change range of Cutoff"). A text that is refused goes, with its reason, and no step is undone or redone ([panels](panels.md#edit)). |
| Press Undo or Redo during a drag or while holding an arrow key | The gesture must finish before the command can run. A drag or a held arrow in the Panel pane's Edit is finished by the command itself ([panels](panels.md#moving-and-resizing)). |
| Open a patch, or start a new one | The history is cleared. |

The shortcuts work anywhere in the window, except while a text field or text box has keyboard focus: then they undo and redo the typing inside that field, which keeps its own steps, and never reach the patch ([UI layer](ui-layer.md), section 8, rule 3; `kudelma-ui`'s `field.rs`). *Why:* undoing a canvas edit behind the field would surprise the user. *Why not only when the canvas has focus:* the user expects undo to work wherever they last clicked, and the patch is one document whichever panel shows it.

### After an undo or redo

- **Selection.** The modules the step touched and that still exist become the selection. A module that the step removed leaves the selection. A step that touches no module directly (a cable, a mapping) keeps the selection as it was. *Why:* the user sees at once what changed, and the inspector follows it.
- **View.** Pan and zoom do not change. The one exception: a step made on another level of a nested patch shows that level first, with its own camera ([sub-patches](sub-patches.md#undo-across-levels)). *Why:* moving the view on every undo is disorienting, and the selection already shows what changed; but the player must see the level a step changed.
- **Status bar.** It names the step, for example **Undo: delete 3 modules**. Undo and Redo say what they did, and a screen reader hears it. *Why:* what a player's command changed is a status message they wait for (WCAG 2.2, SC 4.1.3).

### Step names

A step is named by a verb and what it acted on, in the same words the user sees on screen. The name is shown in the toolbar hover text and the status bar.

| Step | Name |
|---|---|
| Add a module | **add Filter** |
| Delete modules | **delete Filter**, or **delete 3 modules** |
| Move modules | **move Filter**, or **move 2 modules** |
| Connect, disconnect | **connect cable**, **remove cable** |
| Change a parameter | **change Filter Cutoff** |
| Assignment add, remove, change | **add modulation**, **remove modulation**, **change modulation depth** |
| MIDI mapping | **learn CC 74**, **remove MIDI mapping**, **move MIDI mapping**, **change MIDI mapping** |
| Cut, paste, duplicate | **cut Filter**, **paste 3 modules**, **duplicate Filter** ([copy, paste, and duplicate](clipboard.md)) |
| Load audio into a slot of a module | **load audio file into Wavetable** ([module data](module-data.md#loading-audio-into-a-slot)) |
| Choose a wavetable, or its frame length | **change table of Wavetable**, **change frame length of Wavetable** ([wavetables](wavetables.md#in-the-inspector)) |
| Change a curve, a pattern, or notes of a module | **change Envelope Shape**, with the slot's label ([module data](module-data.md#undo)) |
| Paste a slot | **paste Filter** for a slot named Filter |
| Edit a sub-patch's authors | **edit sub-patch authors** |
| Expose, or a widget's rows, in the [panel editor](panels.md#edit) | **expose Cutoff**, **rename Cutoff**, **change range of Cutoff**, **change caption of Cutoff**, **change controller slot of Cutoff**, **show Cutoff as fader** |
| Make or dissolve a sub-patch | **make sub-patch**, **dissolve Voice** ([sub-patches](sub-patches.md)) |
| Move a sub-patch or port tile | **move Voice**, **move 2 tiles** |

The exact wording can change while building. Each step must have a name.

### What is undoable

| Edit | One step is |
|---|---|
| Add a module | The add. Undo removes the module. |
| Delete modules | The whole delete, however many modules are selected. It includes the cables, modulation assignments, and MIDI mappings that went with them. |
| Move modules | One drag, for all selected modules together, with its landing on a [free place](free-places.md#dragging). A drag that ends where it started is not a step, and neither is one that Escape puts back. |
| Connect | The cable. If it replaced a cable into the same input, undo brings the old cable back. |
| Disconnect | The removed cable. |
| One drag that removes a cable and adds another (moving a cable end to another input) | Both changes, as one step. |
| Change a parameter by a knob, slider, list, or other control, on a tile or in the inspector | One gesture. A single click or key press on a control is a gesture of its own. Holding an arrow key so that it repeats, and further arrow presses within 500 ms of the release, are one gesture. A gesture that ends at its starting value is not a step. A tile that grew from it and [made room](free-places.md#a-tile-that-grows) is part of the step. |
| Double-click a control to reset it to its default | The reset, as one step. |
| Pick a parameter's control range in the inspector ([control ranges](control-ranges.md)) | The new range, and the value it clamped, together. |
| Pick a choice name in the inspector ([choice names](panels.md#choice-names)) | The pick, as one step. |
| Expose or unexpose an item ([sub-patches](sub-patches.md#exposing)) | The expose, with the widget it adds to the panel; or the unexpose, with its re-exposures, its widgets, and the assignments that went with it. |
| Rename an exposed item ([panels](panels.md#edit)) | The rename, with every surface outside that follows. |
| Change its range | The range, the value it moved, a control range it selected, and an outer range it cleared. |
| Change its caption, its widget, or its controller slot | The change, with a slot that moved from another widget. |
| Add or remove a modulation assignment | The add or the remove. |
| Change an assignment's depth, polarity, or on/off | One gesture, like a parameter change. |
| Map a MIDI control by learning | The new mapping, **and** the parameter value the control change set, together. If the mapping replaced another mapping on the same parameter or the same control, undo brings the old one back. |
| Move a mapping to another parameter | The move. |
| Remove a MIDI mapping (the small × button) | The removal. |
| Change a mapping's mode, range, invert, or encoding | The change. Switching to Relative resets range and invert in the same step. Undo and redo keep a mapping's options wherever a step brings the mapping back. |
| "Add scope" on a cable | The new scope module and its cable together. |
| Cut, paste, or duplicate | The whole group: its modules, cables, and assignments ([copy, paste, and duplicate](clipboard.md)). Copy is not a step. |
| Make or dissolve a sub-patch | The whole collapse or dissolve: the tile, its ports, where they stand, and the records of the cables through them ([sub-patches](sub-patches.md)). The graph does not change, so the step holds the hierarchy before and after. |
| Paste a slot | The copied slot, its part, and their saved state, together ([copy, paste, and duplicate](clipboard.md)). |
| Edit a sub-patch's authors | One step for the changes typed before the Authors box loses focus, the selection changes, or Undo or Save is requested. |
| A button press whose saved value is toggle | The toggle. |
| Load an audio file | The load, in every stack copy of the module together. It is recorded when the audio arrives. Undo brings the earlier audio back. |

### What is not undoable

| Not in history | Why |
|---|---|
| Selection, pan, zoom, and which tile is open in the inspector | View state. It does not change the sound. |
| Probes and scopes the UI attaches for display | View state, not part of the patch. |
| A momentary button hold | A performance action, not an edit. Its value is never saved. |
| Transport: tempo, time signature, start and stop, position | Performance controls that the user changes while playing. Tempo and time signature are saved in the patch, but in the first version they stay out of the history. *Why:* the user changes them to play, often while the transport runs, and undoing a knob turn should never jump the tempo back. Revisit if users expect them in the history. |
| Parameter changes that come from a hardware MIDI control | The hardware control is its own undo: move it back. Undo cannot move a physical knob, so taking back a fader move would leave the sound and the fader apart, and the next touch would jump. It would also bury the user's own edits and drop their redo steps. See [Mapped parameters](#mapped-parameters). Pickup (FR-MIDI-09) removes the jump but not the rest of the reason, so hardware moves stay out of undo. |
| Saving | Writes the file; the patch does not change. |
| Audio that arrives after a patch was opened, and audio converted for another sample rate | The patch is the same. |
| Audio a module records | A performance action, like playing a note ([module data](module-data.md#undo)). |
| Root Patch info: authors, credits, tags, and licence ([patch metadata](patch-metadata.md#patch-info)) | Typed text and small picks that are easy to redo by hand. The edit marks the patch unsaved and is saved with it. While the authors box, a credit's field, or the tag field has focus, the undo shortcuts undo and redo the typing in that field, and never reach the patch's history (see above). Revisit if users expect patch info in the history. |
| Learn mode on or off, and arming a parameter | A mode, not an edit. Undo while a parameter is armed disarms it first, then undoes. |

### Mapped parameters

A parameter with a MIDI mapping can change both from the screen and from the hardware.

- A screen edit on it is a step like any other. The step stores the value at the gesture start and at the gesture end.
- Undo sets the stored start value, and redo the stored end value, even if the hardware moved the parameter since. The hardware takes over again at its next move. On an Absolute mapping the value can jump, as after any screen edit on a mapped parameter ([MIDI learn](midi-learn.md#playing)). A Pickup mapping waits to catch it, and a Relative one steps from the restored value. *Why:* undo must give a known result. Skipping the step, or keeping the hardware value, would make undo depend on a fader the user may not remember touching.
- Hardware moves never become steps, and they never drop the redo steps.

### Gestures

The canvas reports one `SetControl` per pointer move, and one `Move` per pointer move during a module drag, so the app cannot tell where a drag starts or ends. Two new canvas events mark it: a **gesture start** and a **gesture end**. They carry no target. The app compares the patch at the start and at the end, so the step holds whatever changed in between, and the name comes from that change. *Why:* one rule covers every gesture, including a cable pulled out of one input and dropped on another. Gestures start at pointer down on a knob, a tile, or a port, and end at pointer up.

An inspector slider sends no start, and letting go of it sends a slider-release message. The slider's first change opens the gesture. Arrow keys on a hovered slider change it without any release, so the next edit, or an undo or redo, closes a gesture that began on a slider. *Why:* the slider widget gives no other signal, and a gesture left open would block undo.

A control that changes without a drag (a click on a toggle, a pick in a select list, a double-click reset) sends a start and an end around its single change. A press on a step grid's cell is a step of its own that the app keeps open after a click for the double-click window (400 ms): a second press on the same cell inside it resets the cell in the same step, so a double-click is one step, though the flip and the reset are both heard. A press anywhere else, another edit, Undo, or Redo ends the step first. A step grid's step also stays open while its pattern waits for room in the audio engine's queue, until the pattern is sent or given up ([step grid](panel-widgets.md#step-grid)). While the engine is busy, a chord edit joins the edit waiting on the same grid, and undo takes both back: a Delete and then a pick in a chord list, made while the first waits, are one step ([Chord, the chord picker](p2-modules.md#the-chord-picker)). With room in the queue they are two steps, as always. While the pointer is still down, Undo and Redo are disabled, as during a knob's drag; once it is up, Undo ends the step and takes it back. An arrow key groups differently, because a quick tap, tap should be one edit. The first step opens a group. Repeats while the key is held, and presses within 500 ms of the release, join it. The group closes 500 ms after the last release. It closes sooner if the pointer presses on the canvas, keys leave the canvas, or the window loses focus. After the release, it also closes sooner if another key is pressed (a modifier such as Shift alone does not count, since it may come before the next arrow), the inspector edits, or Undo or Redo runs. While the key is still held, those leave the group open, and Undo and Redo are disabled: the held key may step again, and a step cannot be undone halfway. *Why:* holding a key for a second would otherwise make dozens of steps and push the user's real edits out of the history.

The app owns the arrow group and the step it makes (`ArrowGroup` in `crates/kudelma-app/src/edits.rs`). The canvas only reports what it sees: each arrow step, each arrow key-up, an arrow press while the group is released, and the things that end it. It reads the group back through its view (`EditGroupView`), to wake at the deadline and to know when a key or press matters. The view says only that an edit group is open and when it ends, so the app can show it another group that waits the same way, as it does for a screen reader's edits ([UI layer spec](ui-layer.md), section 7, rule 6). The group lives with the patch, so a new patch starts with none, and toolbar Undo works while a group is released.

If a gesture is cut off (the pointer is released outside the window, the window loses focus, the patch is closed), the end is still sent. The existing rule for button holds ending applies here too.

### History limit

The history keeps the last **200 steps**. When a new step would make it longer, the oldest step is dropped. A step stores only what it needs to reverse and replay itself (ids, old and new values, a removed module's parameters), so 200 small steps cost little memory. The limit is a constant in the code.

### Memory

A step that loads audio, or deletes, adds, or swaps a module with audio, holds that audio. It shares the memory with the patch, and holds the audio as it was loaded, [not as it is converted](module-data.md#another-sample-rate).

- **The history may hold 256 MB of audio that neither the patch nor the last copy holds.** Undo and redo steps count together. Each block of memory counts once, however many steps and modules hold it, and so do encoded bytes that no file has. *Why not by step:* 30 steps that hold one loop cost no more than one.
- **What goes first.** Past the limit, the audio whose last step is the oldest is dropped, from every step that holds it. The newest step with audio keeps it, whatever its size. *Why:* the player can always take back the load they just made.
- **Audio that a file holds is not lost.** The step keeps the file's name and each slot's slice points, and the audio loads again when the step needs it. A save leaves the file in place while the history names it or holds its audio. When the file is gone by then, the module keeps the name and says `Missing audio`.
- **Audio that no file holds is lost,** and the app says so at once, in the status bar: `Undo memory is full: "load audio file into Wavetable" can no longer be undone`. When the step would bring a module back: `Undo memory is full: undoing "delete Wavetable" will not bring back its audio`. Redo steps say `redone` and `redoing`. When the step is the next one, the hover text of Undo or Redo ends with the same words.
- **Going over a step that lost audio** leaves the audio in that slot as it is, or gives a module that comes back no audio. Everything else in the step is undone, and the status bar says the words again. The patch then counts as changed, whatever its place in the history. *Why:* it is not the patch that was saved.

### Audio that does not fit

A step can leave more audio than a [patch may hold](module-data.md#limits), and more than it holds now, when other audio took the room since. Then Undo and Redo bring back everything but the audio that does not fit.

- **What comes back.** The audio that the step brings back is taken in order: the modules that are there, then the ones that return, each by their number, and last the parts that slots hold. Audio that does not fit is left out, and later audio that fits still comes back. Audio that several places share comes back to all of them or to none. *Why none:* the step has one sound, and which of two modules should play it is the player's choice.
- **Audio that does not fit is left out, also when a file holds it, and the app says so:** `Undo: delete Wavetable, without its audio (the patch would hold more than 10 MB of audio)`, or `without some of its audio` when the rest comes back. It names the limit that the first such audio did not fit. It says so also when the step waits for room in the command queue. A module or held part that returns has no audio, and one that is there keeps what it has.
- *Why also when a file holds it:* a name counts as audio, so a patch with it could be saved and not opened. A step that only names files, as their audio was dropped for [memory](#memory), is refused when it would go past a hard limit: `Cannot undo delete Wavetable: ...`.
- **Audio that has no room only once it is converted** comes back, and is [silent at this rate](module-data.md#another-sample-rate).
- **The patch counts as changed** after a step that left out audio, whatever its place in the history. From then on, until the history is cleared, undo and redo do not lead back to a saved patch. *Why:* one place in the history can then stand for a patch with the audio and for one without it, and the app must not say "saved" of the one that the file does not have.
- **The file of audio that was left out stays** while a step holds the audio or names the file, or the [last copy](clipboard.md#audio) holds it, also when the patch is saved. A redo step goes with a new edit, and an undo step past 200 of them. The first save after that deletes the file. With another patch, or when the app quits, the history goes too, and the file stays in the folder: when the patch is opened again, it does not use the file, so [clean-up](module-data.md#saving) leaves it alone. So the folder can hold audio that the player took out of the patch. The player can delete such a file. *Why:* redo and undo, or a load after memory dropped the audio, need the file.
- **The step keeps the audio,** within the [memory limit](#memory), and undo or redo over it brings back what fits then. That helps when room comes without an edit, as from a lower sample rate. A new edit drops the redo steps, and the audio that only they hold with them. A save does not write it, and it is gone when the app quits. *Why keep it:* it costs nothing beyond what undo may hold, and dropping it at once would lose it also where room does come.

## Rules

1. **One user action, one step.** What the user sees as one action is one step, even when it changes several things in the engine. *Why:* undo must match the user's picture of what they did, not our internal commands.
2. **A drag is one step.** Gestures are bracketed by start and end events and joined into one step. *Why:* a knob drag makes dozens of values; undoing them one by one is unusable.
3. **A gesture that ends where it began is not a step.** *Why:* a click that does not change a value should not take an undo press.
4. **Undo restores the patch, not the sound's history.** Parameters, cables, positions, assignments, and mappings come back exactly. Internal module state (delay lines, oscillator phase, envelope stage) does not, and a module that is removed and restored starts from its reset state. A module's data comes back exactly, unless its audio was dropped for [memory](#memory) or [does not fit](#audio-that-does-not-fit). *Why:* the engine state is not part of the patch, and saving it would break the real-time rules.
5. **Ids come back.** A restored module or assignment gets its old id. Ids are never given out twice in a session, so the old id is always free. A restored MIDI mapping may get a new id, because mapping ids do not change the sound and no step refers to them. *Why:* other steps in the history refer to module and assignment ids, and assignments on one parameter are summed in id order, which decides the last bits of the output ([modulation undo](modulation.md#undo)).
6. **Deleting then undoing gives a bit-identical result.** Same patch, same input, same output, at any block size, unless audio was dropped for [memory](#memory) or [does not fit](#audio-that-does-not-fit). *Why:* determinism is a hard rule; undo is no exception.
7. **Undo and redo are edits on the controller, never on the audio thread.** They call the same `Controller` methods an edit calls and then commit. They keep the real-time rules. *Why:* ADR-0001.
8. **One commit per step.** A step that changes several things is applied, then committed once, so the engine swaps one schedule. *Why:* the user hears one change, not a set of partial ones.
9. **Redo is dropped by a new edit.** The history is a line, not a tree. *Why:* a tree is hard to show and rarely needed.
10. **Undo never fails silently.** Before a step is applied, the app checks what it can: the module kinds are in the registry, there are enough free module slots, and the command queue has room for every value and all the audio that the step changes, in each stack copy too. With no room in the queue, the status bar says `Cannot undo load audio file into Wavetable: the audio engine is still busy with earlier edits. Try again`, and nothing is tried again by itself. A step that would leave more audio than a patch may hold, even without the audio it brings back, is refused too. A removed module's slot is free only after the next schedule swap, so the check counts the slots in use, not only the modules in the graph. If the check fails, nothing is applied, the step stays in the history, and the status bar says why. A step can also be refused by the room measure taken after the sync, before the commit; it is then taken back, and the history is kept ([sub-patches, Empty-slot swaps inside a stack](sub-patches.md#empty-slot-swaps-inside-a-stack-agreed-on-the-plan-for-762-2026-11-15), Undo and redo). If a `Controller` call still fails while the step is applied (for example the command queue is full), the history is cleared and the status bar says why. *Why:* a half-applied step that stays in the history would make every later undo wrong. A commit staged behind a full queue leaves the step in history and retries after the engine drains commands ([live patching](live-patching.md), rule 10). Undo and redo wait for a staged edit to reach the engine before taking another step. An undo or redo that stages its own commit records the side it applied. A commit error that cannot retry clears the history. A later successful commit clears the graph error, and the loss of history stays visible until dismissed ([visual system, Status messages](visual-system.md#status-messages)).
11. **Hardware controls are not history.** Parameter values set by MIDI mappings never become steps ([Mapped parameters](#mapped-parameters)). *Why:* the hardware control is its own undo, undo cannot move it back, and a performer must not lose their last real edit to a fader wiggle.

## How it works

The app keeps the patch (modules with parameters and positions, cables, assignments, MIDI mappings) as a snapshot when an edit or gesture starts, and again when it ends. The difference is the step: only what changed, as (before, after) pairs. Undo applies the before side, redo the after side, through the same `Controller` methods an edit uses, and commits once.

*Why compare states and not log inverse commands:* one action can touch many things, and a difference holds all of them with nothing to keep in step with the controller. A change on a mapped parameter counts only if the app set it, which is how hardware moves stay out of steps.

## Engine support

Almost everything is already possible with the current `Controller`: `add_module_with_id` puts a module back with its old id, `connect` and `disconnect` return the cable they replaced or removed, and `map_midi`, `learn_midi`, and `unmap_midi` return the mappings they replaced.

`remove_module` returns nothing, and it drops the module's cables, assignments, and mappings with it. The app reads all of these from the graph before it removes the module, and stores them in the step together with the module's kind, parameter values, and position. No new method is needed for that.

What was missing, and is now built:

- **Restore an assignment with its old id.** `Controller::add_assignment` always takes the next id. `Controller::restore_assignment` takes the id and the whole assignment, including polarity and on/off (rule 5). Built.
- **Free module slots.** The check in rule 10 uses `Controller::free_module_slots`. Built.
- Learning needed no further change: undo sets the stored value with `set_params`.

The edit log itself lives in `kudelma-app` and knows nothing about the audio thread.

## Acceptance criteria

- [x] Undo removes a module that was just added. Redo adds it back with the same id and position.
- [x] Undo of a delete brings back the modules, their parameter values, their positions, their cables, their assignments, and their MIDI mappings, in one step. The restored modules are selected.
- [x] After undoing the delete of a module with assignments, an offline render of the patch is bit-identical to a render before the delete, at block sizes 1, 77, and 512.
- [x] Undoing a delete right after it, with the patch at the module limit, either works or changes nothing and says why in the status bar.
- [x] Undo of a connect that replaced a cable brings the old cable back.
- [x] A knob drag of many values is one step; undo returns the value from before the drag, redo returns the value at the end.
- [ ] A depth drag is one step.
- [x] A click that does not change a value adds no step.
- [x] A double-click reset is one step. On a step grid's cell, through the window's own pointer events (`grid_edits/tests.rs`: `the_window_s_double_click_is_one_step`, `a_double_click_is_one_step`).
- [x] Holding an arrow key on a focused control is one step.
- [ ] A drag that moves several selected modules is one step.
- [x] A drag cut off by focus loss still ends its gesture and makes one step.
- [x] One undo of a learned mapping restores both the mapping state and the parameter's old value.
- [x] Removing a MIDI mapping with × can be undone.
- [x] Moving a mapping to another parameter can be undone.
- [ ] A hardware MIDI knob movement adds no step and does not drop the redo steps.
- [x] Undo of a screen edit on a mapped parameter sets the value from before the edit, even after the hardware moved it.
- [x] A new edit after an undo drops the redo steps.
- [x] The history keeps 200 steps; the 201st edit drops the oldest.
- [ ] Opening a patch clears the history, and the buttons are disabled.
- [ ] Undo and redo work from the keyboard and from the toolbar; the toolbar hover text and the status bar name the step.
- [ ] Undo and redo shortcuts do nothing to the patch while a text field is being edited. Until a field moves to the UI layer, they do nothing at all; after, they act on the typing in the field.
- [x] Undo of a load, and of the delete of a module with audio, brings the audio back (`audio_data/tests.rs`: `a_load_is_one_step`; `audio_data/tests/undo.rs`: `the_newest_audio_stays`).
- [x] Past 256 MB the oldest audio goes, and the status bar and the hover text say what is lost; the same audio in 30 steps counts once; audio that a file holds comes back (`audio_data/tests/undo.rs`).
- [x] With no room in the command queue, undo changes nothing, keeps the step, and says why (`undo_waits_for_room_in_the_command_queue`).
- [x] A step that would leave more audio than a patch may hold does the rest, says what it leaves out, and brings it back when there is room (`a_step_never_fills_the_patch_past_its_limit`, `undo_brings_a_module_back_when_a_file_took_the_room`, `a_step_brings_back_the_audio_that_fits`, `shared_audio_comes_back_whole_or_not_at_all`). It names the limit in the way (`the_limit_that_is_named_is_the_one_in_the_way`), also when it waits (`a_step_that_waits_says_what_it_leaves_out`). A held part that has the audio keeps it (`a_held_part_keeps_the_audio_that_another_goes_without`), each slot keeps its own slice points (`each_slot_keeps_its_own_slice_points`), and the app never says "saved" of audio that the file lacks (`a_patch_saved_without_its_audio_is_not_saved_with_it`). What a step leaves is never past the limit (`what_a_short_step_leaves_is_known_before`, `a_slot_that_keeps_its_audio_counts`), and a step that only names files is refused when it would be (`a_step_that_names_too_much_audio_is_refused`). After an undo past each hard limit, the patch saves and opens, and redo and undo bring the audio back with room (`a_patch_without_the_audio_of_an_undo_opens`). The file of the audio stays while the history holds or names it (`the_file_of_audio_that_undo_left_out_stays`), and after the patch is opened again (`a_file_that_nothing_names_stays_after_an_open`).
- [ ] Undo and redo do not allocate or lock on the audio thread (`tests/no_alloc.rs` still passes).

## Out of scope

- **Undo of arrangement part swaps** (open question on swaps). A swap is one step when it exists.
- **Reset of a whole module.** There is no such command yet. When it exists, it is one step with every parameter it changed.
- **Tempo and time signature in the history** (see [What is not undoable](#what-is-not-undoable)).
- **Merging separate key presses** made close together into one step. One key press is one step until users ask for more. A held key is already one gesture. This answers the question left in [#12](https://github.com/brylie/LoomDSP/issues/12) from [#68](https://github.com/brylie/LoomDSP/issues/68).
- **A history panel** that lists steps, or branching history.
- **Keeping the history across sessions** or after a save and reopen.
- **Undo for edits made by several people at once.**

## Open points

1. **Unsaved-changes marker.** Should undo back to the saved state clear the "unsaved" mark? Done: the history remembers its position at save ([files](files.md#what-counts-as-an-unsaved-change)).
2. **History limit.** 200 is a guess. *Leaning:* keep it a constant and revisit with real use.
3. **ADR.** The two small `Controller` methods do not need one. If the work grows into a general edit-command layer in `kudelma-core`, write an ADR first.
