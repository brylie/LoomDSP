# Note Editor Specification

The piano roll: where a player draws and changes the notes of a Note Cycle or a Phrase Sequencer.

- **Kind:** living specification.
- **Status:** Agreed. Not built.
- **Decisions behind it:** [ADR-0111](../adr/0111-a-note-cycle-plays-one-phrase.md) (the modules, and the editor in the dock), [ADR-0079](../adr/0079-data-editors-live-in-an-editor-host-with-two-placements.md) (the editor host).
- **Issue:** [#681](https://github.com/brylie/Kudelma/issues/681).
- **Related:** [Note Cycle](note-cycle.md), [Phrase Sequencer](phrase-sequencer.md), [stored notes](module-data.md#notes), [Automation lanes](automation-lanes.md#the-dock).

## Where it opens

- **In the dock along the bottom** ([ADR-0079](../adr/0079-data-editors-live-in-an-editor-host-with-two-placements.md), placement 2). *Why not the larger view:* it covers the patch and blocks it, so you could not turn a filter knob while the notes loop.
- **Double-click the tile's face,** press its corner mark, or press Ctrl+Enter (Cmd+Return on a Mac) on it, as for the larger view of a curve.
- **There is one dock, and it shows one thing at a time.** A list at the left end of its title bar chooses it: each Note Cycle and Phrase Sequencer by its name, and Automation, for the [lanes](automation-lanes.md). *Why one:* two docks would leave no room for the patch.
- **Selecting another tile does not change what the dock shows,** so you keep your place.
- **Which tile it shows is saved with the patch's view,** with the dock's height and open state, and is not an undo step.
- **The first time the region cycle reaches it,** focus goes to the first note, or to the empty note area.
- **When the tile it shows is deleted,** the dock closes, and the focus goes to the canvas. Undo brings the tile back, and not the dock.
- **The dock's name** for its region is the tile's: "Notes of Phrase Sequencer".
- **One editor for both modules.** For a Phrase Sequencer it shows the letters too. The one you edit has a white line under it, and need not be the one that plays.

## What it shows

- **The title row:** the tile, the letters, Length, Snap, Rows, Below, Hear, and Follow. Snap and Follow mean what they mean for the lanes.
- **A strip of the whole loop,** with a window you drag to move the view.
- **A ruler** in bars and beats, a column of keys, and the notes. The "now" line is white. A sounding note is green, and so is its key.
- **Rows:** a [two-way box](panel-widgets.md#two-way-box), All or Scale. Scale shows only the scale's rows. A row with a note always stays, darker, so no note is ever hidden. Rows follow the patch's tuning.
- **Below the notes:** a bar for each velocity, or for each chance. Below, a two-way box, chooses which. A note is also filled up to its chance.
- **Number fields** for the selected notes: note, start, length, velocity, and chance. *Why:* every drag needs another way (WCAG 2.2, SC 2.5.7).
- **After the end of the loop,** notes stay, dim and silent. Drag the end line to change the length.

## With a pointer

| Gesture | What it does |
|---|---|
| Drag on an empty place | Draws a note as long as the drag. A click gives one Snap step. |
| Drag a note, or its end | Moves it, or changes its length. All selected notes change by the same amount. |
| Ctrl held (Cmd on a Mac) | Turns snapping the other way, as in the lanes |
| Shift and a drag on an empty place | Selects with a box |
| Shift and a click on a note | Adds it to the selection, or takes it away |
| Double-click a note | Removes it |
| Drag a velocity bar | Sets it. With Alt, a drag across draws a ramp. |
| The wheel, Shift and the wheel, Ctrl and the wheel | Scrolls the rows, scrolls time, zooms time |

- **A drag is one undo step.**
- **Hear** plays a note as you draw or move it, also while the transport is stopped.
- **A change of Snap moves no notes.**

## With the keyboard

The focus goes from note to note, not from cell to cell, because a long loop has thousands of empty cells. Cmd replaces Ctrl on a Mac. No key needs fn.

| Key | What it does |
|---|---|
| Left, Right | The note before or after, in time. It becomes the selected one. |
| Up, Down | The next higher or lower note that sounds at the same time |
| Shift+Left, Shift+Right | Adds the next note to the selection |
| Ctrl+Left, Ctrl+Right (or Home, End) | The first or the last note |
| `+` or `=` | Adds a note after this one and takes hold of it |
| Enter | Takes hold of the note, or lets go |
| Arrows, while held | One Snap step or one row. With Shift, time steps are 10 times finer. |
| Alt+Left, Alt+Right, while held | Shorter, longer |
| Delete | Removes the selected notes |
| Ctrl+A, C, X, V, D | Selects all, copies, cuts, pastes, and repeats the selection after itself |
| Tab | To the velocity bars, then to the number fields |
| Space | Plays and stops |
| Escape | Lets go of a note, then goes back to the patch. The dock stays open. |

- **Pattern:** the [APG listbox](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/) for choosing several items. *One departure:* there, a key with Space selects. Here Space plays and stops, because a player presses it all the time while writing.
- **Copy and paste here move notes.** Copy phrase, in the tile's menu, takes the length too.

## What a screen reader says

| Where | Words |
|---|---|
| On entering | "Notes of phrase B, 4 bars, 18 notes." |
| On a note | "A4, bar 2 beat 2 and a half, one eighth long, velocity 50%." |
| With a chance | "B4, bar 2 beat 3, 2 beats long, velocity 70%, chance 60%." |
| In a chord | "C4, bar 1, 4 beats long, velocity 60%. Starts with E4 and C5." |
| After a move | "B4, bar 2 beat 3." |

## When the scale changes

**Drawn notes stay as they are.** To make them follow, put a Pitch Quantiser after the tile. *Why:* a stored pitch is what the player drew, and a change that rewrites it could not be heard before it is done.

## Acceptance criteria

- [ ] Each row of the two gesture tables has a headless test, and each drag is one undo step.
- [ ] Every value a drag can set can also be set with the keyboard and with a number field (test).
- [ ] With Rows on Scale, every note of the phrase has a row (test).
- [ ] A change of Snap or of the scale changes no stored note (test).
- [ ] The editor of B stays on B while A plays, and while another tile is selected (test).
- [ ] With reduced motion, the "now" line moves once a beat, as in the lanes (test).
- [ ] While the dock has the focus, none of its keys reaches the canvas: Delete never deletes the tile (test).
- [ ] The list changes between a Note Cycle, a Phrase Sequencer, and Automation, and the focus stays in the dock (test).
- [ ] By hand: draw a phrase of 1,024 notes, and scroll and zoom while it plays.

## Out of scope

- Recording from a keyboard (OQ-15).
- Bends and pressure inside a note.
- Several phrases on top of each other.
