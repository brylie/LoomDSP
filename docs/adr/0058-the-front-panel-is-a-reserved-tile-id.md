# ADR-0058: The front panel is a reserved tile id

- **Status:** Accepted
- **Date:** 2026-12-03
- **Related requirements:** FR-PANEL-01 (a front panel for each patch), FR-PANEL-03 (widgets bind to exposed items), FR-PANEL-09 (one panel model)
- **Related decisions:** [ADR-0013](0013-modules-carry-their-own-panel.md) (modules carry their own panel), [ADR-0039](0039-editor-keeps-the-hierarchy-as-an-overlay.md) (the editor keeps the hierarchy as an overlay)
- **Specification:** [The panel editor](../design/panels.md#the-panel-editor), [Exposing](../design/sub-patches.md#exposing)

## Context

A control is named by two numbers everywhere in the app: the id of the tile it is on, and its place among that tile's widgets. Values, live dots, MIDI learn, modulation marks, typed values, undo, the canvas's GPU data, and the accessibility tree all use this pair. A sub-patch's surface is the panel of a tile, so it has such a pair. A patch's front panel is the surface of no tile: the patch itself is on no canvas.

## Options considered

1. **A. A reserved tile id.** One id that no module can have, `u32::MAX`, stands for the patch's own surface. Every reader of a pair keeps working. A function that turns a tile id into the path of its surface says that this id is the root.
2. **B. An enum,** `Tile(ModuleId)` or `FrontPanel`, in place of the id. The compiler finds every reader, but the canvas crate, its GPU data, the control channel, and every crate that reads a tile id would change with it, though almost all of them treat both cases alike.
3. **C. A real sub-patch around the whole patch.** The front panel is then that sub-patch's surface. Every path in every patch gets one more step, the file format changes, and the player meets a level that is not theirs.

## Decision

Option A. *Why:* the front panel is a panel like the others (FR-PANEL-09), and the pair already says everything a panel's code needs.

## Consequences

- **The id is only a name for a panel.** It is never in the graph, the map of paths to ids, the selection, the clipboard, or a file. A file with a module of that id is refused, and the id allocator stops below it.
- **One function leads from a tile id to its surface.** `Hierarchy::surface_path` gives the root for the front panel, and the instance's path for a tile. A reader that asks `path_of` about the front panel gets `None`, so code about modules does not meet it.
- **Values stay in the modules.** A front-panel widget moves the parameter of a module, so nothing about the engine's graph changes.
- **The id is not shown to the player.** A screen reader hears the patch's name, and the UI ID of the pane is a name of its own.
