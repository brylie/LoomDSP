# Free Places Specification

Where a tile may stand on the canvas, so that no edit leaves one module on top of another.

- **Kind:** living specification.
- **Status:** Agreed and Implemented.
- **Decision behind it:** none of its own. Builds on [ADR-0010](../adr/0010-own-patch-canvas.md) (the canvas is free-form; positions belong to the app).
- **Use case and requirements:** FR-CANVAS-01 (add, move, and delete modules), FR-CANVAS-05 (copy, paste, and duplicate), FR-CANVAS-06 (keyboard).
- **Prior art:** window managers and board editors that put a dropped item on the nearest free place. The panel's Edit has the same idea for its widgets ([panels](panels.md#moving-and-resizing)).
- **Code:** the rule is in `crates/kudelma-canvas/src/free_place.rs`, plain functions of rectangles with no UI types of the scene or the app. The drag and the arrow keys are in `crates/kudelma-canvas/src/input/tile_move.rs`. The edits that add tiles use it through `crates/kudelma-app/src/browser/placement.rs`, and a tile that grows through `crates/kudelma-app/src/growth.rs`.

## Goal

> I drag a module across a full patch and let go. It never ends up on top of another module, I see where it will land before I let go, and nothing else in my patch moves.

Tiles on top of each other hide ports, controls, and cables, and a stack of them says nothing about the patch. So a player never has to make sure of it: the canvas does.

## The rule

1. **A place is free** when at least one grid step is left between the tile and every other tile of the level. *Why the step:* the port jacks stand on a tile's edges and need the room. A tile that is already in the patch and moves or grows keeps a smaller gap that it had: towards a neighbour that stood nearer than one step, a place is free if the two do not overlap and the gap is no smaller than it was. *Why:* such a tile must not jump past a neighbour it always stood beside. The gap is the larger of the distances on the two axes. Two tiles that overlap have no gap to keep, so they need the whole step.
2. **The nearest free place** is the free grid point nearest to the wished one, for the tile's top-left corner, by straight-line distance. Of two that are as near, the higher one wins, and then the one further left.
3. **Several tiles are placed as one group.** They keep their places relative to each other. The wished point is the top-left corner of the box around them. Each tile of the group must be free, but the box may hold another tile in a gap.
4. **Other tiles never move.** *Why:* the player put them there.
5. **One rule for every edit** that puts tiles somewhere, at every level, also inside a sub-patch. *Why:* a player learns it once.

## Dragging

