# Automation Lanes Specification

Lanes of values drawn over the whole length of a piece, many of them seen together in a dock along the bottom of the window, each reaching the patch through an output.

- **Kind:** living specification.
- **Status:** Agreed (the navigator, for Brylie, 2026-12-08). Not built: the build is in M3.5 "Studio and polish".
- **Decision behind it:** [ADR-0077](../adr/0077-a-modules-lanes-over-song-time-edited-in-a-bottom-dock.md) (a module's lanes over song time, edited in a dock along the bottom). Builds on [ADR-0011](../adr/0011-everything-is-a-module.md) (everything is a module), [ADR-0014](../adr/0014-modulation-without-cables.md) (assignments), [ADR-0015](../adr/0015-one-transport-per-patch.md) (one transport), [ADR-0032](../adr/0032-module-data-in-typed-slots.md) (module data), and [ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md) (faces and the dock).
- **Use case and requirements:** UC12. FR-LIB-16, FR-LIB-19, FR-LIB-31, NFR-UX-01, NFR-UX-02, NFR-UX-03.
- **Background:** [Automation over song time](../learn/automation-over-song-time.md) explains song position, why a lane holds its value before and after its points, and why lanes are outputs. [Phase and cycles](../learn/phase-and-cycles.md) explains the phase a Curve module reads instead.
- **Prior art:** DAWs draw automation as lanes under their tracks, on the song's ruler. The conventions this spec keeps or leaves are in the [research snapshot](../research/2026-12-08-automation-lane-conventions.md). Everything below is in our own words and names (ADR-0018).
- **Builds on:** [panel widgets](panel-widgets.md) (the Curve's gestures and segment rule, the composite widget's inside, the larger view and its editor host), [module data](module-data.md#lanes) (the Lanes kind), [clock](clock.md) (position, jumps, Locate), [modulation](modulation.md) (assignments and how they are found), [UI layer](ui-layer.md) (regions, keys, the accessibility tree), [module faces](module-faces.md) (the transfer curve face).
- **Issues:** none yet. The build issue is drafted for M3.5. Related: [#952](https://github.com/brylie/LoomDSP/issues/952) (the Curve module), [#281](https://github.com/brylie/LoomDSP/issues/281) (the curve editor), [#52](https://github.com/brylie/LoomDSP/issues/52) to [#55](https://github.com/brylie/LoomDSP/issues/55) (arrangement modules).
- **Code:** none yet.

## Goal

> I am finishing a six-minute track for an album. Over the whole piece I want the pad's filter to open slowly, the delay to swell in the bridge, and the drums to thin out at the end. I draw each of those as a curve under one ruler in bars, give each a name so I remember what it does, and keep the one I am working on large while the others stay small. Later I have 40 of them, and I still see them all.

A lane is a curve over song position. It is drawn in the dock, and it reaches the patch through an output of an Automation module, by a cable, an assignment, or both.

## Words

| Word | Meaning |
|---|---|
| **Song position** | The transport's position, in quarter-note beats since bar 1, in double precision ([clock](clock.md#position)). |
| **Lane** | One curve over song position, with a label. It drives one output. |
| **Group** | The lanes of one Automation module: up to 8. |
| **Dock** | The region along the bottom of the window that shows every lane. |
| **Locate** | Moving the transport's position to a chosen place, from the dock's ruler. |

## The Automation module

**Status:** Agreed. Not built.

- **ID:** `core.mod.automation`, name **Automation**, category Modulation source ([module IDs](port-and-parameter-text.md#module-ids-and-categories)). Catalogue: [MT-MOD-14](../product/module-catalogue.md).
- **Inputs:** none. The module reads the song position from the transport in its context, for each frame ([clock](clock.md#position)). *Why no position input:* the lanes are drawn against the song's ruler, and a cable that moved them off it would make the dock show the wrong place. A position input is listed in [Out of scope](#out-of-scope).
- **Outputs:** `lane1` to `lane8`, labelled "Lane 1" to "Lane 8". Each gives its lane's value, from 0 to 1. An output whose lane is not in use gives 0. The module runs once: its outputs carry one voice.
- **Eight lanes, an exception to one job per module.** Decided by Brylie on 2026-12-13: "Now automation lanes are a different story, and so I think having multiple lanes for drawing automation as well as separate outputs, it makes sense for that one." *Why:* the lanes of a group are drawn together on one timeline in the dock, so they belong together, the case [ADR-0081](../adr/0081-a-module-does-its-job-once.md) allows for copies that work together.
- **Parameters:** none.
- **Data:** one slot, `lanes`, of the [Lanes kind](module-data.md#lanes), saved with the patch.
- **Face:** the [transfer curve](module-faces.md#the-archetypes) archetype, as the Curve module's is ([module faces](module-faces.md), the archetype table: Curve's face is "the value over the whole phase span ... with a white playhead"), with song position as its input. It draws the lanes in use, stacked, each a thin line from the first point of any lane in the group to the last, with the playhead in white. It redraws on change, and the playhead while playing. Under reduced motion the playhead moves once a beat. An **Edit** button on the face opens the dock and moves focus to the group's first lane. The header stays the module's select-and-move handle.
- **Screen reader, on the tile:** "Automation, 3 lanes: Filter sweep, Delay mix, Drum thin. Bar 17." The values are read while the face has focus, at most every 250 ms (ADR-0053).

### Reading a lane

1. **A lane's value at a position** is its curve at that position. Each segment between two points follows the curve's segment rule, the one `Curve::value_at` gives ([panel widgets, Curve](panel-widgets.md#curve)), with the segment's own bend. *Why one rule:* a bend means the same on a lane, a curve, and an envelope drawn alike.
2. **Before the first point** the lane gives the first point's value. **After the last point** it gives the last one's. A lane in use with no points gives 0. *Why hold:* a piece that starts or ends past the drawn part keeps the value the player left, as a fader does.
3. **Two points at one position are a jump.** At that position the lane gives the right point's value, as a curve does.
4. **The position is read for each frame,** never by adding a step ([clock](clock.md#position)). While the transport is stopped, the position does not move, so each lane holds its value.
5. **A jump of the position** (a reset, a time signature change, a Locate, or a host jump) moves each lane straight to its value at the new place, with no glide. *Why:* the value belongs to the place, and a glide would make the same place sound different after a jump.
6. **A change of the data** is heard from the next buffer, as any data change ([module data](module-data.md#reaching-the-audio-thread)).
7. **Real time.** Each lane keeps the number of the segment it read last and walks from it, so a running song costs O(1) per frame. After a jump it searches by halves: at most 12 compares for 4,096 points. The kept number changes only how fast the value is found, never the value, so the output is the same at any block size (AGENTS.md rule 2). The module allocates nothing and locks nothing (AGENTS.md rule 1).
8. **A lane that drives the tempo.** A lane assigned to the Transport's tempo changes how fast the position moves, which the lane reads. The transport's anchor moves on each tempo change ([clock](clock.md#position)), so the position stays computed, not summed. The tempo follows the lane with one buffer of delay, as any Transport parameter does. *Why allowed:* a piece that speeds up over its length is a real use.
9. **Plugins.** In a plugin, the host's transport is the song position (ADR-0015), so the lanes follow the host's song.
10. **Sections chosen by logic do not move song time.** In a song whose parts follow each other by rule ([arrangement](arrangement.md)), a lane still follows the transport's position, not the part. *Why:* a part has no fixed place in the song; a lane that should follow a part belongs on a phase, in a Curve module.

### A port label from module data

**Status:** Agreed. Not built. This is a new rule for every module, and Automation is the first to use it.

1. **A module may declare that an output's shown label comes from its data.** Automation declares it for `lane1` to `lane8`, from the label of the lane with the same number.
2. **One function gives the shown label** of a port: the player's label when the module declares one and it is not empty, otherwise the descriptor's label. The canvas, the inspector, hover text, the modulation matrix, the source badge, the status line, the dock, and the accessibility tree all call it. Nothing else reads a lane's label to name a port. *Why one place:* a label that differs between the tile and the screen reader is a bug a sighted tester never sees.
3. **What a screen reader hears** is the shown label, then the descriptor's label: "Filter sweep, Lane 1". The visible text is the start of the accessible name (WCAG 2.2, SC 2.5.3). Hover text gives both, and the port's description.
4. **The port's ID never changes.** A cable or an assignment names `lane1`, not "Filter sweep", so renaming a lane moves nothing.
5. **The label is cleaned** as a name in a message is ([module data](module-data.md#names)): control characters are removed, and it is cut to 64 characters.
6. **Renaming a lane is an undo step,** because the label is module data: "rename Lane 1 of Drums".

## The dock

**Status:** Agreed. Not built.

The dock is the bottom placement of the editor host ([panel widgets](panel-widgets.md), section "The editor host"; [ADR-0079](../adr/0079-data-editors-live-in-an-editor-host-with-two-placements.md)). The first editor that needs the dock builds it: the lanes, or the [note editor](note-editor.md). The dock shows one of the two at a time, chosen by the list at the left end of its title bar ([where the note editor opens](note-editor.md#where-it-opens)). What lanes add:

### Opening, and the title bar

- **Opening:** **Automation**, a check box item of the toolbar's View menu (APG [Menu](https://www.w3.org/WAI/ARIA/apg/patterns/menubar/) pattern, `menuitemcheckbox`), checked while the dock shows the lanes, as View › Panel is while it is open ([Toolbar](visual-system.md#toolbar)); or the Edit button on an Automation module's face, which also scrolls to that group and moves focus to its first lane. While the dock shows notes, both change it to the lanes.
- **The title bar** holds Follow (a Secondary toggle), Snap (a [select list](panel-widgets.md#select-list)), and Add lane (Secondary), beside the host's own controls. It is one Tab stop, the APG [Toolbar](https://www.w3.org/WAI/ARIA/apg/patterns/toolbar/) pattern.
- **Tab stops inside the dock,** in order: the title bar, the ruler, and the lane list. The first time the region cycle reaches the dock with the lanes in it, focus goes to the lane list.
- **Inside a lane, Escape steps out one level:** from a grab, from a lane's inside, from a label being typed, then to the lane list. From the lane list it does what the host says. *Why:* Escape already means "step out" inside a composite widget ([panel widgets](panel-widgets.md#shared-rules), rule 4).
- **With no Automation module,** the dock, when it shows the lanes, has one line and one button: "No automation lanes yet." and **Add lane**, with the Primary role, which works as below.
- **The dock's name** for its region and landmark is "Automation" while it shows the lanes.

### The time axis

- **One ruler** across the top, in bars and beats from the transport's time signature, shared by every lane. A time signature change moves the bar lines, not the points, as for notes ([module data](module-data.md#notes)).
- **Zoom and scroll move every lane together.**

  | Input | What it does |
  |---|---|
  | Wheel | Scrolls the lanes up and down |
  | Shift+wheel, or a sideways wheel | Scrolls time |
  | Ctrl+wheel (Cmd on macOS) | Zooms time around the pointer |
  | Drag on empty lane space | Scrolls time and the lanes (there is no tile to move here) |
  | Ctrl+= and Ctrl+- (Cmd on macOS), while the dock has focus | Zooms time around the focused point, else the playhead |
  | Ctrl+0 (Cmd on macOS), while the dock has focus | Fits the song: from beat 0 to the last point of any lane, and at least 8 bars |

  Lanes zoom in time only and scroll up and down on their own (the host's axes per editor). The canvas's own wheel rule does not reach the dock. None of these keys needs fn ([ui-layer.md](ui-layer.md), section 6, rule 13).
- **Zoom limits:** from one beat to the whole song across the dock's width.

### The playhead and Follow

- **The playhead** is a white line at the song position across every lane ("now", ADR-0052), with a dot where it meets each lane in view.
- **Follow** is on whenever a patch opens. While on, the view pages to the playhead when it leaves the view: the playhead goes to the left quarter. A scroll or a zoom by the player turns Follow off. The **Follow** toggle in the title bar turns it back on. Follow is a live view mode: it is not saved, and turning it on or off does not mark the patch unsaved. *Why:* where the player is looking now is not part of the piece.
- **Reduced motion:** the playhead moves once a beat, and the view pages with no animation ([reduced motion](../learn/reduced-motion.md)).

### Locate

1. **Clicking the ruler** locates the transport there. With the ruler focused, the arrow keys move a cursor on it and **Enter** locates to the cursor.
2. **Locate is a jump** of the transport, beside a reset and a time signature change ([clock](clock.md#jumps)). The control thread asks for it with `Controller::locate(beats)`, a sibling of `set_tempo`. At the first frame of the next buffer, the transport's anchor moves to that frame and that position, so every later position is computed from the anchor, never summed (ADR-0015). The jump trigger fires once and no skipped bar or beat triggers fire ([clock](clock.md#rules), rule 8). A Note player treats it as a jump ([module data](module-data.md#notes)).
3. **While stopped,** Locate sets the position, and the transport stays stopped. The lanes give their values at the new place.
4. **The place snaps** to the dock's Snap value, as a point does (below). Before beat 0 is beat 0.
5. **With a host or MIDI clock source,** Locate does nothing and the status line says "The host sets the position". *Why:* the host owns the song's position (ADR-0015).
6. **Locate is not an edit:** it is not an undo step, does not mark the patch unsaved, and is not saved, as starting and stopping are not ([files](files.md#what-counts-as-an-unsaved-change)).

### Lanes in the dock

- **Every Automation module in the patch** has a group in the dock, top level and inside sub-patches. A group's name is the module's tile name, with the sub-patch path in front for one inside a sub-patch ("Verse / Pads").
- **Order:** the order of the patch file, depth first, so a sub-patch's groups come where its tile comes. A new module's group goes last. Moving a tile on the canvas never changes the order. *Why:* lane numbers must not change because a tile moved.
- **Stack copies** share one definition's data ([module data](module-data.md#copies)), so they show as one group.
- **A group shows only its lanes in use.** A lane is in use when the data holds it ([Lanes](module-data.md#lanes)).
- **Lane numbers run across groups:** with two full groups, the second group's lanes are 9 to 16. The number is the lane's place in the dock's list, drawn at the left of its header and read as its position ("9 of 16"). It is not the lane's name. Deleting a group or a lane renumbers the lanes after it.
- **Renaming:** double-click a lane's or a group's label in its header, or press Enter on it in the lane list. Either opens the same text field in the header. Enter keeps the text; Escape keeps the old name. A new lane's field opens empty (below).
- **A lane's name** is its output's shown label, from the one function of [A port label from module data](#a-port-label-from-module-data): the player's label, else the descriptor's ("Lane 1"), with its group's name beside it. The tile, the dock, the matrix, undo, and the screen reader all name it so. *Why one name:* the number moves when lanes are added or deleted; the name does not.
- **Identity:** a group's UI ID is `dock/automation/` and the module's flat ID; a lane's adds `lane/` and its place, 0 to 7; a point adds `point/` and its index ([UI layer](ui-layer.md), section 4). Never the dock number, so focus and the accessibility tree keep a lane when the numbers change.
- **Each lane header** shows its number, its label, its height button, and its **targets**: what its output drives, "→ Multimode Filter Cutoff, Delay Mix", from the same data as the inspector's list of what an output drives ([modulation](modulation.md)). Hovering the header shows those links on the canvas, as hovering a source badge does. A group inside a sub-patch drives only what is inside it (ADR-0014), and its targets show that.
- **Dragging from a lane header** onto a control on a tile makes an assignment, exactly as dragging from the output port does ([modulation](modulation.md#making-an-assignment)), with the same refusals: a control at another level than the lane's group makes nothing, and the status line says why, as for a port (ADR-0014). Escape cancels the drag.

### Add lane and Delete lane

1. **Add lane** (title bar, or the lane list's menu) adds a lane to the last top-level group, in its lowest free place. A group's own menu has Add lane too, which adds to that group, also inside a sub-patch. *Why the lowest free place:* lane `n` always drives output `lane{n}`, so a lane never moves to another output.
2. **When the last top-level group is full,** or there is none, Add lane adds a new top-level Automation module next to the last Automation module on the canvas (or at the canvas's centre when there is none, by [auto-placement](auto-placement.md)) and gives it one lane. The module and the lane are one undo step: "add lane to Automation 3". The canvas does not move.
3. **The new lane is ready to edit:** focus goes to it in the lane list, with its label field open and empty. Enter keeps the label; Escape leaves it empty.
4. **Delete lane** (the lane's menu) removes the lane: its points and label, and the cables and assignments from its output, in one undo step. The status line says what went: "Deleted Filter sweep of Drums and 2 assignments". Its group stays, even when it is empty. *Why remove the links:* an output that gives 0 while still wired looks like a bug.
5. **64 lanes need no canvas step:** pressing Add lane 64 times gives 8 full groups.

### Lane heights

A lane's height is flexible, with steps for quick changes (Brylie: "flexible height and some stepped collapsing where one can be big and the others smaller").

- **Drag a lane's bottom edge** to any height from 24 px (collapsed, the header only) to 480 px, or the dock's height if that is less. The pointer shows the row-resize shape over the edge.
- **Three steps:** **Large** (160 px), **Small** (48 px), and **Collapsed** (24 px), as style tokens (ADR-0054). A new lane is Small.
- **The height button** on a lane header (the single-pointer alternative to the drag, WCAG 2.2 SC 2.5.7), and **Shift+Up** and **Shift+Down** on a focused lane, step to the next step above or below the lane's height, from any dragged height. **The keyboard route for the edge is the step keys.** *Why not the separator pattern:* a focusable edge on every lane would add one more stop to each of up to 64 lanes, which a keyboard or screen reader user must pass, and the three steps cover what a player needs from keys.
- **Focus lane** makes one lane Large and every other lane in the dock taller than Small become Small. Collapsed lanes stay collapsed. It is in the lane's menu, and **Space** on a focused lane does it.
- **A group collapses** to its header with its disclosure mark, or Left on the group in the lane list (Tree View, below). Right opens it again.
- **Heights and group collapse are view state:** saved with the patch's view, as a module's position is, never in the data slot, and never undo steps. A height is saved in pixels at 100% UI scale. A change marks the patch unsaved, because a save would change the file ([files](files.md#what-counts-as-an-unsaved-change)). *Why no undo step:* heights do not change the sound, and stepping through them while working must not fill the undo history.

### Editing points

The dock uses the Curve's gestures ([panel widgets, Curve](panel-widgets.md#curve)) on each lane, with the dock's time axis:

| Gesture | On a point | On a segment | On empty lane space |
|---|---|---|---|
| Drag | Moves the point in time and value. It cannot pass its neighbours. | Up and down change the bend. | Scrolls (see the time axis) |
| Shift-drag | 10 times finer | 10 times finer | |
| Click | Selects the point | Selects the segment | Adds a point at the pointer |
| Double-click | Removes the point | Resets the bend to straight | Adds one point: the first click adds it, and the second click adds nothing |

- **No end points are fixed:** any point can move in time, including the first and the last. *Why:* a lane has no 0 to 1 axis; it starts and ends where the player draws.
- **Snap:** the title bar's **Snap** select list holds Off, Bar, Beat, and the note lengths 1/2 to 1/16 of the shared note-length list. In a new patch it is Beat. Ctrl (Cmd on macOS) held during a drag or a click turns snapping the other way: on when Snap is Off, off when it is on. With Snap Off this is the Curve's own rule. While snapping applies, values snap to sixteenths too, as the curve's grid does. The grid is drawn faintly while snapping applies.
- **Past the limit:** a 4,097th point is refused, and the status line says "Filter sweep holds 4,096 points, the most a lane holds".
- **Undo:** one step per gesture or key press, named after the lane: "change Filter sweep of Drums".
- **Copy and paste** of points are out of scope; a module's copy and paste copies its lanes, as any module data.

### Keyboard and screen reader

- **The lane list is one Tab stop and follows the APG [Tree View](https://www.w3.org/WAI/ARIA/apg/patterns/treeview/) pattern.** Groups are parent nodes; lanes are their children. Focus moves inside it, not by Tab.

  | Key | Does |
  |---|---|
  | Up, Down | The previous or next visible group or lane |
  | Right | On a closed group, opens it; on an open group, moves to its first lane |
  | Left | On a lane, moves to its group; on an open group, closes it |
  | Home, End; or Cmd+Up, Cmd+Down on macOS and Ctrl+Up, Ctrl+Down elsewhere | The first or the last visible item |
  | Ctrl+Enter (Cmd+Enter on macOS) | Goes inside the lane's curve |
  | Enter | On a lane or a group, opens its label field to rename it ([ui-layer.md](ui-layer.md), section 6, rule 13: Enter edits a cell) |
  | Space | Focus lane |
  | Shift+Up, Shift+Down | The lane's height, to the next step above or below |
  | Alt+Enter (Option+Return on a Mac), Shift+F10, the menu key | The lane's or the group's menu: Rename, Focus lane, Height, Add point at playhead, Delete lane; on a group, Add lane and Show module |
  | Escape | Moves focus to the canvas |

- **Departures from the Tree View pattern,** with the reason. Enter renames instead of acting, because a lane has no default action, and renaming is what the matrix's Enter does. Type-ahead is left out, as in our menus, because a letter could later be a command. Space is Focus lane, which the pattern leaves free in a tree with no selection.
- **Inside a lane's curve** the Curve's keys hold ([panel widgets](panel-widgets.md#shared-rules), rule 4): Left and Right move between points and segments; Space or Enter grabs; the arrows then move a point (Left and Right by the snap step in time, Up and Down by 0.01 in value, ten times with Shift) or bend a segment; Enter or Escape lets go. The plus key adds a point in the middle of the selected segment; Delete removes the selected point. Escape again returns to the lane in the list. Tab leaves the dock's lane list as usual.
- **The ruler** follows the APG [Slider](https://www.w3.org/WAI/ARIA/apg/patterns/slider/) keys for its cursor: Left and Right by the snap step, Up and Down by a bar, Home and End (or Cmd or Ctrl with Left and Right) to the song's ends. Its value text is "Bar 17, beat 3". **Departure:** moving the cursor does not locate; Enter does. *Why:* an arrow press must not make the music jump.
- **What a screen reader hears:**
  - A group: "Drums, Automation, 3 lanes, expanded".
  - A lane: "Filter sweep, Lane 1, Drums, 9 of 16, Small, 0.42 at bar 17, drives Multimode Filter Cutoff".
  - A point: "point 5 of 120, bar 17 beat 3, value 0.80".
  - The value at the playhead is read while the lane has focus, at most every 250 ms, and never pushed to a live region (ADR-0053).
- **Collapsed lanes stay in the tree.** A closed group has `aria-expanded` false. Nothing is removed from the tree to hide it.

### Drawing and cost

- **Lanes build their GPU data** when their points, the zoom, or the scroll change, never per frame. Only the playhead moves while playing ([panel widgets](panel-widgets.md#shared-rules), rule 7).
- **Only points in view are drawn.** A lane finds its first point in view by halves. 64 lanes of 4,096 points cost what the points on screen cost.
- **Faces behind the dock** redraw only on change (ADR-0053).

## Rules

1. **A lane is an output.** It reaches the patch only through its module's output, by a cable or an assignment. *Why:* ADR-0011 and ADR-0014: the patch shows every link, and an output is the one kind of source.
2. **The value belongs to the place.** A lane's value is a function of the song position and its data only. *Why:* the same bar sounds the same after a jump, a stop, or a reload (AGENTS.md rule 3).
3. **Lane `n` always drives output `lane{n}`.** Adding or deleting a lane never moves another one. *Why:* a cable or an assignment never silently changes what it reads.
4. **The player thinks in lanes.** Everything a piece of 64 lanes needs is done in the dock, without a step on the canvas. *Why:* Brylie's request; modules are how lanes are stored, not how they are found.
5. **Heights, group collapse, Snap, and the dock's height and open state are saved view state; Follow is a live mode and is not saved.** *Why:* none of them change the sound, and the first four describe how the player set up the piece's workspace.
6. **The dock arranges nothing.** It holds no sections, clips, or tracks. *Why:* ADR-0011: what plays when is patched.

## In the patch file

The lanes are module data, written as [module data](module-data.md#in-the-patch-file) says. The dock's view is saved beside the module positions. Its `open` and `height` are the editor host's view state; lanes add `snap`, and for each Automation module `lane_heights` and `lanes_collapsed`. This is a sketch: the editor host's field names decide, and the build matches them.

```ron
Patch(
    version: 1,
    dock: Some(Dock(open: true, height: 240.0, snap: Bar)),
    modules: [
        PatchModule(id: 9, kind: "core.mod.automation@1", position: Some((0.0, 600.0)),
            lane_heights: {0: 160.0, 2: 24.0}, lanes_collapsed: true,
            data: { /* the Lanes value, as module data says */ }),
    ],
)
```

- `snap` is left out at its default, Beat. Follow is not saved.
- `lane_heights` is keyed by the lane's place in its module, 0 to 7, as the UI IDs are, never by its place in the dock's list. *Why:* deleting a lane changes the list, not the places. A lane that is not listed is Small. The map is left out when every lane is Small.
- `lanes_collapsed` is left out when the group is open.
- Older patches without these fields open with the dock closed and every lane Small.

## Acceptance criteria

The automated ones are tests; the others are manual checks listed in the pull request.

- [ ] The registry has `core.mod.automation` with outputs `lane1` to `lane8` and one Lanes slot, and its module text passes the text checks (registry test).
- [ ] A lane's value at points, between points at bends of -1, 0, and 1, before the first point, after the last, and at a jump equals `Curve::value_at`'s segment rule and the hold rule (kudelma-core tests).
- [ ] Reading with the kept segment number equals reading by halves at every position, for rising positions and for seeded random jumps (kudelma-core test).
- [ ] Reference renders of three lanes, with a tempo change and a Locate given to the harness as transport changes, are bit-identical at block sizes 1, 77, and 512; the changes land on the same frame at each size ([module test harness](module-test-harness.md), rule 4).
- [ ] The module allocates nothing in `process`, also after a jump (`no_alloc` test).
- [ ] A Locate moves the anchor at the next buffer's first frame; the position after it is computed from the anchor; the jump trigger fires once and no skipped bar trigger fires (engine tests, with a stopped and a running transport).
- [ ] With a host source, Locate changes nothing and the status line says why (test).
- [ ] The shown label of a lane's output is the player's label on the tile, in the inspector, in the matrix, in hover text, and in the accessibility tree, all from one function, and the descriptor's label when the label is empty (headless `Ui` tests).
- [ ] **64 lanes from the dock alone:** from an empty patch, Add lane pressed 64 times gives 8 Automation modules with 8 lanes each, numbered 1 to 64, each press one undo step, with no canvas pan or zoom and no step on the canvas (headless `Ui` test).
- [ ] Deleting a lane removes its points, label, cables, and assignments in one undo step, and the status line says how many links went (test).
- [ ] Undoing a Delete lane brings back the lane, its label and points, and every cable and assignment of its output, at the same depths; redo removes them again (test).
- [ ] A Lanes value past its limits is cut to fit as [module data](module-data.md#lanes) says, with a message; a 4,097th point is refused with the status line above (tests).
- [ ] Renaming a lane keeps its cables and assignments and changes its name on the tile, in the dock, and in the matrix (headless `Ui` test).
- [ ] A lane header lists its targets; dragging from it onto a control makes the same assignment as a drag from the port, and onto a control at another level makes none (headless `Ui` tests).
- [ ] Moving a tile on the canvas changes no group's order or lane number; a lane keeps its UI ID when the numbers change (headless `Ui` test).
- [ ] A time signature change moves the ruler's bar lines and no point (test).
- [ ] Follow pages to the playhead, a scroll or zoom turns it off, and the toggle turns it on (headless `Ui` test).
- [ ] Snap: a drag and a ruler click snap to the chosen value; Ctrl or Cmd turns snapping the other way (headless `Ui` test).
- [ ] The ruler's keys move its cursor without locating, and Enter locates (headless `Ui` test).
- [ ] With the Automation dock open, the region cycle reaches it as the editor host's section says, and lands on the lane list the first time (headless `Ui` test).
- [ ] Escape steps out of a grab, a label being typed, and a lane's inside in turn, back to the lane list (headless `Ui` test).
- [ ] The lane list's keys of the table above, including the no-fn routes for Home and End (headless `Ui` test).
- [ ] Each lane and point has the name and value text above in the accessibility tree; collapsed lanes stay in it (headless `Ui` test).
- [ ] Lane heights in pixels, group collapse, Snap, and the dock's height and open state survive a save and reopen; changing them makes no undo step and marks the patch unsaved. Follow is on after every open, and turning it off marks nothing unsaved (test with a temporary file).
- [ ] Dragging a lane's bottom edge sets any height from 24 px to the maximum; the height button and Shift+Up and Shift+Down step to the next step above or below from a dragged height (headless `Ui` test). The height button, a single click, is the pointer alternative to the drag that WCAG 2.2 SC 2.5.7 asks for.
- [ ] Focus lane, by Space and by the menu, makes the lane Large and every lane taller than Small become Small, and leaves collapsed lanes collapsed (headless `Ui` test).
- [ ] A group collapses and opens by its mark and by Left and Right; its lanes stay in the accessibility tree with the group's `aria-expanded` false (headless `Ui` test).
- [ ] A collapsed lane shows only its header and still takes focus and the lane list's keys (headless `Ui` test).
- [ ] Double-clicking a label and pressing Enter on a lane open the same field; typing and Enter rename in one undo step; Escape keeps the old name (headless `Ui` test).
- [ ] After Add lane, the new lane has focus and its label field is open and empty; Escape leaves the label empty and the lane named "Lane n" (headless `Ui` test).
- [ ] A lane's GPU data is not rebuilt while only the playhead moves (canvas test).
- [ ] With 64 full lanes (8 modules of 8 lanes of 4,096 points) and the dock open while playing, `kudelma-app --measure --bench-seconds 10` reports a frame rate within 10% of the same patch with the dock closed ([commands](../dev/commands.md)) (manual check, numbers in the pull request).
- [ ] Under reduced motion the playhead moves once a beat (test).
- [ ] With VoiceOver and with NVDA, the dock is announced as the Automation region, and a lane, a point, and the ruler read as above (manual check).
- [ ] The Automation module's sheet is drawn and looked at ([module view](../dev/module-view.md)) (manual check).

## Limits and sizes

- **A Lanes slot** holds 8 lanes of up to 4,096 points ([module data](module-data.md#lanes)).
- **Each lane is stored on its own,** so a gesture's undo step and its swap copy only the lane it changed: at most 64 KB. The 200 steps of the history ([undo](undo.md#memory)) then hold at most about 26 MB of lanes, each step's before and after counted.
- **In memory,** a point is 16 bytes (an `f64` position, an `f32` value, an `f32` bend). A full module is 8 × 4,096 × 16 = 524,288 bytes, 512 KB, plus its labels. 64 full lanes are 4 MB.
- **In the patch file,** a point takes up to about 50 bytes written in full precision, and a snapped point such as `(256.0, 0.9, 0.4), ` about 20. A full module is at most about 1.6 MB of text, and about 650 KB when snapped. The 64 MB patch limit ([files](files.md#when-something-fails)) holds about 40 full modules in the worst case.
- **The 64 MB patch limit is the only limit** on how many lanes and Automation modules a patch holds.
- *Why 4,096:* at 120 BPM it is about seven points a beat over five minutes, or one a beat over 34 minutes.

## Out of scope

Named so they are not built by accident.

- A range or a unit per lane; lanes are 0 to 1, and an assignment's depth scales them.
- Selecting a stretch of time, and copying, pasting, moving, or stretching points across it.
- Writing a lane by moving a control while the song plays (record modes).
- "Automate this" on a control's menu, which would make a lane and an assignment in one step.
- Markers and named sections on the ruler.
- A `position` input, to drive the lanes from another time than the song's.
- A loop range on the transport.
- Moving groups in the dock, and moving a lane to another group.
- Lane values for each voice.
- An arranger of clips, tracks, or sections. ADR-0011 rules it out.

## Settled in review

| Question | Decision | Where |
|---|---|---|
| Lanes and ports (navigator, 2026-12-08) | Groups of 8 lanes per Automation module, each lane its own output; more lanes are more modules. Rejected: a bundle, lanes without outputs, hidden ports | [The Automation module](#the-automation-module), ADR-0077 |
| Eight lanes under ADR-0081 (Brylie, 2026-12-13) | Kept as an exception: the lanes are drawn together on one timeline | [The Automation module](#the-automation-module) |
| How many modules the dock shows | All of them together, numbered across groups; Add lane makes a module when the last is full | [Lanes in the dock](#lanes-in-the-dock) |
| Data (navigator, 2026-12-08) | A new Lanes kind, 8 lanes, 4,096 points of `f64` beats each; the curve's segment rule | [module data](module-data.md#lanes) |
| A port's label from data | A rule of its own, one function for every view | [A port label from module data](#a-port-label-from-module-data) |
| Escape in the dock | Steps out; the dock is non-modal and does not close on Escape | [Opening](#opening-and-the-title-bar) |
| Locate in the first version | Yes, as a transport jump on the anchor | [Locate](#locate) |
| Lane heights (navigator, 2026-12-08) | Flexible: drag to any height, or step through Large, Small, Collapsed; saved in pixels with the patch's view, with group collapse; no undo step; a change marks the patch unsaved, as a move does | [Lane heights](#lane-heights) |
| Follow (navigator, 2026-12-08) | A live view mode: on at every open, not saved, no unsaved mark | [The playhead and Follow](#the-playhead-and-follow) |
| The Curve module and the dock (Brylie, 2026-12-08) | The Curve module edits in the larger view; the bottom dock is Automation's | ADR-0079 (the editor host) |
| The dock's second use (2026-12-26) | The dock also holds the notes of a Note Cycle or a Phrase Sequencer, one thing at a time | [ADR-0111](../adr/0111-a-note-cycle-plays-one-phrase.md) |

## Open points

None.
