# ADR-0077: A module's lanes over song time, edited in a dock along the bottom

- **Status:** Accepted
- **Date:** 2026-12-08
- **Related requirements:** FR-LIB-16 (curves over bars or sections), FR-LIB-19 (module data), FR-LIB-31 (automation lanes)
- **Refines:** [ADR-0011](0011-everything-is-a-module.md). It adds that a module's lanes of values over song time can be edited in a dock along the bottom of the window. Automation is a module, its lanes are its data, and arrangement logic stays in the patch, so ADR-0011's words, "There is no arranger timeline", still hold: the dock arranges nothing.
- **Refines:** [ADR-0015](0015-one-transport-per-patch.md). It adds Locate, a jump of the one transport that the dock's ruler asks for, computed from the transport's anchor as a reset is. Run, Reset, and tempo still live on the Transport module, and the toolbar still has no transport controls, so ADR-0015's words hold.
- **Refines:** [ADR-0016](0016-ports-and-parameters-carry-their-own-text.md). It adds that a module may declare an output's shown label from its data. The descriptor's label stays the port's name and is still shown with it, so ADR-0016's words hold.
- **Supersedes:** [ADR-0053](0053-module-anatomy-and-face-archetypes.md) in part: "Its editor docks below the canvas as a region of its own", said of the Curve module. The Curve module's editor is the larger view (Brylie, 2026-12-08), and the bottom dock is the Automation module's. Everything else in ADR-0053 still holds, including the dock's place in the region cycle.
- **Related decisions:** [ADR-0007](0007-polymorphic-signal-model.md) (signals), [ADR-0014](0014-modulation-without-cables.md) (assignments), [ADR-0015](0015-one-transport-per-patch.md) (one transport), [ADR-0016](0016-ports-and-parameters-carry-their-own-text.md) (port text), [ADR-0018](0018-clean-room-module-development.md) (clean room), [ADR-0032](0032-module-data-in-typed-slots.md) (module data), [ADR-0075](0075-one-set-of-rules-for-module-ids-categories-and-names.md) (names)
- **Specification:** [Automation lanes](../design/automation-lanes.md)
- **Research:** [Automation lane conventions](../research/2026-12-08-automation-lane-conventions.md)
- **Decided by:** Brylie and the navigator, 2026-12-08.

## Context

Brylie wants to shape a long piece, such as several minutes of a track for an album, with curves drawn over its whole length: many lanes, each with a label, seen together, some large and some small.

LoomDSP arranges inside the grid (ADR-0011). Loopers, groups, counters, and scenes change sections by logic. That answers "what plays next". It does not answer "how does the filter open over these five minutes". A curve read by a phase (MT-MOD-02) repeats, holds 64 points on an axis from 0 to 1, and is edited one curve at a time. Five minutes at 120 BPM are 150 bars; 64 points give one point every 2.3 bars.

What exists to build on:

- **Ports are static** ([p1-modules](../design/p1-modules.md#open-points)): a module that needs more ports is a second module.
- **A module has at most 8 data slots,** and a pattern at most 8 lanes ([module data](../design/module-data.md#data-slots)).
- **An assignment's source is an ordinary output** (ADR-0014).
- **A bundle carries voices,** at most 16, and a mono input sums them (ADR-0038).
- **The transport keeps one position,** in quarter-note beats, in double precision, computed from an anchor (ADR-0015, [clock](../design/clock.md#position)).
- **ADR-0053 placed a dock** along the bottom of the window in the region cycle. Its first user, the Curve module, now edits in the larger view.

## Options considered

1. **An arranger timeline beside the grid,** with tracks and clips. Rejected: it is the separate subsystem ADR-0011 refuses. Its parts could not drive each other through the patch.
2. **Curve modules read by a long phase.** Rejected as the answer for long pieces: 64 points, a 0 to 1 axis that moves every point when the length changes, no labels, and one curve on screen at a time.
3. **One module with one output per lane, as many as the player wants.** Rejected: ports are static, and 64 port rows make a tile 1,700 px tall.
4. **One bundle output, one voice per lane.** Rejected: a bundle means voices, stops at 16, and a mono input sums it.
5. **Lanes with no outputs that reach parameters by assignment only.** Rejected: an assignment's source is an output, and a second kind of source makes hidden routing harder to find.
6. **Lane groups:** a module holds 8 lanes, each with its own output; more lanes are more modules; one dock shows every lane of every such module together. Chosen.

## Decision

Option 6.

- **Automation is a module** (`loom.mod.automation`, MT-MOD-14). It holds 8 lanes in one data slot, and has one output for each lane. Each output is an ordinary output: a cable, an assignment, or both can take it.
- **A lane is a curve over song position.** Its points are placed in quarter-note beats from the start of the song. The module reads the transport's position for each frame. A lane holds its first value before its first point and its last value after its last point.
- **The player thinks in lanes, not modules.** The dock numbers lanes across all Automation modules, and Add lane makes a new Automation module when the last one is full. A piece with 64 lanes is built from the dock alone.
- **One dock along the bottom of the window** shows the lanes of every Automation module in the patch, with one time axis, one zoom, and one playhead. It is non-modal and a region in the region cycle, where ADR-0053 placed the dock. It is a placement of the shared editor host that the curve's larger view also uses.
- **A lane's label is the player's,** and it is shown wherever the lane's output is named: on the port row, in the inspector, in the dock, and to a screen reader, all from one function. A port's label read from module data is new: the descriptor's label stays the port's name, and the player's label is shown with it.
- **The dock can move the transport.** Clicking its ruler locates the transport there: a jump computed from the transport's anchor, as a reset is.
- **No arrangement logic lives in the dock.** It holds no sections, clips, or tracks. What plays when is still patched.

## Consequences

- **ADR-0011's rule holds:** the dock is one module's editor, and the lanes reach the patch only through outputs.
- **A new data kind, Lanes,** joins curves, patterns, buffers, notes, and tunings ([module data](../design/module-data.md#lanes)). It reuses the curve's segment rule, so a bend means the same thing on a lane and on a curve.
- **The transport gets a third kind of jump,** Locate, beside a reset and a time signature change ([clock](../design/clock.md#jumps)). In a plugin the host owns the position, so Locate does nothing there.
- **A lane drives a parameter one block late when that parameter is the tempo.** The position the lane reads depends on the tempo it sets. The anchor already moves on a tempo change, so nothing breaks; the spec states it.
- **Lanes follow song time, not sections.** In a song whose sections are chosen by logic, a lane still follows the transport's position.
- **View state grows.** Lane heights, the dock's height, and whether it is open are saved with the patch's view, not as data and not as undo steps. A change marks the patch unsaved, as a move does, because the file changes.
- **Faces:** the Automation module's face is the transfer curve archetype, as the Curve module's is, with the song position as its input.
- **Export:** a plugin carries the lanes and follows the host's position, which is what a DAW user expects.

## Prior art

- **DAWs such as Bitwig Studio and Cubase** draw automation as lanes under each track, one curve per parameter, on the song's time ruler. Lanes can be shown, hidden, and made taller or shorter, and their points have curved segments. We take the idea of many labelled lanes on one shared ruler. We do not take tracks: a lane here belongs to a module and reaches the patch through an output.
- **VCV Rack** has no song timeline of its own; players use sequencer and recorder modules for long changes. That is close to our "everything is a module", and is why the lanes live in a module.
- The [research snapshot](../research/2026-12-08-automation-lane-conventions.md) lists the conventions, in our own words.
