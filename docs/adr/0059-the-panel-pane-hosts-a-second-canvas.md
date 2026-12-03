# ADR-0059: The Panel pane hosts a second canvas

- **Status:** Accepted
- **Date:** 2026-12-03
- **Related requirements:** FR-PANEL-01, FR-PANEL-09 (one panel model), NFR-UX-01 (every widget works by keyboard), NFR-UX-02 (screen readers)
- **Related decisions:** [ADR-0010](0010-own-patch-canvas.md) (our own patch canvas), [ADR-0041](0041-own-ui-layer.md) (our own UI layer), [ADR-0058](0058-the-front-panel-is-a-reserved-tile-id.md) (the front panel's tile id)
- **Specification:** [The panel editor](../design/panels.md#the-panel-editor)

## Context

The Panel pane shows one panel beside the canvas. In Play its widgets work as they do on a tile. The canvas already draws every panel widget, and has its pointer, keyboard, typing, select lists, hover text, and accessibility nodes.

## Options considered

1. **A. A second canvas element with one tile.** The pane is a custom element with a `CanvasInput` of its own, over a scene that holds only the panel. A setting of the canvas's model turns off what a panel does not have: pan and zoom by hand, cables, moving and selecting tiles, menus, and the module browser.
2. **B. A second set of widgets** built from `loom-ui` elements. Each kind would exist twice, and the two would drift apart in look and in behaviour.
3. **C. Draw the panel inside the one canvas,** as a floating part of it. The pane could not then be a region of its own, beside the canvas, with its own scroll position and its own place in the Tab order.

## Decision

Option A. *Why:* one set of widgets everywhere is the point of the panel model (FR-PANEL-09). What works on a tile works in the pane with no new code, and a fix reaches both.

## Consequences

- **Two views, one state.** Each view has its own input state, scene, and camera. Values, live values, MIDI learn, and undo are the patch's, so both views show the same thing.
- **Each event says which view it came from.** The pane's events arrive in a message of their own. A match with no wildcard lists what the pane applies and what it ignores, so a new canvas event must choose.
- **What is watched is the join.** Each view reports the displays, the controls, and the scopes it shows. A reader reads what either view shows, so a panel that scrolls away in one view keeps its light in the other.
- **Focus is one.** The app has one focused part. A view that reports that it lost the focus clears it only when the focus is the view's own.
- **The pane's selection is fixed** to its one tile. A click in it never changes what the inspector shows.
