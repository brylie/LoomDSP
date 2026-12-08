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

- **ID:** `loom.mod.automation`, name **Automation**, category Modulation source ([module IDs](port-and-parameter-text.md#module-ids-and-categories)). Catalogue: [MT-MOD-14](../product/module-catalogue.md).
- **Inputs:** none. The module reads the song position from the transport in its context, for each frame ([clock](clock.md#position)). *Why no position input:* the lanes are drawn against the song's ruler, and a cable that moved them off it would make the dock show the wrong place. A position input is listed in [Out of scope](#out-of-scope).
- **Outputs:** `lane1` to `lane8`, labelled "Lane 1" to "Lane 8". Each gives its lane's value, from 0 to 1. An output whose lane is not in use gives 0. The module runs once: its outputs carry one voice.
- **Parameters:** none.
- **Data:** one slot, `lanes`, of the [Lanes kind](module-data.md#lanes), saved with the patch.
- **Face:** the [transfer curve](module-faces.md) archetype, as the Curve module's is, with song position as its input. It draws the lanes in use, stacked, each a thin line from the first point of any lane in the group to the last, with the playhead in white. It redraws on change, and the playhead while playing. Under reduced motion the playhead moves once a beat. An **Edit** button on the face opens the dock and moves focus to the group's first lane. The header stays the module's select-and-move handle.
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
6. **Renaming a lane is an undo step,** because the label is module data: "rename Lane 1 of Automation".

## The dock

**Status:** Agreed. Not built.

The dock is the bottom placement of the editor host that the curve's larger view also uses ([panel widgets, Larger view](panel-widgets.md#larger-view)). The host's contract is written there, by the Data and editors work. This section says what the Automation dock adds.

### Where it is, and opening it

- **Full width below the canvas.** It never covers the right column. Its top edge is a splitter that the player drags to resize it. Its smallest height shows the title bar, the ruler, and one Small lane; its largest leaves 120 px of canvas.
- **Opening:** the **Automation** toggle button in the toolbar (APG [Button](https://www.w3.org/WAI/ARIA/apg/patterns/button/) pattern, a toggle with `aria-pressed`), or the Edit button on an Automation module's face, which also scrolls to that group and moves focus to its first lane.
- **Closing:** the toolbar toggle, or **Close** in the dock's title bar. Focus then goes to the canvas.
- **Escape does not close it.** The dock is non-modal and traps nothing (APG [Dialog (Modal)](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) does not apply). Escape steps out one level: from a grab, from a lane's inside, from a label being typed, and at the lane list it moves focus to the canvas while the dock stays open. *Why:* a long piece is worked on for hours with the dock open, and Escape already means "step out" inside a composite widget ([panel widgets](panel-widgets.md#shared-rules), rule 4).
- **With no Automation module,** the dock shows one line and one button: "No automation lanes yet." and **Add lane**, which works as below.

### Regions and focus

- **The dock is a region** in the region cycle of [ui-layer.md](ui-layer.md), section 6, rule 7: canvas, dock, Panel pane, right column, toolbar. Ctrl+Tab and Ctrl+Shift+Tab, with F6 and Shift+F6 as an alias, move through them. It is a landmark of role `region`, named "Automation" (APG [Landmark Regions](https://www.w3.org/WAI/ARIA/apg/practices/landmark-regions/)).
- **Its Tab stops,** in order: the title bar (one stop, APG [Toolbar](https://www.w3.org/WAI/ARIA/apg/patterns/toolbar/): Follow, Snap, Add lane, Close), the ruler, and the lane list. The region cycle returns to the stop last focused, the first time to the lane list.
- **The canvas keeps its keys** while the dock does not have focus. While the dock has focus, a key goes to the dock first ([ui-layer.md](ui-layer.md), section 6, rule 6).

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

  The canvas's own wheel rule does not reach the dock. None of these keys needs fn ([ui-layer.md](ui-layer.md), section 6, rule 13).
- **Zoom limits:** from one beat to the whole song across the dock's width.

### The playhead and Follow

- **The playhead** is a white line at the song position across every lane ("now", ADR-0052), with a dot where it meets each lane in view.
- **Follow** is on in a new patch. While on, the view pages to the playhead when it leaves the view: the playhead goes to the left quarter. A scroll or a zoom by the player turns Follow off. The **Follow** toggle in the title bar turns it back on.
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
- **Lane numbers run across groups:** with two full groups, the second group's lanes are 9 to 16. A lane with no label is named by its number ("Lane 9") in the dock; its port keeps its descriptor label. Deleting a group renumbers the lanes after it.
- **Each lane header** shows its number, its label, its height button, and its **targets**: what its output drives, "→ SVF Cutoff, Delay Mix", from the same data as the inspector's list of what an output drives ([modulation](modulation.md)). Hovering the header shows those links on the canvas, as hovering a source badge does. A group inside a sub-patch drives only what is inside it (ADR-0014), and its targets show that.
- **Dragging from a lane header** onto a control on a tile makes an assignment, exactly as dragging from the output port does ([modulation](modulation.md#making-an-assignment)). Escape cancels the drag.

### Add lane and Delete lane

1. **Add lane** (title bar, or the lane list's menu) adds a lane to the last group that has room, in its lowest free place. *Why the lowest free place:* lane `n` always drives output `lane{n}`, so a lane never moves to another output.
2. **When the last group is full,** or there is none, Add lane adds a new Automation module next to the last Automation module on the canvas (or at the canvas's centre when there is none, by [auto-placement](auto-placement.md)) and gives it one lane. The module and the lane are one undo step: "add lane 17". The canvas does not move.
3. **The new lane is ready to edit:** focus goes to it in the lane list, with its label field open and empty. Enter keeps the label; Escape leaves it empty.
4. **Delete lane** (the lane's menu) removes the lane: its points and label, and the cables and assignments from its output, in one undo step. The status line says what went: "Deleted Lane 9 and 2 assignments". Its group stays, even when it is empty. *Why remove the links:* an output that gives 0 while still wired looks like a bug.
5. **64 lanes need no canvas step:** pressing Add lane 64 times gives 8 full groups.

### Lane heights

- **Three heights:** **Large**, **Small**, and **Collapsed** (the header only). Starting sizes: 160, 48, and 24 px, as style tokens (ADR-0054). A new lane is Small.
- **The height button** on a lane header steps through Large, Small, Collapsed. **Shift+Up** and **Shift+Down** on a focused lane make it taller or shorter by one step.
- **Focus lane** makes one lane Large and every other lane in the dock that is Large become Small. Collapsed lanes stay collapsed. It is in the lane's menu, and **Space** on a focused lane does it.
- **A group collapses** to its header with its disclosure mark, or Left on the group in the lane list (Tree View, below).
- **Heights are view state:** saved with the patch's view, as a module's position is, never in the data slot, and never undo steps. A height change does not mark the patch unsaved on its own; it is written with the next save. *Why:* heights do not change the sound, and stepping through them while working must not fill the undo history.

### Editing points

The dock uses the Curve's gestures ([panel widgets, Curve](panel-widgets.md#curve)) on each lane, with the dock's time axis:

| Gesture | On a point | On a segment | On empty lane space |
|---|---|---|---|
| Drag | Moves the point in time and value. It cannot pass its neighbours. | Up and down change the bend. | Scrolls (see the time axis) |
| Shift-drag | 10 times finer | 10 times finer | |
| Click | Selects the point | Selects the segment | Adds a point at the pointer |
| Double-click | Removes the point | Resets the bend to straight | Adds one point, as a click does |

- **No end points are fixed:** any point can move in time, including the first and the last. *Why:* a lane has no 0 to 1 axis; it starts and ends where the player draws.
- **Snap:** the title bar's **Snap** select list holds Off, Bar, Beat, and the note lengths 1/2 to 1/16 of the shared note-length list. In a new patch it is Beat. Ctrl (Cmd on macOS) held during a drag or a click turns snapping the other way: on when Snap is Off, off when it is on. With Snap Off this is the Curve's own rule. Values snap to sixteenths, as the curve's grid does. The grid is drawn faintly while snapping applies.
- **Past the limit:** a 4,097th point is refused, and the status line says "Lane 9 holds 4,096 points".
- **Undo:** one step per gesture or key press, named after the lane: "change Lane 9 of Automation".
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
  | Shift+Up, Shift+Down | The lane's height, one step |
  | Alt+Enter (Option+Return on a Mac), Shift+F10, the menu key | The lane's or the group's menu: Rename, Focus lane, Height, Add point at playhead, Delete lane; on a group, Add lane and Show module |
  | Escape | Moves focus to the canvas |

- **Departures from the Tree View pattern,** with the reason. Enter renames instead of acting, because a lane has no default action, and renaming is what the matrix's Enter does. Type-ahead is left out, as in our menus, because a letter could later be a command. Space is Focus lane, which the pattern leaves free in a tree with no selection.
- **Inside a lane's curve** the Curve's keys hold ([panel widgets](panel-widgets.md#shared-rules), rule 4): Left and Right move between points and segments; Space or Enter grabs; the arrows then move a point (Left and Right by the snap step in time, Up and Down by 0.01 in value, ten times with Shift) or bend a segment; Enter or Escape lets go. The plus key adds a point in the middle of the selected segment; Delete removes the selected point. Escape again returns to the lane in the list. Tab leaves the dock's lane list as usual.
- **The ruler** follows the APG [Slider](https://www.w3.org/WAI/ARIA/apg/patterns/slider/) keys for its cursor: Left and Right by the snap step, Up and Down by a bar, Home and End (or Cmd or Ctrl with Left and Right) to the song's ends. Its value text is "Bar 17, beat 3". **Departure:** moving the cursor does not locate; Enter does. *Why:* an arrow press must not make the music jump.
- **What a screen reader hears:**
  - A group: "Drums, Automation, 3 lanes, expanded".
  - A lane: "Lane 9, Filter sweep, Small, 0.42 at bar 17, drives SVF Cutoff".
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
5. **Heights and the dock's layout are view state.** *Why:* they do not change the sound.
6. **The dock arranges nothing.** It holds no sections, clips, or tracks. *Why:* ADR-0011: what plays when is patched.

## In the patch file

The lanes are module data ([module data](module-data.md#lanes)). The dock's view is saved beside the module positions:

```ron
Patch(
    version: 1,
    dock: Some(Dock(open: true, height: 240.0)),
    modules: [
        PatchModule(id: 9, kind: "loom.mod.automation@1", position: Some((0.0, 600.0)),
            lane_heights: [Large, Small, Collapsed],
            data: {
                "lanes": Lanes(lanes: {
                    0: Lane(label: "Filter sweep", points: [(0.0, 0.2, 0.0), (256.0, 0.9, 0.4), (512.0, 0.2, 0.0)]),
                    1: Lane(label: "Delay mix", points: [(128.0, 0.0, 0.0), (192.0, 0.6, 0.0)]),
                    2: Lane(points: []),
                }),
            }),
    ],
)
```

- `dock` is left out when the dock is closed at its default height.
- `lane_heights` lists the lanes in use in order, and is left out when every lane is Small.
- The Follow toggle and Snap are saved in `Dock` too, left out at their defaults (on, and Beat).
- Older patches without these fields open with the dock closed and every lane Small.

## Acceptance criteria

The automated ones are tests; the others are manual checks listed in the pull request.

- [ ] The registry has `loom.mod.automation` with outputs `lane1` to `lane8` and one Lanes slot, and its module text passes the text checks (registry test).
- [ ] A lane's value at points, between points at bends of -1, 0, and 1, before the first point, after the last, and at a jump equals `Curve::value_at`'s segment rule and the hold rule (loom-core tests).
- [ ] Reading with the kept segment number equals reading by halves at every position, for rising positions and for seeded random jumps (loom-core test).
- [ ] Reference renders of a patch with three lanes, a tempo change, and a Locate are bit-identical at block sizes 1, 77, and 512 (module test harness).
- [ ] The module allocates nothing in `process`, also after a jump (`no_alloc` test).
- [ ] A Locate moves the anchor at the next buffer's first frame; the position after it is computed from the anchor; the jump trigger fires once and no skipped bar trigger fires (engine tests, with a stopped and a running transport).
- [ ] With a host source, Locate changes nothing and the status line says why (test).
- [ ] The shown label of a lane's output is the player's label on the tile, in the inspector, in the matrix, in hover text, and in the accessibility tree, all from one function, and the descriptor's label when the label is empty (headless `Ui` tests).
- [ ] **64 lanes from the dock alone:** from an empty patch, Add lane pressed 64 times gives 8 Automation modules with 8 lanes each, numbered 1 to 64, each press one undo step, with no canvas pan or zoom and no step on the canvas (headless `Ui` test).
- [ ] Deleting a lane removes its cables and assignments in one undo step; undo brings back all of them (test).
- [ ] Ctrl+Tab and Ctrl+Shift+Tab cycle the canvas, the dock, the Panel pane while open, the right column, and the toolbar, in that order, and return to each region's last focus (headless `Ui` test).
- [ ] Escape steps out of a grab, a lane, and the lane list in turn, and leaves the dock open (headless `Ui` test).
- [ ] The lane list's keys of the table above, including the no-fn routes for Home and End (headless `Ui` test).
- [ ] Each lane and point has the name and value text above in the accessibility tree; collapsed lanes stay in it (headless `Ui` test).
- [ ] Lane heights, the dock's height, open state, Follow, and Snap survive a save and reopen, and changing them makes no undo step (test with a temporary file).
- [ ] A lane's GPU data is not rebuilt while only the playhead moves (canvas test).
- [ ] Under reduced motion the playhead moves once a beat (test).
- [ ] With VoiceOver and with NVDA, the dock is announced as the Automation region, and a lane, a point, and the ruler read as above (manual check).
- [ ] The Automation module's sheet is drawn and looked at ([module view](../dev/module-view.md)) (manual check).

## Limits and sizes

- **A Lanes slot** holds 8 lanes of up to 4,096 points ([module data](module-data.md#lanes)).
- **In memory,** a point is 16 bytes (an `f64` position, an `f32` value, an `f32` bend). A full module is 8 × 4,096 × 16 = 524,288 bytes, 512 KB, plus its labels. 64 full lanes are 4 MB.
- **In the patch file,** a point written in full precision takes at most about 46 bytes, and a snapped point such as `(256.0, 0.9, 0.4), ` about 20. A full module is at most about 1.5 MB of text, and about 650 KB when snapped. The 64 MB patch limit ([files](files.md#when-something-fails)) holds about 40 full modules in the worst case.
- *Why 4,096:* at 120 BPM it is about seven points a beat over five minutes, or one a beat over 34 minutes.

## Out of scope

Named so they are not built by accident. None has an issue yet; the M3.5 build issue lists them as later work.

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
| How many modules the dock shows | All of them together, numbered across groups; Add lane makes a module when the last is full | [Lanes in the dock](#lanes-in-the-dock) |
| Data (navigator, 2026-12-08) | A new Lanes kind, 8 lanes, 4,096 points of `f64` beats each; the curve's segment rule | [module data](module-data.md#lanes) |
| A port's label from data | A rule of its own, one function for every view | [A port label from module data](#a-port-label-from-module-data) |
| Escape in the dock | Steps out; the dock is non-modal and does not close on Escape | [Where it is](#where-it-is-and-opening-it) |
| Locate in the first version | Yes, as a transport jump on the anchor | [Locate](#locate) |
| Lane heights | View state, saved with the patch's view, no undo step | [Lane heights](#lane-heights) |
| The Curve module and the dock (Brylie, 2026-12-08) | The Curve module edits in the larger view; the bottom dock is Automation's | ADR-0077 |

## Open points

None.
