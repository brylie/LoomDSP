# Automation over song time

A phase repeats; a song does not. This explainer shows the difference between reading a curve by a phase and reading it by the song's position, why an automation lane holds its value before and after its points, and why each lane in LoomDSP is an output.

- **Decision:** [ADR-0077](../adr/0077-a-modules-lanes-over-song-time-edited-in-a-bottom-dock.md). Builds on [ADR-0011](../adr/0011-everything-is-a-module.md) and [ADR-0015](../adr/0015-one-transport-per-patch.md).
- **Specification:** [Automation lanes](../design/automation-lanes.md), [Clock: Position](../design/clock.md#position).

## Two kinds of time

LoomDSP's modules mostly follow a **phase**: a number that runs from 0 to 1 and starts again ([phase and cycles](phase-and-cycles.md)). A curve read by a phase repeats each cycle. That is right for an LFO shape, a drum pattern, or a four-bar loop.

A piece also has **song time**: one position that starts at bar 1 and runs to the end, without coming back. The transport keeps it as a count of quarter-note beats since bar 1 ([clock](../design/clock.md#position)). At 120 BPM, five minutes is 600 beats, or 150 bars of 4/4.

A change that happens once over a whole piece, such as a filter that opens over the first minute and closes in the last, belongs to song time. Drawing it on a phase would mean a cycle as long as the song, with every point placed as a share of that length. Changing the song's length would move every point.

## A lane is a curve over song position

An automation lane is a list of points, each at a position in beats, with a value from 0 to 1. Between two points the value follows a segment, straight or bent, by the same rule as a drawn curve. At any moment the lane's value is the curve at the song's position.

So the value **belongs to the place.** Bar 64 sounds the same whether the song played into it, jumped to it, or stopped there. This is why jumps have no glide: a glide would make the same bar sound different after a jump.

## Before the first point, after the last

A lane holds the first point's value before it, and the last point's value after it. Think of a fader on a mixing desk: the engineer moves it, lets go, and it stays where it was left. A lane that dropped to 0 after its last point would silence a filter at the end of every piece that ran past the drawing.

## Why each lane is an output

In LoomDSP, everything that changes the sound is a module, and modules talk through outputs ([ADR-0011](../adr/0011-everything-is-a-module.md)). A lane is an output of an Automation module, so it can:

- feed a cable into any input, as an LFO can;
- drive a parameter through an assignment, with a depth ([modulation without cables](modulation-without-cables.md));
- do both at once.

The patch then shows every link, and nothing outside it can change the sound. A module has a fixed set of ports, so one Automation module holds eight lanes, and a piece with 64 lanes uses eight modules. The dock along the bottom of the window shows them all as one list, so a player thinks in lanes, not in modules.

## When the time itself changes

The lanes follow the transport, whatever moves it: a reset, a jump from the ruler, or a DAW host in a plugin. If a lane drives the tempo, it changes how fast the position moves, which the lane reads in turn. The transport computes each position from its last change of tempo, so the sum never drifts, and the tempo follows the lane one buffer late.