6. **Dragged tiles follow the pointer,** snapped to the grid, and may pass over other tiles while the button is down.
7. **An outline shows the landing.** While the dragged tiles are over a place that is not free, a dashed outline of each stands where it will land. Over a free place there is no outline, because the tiles are already where they will be. The outline is dashed so that it differs in shape from the solid outline of a selected tile ([visual system](visual-system.md#selection-and-focus)).
8. **On release the tiles go to the landing.** A drag that is cut off, as when the window loses the focus, lands in the same way.
9. **Escape puts everything back** where the drag began, and ends the drag. It leaves no undo step. The selection stays.
10. **One drag is one undo step,** landing included. Undo returns the tiles to where the drag began ([undo](undo.md)).
11. **The landing is worked out once for each grid step of the pointer,** from the places the tiles had when the drag began, never once for each frame. The outline is drawn over the canvas, for the tiles on screen only, so no canvas data is rebuilt for it. *Why:* a drag stays smooth in a large patch.

## Arrow keys

12. **A step into a place that is not free goes on in the same direction** to the first free place. Shift and an arrow does the same from ten steps on. The selected tiles move as one group. *Why not the nearest place:* a key names a direction, and a tile that went another way would surprise.
13. A screen reader finds the tile at its place after the move, as for every move ([canvas accessibility](canvas-accessibility.md)).
14. While the pointer drags tiles, an arrow key moves nothing.

## Edits that add tiles

15. **Each edit has a wished place, and the tiles go to the free place nearest to it.** A wished place that is free is kept.

| Edit | Wished place |
|---|---|
| Add at the pointer (A, a double-click, a right-click) | The pointer, snapped to the grid |
| Add with the toolbar's button | The centre of the visible canvas, and inside the view when the tile fits there ([module browser](module-browser.md#adding)) |
| A library item, a saved group, a built-in abstraction, an empty slot | As a module: the pointer, or the centre of the view |
| Paste | The pointer, or the centre of the visible canvas ([clipboard](clipboard.md#where-a-paste-lands)) |
| Duplicate | Two grid steps right of and below the original |
| Add scope, Add meter | Right of the output or the point on the cable ([panels](panels.md#add-scope-and-add-meter)) |
| Make sub-patch | Where the selection was |
| Dissolve sub-patch | Where the tile was, with the inside's arrangement |
| Add member | Right of the other members ([sub-patches](sub-patches.md)) |

16. Placing the tiles is part of the edit's one undo step.

## Resizing

17. **A drag on the resize corner stops one grid step before a neighbour** ([resizable tiles](panels.md#resizable-tiles)). The outline of the new size stops there too. Alt and an arrow key stops at the same place.
18. A neighbour never makes a tile smaller than it is.

## A tile that grows

19. **A tile that a setting makes larger makes room.** If it still clears its neighbours, it stays. Else it goes, alone, to the free place nearest to where it stands, and no other tile moves. Examples are the Pitch Quantiser with its own scale, the Level Meter with its history, a slot with a new part, and a sub-patch whose panel or ports grow. *Why the one that grew:* the others stand where the player put them.
20. **It is part of the setting's own undo step,** at the end of the edit. For a control that is dragged, that is the release. For arrow keys on a control, it is when their step closes, 500 ms after the last press ([undo](undo.md)). A tile that gets smaller stays.
21. **Only an edit the player makes in the app moves a tile.** A change that comes from MIDI, a mapping, or modulation never does. *Why:* a layout must not jump during a performance. Undo, redo, and opening a patch move nothing either. Such a tile is put right when it is next moved.
22. **A sub-patch's tile makes room on its own level,** also while the player is inside the sub-patch. A value that a sub-patch exposes can make a tile inside it larger. That tile stays, because the layout inside belongs to the sub-patch and not to one value of it.
23. **The move is seen.** A dashed outline slides from the old place to the new one in 200 ms, fast at first and slow at the end. The tile itself is on its new place at once. *Why an outline:* a tile that moved with each frame would build all the canvas's tiles again each time. With reduced motion there is no slide.
24. **The view follows the least it can.** If the tile leaves the view, the view pans the least that shows it, at the same zoom. A tile that was out of view before does not move the view.
25. **The control the player used keeps the focus.** The status line says the move after what the edit says, and a screen reader hears it: "Pitch Quantiser grew and moved 5 steps down to stay clear." For a tile above the shown level it ends with ", one level up".

## Patches that have overlaps

26. **Opening a patch moves nothing.** A patch with tiles on each other, or nearer than one grid step, opens as it was saved. *Why:* the player's file is theirs, and a tile that moved on its own would be a surprise.
27. **Only a move puts such a tile right.** When the player moves it, by a drag or by the keys, it lands by the rules above. Tiles that were only too near keep their gap (rule 1). A click, or a drag back to where it began, moves nothing.

## Acceptance criteria

All are in `crates/kudelma-app/src/free_place_tests.rs`, through the headless window, unless another file is named.

- [x] The place found is the nearest free one, compared with a search of every grid point, with ties by top and then left; a group is tested tile by tile (rules 1 to 3; `crates/kudelma-canvas/src/free_place/tests.rs`).
- [x] A drag onto a tile lands beside it, the other tile stays, and undo returns to the start in one step (rules 4, 8, 10; `a_drag_onto_a_tile_lands_beside_it_in_one_step`).
- [x] A drag to a free place stays there (rule 6; `a_drag_to_a_free_place_stays_there`).
- [x] The outline shows only over a place that is not free, and stands where the tiles land (rule 7; `crates/kudelma-canvas/src/input/tile_move/tests.rs`: `the_outline_stands_where_the_tile_lands`).
- [x] Escape puts a drag back and leaves no undo step, and an arrow key during it moves nothing (rules 9 and 14; `escape_puts_a_drag_back`).
- [x] A drag that is cut off lands (rule 8; `a_drag_cut_off_lands`).
- [x] Several selected tiles land as one group (rule 3; `a_group_keeps_its_arrangement`).
- [x] An arrow goes past a tile in its way, and a screen reader finds the tile there (rules 12 and 13; `an_arrow_goes_past_a_tile`).
- [x] Paste, duplicate, and an add at the pointer go beside what is there (rule 15; `adds_and_pastes_go_beside_what_is_there`), and so do Add scope and Add meter (`add_scope_goes_beside_what_is_there`), a saved group, a built-in, and a slot (`inserts_go_beside_what_is_there`), and a new member (`a_new_member_goes_beside_the_others`).
- [x] The rule holds inside a sub-patch, and for Make sub-patch and Dissolve (rules 5 and 15; `the_rule_holds_inside_a_sub_patch_and_around_it`).
- [x] A resize stops one step before the neighbour, by the corner and by the keys (rule 17; `a_resize_stops_before_the_neighbour`).
- [x] An old patch with an overlap opens as saved, and only a move puts it right (rules 26 and 27; `an_old_overlap_is_put_right_only_by_a_move`, and `a_drag_back_to_an_old_overlap_moves_nothing` in the canvas's tests).
- [x] A tile that stood too near keeps its gap: it slides along its neighbour by an arrow and by a drag, in one of our own patches (rule 1; `a_near_tile_of_our_own_patch_slides_along_its_neighbour`, and `a_near_pair_keeps_its_gap` in the rule's tests).
- [x] A tile that grows from a setting goes to a free place, alone, in the setting's undo step; the control keeps the focus, and the status line says it; smaller moves nothing (rules 19, 20, and 25; in `crates/kudelma-app/src/growth/tests.rs`: `a_tile_that_grows_goes_to_a_free_place`, `a_tile_that_grows_into_free_room_stays`, `the_words_say_the_way`).
- [x] MIDI never moves a tile, also while the player's own gesture is open (rule 21; `midi_never_moves_a_tile`).
- [x] A swapped slot and a sub-patch's tile make room (rules 19 and 22; `a_swapped_slot_makes_room`, `a_sub_patch_tile_makes_room_on_its_own_level`).
- [x] The outline slides, and with reduced motion it does not (rule 23; `the_move_is_seen_and_reduced_motion_has_no_slide`, and `the_outline_slides_from_the_old_place_to_the_new` in the canvas's tests).
- [x] The view pans to a tile that leaves it (rule 24; `the_view_follows_a_tile_that_leaves_it`).

## Out of scope

- The widgets on a panel in Edit, which have their own rules ([panels](panels.md#moving-and-resizing)).
- Wiring modules by dropping them side by side.
- Tidying a patch that has overlaps, all at once.
- Tiles with no saved position, which are placed when the patch opens ([automatic placement](auto-placement.md)).
