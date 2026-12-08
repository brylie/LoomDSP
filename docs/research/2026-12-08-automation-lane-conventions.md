# Automation lane conventions

- **Kind:** Research snapshot (conventions of DAW automation lanes). Non-normative.
- **Date:** 2026-12-08.
- **Related decisions:** [ADR-0077](../adr/0077-a-modules-lanes-over-song-time-edited-in-a-bottom-dock.md) (lanes over song time in a bottom dock), ADR-0011 (everything is a module), ADR-0018 (clean room).
- **Related:** [Automation lanes specification](../design/automation-lanes.md), [Automation over song time](../learn/automation-over-song-time.md).

**How strong this evidence is:** written on 2026-12-08 from general knowledge of these programs, with no sources read. Check each convention against the product's own documentation before relying on it.

This page is evidence, not a decision. It records, in our own words, what players of DAWs expect from automation lanes, so the specification can keep a convention on purpose or leave it with a reason. No manual text, screenshot, or source code was read or copied.

## Where the convention comes from

Brylie named the automation lanes of **Bitwig Studio** and **Cubase** as what they like. Both are linear DAWs: a song is a list of tracks laid out against one time ruler. **VCV Rack** is the other reference point: a modular environment with no song timeline of its own.

## Conventions players expect

| Convention | What players expect | In LoomDSP |
|---|---|---|
| **One lane per value** | Each automated value has a lane of its own, a curve over time. | Kept. A lane is one curve. |
| **Lanes belong to something** | In a DAW a lane sits under the track that owns the parameter it drives. | Changed. A lane belongs to an Automation module and drives what its output is patched or assigned to. The header lists its targets so the player still sees what it drives. |
| **One shared ruler** | Every lane lines up under one ruler in bars and beats; zoom and scroll move all of them. | Kept. |
| **Show, hide, and resize** | Lanes can be shown or hidden, and made taller or shorter; often one is worked on large while others are small. | Kept, as three height steps and a "focus lane" command. Hiding is collapsing, so nothing leaves the screen reader's tree. |
| **Breakpoints with curved segments** | Click to add a point, drag to move it, and bend the segment between two points. | Kept, with the same gestures as LoomDSP's curve widget, so one set is learned. |
| **Hold before and after** | Before the first point and after the last, the value stays where the nearest point leaves it. | Kept. |
| **Snap to the grid** | Points and the playhead snap to bars or note values, with a key to work free of the grid. | Kept: a Snap choice, and Ctrl or Cmd to turn snapping the other way. |
| **Click the ruler to move the playhead** | Clicking the ruler moves the song's position there. | Kept, as Locate, a jump of the one transport. |
| **The view follows the playhead** | While playing, the view pages along; scrolling by hand stops it. | Kept. |
| **Recording modes** | Moving a control while the song plays writes points: overwrite, write while touched, keep the last value. | Not now. Listed as later work. |
| **Copy, paste, and stretch a time range** | Select a stretch of time across lanes and move, copy, or stretch it. | Not now. Listed as later work. |
| **Automate from the control** | A control's menu makes a lane for it. | Not now. Dragging from a lane header onto a control is the first way. |
| **Clips and arranger tracks** | The song is cut into clips and sections that are moved around on the timeline. | Left out. Arrangement is patched (ADR-0011). |

## The modular side

A modular environment without a song timeline gets long changes from modules: slow envelopes, sequencers of values, or a recorder that plays back control voltages. That fits "everything is a module", but drawing a five-minute shape with those tools is slow, and one curve at a time does not show the song. This is the gap the Automation module fills: the lanes are a module's data, and the dock shows many at once.

## What we take, and what we leave

- **Take:** many labelled lanes on one ruler; heights that step; breakpoints with bends; hold before and after; snap; locate from the ruler; follow.
- **Leave:** lanes owned by tracks; clips and sections on the timeline; recording modes for now. A lane reaches the patch only through an output, as any modulation source does.
