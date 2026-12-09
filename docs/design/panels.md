# Panels Specification

How modules, sub-patches, and patches show controls and displays, and how users build them.

- **Kind:** living specification. It changes as panels are built and used.
- **Status:** Draft, except [Module panels on tiles](#module-panels-on-tiles-m1) and [Level meters and audio load](#level-meters-and-audio-load-m1), which are Implemented. [Labels and hover text](#labels-and-hover-text) is Implemented. [Scope module](#scope-module) is Implemented, with its trace ([#62](https://github.com/brylie/LoomDSP/issues/62)). [The panel editor](#the-panel-editor) is Implemented (M3, [#76](https://github.com/brylie/LoomDSP/issues/76)), except a curve or step grid on a sub-patch's surface ([#281](https://github.com/brylie/LoomDSP/issues/281)), and the captions, labels, and frames of built-in module panels, which wait for [Default panels](#default-panels) in M4. [Exposed controls in a sub-patch](#exposed-controls-in-a-sub-patch) is Implemented for parameters and displays. [Default panels](#default-panels) is Draft, not for implementation, except its flow and wrap rules, which are Agreed (2026-11-07). The M2.5 changes to [Level of detail](#level-of-detail), [its module panel section](#level-of-detail-68), [Signal activity on ports](#signal-activity-on-ports), and [the clock mark](#clock-mark-on-transport-inputs) are **Agreed at the M2.5 plan sign-off** (2026-11-30); the level of detail, the tile layout, and the framing bounds are Implemented with [#945](https://github.com/brylie/LoomDSP/issues/945) (2026-12-02).
- **Decision behind it:** [ADR-0013](../adr/0013-modules-carry-their-own-panel.md) (modules carry their own panel), [ADR-0025](../adr/0025-one-design-language-and-derived-panels.md) (one design language, and panels derived from the declaration).
- **Requirements:** FR-PANEL-*, FR-CANVAS-10, FR-CANVAS-11, FR-LIB-18, FR-VIS-01 to 04, FR-ENCAP-03, NFR-PERF-04, NFR-UX-01.
- **Builds on:** [Telemetry](telemetry.md) for live data, [ADR-0010](../adr/0010-own-patch-canvas.md) for the canvas, [parameter mapping](modulation.md#parameter-mapping) for control values.
- **Issues:** [#7](https://github.com/brylie/LoomDSP/issues/7) (umbrella), [#67](https://github.com/brylie/LoomDSP/issues/67) (panel declarations), [#68](https://github.com/brylie/LoomDSP/issues/68) (controls on tiles), [#69](https://github.com/brylie/LoomDSP/issues/69) (display values), [#9](https://github.com/brylie/LoomDSP/issues/9) (level meter, audio load), [#619](https://github.com/brylie/LoomDSP/issues/619) (lights across a pan or zoom), [#637](https://github.com/brylie/LoomDSP/issues/637) (non-finite scope samples, far-edge growth, two meters on one output), [#730](https://github.com/brylie/LoomDSP/issues/730) (the scope's wake rule and drawn size).

## One panel model, three places

| Place | Who builds the panel | Where it shows |
|---|---|---|
| Built-in module | The module author, as data in the module's descriptor | On the module's tile |
| Sub-patch | The user, in the panel editor | On the sub-patch's tile in the parent patch, and as the sub-patch's front panel |
| Patch | The user, in the same panel editor | As the patch's front panel: performance mode, and later the plugin GUI and standalone app |

The rule that ties them together: **a sub-patch's front panel is its tile.** When you finish a sub-patch, its tile in the parent looks and works like a built-in module. *Why:* abstraction should feel the same at every level. Hiding wiring behind good controls is the same job whether the result is one filter or a whole instrument.

## Widgets

Every panel uses the same widget set.

**Controls** (bound to a parameter):

| Widget | Use |
|---|---|
| Knob | Continuous values. Shows modulation depth as an arc (FR-MOD-04). |
| Fader, horizontal or vertical | Continuous values where a long throw helps. |
| Toggle | On or off. |
| Segmented control | Two to four short named choices, shown at once in one row. No built-in module uses it. |
| Radio buttons | Five named choices, shown at once. No built-in module uses them. |
| Select list | Any named choice, as a menu. |
| Button | A momentary action or trigger. |
| XY pad | Two parameters at once. |

**Displays** (bound to live data or module data):

| Widget | Shows |
|---|---|
| Light | One value as brightness, or on and off. |
| Meter | A level, from a port probe or a display value. |
| Scope | A signal over time, from a port probe. |
| Step grid | A pattern, and the playing step. Editable when bound to module data. |
| Curve | A shape: envelope, curve, filter response. Editable when bound to module data. |
| Label | Static text. |

*Why one set:* users learn each control once. A new widget is added to the set, not drawn by one module, so every module and every panel can use it.

The widgets after M1, with their bindings, modulation display, keyboard use, and the catalogue entries that need them, are specified in [Panel widgets](panel-widgets.md) (Agreed, [ADR-0024](../adr/0024-widgets-follow-the-kind-of-value.md)). It adds a number, a readout, an XY scope, and a waveform.

The [read-only shape preview](panel-widgets.md#read-only-shape-preview) is an agreed first slice of the curve widget. Envelope, LFO, Dynamics, and Phase Warp place it above their controls. Each puts its choices in a row under the shape ([Panel layout](#panel-layout), principle 2); Envelope's Mode is a select list. The preview shows a schematic result from parameters, keeps the tile's drag gesture, and has no editing handles. Built-in tiles use knobs for single ranged parameters by default; a fader needs a specific task such as comparing mixer levels.

## Bindings

- **Control to parameter.** A control takes its range, unit, and mapping (linear, logarithmic, whole numbers) from the parameter's `ParamSpec`, through `ParamSpec::normalize` and `denormalize` ([parameter mapping](modulation.md#parameter-mapping), Agreed). *Why:* the slider mapping work in the inspector (logarithmic Hz, snapping integers) then applies everywhere for free.
- **Display to port.** A scope or meter reads a port probe through the telemetry queues.
- **Display to module value.** A light or step position reads a **display value**: a small, fixed set of numbers a module publishes once per block. *Why:* a step sequencer's position is internal state, not a port, and it should not need a cable to be seen.
- **A light whose display names its values** says the name of the value in its hover text and to a screen reader. A light is lit by its value from 0 to 1, so a value below 0 is dark.
- **Editor to module data.** A step grid or graph that edits a pattern writes module data (OQ-17), with undo.
- **One parameter, many controls.** A parameter can have a knob on its tile and another on the front panel (FR-PANEL-03). Both move together.

## Layout

- Panels are laid out on the same snap grid as the canvas. A tile's size is its panel's size, in grid units.
- Ports stay on the tile's left and right edges, outside the panel area. *Why:* cables must stay easy to read, whatever the panel holds.
- A tile can have a compact and an expanded size. The scope module, for example, can be resized to show more detail.
- A sub-patch panel can be placed inside its parent's panel (FR-PANEL-08), as one more widget.

## Panel layout

**Status:** Agreed, M1 ([#453](https://github.com/brylie/LoomDSP/issues/453)). Decision on modes: [ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md).

A panel reads from top to bottom as **what it does, how it behaves, what you play, what it reports**. Exact numbers stay one hover away. Every built-in panel follows these principles, and so do derived panels ([Default panels](#default-panels)).

1. **Purpose first.** A result view (envelope shape, filter response, LFO wave, scope, meter) sits at the top at full panel width. *Why:* it answers "what does this module do right now" before any control is read.
2. **Behaviour before detail.** A choice that changes what other controls mean (envelope mode, filter slope, LFO sync, compare direction) sits directly under the view, or at the top when there is no view, or at the left end of the row of controls it changes. *Why:* the mode is the context for every control after it.
3. **Play row.** Continuous controls follow in one row, in the order the sound happens (Attack, Decay, Sustain, Release; Cutoff, then Resonance). Controls set less often go in a second row. *Why:* the hand finds the most-played controls in the same place on every tile.
4. **Report next to the cause.** A light sits beside the control or port it reports on, or at the right end of the mode row. It never floats alone. *Why:* a light only helps when the eye knows where to look.
5. **Show only what the mode uses.** A control its mode ignores is hidden ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)). The tile keeps its width: a row with a hidden control closes up, keeps the smallest spacing the panel gave between its widgets, and is centred again, and the tile gets shorter only when whole rows empty, so ports and cables never move. The inspector still lists the hidden parameter and says which choice does not use it. *Why:* a knob that does nothing misleads a performer; a tile that changes width would move cables on stage.
6. **The current choice, not every choice.** On and off is a toggle. Every other named choice is a [select list](panel-widgets.md#select-list), up to the 128 names a list can hold: a caption, the current value, and a down mark that says there are more. Lists, numbers, and lights may share a row. Seven choices are knobs: Clock's Rate, because players sweep its 24 values, and Clock's Ratio 2 to Ratio 4, which stand under Rate in the same column and are swept the same way, as speeds of the same clock; Transport's Note, because it stands beside the Beats knob, and the two are read together as the time signature; and Gate Shaper's Note length and Note delay, because players sweep the same note lengths as Clock's Rate, and each takes the place of the knob for seconds when its mode changes. *Why:* a row of buttons shows the options that are not chosen, takes the width of all of them, and makes a tile dense (Brylie, 2026-12-03). *Cost:* picking another choice takes two clicks instead of one, and the other names are hidden until the list opens. Up and Down still change it with one key. Built-in modules and [default panels](#default-panels) use no segmented control and no radio buttons; **Show as** still offers them on a sub-patch's panel.
7. **One alignment grid.** Captions are centred under their widget. A toggle or a light beside knobs is 3 rows high, so its switch or lamp stands level with their dials and its caption level with theirs ([a given size](#a-given-size)). A group's caption sits above it. A select list's caption sits above it too, so a list and a knob in one row have captions at different heights, as Compare's Mode and Hysteresis do; that is this rule working, not a fault (navigator, D3a look review, fix 6). Groups are one grid unit apart, and a row of controls is centred in the panel, or keeps the columns of the row over it, as Voices does under Mode. A number beside knobs stands one grid row lower, so its caption is level with their dials and its box with their captions; the two grid rows read as one row and are centred together, as Delay's Taps, Filter Bank's Bands, and Subharmonic's Division are. A row may also fill the panel from end to end, as Envelope's Mode and Loop do: the list at the left and the switch at the right end, under the Level light. A row that a mode can shrink to one centred widget leaves room for that widget's caption above it, as Envelope's Mode row does in AR. The panel is as wide as its widest row; there are no empty quarters.
8. **Words fit.** No built-in panel cuts a caption or port label at 100% zoom. If a word does not fit, the layout changes, never the stable ID ([Labels and hover text](#labels-and-hover-text)).
9. **Details on demand.** Exact values, ranges, units, and descriptions are in hover text, the inspector, and help. The tile shows only what is played or watched.
10. **Same thing, same place.** Repeated strips (mixer channels) are labelled once per strip. Numbered things use the numbers users see on hardware ("1-2", "3-4" for channel pairs).
11. **A count is a number.** A whole number with no unit and no choice names counts things (steps, voices, scales, a MIDI channel), and its tile shows a [number](panel-widgets.md#number), never a knob. A whole number with a unit, such as Octave, is an amount, and may be a knob. One count is a knob: Transport's Beats, because it stands beside the Note knob and the two are read together as the time signature (principle 6). *Why:* one kind of value looks the same on every tile, and a number shows the exact count where a knob shows a position (module audit A-30, 2026-12-06).

### Acceptance criteria: panel layout

- [x] A count is a number on every built-in tile, but the two that principle 11 names (`counts_are_numbers_on_the_tile`).
- [x] Every built-in on and off parameter is named Off and On, and every toggle and button holds one (`on_and_off_parameters_are_named`, `every_named_choice_is_a_list_or_a_toggle`).

- [x] Every built-in panel puts its result view first, then its choices, then its continuous controls (test over the registry, by widget kind and row).
- [x] Every named choice a built-in tile shows is a select list or a toggle, except Clock's Rate and Ratio 2 to Ratio 4, Transport's Note, and Gate Shaper's Note length and Note delay (test over the registry). A choice kept in the inspector, such as Selector's Repeats, is not on the tile.
- [x] Every built-in list shows each of its names whole, and its text stays inside its box (tests).
- [x] The focus ring of a list, a number, and a knob covers no letter of its own words, and none of a list or a number near it, on every built-in panel, at 100% and 200% (test). It covers no letter of another knob's caption either (test).
- [x] A parameter can declare `shown_when`; its widget is hidden while the condition is false, the tile keeps its width, a row with a hidden widget is centred again, and the tile gets shorter only when whole rows empty (tests). Envelope Sustain and Release in AD mode, LFO Rate and Cycles by sync mode, MIDI Controller's controller number, and Scope's Level with Auto on use it.
- [x] The inspector marks a hidden parameter "Not used in" its current choice, and Tab skips hidden controls (tests).
- [x] No built-in tile is more than one grid unit wider than its widest row needs (test over the registry).
- [x] Audio In's pairs read "1-2", "3-4", "5-6", "7-8"; Mixer labels its strips once; Button shows its label on the button; Level Meter's meter caption is not a port name; Scope's zero line is visible at 100% zoom.
- [x] `examples/dev/all-modules.ron` holds every built-in module on a grid, and a test renders it.

## The panel editor

**Status:** Implemented, M3 ([#76](https://github.com/brylie/LoomDSP/issues/76)): the [saved format](#saved-format), tiles that draw a designed panel, the front panel and the pane in Play ([#795](https://github.com/brylie/LoomDSP/issues/795)), [Edit](#edit) with a widget's rows in the inspector, the [palette](#adding-and-removing), and [arranging](#arranging). The saved format's captions, labels, and frames are not yet open to built-in module panels in code: that waits for [Default panels](#default-panels) in M4. The [items of the canvas menu](#canvas-context-menu) that expose are Implemented. Exposing by drag, from a tile and from an inspector row, is Implemented. Code: `crates/loom-app/src/pane/edit.rs` and `pane/edit/`, `crates/loom-canvas/src/input/panel_edit.rs`, and the rules in `crates/loom-patch/src/panel/arrange.rs`. The choices marked "Settled" were made with the maintainer on 2026-11-01. Requirements: FR-PANEL-01, 03, 05, 09, 10. Builds on [sub-patches](sub-patches.md) and [exposed controls](#exposed-controls-in-a-sub-patch).

> Inside my Voice sub-patch I open the Panel pane. I drag the filter's cutoff knob onto it, then resonance, then the envelope's shape. I switch the pane to Edit, put a "Filter" frame around the two knobs, and line them up. I go back up a level: the Voice tile now shows exactly that panel.

### The Panel pane

**Settled:** the editor is a pane docked beside the canvas.

- The **Panel** button in the toolbar shows or hides the pane, and nothing else does. Exposing an item does not open it. It opens between the canvas and the inspector column, so the inspector stays visible. *Why:* exposing is a drag from the inside to the surface, so both must be on screen at once. *Why only the button:* a pane that opens by itself moves the canvas under the player's hand.
- The pane shows the panel of the current level: the sub-patch's surface when inside one, or the patch's **front panel** at the top level. The same tools appear at every level. *Why:* FR-PANEL-09, one panel model.
- The pane has two modes, switched by an **Edit** toggle in its header:
  - **Play:** widgets work as on a tile. Turning a knob in the pane turns the exposed parameter.
  - **Edit:** a drag moves widgets instead of changing values. Values cannot change in Edit mode. *Why:* arranging must never nudge a setting by accident. See [Edit](#edit).
- Every change in the pane shows at once on the sub-patch's tile in the parent. There is no separate save or apply.
- **Zoom.** The pane draws the panel at the canvas's zoom, and never below the zoom where the smallest text is 11 pixels (100%). Panning the canvas does not move the pane. *Why the floor:* smaller text is too hard to read (NFR-UX-08). Every control is at least 24 pixels there. The pane's header and the words of an empty panel do not grow with the canvas's zoom.
- **Width.** The pane is as wide as the panel, 14 pixels round it, and the gutter of its scrollbar, up to half the window, and it leaves the canvas at least 400 pixels. It is at least 200 pixels wide, and a long name wraps in its header.
- **Scrolling.** The pane scrolls each way its panel is larger, by the wheel, by its scrollbars, and by keys. The focused control scrolls into view.
  - **The scrollbars** are the ones a scroll container has ([UI layer](ui-layer.md), section 5, rule 12): a thumb at the right and one at the bottom, each shown whenever the panel is larger that way. The panel is drawn beside their gutters, never under them, and the gutters stay when nothing scrolls.
  - **Arrow keys** scroll the pane while no control has the focus, by 16 pixels, and by 160 with Shift. On a focused control they change its value. *Why:* a meter or a label is no focus stop, and a keyboard must reach it too (WCAG 2.2, SC 2.1.1). The WAI-ARIA Authoring Practices have no pattern for it, so the keys are the ones a browser gives a focused scroll region. The status line says so while the pane itself has the keys and its panel is larger than it: "Arrows scroll the panel, Escape leaves". In Edit it says so with nothing selected. With items selected the arrows move them, and the line says so, also on a panel that fits: "Arrows move the selection. Escape clears it". It does not say so when an edit, such as Undo, takes the focused control off the panel: the line then says what the edit did. Nor does it when a menu gives the keys back, as the line then says what the menu's command did. It is looked at again only when the focus moves, so after a resize, a zoom, or such an edit it waits for that.
- **Choice lists** open in the pane as on a tile ([select list](panel-widgets.md#select-list)). The open list stays in the part of the pane beside the scrollbars. Escape closes the list first, and the keys stay on its control; the next Escape goes to the pane. Tab picks the highlighted choice and moves on. A wheel step elsewhere, a press in a scrollbar's gutter, and a press or a screen reader's Focus elsewhere close it with no choice. So do closing the pane and an edit that takes its control off the panel. One list is open at a time, in the pane or on the canvas. A screen reader finds Expand and Collapse on the control ([UI layer](ui-layer.md), section 7, rule 15).
- **Header.** The header says "Panel:" and the level's name, "Panel: Voice". At the top the level's name is the patch's. In Edit it adds "(editing)": "Panel: Voice (editing)". At the header's right end stand the **Edit** toggle, which looks pressed while Edit is on, and then, while the panel has a meter with a clip light, **More**. Both are secondary buttons. In Edit the header has a second row with **Arrange**, **Label**, and **Frame**, and the row wraps in a narrow pane. The header is above the panel and never over it, so it hides no focused item (WCAG 2.2, SC 2.4.11). At 200% its rows take at most half of the pane's height, and the panel scrolls below them.
- **More** opens a menu with one item per such meter, in panel order: "Reset clip: Level". The item resets that meter's clip light and its peak hold, as a double-click on it does and as the inspector's Reset clip does. Every other meter keeps its own. It is no step of Undo, as no reset is. The status line says "Clip reset: Level", and a screen reader hears it each time. More is a menu button, and the menu has the keys every menu has ([UI layer](ui-layer.md), section 6, rule 8). Where several meters have one name, the item adds the name of the module that each reads, and then a number: "Reset clip: Level, Kick, 2". A menu of the pane closes when the pane shows another level's panel, where the same item may name another meter. Tab from a meter's own menu goes on as Tab in the pane goes. *Why:* a meter is no focus stop, and what a double-click does must have a key (WCAG 2.2, SC 2.1.1). **Reset clip** means one thing wherever it stands. Only a click on the light itself leaves the peak.
- **The meter that More's highlighted item names is outlined** in the pane, with the [outline of a selected item](visual-system.md#selection-and-focus), and the pane scrolls so that it shows. The outline goes when the highlight moves or the menu closes. *Why:* the name alone does not show which of several meters it is.
- **A right-click on such a meter** in Play opens a menu of its own at the pointer, with one item, **Reset clip**. It does the same. A menu whose meter goes closes.
- **An empty panel** says so. Inside a sub-patch: "Nothing exposed yet. Select a module and use Expose in the inspector." At the top: "Nothing on the front panel yet. Select a module and use Expose on front panel in the inspector."
- **What the pane does not have.** It has no wiring, no tile to select or move, no zoom of its own, and no module browser. A click in it never changes what is selected on the canvas. In Play the inspector keeps showing the same module. Paste does nothing there, and Delete acts only in Edit.
- **Keys and focus in Play.** Opening the pane keeps the focus on the Panel button, and the status line says how many items it has: "Panel, 6 items". Closing it puts the focus on the button, also when the focus was in the pane. The pane is a region named "Panel: Voice", in the [Ctrl+Tab cycle](ui-layer.md) between the canvas and the right column. A closed pane is not in it. Tab visits Edit, More while it shows, then the controls in [reading order](#focus-order), and past the last one leaves the pane. Shift+Tab goes the other way. Edit is a stop on every panel, also on one that has no control. Ctrl+Tab lands on the control last focused since the pane opened, else on the first, else on the pane itself. When the panel changes, the focus stays on its control, and when that control is gone it is on the pane itself. When More goes while it or its menu has the keys, they go to the pane itself. Escape on a control, on More, or on Edit goes to the pane, and on the pane goes to the canvas, as it was. The pane stays open. With no control focused, the pane takes Space and does nothing with it. Select all does nothing on the canvas while the pane has the keys. *Why Space is taken:* Space plays and stops on the canvas, and a player who thinks a control has the focus must not stop the music.
- **Going to another level** shows that level's panel, and the status line says its name: "Panel: Voice". A control being turned, a held button, a field being typed in, and an open choice list end first, as they do when the canvas goes to another level.
- **What a press on a button holds** is found when it is pressed, and the release lets go of that. Undo can take the button off the panel or move it while it is down. The button lets go at once when its widget, its module, or its tile is gone, when the keys that hold it leave the view, and when the pane closes. A button held in the pane and on the canvas stays down until both let go. *Why:* a button that stays down is a note that never ends.
- **MIDI learn** marks the pane's controls as it marks a tile's, and a click on one arms it.
- **Two views, one panel.** A light, a meter, or a scope that shows in the pane and on the canvas is one reading ([exposed controls](#exposed-controls-in-a-sub-patch)). Closing the pane stops what only it showed.
- *Decisions:* the pane hosts the canvas ([ADR-0059](../adr/0059-the-panel-pane-hosts-a-second-canvas.md)), and the front panel has a tile id of its own ([ADR-0058](../adr/0058-the-front-panel-is-a-reserved-tile-id.md)).

### Adding and removing

**Settled:** every control and display on a panel is bound by exposing. Only labels and frames are unbound.

- **Expose by drag** (Implemented): drag a control or a display from a tile on the canvas, or a row from the inspector, onto the pane. It is exposed ([exposed controls](#exposed-controls-in-a-sub-patch)) and placed where it is dropped, snapped to the grid. Works in both modes.
  - **From a tile** the drag is with Cmd on macOS, and with Ctrl elsewhere. On macOS a drag with Ctrl exposes nothing. The value is not touched, from the press on. A press with the key and no drag changes no value. Like any press, it selects the tile and focuses the control under it, so the keys never lose their place. It is looked at before a depth ring, a face handle, a double-click, a button, and MIDI learn. A curve and a step grid cannot be dragged this way, and keep their own drag with the key. The pane's own controls have no such drag. *Why a key:* a plain drag turns a knob. **From the inspector** it is a plain drag of the row's label, on a parameter's row or a row under **Displays**. It begins once the pointer moves 4 pixels from the press; less is a click, which does what it does without this. A press with a key held, or with another button, is no drag ([UI layer](ui-layer.md), section 5, rule 20). The press moves no focus, and neither does the drag: the label is no focus stop. A click moves it as a click on any other text of the inspector does. The drag carries the row's one item, as the row's own Expose button does, also on the row of one value of an XY pad or a range. On a sub-patch tile's row, which has two Expose buttons, it goes to the panel the pane shows, as a drag from a tile does: the surface around the tile.
  - **How a player finds it.** While the pane is open and the key is held over a control or a display that can be exposed, the pointer is a grab hand and the status line says "Drag to the panel to expose Cutoff". Over one that is exposed it says "Cutoff is on the panel already". While the pane is open, the hover text of a control or a display that can be exposed and is not exposed yet ends with "Cmd-drag to the panel to expose it.", or "Ctrl-drag" where the key is Ctrl. One that is exposed already keeps its "Exposed as Cutoff" note and gets no such line, and so does one that cannot be exposed. *Why:* a tip should never promise a drag that only says no. The hint waits until the key has been held for half a second. It never replaces a warning, it is not spoken, and it goes when the key is let go. A result that is spoken, such as a save the player waited for, takes its place, as it does the canvas's keyboard help, so a screen reader hears what the line shows, also when both come in one update, as with an Undo while the key is held. The hint shows again with new words in a later update, or when the key is held anew. The tip and the hint are for a pointer: a screen reader has Expose in the canvas menu and the inspector's button.
  - **How a player finds it in the inspector.** Over a row's label, while the pane is open, the pointer is a grab hand where a drag would expose the item or show it on the panel already, and the label's hover text ends with "Drag to the panel to expose it." where the item is not exposed yet. A row that is exposed already keeps its hover text as it is, and so does one that cannot be exposed. There is no key, so the status line shows no hint. The tip is for a pointer, and no node of the accessibility tree says it.
  - **While it is dragged** a ghost of the widget follows the pointer, and the place it would take is outlined in the pane ([visual system](visual-system.md#selection-and-focus)). The ghost is the widget's box at its size at the pane's zoom, with the dashed outline, a 60% fill, and its label, centred on the pointer. The outline is after the nearest free place is found, so it can be away from the pointer. It is worked out by the same code as the drop, so the drop lands exactly where it is. When the pane zooms during the drag, the pointer is over another place of the panel, and the outline is worked out again for it. Where nothing fits there is no outline, and the pointer is the not-allowed one. On a panel with no free cell at all there is no ghost either, since the item's size is known only from its place: the not-allowed pointer and the missing outline say it. Over an item that is exposed already, the outline is round its widget. A control that cannot be exposed shows no ghost and no outline, and over the pane the pointer is the not-allowed one. Once something ends the drag (the pane closes, another level shows, an Undo), the ghost and the outline go, since the drop would do nothing. Nothing in the drag animates: the ghost is at the pointer, the outline moves in whole units, and the pane does not scroll by itself.
  - **The drop** follows [moving](#moving-and-resizing): on a widget it goes to the nearest free place, and a frame that holds the place takes it in. The widget's centre goes under the pointer, then snaps to the nearest grid place. The place asked for is moved inside the panel first. Then the drop goes to the nearest free place, and the panel grows to hold it, up to 64 by 64. It grows only as far as its items need, and never gets smaller than it was. With no free place it is refused: "The panel is full".
  - **What ends it.** Escape, a lost window focus, a closed pane, another level, and any other change to the patch cancel it. A value that moves, by MIDI or by a control, is no such change, except a mode change that shows or hides controls on the tile: that one does cancel it. Letting go of the key does not. Escape says "Expose cancelled" once a drag has begun, and a screen reader hears it; before that it says nothing. The other ways end the drag with no word.
  - **One step of Undo** holds the exposure, the place, the panel that stops being automatic, and a linked tile that becomes a copy.
  - **What is said** is what the button says ("Cutoff added to the panel", or "Cutoff is exposed on Voice"), then "Panel is now arranged by hand." and the unlink line where they apply, as one message. In Edit the new widget is selected and focused, and the message ends with its place. In Play the drop does not move the focus, except for an item that is exposed already: it stays on the control that was dragged from a tile, and where it was before the press for a row's label.
  - **A drop outside the pane,** or on its header, says "Not added to the panel". *Why:* a player who missed, or who cannot see the pane, should know.
  - **An item that is exposed already** is not added again. It does not move. The focus goes to its widget, where the widget can have it: in Play a display has none. In every case the line says "Cutoff is on the panel already", and a screen reader hears it once. The key help that comes with the focus does not replace it.
  - **With the pane closed** no drag starts. Moving with the key held says "Open the panel to drop it there" once, and a screen reader hears it. It does nothing to the value. A row's label says the same once its drag begins, and the drop does nothing.
  - **What cannot be exposed** says why once a drag has begun, in the words of its Expose button. A spectrum, a level history, and an XY scope have no such button: "A spectrum cannot be exposed". A row whose Expose button is off says the button's reason, such as a display inside a slot.
  - **A widget of two values** (an XY pad, a range) exposes two items side by side, in one step, "expose X and Y". Both go, or neither, as one block. Where one is exposed already, only the other is added.
  - A face handle exposes what it drives: one item, or two side by side, as a widget of two values does.
  - **The ways with no drag** (WCAG 2.2, SC 2.5.7) are the inspector's button and the [canvas context menu](#canvas-context-menu). A display on the canvas is no focus stop, so by keys it is exposed from the inspector.
- **Expose from the inspector:** the **Expose** button on an inspector row places the widget at the first free place, in reading order.
- At the top level, exposing adds the item to the patch's front panel. The top patch exposes items as a sub-patch does. *Why:* performance mode and later plugin export show the front panel, and it should be built the same way. The button says **Expose on front panel**, and on an exposed row "as Cutoff" with **Unexpose on front panel**.
- **What the status line says.** Exposing at the top says "Cutoff added to the panel", and Unexpose says "Cutoff removed from the panel". Exposing inside a sub-patch keeps its own words, "Cutoff is exposed on Voice" ([sub-patches](sub-patches.md#exposing)). Where the change also makes a linked tile a copy, the unlink line follows, as one message that a screen reader hears: "Cutoff is exposed on Voice. Voice is now a copy. It no longer follows the library." The focus stays on the button.
- **Deleting a module** takes its items off the front panel, as it does off a sub-patch's surface, in the same undo step.
- **Palette** (Edit mode only): **Label** (static text) and **Frame** (a group). Nothing else. *Why:* an unbound knob does nothing, and a panel must never hold broken widgets.
  - **Label** adds the text "Label" at the [first free place](#saved-format). **Frame** adds an empty frame, 8 wide and 6 high, with the title "Group", at the first place clear of every widget, label, and frame, searched in the same order as the first free place. Each is selected, and is one step of Undo.
  - **The focus goes to the inspector's field** with the text selected, so a player types at once. The status line says "Label added. Type its text." or "Frame added. Type its title." Enter or Escape in the field goes to the new item.
  - **A label needs text.** Spaces at the ends are left out. A field left empty, or with spaces alone, keeps the last text: "A label needs text. Kept "Reverb"." An emptied title goes: "Title removed". *Why:* an empty label cannot be seen or clicked.
  - **With no place** it is refused: "No room for a frame. Move something first." With 256 of them: "The panel has 256 labels, the most it can have."
- **Unexpose** on a widget's menu removes it from the panel and removes the exposed item.
- **Delete** and Backspace act on the selection, in one step of Undo. Each selected item goes, so a frame and its three knobs, all selected, are four. A frame that is selected without its widgets leaves them. A widget is unexposed, and the status line says what went: "Removed from the panel: 3 controls." *Why Backspace:* it is the key that a Mac calls delete.

### Edit

**Status:** Implemented.

- **Edit is a toggle button.** Its name for a screen reader is "Edit panel", and it is pressed while Edit is on. Turning it on says "Edit mode on. Controls do not change values. Tab goes between items, arrows move them. Escape to leave." Turning it off says "Play mode." The focus stays on the toggle.
- **A press on Edit, Arrange, Label, or Frame gives that button the focus, with no ring.** A menu that closes gives it back to Arrange, and Label or Frame that is refused keeps it. The other buttons of the app take no focus from a press ([UI layer](ui-layer.md), section 6). *Why:* the player is in the pane then. With the focus still on the canvas, Space would play or stop the music, and an arrow would move a tile.
- **Edit is never saved.** The pane opens in Play. Closing the pane, another level, New, and Open turn it off.
- **Turning Edit on or off ends what is held in the pane:** a button that is down, a knob that is turned, a typed field, an open list, a menu, and a drag.
- **No input to the pane changes a value.** That holds for the pointer, the keys, and a screen reader. A screen reader is offered no action that would. A double-click on a control and a digit typed on it say once for each time Edit is turned on: "Edit mode: values do not change. Turn Edit off to play." In MIDI learn a click selects the item and arms nothing, and the first one for each time Edit is turned on says "Edit mode: turn Edit off to map controllers." A new range that moves a value (below) is a change to the patch, not an input to the pane, and Undo restores it.
- **Everything else plays on.** MIDI, modulation, and the tiles on the canvas work as in Play. *Why:* a player can arrange a panel while the music goes on.
- **What the pane draws.** Each widget and each label has a thin dashed outline, which shows that it can be moved. A frame has its own border for that. A selected item has a solid outline with corner marks, and the focused item has the focus ring ([visual system](visual-system.md#selection-and-focus)). The three differ in shape, not only in colour. Nothing in Edit animates.
- **No outline crosses text.** A widget's outline goes round the widget and its own text, at least 2 pixels clear of every letter, and a label's has 4 pixels on each side. The corner marks are outside the outline. Where another item's text is in the way, the outline has a gap there. *Why:* a caption can be longer than its widget and reach over the one beside it, and text with a line through it is hard to read.
- **The panel has 14 pixels of room round it,** in Play too, so the marks of an item at its edge are whole, and nothing moves when Edit is turned on.
- **An item** is a widget, a label, or a frame. Its target is what its outline goes round, and at least 24 by 24 pixels. Where two of them overlap, a press takes a label, then the widget whose own cell is there, then the widget whose text is there, and then the one whose outline is there. Only in the middle 24 by 24 pixels of a widget that is no larger than the label does the widget win. *Why:* a label over the whole of a widget would leave the pointer no way to it.
- **What holds an item** is its name, never its place in a list: a widget by its exposed name, which a rename carries to the new name, and a label or a frame by a key. The key is a number from a counter of the app that never goes back, also not with Undo, New, or Open. *Why the app's:* the focus can stay on an id when another patch opens. It is not saved and not compared, and it counts only within its panel. Sorting, copying, Undo, and Redo keep it. A label or a frame that is read from a file, pasted, or read anew from its library file gets a new one, and a selection of the old one is dropped. So a selection, the focus, and a drag stay on their item when the reading order changes, also where two frames have one title.

**The inspector in Edit** shows what was selected last, on the canvas or in the pane.

- **One selected item** has a heading that says where it is, "Panel item: Filter (frame)". Under it a label has its **Text**, and a frame its **Title**.
- **A widget has its rows too**: **Caption**, **Show as**, **Low** and **High**, on the front panel **Controller slot**, and **Name**, in this order. Enter on the widget goes to Caption. A row that does not apply is not there, and the help page says which widgets have which. *Why Name is last:* it is used the least and changes the most.
  - **Caption** is the text under the widget on this panel. Empty, or the same as the name, means the name, and the empty field shows the name as its hint. A caption, a label's text, and a frame's title are cleaned as a [name](#edit) is, and have no limit of their own. After a rename, a caption that is the same as the name goes with it.
  - **Show as** is a select list with the choices of the [widget's menu](#an-items-menu).
  - **Low and High** are the [narrower range](sub-patches.md#exposing), for a parameter with no choice names that is not on or off. They are in the parameter's own unit, shown with it ("200 Hz"), and with more digits where the short text is another value ("1234 Hz"). They are never a percent. A whole number is rounded, then moved, then compared, as a typed value is rounded. An empty field is the end of the range a level further in gives, or of the full range where none does. It shows that end as its hint, and an empty field is never said to have moved. With both empty there is no narrower range. An item behind an empty slot or of an unknown module has no unit, so it has no Low and High.
    - **The parameter's own range** is its full range, not the selected control range. Where the selected control range does not hold the new range, the smallest one that does, or the full range where none does, is selected in the same step, as for a typed value. On a range widget's parameter both parameters get the same one ([control ranges](control-ranges.md#ranges-on-a-range-widget)).
    - **An end past the full range,** or past the range of a level further in, is moved to the nearest end, Low and High both, before they are compared. The line says so. Where the range shown does not meet the range of a level further in, the end that the player does not change is moved too, so a new end alone can be refused: the other end is to be typed as well. A range equal to the one that empty fields give is no range. A level further in includes a sub-patch that fills a slot.
    - **Low and High share one draft,** as the two fields of a MIDI mapping do ([mapping modes](midi-learn.md#mapping-modes-fr-midi-09)). Tab between Low and High does not leave them, and takes no text. Enter on either field takes both, and so does leaving both. Escape in either drops both texts. Text left as it was shown changes nothing and makes no step. An end that is not typed in is read when the range is taken, not when typing starts, so a change in between, such as a library swap, is not undone. *Why:* a player who moves both ends up passes a moment where Low is above the old High.
    - **Low at or above High** is refused: "Low must be below High." Both fields are marked. Text that is no value is refused as a value field's is, and only its own field is marked. The reason is said once, under the pair, and names the field: "Low: type a number", "High: type a number", or "Low and High: type a number". Leaving both then keeps the range there was, and the line says it: "Low must be below High. The range stays 200 Hz to 2.0 kHz.", or "The full range stays."
    - **After a new range** the line says "Cutoff: 200 Hz to 2.0 kHz.", and where the value was outside it, "The value moved to 2.0 kHz." too, as one message. The range and the value are one step of Undo. With no range any more it says "Cutoff: the full range." It is all or nothing: where the engine's queue has no room for all of it, nothing changes, and the texts are refused: "Cannot change the range: the audio engine is still busy with earlier edits. Try again". Enter and a save keep them, and Undo and Redo do nothing, as with any refused text.
    - **A range that leaves nothing of a range further out** clears that outer range, in the same step. The line says so: "Cutoff: 200 Hz to 500 Hz. The front panel's range did not meet it, so it is cleared." Where the outer item has another name, the line names it: "The front panel's range of Tone did not meet it, so it is cleared." Ranges that still meet stay as they are, and the outer control spans what they share. Only setting a range clears one, and it leaves one that did not meet it before. A part that is swapped, a member that is removed, and a patch that opens clear nothing: where ranges do not meet, the inner one counts, and the outer one counts again when they meet. *Why:* trying parts on stage must not lose settings.
    - **Modulation does not change:** a narrower range limits the value that is set, and modulation can go past it.
  - **Controller slot** is a select list: Auto, or 1 to 16, for [device mappings](midi-learn.md#device-mappings-fr-midi-06). Each slot that another widget is pinned to names it: "3 (Drive)". A slot that another widget has moves here, and the line says "Slot 3 moved from Drive to Cutoff." in the same step. A display has no Controller slot. A parameter that MIDI cannot be learned to has no Controller slot.
  - **Name** is the exposed name. Its hover text says "A name is what other levels and files call this control. It also shows as the caption while the caption is empty." A rename says "Cutoff is now called Tone."
    - **What a name is.** It is one line. Spaces at the ends are left out, a line break or a tab becomes a space, and spaces in a row become one. These are removed: other control characters and every mark a player cannot see, the same marks a message leaves out when it shows text from a file. That is the bidirectional controls (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069), the marks with no width (U+200B, U+2060 to U+2064, U+FEFF), the soft hyphen (U+00AD), and the other hidden format marks (U+034F, U+180E, U+206A to U+206F, U+FFF9 to U+FFFB, U+E0000 to U+E0FFF). The zero-width joiner and non-joiner stay. *Why:* Persian, Indic scripts, and emoji need them. A name with nothing left to see is empty.
    - **Refused names.** An empty one: "A name needs text. Kept "Cutoff"." One that another item has: "Tone is on the panel already." Two names are the same when they match letter for letter. One typed with more than 80, counted as Unicode characters after the rule above: "A name has at most 80 characters." The Member control of a select: "The Member control keeps its name." An item that is gone: "That item is gone."
    - **A name that a file has** can be any text, also a long one. It is shown as it is, cut where there is no room, and cleaned only when it is renamed. In a message it has no hidden characters and is cut after 80, as any text from a file is.
    - **A name that a [role](sub-patches.md#roles) uses.** While a sub-patch fits a role it declares, or fills a slot, a name of that role's parameters, required or optional, is not renamed: "Voice fills Filter, which uses "resonance". Kept "resonance"." A rename to a name that would make it stop fitting is refused too: "Voice fills Filter, where "resonance" is another kind of control. Kept "Tone"." In a part that fills a slot, that holds even when the part does not fit already: a rename may not add a control of another kind under the role's name. Unexpose still works. A rename that makes it fit is allowed. *Why:* a slot finds its controls by these names, and one with another name would be dead.
    - **Only the name changes:** the value, the range, the assignments, the MIDI mapping, and the controller slot stay, and what shows them shows the new name. The outer surfaces that expose the item again follow. Other patches that link this sub-patch's library file lose the old name when they load after it is saved to the library ([linked library items](sub-patches.md#linked-library-items)).
    - **The same item.** A rename, and its Undo or Redo, is the same item. The selection, the focus, also in Play and in the inspector's rows, an open draft, and a clip light on this surface and on every surface outside it, stay on it.
  - **The item and the panel.** Name, Low, and High belong to the item. They leave an automatic panel automatic, and Reset keeps them. Caption, Show as, and Controller slot belong to the panel. They make it a designed one, and Reset removes them. Inside a linked tile each of the five rows, with Low and High as one, unlinks it, in the same step.
  - **Size.** Each row's field, each select list, and each label that is dragged from the inspector is 24 pixels high or more.
  - **The Member control** of a select has Caption, and Show as where its menu has it, since the mode owns its name and range. Exposed again on an outer surface, it is an ordinary item there, with every row that applies.
- **Leaving a field** by Tab or a click takes its text, and so do Undo and Redo, from the toolbar or the control channel ([undo](undo.md)). In the field, the keys of Undo are the field's own. Turning Edit off, and another level, take it too, and a text that is refused then says why after their own words: "Play mode. A label needs text. Kept "Reverb"." After an Enter that is refused the focus stays in the field. In a widget's fields, Enter keeps a refused text with its reason. Leaving a field drops it, and the line says why. Low and High are left together. Undo and Redo take them first, as they take a label's text. A screen reader's text goes to the item whose field it set, even if the selection moved before the text arrived. If that item is no longer selected, a refused text is not kept, and the line says why. The field the player is in is not left: what is typed there stays as it was, not taken, and a refused text keeps its reason. The focus and the selection stay where they are. If the item is gone, the text is dropped and nothing is said. *Why:* the screen reader acted on that field, so the text belongs to it, and the player's own field is theirs until they leave it.
- **Several** have the heading "Panel: 3 items selected", with every selected item counted.
- **Selecting on the canvas** clears the selection in the pane. An item selected in the pane leaves the canvas's selection as it is, and clearing it shows the canvas's again.
- **A command that goes to a field** opens the Inspector tab first.

### Arranging

**Status:** Implemented. All of it is in Edit mode.

#### Selecting

| Gesture | Result |
|---|---|
| Click an item | Selects it alone, and focuses it |
| Shift-click | Adds it to the selection, or removes it |
| Click an empty place | Clears the selection, except with Shift. The pane itself has the focus |
| Drag on an empty place | Selects the items wholly inside the rectangle, and focuses the first of them |
| Tab to an item | Focuses it, and selects nothing |

- **A frame is clicked by its border and its title.** The target is 12 pixels to each side of the border, and the title's strip. Inside that is an empty place. *Why:* a rectangle can then be drawn around the widgets in a frame. Of two frames the nearer border wins, then the first in reading order.
- **What is drawn on top gets the click:** a grip, then a label, then a widget, then a frame, with the exception above for a widget that a label covers. Tab reaches the others.
- **A widget or a label selected with its frame** moves, aligns, and distributes as one with it, and counts once for what Arrange needs. The count that is said, the inspector's count, and Delete take every selected item.
- The selection is not in Undo. An item that goes leaves it.

#### Moving and resizing

| Gesture | Result |
|---|---|
| Drag an item | Moves the selection, or the item alone when it is not selected |
| Drag the corner grip of a selected widget that grows, or of a selected frame | Resizes it |
| Drag the panel's corner grip | Resizes the panel |

- **Snap:** places and sizes are whole panel-grid units, the same grid as tiles. *Why:* the same rule as built-in panels, and tidy without pixel-pushing (FR-PANEL-05).
- **No widget overlaps a widget, and no frame overlaps a frame.** A file that has frames that overlap keeps them as they are. A label blocks nothing and is blocked by nothing.
- **A drop on another widget** goes to the nearest free place. The widget that was there stays. Several items keep their shape, and go to the nearest place where all fit. With no such place they go back to where they were: "No room there. Nothing moved."
- **Nearest** is the least squared distance in grid units, from where the selection's top-left corner was asked to go to where it lands. In a drag, that corner keeps its distance from the pointer. Of equals it is the first by row, then column. Only a widget blocks a widget, so one can land on a label.
- **A frame moves with its widgets and labels.**
- **A moved frame lands only where it takes in no widget from outside.** The nearest place counts those widgets as taken. Only a resize takes one in, and the status line says so: "Filter: 1 more control" (Brylie, 2026-12-03). *Why:* a drag across a panel must not collect what it passes. A widget is taken in when it is wholly inside. The rule holds after the panel settles too: a move whose settle would push a widget from outside into the moved frame is refused, "Cutoff is in the way. Move it first.", and leaves no undo step (ruling E10).
- **A widget half across a frame's border** is in no frame.
- **A drag is worked out from the panel as it was when the drag began.** So the path of the pointer does not matter, and nothing it passed moves. Each step shows on the sub-patch's tile too. Escape gives the start back. The pane keeps its width until the drag ends. *Why:* a pane that grows under the pointer moves what is dragged.
- **Any other change to the panel ends the drag, or the held arrow, first:** an expose, a linked file read anew, Undo, or a command. What was done so far is kept, as its own step of Undo. So Undo during a drag takes the drag back. A MIDI control that moves a value is no change to the panel.
- **A grip** stands only on an item that can grow, and only while it is selected alone. It is 24 by 24 pixels, and a part of the item at least 24 pixels wide stays clear of it, so a small item can still be dragged: the grip is then outside the item's corner. So it is where it would cross the item's own text, as a meter's reading. A frame is at least 2 by 2, and a widget at least its own size. A widget's grip stops at another widget, and a frame's at another frame. From the size at the start, the width goes first as far as it can, then the height, and a grip never goes past what is in the way. A grip has no node for a screen reader: Alt+arrow and the Arrange menu do the same.
- **Panel size:** the panel is as large as its items need, and grows as they are moved, up to 64 by 64. A grip at its bottom-right corner makes it larger, or smaller down to its items, and never under 10 by 2, the size of an empty surface. It never gets smaller by itself, except that a panel taller than 64 rows is only as tall as its lowest item, or 64. The sub-patch's tile takes that size, with ports on its edges as on every tile. A click on the grip, or Enter or Space while it has the focus, opens a menu with Wider, Narrower, Taller, and Shorter for the panel. A screen reader knows the grip as "Panel size", and hears "Panel size 12 by 8" after a change.
- **Undo:** one drag, one menu command, or one held key is one step, in the patch history. Further arrow presses within 500 ms of the release are in the same step, as on the canvas ([undo](undo.md)), while they move or resize the same items. Each is said as its key is let go. A refusal leaves none. Undo's hover text names the drag or the key, "Undo: the panel edit", only while it has changed the panel.
- **The first change of a derived panel** makes it a designed one. The panel as it is shown is written out and the change is made, in one step. The status line says both in one message: "Cutoff, column 3, row 2, 4 of 7. Panel is now arranged by hand."
- **A derived panel taller than 64 rows** is [put right](#saved-format) as on load, in the same step, and the line says so: "Panel is now arranged by hand. 8 controls moved to fit." A drag starts from the panel after that. An item that has no place above row 64 stays below it. It may go up into a free place. Any other way is refused: "No room below", "No room to the right", "No room to the left".
- **When a change frees a place,** a widget below row 64 that fits goes into it, as the [file rule](#saved-format) says, in the same step. Delete and Unexpose free a place too. The line says so: "1 control moved to fit." Controls that have no room at all are said too: "No room for 2 controls. They are kept but not shown." They stay exposed. A drag that Escape ends puts it back, and a derived panel is derived again.
- **Arranging a linked tile's panel unlinks it,** as any edit inside does ([linked library items](sub-patches.md#linked-library-items)), in the same step. A drag that Escape ends leaves it linked, and so does a new reading order alone.

#### Keys in Edit

| Key | Result |
|---|---|
| Tab, Shift+Tab | The next or the previous of: Edit, More, Arrange, Label, Frame, the items in [reading order](#focus-order), and the panel's grip |
| Space | Adds the focused item to the selection, or removes it. It never plays or stops |
| Cmd+A, Ctrl+A | Selects all items |
| Arrows | Move the selection by one unit |
| Shift+arrows | Move it by 10 |
| Alt+Right, Alt+Down | Wider, taller |
| Alt+Left, Alt+Up | Narrower, shorter |
| Delete, Backspace | [Remove](#adding-and-removing) the selection, or the focused item when it is not selected |
| Enter | The inspector's first field for the focused item. On a widget it goes to Caption |
| Alt+Enter, Shift+F10, Menu | The focused item's menu |
| Escape | One step back, as below. The last step in Edit turns it off: "Play mode." |
| Ctrl+Tab | The next region, out of the pane |

- **A key that acts on a focused item that is not selected** selects it alone first. A key that opens its menu does not, and Space adds it.
- **An arrow into a place that is taken** goes on to the first free place beyond it that way, and Shift+arrow does the same from 10 units on. A step of 10 that goes past the edge ends at the edge: column 0, row 0, or unit 64. An item at the edge stays, and the line says there is no room. With no free place there or beyond, Shift+arrow takes the furthest free place before it that way. With none, the selection stays: "No room to the right", "No room below", and so on. *Why beyond:* the nearest free place would be the one it came from, and the keys would be stuck.
- **Alt+arrow** changes a widget that grows, or a frame, by one unit. A widget with one size says "Cutoff has one size." At its smallest it says "Already at its smallest size." With something in the way it says "Cannot resize: Cutoff is in the way."
- **Arrows, Alt+arrows, and Delete** act while an item, the pane itself, or the panel's grip has the focus. On a button of the header they do nothing.
- **On the panel's grip,** and on the pane itself with nothing selected, Alt+arrow changes the panel's size. On the pane itself with nothing selected, a plain arrow scrolls, as in Play.
- **Escape on a button of the header** goes to the pane itself, and clears nothing. From there, and from an item, **Escape** does the first of these that applies: a field cancels, and the focus is on the item; a menu closes; a drag ends, with nothing changed; the selection is cleared, and the focused item keeps the focus; Edit is turned off, and the toggle has the focus; then as in Play. With MIDI learn on, Escape follows this list first, through the step that turns Edit off and puts the focus on the toggle. The next Escape goes from the toggle to the pane itself, and the one after it ends learn mode (`escape_follows_edit_before_midi_learn`).
- **A field that has the focus** takes these keys first.

**Where the focus is after a command,** by the first row that applies:

| After | The focus is on |
|---|---|
| A refusal | Where it was, or what the menu was opened from |
| Label, Frame, Enter on a label or a frame, Edit text…, Rename… | The inspector's field. Enter or Escape in it goes to the item |
| Enter on a widget, Caption… | The inspector's Caption. Enter or Escape in it goes to the item, and so do they in Low, High, and Name |
| Controller slot… | Its select list. Enter opens the list, Escape closes it, and the next Escape goes to the item. Show as, reached by Tab, does the same |
| A pick in a select list | The select list |
| Enter that is refused | The same field, with the reason |
| Tab or Shift+Tab out of a field | The next or the previous row, also after a rename, or a text that is dropped |
| A rename, or its Undo or Redo, with the focus elsewhere | Where it was. On the item, it is on the item by its new name, at its place in the list |
| A drop that exposes, in Edit | The new widget. In Play, where it was |
| A drop of an item that is exposed already | Its widget |
| Group | The new frame |
| Ungroup | The first widget it held, else the next item |
| Delete, Unexpose, or an Undo that takes the item | The next item in reading order, else the one before, else the pane |
| Anything else that takes the item, such as a linked file read anew | The pane itself |
| An Undo or a Redo that brings items back | The first of them |
| Any other menu command, Reset to automatic layout too, and a menu that closes | What the menu was opened from. After Reset, the item last focused is the same widget by its name, else the pane |
| A move, a resize, a selection, by keys | Where it was |

**The pattern** is the WAI-ARIA Authoring Practices' list box with multiple selection: Space and Cmd+A or Ctrl+A select, and focus alone selects nothing. It departs from the pattern in three ways. Each item is a Tab stop, because Tab goes through a panel in reading order in Play too. The arrows move the item and not the focus, as they move a tile on the canvas. Shift+arrow moves it by 10, and does not extend the selection.

#### What is said

- **After a move** the status line says where the item is: "Cutoff, column 3, row 2, 4 of 7". The column and the row count from 1, and the last two numbers are its place in reading order. Several say "3 items, column 3, row 2", by the corner of them all. A held arrow says it once, when the key is let go.
- **After a resize:** "Scope, 12 by 6".
- **After a selection** by Space, Shift-click, a rectangle, or a menu: "3 items selected", or "Nothing selected". A plain click and Escape say it only where the line still shows the count before, so that it shows no old one.
- **After a command:** Group says where the new frame is. Ungroup says "Ungrouped: 1 frame removed, its controls kept." Delete names each kind: "Removed from the panel: 1 control, 1 label, 1 frame." Show as says "Cutoff is now a fader." A rename says "Cutoff is now called Tone.", and then the item is "Tone, knob, 3 of 7". Reset to automatic layout says "Panel is automatic again."
- **A refusal names what is in the way,** and what to do where that is not plain. It is a warning, also one of a widget's row or of a drag. The rest is ordinary info, such as "Slot 3 moved from Drive to Cutoff." Each is one message, spoken once ([UI layer](ui-layer.md), section 7, rule 33).
- **A refusal calls a widget by its caption,** or by its exposed name where it has none, and a frame with no title "A frame": "A frame is in the way. Move it first."
- **Other refusals:** "Select an item" for a command with nothing selected, "Select one control or frame that can grow", "No room to the right" or "No room below" for a panel that is 64 units already, "No room for a label. Move something first.", and "The panel has 256 frames, the most it can have."
- **Delete on a select's Member control** leaves it, since the mode puts it there, and does not count it. Alone, it says "Member stays on the panel of a select."

#### The Arrange menu

A menu button in the pane's second header row, as More is in the first, with the keys of every menu ([UI layer](ui-layer.md), section 6, rule 8). Each item is one line. Lines part its six groups: Align, Distribute, Move and size, Group and Ungroup, Reset, and Select.

| Item | What it needs | Result |
|---|---|---|
| Align left, right, top, bottom, centre, middle | Two items | Each item takes the edge, or the centre, of them all. A centre between two units takes the one to the left, or above. Refused when widgets or frames would overlap, or a frame would take a widget in: "These would overlap. Align them one row at a time.", or "one column" for top, bottom, and middle. Where frames overlap in the file, a widget inside both belongs to the one placed first; a frame that Align moves first never takes such a widget over: "Cutoff is in the way. Move it first." (ruling E10) |
| Distribute horizontally, vertically | Three items | The items go in the order of their left edges, or of their top edges, and of equals in reading order. The first and the last stay, and the gaps between are equal, to one unit, with the larger gaps first. Refused when the gaps would add up to less than none: "Not enough room to distribute. Move the first and last apart, or select fewer." Refused too when a widget or a frame would overlap one, or a frame take one in: "Cutoff is in the way. Move it first." |
| Move left, right, up, down | An item | As the arrow key |
| Wider, Narrower, Taller, Shorter | One item that can grow, or no selection for the panel | As the Alt+arrow key. With no selection Wider's note says "Makes the panel wider", and the others likewise |
| Group | A widget, and no frame | Draws a [frame](#groups) around the selection |
| Ungroup | A frame | Takes away the selected frames. Their widgets stay |
| Reset to automatic layout | A designed panel | The panel is derived again, in one step of Undo. Its note says "Removes frames, labels, captions, and chosen widgets", and on the front panel "and controller slots" too (Brylie, 2026-12-03). No question is asked. Dimmed on a derived panel: "The panel is already automatic." |
| Select all | An item, else "The panel has no items" | Selects all items, as Cmd+A or Ctrl+A |
| Clear selection | A selection, else "Nothing selected" | Nothing is selected |

- **An item that does not apply is dimmed and still a stop.** The note at the menu's foot says why: "Select two or more items". A screen reader hears that the item is off, and why as its description. *Why:* a menu that hides items hides what can be done.
- **The note** is the line at the foot of the menu, in the same place for every item. It is about the highlighted item, and it is empty for one that has nothing more to say. Its room stays, and holds two lines, so no item moves: every note takes two lines at most, also one that says a name of 40 letters. A longer name can take a third line. The pointer on an item highlights it, as a key does. *Why one place:* the same words under many rows make a menu too tall to read. An item's menu has the note too, where one of its items has words for it.
- Each item shows its key, where it has one, as the platform calls it: "Option+Right" and "Cmd+A" on a Mac, "Alt+Right" and "Ctrl+A" elsewhere.
- The menu opens below its button, over none of the header, and ends 8 px above the status line. One that is taller than the room there scrolls, and the note stays.
- **Every drag has a way with no drag** (WCAG 2.2, SC 2.5.7): the arrows or Move, Alt+arrow or Wider and the others, Space or Shift-click for the rectangle.

#### An item's menu

Opened by a right-click, Alt+Enter, Shift+F10, the Menu key, or a screen reader's ShowContextMenu. Opening it, by any of these, leaves the selection as it is. While the menu is open, its item has the solid outline of a selected item with no corner marks, so the player sees whose menu it is. The menu's accessible name is the item's, "Cutoff menu". An item that is selected too keeps its corner marks. A command of the menu other than Add to selection and Remove from selection selects its item alone first, unless the item is in a selection of several.

- **Every item:** last, **Add to selection**, or **Remove from selection** when it is selected, also when it is the only one. *Why:* a screen reader's Click selects one item alone, and it has no other way to select several. *Why last:* what the item itself can do comes first.
- **An item in a selection of several** has **Group** and **Delete** for all of them, **Remove from selection** for itself, and nothing more. Group that cannot act is dimmed and says why: "Select a control", or "A frame cannot hold a frame".
- **A widget:** **Show as**, **Reset clip** on a meter with a clip light, **Caption…**, on the front panel **Controller slot…**, and **Unexpose**.
  - **Show as** is a group of radio items, one for each widget of the same group ([panel widgets](panel-widgets.md#the-baseline-set)), such as Knob, Fader, Horizontal fader, and Number. For a named choice it offers a segmented control for 2 to 4, radio buttons for 5, and a select list for any number; for on and off a toggle too. A module's own panel uses none of the rows of buttons ([Panel layout](#panel-layout), principle 6). The widget the module itself shows is always offered. The chosen one has the mark. The new widget has its own size, and keeps its corner where there is room, else it goes to the nearest free place. A widget with one choice has no group.
  - **Caption…** and **Controller slot…** go to the inspector's row ([Edit](#edit)). Controller slot… is there where its row is.
- **A label:** **Edit text…** and **Delete**.
- **A frame:** **Rename…** and **Ungroup**.

### Values on the front panel

A front-panel widget moves a parameter of a module on the canvas. The value belongs to the module, so the front panel saves no values.

- **A value outside the parameter's own range,** which only an edited file has, is moved to the nearest end when the patch opens, and the load note says so: "Cutoff was 90000 Hz, above its range, set to 20000 Hz." The note names the first three such values and counts the rest. It counts as a repair: the patch is changed, and the file is written only when the player saves.
- **A value outside only the front panel's narrower range** is left alone. The widget sits at that end of its travel and its text shows the real value. A knob, a fader, and a number have an arrow there that points past the end: a knob's is outside its focus ring. The hover text says "5.0 kHz is above this control's range.", and a screen reader hears "above the range" or "below the range" after the value. The first change, from any control of the parameter, brings it inside. *Why:* opening a patch must not change how it sounds.
- **Why a sub-patch's surface does this another way.** There, the value is the instance's and is written through the surface, so each level's range applies when the patch is read ([flattening](sub-patches.md#flattening), rule 12). At the top nothing is written through, and the module's own value is the one in the file. Why the two differ: [How a patch is flattened](../learn/flattening.md#why-the-top-level-does-not-clamp-at-open).
- **A narrower range on the front panel also limits the module's own knob and MIDI.** Every write to the parameter stays in that range: from the module's own control, a typed value, a reset, an inspector row, the control channel, or a MIDI control. So a knob on a tile can be drawn over a wider range than its value can reach. A control that the front panel cuts this way says so: its hover text ends with "The front panel limits it to 0.000 to 0.003", and a screen reader hears the same after the value. A range no narrower than the control's own adds nothing. *Why:* the front panel and a sub-patch's surface then work alike ([exposing](sub-patches.md#exposing)), and the panel's knob always shows the real value after a change. *Why say it:* without the words, a knob that stops halfway looks broken.
- **A share, not a small number.** A linear parameter that has no unit and no choice names and is not a whole number, shown with a narrower range that does not go below 0, on the front panel or a sub-patch's surface, reads as a percent of that range: 0.0003 of 0 to 0.003 reads "10%". Typing on it is in percent too, with or without the sign. With no narrower range, or one that goes below 0, it reads as a plain number ([control ranges](control-ranges.md#showing-the-value)): a share of -0.01 to 0.01 would read "50%" at 0. The inner control always does. A parameter whose descriptor reads in percent, a share saved 0 to 1, keeps its own percent, the value times 100, at any range: Feedback narrowed to 0 to 0.5 reads 0 to 50% ([saved values](port-and-parameter-text.md#levels-and-saved-values)). *Why:* a range says where the musical part of the travel is, and a share of it is easier to read than 0.0003; a share of a whole already reads as one.

### Groups

**Settled:** a group is a titled frame.

- A **frame** is a visible border with an optional title, such as "Filter" or "Amp". Widgets and labels inside its rectangle belong to it.
- Moving a frame moves its widgets and labels. Resizing it never moves them; a widget left outside stops belonging to it.
- Frames do not nest. *Why:* one level is enough to read a panel, and nested frames are rules nobody can see.
- **Group** draws a frame around the selection, one row taller at the top for its title, with the title "Group". It is at least 2 by 2. When row 0 is in the way of that, the selection moves down one row: "Moved 3 controls down for the title". With no row left below it is refused: "No room below". What is in the way is looked for after that. A widget that is not selected and would be inside, or a frame that would be met, refuses it: "Cutoff is in the way. Move it first."
- **Ungroup** removes the frame and keeps the widgets.
- A frame's title is read by screen readers as the group's name (NFR-UX-02).

### Focus order

- **Keyboard focus and a screen reader go through the panel in reading order.** *Why:* focus follows what the eye reads, with no separate order for the player to keep up to date.
- **A block** is a frame with what is in it, or a widget or a label in no frame. Blocks are read in turn, by these rules:
    1. Where a line between two rows goes right across and no block crosses it, what is above is read first. No empty row is needed.
    2. Else, at the leftmost side of a frame that no block crosses and that has a block on both sides, the left part is read first, then the right.
    3. Else the block is read that has no other block left directly above it, and none to its left in the same rows when one of the two is a frame. Of several, the first by row, then column. With none, the first by row, then column. The rest is read by these rules again.
- **A part with no frame is read by row, then column,** and so is the inside of a frame. So a panel with no frame reads by row, then column.
- **Four groups two by two** read along the rows (A, B, C, D) while a line goes across between the two rows. With one uneven row there is no such line, and they read by columns (A, C, B, D). *Why:* with no line across, the columns are what the eye sees (Brylie, 2026-12-03).
- **Rule 1 has no tolerance.** Places on the grid are exact, so a player who wants two rows can line them up. A tolerance would make the order depend on more than the places.
- **At one place,** a frame is read before a label, and a label before a widget; then the narrower, the lower, and what comes first by its title, text, or name. Frames are put in this order before it is worked out which frame holds what, so where two hold one widget, the first of them has it. *Why:* the order in the file never matters.
- *Why cut the panel, and not sort it by rows:* a frame's title puts its top above its knobs, so by its row it would come before a knob to its left, and what is below a small frame beside a tall one would come before the small one. Cutting a page by the space across it is a known way to find its reading order (Nagy and Seth, ICPR 1984; Meunier, ICDAR 2005; cited by their records, the papers are not read). Ours cuts rows first, and columns only at a frame. Code: `crates/loom-patch/src/panel/order.rs`.

### Built-in module panels

**Settled:** a built-in module's panel cannot be changed in M3. *Why:* every Filter looks the same in every patch, tutorial, and help page. For a different layout, collapse the module into a sub-patch and design its panel.

### Saved format

**Status:** Implemented, except built-in module panels in code. Code: `crates/loom-patch/src/panel.rs`.

A designed panel is saved with its definition (or, for the front panel, with the patch):

```ron
panel: Some(Panel(
    size: (18, 10),
    widgets: [
        Widget(kind: Knob, at: (0, 1), bind: "cutoff"),
        Widget(kind: Fader, at: (3, 1), bind: "resonance", caption: Some("Res"), slot: Some(3)),
        Widget(kind: Scope, at: (6, 1), bind: "out", size: Some((12, 6))),
    ],
    labels: [Label(at: (0, 8), text: "Voice")],
    frames: [Frame(at: (0, 0), size: (6, 8), title: Some("Filter"))],
)),
```

- `bind` names an exposed item. A panel with no `panel` field gets the derived one ([exposed controls](#exposed-controls-in-a-sub-patch)). Exposing alone never adds the field.
- `kind` is one of Knob, Fader, HorizontalFader, Number, Toggle, Radio, Select, Segmented, Button, Light, Readout, Meter, and Scope. What else a widget needs, such as a segmented control's width or a button's mode, comes from the item. *Why:* the module says these, and a copy in the file could disagree with it.
- The file lists widgets, labels, and frames each in [reading order](#focus-order). A file in another order is read, and saved in this one, with nothing said: it is not a repair. *Why:* the order in the list is the order the keys and a screen reader go in, so there is one order to keep, and moving a widget and moving it back leaves the file as it was.
- `at` is the column and row of the top-left corner. `caption` is the text under the widget on this panel, and what a screen reader calls it there. *Why:* the spoken name must hold the words on the screen (WCAG 2.2, 2.5.3). `slot` is the controller slot of a widget on the front panel. On another panel it is kept and does nothing. `size` is written for a meter or a scope that is larger than its own size. A field that is not set is not written.
- A library file's panel is the panel of the sub-patch it becomes, and opening the file alone keeps it ([sub-patches](sub-patches.md)).
- **Agreed, not built (M4, with [Default panels](#default-panels)):** built-in module panels in code use the same structure, with captions, labels, and frames available to them (FR-PANEL-09). Today's `Panel` and `Widget` in `loom-core` gain those fields.

**Every exposed item has exactly one widget on a designed panel, up to row 255.** *Why:* Expose always shows its result, and one item has one place, one caption, and one clip light.

**A panel that does not match is put right.** A patch must always open, and a panel must never hold a broken widget. The same rules run when a patch or a library file is read, when a part is inserted, swapped in, or pasted, and after every edit, at every level. A part a slot holds for later is put right with the rest. A panel that matches keeps everything on it. A number in the file is any whole number. One that is no whole number, or a kind that carries a value, is an error in the file, as it is elsewhere.

| What is wrong | What happens |
|---|---|
| A widget's item is not exposed | The widget is dropped |
| A second widget of one item | It is dropped |
| Two items with one name on the front panel | The second gets a name of its own, "Cutoff 2" |
| A front-panel item that stands for nothing in the patch | It is left out. An item of a module this build does not have stays |
| A front-panel range that is no range | It is cleared |
| An item has no widget | It gets its own widget at the first free place |
| A kind from another group ([panel widgets](panel-widgets.md#the-baseline-set)), or a name this build does not know | The item's own kind. A trigger display keeps its light |
| A size on a widget that cannot grow, or smaller than its own | The widget's own size |
| A widget off the panel, below row 64, or on one before it in the file | It moves to the nearest free place. With none, one below row 64 stays there |
| A label or frame off the panel | It moves onto it. A frame too large is cut |
| A frame with no size, or inside another frame | It is dropped, and its widgets stay |
| A controller slot that is not 1 to 16, or that another widget has | It is cleared |
| More than 256 labels, or more than 256 frames | The first 256 in the file stay. *Why:* every edit looks at all of them, so a file with thousands must not make each edit slow |
| A panel larger than 64 by 64, or smaller than what is on it | The nearest size that holds everything |

- **First free place:** by rows and then columns, in the panel's width (at least 12 units), outside every frame and clear of every label; then the same in any column; then the first place clear of other widgets, which can be in a frame or on a label. *Why outside frames:* a new widget belongs to no group until the player puts it in one.
- **64 by 64.** Expose never grows a panel past 64 by 64: on one with no free place it is refused with "The panel is full". *Why:* the limit keeps a tile readable. When something else leaves an item with no free place (a file that is read, or an edit that puts an item on the surface, such as a sub-patch that becomes a select and gets **Member**), the panel grows taller instead, up to 255 rows, and the load note or the status line says so. The status line says the first three such lines and counts the rest, each once, and not for an item or a panel that is only renamed or moved. *Why:* that edit is not about the panel, so a full panel must not stop it. An item past row 255 has no widget, and the note says that there was no room for it. It stays exposed and has its inspector row.
- An item behind a slot, or of a module this build does not have, is a knob, a light, or a meter, by what kind of thing it is.
- **The load note** lists the first three repairs of a panel and counts the rest: "Voice: its panel was put right: "Drive" was added." The front panel's is one note of the same kind: "The front panel was put right: another "Cutoff" is now "Cutoff 2"." It is settled first, so its panel is put right with the items that stay, and again when a linked library item is read anew. Insert, Swap, and Paste say it in the status bar after what they did. The patch counts as changed, and the file is written only when the player saves.
- A library file is put right before it is compared with the stored copy. *Why:* the copy already is, and a difference nobody made must not look like an update. When the file is taken as an update, the load note says what was put right in it.

### Acceptance criteria: panel editor

- [x] Dragging an inner knob onto the pane exposes the parameter and places a knob where it was dropped; the sub-patch tile in the parent shows it (`Ui` harness: `an_inner_knob_dropped_on_the_pane_shows_on_the_tile_outside`, `a_knob_lands_where_it_is_dropped`, `a_knob_lands_where_it_is_dropped_at_twice_the_zoom`).
- [x] A drag with Cmd on macOS, or Ctrl elsewhere, never touches the value, also on a depth ring, a face handle, a button, and in MIDI learn, and Ctrl on macOS exposes nothing. A press with the key and no drag does nothing, and a plain press after it works as before. The wheel with the key over a control still zooms. Escape, a lost window focus, a closed pane, another change to the patch, and a drop outside the pane change nothing, and letting go of the key cancels nothing. A mapped control that sends during the drag does not end it (`a_drag_with_the_shortcut_key_exposes_and_never_turns_the_knob`, `a_drag_with_the_shortcut_key_on_a_depth_ring_exposes_and_changes_no_depth`, `a_drag_with_the_shortcut_key_on_a_handle_exposes_its_twins`, `a_drag_with_the_shortcut_key_on_a_button_never_presses_it`, `in_midi_learn_a_drag_with_the_shortcut_key_still_exposes`, `a_drag_with_the_other_key_turns_the_knob_as_before`, `a_shortcut_click_with_no_drag_focuses_the_control_and_changes_nothing`, `the_wheel_with_the_shortcut_key_over_a_control_still_zooms`, `escape_cancels_the_drag`, `a_lost_window_focus_ends_the_drag_with_no_word`, `closing_the_pane_ends_the_drag`, `undo_during_the_drag_ends_it`, `a_patch_opened_during_the_drag_ends_it`, `a_drop_outside_the_pane_adds_nothing`, `letting_go_of_the_key_during_the_drag_cancels_nothing`, `a_value_moved_by_midi_during_the_drag_does_not_end_it`).
- [x] One drop is one step of Undo, also on an automatic panel and in a linked tile. The first drop on an empty panel, one on a panel with every cell taken, and one on a full panel of 64 by 64 do what the rule says. A widget of two values adds both items or neither, and only the missing one where one is exposed (`a_knob_dropped_on_the_pane_is_exposed_in_one_step`, `an_expose_drag_in_a_linked_tile_unlinks_it_in_one_step`, `the_first_drop_on_an_empty_panel_lands_where_it_is_dropped`, `a_drop_on_a_filled_panel_grows_it_no_more_than_it_needs`, `a_drop_on_a_full_panel_is_refused_and_changes_nothing`, `a_range_dropped_on_the_pane_exposes_both_values_in_one_step`, `a_handles_twins_go_in_side_by_side_in_one_step`, `where_one_twin_is_exposed_only_the_other_is_added`).
- [x] While the key is held the line, the pointer, and the hover text say what the drag does. The outline is at the place that is taken, and it is gone where nothing fits. The outline differs in shape from the other three marks, by its solid line and its arrow on a ring, and has a gallery view, in every vision. Nothing in the drag moves by itself (`the_held_key_says_how_to_expose_a_knob`, `the_expose_tip_shows_only_where_a_drag_exposes_something_new`, `the_outline_is_where_the_drop_lands`, `where_nothing_fits_there_is_no_outline_and_the_pointer_says_so`, `the_outline_and_its_arrow_are_painted_over_the_ghost`, `over_an_exposed_knob_the_outline_is_round_its_widget`, gallery view `panel-edit-drag`, `the_outline_moves_in_whole_units_and_nothing_animates`).
- [x] A plain drag of an inspector row's label exposes its one item where it lands, as one step of Undo: from a parameter's row with no widget on its tile, from a row under **Displays**, and from a sub-patch tile's row, onto the panel the pane shows. The row of one value of a range exposes that value alone, and on every inspector a label whose Expose button is on drags its item. A click on the label is no drag and moves the focus as any click on the inspector does; the press moves none, and neither does a drop in Play; in Edit the new widget is selected and focused. The ghost, the outline, Escape, a drop outside the pane or the window, a row that leaves the inspector mid-drag, an item exposed already, the pane closed, and a row that cannot be exposed do what they do from a tile. The label's pointer and its hover text say what its drag does, only while the pane is open (`a_parameter_row_dropped_on_the_pane_is_exposed_in_one_step`, `a_display_row_dropped_on_the_pane_is_exposed`, `a_sub_patch_row_goes_to_the_panel_the_pane_shows`, `a_click_on_a_label_is_no_drag`, `a_play_drop_from_a_row_moves_no_focus`, `in_edit_a_row_drop_selects_the_new_widget`, `a_row_drag_shows_the_ghost_and_escape_cancels_it`, `a_row_dropped_outside_the_pane_adds_nothing`, `an_exposed_row_is_not_added_again`, `with_the_pane_closed_a_row_drag_says_to_open_it`, `a_slots_display_dragged_says_why`, `a_row_with_nowhere_to_go_says_why`, `an_exposable_row_shows_the_tip_and_the_grab_hand`, `a_row_that_leaves_the_inspector_ends_its_drag`, `a_row_let_go_outside_the_window_adds_nothing`, `a_range_rows_drag_exposes_its_one_value`, `every_label_with_an_expose_button_drags_its_item`, `a_click_on_the_source_moves_the_focus_as_a_plain_click`, gallery view `panel-row-drag`).
- [x] The outline and its arrow meet their floor where they are drawn: on the panel and on the ghost over it, each on a ring in the panel's fill (`every_checked_colour_meets_its_floor`, `a_ghost_that_hides_the_drop_outline_fails`, `the_outline_and_its_arrow_are_painted_over_the_ghost`).
- [x] A control, a display, and both items of a widget of two values can be exposed by keys alone from the inspector, with no drag, and Unexpose likewise (`the_inspector_exposes_and_unexposes_by_keys_alone`).
- [x] The canvas context menu exposes the control that is focused or under the pointer, also by Alt+Enter, and says why when it cannot. On a tile inside a tile it acts on the enclosing surface, and on a sub-patch's tile on its own surface too (`inspector/exposure/tests.rs`, and the canvas tests named under [Acceptance criteria: canvas context menu](#acceptance-criteria-canvas-context-menu)).
- [x] Each of a widget's rows works by keys, and by a screen reader's SetValue for a field and by its list's actions for a select list. Enter on a widget goes to Caption, and each row is 24 pixels high or more. Each refusal says why, in the field's description too, and leaves no step of Undo. Each of them stops a save as a label's field does. Each message is spoken once (`a_widget_has_the_rows_that_apply`, `a_caption_is_typed`, `show_as_is_a_list_too`, `a_controller_slot_is_picked`, `the_last_slot_is_reached_in_the_smallest_window`, `a_screen_reader_sets_each_row`, `a_screen_reader_steps_the_lists`, `a_refused_row_is_named`). A screen reader's text reaches its own item after the selection moves (`a_screen_readers_text_goes_to_its_own_widget`), and leaves the field the player is in as it was (`a_screen_readers_text_for_another_widget_leaves_a_typed_text`, `a_screen_readers_text_for_another_widget_keeps_a_refused_text`, `a_screen_readers_text_for_another_widget_moves_no_focus`, `a_refused_screen_reader_text_leaves_the_typed_text`).
- [x] A rename keeps the selection, the focus, a lit clip light on this surface and on one outside it, the value, the mapping, and the slot, also through Undo and Redo, with Undo in Play too, through a save, and on an outer surface. Tab from a changed Name goes to the next row, Shift+Tab from it to the row before, and a press in Low takes the Name's draft first and lands in Low (`a_rename_keeps_the_selection_and_the_focus`, `a_rename_keeps_the_keys_in_play`, `undo_from_another_level`, `undo_follows_two_renames_of_one_step`, `a_rename_keeps_a_clip_light`, `a_rename_takes_everything_that_names_the_item_with_it`, `a_rename_two_levels_down_changes_the_surface_around_it`, `leaving_a_changed_name_goes_where_it_was_going`).
- [x] An empty name, a taken one, one of 81 characters, and one of U+200B alone are refused, and one with U+202E is cleaned. A name pasted with a line break saves and opens as the same name. A name from a file that is longer still opens and shows (`a_name_that_cannot_be_given_says_why`, `a_name_is_cleaned`, `a_pasted_name_saves_and_opens_the_same`, `a_long_name_from_a_file_opens_and_is_renamed`).
- [x] A name that a role requires, one that is optional, and one in a part that fills a slot are not renamed. Nor is one renamed to a role's name that is another kind of control, also in a part that fills a slot and does not fit. A rename that makes a sub-patch fit is allowed, and so is Unexpose (`a_name_that_a_role_uses_stays`, `an_optional_name_and_an_undeclared_role_count`, `a_rename_that_makes_a_sub_patch_fit_is_allowed`, `a_part_that_no_longer_fits_takes_no_role_name_for_another_kind`).
- [x] A range says what it is, moves a value outside it in the same step, and keeps one inside. With a mapped control sending during the change, the value ends inside the new range, and the next control change lands at its place in it. A range outside the selected control range selects the smallest one that holds it, also with a MIDI mapping on it (`a_range_is_typed`, `a_range_moves_a_value_outside_it`, `a_range_reaches_every_copy`, `a_mapped_control_ends_inside_the_new_range`, `a_range_selects_a_control_range`, `a_range_selects_the_control_range_of_a_range_widget`, `a_saved_range_opens_with_a_control_range_that_holds_it`).
- [x] A range edit is all or nothing: with no room in the engine's queue, the range, the control range, the value, and the steps stay as they were, and Enter and a save keep the text (`a_range_with_no_room_in_the_queue_changes_nothing`, `a_range_with_no_room_is_refused_as_text_is`).
- [x] A range that leaves nothing of one further out clears it, says so, and Undo brings both back; after Undo, Redo, and a save and an open both are as they were (`a_range_that_leaves_nothing_of_an_outer_one_clears_it`, `a_range_clears_an_outer_one`, `undo_brings_back_ranges_that_never_met`).
- [x] A part that is swapped, a member that is removed, and a patch that opens clear no range. The outer one counts again when the first part is back, and a save and an open in between keep the value (`a_swapped_part_clears_no_range`, `a_removed_member_clears_no_range`, `ranges_that_never_met_stay`).
- [x] A new range on an automatic panel leaves it automatic, and Reset keeps it. A new caption, widget, or slot makes it designed. Each row unlinks a linked tile, in the same step. The Member control has its rows and no others (`the_panel_and_the_item`, `a_choice_is_the_panels`, `a_row_of_a_widget_unlinks_the_tile`, `a_range_that_unlinks_the_tile_moves_the_value`, `the_member_control_has_its_caption`).
- [x] Low and High share one draft. A refused one stays on Enter. Leaving both drops it, and the line says why and which range stays. Undo with a Low and High still typed takes them back alone. With a refused pair, no step is undone or redone. An end not typed in is read when the range is taken (`a_range_is_typed`, `a_range_is_refused`, `undo_takes_a_typed_range_first`, `an_untouched_end_is_read_when_the_range_is_taken`).
- [x] A slot that is taken moves in one step, and the list names the widget that has it (`a_controller_slot_is_picked`, `a_slot_moves`).
- [x] Expose from the inspector places the widget at the first free place in reading order (`expose_and_unexpose_change_one_widget`, `the_first_free_place_is_in_reading_order`).
- [x] In Play mode, turning a pane knob changes the parameter; in Edit mode, the same drag moves the knob and the value does not change. Nor does it by the wheel, a double-click, a typed digit, a held button, a learn click, or a screen reader's Increment, Decrement, and SetValue, for every kind of control (`a_knob_in_the_pane_turns_its_parameter`, `the_pointer_changes_no_value`, `keys_and_a_screen_reader_change_no_value`, `a_late_request_of_a_screen_reader_does_nothing`, `a_click_in_midi_learn_arms_nothing`).
- [x] Moves and resizes snap to whole grid units; a drop onto another widget lands at the nearest free place, and the other stays (`a_drop_on_a_widget_takes_the_nearest_free_place`, `the_nearest_place_is_the_nearest_of_all`). A wide item grabbed at its right end lands at the place nearest to where it was drawn (`a_wide_item_lands_nearest_to_where_it_was_drawn`).
- [x] Align left on three widgets in different rows gives them one x, and the other five Aligns do the same for their edge or centre; Align refuses an overlap. Distribute, each way, gives gaps that are equal to one unit, and refuses with no room (`align_left_gives_three_rows_one_column`, `each_align_lines_the_items_up`, `align_refuses_an_overlap`, `distribute_makes_the_gaps_equal`, `distribute_refuses`).
- [x] Moving a frame moves its widgets and labels; frames cannot be placed inside frames or over one another (`a_frame_moves_with_what_is_in_it`, `frames_that_overlap_in_the_file_stay`). A moved frame takes in no widget from outside, by drag, by keys, or by a command (`a_moved_frame_takes_nothing_in`, `align_puts_nothing_into_a_frame`, `distribute_puts_nothing_into_a_frame`, `no_change_breaks_the_rules_of_a_panel`, `a_settle_never_puts_a_widget_in_a_moved_frame`, `align_never_gives_a_moved_frame_a_widget`), and a resized one does (`a_frame_takes_in_what_it_is_drawn_around`).
- [x] A frame that takes a widget in by a resize says so (`grips_resize`).
- [x] Group leaves a row for the title, moves the selection down at row 0, and refuses with the name of what is in the way (`group_leaves_a_row_for_the_title`, `group_at_the_top_moves_the_selection_down`, `group_says_why_it_cannot`, `group_looks_after_the_move_down`). Ungroup and Delete on a frame keep its widgets (`ungroup_keeps_the_widgets`, `delete_takes_widgets_labels_and_frames`).
- [x] A drag is worked out from its start, Escape gives it back, and another change to the panel ends it first as its own step: an expose, a linked file read anew, Undo, and turning Edit off (`the_path_of_a_drag_does_not_matter`, `escape_takes_a_drag_back`, `another_change_ends_a_drag_first`, `reading_a_library_file_ends_a_drag_first`, `turning_edit_on_or_off_ends_what_is_held`, `undo_names_a_drag_that_has_moved_something`, `a_button_that_comes_up_late_leaves_the_arrow`).
- [x] The selection, the focus, and a drag stay on their item through a new reading order, Undo, and Redo, also for two frames with one title. A linked file read anew while a frame is selected drops the selection, and Delete then removes nothing, also when the frame had the focus (`the_focus_stays_on_its_item`, `the_path_of_a_drag_does_not_matter`, `a_panel_read_anew_drops_the_selection`).
- [x] The first change of a derived panel is one step of Undo. One of 100 rows is put right in that step, says so, stays the same when it is settled twice, and is the same after it is saved and opened. On a full panel with one widget below row 64, a drag that frees a place moves it there, and Escape puts it back. Delete of a widget there says what moved to fit (`removing_a_widget_says_what_moved_to_fit`). Reset to automatic layout is one step (`the_first_drag_makes_the_panel_a_designed_one`, `a_tall_derived_panel_is_put_right_by_the_first_change`, `a_drag_that_frees_a_place_takes_the_widget_below`, `the_commands_of_arrange`).
- [x] Arranging a linked tile's panel unlinks it and says so, in one step; Escape, a refused arrow, and a new reading order alone do not (`arranging_a_linked_tiles_panel_unlinks_it`, `an_arrow_after_a_refused_one_unlinks_the_tile`).
- [x] The palette adds a label and a frame with their text ready to type, and Escape in the field goes to the new item. Delete and Backspace on a mixed selection are one step (`the_palette_goes_to_the_field_and_back`, `delete_and_backspace`).
- [x] Edit turns off on another level, a closed pane, New, and Open, and ends what is held. The line that is said when it is turned on says what the arrows do. A press on a header button takes the keys from the canvas (`a_press_on_the_header_takes_the_keys`). The header, the toggle, and the outlines show it without colour (`edit_ends_with_the_pane_the_level_and_the_patch`, `turning_edit_on_or_off_ends_what_is_held`, `the_toggle_turns_edit_on_and_off`, `each_item_has_its_marks`, `the_three_marks_differ_in_shape`).
- [x] Every item of the Arrange menu that does not apply is dimmed, is a stop, and says why, once, at the menu's foot (`arrange_says_why_an_item_is_off`, `the_reason_shows_at_the_foot`). The menu opens below its button and scrolls, also in a short window and at 200%, and Escape gives the focus back (`arrange_scrolls_below_its_button`). Lines part its groups (`lines_part_the_rows_of_arrange`).
- [x] Each command leaves the focus where the table says, and each result and refusal is said (`the_focus_after_group_and_ungroup`, `the_palette_goes_to_the_field_and_back`, `the_focus_after_delete`, `the_focus_after_the_item_goes_another_way`, `the_focus_after_a_menu`, `enter_goes_to_the_field_and_back`, `the_commands_of_arrange`, `each_message_is_spoken_once`).
- [x] Every item, grip, and header button in Edit is at least 24 pixels, also a widget one unit large and at 200% zoom, where the header's rows take at most half of the pane. Its buttons fit in the narrowest pane that Edit has, too. The three outlines meet the floors, and the gallery has an item that is selected and focused at once (`items_are_at_least_24_pixels`, `the_header_leaves_half_of_the_pane`, `the_header_fits_the_narrowest_pane`, `a_grip_leaves_room_to_drag_the_item`, `the_marks_of_a_panels_items_read_on_it`).
- [x] By a screen reader's actions alone: select two items, group them, align, and resize the panel (`actions_alone_arrange_the_panel`).
- [x] With the keys on the pane itself, the status line says what the arrows do, with and without a selection (`the_status_line_says_that_arrows_move_the_selection`, `the_scroll_hint_counts_the_room_round_the_panel`). Nothing in Edit moves by itself (`the_marks_stand_still`).
- [x] On a panel of 256 frames and 256 labels the marks stay under their limit (`the_marks_stay_under_their_limit`). A step of a drag and the Arrange menu place the widgets as often with many items as with few (`a_drag_step_places_the_widgets_once_for_all_items`, `an_arrange_menu_reads_the_panel_once`).
- [x] Undo and Redo take a text that is still typed first, and stay on its level (`undo_takes_a_typed_text_first`, `redo_takes_a_typed_text_first`, `undo_with_nothing_new_typed`, `undo_by_keys_in_the_field_is_the_fields`). A text that is refused as Edit ends says why (`a_refused_text_is_said_as_edit_ends`). The status line keeps no old count (`the_line_keeps_no_old_count`).
- [x] The pointer on a row of the Arrange menu fills the note, and no row moves (`the_note_is_about_the_row_under_the_pointer`, `every_reason_fits_the_room_of_the_note`). While an item's menu is open its item is marked (`an_items_menu_marks_its_item`).
- [x] No mark crosses a text, at any zoom, also where a caption reaches over the widget beside it, and the press there takes one item by a rule (`no_mark_crosses_a_text`, `a_mark_goes_round_the_caption`, `a_label_has_room_on_each_side`, `a_press_in_a_mark_takes_its_item`, `a_widget_under_a_label_can_be_pressed`, `the_marks_know_every_text`). The room round the panel holds the marks at its edge, in Play too (`the_room_holds_the_marks_at_the_edge`).
- [x] The meter that More's highlighted item names is outlined and in view (`the_highlighted_meter_is_outlined_and_in_view`).
- [x] Focus order is reading order, with a frame's widgets together, and a row of widgets along the row (`focus_and_a_screen_reader_follow_the_panel` in `crates/loom-app/src/surface/tests.rs`, `a_row_reads_along_the_row_through_its_frames`, `widgets_beside_a_frame_read_by_rows`, `a_widget_beside_staggered_frames_reads_next_to_the_nearest`).
- [x] No block is read before one right above it, or, beside a frame, before one to its left; the file's order never matters; and what it costs grows as the square of the blocks (`nothing_is_read_before_what_leads_it`, `the_files_order_never_matters`, `a_staircase_costs_the_square_of_its_blocks`). A screen reader meets the groups, labels, and controls in this order (`a_screen_reader_meets_uneven_groups_by_columns`, `a_label_below_an_empty_group_is_read_after_it`), and a panel is saved the same each time (`a_panel_is_saved_the_same_each_time`).
- [x] Show as switches a knob to a fader and refuses a widget from another group (`show_as_keeps_the_corner_where_there_is_room`).
- [x] Each arrange gesture is one undo step (`a_drag_moves_by_whole_units`, `a_held_arrow_is_one_step`, `the_commands_of_arrange`, `distribute_is_one_step`, `show_as_is_a_group_of_radios`, `delete_and_backspace`).
- [x] Expose on a full panel is refused, and the status line says why (`a_full_panel_refuses_expose`). An edit that outgrows a panel is done, and says so (`a_full_panel_grows_for_an_edit_and_refuses_expose`).
- [x] An exposed entry has one key, `param`, `display`, or `output`: an entry with none or two, or a display with a range, is refused by name (`a_bad_entry_is_refused_by_name`).
- [x] Open, Insert, Swap, and Paste put a bad panel right and say what changed; on Open a screen reader hears it (`a_repaired_panel_is_announced`, `inserting_a_file_with_a_bad_panel_says_what_was_put_right`, `swapping_to_a_part_with_a_bad_panel_says_what_was_put_right`, `pasting_a_bad_panel_says_what_was_put_right`).
- [x] Named choices show as the widgets their number allows (`choices_show_as_the_widgets_their_number_allows`).
- [x] One meter's clip light and peak hold are reset by keys, by a right-click, and by a screen reader, and no other light or peak changes; More is at least 24 pixels and is whole beside a title that wraps, at 200% too (`one_meters_clip_is_reset_by_keys`, `more_is_a_menu_button`, `more_is_large_enough_and_whole_beside_a_long_title`, `a_menu_closes_when_the_pane_shows_another_level`, `tab_from_a_meters_menu_goes_as_tab_in_the_pane_goes`, `a_right_click_on_a_meter_resets_its_clip`, `a_screen_reader_meets_more`, `a_screen_reader_resets_a_meter_by_its_node`, `the_keys_go_through_more`, `tab_stops_on_more_alone_where_there_is_no_control`, `more_goes_with_the_last_meter`, `meters_called_the_same_are_told_apart`).
- [x] A designed panel round-trips through the patch file; a widget bound to a missing exposed item is dropped with a status message (`a_designed_panel_round_trips`, `every_item_has_exactly_one_widget`, `a_repaired_panel_is_noted_and_saved_only_by_the_player`).
- [x] The front panel saves with the patch (`the_front_panel_is_saved_as_it_was_read`, `expose_puts_a_seventh_knob_on_the_designed_panel`).
- [x] At the top level, the front panel is arranged in Edit (`a_drag_moves_by_whole_units`, `the_panel_is_arranged_by_keys_alone`).
- [x] In Play, the pane's controls work as on a tile, by pointer and by keys, and what is selected on the canvas stays selected (`a_knob_in_the_pane_turns_its_parameter`, `keys_turn_and_type_in_the_pane`, `the_pane_never_changes_the_patch_itself`).
- [x] The pane in Play works by keys alone: the Panel button, Tab through the pane, Ctrl+Tab to it, and Escape out of it (`tab_goes_through_the_pane`, `ctrl_tab_goes_through_the_pane`, `escape_leaves_the_pane_step_by_step`, `escape_goes_back_to_the_canvas_control`, `closing_from_inside_the_pane_focuses_the_button`, `the_first_ctrl_tab_lands_on_the_first_control`, `a_control_that_goes_leaves_the_keys_on_the_pane`, `the_keys_follow_their_control_as_the_panel_changes`, `the_keys_tell_two_controls_with_one_caption_apart`, `the_keys_never_move_to_a_meter`, `a_closed_pane_forgets_its_last_control`, `the_status_line_says_that_arrows_scroll_the_panel`, `the_scroll_hint_never_covers_what_undo_did`, `select_all_from_the_pane_leaves_the_selection`).
- [x] A panel larger than the pane scrolls by its scrollbars, the wheel, and the arrow keys (`a_thumb_shows_where_the_panel_is_larger`, `a_panel_that_fits_exactly_has_no_bar`, `dragging_a_thumb_scrolls_in_proportion`, `a_press_beside_the_thumb_moves_a_page`, `the_wheel_scrolls_over_a_bar`, `the_thumb_stands_out`, `arrow_keys_scroll_the_bare_pane`). A list and a typed field are drawn where they are clicked, beside the gutters, and a press or a wheel step in a gutter closes them (`a_list_is_drawn_where_it_is_clicked`, `a_typed_field_is_reported_beside_the_gutters`, `a_press_or_a_wheel_step_in_a_gutter_closes_what_is_open`).
- [x] A screen reader meets the pane as a region with its controls, and can turn them (`a_screen_reader_meets_the_pane`, `an_empty_panel_says_so`).
- [x] Another level, a closed pane, and a new patch end what is held in the pane (`a_change_of_level_lets_go_of_a_held_button`, `closing_the_pane_lets_go_of_what_is_held`, `the_pane_stays_open_over_a_new_patch`, `a_typed_field_ends_with_its_level_and_with_the_pane`).
- [x] A held button lets go of what it held, however its widget goes (`crates/loom-app/src/holds/tests.rs`).
- [x] MIDI learn marks and arms the pane's controls (`midi_learn_marks_the_panes_controls`).
- [x] A light, a meter, or a scope in the pane is read only while something shows it (`only_the_open_pane_watches_its_lights`, `only_the_open_pane_reads_its_meter_and_scope`).
- [x] At the top level, Expose and Unexpose change the front panel, with undo and redo, and deleting the module takes its items off (`expose_at_the_top_puts_an_item_on_the_front_panel`, `deleting_a_module_takes_its_items_off_the_front_panel`, `undo_brings_back_what_a_delete_took_off_the_front_panel`, `an_exposed_item_shows_in_the_open_pane`, `expose_puts_a_seventh_knob_on_the_designed_panel`). Expose on a full one is refused (`expose_on_a_full_front_panel_is_refused`). Where a file has one item under two names, Unexpose takes off the one picked (`unexposing_one_name_keeps_the_other_on_the_front_panel`).
- [x] A patch plays the same in `loom render` and in the app when a value is outside the front panel's range, and the widget says so (`a_front_panel_does_not_change_how_a_file_plays`, `a_value_outside_the_front_panels_range_is_left_alone`, `a_value_past_the_end_has_an_arrow_there`, `a_screen_reader_hears_that_a_value_is_past_the_range`).
- [x] A value outside the parameter's own range is moved in when the patch opens, and the load note says so (`a_value_outside_its_parameter_is_moved_and_said`, `many_values_that_moved_are_counted`). The player alone saves it (`what_was_put_right_on_the_front_panel_is_saved_only_by_the_player`).
- [x] A narrower range on the front panel limits the module's own control and MIDI (`a_value_outside_the_front_panels_range_is_left_alone`, `a_front_panel_range_steers_midi_and_moves_no_value`), and the control says so in its hover text and to a screen reader (`a_modules_own_control_says_the_front_panel_limits_it`, `a_sub_patch_control_says_the_front_panel_limits_it`).
- [x] A number a screen reader sets on a narrowed control, on a sub-patch's tile or in the pane, reaches the module as sent, kept in the range (`set_value_on_a_narrowed_control_is_exact_and_stays_in_range`).
- [x] Each front-panel item has a name of its own, and what stands for nothing is left out and said (`every_item_has_a_name_of_its_own`, `what_stands_for_nothing_goes_before_the_panel_settles`, `an_unknown_modules_items_are_kept`, `the_items_of_an_older_module_stay`, `a_range_that_is_none_is_cleared`, `a_refresh_settles_the_front_panel`).
- [x] A linear parameter with no unit and a narrower range from 0 up reads and takes a percent (`a_share_of_a_narrow_range_reads_as_a_percent`, `the_synth_voices_surface_reads_percent_and_decibels`).
- [x] A control in the pane is at least 24 pixels, its text at least 11, the pane leaves the canvas 400 pixels and can always be closed, and nothing overlaps at 200% zoom (`the_pane_can_be_used_and_closed_at_its_smallest`, `the_pane_is_as_wide_as_its_panel_with_room_for_the_canvas`, `the_pane_zooms_with_the_canvas_and_stops_at_100_percent`, `the_pane_holds_together_at_200_percent`, `the_front_panels_labels_do_not_overlap_at_200_percent`, `long_words_wrap_in_the_pane`).
- [x] The Panel pane works by keys alone in Edit: Tab into the pane, toggle Edit, select two items, move, resize, group, and leave, with every line said once (`the_panel_is_arranged_by_keys_alone`, `tab_goes_through_the_header_the_items_and_the_grip`).

### Out of scope: panel editor

- Embedding a sub-patch's panel inside its parent's panel (FR-PANEL-08). Later, as one more widget kind.
- Performance mode itself: showing only the front panel, locking edits, large controls (FR-PERF-01). It shows the panel this editor builds, and has its own spec.
- Colours, images, and free styling. ADR-0025 gives one design language.
- Changing built-in module panels.

## Interaction on the canvas

| Gesture | On a control | On a display or empty panel area | On the tile header |
|---|---|---|---|
| Drag | Changes the value | Moves the tile | Moves the tile |
| Click | Select list, toggle, segmented control, radio, button: acts | Selects the tile | Selects the tile |
| Double-click | Resets to the default | Opens the larger editor, if the module has one | Opens a sub-patch |
| Shift-drag | Fine adjustment | | |
| Cmd-drag, or Ctrl-drag where the key is Ctrl | Exposes it on the panel ([adding and removing](#adding-and-removing)) | Exposes a display; an empty area moves the tile | Moves the tile |

- Every control is reachable by keyboard, with visible focus (NFR-UX-01).
- Editing a control on a tile also selects that module, so the inspector follows.

## Level of detail

A tile draws at the three steps of the [visual system's level of detail](visual-system.md#level-of-detail) ([#945](https://github.com/brylie/LoomDSP/issues/945)); the tile that holds the keyboard focus, or whose part does, draws at Full at every zoom:

| Step | Controls | Displays |
|---|---|---|
| Full: the default zoom and closer | Full widget with label and value | Full detail; a face in full |
| Reduced: farther out, while port labels are at least 7.5 px on screen | Full widget with label and value | A face shows its main mark, redrawn only on change; a scope becomes its level |
| Header and jacks | Not drawn | Not drawn |

*Why:* large patches stay readable and fast (FR-CANVAS-11). Where labels can be read, controls are drawn with their text; where they cannot, you read the structure, not the values, and the tile shows its header and jacks only.

## Redraw

**Draw a frame when something visible changes.**

- Graph edits, camera moves, hover, and control drags redraw.
- A display redraws when its data changes and the tile is on screen at a zoom where the display is drawn.
- A scope on screen animates while its trace moves, at most once a frame. A still smooth wave, or a trace that moves by less than can be seen, draws nothing. A wave with a corner sharper than a sample can still wake it, as [Drawing the scope trace](#drawing-the-scope-trace) explains. (Implemented, [#730](https://github.com/brylie/LoomDSP/issues/730).) A step light changes a few times a second, so it redraws a few times a second.
- Nothing on screen changing means no redraw.
- **A running transport is not idle** (Implemented, [#730](https://github.com/brylie/LoomDSP/issues/730)). The Transport's Beat light flashes on every beat while the transport runs, so a patch with that light on screen draws a few frames each beat. That is a visible change, and the frames are correct. *Why:* "idle" means nothing on screen changes. A running transport also flashes the lights it drives, such as Clock Divide's, Phase Trigger's, and step lights. So a check that a patch draws no frames at rest runs with the transport stopped, or with no light it drives on screen. `--measure-idle` counts these frames as `lights`, not `meters` ([frame meter](frame-meter.md#causes)). A new patch's transport starts running ([clock](clock.md)), so this applies to most patches. These are [one-sample trigger lights](#lights-for-one-sample-triggers).

*Why:* GPU time is not the limit (the canvas holds 120 fps with 300 modules). Battery and heat are, and a laptop on stage often runs on battery. Drawing only what changed keeps the cost in line with what the user is looking at.

Measure on the reference laptop: idle CPU and GPU with nothing changing, and CPU, GPU, and power with four scopes on screen.

## Cables do not animate

Cables do not pulse or change brightness with the signal they carry. Signal activity (FR-VIS-01) is shown on ports, as a steady state such as "carrying signal" or "silent", updated a few times a second. *Why:* when everything moves, nothing stands out, and constant motion tires the eyes. Hover focus already brings the cables you care about to the front.

## The inspector

The inspector stays, as the place for:

- every parameter, including those not on the tile;
- typing exact values;
- modulation ranges, MIDI mappings, and other settings that do not fit on a control.

### Layout

**Status:** Agreed, M1 ([#457](https://github.com/brylie/LoomDSP/issues/457)).

- **With nothing selected,** two short lines ("Select a module to edit it." and "Press A over the canvas to add one.") and a **Keyboard shortcuts** button that opens the shortcut list in the help overlay. *Why:* the full list of gestures was useful once and noise after; it was about 30 lines in a 280 px column.
- **A module** shows its name, the **Help** button, its description, then its parameters. The type ID is not shown here: it is in the header's hover text and in help.
- **Ports** come last, under small **Inputs** and **Outputs** headings, one line each: the label, then the signal kind and usual range ("audio, -1 to 1"). The description is in the line's hover text.
- **Modulation assignments** under a parameter use the matrix's card ([modulation.md](modulation.md#slice-3-the-modulation-matrix)) without the target line: on and source with ×, the polarity as a quiet pick list, then the depth slider and value. New assignments come from one **Add modulation…** button for the module, at the end of the parameters, not one under each (Implemented with [#948](https://github.com/brylie/LoomDSP/issues/948), 2026-11-30; [visual system, The inspector](visual-system.md#the-inspector)).
- The scrollbar takes its own space, so it never covers a value.

MIDI learn grew past the inspector. ADR-0013 places it there, and that ADR is frozen, so the change is recorded here: learn mode arms controls on tiles as well as inspector rows, and the inspector shows each parameter's mapping and removes it ([MIDI learn](midi-learn.md#seeing-and-removing-mappings)). *Why:* touching the control you want, then the hardware, is the order the user thinks in.

### Removing an item

**Status:** Agreed.

Lists in the inspector, such as a parameter's MIDI mapping or its modulation assignments, share one remove control.

- A small **×** button at the end of the item's row removes that item. Hovering it shows what it removes, for example "Remove MIDI mapping". *Why:* one small, familiar mark in the same place on every row is quick to find and takes little room in a narrow inspector. The hover text says exactly what goes, because a bare × does not.
- It acts at once, with no confirmation. *Why:* removing a mapping or an assignment is quick to redo, and undo ([#12](https://github.com/brylie/LoomDSP/issues/12)) will bring it back.
- Used by [MIDI learn](midi-learn.md#seeing-and-removing-mappings) and by modulation's [remove button](modulation.md#seeing-assignments).

## Scope module

**Status:** Implemented ([#60](https://github.com/brylie/LoomDSP/issues/60)). Drawing the trace is [#62](https://github.com/brylie/LoomDSP/issues/62), and a resizable tile is [#61](https://github.com/brylie/LoomDSP/issues/61). Catalogue: MT-VIEW-01 Probe, scope mode.

The first display module that shows a signal over time.

### Module

- **`loom.display.scope`**, category Display. One audio input `in` and one output `out` that passes `in` through, sample for sample, as the level meter does. *Why a pass-through output:* probes read outputs, so the app probes the scope's own `out`. The scope can sit inline in a signal path or hang off an output, and an unconnected scope needs no special case.
- Parameters:

| Name | Label | Range | Default | Notes |
|---|---|---|---|---|
| `window` | Window | 0.001 to 1 s | 0.02 s | Logarithmic. The time shown across the display. One second is the history `ScopeTrace` keeps. |
| `auto` | Auto | 0 or 1 | 1 | Whole number. On: the trigger level is halfway between the lowest and highest sample, as in [telemetry](telemetry.md). |
| `level` | Level | -10 to 10 | 0 | The trigger level while `auto` is off. [Control ranges](control-ranges.md) -1 to 1 (default) and -10 to 10, like the scope's vertical ranges ([#329](https://github.com/brylie/LoomDSP/issues/329)). |
| `slope` | Slope | 0 Rising, 1 Falling | 0 | Which edge starts the trace ([#329](https://github.com/brylie/LoomDSP/issues/329)). In the inspector only, and always shown, because it applies with `auto` on or off. *Why not on the tile:* most patches never change it, and the tile keeps its size. |

- Its panel: the scope widget at the top (9 by 5 grid units, bound to `out`, no caption), added in #62, and below it a knob for `window`, a toggle for `auto`, and a knob for `level`. Code: `SCOPE` in `loom-modules/src/display.rs`, `Trigger` in `loom-app/src/live.rs`, and `loom-app/src/probe_menu.rs`.
- The parameters never change the audio. They tell the app how to draw the trace.
- *Why an auto toggle:* most signals trigger well at their midpoint, including envelopes and pitch with an offset, which never cross 0. A fixed level is for picking one edge of a complex wave. A toggle keeps both without a knob that means two things.

### Trigger

- `ScopeTrace` takes the level and the slope from the module: automatic, or the fixed `level`; a rising or falling edge. The rest of the trigger is unchanged: the chosen edge, with hysteresis of a tenth of the history's swing, found to a fraction of a sample. The hysteresis never reaches below the lowest sample on a rising edge, or above the highest sample on a falling edge, so a fixed level near either end of the signal still triggers.
- If no edge crosses a fixed level, the trace runs free, as for a flat signal.

### Add scope and Add meter

A one-step gesture on a cable or an output places a scope or a level meter next to it, already connected. *Why:* a probe should be as quick as a glance, but the result is an ordinary module you can keep, move into a sub-patch, or put on a front panel.

- **Right-click** an output port or a cable to open a small menu with **Add scope** and **Add meter**. A right-drag still pans the canvas: the menu opens only if the pointer moved no more than 4 screen pixels between press and release, the same allowance as a double-click. Right-clicking empty canvas opens the module browser there ([module browser](module-browser.md), Opening the browser). Right-clicking anything else opens no menu.
- The menu closes when an item is chosen, on Escape, or on a click outside it. While it is open, the canvas takes no pointer or key input, as with the module browser, so it cannot pan or zoom away from the menu.
- **What it connects:** a new cable from the output to the new module's `in`. On a cable, the output is the cable's source. The cable stays as it is. *Why:* the sound path does not change, and outputs can feed many inputs.
- **Where it goes:** with its top-left corner 3 grid units right of the output port, or of the point clicked on the cable, and its `in` port as close to the same height as the grid allows. If that overlaps a tile, it moves down in steps of 2 grid units until it does not.
- The new module is selected. Adding it and its cable is one undo step. If the output is gone when an item is chosen, nothing is added and the status bar says why.
- While the menu is open, the clipboard shortcuts (copy, cut, duplicate) do nothing.
- The control channel offers the same action, so it can be checked in the running app.

### Canvas context menu

**Status:** Agreed, M3.5 ([#330](https://github.com/brylie/LoomDSP/issues/330), 2026-11-01). It grows the probe menu above into the one canvas menu. The row for a control or a display is Implemented in M3 ([#1036](https://github.com/brylie/LoomDSP/pull/1036)).

A right-click opens a menu for what is under the pointer. Right-clicking a tile that is not selected selects it first.

| Under the pointer | Items |
|---|---|
| One tile | Copy, Duplicate, Delete, Help. A module or a slot adds **Save selection to library** ([saved groups](sub-patches.md#saved-groups)), except for the Transport or a port tile. A sub-patch adds Open, Dissolve, and Save to library ([sub-patches](sub-patches.md)). |
| A tile in a selection of several | Copy, Duplicate, Delete, Make sub-patch, **Save selection to library**, which saves the whole selection ([saved groups](sub-patches.md#saved-groups)), except for a selection of only the Transport or port tiles. A sub-patch tile adds Save to library, which saves that sub-patch. Where a sub-patch tile's menu has both saves, each says what it saves |
| A control or a display | What its tile has, and first **Expose on Voice**, or **Expose on front panel** at the top level. One that is exposed has **Unexpose on Voice**, or **Unexpose on front panel**. It acts on the enclosing surface. A control on a sub-patch's tile adds Unexpose for its own surface, with "(this tile)" and "(outer)" where the two have one name. An XY pad's or a range widget's row exposes both its items, in one step of Undo, and Unexpose takes both off. Where one half is exposed and the other is not, each half has its own item, named as its inspector row is, each one step: **Expose Resonance on Voice** and **Unexpose Cutoff on Voice**. Dimmed where its inspector button is off, with the same words. A line parts these from the tile's items. A curve or a step grid has none of them ([#76](https://github.com/brylie/LoomDSP/issues/76)) |
| A step grid's cell | **Set value…** and **Reset to default** on a value or both cell, **Reset to default** on a gate cell, then a line, then the tile's items. A chord cell has the tile's items only. Set value… opens the typed field on the cell, and its value and the reset are each one step, in learn mode too ([step grid](panel-widgets.md#step-grid)). Implemented in M3 |
| Empty canvas | No menu: a right-click opens the module browser there, and the module goes at the point (Brylie's decision, 2026-11-28, [module browser](module-browser.md)). Paste and Select all keep their keys, Cmd+V at the pointer and Cmd+A. Was: Add module here, Paste here, Select all |
| An output | Add scope, Add meter, Disconnect all |
| An input with a cable | Disconnect |
| A cable | Add scope, Add meter, Delete cable |

- Each item shows its shortcut on the right. An item that cannot act now is shown dimmed, not hidden. *Why:* the menu teaches the shortcuts, and items that move around are hard to find.
- **Keyboard:** Shift+F10, the Menu key, or Alt+Enter ([UI layer](ui-layer.md), section 6, rule 13) opens the menu for the focused control, else for the selection; with neither, nothing opens, since empty canvas has no menu. Up and Down move, Enter acts, Escape closes (NFR-UX-01).
- **Screen reader:** it opens a control's menu by these keys on every system. A display takes no focus, so its menu opens by the reader's ShowContextMenu, where the system's accessibility adapter passes that on: Windows and Linux today, not macOS. On every system, the display's Expose button in the inspector always works.
- **After Expose or Unexpose:** choosing the item closes the menu, and the focus goes back to the control. The status line says what changed, and a screen reader speaks it once: "Cutoff is exposed on Voice", "Cutoff is no longer exposed on Voice". Unexpose on a sub-patch tile's own surface takes the control off the tile. If it had the focus, the focus goes to the tile, which stays selected.
- It stays a pop-up over the window: while it is open, the canvas takes no input, as for the probe menu.
- The control channel can open it and pick an item by name, as it does for the probe menu.

### Acceptance criteria: canvas context menu

- [ ] Each target gets the items in the table, dimmed when they cannot act (`Ui` harness).
- [ ] Cmd+V places the pasted modules at the pointer, and a right-click on empty canvas places the new module there (`Ui` harness). Was: Paste here and Add module here, before the empty-canvas menu gave way to the browser (2026-11-28).
- [ ] Shift+F10 or Alt+Enter opens the menu for the selection, and the arrows and Enter pick an item (`Ui` harness).
- [x] A control or a display has Expose or Unexpose first, then a line, then its tile's items: both items of a range widget in one step, an item for each half when one is exposed, the outer and own surfaces of a sub-patch tile's control, a display in a slot dimmed with the inspector's reason, and nothing for a face. The menu key opens it for the focused control, and a screen reader's ShowContextMenu on a control does too. Escape closes it and the focus goes back to the control. Choosing an item keeps the focus on the control, or puts it on the tile when the control left it, and the result is spoken once (`inspector/exposure/tests.rs`; `right_click_on_a_widget_opens_the_menu_for_it` and `the_menu_key_opens_the_menu_for_the_focused_control` in `loom-canvas`).
- [ ] The Add scope and Add meter tests still pass.

### Insert onto a cable

**Status:** Draft ([#835](https://github.com/brylie/LoomDSP/issues/835), FR-CANVAS-08).

Open **Insert module…** on one cable, or open the context menu of its focused connected input with Shift+F10, the Menu key, or Alt+Enter and choose the same action. The connected input identifies one cable even when its source feeds several destinations. Use the keyboard port navigation from [#524](https://github.com/brylie/LoomDSP/issues/524) to reach that input. Both paths open the module browser for the chosen cable.

Offer built-in processors with one matching input and one matching output. Match each port's declared signal type to the endpoint it faces and apply the ordinary graph checks, including bundle widths. This is a filter for insertion. Ordinary cable connections still follow their existing rules. Leave modules with several matching pairs out of this first slice. After the player picks a module, show its snapped position, both named ports, and the highlighted cable. Click to place the preview on that cable, or press Enter at the preview's default snapped position beside it. The preview's accessible name includes both endpoints and the proposed pair. Escape cancels.

At confirmation, recheck the chosen endpoints and port pair. If the cable changed, close the preview and report why the patch was left intact. On success, stage the module and both replacement cables together, replacing only the chosen cable. Select the new module and record one undo step. The engine gets the completed graph at one swap, following [live patching rule 9](live-patching.md#rules). A staged retry keeps the old graph playing until it can send the entire edit.

**Acceptance:** in the UI harness, use both entry paths on Saw Out → SVF In in Subtractive, with a second branch from Saw Out. Confirm the preview names both ports, then check insertion, undo, and redo. Try Escape, an ambiguous module, a changed cable, and the module limit. Compare the stored connections and history with the state before each cancelled or refused edit. For a live check, hold a note while inserting an eligible processor. Capture the audio and verify that the engine swaps straight from the original graph to the inserted graph with the rule 9 transition.

### Acceptance criteria: scope module

- [x] The scope module passes its input through, bit for bit. It has a reference test and a block-size check.
- [x] A falling slope starts the trace on a falling edge, and a fixed level of 3 triggers on a signal between 2 and 5 (tests in `crates/loom-app/src/live/tests.rs`).
- [x] Level meter: a peak of 1.0 lights the clip light until it is clicked; the peak hold shows the highest peak in dB; a double-click resets both (`Ui` harness, `crates/loom-app/src/clip/app_tests.rs`).
- [x] A patch that makes infinity at the output counts silenced samples and shows the error message for 10 seconds after the last one; clipping with safety Off shows the warning (test).
- [x] Its parameters are `window`, `auto`, `level`, and `slope`, with the ranges above. Its panel has a knob, a toggle, and a knob for the first three, and `slope` is in the inspector.
- [x] `ScopeTrace` with a fixed level triggers on that level, and runs free when nothing crosses it. With `auto` on it behaves as before.
- [x] Right-clicking an output or a cable opens the menu. A right-drag pans and opens no menu. Right-clicking a tile opens its own menu, including Help. An input opens no menu, and empty canvas opens the module browser.
- [x] Add scope and Add meter, on an output and on a cable, place a module whose `in` is connected to that output, next to it and overlapping no tile. The cable that was clicked stays. The new module is selected.
- [x] Undo removes the new module and its cable in one step.
- [x] Escape and a click outside close the menu and add nothing. While it is open, keys do not reach the canvas.

## Module panels on tiles (M1)

**Status:** Agreed ([#7](https://github.com/brylie/LoomDSP/issues/7)). This section turns the general rules above into what M1 builds for built-in modules. Where the two differ, this section wins for M1.

### Panel declaration ([#67](https://github.com/brylie/LoomDSP/issues/67))

**Status:** Implemented. Code: `Panel`, `Widget`, and `ModuleDescriptor::check_panel` in `loom-core/src/descriptor/panel.rs`.

- A `ModuleDescriptor` has a `panel`: its size in grid units (width and height), and a list of widgets. A module with nothing on its tile has an empty panel.
- Each widget has a kind, a grid position inside the panel, and a binding by name: a parameter for controls, a display value for lights. *Why names:* parameter names are stable IDs (AGENTS.md rule 5), and the M3 panel editor will save bindings the same way.
- M1 widgets. Most are 3 grid units wide. The button is wider, so a performance control can be large. Radio buttons are wider too, so their choice names fit ([#394](https://github.com/brylie/LoomDSP/issues/394)).

| Widget | Size (grid units) | Binds to | Behaviour |
|---|---|---|---|
| Knob | 3 × 3 | Any parameter | A dial with its label below. Uses the parameter's mapping (`ParamSpec::normalize`). |
| Toggle | 3 × 2 | A whole-number parameter from 0 to 1 | Off or on, with its label below. |
| Radio buttons | 6 × (2 × choices + 1) | A whole-number parameter with [choice names](#choice-names) | Two rows per choice name, so each option is at least a 24 px target at 100% zoom (30 px; #945), top = minimum value. Label above. |
| Button | 6 × 3 | A whole-number parameter from 0 to 1, and a different whole-number `mode` parameter from 0 to 1 | A large button. Its fill shows the bound parameter. Gestures are under [Interaction](#interaction-68). |
| Light | 3 × 2 | A display value | Brightness is the value clamped to 0 to 1. Label below. |

#### A given size

A built-in panel gives a widget a size of its own where the kind's own size would not line up with what is beside it:

| Widget | Own size | It can be given | Why |
|---|---|---|---|
| Number, select list | 5 × 2, 6 × 2 | Any larger width | As wide as the row it stands over or under |
| Vertical fader | 2 × 6 | Any larger width | Its track stands over the toggle under it, and its value has room |
| Toggle, light | 3 × 2 | 3 rows | Level with the knobs beside it |

- A given width is at least the kind's own. A given height is 3 rows, the knob's. The registry refuses any other size, and a given size on any other kind.
- A wider fader's track stays in the middle of its cell. A toggle or a light of 3 rows has its switch or lamp at the knob's dial and its caption at the knob's caption. Its press takes the whole cell.
- Only a built-in panel gives these sizes. A [saved panel](#saved-format) does not hold them: it saves a size only for a widget that can grow, so a fader, a toggle, or a light on a sub-patch's panel has its kind's own size, and so it has on a derived panel. *Why:* there the player places each widget, and one that stands beside a knob can be moved.

- **The registry refuses a panel that does not fit its module:** a binding to a parameter or display value the module does not have, a toggle, radio, or button on a parameter that does not match it (radio buttons need choice names), a button whose mode is missing, out of range, or the same parameter, a widget outside the panel, or two widgets that overlap, unless they [share a place](#a-shared-place). *Why:* a third-party module gets the same checks as a built-in one, at registration, not as a broken tile later.
- **Built-in panels:** a knob for every parameter except the noise seed, MIDI Note's channel and bend range, and Button's `mode`, which stay in the inspector. Button's `on` is the button, not a knob. MIDI Note and Voice Assigner each have a light for their gate, and Envelope a light for its level. Clock Divide has a [trigger light](#lights-for-one-sample-triggers) on its output; Phase Trigger's face has a lamp that reads the same trigger, in place of a light ([module faces](module-faces.md#the-phase-ring-as-built)).

#### A shared place

**Status:** Implemented. Code: `ModuleDescriptor::never_shown_together` in `loom-core/src/descriptor/panel.rs`, `close_up` in `loom-app/src/scene.rs`.

- Two widgets may stand on the same grid cells when they never show together: both show only under choices of one parameter, and no choice shows both. The Delay's Change (Clean and Diffuse) and Interval (Shimmer) share one place in their row.
- A control's condition is its parameter's `shown_when`. A display's condition is its own.
- The registry checks the rule pair by pair. Two widgets that overlap are refused when either has no condition, when their conditions name different parameters, or when one choice shows both.
- A row that closes up keeps the smallest gap between widgets that stand apart. Two widgets in one place leave no gap, so they never close a spaced row up to touching.
- *Why:* a mode that swaps one control for another keeps it where the hand expects it, and the panel is no wider than the mode that needs the most room. *Why pair by pair:* a widget shown in two modes can share with two others, each shown in one of them.

### Display values ([#69](https://github.com/brylie/LoomDSP/issues/69))

**Status:** Implemented. Code: `loom-core/src/display.rs`, `Module::displays`, `Controller::display`.

- A descriptor lists its display values as `DisplaySpec`s ([text](port-and-parameter-text.md#display-values)), at most 4. A module writes them in `Module::displays`, which the engine calls once after each block for every module that has any.
- They travel in a **latest-value table**: 4 atomic floats per module slot, allocated once when the engine is created. The engine stores, the UI loads whenever it draws. Nothing waits, nothing allocates, and the table can never fill up. *Why not the meter queue:* only the latest value matters for a light or a step position, as [telemetry.md](telemetry.md) notes for this kind of data.
- When a module is added to a slot, its values are set to 0 first, so a new module never shows the values of the one that was there before.
- The UI reads them by module ID and index through the `Controller`.
- Display values never change the audio. *Why:* determinism (AGENTS.md rule 3).

### Tile layout ([#68](https://github.com/brylie/LoomDSP/issues/68))

**Status:** Implemented, as the anatomy of ADR-0053 since [#945](https://github.com/brylie/LoomDSP/issues/945) (designer, 2026-11-29; [visual system, Module anatomy](visual-system.md#module-anatomy), open point 18, settled). Code: `ModuleView::width`, `port_row`, `widget_bounds`, and `tile_size` in `loom-canvas/src/scene.rs`.

- **The port rows come first.** Under the 36 px header come as many 26 px port rows as the side with more ports has, inputs on the left and outputs on the right of each row. Each port's row is its side's half of the tile: its pointer target and the box of its hover and focus marks.
- **The panel sits under the rows,** at the tile's full width, centred when narrower, with the face on its top rows and the controls under it.
- Tile width is the larger of the panel and two label columns of 4 grid units each, and at least 11 grid units, so titles still fit. Tile height is the header, the rows, the panel, and the padding, rounded up to whole grid units. A grid unit is 15 world units.
- **A port label** starts inside its row's focus ring and runs inward to the ring's inner edge, short of the tile's middle, where it is cut with "…"; the port's hover text shows it in full.
- *Why:* every port's row is a target of at least 26 px, and ports and cables keep their place at the tile edges.

### Interaction ([#68](https://github.com/brylie/LoomDSP/issues/68))

**Status:** Implemented. Code: `loom-canvas/src/input/`, `controls.rs`.

| Gesture | Knob | Select list, toggle, segmented control, radio | Light, empty panel area | Header |
|---|---|---|---|---|
| Drag | Up raises, down lowers. The full range is 200 screen pixels at any zoom. | Moves the tile | Moves the tile | Moves the tile |
| Shift-drag | 10 times finer | | | |
| Click | Selects the module | Opens the list, toggles, or picks the option | Selects the module | Selects the module |
| Double-click | Resets to the default | Resets to the default | | |
| Mouse wheel | Zooms the canvas | Zooms the canvas | Zooms the canvas | Zooms the canvas |

- Knob drags work in the control's 0 to 1 range, through the parameter's mapping, so a logarithmic cutoff moves by equal intervals.
- Editing a control selects its module, so the inspector follows.
- **Button** ([#75](https://github.com/brylie/LoomDSP/issues/75)). The canvas reports a press, a release, or an arrow. It does not read `mode`, and it does not move the tile. Drag the tile from its header. The editor turns the report into a value ([clock.md](clock.md#button-details)). In toggle mode a press flips the bound parameter, and a release does nothing. A double-click is two presses, not a reset. In momentary mode the parameter is 1 while the pointer or Space or Enter is held, and 0 on release, including when the pointer has left the button, when another mouse button is pressed, or when the window loses focus. Releasing a mouse button other than the left one does not end a hold the left button is still keeping. Space and Enter each keep their own hold. The gate stays high while the pointer or either key is still down. Arrow keys set 0 or 1 in toggle mode and do nothing in momentary mode. A repeated key event does nothing.
- **Keyboard:** Tab steps between tiles until a control has focus. Within a panel, Tab moves to the next control and Shift-Tab to the previous one. Up and Right raise the value by 1% of the range, Down and Left lower it; with Shift, 0.1%. Whole-number parameters step by 1. A closed select list steps to the next choice with Down and Right, and to the one before with Up and Left, in the order its open list shows ([panel widgets](panel-widgets.md#select-list)). Space or Enter toggles, picks the next option, or opens a select list. A focused control that uses Space acts on it and does not toggle Run. A knob, a fader, a number, an XY pad, and an ungrabbed range leave Run unchanged ([Keyboard without a mouse](#keyboard-without-a-mouse), [clock.md](clock.md#controls-live-on-the-transport-module)). Escape clears the focus. A control focused with Tab has a visible ring (NFR-UX-01). The ring goes around the control itself, not its caption, so the value shown there stays clear. A click or drag also focuses the control, so the arrow keys work after it, but shows no ring, as `:focus-visible` works on the web. *Why:* after a mouse gesture the pointer already shows where the user is, and a ring around the whole cell cut through the value text ([#92](https://github.com/brylie/LoomDSP/issues/92)).
- **Hidden focus (Agreed, 2026-11-19).** When a mode hides a focused control, close its editor and move focus to the closest visible control in the tile's focus order. If both are equally close, choose the next control. If no control is available, leave the tile selected. A key that first encounters the hidden control does not edit its replacement.
- While a knob is dragged or focused, its label shows the value with its unit. Fit the value to the same width as the caption, using an ellipsis when needed. The full value remains available in the inspector and exact-value field.
- A mouse wheel zooms. A two-finger trackpad scroll pans, and Cmd or Ctrl with scroll zooms. This gives laptop players both gestures. Scrolling over a control never changes its value.

### Level of detail ([#68](https://github.com/brylie/LoomDSP/issues/68))

**Status:** Implemented. Code: `detail` and `Steps` in `loom-canvas/src/input.rs`, `tile_text.rs`. A tile draws at the three steps of the [visual system](visual-system.md#level-of-detail) ([#945](https://github.com/brylie/LoomDSP/issues/945)), whose edges are zooms worked out from the port label's size on screen against two tokens, 9 px and 7.5 px: 9/11 and 7.5/11 with 11 px labels, compared with no rounding ([How the step is chosen](visual-system.md#level-of-detail)):

| Step | Controls and lights | Text |
|---|---|---|
| Full and Reduced | Full widgets, with labels and values | All text |
| Header and jacks | Not drawn | The title while it is at least 6.5 px on screen, else a bar; no port label or caption, bar or text |

- **A title too small to read leaves a faint bar.** A rounded bar, as wide as the text and half as tall as its letters, sits where the text would be. *Why:* a tile that loses all its text looks empty from far out, but a real panel seen from across a room still shows where things are written ([#92](https://github.com/brylie/LoomDSP/issues/92)). Text that small cannot be read anyway, and drawing it would mean thousands of glyph layouts in a large patch.
- Bars are shapes in the scene's instanced buffer. They are built when the scene changes, never per frame, so they cost almost nothing at any zoom.
- Text, bars, and hover on port labels all take their places from one list (`tile_text.rs`), so a bar always sits exactly where its text would be.
- **Framing keeps labels readable** ([#455](https://github.com/brylie/LoomDSP/issues/455)). Opening a patch fits the whole patch with a 40 px margin, but never zooms out past the first zoom where port labels show (7.5/11, about 68%, the Reduced edge), and never zooms in past the [default zoom](visual-system.md#default-zoom) (9/11, about 82%) ([#945](https://github.com/brylie/LoomDSP/issues/945)). A patch that does not fit at that zoom shows its left edge at the margin, where automatic placement puts its sources, and its top edge too if it is also too tall; the user pans to the rest. *Why:* fitting a large patch made every label a bar, so a new user opened an example and saw no words on its controls. The signal starts on the left, so the left edge is where reading starts. **Explicit framing (Agreed).** F and Home fit every tile in the visible canvas, including when the inspector is open, and never zoom in past the default zoom, as opening a patch does (navigator, 2026-12-02). Labels may turn into bars at this zoom, since it has no lower bound. `--screenshot` without `--zoom` still fits the whole patch, because its images are overviews.

### Redraw ([#68](https://github.com/brylie/LoomDSP/issues/68))

**Status:** Implemented. Code: `ControlGeometry` in `loom-canvas/src/controls.rs`, `loom-app/src/lights.rs`.

- **Control values have their own GPU buffer.** Changing a value rewrites only that buffer, never the tiles, ports, or cables. *Why:* ADR-0010's rule that GPU data for the patch is rebuilt only when the patch changes.
- Lights read the display table about 30 times a second, and at once when the lights on screen change, but only while a module with lights is on screen at a zoom where lights are drawn. A frame is drawn only when a shown brightness, or a meter's place in its range, changes by at least 1/256. Past the end of its range, a meter's bar stops but its text does not, so steps of the same size still count.
- The reads run on their own thread, which sends the UI a message only when a light changes. *Why:* every message wakes the UI and runs an update ([architecture](../dev/architecture.md#live-data-from-the-engine)), so a plain 30 Hz timer message would wake it 30 times a second even when nothing moves. The canvas reports which modules with lights are on screen, so the app watches only those.
- **A pan or zoom does not disturb a light** (Implemented, M2, [#619](https://github.com/brylie/LoomDSP/issues/619)). A light that stays on screen keeps its fade and does not flash again. A light that comes into view is read at once, so it shows its current value without waiting for the next read. A trigger light that comes into view starts dark, and flashes at the next trigger. *Why:* the player moved the view, not the patch, so what a light shows must not change because of it. *Why start dark:* the latch holds any trigger since the light was last read, however long ago. A divider that fires every 8 seconds would flash as the player pans back, as if it had just fired, and mislead a player who uses it to find the bar. Starting dark can lose only a trigger in the instant between the pan and the read, which the player could not have seen.
  - **At most one thread per engine** (Implemented, M2, [#619](https://github.com/brylie/LoomDSP/issues/619)). Code: `lights.rs`, `watcher.rs`, `App::watched_lights` and `App::set_visible_displays` in `subscriptions.rs`, `App::sync_watchers` and `EngineWatchers::light_watch` in `watching.rs`. The light watch holds what its thread needs for its whole life: the engine's `DisplayReader`, the engine's generation, and the shared list of lights. Its key, the hash that `watcher::keep` compares, covers only the generation. Whether any light is shown is whether there is a watch at all: with no light on screen, `App::watched_lights` gives none, `keep` drops the handle, and the thread stops. When a light comes back, a new thread starts. *Why:* a pan or zoom then changes what the thread reads, not which thread runs, so it starts no thread. A watcher lives as long as what it watches ([UI layer](ui-layer.md), section 2, rule 7), as the telemetry monitor does. *Why the list travels with the reader:* `DisplayTable::read` indexes its slots with checked slice indexing (`loom-core/src/display.rs`), so a list built for another engine fails in one of two ways. A slot past the new table panics and ends the thread. A slot inside it passes the owner check when the new engine reused the module's number (numbers start at 1 again in each engine), and its `swap(0)` takes the wrong module's trigger. Keeping the list and the reader in one watch, which a new engine replaces whole, makes both impossible.
  - **The list is a watched value.** A small type in `watcher.rs` holds a value behind `Arc<(Mutex<_>, Condvar)>`: one mutex and one condition variable. Under the mutex it keeps the value and a version number, and nothing else. It outlives any one watcher (hiding every light and showing one again starts a new watcher on the same value), so it has no closed flag of its own. `set` replaces the value only when it differs, then bumps the version and notifies the condition variable. An equal `set` changes nothing, not even the version, so a test can tell from the version alone, with no timing. `get` clones the value out with the version it read. The values compared are finite, because loading a patch clamps or replaces a parameter that is not (`loom-patch/src/flatten.rs`), and every edit passes through `ParamSpec::clamp` in `Controller::set_param` (`loom-core/src/descriptor/param.rs`), so an equal value never looks like a change; the type's doc says so. Every lock uses `unwrap_or_else(PoisonError::into_inner)`, and is held only to clone or to replace the value, never across a read of the display table or a wait. The telemetry monitor's watch list (`Monitor::watch`, `Monitor::watched`) is held by the same type, so there is one copy of this code. The list is kept with the engine's watchers (`EngineWatchers::light_watch` in `watching.rs`), tagged with the engine generation it was made for. A device change builds a new engine but keeps the watchers, so the tag is what tells the list is stale: a new generation (New, Open, or a device change) gets a new, empty list, and no list is ever read with another engine's reader. It has one entry per light on screen: the light (module and widget), its display source, its range, and its readout range. After each update, `App::sync_watchers` sets the list the app built, then calls `keep`. Neither the UI thread nor the light thread is the audio thread.
  - **The thread waits on the value, not on a timer.** It waits on the value's condition variable for up to 33 ms, and only while the version is the one it last read and its own handle is not closed (the thread's own `Flow.closed`). Both are checked under the value's lock. So a `set` made while the thread is reading the table is not lost: the version has moved, and the next wait returns at once. A new watcher starts with no version seen, so its first wait returns at once and it reads the table straight away. `Watcher::start_on` registers the watched value with the handle. Dropping the handle stores `Flow.closed`, then locks the value's mutex, notifies its condition variable, and unlocks, and then notifies `Flow.room`. The closed flag belongs to the handle, so a new watcher on the same value is never stopped by an old one's drop, and the old thread always ends. **Lock order:** the drop takes the value's lock and `Flow.room`'s one after the other, never one inside the other, and the thread never holds the value's lock while it sends (a send takes the ledger's and `Flow.room`'s locks), so no lock-order cycle can form. Each turn of the loop goes: wait, check closed, read the table, compare, and send. A thread whose handle dropped therefore never reads the table again once its wait returns. A light that comes into view is read in the same instant, and a dropped handle ends the thread at once instead of after its interval. The monitor's thread waits the same way, for up to its own interval.
  - **Each light's state is kept by light, not by its place in the list.** The thread keeps each light's last shown step, its fade, and its readout hold in maps keyed by the light, and prunes the maps to the current list at every read. A light that stays on the list keeps all three, so its fade goes on and its readout does not change early. A light new to the list has no last step, so its first reading always counts as a change and is sent at once. A light that leaves the list is forgotten, so it starts again if it comes back. A light whose display source changed while it stayed on the list starts again too. When the canvas reports that a trigger light left the screen (`CanvasEvent::VisibleDisplays`, handled by `App::set_visible_displays`), the app sets the value it keeps for it to dark. It sets a trigger light new to the list dark too. So the light does not draw lit for a frame when it comes back, before its first reading. A reading the thread sent before the light left can still be in the queue, so the app ignores a reading for a trigger light that is not on the current list (`App::take_lights`). A level light takes every reading, and keeps the last value it was sent, the best guess until the next one. Neither is drawn while it is off screen.
  - **A trigger light new to the list starts dark.** Its first read takes the latch, as every read must, and the thread throws that value away: the light shows 0 and has no fade. Its next read, at most 33 ms later, shows only triggers since then. With the wake above, the only trigger lost is one that fired between the pan and that first read.
  - **One reader for trigger cells.** A trigger cell is read with `swap(0)`, and the table has one reader ([lights for one-sample triggers](#lights-for-one-sample-triggers), "Two readers are not supported"). A pan that started a new thread would leave the old one reading until its wait ended, so for a moment two threads would take the same cells, and one of them could swallow a flash. With one thread per engine, no pan starts a second reader. One overlap is left: when every light leaves the screen and one comes back at once, the old thread may still be in its last read while the new one starts. It is rare, short, and costs at most one flash.
  - **`--frames`** reads every light once, with no thread (`run_engine` in `snapshot.rs`). It reads the list the app built with the engine's reader, as one call. That read keeps the latch: a trigger light that fired during the run shows lit, unlike a light new to the list in the window, which starts dark. *Why:* the snapshot shows what the run left, and a trigger is the thing a check after `--frames` looks for.
  - *Tests:* in `lights/tests.rs`, with the time passed in, the per-light state across a list change: a light that stays keeps its fade, a new light's first reading is sent, a trigger light new to the list starts dark, a light that leaves is forgotten, a light whose source changes starts again (`a_light_whose_source_changes_starts_again`), and a late change for a light that left keeps it forgotten (`a_late_change_for_a_light_that_left_keeps_it_forgotten`). In `watcher/tests.rs`, the watched value: `set` with an equal value leaves the version as it was, a changed one bumps it and wakes a waiting thread at once, a `set` made between two waits makes the next wait return at once, and a dropped handle ends the wait at once. In `lights/tests.rs`, `--frames`'s one-shot read shows a trigger that fired during the run as lit. In `watching/tests.rs`, a zoom that changes which lights are visible keeps the same handle key; hiding every light drops the handle, and showing one starts a new one. With the real thread (`app.watching = true`, a waker on a queue): a light brought into view is sent by the same thread, and after Open, New, and a device change the new engine's thread sends the light's value. Hide and show: hide every light, then show one. The old thread has ended, since the shared list's `Arc` strong count falls back to one thread's handles, and the new thread sends a reading. On the UI side (`Ui` harness tests): a trigger light panned away mid-fade is dark when it comes back, before its first reading, and a level light keeps its last value; a reading delivered after its trigger light left the screen is ignored, so the light comes back dark (`a_late_reading_for_a_trigger_light_that_left_is_ignored`).
- Nothing visible changing means no frame.

### Acceptance criteria: module panels

#67, panel declarations:

- [x] Every built-in module declares a panel. A test checks that every widget binds to something its module has, fits inside the panel, and overlaps no other widget it can show with ([A shared place](#a-shared-place)).
- [x] The registry refuses each kind of bad panel listed above, with a message that names the widget.
- [x] Two widgets share a place only when they never show together, and the registry refuses any other overlap (`two_widgets_share_a_place_only_when_never_shown_together`). For every combination of mode values, no two widgets the panel shows overlap, and no tile text is cut (`no_two_shown_widgets_overlap_for_any_mode_values`, `no_built_in_tile_text_is_cut_or_overlaps`). A shared place keeps its row's spacing when the row closes up (`a_shared_place_keeps_the_rows_spacing`).

#69, display values:

- [x] A module's display values reach the `Controller` after the block that wrote them.
- [x] A module added to a reused slot reads 0 until it writes, never the old module's values.
- [x] Display values allocate nothing on the audio thread (`no_alloc` test).
- [x] Output audio is bit-identical with and without display values being read.

#68, controls on tiles:

- [x] Dragging a knob on a tile changes the parameter. The inspector shows the same value, and saving the patch keeps it. (Checked by hand in [#92](https://github.com/brylie/LoomDSP/issues/92).)
- [x] Dragging a control never moves the tile. Dragging the header always does. (Checked by hand in [#92](https://github.com/brylie/LoomDSP/issues/92).)
- [x] Shift-drag is 10 times finer. Double-click resets to the default.
- [x] A logarithmic knob moves by equal ratios: halfway up a 20 Hz to 20 kHz cutoff knob is about 632 Hz.
- [x] Every control is reachable by keyboard: Tab, Shift-Tab, arrows, Space, Escape, with a visible focus ring. The ring shows for Tab focus only, and stays clear of the caption.
- [x] Changing a control value does not rebuild the GPU data for tiles, ports, or cables.
- [x] The MIDI Note gate light is lit while a key is held. The Envelope light follows its level. The tests in `loom-modules/tests/panels.rs` play a note through `subtractive.ron` and read the display values the lights draw, at block sizes 1, 77, and 512.
- [x] At the header-and-jacks step, controls and lights are not drawn, but on the focused tile; at Full and Reduced they are drawn with their text (#945: `a_frame_carries_the_camera_and_the_detail_the_zoom_shows`, `the_focused_tile_paints_in_full_at_every_zoom`).
- [x] A title too small to read is replaced by a bar at the place and width of its text; at the header-and-jacks step no port label or caption is drawn, bar or text (#945: `only_a_small_title_leaves_a_bar`).
- [ ] Manual, on the reference laptop: with `--generate 300 --bench`, the frame rate far out with bars matches the rate without them.
- [x] Lights add no frames while their brightness stays the same: the light watcher sends nothing until a shown level changes, and runs only while lights are on screen.
- [ ] Manual, on the reference laptop: knobs, the toggle, and lights look right at the Full and Reduced steps, and a cut port label shows in full on hover.

The whole app redraws only when something visible changes ([#90](https://github.com/brylie/LoomDSP/issues/90)): see [Audio load and dropouts](#audio-load-and-dropouts-in-the-stats-bar) for the stats bar.

## Level meters and audio load (M1)

**Status:** Implemented ([#9](https://github.com/brylie/LoomDSP/issues/9)). Code: `WidgetKind::Meter`, `loom-modules/src/display.rs`, `loom-app/src/monitor.rs`, `live.rs`, `alerts.rs`. Requirements: FR-LIB-17, FR-VIS-03 (the level meter module, brought forward from M2), FR-PERF-04.

### Meter widget

**Agreed (2026-11-19).** Each meter adds “clipped” to its accessibility description while its own clip light is lit, and drops the word when the player resets that light.

- A fifth M1 widget, 3 × 6 grid units. It binds to one of its module's **outputs** by name. The registry refuses a meter bound to an output the module does not have.
- It shows the output's level from -60 dB (empty) to 0 dB (full), bottom to top: a bar for the RMS level and a thin line for the peak. Both rise at once and fall by the whole range in about a second. The bar is green below -12 dB, amber up to -3 dB, and red above. Its label is below it.
- A meter is a display: pressing or dragging it selects or moves the tile, as with a light.
- **Clip light and peak hold** (Implemented, M2, [#98](https://github.com/brylie/LoomDSP/issues/98)). Code: `crates/loom-app/src/clip.rs`. Above the meter, a clip light turns on when the peak reaches 1.0 and stays on until it is clicked. Below it, a readout shows the highest peak since the last reset, in dB to one decimal, and `--` before any signal. Double-clicking the meter resets both. *Why the light says "would clip":* cables are never clipped (ADR-0007). A peak of 1.0 or more on a cable only clips if it reaches the output, so the hover text says "Would clip at the output". The clip light also has a shape, not only a colour (NFR-UX-03): a hollow ring when off, a filled square when on.
  - **Which meters.** Only a meter bound to an output. A meter on a display value, such as gain reduction, has neither, because it does not show a signal's level. A stereo meter has one light and one readout, using the higher side.
  - **Layout.** Both fit inside the meter's 3 × 6, so the bar is shorter. The readout takes the caption's row, so such a meter has no caption, and the first line of its hover text has its name: the output's label, and on a sub-patch's surface and on the front panel the name it is exposed as (`a_meters_hover_text_has_its_name`). At the Full and Reduced steps both are drawn with the readout's text. At the header-and-jacks step neither is drawn, but on the focused tile.
  - **Click.** The light clears on release, if the pointer did not move. The press also selects the module, as on any display. A drag from the light moves the tile and leaves it lit. A click elsewhere on the meter changes nothing. At the header-and-jacks step neither is drawn, but on the focused tile, so a click or double-click there only selects the module and resets nothing.
  - **Keyboard.** A display takes no focus, so the inspector of a module, a sub-patch, or a slot whose panel has a meter on an output has a **Reset clip** button, which resets both. It resets the meters on that tile only. One meter's clip light and peak hold are reset by keys with [More](#the-panel-pane) in the Panel pane, on the front panel, which has no inspector, and on a sub-patch's. A screen reader resets them with a Click on a meter in the pane, offered while the light is lit or the meter has a peak.
  - **Two meters on one output** (Implemented, M2, [#637](https://github.com/brylie/LoomDSP/issues/637)). Each meter has its own clip light and peak hold. Resetting one clears only that meter. A clip that arrives just before or after the reset still lights the other one, and still raises its readout. *Why:* the player resets the meter they are looking at. A reset there must not hide a clip from the other meter, because catching a short clip is what the light is for. No built-in module has two meters on one output, but a sub-patch's surface can show an inner one ([exposed controls](#exposed-controls-in-a-sub-patch)). The inspector's **Reset clip** button resets every meter on the module. A second meter on an output is one on a sub-patch's surface, which has a Reset clip button of its own in the sub-patch's inspector.
    - **How** (Implemented, #637). Code: `Peaks` in `clip.rs`, `WatchList::peak_resets` in `monitor.rs`, `App::peak_resets` and `App::take_peaks` in `lib.rs`. Probes stay per output, so two meters on one output still share one probe and one stream of readings. The telemetry thread keeps its peak news per meter (module and widget), not per probe. `WatchList::peak_resets` maps each meter on screen to its probe and its own reset count (`ClipHolds::resets`), with no sum. Each reading goes into the news of every meter on its probe. A new count for one meter clears only that meter's news, and the news it sends from then carries that count (`PeakNews::after`). Each piece of news also names the probe it was read from (`PeakNews::probe`). A meter that leaves the list is forgotten, and a meter whose probe changed starts with no news.
    - `Update::peaks` carries each meter's news by meter. `App::take_peaks` drops news whose `after` is not the meter's own count now, because it left before that meter's latest reset. It drops news whose probe is not the meter's probe now, because it left before the probe changed (the meter left the screen and came back, for example), and news for a meter no longer on screen. It gives the rest to that meter's hold alone. So news for the other meter, on its way during the reset, still lights it. One meter on an output works as before. The `--frames` run uses the same `Peaks`.
    - *Tests:* in `clip/tests.rs`, two meters on one probe: a reset of one clears only its news, and the other's news keeps its count. In `clip/app_tests.rs`, two meters on one output, a reset of one while a clip is on its way: the other still lights and its readout rises, and the reset one stays dark. Also in `clip/app_tests.rs`, `a_peak_from_an_old_probe_is_dropped`: a meter leaves the screen and comes back while a clip from its old probe is on its way, and it stays dark.
  - **What counts.** A peak of 1.0 or more, or a peak or RMS that is not a finite number. A value that is not finite lights the light and never changes the readout.
  - **How long it lasts.** The UI thread owns the state, by module and widget. It survives panning away, zooming out, and a device change. It clears when a patch opens and on New, and a reading still on its way from the engine before then is dropped: each watcher's delivery records the generation of the engine it read (`Ledger::for_engine`), and the app takes a delivery only from its current engine (`Ledger::taken`), since a new engine's probe IDs and module IDs can match the old ones. That covers telemetry, lights, and the audio output's and input's watchers. A device change builds a new engine too, so readings in flight then are dropped, while the state survives. It is not saved. While a meter is off screen it has no probe, so a clip then is not caught, nor is one read just before it leaves whose news was still on its way when it came back. *Why:* a probe costs engine work, and a meter nobody sees needs none. *Tests:* in `clip/app_tests.rs`, `a_clip_survives_a_device_change` and `new_and_open_clear_the_clip` (#641).
- *Why levels fall over a second:* a short peak stays visible long enough to see, and the bar does not flicker.

### Level meter module

- **`loom.display.meter`**, category Display. One audio input `in` and one output `out` that passes `in` through, sample for sample. Its parameters are `view` and `window`. Its panel holds a meter and a level history, both bound to `out`, and the history shows only with `view` on Meter and history.
- A stereo output shows both sides ([stereo](stereo.md), rule 22).
- M2 adds a level history view, with `view` and `window` settings in the inspector ([panel widgets, Level history](panel-widgets.md#level-history)), and a **Reset clip** button in the inspector.
- *Why a pass-through output:* probes read outputs, and the module can sit inline in a signal path or hang off an output, without changing the sound.

### How levels reach a meter

- While a meter is on screen at a zoom where it is drawn, the app keeps a `Meter` probe on its output ([telemetry](telemetry.md)). When the meter leaves the screen, the probe is removed at the next commit. *Why:* a probe costs engine work, and a meter nobody sees needs none.
- Telemetry is drained on a background thread every 33 ms, or every 16 ms while a scope, a spectrum, or an XY scope is on screen, not on the UI thread. The thread keeps each probe's peak and RMS levels and sends the UI a message only when a level changes by at least 1 of 256 steps, or when the highest raw peak since the last reset rises by at least 0.1 dB or reaches 1.0. *Why:* as for lights, every message redraws the window, so a silent patch with meters on screen must send none.
- Probes stay view state: not saved, and they never change the sound.

### Audio load and dropouts in the stats bar

- The stats bar always shows the audio load (the latest callback as a share of its time budget, and the highest so far) and the dropout count: callbacks that overran their buffer, plus errors reported by the audio device.
- An overload notice from the device that comes before the stream's first callback is not a dropout. No audio was rendered yet, so none was lost. macOS sends one as a stream starts with a very small buffer (32 frames), while the device switches to it. *Why:* counting it turned the count red each time a performer chose a small buffer, for a glitch that never happened. A count that cries wolf gets ignored. (Found on BlackHole 2ch, 2026-10-24, [#26](https://github.com/brylie/LoomDSP/issues/26).)
- Load is shown normally below 70%, as a warning from 70%, and as an alarm from 90%. Since M2.5 ([#948](https://github.com/brylie/LoomDSP/issues/948)), both tones draw in the error colour and differ by weight, a severity word in the accessible value, and from [#944](https://github.com/brylie/LoomDSP/issues/944) a triangle ([visual system, Status bar](visual-system.md#status-bar)). The colour follows the highest load since the last tick, and the "max" is the highest in the last 10 seconds ([M1 additions](#audio-load-colour)).
- The dropout count is red for 10 seconds after it grows.
- **Redraw.** A thread reads the audio stats four times a second and wakes the UI only when the bar would change: the load or its maximum to the shown 1%, the dropout count, the end of the red time, the telemetry drops, or an output warning starting or ending. The load number changes at most twice a second. *Why:* every message wakes the UI and runs an update, and an update can draw a frame, so a timer that refreshed the bar would draw two frames a second in an idle patch ([#90](https://github.com/brylie/LoomDSP/issues/90)).
- *Why:* a performer needs a warning before a problem is audible (FR-PERF-04), and must notice when one just happened. A count that stayed red forever would soon be ignored.
- **Silenced and clipped output** (Implemented, M2, [#130](https://github.com/brylie/LoomDSP/issues/130), 2026-11-01). The engine counts output samples it turned from NaN or infinity into silence, and samples it clipped, to -1 to 1 or at the safety stage's input limit, in two atomics in `EngineStats` (an atomic add on the audio thread, nothing else). The stats bar shows **Output: bad samples silenced** in the error style, and **Output clipped** in the warning style, each for 10 seconds after the last such sample, like the dropout count. Hover text gives the counts since the engine started. The watcher thread owns the timing and tells the UI when a warning starts or ends, and the warnings clear when the stream or engine changes. Each stream gets a new engine, so a count already there at the watcher's first read is new, and it shows. *Why the watcher:* it wakes the UI only when the bar would change, so a second timer in the UI would end the warning while bad samples continue. *Why:* since #123 a patch that makes NaN just goes quiet, and the player cannot tell why. With the output limiter on, clipping is rare, so the clip message mostly appears with output safety Off, or when a finite sample comes in above the safety stage's input limit, as a runaway feedback loop's does ([ADR-0037](../adr/0037-finite-inputs-hold-at-the-largest-finite-value.md)). *Why that counts:* the clamp at that limit is clipping, and the limiter would otherwise hide it, so the loop would go quiet with no warning.

### Acceptance criteria: level meters and audio load

- [x] The registry refuses a meter bound to an output the module does not have.
- [x] The meter module passes its input through, bit for bit. It has a reference test and a block-size check.
- [x] A meter on screen gets a probe on its output. When it leaves the screen, or the canvas zooms far out, the probe is removed.
- [x] Levels map -60 dB and below to empty and 0 dB to full. They rise at once and fall by the full range in a second. The peak line is never below the RMS bar.
- [x] The telemetry thread sends nothing while the shown levels stay the same.
- [x] Load below 70% is normal, from 70% amber, from 90% red. The dropout count is red for 10 seconds after it grows.
- [x] An overload notice before a stream's first callback is not counted as a dropout (`an_overload_before_the_first_callback_is_not_a_stream_error`). Checked on macOS: BlackHole 2ch at 32 frames shows `dropouts 0`.
- [x] A meter module after the VCA in `subtractive.ron` rises when a note plays and falls after it stops. A meter on the filter's output stays up with no note, because the saw runs all the time and only the VCA is gated. Tested twice: as meter readings in `loom-modules/tests/panels.rs`, and as drawn levels and colour bands in `loom-app/src/live.rs`. (This was a manual check that said "after the filter"; [#92](https://github.com/brylie/LoomDSP/issues/92) found that wording wrong.)
- [x] Two meters on one output keep their own clip light and peak hold: resetting one while a clip is on its way leaves the other lit, with its readout raised, and the reset one dark. The inspector's Reset clip resets both ([#637](https://github.com/brylie/LoomDSP/issues/637)). Covered by `two_meters_on_one_probe_keep_their_own_news` in `clip/tests.rs` and `two_meters_on_one_output_keep_their_own_clips` in `clip/app_tests.rs`.

### Out of scope

- Stereo meters, for M1. ("Add meter" came with "Add scope": see [Add scope and Add meter](#add-scope-and-add-meter).)
- Peak hold numbers and clip indicators, for M1. They are [in M2](#meter-widget).
- Spectrum and scope displays, for M1. See [Scope module](#scope-module) and [Spectrum](panel-widgets.md#spectrum).

## Labels and hover text

**Status:** Implemented, except the manual check below. Code: `loom-app/src/scene.rs` (labels), `loom-canvas/src/hover.rs` (timing and placement), `CanvasModel::paint_hover_text` in `loom-canvas/src/input/paint.rs`, and the inspector in `loom-app/src/inspector.rs` and `inspector/panel/rows.rs`. Builds on [port and parameter text](port-and-parameter-text.md) ([ADR-0016](../adr/0016-ports-and-parameters-carry-their-own-text.md)): every port and parameter has a `label` and a one-sentence `description`. This section says where the label and description appear.

### Goal

A user zooms in on Clock Divide. The knob says "Division". They rest the mouse on it and read "How many clocks make one firing." They never leave the canvas to learn what a control does (product principle 11).

### Where each text shows

| Place | Showed before | Shows now |
|---|---|---|
| Port label on a tile | name | label, grown into empty space on its row, then cut with "…" |
| Caption of a knob, toggle, button, or radio group | parameter name | parameter label, grown into empty space on its line, then cut with "…" |
| Option of a radio group | choice name | choice name, cut with "…" to fit the widget ([#394](https://github.com/brylie/LoomDSP/issues/394)) |
| Caption of a meter | output name | output label |
| Caption of a light | display value name | display value label ([#118](https://github.com/brylie/LoomDSP/issues/118)) |
| Inspector parameter row | name | label |
| Hover text on a port or control | full name, only when the label is cut | label and description, always |
| Hover text on a light or meter | none | label, description, and value ([#118](https://github.com/brylie/LoomDSP/issues/118)) |

**Agreed (2026-11-19).** The hover text of an editable knob, fader, or number adds “Enter to type a value”. Focusing it puts “Arrows change, Enter types a value, Escape leaves” in the status line. Selecting a module with Tab shows “Enter for its controls” when the module has a control to enter. Warnings and errors take precedence over these hints, and the typing hint stays hidden in MIDI learn mode.

- **Names stay out of sight, except in hover text.** The hover text shows the stable name below the description, dimmed, when it differs from the label other than in letter case. So `beats` shows under "Beats per bar", but `cutoff` does not repeat under "Cutoff". *Why:* names are what patch files and `loom modules` use, so a user who edits a RON file can find the port. Everywhere else, the label is the better text.
- **Captions and radio options are cut, never wrapped.** A label that does not fit is cut with "…", and the hover text shows it in full. Radio buttons are 6 units wide, so a short choice name fits. Every built-in choice name fits its [select list](panel-widgets.md#select-list)'s box whole; a test checks this for every module. A longer name from a third-party module is cut and shows in full in the inspector. Widths are estimated per character, with narrow letters counting less. *Why:* the grid layout of tiles does not change with text length, and estimating keeps text layout out of every frame.
- **Labels use empty space before they are cut** ([#455](https://github.com/brylie/LoomDSP/issues/455)). A port label runs inward along its row, which the panel no longer shares, and stops 4 px short of the tile's middle, at the inner edge of the port row's focus ring ([#945](https://github.com/brylie/LoomDSP/issues/945); [visual system, How a jack is drawn](visual-system.md#how-a-jack-is-drawn)). A caption may grow on both sides along its line: up to 3 units before another widget's drawn part (a knob's ring and range arc, a radio's buttons), halfway into a gap it shares with other text less 1.5 units, up to 3 units before a port label, and no further than the port markers' inset. A caption that fits is centred on its widget. One that fits only off centre moves the least it needs toward the free side, and its centre stays over its widget. A shape that reaches 1 unit or less into a line of text does not count, because the line's box is taller than its letters. Labels grow only within the tile's grid size, so tiles never change size with text. A test checks every built-in module: no port label or caption is cut, and no two pieces of text are closer than 1 unit. *Why:* "Resonance" and "Highpass" were cut on the filters although empty space sat beside them. Where no rule finds room, the panel layout changes: SVF's panel is 8 units wide with centred knobs, and MIDI Controller's Smoothing knob sits under Channel.

### Hover text

- **When it shows.** After the pointer rests on a port or a control for 500 ms, every time. It hides as soon as the pointer leaves both the part and its text, a drag starts, or the canvas pans or zooms. *Why the delay:* while wiring, the pointer passes over many ports. Text that flashed up under every one would get in the way. 500 ms is what most desktop apps use.
- **During a drag it does not show.** That covers dragging a cable, a knob, or a tile. *Why:* the knob label already shows the value while it is dragged, and a cable drag needs a clear view of the target ports.
- **Keyboard focus shows it too.** When Tab moves focus to a control, its hover text shows after the same delay, and hides when focus moves on. Right after a Tab press, the focused control's text wins over a port or control under a resting pointer, until the pointer moves. *Why:* the last thing the user did decides what they want to read. *Why:* keyboard users need the same help as mouse users (NFR-UX-01).
- **It stays while the pointer moves onto it, and Escape dismisses it,** by the runtime's rule for panels ([UI layer](ui-layer.md), section 5, rule 11; WCAG 2.2, SC 1.4.13). Both keep text by one function, `loom_ui::hint_keeps`, so the two cannot drift apart. *Why:* text wider than a narrow port, or a long description, must be readable without the text going as the pointer reaches it. On the canvas this means:
  - The pointer keeps the text while it is on the text's box, on its port or control, or on the strip between them, inside the canvas. The box may cover other ports, controls, or a tile's header: the text stays over them, and the hover, its ring, and the cursor stay on the text's port or control. A press on the box goes to the part under it, as on panels, and the wheel there moves the view and hides the text. Text shown for keyboard focus keeps nothing, and a Tab press shows the focused control's text, since the latest input wins.
  - The box is kept where it was last painted. If its port or control has moved since then, the pointer keeps nothing and the text hides.
  - Escape works as rule 11 says, whatever has the focus ([UI layer](ui-layer.md), section 5, rule 11, "Which text Escape hides first", and section 9, rule 9). So on a control focused with Tab, the first Escape hides the text and the second leaves the control, and a cable drag, which shows no text, is cancelled by the first. While a text field has the keys and the canvas shows text for the pointer, Escape hides the text, and the field keeps its edit and the focus.
- **What it shows.** The label on the first line, in normal text colour. A meter or a scope that draws no caption has its name there, and a face the name of its module, so no display has an empty first line (`every_display_has_a_first_line_of_hover_text`). The description below it, in dim text, wrapped. The name last, dimmed, if it differs from the label (see above).
- **Size and place.** Fixed screen size, 12 px text, at most 260 px wide, whatever the zoom. On a canvas narrower than that, the box narrows to fit and the text wraps. It sits above the port or control, or below it when there is no room above, and always inside the canvas. *Why fixed size:* at the header-and-jacks step tile text is not drawn, and at the Reduced step it is small; the hover text is exactly what the user needs there, so it must stay readable.
- **A port's label hovers like the port.** Resting the pointer on a port's label, or on the bar that stands for it, shows the port's hover text. Pressing a label still selects or drags the tile, as before. *Why:* a cut label is what makes the user want the full text, so the label is where they point ([#92](https://github.com/brylie/LoomDSP/issues/92)).
- **At every zoom where the port or control can be hovered.** At the header-and-jacks step labels are not drawn, but hovering a port's row still shows its hover text.
- **Empty panel areas have no hover text.** Lights and meters have hover text since [#118](https://github.com/brylie/LoomDSP/issues/118): see [display values](port-and-parameter-text.md#display-values). They are not focused by Tab, because they are not controls.
- **It replaces the full-label overlay** from [Tile layout](#tile-layout-68): a cut label shows in full as the first line of the hover text.

### Inspector

- Each parameter row shows the label, and the value with its unit as now.
- Hovering the row's label shows the description and the name, as the runtime's hover text (`Element::hover_text`, [UI layer](ui-layer.md), section 5, rule 11), with the same content as the canvas hover text.

### Redraw and GPU data

- Showing or hiding hover text redraws once. While it is shown and nothing else changes, nothing redraws. The 500 ms wait is a single timer, not a frame loop.
- Labels are part of the scene. They change only when the patch changes, so they follow the existing rule: GPU data is rebuilt only when the scene's generation or the style changes.
- The canvas paints its hover text through `loom_ui::paint`, last in its frame, above the tiles (`loom-canvas`'s `input/paint.rs`), like the full-label overlay. It adds nothing to the instanced GPU buffers.

### Acceptance criteria: labels and hover text

- [x] Port labels, control captions, and meter captions show labels. A test builds the scene for Clock Divide and finds the label "Division".
- [x] Inspector rows show labels, and hovering one shows its description, and its name when it differs (`a_row_label_shows_its_hover_text`).
- [x] Resting the pointer on a port or control for 500 ms shows its label, description, and (when it differs) name. Leaving both the part and its text hides it at once.
- [x] Resting on a port's label shows the port's hover text. Resting on empty tile space shows none.
- [x] No hover text shows during a cable, knob, or tile drag.
- [x] A control focused with Tab shows its hover text after the delay, and it goes when the keys leave the canvas, by Ctrl+Tab or a click elsewhere (`focus_text_goes_when_the_keys_leave_the_canvas`).
- [x] Hover text stays inside the canvas for a port at each edge of the window.
- [x] With hover text shown and nothing changing, hover text asks for no frames (`HoverTimer` tests).
- [x] Hover text stays while the pointer moves onto its box or the strip to it, even over another part, and hides when the pointer leaves both; a port of another tile switches to that port's text; a moved target keeps nothing. Its hover, ring, and cursor stay on its own part; a press on the box reaches the part under it; the wheel there hides it; leaving the canvas hides it; a Tab press wins (`moving_onto_hover_text_keeps_it_and_leaving_both_hides_it`, `moving_onto_another_target_switches_to_its_text`, `a_target_that_moved_since_painting_keeps_no_text`, `text_on_a_focused_knob_is_kept_on_the_way_to_it`, `a_press_on_the_box_reaches_the_part_under_it`, `the_wheel_on_the_box_hides_the_text`, `leaving_the_canvas_over_a_jacks_hidden_part_hides_its_text`, `a_tab_press_wins_over_text_the_pointer_keeps`, and the `HoverTimer` tests).
- [x] Escape hides hover text and does nothing else, and it stays hidden until the target changes. On a focused control the second Escape leaves the control, and with no text showing Escape still cancels a cable drag. Escape on text kept over another part shows that part's text neither then nor later. With a text field focused, Escape hides the canvas's pointer text and the field keeps its edit (`escape_hides_hover_text_until_the_target_changes`, `on_a_focused_control_escape_hides_the_text_first`, `in_learn_mode_the_first_escape_hides_the_text`, `escape_on_a_kept_box_shows_nothing_later`, `escape_still_cancels_a_wire_drag`, and in `loom-app`, `escape_hides_canvas_hover_text_while_a_field_has_the_keys`).
- [ ] Manual: with Measure on, the frame rate with hover text shown matches the rate without it. (The stats bar still redraws twice a second, see above.)
- [ ] Manual, on the reference laptop: hover text is readable at the Full and Reduced steps and farther out, and does not get in the way while wiring.

### Out of scope

- Translation (NFR-UX-04). Text is looked up by module ID and name when it comes.
- Labels and descriptions for panel widgets. (Display values have them since [#118](https://github.com/brylie/LoomDSP/issues/118).)
- [Help pages](help-pages.md) (#43), and module descriptions in the module picker.
- Touch: long-press for hover text.
- A shorter delay for the next hover text once one has shown. Consider it if reading a column of ports feels slow in use.

## M1 slice

What M1 builds. The rest of this spec is M2 and M3: exposed controls and most widgets are M2, and the panel editor, front panels, and data widgets are M3.

### Acceptance criteria

- [ ] Module panels on tiles: see [their acceptance criteria](#acceptance-criteria-module-panels) above.
- [x] A scope module fed by a 440 Hz oscillator shows a stable trace (`ScopeTrace::offset`, `trigger_is_stable_across_frames`; the subtractive example's scope, `docs/images/readme-subtractive.png`).
- [x] "Add scope" on a cable places a connected scope module next to it. Undo removes it.
- [ ] Cable opacity never depends on the signal. A test checks that the cable geometry is the same with and without telemetry.
- [x] With no displays on screen and no input, the app does not redraw. An empty patch with `--no-audio --measure-idle --bench-seconds 3` showed `fps=0.0` after startup and an unchanged cumulative frame count from the second line on ([#90](https://github.com/brylie/LoomDSP/issues/90)). A patch with visible transport lights or scopes redraws as those displays change.
- [ ] Zoomed far out, controls and displays are not drawn.
- [ ] Reference laptop, full window: 60 fps with four scopes on screen. Record CPU and GPU in the benchmark doc.

### Out of scope for M1

- The panel editor, designed sub-patch panels, and front panels (M3, FR-PANEL-*). Derived sub-patch panels are M2 ([Exposed controls in a sub-patch](#exposed-controls-in-a-sub-patch)).
- Step grid and curve editing on the tile. They need module data (OQ-17, M3).
- XY pad (M2), themes (M3). Custom skins are ruled out by ADR-0025.
- Restyling built-in panels.
- Docked views at the window edge. Displays are modules.

## M1 additions

**Status:** Agreed. Each subsection names its issue. These close the gaps that building the M1 panels found. Choice names, display value text, lights for one-sample triggers, the clock mark, and signal activity are Implemented.

### Choice names

([#160](https://github.com/brylie/LoomDSP/issues/160).) **Implemented.** Code: `ParamSpec::choices` and `ParamSpec::check_choices` in `loom-core/src/descriptor/param.rs`, `ParamControl` in `loom-app/src/inspector.rs`. A whole-number parameter can name its values.

- `ParamOptions` gets `.choices(&[...])`: one name per value, from `min` to `max` in steps of 1, so `max - min + 1` names. Names are short words in sentence case or numbers with a unit ("Toggle", "Momentary", "24 dB/oct"), at most 16 characters. The registry refuses names on a parameter that is not whole-number, a count that does not match, and an empty name, with an error that names the parameter.
- **An on and off parameter is named Off and On.** Every built-in whole number from 0 to 1 that is a state, not a momentary press, names its values Off and On, and every toggle and button on a tile holds one. *Why:* the inspector shows it as a switch and its help page reads "Off or On", where an unnamed one was a slider of 0 and 1 (module audit A-21, 2026-12-06). A transient one, such as Transport's Reset, is a press and stays a plain number.
- **The inspector** shows a parameter whose names are exactly Off and On as a [switch](visual-system.md#switches), and every other parameter with names as a list, whatever the number of names. It never shows the slider with a bare number. A parameter without names keeps the slider.
- **A choice widget on a tile reads the names from the parameter,** and carries no labels of its own. *Why:* two lists for one parameter can disagree, and a panel and the inspector must show the same words ([panel-widgets](panel-widgets.md#choice-names)).
- **Text for a value** (hover text of a modulated control, the UI snapshot, the status bar) is the name when there is one, otherwise the number and unit.
- The names are stored in the descriptor, not in patches. Reword them freely (ADR-0016).
- The tile does not need them for Button's `mode`, which stays in the inspector.

### Display value text

([#118](https://github.com/brylie/LoomDSP/issues/118).) **Implemented.** Display values get the same text as ports and parameters, in [port and parameter text](port-and-parameter-text.md#display-values).

### Lights for one-sample triggers

([#114](https://github.com/brylie/LoomDSP/issues/114).) **Implemented.** Code: `DisplayKind`, the latch in `loom-core/src/display.rs`, `TriggerFlag` for modules, and `Fade` in `loom-app/src/lights.rs`. A one-sample trigger is almost never the latest value, so a light that reads the latest value stays dark. The fix has two parts, so cables keep their one-sample triggers.

- **A display value has a kind:** `Level` (today) or `Trigger`. A module writes a `Trigger` value as 1.0 if any trigger arrived in the block it just ran, else 0.0. `TriggerFlag` does this: set it in `process` and take it in `displays`. *Why a flag:* in a feedback loop `process` runs once per frame but `displays` once per block, so clearing in `process` would lose triggers.
- **The table latches it.** For a `Trigger` value, the engine stores with `max` instead of replacing: a 1.0 stays until the UI reads it. The UI reads a `Trigger` cell with `swap(0)`. *Why:* many blocks pass between two drawn frames. The latch makes the light show "fired since the last read", which is the truth the player cares about. Nothing waits and nothing allocates (ADR-0013).
- **The light holds on screen.** A read of 1.0 lights the light at full, and it fades to dark over 120 ms of UI time. *Why:* a trigger at 4 per second must be a visible flash, not a one-frame flicker.
- **Redraw.** A fading light asks for frames for 120 ms after the last trigger, then none. An idle patch draws nothing.
- **With reduced motion,** the light holds at full for 250 ms with no fade, and a fire within the hold keeps it lit; a light drawn at its brightness steps every 250 ms ([module faces, Reduced motion](module-faces.md#reduced-motion); `Held` and `Stepped` in `loom-app`).
- **Two readers are not supported.** The table has one reader, the UI. A second consumer (cable activity, scopes) uses its own mechanism ([activity](#signal-activity-on-ports)).
- Clock Divide gets a light on its trigger output, and Phase Trigger's face a lamp that reads its trigger. A test sends one one-sample trigger and sees the light lit.

### Clock mark on transport inputs

([#103](https://github.com/brylie/LoomDSP/issues/103).) **Implemented.** Code: `TransportSignal`, `PortView::follows_transport`, and `ModuleView::clock_mark_centre` in `loom-canvas/src/scene.rs`, the shapes in `loom-canvas/src/gpu.rs`, and `transport_default` in `loom-app/src/scene.rs`.

- An input that has no cable and a default of bar phase, beat phase, or playing shows a **clock mark**, drawn at its label's start, which moves on to make room for it (`canvas.clock_mark.space`): two short hands with no ring, in dim text (`surfaces.text_dim`, 5.18:1 on the tile), since the ring with a hand is the Phase jack's, and no family has a colour (designer, 2026-11-29; the visual system's [open points 11 and 13](visual-system.md#open-points), settled; Implemented with [#944](https://github.com/brylie/LoomDSP/issues/944), 2026-11-30, its sizes `canvas.clock_mark`). It is the same mark for all three; the hover text tells them apart ("Follows the bar phase while nothing is connected").
- It is hidden when a cable is connected, and returns when the cable is removed.
- It shows with its port row, at the Full and Reduced steps, and on the focused tile at every step. It is not drawn at the header-and-jacks step ([#945](https://github.com/brylie/LoomDSP/issues/945)).
- `PortView` gets `follows_transport: Option<TransportSignal>`, set by the app from the descriptor's `PortDefault` and the cable state. The mark is part of the scene's GPU data, which changes only when cables change (ADR-0010).
- It is in the UI snapshot as a port field, so the control channel can find it.
- Settled while building it: the mark is a hand up and a shorter hand to the right (`canvas.clock_mark`). It sits at the label's start, and the label moves `canvas.clock_mark.space` (10 units) right to make room, so a label moves when a cable is connected or removed. The colour is the accent mixed halfway towards the dim text colour, at 80 percent opacity. *Why:* the accents are muted for headers, and at reduced strength alone the mark did not read on the tile. The hover text adds the line after the description. The mark shows whatever the module's mode, for example on the LFO in free mode, because the default is part of the static descriptor (clock.md, Default inputs).

### Audio load colour

([#102](https://github.com/brylie/LoomDSP/issues/102).) This replaces the first and third bullets of [Audio load and dropouts](#audio-load-and-dropouts-in-the-stats-bar).

- `CallbackStats` keeps `peak_since_read_permille`, read and cleared by `take_peak_since_read`: the highest load of any callback since the last read. The stats bar reads and clears it once per tick, and **colours the load by that peak**, not by the latest callback. *Why:* a spike shorter than one tick is the warning of a coming dropout, and the latest sample almost never catches it.
- The number shown is the load of the latest callback, as now.
- **"Max" is the highest load in the last 10 seconds,** not since the app started. It is a ring of tick peaks. *Why:* after one spike, a since-start maximum says 95% for the rest of the night and stops being useful.
- Amber from 70%, red from 90%, as now. The dropout count stays red for 10 seconds after it grows. With M2.5 the two tones take one colour and differ by weight, triangle, and word ([visual system, Status bar](visual-system.md#status-bar)).
- If [#90](https://github.com/brylie/LoomDSP/issues/90) changes how the bar updates, the window is "per tick", not "per 500 ms".
- Test: feed one callback at 95% among thousands at 20% and see the bar turn red for that tick; after 10 seconds of quiet, the max falls.

### Keyboard without a mouse

([#101](https://github.com/brylie/LoomDSP/issues/101).) Closes the gap that nothing selects a module by key. Keys have four owners, tried in this order, and the first one that has a use for the key takes it:

1. **A text field or text box with focus.** The owners below get no key press, wherever the pointer is, whether or not the field uses the key ([Keys in a text field](panel-widgets.md)). *Why:* a space in an author's name must not stop the music, and a person typing should never change the patch behind the field. Escape leaves the field, and the other owners then have the keys again. Where a view has several text fields, Tab and Shift-Tab move between them in reading order and wrap at the ends: Authors and Tags in the patch form, and search and Author in the patch browser. Focus never leaves the view, so it cannot land behind an overlay. In any other field, Tab closes the field and moves the canvas's focus.
2. **A focused panel control** (knob, toggle, segmented control, radio, select list, button).
3. **The canvas** (selection, movement, clipboard, undo).
4. **Global keys** (Space for Run).

The table below applies when no text field has focus.

| Key | Panel control focused | Module selected | Nothing selected |
|---|---|---|---|
| Tab, Shift-Tab | Next or previous control of the module; after the last, the next module | Next or previous module in reading order | Selects the first or last module |
| Enter | Acts on the control (toggle, press). On a one-number control, opens the field for [typing a value](panel-widgets.md#typing-a-value). In MIDI learn mode, arms it | Focuses the module's first control | Nothing |
| Space | Acts on a toggle, radio buttons, a segmented control, a select list, or a button, and on a part inside a range. Other focused controls leave Run unchanged | Toggles Run | Toggles Run |
| Arrow keys | Change the value ([Interaction](#interaction-68)) | Move the selected modules one grid unit; Shift moves 10 | Nothing |
| Escape | Clears control focus | Clears the selection | Nothing (after the other uses of Escape: a drag, then pinned lines) |
| A | Opens the [module browser](module-browser.md#opening-the-browser) | Opens the module browser | Opens the module browser |
| C | Opens the selected tile's [cable picker](canvas-accessibility.md#patching-by-keyboard-agreed-524) | Opens the selected tile's cable picker | Nothing |

- **Tile reading order (Agreed).** Start a row at the topmost remaining tile. Include tiles whose tops lie within three canvas grid steps (36 world units) of that top, then visit the row from left to right, breaking ties by top and module ID. Repeat for the remaining rows. This keeps small offsets in a row from sending Tab back across the canvas. Shift-Tab follows the exact reverse. The module browser has a single column and its rows follow the displayed list order.
- Tab selects the module, so the inspector and the highlight follow. Focus on a control also selects its module.
- `focus_keys` consumes Space on a focused knob so an accidental press during an edit cannot stop the Transport. Enter still opens the typed-value field.
- Moving by keys is one undo step per key press group: repeats while the key is held, and presses within 500 ms of the release, join one step.
- Test: select a module, focus a knob, change its value, and leave, by keys alone.

### Signal activity on ports

**Implemented** ([#63](https://github.com/brylie/LoomDSP/issues/63); the ring with M2.5, [ADR-0052](../adr/0052-signal-colour-and-shape.md), [#943](https://github.com/brylie/LoomDSP/issues/943), 2026-11-30). Filled and hollow mean patched and unpatched, so *carrying* shows as a ring around the jack in `light_on` green (8.34:1 on the tile) and *silent* as no ring. An unpatched input shows no ring, and its hover text names its normal (Brylie's decision, 2026-11-28; visual-system.md, Signal colours and shapes, rule 9). `take_activity` in `loom-app/src/monitor.rs` measures the state, the canvas draws the ring from its overlay buffer, and the UI snapshot shows `carrying` on each port. Cables stay still ([Cables do not animate](#cables-do-not-animate)).

- **The ring.** A circle in `light_on`, `canvas.ring.width` (1.5) wide, `canvas.ring.gap` (2) outside the jack where the gap is smallest, so its size follows the jack's shape ([How a jack is drawn](visual-system.md#how-a-jack-is-drawn)).
- **Patched is the scene's, carrying is the overlay's.** Whether a port is patched comes from its cables, so it is part of the scene and changes only with them. The ring is drawn from the overlay buffer, so a ring that comes or goes never rebuilds tiles, ports, or cables (ADR-0010). A state change draws one frame. No change, no frames.
- **An input shows the output that feeds it,** and only while a cable feeds it. An unpatched input has no output to read, so it never has a ring, whatever its normal does.
- **Carrying** means the output's largest absolute value in the last tick was above 0.0001 (−80 dB). *Why:* DC offsets and constants count as signal, since a Constant of 0.5 is a live control. Exactly 0 and noise below −80 dB are silent.
- **Where it is measured.** With the activity display on (Preferences, default on), `Live::sync` keeps a `Meter` probe on every output that has a cable ([telemetry](telemetry.md#in-the-desktop-app)). The telemetry thread already keeps the peak since the last drain. No new engine path is needed. One-sample triggers count, because the peak covers every frame of every block. When the display is off, no probes are added. *Why reuse meters:* the cost is already measured, and the code is built and waiting (`Live`).
- **Rate.** The UI reads the peaks 5 times a second. A port becomes *carrying* at once, and *silent* after 2 reads (400 ms) with nothing. *Why:* gates and slow envelopes would flicker otherwise.
- **A `--frames` run follows the same rule.** It feeds the telemetry thread's reducer (`monitor::Watcher`) with the time its frames set, and reads it every 16 ms of audio (768 frames at 48 kHz), as the thread does with a scope on screen. A peak read counts once 200 ms have passed since the last one, so the run's peak reads are 13 reads, 208 ms, apart. The last read that holds the signal comes less than 16 ms after it stops, and the port goes silent at the second peak read after that: more than 208 and at most 432 ms after its signal stopped. So a port whose signal stopped less than 208 ms before the end of the run shows *carrying*, and one that stopped more than 432 ms before shows *silent*. Its traces come from the same reducer; its meters show the last 100 ms of the run ([#424](https://github.com/brylie/LoomDSP/issues/424), `the_headless_run_shows_what_the_live_path_shows`).
- **At which steps the ring is drawn:** with the port rows, at the Full and Reduced steps and on the focused tile at every step ([#945](https://github.com/brylie/LoomDSP/issues/945)); it drops at the header-and-jacks step, the first mark a jack loses (designer, 2026-11-29; [visual system, Jacks](visual-system.md#jacks)).
- Cables do not change brightness. Hover focus rules are unchanged.

### Drawing the scope trace

([#62](https://github.com/brylie/LoomDSP/issues/62).) **Implemented.** Code: `WidgetKind::Scope`, `loom-canvas/src/trace.rs` (`ScopeTraces`, the `vs_trace` and `fs_trace` shaders), `ScopeTrace::canvas_trace` in `loom-app/src/live.rs`, and the telemetry thread in `loom-app/src/monitor.rs`, which builds the traces and wakes the UI only when a drawn line moves by more than half a pixel. Building it settled one reading: the scope widget fills the panel area below the scope module's controls, and its frame is drawn with the controls, not the tile, so it also costs nothing per frame. The rules marked #730 and #637 are Implemented.

- **With reduced motion,** the trace is a still snapshot, refreshed at most once a second and labelled "1 s ago" in a row under it ([module faces, Reduced motion](module-faces.md#reduced-motion)).
- **Where.** The scope widget fills the panel area of the scope tile. Its frame is drawn with the tile; the trace is a line strip clipped to the frame.
- **Data.** Each frame the app copies the points that fit the module's `window` into one small vertex buffer (at most 1024 points: more are skipped by stride, keeping the min and max of each group, and the first and last samples). It uploads that buffer and nothing else. Tiles, ports, and cables are not rebuilt (ADR-0010).
  - **The line reaches past both edges** (Implemented, #730). A triggered trace takes `window + 2` samples from the sample before the trigger (`find_trigger` looks for a start that leaves `window + 2`), so after the shift by `offset` its first point sits at or left of x = 0 and its last at or right of x = 1, and the frame clips both. A free-running trace has no shift, so `window + 1` samples span 0 to 1 exactly. *Why:* with `window + 1` samples a triggered trace stops short of the right edge by `offset`, up to one sample. That end slides on every read, which is a visible jitter at the right edge, and in the architecture review's model it woke the UI on 30% of reads at zoom 2. A long window reduced to groups keeps its first and last samples as well as each group's lowest and highest, with room left for them within the 1024 points, so the reduced line reaches past both edges too. *Why:* a group's lowest and highest can both lie inside the frame, as in a constant last group, and the line would then stop short of the edge. A NaN at either end adds no point, so the first or last sample with a value is kept instead.
- **Steady wave.** `ScopeTrace::offset` shifts the trace by the fraction of a sample between the trigger and the first point, so a periodic wave does not shimmer.
- **Invalid scope window (Agreed, 2026-11-19).** On Scope and XY Scope, a nonempty window with no drawable sample or pair shows a small cross in the centre and both its hover text and accessibility description say “Not a number”. A NaN on either axis makes a pair undrawable. Infinities still pin to the edge. The cross clears as soon as the window includes a drawable value, including zero. An empty window has no cross.

- **Values that are not finite** (Implemented, [#637](https://github.com/brylie/LoomDSP/issues/637)). A NaN sample is skipped. It draws no point, and the line joins the finite samples on each side of it. A window with only NaN draws no line. An infinite sample is pinned to the edge of the frame, as any value past the range is. The Reduced step's level ignores a NaN and shows infinity at full. *Why skip a NaN:* it has no value, so it has no place in the frame, and a point drawn at the centre would look like a real 0 and mislead the player. *Why pin infinity:* it has a sign, and it is the far end of a value that is already past the range. A runaway feedback loop then stays pinned at the edge, instead of vanishing once it reaches infinity. The XY scope does the same with both ([panel widgets, XY scope](panel-widgets.md#xy-scope)). The vertical range follows the peak, so an infinity in the window pushes it to its largest step (±10), and the finite signal looks small until the sample leaves. That is a visible sign that something is wrong. With Auto on, an infinity leaves no level to trigger at, so the trace runs free until it leaves the history. A fixed level still triggers when the infinity lies on the side the edge rises toward (above the level for a rising edge, below it for a falling one). An infinity on the side the edge starts from leaves the level with no arm point, so the trace runs free then too. Cables are never cleaned (ADR-0007), so a feedback patch can put either on a scope's input. A meter on the same output shows both with its clip light ([meter widget](#meter-widget)), and the stats bar warns when one reaches the output. A scope with no points, at the Reduced step or with a window of only NaN, has no accessibility description, as today before its first trace.
  - **How** (Implemented, #637). Every point the canvas gets has a finite x and a finite y. `ScopeTrace::canvas_trace` leaves a NaN out of the full trace. When a long window is reduced to groups, each group picks its lowest and highest sample among those that are not NaN, and a group with none adds no point. Each point keeps its own x, so the line joins the samples on each side of a gap. An infinite sample goes through the clamp to the frame's edge. The trigger search, the range, and the Reduced step's level already ignore a NaN: a comparison with NaN is false, so no crossing is found next to one, and `f32::max` and `f32::min` keep the other value. A trigger whose sub-sample fraction is not finite (an infinity next to the crossing) counts as no trigger: the trace runs free, with an offset of 0, so no point gets a NaN x. With Auto on, an infinite sample in the last second of history leaves no level to trigger at (the halfway level is infinite, or NaN with both signs), so the trace runs free until that sample has left the history. With a fixed level, the arm point is the level less a share of the distance to the lowest sample (`find_trigger` in `live.rs`, sign-adjusted for a falling edge). An infinity on the side the edge starts from makes that distance infinite, so the arm point is infinitely far from the level, nothing arms, and the trace runs free. An infinity on the other side leaves the arm point finite, and the level triggers.
  - The wake check below expects finite points, and says so with a `debug_assert`, so a trace that breaks this fails in tests rather than waking the UI on every read.
  - *Tests:* in `live/tests.rs`, a window with a NaN in it gives only finite points, in the full trace and in a reduced one, and a group made only of NaN adds no point. A reduced triggered step, whose first group's lowest and highest and whose constant last group all lie inside the frame, still has its first point at or left of x = 0 and its last at or right of x = 1, within 1024 points, and with a NaN at either end keeps the next sample with a value (`a_reduced_trace_reaches_both_edges`). An infinity is drawn at the edge, and the level is full. A window of only NaN draws no line. A fixed level with an infinity just before the crossing gives only finite points. A fixed level with an infinity on the far side still triggers.
- **Follows the camera.** The trace is in tile space, so pan and zoom only change the camera uniform.
- **Colour** (designer, 2026-12-03; approved by Brylie, 2026-12-03). The line takes the colour of the signal it shows. On a module that passes its one input on to its one output, as Scope does, that is the type of the output cabled into it, so the line matches its cable. With nothing cabled in, and on any other module, it is the type of the output the widget is bound to. At the Reduced step the flat line runs from `light_off` to that colour as the level rises. *Why:* a line that is the signal says which signal, and green belongs to lamps ([visual system](visual-system.md#signal-colours-and-shapes), rule 10). Tests: `a_cable_and_a_scope_show_the_signal_of_the_output` in `loom-app`, `a_scope_takes_the_colour_of_the_signal_it_shows` in `loom-canvas`.
- **Level of detail.** Drawn in full at the Full step. At the Reduced step a flat line at the frame's centre, brightness following the level. Not drawn at the header-and-jacks step, but on the focused tile, which draws in full.
- **Redraw.** The scope draws a frame only when it is on screen, big enough to read, and its drawn trace moved by more than the player can see, at the tile's size and zoom. A silent or still signal draws none, and so does a steady smooth wave (Implemented, [#730](https://github.com/brylie/LoomDSP/issues/730)). A wave with corners sharper than a sample, such as a saw's jump, may still draw on some reads, because the corner falls at a new place between samples each time. When it is drawn at about a pixel per sample or more, that move is a real change on screen. A NaN alone is never a change (Implemented, [#637](https://github.com/brylie/LoomDSP/issues/637)). A steady signal with a NaN in it draws once, then stops. The gap it leaves wakes the scope again only when the joined line visibly cuts a corner, which needs a window with fewer samples than pixels. An idle patch or an off-screen scope does not redraw. *Why:* every frame costs battery on stage, and a change nobody can see is not worth one (NFR-PERF-04).
  - **The drawn size** (Implemented, #730). Code: `ScopeWant` and `App::publish_watch`. The UI tells the telemetry thread each scope's size as drawn, in physical pixels: the widget's bounds on its tile (`ModuleView::widget_bounds`), times the camera's zoom, times the window's scale factor. Each side is rounded to a whole pixel, and is at least 1. It travels in the scope's `ScopeWant`, so a zoom step changes the watch list in place and restarts no thread. Rounding keeps a small zoom step from rewriting the list when no side changed by a pixel. The app works it out again after any change that moves the scope's bounds: a camera change (`CanvasEvent::Camera`, whose arm then calls `publish_watch`), a change of the window's scale, a tile resize (`CanvasEvent::Resize` calls `App::refresh`, which rebuilds the scene and then reaches `publish_watch` through `refresh_values`, so a resize republishes the drawn size), and a scene change that moves the widget, such as a control shown or hidden above it. The drawn size reads the window's scale from each update's context (`cx.window().scale`), and the app republishes the watch list when it differs from the scale last used. A scale change arrives as a message, so an update runs. The app keeps the scale it last used (`App::window_scale`). The zoom is the camera the canvas last reported for the level shown (`CanvasEvent::Camera`, which the canvas also sends when it frames a level). With no drawn size known yet, before that first camera, a trace is sent on any change.
  - **Two scopes on one probe** (Implemented, #730) share one `ScopeWant`, because the watch list keys scopes by probe. Their drawn size is the larger of the two, each side on its own, so neither lags by more than half a pixel. A scope on a sub-patch's surface and the inner one make this case.
  - **What counts as moved** (Implemented, #730). Code: `scope_moved` and `line_check` in `monitor.rs`, called from `Watcher::take`. With full traces, the thread places both traces, the one the UI has and the new one, in pixels at that size: x from 0 to 1 across the width, y from -1 to 1 up the height. The new trace is sent when one is empty and the other is not, or when a point of either trace with x from 0 to 1 lies more than half a pixel from the other trace's whole line, points outside the frame included. The check runs both ways. Points outside the frame are not tested themselves, because the frame clips them, but they still shape the line a point inside is measured against. Where a trace's line crosses the frame's left or right edge (x = 0 or x = 1), the point on that edge, found by linear interpolation along the segment that spans it, is tested too, like a point inside. *Why:* a segment from a point inside to a point outside is drawn up to the edge, so when only the outside point moves, the end of the line at the edge moves while no point inside does. At the Reduced step a trace is only its level, already in 256 steps, and any change of step counts.
  - **The level in the UI snapshot** (Implemented, #730). While the full trace is drawn, only the points are compared, so a level change alone sends nothing. The snapshot's `TraceShown.level` then keeps the level last sent. It is exact again at the Reduced step, where the level is all that is drawn.
  - **Level history and spectrum** ([#810](https://github.com/brylie/LoomDSP/issues/810)). The thread compares the heights at their fixed columns, in physical pixels inside the frame. A line appearing or disappearing, a change in the columns present, or a column moving more than half a pixel sends the trace. The lighter peak or hold line counts while the zoom draws it.
  - **XY scope** ([#810](https://github.com/brylie/LoomDSP/issues/810)). On the square inside the frame, compare the points in both traces against the other trace's segments. A point more than half a physical pixel away sends the trace. At the Reduced step the dot is a segment of zero length. The check uses the shape and ignores where in the window a sample fell, including differences in the age shading along a still line. A search that reaches its work limit sends the trace.
  - These three displays use the same scale and zoom as the Scope. Until the size is known, changes to visible points count. When widgets share a probe their comparison uses the larger drawn size on each axis.
  - See [Why a triggered scope holds still](../learn/triggered-scope.md) for the crossing, sample offset, and the points just outside the frame.
  - *Why the distance to the line, and not point by point:* the shift that keeps a wave still (Steady wave) samples it at a new phase on each read, so its points slide along the same curve. In a model of `subtractive.ron`'s scope (a smooth 261.63 Hz wave in a 5 ms window at 48 kHz, drawn at 216 × 120 pixels, the scope's 9 × 5 at zoom 1 on a 2× screen), points compared one by one moved by up to 1.7 pixels between reads, while the line moved by less than 0.01 pixels. *Why not the height at fixed columns:* a steep edge that shifts by a fraction of a pixel then reads as a jump of many pixels. The distance to the line is small for both. *The limit:* the line between two samples is straight, so a corner sharper than a sample moves by up to a sample as the phase changes. Drawn at about a pixel per sample or more, that is a real change on screen, and the scope can still wake on some reads. In the same model with a saw that jumps in one sample, the line moved by up to 0.86 pixels.
  - *A NaN* (Implemented, #730, #637) leaves a gap that the line joins (Values that are not finite). That wakes the UI only if the joined line passes more than half a pixel from the left-out sample, which needs a window with fewer samples than pixels. A NaN is never a change merely because it never equals itself.
  - **Bounded cost** (Implemented, #730). Both traces run left to right in x. For each point, the check keeps a window on the other line: the segments whose x lies within half a pixel of the point's, which moves forward as the points do. Inside the window it tries the segment under the point first, then its neighbours outward, since on a line that held still the nearest segment is usually there. The whole check is close to linear in the number of points (at most 1024 per trace, and the two edge crossings, which add nothing to the worst case: a crossing needs a point past that edge, and such a point is not tested). The segments tried for one point are capped at 64, the window included, and a point that reaches the cap counts as moved. The check stops at the first point that moved. *Why a cap:* a trace bunched into a column of pixels (a tiny drawn size, a vertical edge) would otherwise try every segment for every point. The cap costs at worst one redraw that was not needed, never a stall of the telemetry thread, which also carries the meters and the clip news. The worst case, 1024 points at a drawn size of 1 × 1, is 1024 × 64 segment tests. *Why 64:* full traces start at the Full step's edge, 9/11 of 100% (`DEFAULT_ZOOM` in `loom-canvas/src/input.rs`), where a scope 9 grid units wide (135 units) draws its trace about 107 pixels wide on a 1× screen. A window longer than about 21 ms is reduced to about 1,022 points, so about 10 points a pixel, and the half-pixel window holds 10 to 12 segments. A cap of 8 would be reached at every point and bring the redraws of [#730](https://github.com/brylie/LoomDSP/issues/730) back for long windows. 64 leaves room above that.
  - *Tests:* in `monitor/tests.rs`, a steady sine with a period of 183.47 samples, drawn at 432 × 240 (zoom 2 on a 2× screen), sends its trace once, then nothing over 200 reads; it fails with `window + 1` samples. A wave that moves by more than half a pixel sends, and one that moves by less does not. A steep edge that holds still does not send. When only a point past the frame's edge moves, the end of the line at the edge moving by about a pixel sends, at either edge and both ways, and by a quarter pixel does not (`where_the_line_crosses_an_edge_is_tested`). A reduced trace that gains or loses one point with no visible change does not send. A level step sends at the Reduced step. The same move sends at a larger drawn size where it did not at the smaller. A steady signal with one NaN sends once, then stops, and what it sent has only finite points. With no drawn size, any change sends. 1024 points at a drawn size of 1 × 1 finish within the cap. A triggered 0.5 s window of a sine whose period is not a whole number of samples, with several cycles in the window, drawn at 87 × 48 pixels (smaller than the smallest full-trace size on a 1× screen, about 107 × 58), sends once, then nothing over 200 reads, which also shows the cap is never reached by a still trace. (A 1 s window would run free: the history keeps exactly one second, and a trigger needs `window + 2` samples after it.) A zoom step, a change of the window's scale, and a tile resize each republish the watch list with the new size and keep the same monitor thread.
- **Size.** The widget takes the space the panel gives it, and grows with a resized tile ([resizable tiles](#resizable-tiles)).
- Acceptance: four live scopes on screen keep 60 fps on the reference laptop (NFR-PERF-04, ADR-0010 gate 2).

### Resizable tiles

([#61](https://github.com/brylie/LoomDSP/issues/61).)

**Status:** Implemented, with the far-edge rule for several trace displays, in both directions, and the rule that a meter moved by a display's edge does not also grow that way ([#637](https://github.com/brylie/LoomDSP/issues/637)). No module in the registry changed with these two rules, but `test.panel` did.

- **A tile with a designed panel has no handle:** its size is the panel's.
- **The handle.** A small grip at the bottom-right corner of a tile that has a **growable** widget (a scope, a meter, a level history, a spectrum, an XY scope, later a curve). Other tiles have no handle. Dragging it changes the tile's size and snaps to the grid. The cursor shows a resize cursor over it.
- **Minimum and maximum.** The minimum is the size of the panel as its parameter values show it (the tile cannot be smaller than its layout). The maximum is 64 by 64 grid units.
- **What grows.** Only growable widgets. They take all extra width and height. Other widgets keep their size and position, top left, except that a widget below a trace display (a scope, a level history, a spectrum, an XY scope) moves down with that display's bottom edge, and a widget to its right moves right with the display's right edge. *Why:* the display sits at the top of its panel, so the controls under it would otherwise be covered, and a tall display is the reason to resize one. The rule for several trace displays on one panel (Implemented, #637) is the same in both directions. Every shown trace display whose bottom edge is level with the lowest one takes the extra height, and every widget at or below that edge moves down. Every shown trace display whose right edge is level with the furthest right one takes the extra width, and every widget at or past that edge moves right. The other displays keep their declared size in that direction. So displays stacked in a column all grow wider together, displays side by side with level bottoms all grow taller together, and of two displays side by side the left one keeps its width. No display ever grows over another or over a widget. *Why one rule for both directions:* it is easy to predict, and it needs no tie-break, so the result never depends on the order widgets were declared. *Why not stop a display at its neighbour,* as a meter stops (the direction [#639](https://github.com/brylie/LoomDSP/issues/639) suggested): the left one of two displays side by side, or a display with a control beside it, would then never widen. The far-edge rule shifts whole halves of the panel, so nothing can overlap by construction. *The cost:* on a wide tile, a row of controls below a narrower display splits at that display's right edge: the controls past it move right and the others stay. The height rule already splits a column of controls the same way. A panel with one trace display, as every module in the registry has, lays out as it did before this rule. In `test.panel`, the far right edge is 27 (the level history and the spectrum) and the lowest edge 18 (the XY scope), so only the history and the spectrum widen, and only the XY scope grows taller. The scope at (0, 8) keeps its width, which is the fix #639 asked for: before this rule it grew over the select, the fader, and the spectrum. The XY scope at (18, 12) keeps its width too, so its square frame cannot grow. `test.panel` keeps its layout and has this look. The XY scope's frame stays square in whatever room it gets. A meter does not grow over a widget. A widget below it, in the meter's columns, stops it growing taller. A widget to its right, in the meter's rows, stops it growing wider. With nothing below it to stop it growing taller, a widget past its lower right corner also stops it growing wider, so it grows taller only. A hidden widget counts, so a meter does not jump when a setting shows or hides one. The exception is a hidden widget past the panel's closed-up width, which no longer takes any room. *Why:* a panel can place a meter above a control, as Dynamics does, and a covered control cannot be read or reached.
  - **How the rule is built** (Implemented, #637). Code: `ModuleView::widget_bounds` in `loom-canvas/src/scene.rs`. `display_edges` finds two far edges among the shown trace displays, in grid units as declared: the lowest bottom edge (`y` plus height) and the furthest right edge (`x` plus width). There is no single chosen display and no tie-break: every shown trace display whose bottom edge equals the lowest takes the extra height, and every one whose right edge equals the furthest right takes the extra width. `display_push` returns a shift in both directions: right by the extra width when the widget's left edge is at or past the far right edge, whatever its rows, and down by the extra height when its top edge is at or below the lowest bottom edge, whatever its columns. A hidden trace display does not count for either edge. *Why no overlap is possible:* each shift moves a whole half of the panel by the same amount, so the widgets in that half keep their places among themselves. A display on a far edge grows only into the band that shift just emptied, and a display that grows both ways grows into the corner that both shifts emptied. Nothing else grows into those bands except a meter, which the next rule keeps out.
  - **A meter that moves with a display does not also grow that way** (Implemented, #637). A meter moved right keeps its declared width, and a meter moved down keeps its declared height. *Why:* the room it moved into is the room it would have grown into. Growing as well would run it past the tile's edge by the extra size. The height half also fixes the rule before it, where a meter below a trace display, with nothing below it, moved down and grew taller too. No built-in panel has a meter below or to the right of a trace display, so none changed.
  - *Tests:* in `loom-canvas/src/scene/tests.rs`, beside `stacked_displays_never_cover_each_other`: two trace displays side by side on a wide tile do not overlap, the right one grows wider, and the left one keeps its width. Two stacked displays of equal width both grow wider, and only the lower grows taller. Two displays side by side with level bottoms both grow taller. A widget past the far right edge moves right, including one that shares only some of a display's rows. A row of controls below a narrower display splits at its right edge, with no overlap. A meter moved right or down keeps that size and stays inside the tile. On a panel with displays both stacked and side by side, no two widgets overlap after a resize, and none leaves the tile. The move-right tests use a panel built in the test, since no panel in the registry has a widget past a trace display's right edge. In `loom-app/src/scene/tests.rs`, which can see the registry: every module in the registry, widened, made taller, or both, lays out where the rule before this change put it (none has two trace displays, or a widget to the right of one), and `test.panel` widened has the level history and the spectrum wider, the scope and the XY scope at their declared width, only the XY scope taller, and no two widgets overlapping. In `loom-app/src/scene/app_tests.rs`, on a panel built in the test and widened, a control moved right has accessibility node bounds that match `ui.control_bounds`, and Tab visits the same controls in the same order as before the resize.
- **Ports.** Inputs stay on the left edge and outputs on the right, spread evenly over the new height, in port order. Cable ends, hit-testing, and hover follow the new size.
- **Saved.** The patch file gets an optional `size: (w, h)` next to the position, in grid units. A tile without one has its declared size. Files without the field load unchanged (ADR-0008).
- **Undo.** One resize drag is one undo step. The size is part of the clipboard: paste keeps it.
- **Cost.** A resize changes the scene once, when the drag ends, and shows a live outline while dragging. Nothing is rebuilt per frame (ADR-0010).
- **Keyboard.** With a growable tile selected, Alt-arrow keys resize by one grid unit. Shift-arrow still moves the tile by 10 ([Keyboard without a mouse](#keyboard-without-a-mouse)). *Why:* NFR-UX-01. A separate modifier means the two rules never both apply to one key.

### Acceptance criteria: M1 additions

- [x] Tab and Shift-Tab move between the fields of the patch form and of the patch browser, wrap at the ends, and stay inside the overlay (`tab_moves_between_the_fields_of_one_view`).
- [x] With a text box in focus, Space, A, F, Tab, Backspace, Enter, Left, and Cmd+V reach no canvas action, with the pointer over the box or over the canvas (`keys_stay_out_of_the_canvas_while_typing`). After Escape, Space toggles Run again (`escape_from_a_text_box_gives_keys_back_to_the_canvas`).
- [x] Choice names: the registry refuses a wrong count, an empty name, and names on a continuous parameter. The inspector shows "Toggle" and "Momentary" for Button's `mode` and a slider for a parameter without names. No module hard-codes names in its panel.
- [x] A one-sample trigger into a Clock Divide output light lights it, and it fades in 120 ms. No frames are drawn after the fade. (Phase Trigger's trigger lights its face's lamp the same way since #947.)
- [x] A transport-following input shows the clock mark with no cable, loses it when a cable is connected, and has it back when the cable is removed.
- [x] A 95% callback spike turns the load amber or red for its tick. After 10 seconds the max falls. Covered by callback and watcher tests.
- [x] By keys alone: Tab to a module, Enter into its panel, change a knob, Escape out twice. Space on a focused toggle acts on the toggle, not on Run. Arrow keys move the selected module by one grid unit.
- [x] An output with a cable shows *carrying* within 200 ms of a signal above −80 dB, and *silent* 400 ms after it stops. A one-sample trigger lights it. Cable geometry is the same with and without activity. Covered by activity and overlay tests; the state also appears in the UI snapshot.
- [x] The scope draws its trace in the tile, holds still for a periodic wave, and four scopes keep 60 fps. Checked on a development Mac (not the reference laptop): four live scopes draw at 71.8 fps with `--measure`, with one initial scene upload and five trace uploads during the five-second run. Recording CPU and GPU on the reference laptop is left for the benchmark doc.
- [x] A growable tile resizes to the grid within its limits. Ports and cable ends follow. The size is saved and loads. Old patches load. One drag is one undo step. Covered by canvas geometry, patch, and headless UI tests.
- [x] A NaN on a scope's input draws no point: the trace has only finite points, and an infinity is drawn at the frame's edge. A steady signal with one NaN in it draws once, then stops ([#637](https://github.com/brylie/LoomDSP/issues/637)). Covered by `a_nan_in_the_window_draws_no_point` and `an_infinity_is_drawn_at_the_edge` in `live/tests.rs`, `a_steady_signal_with_one_nan_sends_once` in `monitor/tests.rs`, and `a_scope_describes_only_finite_numbers` in `live/app_tests.rs`.
- [x] A steady smooth wave on a scope draws its trace once, then no more frames while it stays still. A wave that moves by more than can be seen draws ([#730](https://github.com/brylie/LoomDSP/issues/730)). Covered by `a_steady_sine_sends_its_trace_once`, `a_long_steady_window_sends_nothing_once_settled`, and `half_a_pixel_is_the_line` in `monitor/tests.rs`.
- [x] Trace displays side by side on a widened tile never overlap each other or another widget. Displays stacked in a column with level right edges all grow wider together. Every module in the registry lays out as before, and `test.panel`'s scope no longer grows over its neighbours ([#637](https://github.com/brylie/LoomDSP/issues/637)). Covered by `displays_side_by_side_share_a_wide_tile`, `stacked_displays_of_equal_width_both_widen`, and `mixed_displays_never_overlap_after_a_resize` in `loom-canvas/src/scene/tests.rs`, and `every_built_in_panel_lays_out_as_before_when_resized` and `the_test_panel_widened_grows_only_its_far_edge_displays` in `loom-app/src/scene/tests.rs`.
- [x] A meter moved right or down by a display's edge keeps its size in that direction and stays inside the tile ([#637](https://github.com/brylie/LoomDSP/issues/637)). Covered by `a_meter_moved_by_a_display_keeps_that_size`.
- [x] A light that stays on screen across a pan or zoom keeps its fade and does not flash again. A light that comes into view shows its value at once, and a trigger light that comes into view starts dark ([#619](https://github.com/brylie/LoomDSP/issues/619)). Covered by `a_light_that_stays_keeps_its_fade` and `a_trigger_light_new_to_the_list_starts_dark` in `lights/tests.rs`, and `a_light_brought_into_view_is_read_by_the_same_thread` in `watching/tests.rs`.
- [ ] A patch whose transport runs, with its Beat light on screen, draws a few frames each beat and nothing between them once its other displays are still. With the transport running, `--measure-idle` shows no frames of cause meters once its other displays are still; the Beat light's frames count as lights ([frame meter](frame-meter.md#causes)). This is a manual check on a real audio device, not yet done. With `--fake-audio --measure-idle --bench-seconds 6` on `subtractive.ron` it passes: `meters:5`, all in the first second, and lights about 9 a second ([M1 canvas benchmarks](../benchmarks/p1-canvas.md)).
- [x] A pan or zoom that changes which lights are on screen keeps the same light thread (the same handle key). Hiding every light stops the thread. A dropped handle ends the thread's wait within 100 ms, and so does a `set` made while the thread was reading, so a light brought into view is read by the running thread at once. Hiding every light and showing one starts a new thread that sends a reading, and the old thread has ended ([#619](https://github.com/brylie/LoomDSP/issues/619)).
- [x] A scope's drawn size follows its tile, the zoom, and the window's scale: a move of more than half a pixel at that size is sent, and a zoom step or scale change updates the watch list without restarting the telemetry thread. The check costs a bounded time for 1024 points at any drawn size, and every point the canvas gets is finite ([#730](https://github.com/brylie/LoomDSP/issues/730), [#637](https://github.com/brylie/LoomDSP/issues/637)). Covered by `a_scope_drawn_size_follows_the_zoom_the_scale_and_a_resize` in `watching/tests.rs`, `half_a_pixel_is_the_line` and `the_check_is_bounded_at_any_size` in `monitor/tests.rs`, and the finite-point tests in `live/tests.rs`, with the `debug_assert` in `line_check`.
- [x] `--dump-ui --frames` for longer than the telemetry queues hold, with a scope and an XY scope on screen, reports `telemetry_dropped: 0`, and a clip during the lead-in lights the meter's clip light ([#637](https://github.com/brylie/LoomDSP/issues/637)). Covered by `a_long_run_drops_no_telemetry` and `a_clip_in_the_lead_in_lights_the_meter` in `snapshot/tests.rs`.

## Default panels

**Status:** Draft, not for implementation, except the flow and wrap rules of its [Layout](#layout-1), which are Agreed. Decision: [ADR-0025](../adr/0025-one-design-language-and-derived-panels.md). Requirements: FR-PANEL-09, FR-SDK-01, NFR-UX-01.

A module that declares no panel gets one derived from its parameters, display values, and data slots. The author can change one parameter's widget with a hint, or write the whole panel. *Why:* most of a panel follows from the parameters. M1 panels are already "a knob for every parameter", with a few kept in the inspector. Deriving them means every module, built-in or third-party, gets a consistent, keyboard-reachable panel with no layout work.

### Which widget

Each declared item gets one widget, by the first rule that matches:

| Declared item | Widget |
|---|---|
| A parameter with a hint | The widget the hint names, or none for "inspector only" |
| A whole-number parameter from 0 to 1, with no choice names or with exactly Off and On | Toggle |
| A whole-number parameter with any other choice names, up to 128 | Select list |
| Any other parameter | Knob |
| A display value | Light |
| A data slot | Its kind's editor: curve, step grid, or waveform |

- A choice is a select list, as on a built-in tile, up to the 128 names a list can hold. One with more names is a knob ([Which choice widget?](panel-widgets.md#which-choice-widget)). Choice names come from the parameter ([#160](https://github.com/brylie/LoomDSP/issues/160)).
- A widget that binds more than one parameter (button, XY pad) is never derived. *Why:* the rules cannot know which two parameters belong together. A module that wants one writes its panel by hand, as the Button module does today.
- A widget bound to an output (meter, scope, XY scope, spectrum) is never derived either. *Why:* most outputs carry signals that nobody needs to watch on the tile, so a rule would add displays almost everywhere. A display module writes its panel by hand, as the Level Meter does today.
- A whole-number parameter without names gets a knob, as in M1. Leaning: the number widget, once it exists ([panel-widgets.md, Number](panel-widgets.md#number)).

### Hints

A hint is an option on the parameter, in `ParamOptions`. It names one widget from the parameter's group in [the baseline set](panel-widgets.md#the-baseline-set), such as a fader instead of a knob, or "inspector only".

- The registry refuses a hint outside the parameter's group, such as a toggle on a continuous parameter. *Why:* a hint picks a way to show the same kind of value. It cannot change what the value is.
- "Inspector only" is for parameters that are set once and rarely played: a noise seed, a MIDI channel, a bend range.
- A hint is not a position or a size. *Why:* layout belongs to the panel. A hint lives on the parameter, so it also reaches a sub-patch surface that exposes it (see below).

### Layout

**Status:** The flow and wrap rules (the second and third bullets) are Agreed (2026-11-07) and Implemented for the derived sub-patch surface. The order of data editors and choice widgets, and everything else in Default panels, is Draft, not for implementation.

- Data editors come first, each on its own row, at the full panel width. Then choice widgets (select lists and toggles), then the other parameter widgets in the order the parameters are declared. Then the display values, in their declared order ([Panel layout](#panel-layout)).
- Widgets flow left to right on the panel grid and wrap at 12 grid units, four knobs wide. Each row is as tall as its tallest widget.
- The panel's size is the space its widgets fill. A module with nothing to show gets an empty panel, as today.
- Focus order is the order above, so Tab follows what the user reads.
- *Why declaration order:* the author already puts parameters in a meaningful order for the inspector. Deriving from it keeps the tile and the inspector alike.

### Writing a panel by hand

- A module can still declare its panel in full. Then nothing is derived for it, and the registry checks it as today ([Panel declaration](#panel-declaration-67)).
- **A module's hand-written panel shows every parameter that is not "inspector only".** The registry refuses a module panel that leaves one out, and names it. *Why:* the hint is then the one place that says a parameter is not on the tile. A forgotten knob is caught at registration, and a reader of the descriptor sees the choice. This rule is for module panels only. A sub-patch panel and a front panel show what their user chose, because a performance panel with every parameter on it is not minimal. The inspector shows every parameter either way.
- *Why keep "inspector only" at all:* some parameters are set once and never played, such as a seed or a MIDI channel. On a tile they take space from the controls that are played, and every derived panel would show them.
- The derived panel is a pure function of the descriptor, computed once when the module type is registered. *Why:* the same module must always look the same, and nothing about it may be rebuilt per frame.

### Acceptance criteria: default panels

These wait for Default panels to be Agreed, in M4.

- [ ] Each built-in module except Button and Level Meter gets its panel derived, with "inspector only" hints where M1 keeps a parameter in the inspector. Its widgets, bindings, and focus order equal today's hand-written panel (test). Positions may change.
- [ ] Deriving the panel twice from one descriptor gives equal panels (test).
- [ ] The registry refuses a hint outside its parameter's group, with a message that names the parameter (test).
- [ ] The registry refuses a hand-written module panel that leaves out a parameter without an "inspector only" hint, with a message that names the parameter (test).
- [ ] A test module with a 2-choice named parameter gets a select list, a 12-choice named parameter a select list, a 0 to 1 parameter without names a toggle, and one named Off and On a toggle (test).

## Exposed controls in a sub-patch

**Status:** Agreed, M2 (2026-11-01), with [sub-patches](sub-patches.md). Implemented for parameters (slice 3 of [#51](https://github.com/brylie/LoomDSP/issues/51), 2026-11-07). Implemented for displays ([#701](https://github.com/brylie/LoomDSP/issues/701)). Curves and step grids are [#281](https://github.com/brylie/LoomDSP/issues/281) and [#287](https://github.com/brylie/LoomDSP/issues/287). The derived panel for a sub-patch with no designed panel places the exposed items by the Agreed flow and wrap rules of the [Default panels layout](#layout-1), in the order they were exposed. Decision: [ADR-0025](../adr/0025-one-design-language-and-derived-panels.md). Requirements: FR-ENCAP-03, FR-PANEL-03, FR-PANEL-09.

**Code:** `crates/loom-app/src/surface.rs` is the one place that leads from a surface widget to its item and to the inner module. Which item each widget of a surface shows is worked out once per edit and kept in `crates/loom-patch/src/hierarchy/surfaces.rs`. `crates/loom-patch/src/panel.rs` puts right a designed panel that does not match the exposed items.

A sub-patch's surface is made of the same widgets as its inside. *Why:* a user who enters a sub-patch, or leaves it, must not have to learn a new set of widgets. The knob outside is the knob inside, and so is the light, the scope, and the curve.

**Any widget can be exposed:** a control, a light, a readout, a meter, a scope, a curve, a step grid, or a waveform. The surface widget binds to the same inner item: a parameter, a display value, an output's probe, or a data slot. Parameters follow the rules below. A display shows the same live value inside and out. An editor on the surface edits the inner module's data, and each edit is one undo step, whichever side it is made on.

- **Exposing copies the parameter's spec.** When an inner parameter is exposed (FR-ENCAP-03), the sub-patch's new parameter takes its label, description, unit, mapping, and choice names. The user can give it a new name and a narrower range. The mapping and the kind of value stay. *Why:* a logarithmic cutoff must still turn like a cutoff, and a named choice must still show its names.
- **The same widget on both sides.** The surface shows the widget the inner tile shows for that parameter: a fader inside is a fader outside. In the panel editor, the user can switch it for another widget in the same group.
- **A parameter with no control of its own inside** gets a toggle for a whole number from 0 to 1 with no choice names or with exactly Off and On, a select list for any other choice names, up to 128, and a knob otherwise (Implemented).
- **One parameter, two controls.** Both controls are bound to the same parameter, so they move together, show the same modulation, and an edit on either is one undo step (FR-PANEL-03).
- **A sub-patch with no designed panel** gets a panel derived from what it exposes. Each exposed item keeps the widget it has inside, and the widgets are placed by the [Default panels layout](#layout-1) rules, in the order the items were exposed. A surface too tall for a tile, which ends at 255 grid units, wraps at two, three, or more times 12 units, the least that makes it fit. Items past the end of the widest tile are not drawn; they keep their inspector rows. When the user opens the panel editor, it starts from that panel.
- **Exposing a display.** A light, a readout, a meter, or a scope can be exposed when it has a widget on the inner tile. The inspector of a module inside a sub-patch lists them under **Displays**, after its parameters, and each row has the same Expose and Unexpose buttons as a parameter. The surface shows the same widget with the same live value. A sub-patch tile's inspector lists the displays on its surface the same way, with Unexpose for that surface and, inside another sub-patch, Expose for the one outside. *Why the same buttons:* things that act alike are exposed the same way. *Why a list:* a display takes no focus, so a player without a pointer needs a row to act on.
- **A display inside a slot** cannot be exposed. Its Expose button is off. It says why, "Displays inside a slot can't be exposed yet", in its hover text and its accessible name, and Tab still reaches it ([UI layer](ui-layer.md), section 6, rule 2). *Why not:* a swap changes what the slot shows, so the surface's display could have nothing to show.
- **A display on a surface is read, not played.** It takes no input. Its accessibility node has its name and its value, so a screen reader user reaches every display a sighted player can see. Tab does not stop on it.
- **A display inside a stack** shows copy 0, as probes and lights do ([ADR-0040](../adr/0040-stack-copies-and-mode-modules-are-implied.md), point 8).
- **One reading, several widgets.** Each surface widget shows the reading of the inner one. An output keeps one probe, a trigger light keeps its one reader, and a scope drawn at several sizes takes the larger ([the drawn size](#drawing-the-scope-trace)). A scope outside has the signal of the scope inside, so its line has the same colour. A meter's clip light and peak hold belong to the widget: resetting one leaves the other lit. *Why:* a reset must not hide a clip from the meter the player is looking at elsewhere. The light follows its meter when the surface's widgets move. A sub-patch or a slot with a meter on an output has the **Reset clip** button in its inspector, as a Level Meter does.
- **Seeing the link.** Inside the sub-patch, a widget that is exposed, a control or a display, has a small mark, a shape and not only a colour (NFR-UX-03), and its hover text adds "Exposed as" and the surface label. On the surface, the hover text adds which inner module and parameter it controls. *Why:* entering a sub-patch, the user should find the knob they just turned outside without searching.

### Acceptance criteria: exposed controls

- [x] Exposing a parameter shown as a fader puts a fader on the sub-patch surface (`Ui` harness: `crates/loom-app/src/levels/tests.rs`, `exposing_a_fader_puts_a_fader_on_the_surface`).
- [x] Turning the surface control moves the inner control, and the reverse. One undo step reverts either (`Ui` harness: `crates/loom-app/src/levels/tests.rs`, `surface_and_inner_controls_move_together_and_undo_as_one`).
- [x] A sub-patch with three exposed parameters and no designed panel shows three widgets in the order exposed (test: `crates/loom-app/src/surface/tests.rs`, `three_exposed_parameters_make_three_widgets_in_exposure_order`).
- [x] An exposed control inside the sub-patch has its mark and its "Exposed as" hover text (UI snapshot and scene: `crates/loom-app/src/surface/tests.rs`, `an_exposed_control_inside_has_its_mark_and_hover_text`; `crates/loom-app/src/levels/tests.rs`, `exposing_a_fader_puts_a_fader_on_the_surface`).
- [x] A light exposed from inside a sub-patch shows on its surface and follows the inner display value ([#701](https://github.com/brylie/LoomDSP/issues/701); `an_exposed_light_follows_the_inner_light` and `a_surface_light_shows_the_inner_value` in `crates/loom-app/src/surface/app_tests.rs`).
- [x] A meter exposed from an inner output shows the same level outside ([#701](https://github.com/brylie/LoomDSP/issues/701); `a_surface_meter_and_scope_show_the_inner_signal` in `crates/loom-app/src/surface/app_tests.rs`).
- [x] A scope on a surface has the signal of the scope inside, by its declared output and by a cable into the inner Scope (`a_surface_scope_has_the_signal_of_the_scope_inside` in `crates/loom-app/src/surface/app_tests.rs`).
- [x] A clip light belongs to its widget and follows its meter: resetting one leaves the other lit, and it stays lit when widgets move or tiles are collapsed around it (`a_reset_clears_one_meter_and_leaves_the_other`, `a_clip_light_follows_its_meter_on_the_surface`, `a_clip_light_survives_a_collapse_around_its_tile`).
- [x] A display inside a slot says why it cannot be exposed (`a_slots_display_says_why_it_cannot_be_exposed`).
- [x] A display on a surface has a node with its name and value, and Tab passes it (`a_screen_reader_reads_a_surfaces_displays`, `tab_passes_a_surfaces_displays`).
- [x] A module's inspector lists its displays, and the keyboard exposes one from its row and takes it off again (`a_display_is_exposed_from_its_row`).
- [x] A stack shows copy 0 of a display, and a display shows through two levels (`a_display_shows_through_levels_and_stacks`).
- [x] A light, meter, and trace on a slot's tile stay live after a swap and its Undo (`crates/loom-app/src/slots/tests/displays.rs`, `a_swap_keeps_the_slots_displays_live`, `in_a_window_the_slots_light_follows_a_swap`).
- [x] A surface with many widgets keeps them inside the tile (`a_surface_of_many_widgets_wraps_wider`).
- [ ] A curve exposed from inside a sub-patch shows on its surface. A point dragged on the surface curve moves on the inner curve, and one undo step reverts it (`Ui` harness, [#281](https://github.com/brylie/LoomDSP/issues/281)).

## Voice-count choice filtering

A choice parameter may list choices shown only while another integer parameter
is one, or above one. Choice IDs remain stable. The panel is rebuilt when that
integer changes. The choice's effective value may apply the source's documented
mode fallback without rewriting its stored value (polyphony.md, Note input).
Note input and Voice assigner use this for `mode`. A control hidden by
`shown_when` on such a choice follows the effective choice, the one the control
shows, not the stored value. So Voice assigner's `unison`, shown only in Oldest
and Quietest, shows at 8 voices with a stored Legato, because the module plays
Oldest there. *Why:* a control must not hide while it still changes the sound.
The inspector's "Not used in" names the effective choice too.

## Open points

- How third-party modules add display kinds through the SDK.
- Derived panels: check the 12-unit wrap width against real modules and the estimated label widths ([#120](https://github.com/brylie/LoomDSP/issues/120)).
- A derived display value gets a light. Once display values carry a unit and range ([#118](https://github.com/brylie/LoomDSP/issues/118)), should those with a unit get a readout or a meter instead?
