# Zoom to Icons Specification

Zoom out, and each module becomes its icon while the player's own layout closes up, so the whole patch is on screen and can be read. A screen reader goes through the same levels.

- **Kind:** living specification.
- **Status:** Agreed (Brylie, 2026-12-18).
- **Decision behind it:** None (builds on [ADR-0088](../adr/0088-each-module-has-an-icon-in-a-file-of-its-own.md), an icon for each module, and [ADR-0110](../adr/0110-a-choice-may-pick-a-modules-icon.md), an icon for each choice).
- **Use case and requirements:** FR-CANVAS-11, FR-CANVAS-13, NFR-UX-07. With this spec, the farthest step of FR-CANVAS-11 changes.
- **Prior art:** semantic zoom, from information visualisation research: zooming out changes what is drawn, and not only its size. Online maps do it. The order-keeping layout is the one-dimensional compaction used in graph drawing and circuit layout, one axis at a time.
- **Issues:** None.
- **Code:** the tightened layout is `tight.rs` in `kudelma-picture`, and `Drawing::placed` draws it with the library picture's lines. The canvas side is `icons.rs` and its folder in `kudelma-canvas`: the view, its camera, its keys, and its geometry. `kudelma-app`'s `canvas/icons.rs` builds the map from the level on screen.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

"I have 37 modules on the canvas. I want to step back and see how the sound flows, without the knobs. Then I want to go back in to the one module I was thinking about."

"I use a screen reader. I want to hear the patch in large steps first, and the ports and knobs only when I need them. When I talk with the person beside me, who sees the canvas, I want us to mean the same thing."

**Everyone works at the same levels of abstraction, by sight or by ear.** This is the main goal, and it decides between two designs when the rest is equal (Brylie, 2026-12-16).

A canvas that only drops detail does not give this. Its tiles keep their full size, so they become large empty boxes, and half of the library patches still do not fit on the screen.

## Words

| Word | Meaning |
|---|---|
| **Tiles view** | The canvas with modules as tiles, at the Reduced step and closer |
| **Icons view** | The canvas farther out: modules as icons, in the tightened layout |
| **Tightened layout** | The player's layout with its empty room taken out (rules 1 to 4) |
| **Icon scale** | The size icons view draws at: the canvas's zoom over the edge on the way out, so icons view opens at 100% |
| **Anchor** | The module that stays where it is on screen while the view changes |
| **Free space** | The space between two modules that are side by side, or one above the other, with no module between them |
| **Stand apart** | Two modules stand apart when the free space between them is at least twice the usual free space of the level, and at least twice the gap of rule 2. The usual one is the middle value when all are sorted by size, taken for each axis on its own |

## Behaviour

### The levels

| Level | What is seen | What is said, for example |
|---|---|---|
| Patch | The whole patch in icons view | "Drifting Bed. 37 modules, 43 cables." |
| Modules | One icon | "Arpeggiator. From Chord. To Oscillator, Envelope 18." |
| Connections | A tile in the Reduced step | "Pitch from Chord. Gate from Chord. Pitch to Oscillator Pitch." |
| Controls | A tile in the Full step | The control's own name, role, and value |

