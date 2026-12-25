# Displays and controls

Part of the [module catalogue](../module-catalogue.md), which says how to read an entry and how to change one.

| ID | Type | What it does | Traits | Phase | Req. | Status |
|---|---|---|---|---|---|---|
| MT-VIEW-01 | Probe | Shows signals on the tile: over time (scope), one against another (XY), or as a number in chosen units. A family of three display modules: Scope, XY, and Number Display. Proposed: several traces on one scope. | | M1 to M3 | FR-LIB-17 | Scope built (`core.display.scope`, [panels](../../design/panels.md#scope-module)); trace drawing specified in [panels](../../design/panels.md#drawing-the-scope-trace). XY built (`core.display.xy`, [panel widgets](../../design/panel-widgets.md#xy-scope)). Number Display built (`core.display.number`, [panel widgets](../../design/panel-widgets.md#number-display-module)). Several traces are proposed, not built. |
| MT-VIEW-02 | Level meter | Shows peak and average level, and the level over the last seconds. | | M1 | FR-LIB-17 | Built (`core.display.meter`) |
| MT-VIEW-03 | Spectrum | Shows the frequency content of a signal. | | M2 | FR-LIB-17 | Built (`core.display.spectrum`, [M2 modules](../../design/p2-modules.md#spectrum-mt-view-03)) |
| MT-VIEW-04 | Note monitor | Shows incoming notes and controller values, for checking a setup. | | M3 | New | Built (`core.display.note-monitor`, [note effects and players](../../design/note-effects.md#note-monitor-mt-view-04)) |
| MT-VIEW-05 | Tuner | Shows the pitch of a signal against the nearest note. | | M3.5 | New | Planned |
| MT-VIEW-06 | Response analyser | Sends a swept sine through any chain and shows the level that comes back at each frequency, so the real response of a patch can be seen. | | M3 | New | Idea |
| MT-UI-01 | Button | A large button that outputs a toggle or momentary gate. | | M1 | FR-LIB-27 | Built (`core.control.button`) |
| MT-UI-02 | Macro | A knob or slider whose value is a signal. One macro can drive many parameters through modulation assignments. | Smoothing | M2 | FR-LIB-12 | Built (`core.control.macro`) |
| MT-UI-03 | XY and vector pad | A two-axis control, or one point that blends between several sources. Its outputs are X, Y, and four corner levels that always blend to a steady loudness. There is no one-axis view: Crossfade does that job. Proposed: several outputs, each rising as the point nears its own place on the surface. | Smoothing | M3 | FR-LIB-12 | Built (`core.control.xy-pad`, [note effects and players](../../design/note-effects.md#xy-pad-mt-ui-03)) |
| MT-UI-04 | Keyboard | Plays notes from the canvas or a front panel. | | M3 | New | Built (`core.control.keyboard`, [note effects and players](../../design/note-effects.md#keyboard-mt-ui-04)) |
| MT-UI-05 | Pad bank | A bank of pads. Each pad sends its own stored value, and a gate while it is pressed. | Smoothing | M3 | New | Idea |
