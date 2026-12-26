# Module Browser Specification

A searchable list of module types that adds the chosen module to the canvas, where the user is looking. It is for everyone who builds a patch, and fastest for users who know what they want.

- **Kind:** living specification.
- **Status:** Implemented, with the built-in abstractions and slot rows of [#700](https://github.com/brylie/LoomDSP/issues/700); see [Groups](#groups). The family icon in place of the swatch is Agreed at the M2.5 plan sign-off and Implemented with [#944](https://github.com/brylie/LoomDSP/issues/944) (2026-11-30): a built-in sub-patch's row takes the sub-patch's icon too, and a slot's row, which has no family, keeps the icon's room empty. The headings and the rows the patch would refuse are Implemented with [#595](https://github.com/brylie/LoomDSP/issues/595).
- **Decision behind it:** [ADR-0010](../adr/0010-own-patch-canvas.md) (fast insertion on our own canvas).
- **Use case and requirements:** FR-CANVAS-03, FR-CANVAS-06, NFR-UX-01, NFR-UX-05.
- **Prior art:** many node editors open a search box at the pointer when you press a key on the canvas, and add the chosen node there. We use the idea, not any product's layout or wording.
- **Issues:** [#11](https://github.com/brylie/LoomDSP/issues/11), [#595](https://github.com/brylie/LoomDSP/issues/595)
- **Code:** `crates/kudelma-app/src/browser.rs` (search, model, and panel), `crates/kudelma-modules/src/search_words.rs` (the search words), `crates/kudelma-app/src/browser/access.rs` (what a screen reader finds), `crates/kudelma-canvas/src/widget/event.rs` (`CanvasEvent::OpenBrowser`).

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

"I know I want a filter. Let me type `filt`, press Enter, and have it appear where my pointer is, so I can cable it up straight away."

Before the browser, the toolbar had a drop-down of module IDs and an Add button. It listed every ID in one long list, showed nothing about what a module does, and put the new module wherever auto-layout found space, often off screen. A user had to know the ID, find it, and then find the new tile.

## Behaviour

### Opening the browser

| Gesture | Where the browser opens | Where the module goes |
|---|---|---|
| `A` with the pointer over the canvas | At the pointer | At the pointer, snapped to the grid |
| `A` while the canvas has the keys and the pointer is elsewhere | At the centre of the canvas | Nearest free grid position to the centre of the visible canvas |
| Double-click on empty canvas | At the pointer | At the click, snapped to the grid |
| Right-click on empty canvas, with no move between press and release | At the pointer | At the click, snapped to the grid |
| "Add module" button in the toolbar | At the centre of the canvas | Nearest free grid position to the centre of the visible canvas |

The panel's corner goes at that point, moved in as needed so the whole panel stays inside the canvas. *Why:* the toolbar button opens it at the canvas centre, not under the button, because only the canvas knows its camera, and so where the centre is in the patch.

The browser is a floating panel, 480 px wide (`chrome.panels.browser_width`), on a menu's raised surface with no outline ([visual system, Menus](visual-system.md#menus); designer, 2026-12-19): a search field on top, a list of matches below, and the highlighted module's description and ID at the bottom. The search field has keyboard focus as soon as the browser opens, so the user can type at once.

### Searching

- Each module shows its family's icon, 12 px, before its **name**, with its **family** word beside it while searching (under a heading, the heading and its group say it; see [Headings](#headings)), and no swatch ([visual system, Family icons](visual-system.md#family-icons); [ADR-0029](../adr/0029-module-families-and-a-shared-palette.md), [ADR-0052](../adr/0052-signal-colour-and-shape.md)). A library item and a built-in sub-patch show the sub-patch icon. A saved group's row has no icon, and keeps the icon's room empty as a slot's does: the sub-patch icon's word would tell a screen reader "Sub-patch", and a group is not one. A slot's row has no family, so it keeps the icon's room empty and the names line up. The icon is decorative, so the row's accessible name holds its word: a module's family, or `Sub-patch` for a built-in, whose mark says only `Built in` (`Synth voice, Sub-patch, Built in`). So the icon is never the only cue. The highlighted module's **ID** shows under its description at the bottom, in a quieter style, so no row is cut and the scrollbar covers no text ([#457](https://github.com/brylie/LoomDSP/issues/457)).
- The highlighted row is a raised button, the secondary role's, as a menu's highlighted row is, never an orange outline: orange is only for a value the player set. Its family word takes the row's text colour there, so it stays readable (at least 4.5:1, tested).
- An empty search lists every module by family, in the family order of the [visual system](visual-system.md#module-families), then by name.
- Typing filters the list. A module matches when every word of the query is found in its name, ID, category, family, description, or [search words](#search-words), ignoring case. Example: `osc saw` matches `core.osc.oscillator`, whose description names its shapes; `filter` matches every module in the Filter category.
- Results are ranked: a name that begins with the query as whole words first ("phase" finds Phase and Phase Mirror), then a name with the query as whole words later in it ("meter" in Level Meter), then a name that only starts with it ("phase" in Phaser), then a word in the name that starts with it, then other matches in the name, ID, category or family. Next come the rows with a search word that says the query as whole words, then those whose description does, then the rows whose description holds only a part of a word, and last the rest. So "swing" shows the Clock, which has the search word, above the Pendulum, whose description only mentions a swing. *Why:* a search word is chosen for the module, and a description may use the same word for something else. Ties keep the empty-search order. *Why whole words first:* a player who types "phase" wants the phase modules, not every name that happens to begin with those letters.
- With no matches the list says "No modules match. Clear the search to see every module."
- The first result is highlighted after each change to the query.
- Below the list, the highlighted module's one-sentence `description` is shown, so the user can tell what it does before adding it.

### Search words

**Status:** Implemented.

Each module and each built-in abstraction can have a few hidden search words: words a player may type for it that its name and description do not say. "Glide" finds Slew, "compressor" finds Dynamics, and "sustain pedal" finds Note Hold.

- **They are never shown,** and a screen reader does not read them. The row and the area under the list look the same however it was found. *Why:* they are other people's words for the module, and the name and description are ours.
- **They are the general words of synthesis,** with their common spellings and short forms (`equaliser`, `equalizer`, `vca`). Never a product's or a maker's name (ADR-0018).
- **They promise only what is there.** A word for something no module does finds nothing. *Why:* a wrong result costs a player more time than an empty list.
- **One table holds the modules' words** (`kudelma-modules`, `search_words.rs`), keyed by the module. Every module has a row, even an empty one, and a test fails for a missing row. A row of a module that is gone does not compile. A built-in's words stand beside its name (`builtin.rs`).
- **A test holds a list of common words** and the modules each must show before the list scrolls (`COMMON_WORDS`), and a list of words for things not built, which must find nothing. When a player's word finds nothing, add it there first.

### Groups

Agreed on the plan for [#700](https://github.com/brylie/LoomDSP/issues/700), 2026-11-14, and Implemented.

The list holds four kinds of row, in this order in an empty search. A saved group is a library item with its own mark (Agreed on the plan for [#1094](https://github.com/brylie/LoomDSP/issues/1094), 2026-12-07, and Implemented):

| Group | Row text | Mark | What the area under the list shows | Menu |
|---|---|---|---|---|
| **Built-in abstractions** | The abstraction's name, such as `Synth voice` | `Built in` | Its one-sentence description; detail `Built in, inserted as a copy` | None |
| **Modules** | The module's name | Its family | Its description; detail its ID | None |
| **Slots** | `Filter slot`: one per role that a registered module or a library item fills | `Slot` | The role's description and `Add an empty slot, then swap a part in from its menu or the inspector.`, and for a Filter, Wave Shaper, or Effect role `While empty, it passes its input through.`; detail the role's kind | None |
| **Library items** | The patch's name | `Sub-patch` | `A sub-patch from your library, inserted as a copy. Right-click it to insert it linked.`; detail its path | Insert linked |
| **Library items**, a [saved group](sub-patches.md#saved-groups) | The patch's name | `Group` | `A group from your library: adds its modules, with the cables and settings they were saved with.`; detail its path | None |

- The area under the list has a fixed height, room for four lines of description and the detail line. A module's summary has at most 212 characters, which leaves a margin for wider fonts (`every_summary_fits_the_browsers_about_area`). If a font still wraps one to a fifth line, the description is cut at the bottom and the detail line under it still shows (`the_longest_description_keeps_its_id`). The full text stays in the accessible name.
- *Why built-ins first:* a new player should find the Synth voice without scrolling past every module.
- A query keeps the group order and ranks by name within each group, with two exceptions. A library item whose whole name is the query, ignoring case, comes before the modules that match only through their description or search words. *Why:* a player who types the full name of their own patch "Drone" and presses Enter wants that patch, not a module that a hidden word finds. Only the exact name counts, so a large library does not push "compressor" down. And a built-in that matches only through its description or its search words comes last, after your library. *Why:* many built-ins mention a filter or noise, and a player who types "noise" and presses Enter wants the Noise. A built-in matches its name, `sub-patch`, `built in`, its description, and its search words; a slot row matches its role's name, `slot`, and the role's kind; a library item matches its name and its mark, `sub-patch` or `group`.
- Slot rows are worked out again when the library folder has been read, so a Voice row appears once a library item fills Voice. A library item's role kinds are resolved through the registry, and an unknown or newer one adds no row. The highlight stays on the same row (by its UI ID) when the rows change.
- Row IDs come from what a row shows, inside the list and a group of its kind: `browser/list/builtin/<file stem>`, `browser/list/module/<type id>`, `browser/list/role/<role id>`, `browser/list/library/<path>`. A kind that can stand in two places has a second group: `module-mentions` and `builtin-mentions` for rows that match only through their description or search words, and `library-exact` for an item whose whole name is the query. The group depends only on the row and the query, so a row keeps its ID when the library loads. While the search is empty, a module row is in its family's group instead, keyed by the family's name: `browser/list/filters_and_effects/core.filter.multimode`, so the group a screen reader finds holds it (Headings). The list is a scroll container of the runtime's, which keeps its offset by its UI ID, so the rows sit under it. A screen reader reads a row's name, the word its icon stands for when the mark does not already say it, and its mark, and leaves the mark out when the name already ends with it (`Filter slot`, not `Filter slot, Slot`). So, while searching, a module reads `SVF, Filters and effects`, a library item `Pad, Sub-patch`, a saved group `Bass voice, Group`, with the description `Modules to add, from Bass voice.ron`, and a built-in `Synth voice, Sub-patch, Built in`. Under a heading, the word the heading says is left out (Headings).
- Picking a built-in inserts it as a copy ([sub-patches](sub-patches.md#built-in-abstractions-agreed-2026-11-14)); picking a slot row adds an empty slot ([sub-patches](sub-patches.md#empty-slots-agreed-2026-11-14)). Both become the only selection, as a module does.

### Headings

Agreed on the plan for [#595](https://github.com/brylie/LoomDSP/issues/595), 2026-12-08.

- **An empty search shows a heading over each group:** `Built in`, then one per module family in the family order of the [visual system](visual-system.md#module-families), named by the family's label (`Sources`, `Filters and effects`, and so on), then `Slots`, then `Your library`. A group with no rows has no heading. Headings are the families of [ADR-0029](../adr/0029-module-families-and-a-shared-palette.md), not the categories of [ADR-0075](../adr/0075-one-set-of-rules-for-module-ids-categories-and-names.md): there are about twenty categories, so a heading for each would stand over every two or three rows. *Why:* browsing is how a beginner learns what exists; a heading groups rows at a glance, where the same word repeated on every row does not.
- **A row under a heading leaves out what the heading says.** A module row keeps its family icon and drops its family word; a built-in drops `Built in`. A slot row's name already ends in `slot`. A library row keeps `Sub-patch` or `Group`, which differ from row to row.
- **While a query is typed there are no headings,** and every row shows its mark again, as in the Groups table. *Why:* a filtered list is short and ranked, and headings would break the ranking up.
- **A heading is a label, never a row.** Down, Up, Page Down, and Page Up move between rows and skip headings; a page is the list's visible height, and the highlight lands on the row nearest that far. When the highlight lands on a group's first row, the list scrolls so its heading shows too. A press on a heading does nothing and keeps the highlight. The first row, not a heading, is highlighted when the browser opens.
- **Look:** a heading is in the small text, in the quieter colour that the area under the list uses for its detail (`style::SMALL_TEXT`, `style::QUIET`), on a line of its own (`PANELS.browser_heading` tall), with no icon and no hover.
- **A screen reader** finds each heading as a group in the list box, named by the heading and holding its rows, by the grouped options of the WAI-ARIA Listbox pattern ([APG Listbox](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/)). A heading is never an option, so it is never the selected one. A row's accessible name drops the family word where its group names it: `SVF` in the group `Filters and effects`. While searching there are no groups, and the name keeps the family word (`SVF, Filters and effects`).
- **The snapshot** (`App::ui_snapshot()`, `--dump-ui`) shows the browser's query, its rows, the highlight, the area under the list, and each heading with the row it stands over.

### Rows that cannot be added

Agreed on the plan for [#595](https://github.com/brylie/LoomDSP/issues/595), 2026-12-08.

- **The list leaves out a module adding would refuse.** The browser asks the app (`App::refuses`), and adding asks the same function, so the list and adding never disagree. The app asks its own rules first, then the controller's (`Controller::refuses`). So the list leaves out:
  - the Transport: a patch has exactly one, it cannot be deleted, and a patch saved without one gets one as it loads ([clock](clock.md)). A controller with no Transport refuses nothing, and adding one works.
  - a Scale and Tuning module while the patch has one ([scale and tuning](scale-and-tuning.md), One per patch).
  - inside a sub-patch, the Transport and the Scale and Tuning module, which live at the top level.
  - at a level that takes only members, every module, since the level refuses any tile but a member.
- **Hidden, not greyed out.** *Why:* a refused row cannot be used from the browser: the Transport cannot be deleted to make room for another, and the patch's one Scale and Tuning module, or the top level's, is on the canvas already, where the player finds it. A greyed row would still cost a step to every arrow key and page that passes it, and a screen reader would read it as unavailable with nothing to do about it there.
- **What a screen reader hears:** the list box simply holds fewer rows. With the Transport left out, the `Time and rhythm` group reads its other rows, and nothing names the missing one, as nothing names a module that a search leaves out.
- A library item or saved group is never left out for this: a sub-patch is saved without the Transport and the Scale and Tuning module (`kudelma-patch`, `library.rs`), so it never holds one.
- A refusal reached another way (a script or the control channel) shows its own words on the status line, such as `This patch already has a Transport.`

### Keyboard and pointer

| Input | Effect |
|---|---|
| Typing | Edits the query. |
| Down, Up | Moves the highlight. It stops at the ends, it does not wrap. |
| Page Down, Page Up | Moves the highlight by a page. |
| Enter | Adds the highlighted module and closes the browser. Does nothing when there are no results. |
| Escape | Closes the browser and adds nothing. |
| Pointer over a row | Highlights it. |
| Click on a row | Adds that module and closes the browser. |
| Click outside the browser | Closes the browser and adds nothing. |
| Right-click on a library item | Opens its menu, with **Insert linked**. |
| The menu key, Shift+F10, or Alt+Enter, on a highlighted library item | Opens its menu on its first item, so Enter picks **Insert linked** at once. On any other row it does nothing. *Why:* before, only the pointer and a screen reader could open the menu, so a keyboard user could not insert a linked sub-patch (WCAG 2.2, SC 2.1.1); these are the keys that open the canvas's menus from the keyboard ([UI layer](ui-layer.md), section 6, rule 8). |

While a library item's menu is open, the menu has the keys, as every menu does ([UI layer](ui-layer.md), section 6, rule 8): Down and Up move to its item, Enter picks the item the keys are on (and does nothing before a key has moved there), and Escape closes the menu, and the browser only on a second press. Any other key closes the menu and goes on as above.

**Focus and Tab** (agreed 2026-11-21, built 2026-11-24). The browser is a modal dialog holding a combobox and its list box, by the WAI-ARIA patterns ([APG Dialog (Modal)](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/), [APG Combobox](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/)). Focus stays in the search field, which is the dialog's only Tab stop, so Tab and Shift+Tab stay on it; the list box is never a stop of its own, since its keys come through the field. Up, Down, Page Up, Page Down, Enter, Escape, the menu key, and Shift+F10 go to the browser before the field (`Element::takes_first`; [UI layer](ui-layer.md), section 6, rule 6, step 2b), so Up and Down never move the caret, as the combobox pattern has it; the field keeps every other key. The field's edits reach the browser as field events ([UI layer](ui-layer.md), section 8); Enter is the browser's, taken before the field, so the field never commits, and while an input method composes, Enter confirms the composition and picks nothing. A press on a row, or anywhere in the list, leaves the focus in the field ([UI layer](ui-layer.md), section 6, rule 3). Departures from the APG, each kept from this spec: the highlight stops at the ends rather than wrapping (the APG allows either); Escape closes the browser, since the list is always shown, where the APG would close a popup or clear the field. The field keeps its role, a text input with the highlighted row as its active descendant, as it was listened to on macOS; the APG's combobox role is a later change with its own VoiceOver check. When the browser closes, focus returns to what had it.

**A library item's menu** hangs under its row, from the row's left edge, and stays inside the window. It follows its row as the list scrolls, and closes with no choice once the row scrolls out of view ([UI layer](ui-layer.md), section 5, rule 13). A press on the browser closes only the menu; a press outside both closes both. The focus stays in the search field while the menu is open: its highlighted item is the field's active descendant, and the pointer over the item moves no focus ([UI layer](ui-layer.md), section 6, rule 8).

A screen reader finds the browser as a dialog named "Add module": the search field, which keeps the focus, and the list as a list box whose selected option is the highlighted row. A library item offers its menu to a screen reader (ShowContextMenu), opened on its first item, which becomes the field's active descendant ([UI layer](ui-layer.md), section 7, rule 27).

### Adding

- When A, a double-click, or a right-click gives a pointer position, the tile’s top-left corner goes there, snapped to the grid, or to the nearest free place when another tile is in the way ([free places](free-places.md)).
- **Toolbar placement (Agreed).** The toolbar supplies no pointer position. Put the tile’s top-left corner on the [nearest free place](free-places.md#the-rule) to the visible canvas centre where the whole tile fits in the view. If the view is full or too small, use the nearest free grid point even if the tile extends outside the view. This applies to every kind of browser row.
- The new module becomes the only selection.
- Adding is one undo step ([undo.md](undo.md)). Undo removes the module.
- Opening, searching, and closing the browser are not edits and add nothing to the undo history.
- If adding fails, the browser closes and the status bar says what happened and what to do (NFR-UX-05).

## Rules

1. **`A` opens the browser, with no modifier.** Ctrl+A or Cmd+A still selects all. Tab keeps its [canvas focus behaviour](panels.md#keyboard-without-a-mouse). *Why:* one key that always does the same thing is easier to learn than a key whose meaning depends on the selection, and `A` was free.
1. **The search field takes keys while the browser is open.** Canvas shortcuts (Delete, Space for Run, F, Tab focus) do not fire while typing. *Why:* typing `f` in a query must not frame the patch, and Backspace must not delete the selected module.
2. **A pointer-placed module goes as near as it fits to where the user opened the browser,** not where auto-layout finds room. *Why:* the user opened it there because that is where they want to patch. A module that appears off screen breaks the flow, and one on top of another hides it.
3. **The pointer position is taken when the browser opens,** not when Enter is pressed. *Why:* the pointer may drift onto the list while the user picks a row.
4. **What the browser shows comes only from the registry's descriptors** (`name`, `id`, `category`, `family`, `description`) for modules, and from the role descriptors, the built-ins' names and descriptions, and the library items' names and marks for the other groups. *Why:* one source of text (ADR-0016). The search also reads the hidden [search words](#search-words), which are not shown. They are in one table, not in the descriptors, so all of them can be read and compared in one place.
5. **The search code is a plain function with no UI types,** for example `search(registry, query) -> Vec<&ModuleDescriptor>`. *Why:* matching and ranking can then be tested without a window.
6. **The toolbar drop-down goes away.** *Why:* two ways to add a module that behave differently is confusing; the browser covers both.

### Modules held back

**Status:** Agreed.

A module is held back when every choice of one of its parameters is ([Choices held back](panels.md#choices-held-back)). It works, and it is not good enough yet to offer.

- **No list that adds a module has it:** the browser and its search, the slot rows (a slot that only it could fill has no row), a slot's **Swap** menu, a role's help, the index of the [help pages](help-pages.md#modules-held-back), and `kudelma modules`. *Why not marked or greyed out:* a player has nothing to do about it there, as with [rows that cannot be added](#rows-that-cannot-be-added).
- **A patch that has one opens, plays, and can be edited as before.** The tile, its lists, and its **Help** all work, and the outline and a screen reader name it as any other. It can be copied and pasted.
- **A slot that holds one still shows it** in its Swap menu, as the part it has now.
- The control channel and a patch file can still name it by its ID.

## Acceptance criteria

- [x] A module held back is in no row and is found by no word (`a_module_held_back_is_never_offered`). In a patch that has it, its lists and its help work, and the outline and the accessibility tree name it (`a_module_held_back_still_works_in_a_patch_that_has_it`).

- [ ] Given an empty query, the list shows every module it offers by family in the family order, then by name. (test)
- [ ] Given the query `saw`, the first result is the Oscillator, which has a saw shape. (test)
- [ ] Given the query `osc saw`, only modules whose searchable fields contain both words are listed. (test)
- [ ] Given the query `FILTER`, every Filter module is listed (case does not matter). (test)
- [x] Each common word shows what a player means by it before the list scrolls, and a word for something not built finds nothing (`common_words_find_their_modules`, `words_for_what_is_not_built_find_nothing`). A whole search word ranks above a mention in a description (`a_search_word_ranks_above_a_mention`), and a built-in that only mentions a word comes last (`a_built_in_that_only_mentions_a_word_comes_last`). A library item with the exact name comes before modules found by a mention (`a_library_patch_with_the_exact_name_comes_before_mentions`).
- [x] Every module has a row of search words, and every row a module (`every_module_has_a_row_and_every_row_a_module`).
- [ ] Given a query with no matches, the list is empty and Enter adds nothing. (test)
- [ ] With the pointer over the canvas, pressing `A` opens the browser at the pointer with the search field focused. (manual)
- [x] With the pointer outside the canvas, `A` opens the browser and Enter adds the chosen module (`keys_add_connect_edit_and_save_with_the_pointer_outside`).
- [ ] Typing a query and pressing Enter adds the highlighted module with its top-left at the snapped pointer position, or at the nearest free place to it, selects it, and closes the browser. (test for placement; manual for the gesture)
- [ ] Double-click on empty canvas opens the browser there. Double-click on a control still resets the control. (manual)
- [x] A right-click on empty canvas opens the browser there, and the module added goes at the free place nearest to the click; a right-drag pans and opens nothing (`right_click_on_empty_canvas_opens_the_browser_there`, `a_right_click_on_empty_canvas_opens_the_browser_and_adds_there`).
- [ ] The toolbar button opens the browser and adds at the nearest free position to the centre of the visible canvas. (test)
- [x] Escape and a click outside close the browser and change nothing (`browser::panel::tests::the_menu_key_opens_the_menu_and_escape_closes_it_first`, `a_press_outside_the_menu_closes_it_and_outside_both_closes_both`).
- [ ] While the browser is open, typing `f`, Space, Backspace, or Delete edits the query and does not act on the canvas. (manual)
- [ ] The highlighted module's description is shown, and changes as the highlight moves. (manual)
- [ ] One add is one undo step, and opening or closing the browser adds none. (test)
- [x] A saved group's row says `Group`, has no icon and no menu, reads `Bass voice, Group` to a screen reader, is found by `group` and not by `sub-patch`, and inserts its modules loose ([#1094](https://github.com/brylie/LoomDSP/issues/1094); `crates/kudelma-app/src/library_group/tests.rs`, `the_browser_shows_a_group_as_a_group`, `the_status_line_says_the_save_and_the_insert`, `a_group_adds_no_slot_row_for_its_roles`).
- [x] With M2.5: each module row shows its family's icon and the family word, and no swatch; a library item's and a built-in sub-patch's row show the sub-patch icon; each row's accessible name includes the family word, and a built-in's says `Sub-patch` beside `Built in`, while searching; under a heading, the heading and its group say it (`ui.a11y_tree()` test).

- [x] An empty search shows a heading over each group, in order, and module rows under a family heading show no family word ([#595](https://github.com/brylie/LoomDSP/issues/595); `browser::tests::an_empty_search_heads_each_group_in_order`, `browser::panel::tests::a_heading_is_a_quiet_line_above_its_group`).
- [x] A query shows no headings, and rows show their marks (`a_query_shows_no_headings_and_rows_show_their_marks`).
- [x] Down, Up, Page Down, and Page Up never highlight a heading, and the first highlight is a row (`page_keys_count_the_headings_and_land_on_a_row`). A group's first row shows with its heading, from above and from below (`a_groups_first_row_shows_with_its_heading`).
- [x] A screen reader finds the headings as named groups holding their rows (`headings_are_named_groups_holding_their_rows`, a `ui.a11y_tree()` test).
- [x] The Transport is not listed while the patch has one, and a controller with none refuses nothing and adds one (`the_transport_is_left_out_while_the_patch_has_one`; `kudelma-modules` `transport::refuses_says_what_adding_refuses`). A Scale and Tuning module is not listed once the patch has one, neither is listed inside a sub-patch, and a refused add shows the refusal's words (`levels::tests::the_browser_leaves_out_what_adding_refuses`).
- [x] The snapshot shows the query, rows, highlight, and headings (`the_snapshot_shows_the_browsers_headings`).

## Out of scope

- Dropping a module onto a cable to insert it (FR-CANVAS-08, Later).
- Opening the browser from a port drag and auto-connecting the new module (see Open points).
- Favourites, recently used modules, and user presets.
- Search words for library items and slots.
- Searching parameter or port names.
- Help pages ([#43](https://github.com/brylie/LoomDSP/issues/43)). The browser shows only the one-sentence description.
- Fuzzy matching that allows typos.

## Open points

None. Settled when the spec was agreed:

- **The open key is `A`.** Tab was suggested in the issue, but it already moves focus between a selected module's controls ([panels.md](panels.md)).
- **Double-click on empty canvas opens the browser too.** It needs no keyboard. A double-click on a control still resets it.
- **So does a right-click on empty canvas** (Brylie's decision, 2026-11-28: "Build it now"). One click, as a right-click opens the probe menu on an output; a right-drag still pans, by the same 4-pixel allowance ([panels](panels.md), Add scope and Add meter). It replaces the empty-canvas menu the canvas context menu planned (Add module here, Paste here, Select all): Paste and Select all keep their keys, Cmd+V at the pointer and Cmd+A.
- **Auto-connect from a port** is left for a later issue.
- **Only a module the patch would refuse is left out** ([#595](https://github.com/brylie/LoomDSP/issues/595), 2026-12-08): today the Transport while the patch has one. The browser hard-codes no module; it asks the controller.
- **A library item's menu follows the menu keys** (settled 2026-11-12). Before, any key closed it, and Enter inserted a copy while the menu showed Insert linked, which a keyboard or screen reader user could not get past.