These are the [outline's levels](canvas-accessibility.md#2-levels-of-detail), in the same words, from the same patch map. "Envelope 18" keeps its number in what is said because the patch has a second Envelope (rule 15). A level between Patch and Modules, for a named part of a patch, waits for groups (FR-CANVAS-07).

### Changing the view

The edge on the way out is the edge of the Reduced step, `canvas.detail.reduced` over `canvas.text.label` (7.5/14, about 53.6%). The edge on the way in is 1.1 times it (about 58.9%), which is an icon scale of 110%.

| Action | Result |
|---|---|
| Zoom out past the Reduced step (wheel, pinch, or Cmd+-, Ctrl+-) | Icons view, at an icon scale of 100% |
| Zoom in past 110% in icons view | Tiles view at the edge on the way in, with the anchor in place |
| F or Home | Fits the patch, as now. If it does not fit at the edge on the way out, it is shown in icons view, at the icon scale that fits, and never over 100% |
| Cmd+0 (Ctrl+0) | Tiles view at 100%, about the anchor |
| Enter or a double-click on an icon | Tiles view at the Full step, never farther out, with that module selected and in view and its first control focused; a module with no control keeps the focus on its tile. *Why:* the status bar says "Enter for its controls", so the controls must be drawn and in the accessibility tree when Enter lands |

### In icons view

| Action | Result |
|---|---|
| Click an icon | Selects the module. The inspector shows it, as for a tile |
| Shift-click, Cmd-click (Ctrl-click) an icon | Adds it to the selection or takes it out, as for a tile |
| Click on empty canvas | Clears the selection |
| Arrow keys | Move the focus to the nearest module on that side. They stop at the edge |
| Tab, and `[` and `]` | As in tiles view: reading order, and following a cable |
| Drag anywhere | Pans. An icon can not be moved |
| Delete, copy, undo, and redo | As in tiles view |
| Paste, or add a module | Goes to tiles view first, where the new tile is placed |

The nearest module on a side is the one whose middle is that way from the focused one's middle by more than it is across, with the smallest distance. With none that way, the focus stays. *Why:* a cone of a quarter turn picks what the eye calls "to the right", and a module that is only a little lower is still found.

## Rules

### The layout

1. **It is the player's layout, tightened.** A module whose left edge is left of another's is never right of it in icons view, and one whose top edge is above another's is never below it. They may come to share a column or a row. *Why:* the player placed the modules, and finds them by that place. The [library picture](patch-library.md#the-picture) sorts by signal flow instead, because its reader has never seen the canvas.
2. **Columns first, then rows.** Modules are taken by their left edge. Each goes in the first column that keeps rule 1 and is at least one column right of every module already placed that shares some height with it on the canvas, or that has a cable or a modulation to or from it. Rows follow in the same way, by top edge, among modules in the same column. Where two modules stand apart on the canvas, a small gap stays between them: `picture.apart_column` (40 px) more between columns, or `picture.apart_row` (44 px) more between rows. *Why:* modules that sit side by side stay side by side, and a cable is never hidden between two icons of one column. The small gaps show which modules belong together and the order of the flow, and the player still knows where they are (Brylie, 2026-12-16, through the navigator).
3. **Equal places go by module ID.** Two modules at the same place take two rows, the lower ID first. *Why:* the same patch always gives the same picture, and no icon covers another.
4. **It is never saved.** It is worked out from the tiles' places, when one of them, or a cable, changes. *Why:* two sets of places would drift apart. A value, a light, or a meter changes neither, so it builds nothing (`a_value_change_builds_no_new_map`). A choice that picks an icon, such as an Oscillator's Shape, swaps that icon in the map there is, at once, however it was changed; the layout and the lines stay (`a_new_shape_swaps_the_icon_alone`). The icon follows what is set, and not modulation of it (`modulation_of_shape_leaves_the_icon`). The window's thread only reads the level and the places; the tightened layout and the lines are worked out away from the window's own work, since a large patch takes long (1.3 s for the 97-module patch in a release build): until they come, the canvas shows the tiles, or the map it had, and icons view opens as soon as the map is there. *Why:* the window never waits.
5. **Sizes are the `picture` tokens** of the library picture: the square, the icon, the radius, and the lines. Names are 12 px (`type_scale.body`), the smallest text size of 12 px or more, not the site's 11 px, because in the app they sit beside 14 px text (designer, 2026-12-18). Each name is one line and is never cut. A name wider than its column runs past its square on both sides, centred, and where it would reach the next name in its row, that column and the ones right of it move right to keep 4 px between them. A name is at least twice as far from the square above it as from its own. A name is `surfaces.text` on a box of `surfaces.canvas`, 14.4:1 in the dark style; the uses table checks that pair at the 4.5:1 text floor (`every_checked_colour_meets_its_floor`). *Why:* a name on two lines reads as the caption of the square above it, and the hover text is the only other place to read a cut name. A column is `picture.square` plus `picture.column_gap`, and a row is `picture.row`. No name is left out at 100%. *Why:* a player who knows the pictures on the site can read this view at once.
6. **One line for each pair of connected modules,** coloured by signal type and thicker for stereo. Modulation is dashed, and dotted when it is off.
7. **Every line is one smooth curve,** like a cable that lies on the floor, from the right edge of the source to the left edge of the target. It leaves and arrives level, has no corners, and has at most one point between its ends. The library picture draws its lines in the same way. *Why:* this view is for how the sound flows, and the eye follows a smooth curve more easily than one with many turns (Brylie, 2026-12-16).
8. **A line bends as little as it can.** It goes round the icons and names in its way where one smooth curve can. Where it cannot, it stays smooth and passes behind something: a name before an icon. A line that goes back is one loop, close under the two icons it joins. *Why:* a line that goes behind an icon looks connected to it, but a line with many turns is harder to follow than one that passes behind a name.
9. **Lines count when a patch is fitted to the screen,** as one can pass above the top row or below the last.

### Names

10. **An icon's name is the module's name alone, with no number:** "Amplifier", not "Amplifier 36" (Brylie, 2026-12-18). *Why:* this view is a picture of how the signal flows, and the number is the module's ID in the patch, so it looks random to a reader. The library pictures leave it out for the same reason ([patch library](patch-library.md#squares-names-and-lines)).
11. **Below an icon scale of 100%, no names are drawn.** The icon says what each module is, and the hovered and the focused icon show their name, unwrapped, in the hover text. *Why:* a name is never drawn under 12 px, and names that are left out one at a time would look like modules with no name.
12. **A name has a box in the canvas colour behind it,** so a line that passes behind it still lets it read.

### The change

13. **The change is one move of 280 ms and not a blend tied to the wheel.** The canvas never rests between the two views. The squares move, and the icons, names, and lines fade in over the last 80 ms of the move into icons view, so the lines do not jump in at once (designer, 2026-12-18). With nothing to draw on, icons view shows no dot grid. *Why:* a half-shrunk tile can be neither read nor used.
14. **The two edges are apart:** the Reduced step's edge on the way out, and 1.1 times it on the way in. *Why:* with one edge, a small movement of the fingers would switch the view back and forth.
15. **The anchor stays in place.** It is the module under the pointer, or the nearest one. From the keyboard, it is the focused module, then the selected one, then the one nearest the middle. If the whole patch fits in icons view, the patch then slides only as far as it must to be in view.
16. **Reduced motion changes the view at once,** with no movement. *Why:* large movement on screen makes some people ill (WCAG 2.2, SC 2.3.3).
17. **It reads the patch and never writes to it.** A change of view is no undo step and does not mark the patch as changed.

### Focus and screen readers

18. **Focus stays on the same module.** When a control or a port has the focus on the way out, the module's icon takes it. On the way back it returns to that control or port, if the focus has not moved. A button held down or a Keys key held on the way out is let go, as when the window loses focus, and a drag or an edit in progress ends. Keys that the cable jump list, the matrix, or a text field owns stay with it in icons view. *Why:* focus is never on something that is not drawn, and nothing stays held behind a control that is not drawn.
19. **The change is said once,** politely: the view, then the focused module at its new level. "Icons. Arpeggiator. From Chord. To Oscillator, Envelope 18." With nothing focused, it says the patch level. *Why:* the arrow keys do different things in the two views, so the player must know which one they are in.
20. **A screen reader hears the module's whole name,** the one its tile, the outline, and the inspector use: the name alone, and its number only where the level has another module of its type ([canvas accessibility](canvas-accessibility.md), rule 4). So one Amplifier is "Amplifier", and two are "Amplifier 36" and "Amplifier 41". The hover text shows the name alone, as the icon does: it is on screen too (Brylie, 2026-12-18; designer, 2026-12-18). Where a choice picks the icon, both say the choice in brackets after the name, as the description of a library picture does: the hover text of a saw is "Oscillator (Saw)", and a screen reader hears "Oscillator 18 (Saw)" where there are two. While modulation holds another choice, both say it too: "Oscillator (Saw, now Sine)". The live word is held for at least 250 ms, so it can be read, also when the app is late or the map is worked out again (`the_words_say_the_live_shape`, `a_late_turn_still_holds_the_live_words`). The name under the icon stays "Oscillator". *Why:* the icon shows the shape, and everyone works at the same level of detail, by sight or by ear. *Why the number:* a screen reader user does not see where two Amplifiers sit, so the number is what tells them apart, and the player beside them sees where each one sits. The name drawn is the start of the name heard, so speech input that says what is on screen still reaches the icon (WCAG 2.2, SC 2.5.3, Label in Name). Names that tell items of one kind apart follow the WAI-ARIA Authoring Practices, Providing Accessible Names and Descriptions: a name is concise, says what the item is first, and is not the same as another item's in the same set.
21. **Arrow keys walk between icons, and move tiles in tiles view.** *Why:* an icon has no place of its own that could be moved, and a grid of things is walked with the arrow keys (WAI-ARIA APG, Grid pattern).
22. **The outline stays as it is.** It gives the order of the signal, and icons view gives the place. Both read the patch map, so they never disagree.

### What icons view does not do

23. **No cable is made or removed in icons view.** *Why:* one line stands for every cable between two modules, so the picture can not say which port is meant.
24. **The small map is hidden in icons view.** *Why:* it shows the tiles' places, which icons view does not draw, and nearly every patch fits whole as icons (see What was measured), so it would show the same thing twice.
25. **A panel that is edited has no icons view.** It has one tile, and zooming out shows it as before.

## What was measured

The rules above, run on the top level of all library patches, with the real tile sizes.

| | Tiles at the Reduced step (53.6%) | Icons at 100% |
|---|---|---|
| Patches that fit whole on a canvas of 1,280 by 720 px | 41 of 80 | 75 of 80 |
| Lines that go behind an icon | | 30 of 953 |

The numbers come from `library_patches_fit_in_icons_view` in `kudelma-app`, which prints them.

## Acceptance criteria

- [x] For every library patch, the tightened layout keeps rule 1 for each pair of modules, and no two icons are in one place (`library_patches_fit_in_icons_view`).
- [x] Two modules that stand apart on the canvas have one small gap between them, and no gap is larger than that because of the player's space (`groups_that_stand_apart_keep_one_small_gap`).
- [x] Every line leaves and arrives level, has no corner, and has at most one point between its ends. In the library patches, at most 10 of 100 lines go behind an icon (`library_patches_fit_in_icons_view`).
- [x] The same patch gives the same layout each time, and a change of view leaves the patch file and the undo history as they were (`the_layout_is_the_same_each_time`, `zooming_out_shows_icons_and_says_so_once`).
- [x] Zooming out past the edge on the way out and in past the edge on the way in changes the view once each; moving between them changes nothing (`the_view_changes_once_at_each_edge`).
- [x] The anchor's centre moves by less than 1 px through the change, when the patch does not need to slide (`the_anchor_stays_in_place`).
- [x] With reduced motion, the first frame after the change is the final one (`reduced_motion_changes_at_once`).
- [x] A focused knob gives its focus to the icon on the way out, and has it again on the way in (`the_focused_knob_comes_back`, `a_focused_knob_gives_its_focus_to_the_icon`).
- [x] The change is announced once, in the words of rule 19 (`zooming_out_shows_icons_and_says_so_once`).
- [x] No icon draws a number in its name, and a screen reader hears the number only where two modules of one type share the level (`library_patches_fit_in_icons_view`, `a_screen_reader_finds_the_icons`, `the_picture_leaves_out_the_numbers_and_the_words_keep_them`).
- [x] A new Shape changes the icon at once and works out no layout and no line, and the hover text and a screen reader say it (`a_new_shape_swaps_the_icon_alone`, `a_map_that_comes_late_shows_the_shape_set_since`, `the_shape_is_said`).
- [x] Every action in the two tables works with the keyboard alone, with no F-key, Page Up, Page Down, Home, End, or number pad (`arrows_walk_between_icons`, `frame_goes_to_icons_when_tiles_do_not_fit`, `frame_from_the_default_zoom_shows_a_large_patch_as_icons`).
- [x] The change holds the canvas's frame budget with the 97-module patch (`polysynth-large.ron`, release build, Apple M1 Pro, 2026-12-18). The window's thread reads the level in 0.3 ms; the map's 1.3 s is background work. A harness frame takes 0.03 ms during the move and in icons view, against 0.11 ms for tiles. With `--measure` (a redraw every frame, camera still) at zoom 0.5, icons view ran at 63 to 72 fps and the same build with icons view switched off, so tiles at that zoom, at 58 to 66 fps: icons view costs no more than the tiles it replaces. Tiles at 0.55 run at about 95 fps. The drop is a step at the Reduced step's edge itself (`polysynth-large.ron`, tiles: 99 to 101 fps at 0.537, 66 to 72 fps at 0.535), and the 8-module `fm-feedback.ron` drops the same way (84 to 93 fps at 0.55, 53 to 59 fps at 0.5). There the canvas does less: no meters and no overlay uploads, and less CPU (30% against 40%). So the frames are not slower to build; the window presents fewer of them while nothing on screen changes, about the display's 60 Hz pace (vsync, one frame in flight). It is not a cost of icons view or of the patch's size. Ruled out: the fade's cover (drawn only during the 80 ms fade), uploads of the map's buffers (once per map), the 2,441 line shapes and the painted icons and names (A/B with each switched off), and the dot grid (one cheap full-window quad in both views). The fade's cover is drawn only during the 80 ms fade, and the map's buffers are uploaded once per map.
- [x] A player who uses a screen reader can find a named module, hear what feeds it, and reach its first knob (`a_screen_reader_finds_the_icons`, `enter_on_an_icon_reaches_its_first_knob`).

## Out of scope

- Making, moving, or removing cables in icons view.
- Moving modules in icons view.
- A level for named parts of a patch. It needs groups (FR-CANVAS-07).
- A form for comments and groups at this size. It is decided with FR-CANVAS-07.
- Live marks on icons, such as a light on a module that sounds.
