# Visual System Specification

The shared sizes, button roles, and quiet chrome that every view of the desktop app uses, so the app looks like one instrument and the controls a performer plays stand out.

- **Kind:** living specification.
- **Status:** The M1 visual system is implemented (2026-11-01). [Module shapes and playing state](#module-shapes-and-playing-state) records the agreed design direction (2026-11-19). [Signal colours and shapes](#signal-colours-and-shapes) and [Module anatomy](#module-anatomy) are Agreed (2026-11-27) and **wait for implementation after #683**; until then the app draws the family headers and signal colours of [Module families](#module-families).
- **Decision behind it:** [ADR-0025](../adr/0025-one-design-language-and-derived-panels.md) (one design language; themes are global), [ADR-0029](../adr/0029-module-families-and-a-shared-palette.md) (module families and a shared palette), [ADR-0052](../adr/0052-signal-colour-and-shape.md) (signal colour and shape; supersedes ADR-0029's family header colours), [ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md) (module anatomy and face archetypes; the faces are specified in [module faces](module-faces.md)).
- **Use case and requirements:** FR-PANEL-06 (global themes), NFR-UX-01 (keyboard and focus), NFR-UX-03 (colour is never the only signal).
- **Background:** the [M1 UX audit](../research/2026-11-p1-ux-audit.md), findings 4, 11, 13, and 17.
- **Issues:** [#454](https://github.com/brylie/LoomDSP/issues/454). Category colours and the palette: [#459](https://github.com/brylie/LoomDSP/issues/459). Tabs: [#456](https://github.com/brylie/LoomDSP/issues/456).
- **Code:** `crates/loom-app/src/style.rs` (tokens and button roles), `Family` in `crates/loom-core/src/descriptor.rs`, the family colours in `crates/loom-canvas/src/theme.rs`, `crates/loom-canvas/src/controls.rs` (knob start cap), `crates/loom-app/src/stats_bar.rs` (the stats bar).

## Goal

Each view of the app picked its own text sizes and button styles. The app set eight text sizes inline in seven files, and nearly every button was the same bright orange, the colour the canvas keeps for values a user can change. Nothing stood out, and the chrome competed with the knobs. A performer should see the patch and its values first, and find the one emergency control, Panic, at a glance.

## Behaviour

### Module shapes and playing state

**Agreed design direction, 2026-11-19.** Use the same visual vocabulary on module tiles, exposed sub-patch controls, and front panels. Choose a picture when it helps answer a musical question. A pulse has a high and a low part. Showing the share of the cycle spent high explains Width in a way that the number 0.25 alone cannot. A simple switch can already explain a two-state choice. [Panel layout](panels.md#panel-layout)

| What the player wants to know | What the panel communicates | Example |
|---|---|---|
| What have I set? | A contour or pattern shows the relationship between settings. It updates when the relevant setting changes and remains useful while the patch is silent. | Increasing Attack lengthens the rising segment. Rotating a rhythm shifts its hits and preserves their spacing. |
| What can I change here? | A control or handle identifies an editable part. Preserve its name, unit, keyboard action and exact value wherever it is exposed. | A Width handle on a pulse edge would mean the player can move that edge. A read-only preview uses the existing tile gesture. |
| What is happening now? | A live mark shows a reading from the running module. Give it a shape distinct from an edit handle and preserve the settings when the player follows it. | On an envelope, horizontal position can show stage and progress, while height shows the voice's actual level. On a rhythm, the current step can land on a rest. |

**Polyphony matters when the question is about voices.** One level can occur during both Attack and Release. An activity view intended to explain a chord should let a player distinguish overlapping voices and follow release tails. If a gate falls during Attack, the release begins at the level that voice reached. This is a useful review case because a marker following the ideal contour would give the wrong answer. Offer the same information on demand in words, such as “three active voices, one attacking, one sustaining, one releasing”. Colour, continuous motion and frame-by-frame speech should each be optional for understanding the state.

**Review a panel while it is silent and while it plays.** Ask a player to predict the effect of an edit, identify the part they can operate, and describe the result during playback. For an envelope, try two overlapping notes and release one early. Repeat using keyboard navigation and the accessible description. [Illustrated examples and interactive envelope study](../research/2026-11-19-release-polish.md#what-is-the-patch-doing-now)

**Implementation scope.** Envelope, LFO and Ladder already have calculated, read-only previews. Direct parameter handles remain an open widget design. The current polyphony rules give displays voice 1. A future per-voice activity view needs an agreed change to those rules, including how it reports stage and level, handles coincident voices, and reads bounded telemetry without waking an idle or hidden panel. The studies illustrate those choices for review. [Shape previews](panel-widgets.md#read-only-shape-preview) · [Polyphony, rule 9](polyphony.md) · [Telemetry](telemetry.md)

### Type scale

The app's own widgets (toolbar, inspector, matrix, browser, help, dialogs, status bar) use five text sizes, in logical pixels:

| Token | Size | Used for |
|---|---|---|
| `SMALL` | 11 | Table cells, row details, captions in the inspector and matrix |
| `BODY` | 12 | Running text, hover text, the status bar |
| `CONTROL` | 13 | Buttons, fields, pick lists, toggles, checkboxes |
| `HEADING` | 15 | Section headings, the patch name |
| `TITLE` | 18 | Help and dialog titles |

The markers of toggles, checkboxes, and radio buttons take one size from the same module (`SWITCH`, 14), so no size is written inline. Help's Markdown notes use the same scale: body 12, first-level headings 18, second- and third-level 15, code 11.

The canvas keeps its own text sizes in world units (`TITLE_SIZE`, `LABEL_SIZE` in `loom-canvas`), because tile text grows and shrinks with zoom.

### Button roles

| Role | Look | Used for |
|---|---|---|
| Primary | Orange fill, dark text | The one main action of a view or dialog, such as Create. A mode that is on, such as MIDI learn while learning. At most one per view. |
| Secondary | Quiet: a lifted grey fill, dark text | Every other button. The default. |
| Danger | Red fill, dark text | Panic. |
| Plain | No fill, text only | Small inline actions such as the × that removes a row, and the breadcrumb's entries. |

A disabled button keeps its role's shape and is drawn dimmed, so it reads as unavailable, not as another role.

#### Role tokens

**Status:** Implemented, M2 (Brylie's decisions of 2026-11-18, [plan for leaving Iced](../dev/leaving-iced-plan.md), step 3.2, row 2). The tokens are `style::PRIMARY`, `SECONDARY`, `DANGER`, and `PLAIN`, read through `style::Role`.

Each role has a look for each state a button can be in: normal, hovered (the pointer is over it), pressed (a press on it is held, by the pointer or by Space), and off (turned off). The tokens are ours, in `style.rs`, as `loom-ui-core` colours, and they are **the one source for every button**: `loom-ui`'s buttons read them. Iced's role style functions (`style::primary`, `secondary`, `plain`), which mapped Iced's button states to these tokens, went with the last of Iced's buttons, the matrix's (plan 3.2, row 4e, commit 3, 2026-11-27). The states are named for what our buttons need. The values are set on the panel fill, `style::PANEL_FILL` (`#22242A`), one of the palette tokens below.

| Role | State | Fill | Text | Text on fill | Fill on background | Fill against normal |
|---|---|---|---|---|---|---|
| Primary | normal | `#F5A623` | `#2A1A00` | 8.31 | 7.65 | |
| Primary | hovered | `#F9C876` | `#2A1A00` | 10.87 | 10.01 | 1.31 |
| Primary | pressed | `#DC8D0A` | `#2A1A00` | 6.31 | 5.80 | 1.32 |
| Primary | off | `#5C4A2E` | `#CDBD9E` | 4.60 | 1.83 † | 4.19 |
| Secondary | normal | `#7F828D` | `#0E0E10` | 5.03 | 4.05 | |
| Secondary | hovered | `#9497A0` | `#0E0E10` | 6.61 | 5.31 | 1.31 |
| Secondary | pressed | `#6C6F7A` | `#F2F3F6` | 4.51 ‖ | 3.10 | 1.31 |
| Secondary | off | `#3E414B` | `#AEB1BB` | 4.75 | 1.52 † | 2.66 |
| Danger | normal | `#E04F4F` | `#0E0E10` | 4.96 | 3.99 | |
| Danger | hovered | `#E77474` | `#0E0E10` | 6.56 | 5.28 | 1.32 |
| Danger | pressed | `#D42525` | `#F2F3F6` | 4.63 | 3.02 ‖ | 1.32 |
| Danger | off | `#5A3434` | `#C9ABAB` | 5.01 | 1.46 † | 2.73 |
| Plain | normal | none | `#E6E8EE` | 12.66 on the background | ‡ | |
| Plain | hovered | `#40444F` | `#E6E8EE` | 7.94 | 1.59 ‡ | 1.59 |
| Plain | pressed | `#50556A` | `#E6E8EE` | 6.02 | 2.10 ‡ | 2.10 |
| Plain | off | none | `#8E929C` | 4.98 on the background | ‡ | |

Ratios are by the WCAG 2.2 formula (`loom_canvas::contrast_ratio`), against the panel background. The filled roles have a 2 px radius and no border; plain has neither.

- **One table, for the one theme.** The app has one theme, a dark one: the palette tokens in `style.rs` (below), with the panel fill `#22242A`. The tokens are set for that background and every ratio is measured on it. A light theme (FR-PANEL-06) needs a table of its own, checked the same way.
- **Text is at least 4.5:1 in every state** (WCAG 2.2, SC 1.4.3). **A turned-on fill of primary, secondary, or danger is at least 3:1 against the background** (SC 1.4.11), so the button's edge shows. *Why:* the toolbar is read at a glance on a dark stage.
- **Each state stands apart from normal: our own rule.** For primary, secondary, and danger, the hovered and the pressed fills are each at least 1.3:1 against the normal fill, and plain's hovered fill at least 1.5:1 against the background it sits on, with pressed a further step. WCAG asks nothing of this. *Why:* a step most people cannot see is a lost state: a press would look like nothing happened.
- **Pressed may change the text colour.** A filled role's pressed fill is dark enough that its text turns light (secondary and danger), so the text keeps 4.5:1.
- † **Off.** An inactive component is exempt from SC 1.4.3 and 1.4.11. Its text still meets 4.5:1, so a player can read what the button is before its hover text says why it is off, and its fill is dimmer than every turned-on state, so it reads as off without colour alone.
- ‡ **Plain** is identified by its text, which meets 4.5:1; its hovered and pressed fills are feedback, not what identifies it, so SC 1.4.11 asks nothing of them. Plain buttons sit on the stats bar and the breadcrumb, which paint no background of their own, so the panel background is what they sit on. Keyboard focus is shown by the focus ring, at 3:1 ([UI layer spec](ui-layer.md), section 6).
- ‖ **Closest to a line:** secondary's pressed text, at 4.51:1, and danger's pressed fill, at 3.02:1. The token test pins every value in this table, so a change to any of them shows.
- **Hovered is lighter and pressed darker** than normal for every filled role. *Why:* before, hovered primary and danger were darker and pressed was the normal look, so the two could not be told apart.
- **The look a button shows:** off when it is turned off, whatever else holds; otherwise pressed while a press on it is held and the pointer is over it, or while Space is held on it; otherwise hovered while the pointer is over it; otherwise normal. Keyboard focus adds the focus ring to whichever look shows.
- **What else has a look of its own.** Menu items take `MENU_ITEM` (Overlay looks, below). The right panel's tabs (`tabs.rs`) and the browsers' rows have looks of their own and kept theirs. No text field, pick list, slider, checkbox, or radio uses a button style.
- Before: the role functions passed Iced's own role styles through, and an off button was its normal look at half opacity, about 1.5:1.

Tile and probe menus share a solid panel and the same row style. Menu text, including a disabled row, has at least 4.5:1 contrast with its fill. The edge of a row and the outline on hover or keyboard focus have at least 3:1 contrast. The panel edge also stands out against a tile and the canvas.

Check boxes take one look, `style::check_look`, which every `loom-ui` check box reads, so a box looks the same in every view. It kept the look of Iced's boxes when they moved (plan 3.2, row 4d):

| Part | Token | Contrast (WCAG 2.2, SC 1.4.11) |
|---|---|---|
| An off box's 1 px edge | `CONTROL_EDGE` (the quiet colour) | 3:1 or more against both panels |
| An on box's fill and border | the canvas's control value colour | 3:1 or more against both panels |
| An on box's check mark | the canvas background, dark | 3:1 or more against the fill |
| The focus ring around either | `focus_ring()` | 3:1 or more against both panels |

`style::tests::the_check_box_look_meets_contrast` checks each pair. The browser
uses family tints inside its rows, where both the plain and selected fills are
dark. Tile edges, inactive knob tracks, and unlit light markers keep at least
3:1 against their adjacent canvas or control fills.

### Toolbar

The toolbar shows the patch name, then its buttons in groups, with wider space between groups than inside them:

| Group | Buttons |
|---|---|
| File | New, Open, Save, Save As, Save to library (inside a sub-patch), Browse, Recent |
| Add | Add module |
| Play | Hold note, Panic |
| Edit | Undo, Redo |
| Setup | MIDI learn, Preferences |

No toolbar button is primary unless a mode is on (MIDI learn while learning). Panic is danger.

Inside a sub-patch, the breadcrumb sits under the toolbar: "Patch", then one entry per level, with "›" between them, each a plain button that opens its level ([sub-patches](sub-patches.md)). From row 2 of the plan for leaving Iced, the toolbar and the breadcrumb are `loom-ui`'s, with heights from `style::TOOLBAR_HEIGHT` and `style::BREADCRUMB_HEIGHT`.

### Knobs

A knob's value arc always shows a short orange start cap, even at its minimum. The cap is the first 4% of the arc's sweep. The white pointer dot still marks the exact value, so the knob's position never depends on colour (NFR-UX-03).

### Cable widths

A cable's stroke uses its compiled output width (FR-CANVAS-12). At 100%
zoom it is 2.4 units for a mono voice, 3.6 for a stereo voice, 4.8 for a
mono bundle, and 6 for a stereo bundle. At distant zoom each has a minimum
stroke in the same proportion. The inspector names the exact voice count
and stereo sides. The dashed stroke continues to mark an inserted
one-sample delay, and the signal colours continue to show the port types.

### Signal colours and shapes

**Status:** Agreed, 2026-11-27 ([ADR-0052](../adr/0052-signal-colour-and-shape.md)). **Waiting for implementation after #683.** Until then the app draws the colours and shapes of today's code. Measurements: [UI redesign research](../research/2026-11-ui-redesign.md#the-colour-roles-measured).

Colour belongs to signals and to state, never to a module's family. Every role has one colour and a second cue that is not colour (NFR-UX-03).

| Role | Token today | Colour | Second cue | Contrast on canvas `#1C1E23` / tile `#2B2E35` |
|---|---|---|---|---|
| Audio signal | `SignalType::Audio` (`#E04F4F`) | `#35E6F5` | circle jack | 10.95 / 8.93 |
| Modulation signal | `SignalType::Modulation` (`#4F8FE0`) | `#8399FF` | diamond jack | 6.33 / 5.16 |
| Pitch signal | `SignalType::Pitch` (`#F09A3E`) | `#EC854D` | pill jack | 6.38 / 5.20 |
| Gate signal | `SignalType::Gate` (`#E8D24A`) | `#F6DE5F` | square jack; a trigger port is labelled "Trig" and its lamp flashes | 12.33 / 10.05 |
| Phase signal | `SignalType::Phase` (`#9B6BE0`) | `#9154F2`; text in the tint `#C3A6EA` | a ring with a hand | 3.78 / 3.08 (tint 7.91 / 6.45) |
| Editable value | `control_value` | `#F5A623` (unchanged) | handle shape, value text beside it | 8.23 / 6.71 |
| Modulation assignment | `modulation` | `#E86AC8` (unchanged) | an arc outside the value arc | 5.82 / 4.74 |
| Focus | `focus` | `#6CB4F0` (unchanged) | 2 px ring, 2 px offset | 7.48 / 6.10 |
| Selection | `selection` (`#F5A623`) | `#F4F6F8` | an outline around the whole module or cable | 15.39 / 12.55 |
| Warning | `warning` | `#E04F4F` (unchanged) | an icon and a word | 4.29 / 3.50 |
| Light on, light off | `light_on`, `light_off` | `#7CE08A`, `#777D88` (unchanged) | filled lamp, ring-only lamp; light on is also the ring of a port carrying signal | 10.23 / 8.34, 4.03 / 3.28 |

Rules:

1. **Five signal types, five colours, five shapes** (ADR-0007, ADR-0052). Colour is the main cue, and the shape is the second. A trigger is a Gate port, and a level is a Modulation port.
2. **Jack shapes.** Audio is a circle, Modulation a diamond, Pitch a pill, Gate a square, and Phase a ring with a hand. A cable's width already shows how many voices it carries (Cable widths), so a jack takes no ring for voices: a ring around a jack means only that the port carries signal (rule 9).
3. **Unpatched jacks are hollow, patched jacks filled.** Every jack's ring is at least 3:1 against the tile.
4. **Pink marks only a parameter being modulated:** the arc on a knob, the band on a face. It never colours a cable.
5. **White has two meanings, never on one element.** Inside a face it marks what is happening now. As an outline around a module or cable it marks the selection. A face never draws a white outline. The port under the cursor keeps its white `hover` fill, which is neither.
6. **Headers are neutral.** A module's family shows by its name, a family icon, and its section in the module browser.
7. **Measured.** Every pair of role colours is at least ΔE 14 (CIE76) apart in normal vision and in protanopia, deuteranopia, and tritanopia (Machado 2009, severity 1, linear sRGB); the smallest today is 15.5. Every role colour drawn as a mark is at least 3:1 on the canvas and the tile, and text in a role colour at least 4.5:1, through a tint where needed.

8. **Orange is a handle or an editable value.** On a face, only what can be dragged or typed is orange (`control_value`).
9. **A patched port carrying signal has a ring in `light_on` green** (8.34:1 on the tile), measured as [panels](panels.md#signal-activity-on-ports) measures activity today: an output by its own signal, an input by the output that feeds it. An unpatched input reads its normal (ADR-0043) and shows no ring (Brylie's decision, 2026-11-28), even when the normal moves, such as a bar phase; its hover text names the normal.

*Why:* audio and warning shared a red, Pitch sat beside the value orange, and family headers competed with cables for the same hues. A player asks first what a cable carries, and the family is easy to find by name.

### Module anatomy

**Status:** Agreed, 2026-11-27 ([ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md)). **Waiting for implementation after #683.**

Every module tile has, from top to bottom:

1. **The header, which is the handle:** a family icon, the name, the family word, and badges such as POLY. A click or Enter selects; a drag moves. Its fill is neutral.
2. **Inputs on the left edge, outputs on the right.** Each port is a labelled row, and the whole row, at least 26 px high, is its pointer target (WCAG 2.2, SC 2.5.8).
3. **The face,** one of the archetypes in [module faces](module-faces.md).
4. **The controls,** in one knob style, with values in display units (ADR-0016).

Text on a tile uses the five tokens of the [type scale](#type-scale): `SMALL` for port labels, the family word, badges, knob labels and values, and face readouts; `BODY` for captions under faces, lane names, and voice rows; `CONTROL` for the module name and button text; `HEADING` for an inspector section and the docked editor's title; `TITLE` for the inspector's title. Nothing on a module is smaller than 11 px at 100% zoom, and a port row is at least 26 px there. The canvas keeps its sizes in world units, because tile text scales with zoom, but they take these values at 100%: today `LABEL_SIZE` is 9, `BADGE_TEXT_SIZE` 7, and `ROW` 16 (`loom-canvas`). So tiles grow in world units, and a patch opens at a default zoom that keeps tiles about as large on screen as today (ADR-0053, Consequences). How it is built (Brylie's decision, 2026-11-28): the change that grows the tiles rewrites the saved positions of every example and test patch once, in the same pull request, by the same factor as the tiles, so each layout keeps its shape. The factor is the one that brings port labels to 11 px at 100% zoom (about 11/9), and tile sizes round up to whole grid units, as they do today. Each position rounds to the snap grid. Scaling alone keeps apart every pair of tiles that did not overlap, but rounding can close a gap smaller than a grid unit, so after rounding, any tile that overlaps one before it in reading order moves right by whole grid units until it is clear. A test checks that no example patch has overlapping tiles after the rewrite. The loader never scales positions, so a patch saved and opened again does not grow. The patch format stays at version 1; a patch from outside the repository keeps its positions and may open crowded until it is moved (AGENTS.md, early alpha).

Buttons on and around a module take the [button roles](#button-roles):

| Role | Buttons |
|---|---|
| Primary | Make module (from a group), Open recipe (on a reference card); at most one per view |
| Secondary | MIDI learn, Open (a sub-patch), Save to library, Undo in a status message, Delete module |
| Danger | Panic only |
| Plain | Icon buttons: Undo, Redo, Rename, add an output |

Segmented choices, such as Wrap or Fold, are toggle groups with a pressed state, not buttons. The design canvas made Delete module a danger button. It stays secondary, by rule 3 and rule 4: red is kept for Panic, so a performer finds it at a glance, and deleting a module is undone like any edit.

### Module families

Every module belongs to one of eight families ([ADR-0029](../adr/0029-module-families-and-a-shared-palette.md)). Its tile header takes the family's colour, and the module browser lists modules by family.

ADR-0052 replaces the header colours: once it is built, headers are neutral and the families keep their names, their browser sections, and the 16 swatches below for user colours (FR-CANVAS-07). The table describes the app as it is built today.

| Family | Colour | Echoes | Built-in modules |
|---|---|---|---|
| Sources | `#62222C` red | audio | Sine, Saw, Pulse, Triangle, Noise |
| Filters and effects | `#324553` slate | | SVF, Ladder, One-Pole, Delay Line, All-Pass |
| Modulation | `#38589F` blue | modulation | Envelope, LFO, Sample and Hold |
| Time and rhythm | `#463172` violet | phase | Transport, Clock, Clock Divide, Phase, Phase Scale, Phase Trigger, Phase Wrap and Fold |
| Notes and pitch | `#624222` brown | pitch | Pitch Constant |
| Logic and math | `#716A28` olive | gate | Add, Subtract, Multiply, Divide, Constant, Convert, Compare, Logic, Memory |
| Level and routing | `#2A7947` green | | Amplifier, Clamp, Level Constant, Scale, Slew, Mixer, Crossfade, Join, Split, 1-Sample Delay |
| Interface | `#606676` grey | | Audio In, Audio Out, MIDI Note, MIDI Controller, Level Meter, Scope, Button |

- **The palette** holds these 8 colours and a lighter tint of each, 16 swatches in all. A tint is its colour mixed halfway to white and takes dark text. FR-CANVAS-07 will offer the same 16 when users colour modules and groups.
- **Reserved colours** are not in the palette: orange for editable values, pink for modulation, light green for lights, the focus blue, and the warning red.
- **The family name** shows in the header's hover text, in each module browser row beside a swatch of its colour, and in help. Headers carry no other mark.
- **The category** stays as a finer label. Search matches it, and help shows it.

### Status bar

| Shown | When |
|---|---|
| Module and cable count, audio device and rate, load, dropouts, input alerts, output warnings, MIDI, the last status message | Always |
| `Learning` | While MIDI learn mode is on ([MIDI learn](midi-learn.md)) |
| The kept error or warning | While there is one, and it is not the last status message |
| Measure and Move camera switches, the frame summary | Only with `--dev`, `--measure`, `--measure-idle`, or `--bench` |

MIDI shows a count, such as "MIDI: 2 inputs" or "MIDI: no inputs". Its hover text lists the input names. The fixed items come first. The kept problem and the status message share the remaining width. Each is cut, not wrapped, and its hover text shows all of it.

### Status messages

**Status:** Agreed, M2 ([#493](https://github.com/brylie/LoomDSP/issues/493), 2026-11-03). Severity follows NFR-UX-03: a word as well as a colour.

- **Three severities.** Info has no label. A warning shows `Warning:` and an error shows `Error:`, each in its own colour. The snapshot reports them as `info`, `warning`, and `error`.
- **What each one means.** A kept error is a problem that stays true after the moment passes and that the player must act on, or that lost their work. A refused gesture or a problem that fixed itself is a warning. Info and most warnings show as the latest message only. *Why:* if every failed gesture stayed until dismissed, a performer would be clicking × on stage.
- **Kept warnings.** A staged graph commit keeps a waiting message until the engine takes the edit. A lost autosave also stays on screen. It stays true and leaves the player's work at risk, so it stays on screen. But nothing is wrong until a crash, so it reads as a warning, never as a red error, and nothing interrupts playing. *Why:* autosave is a safety net, and on stage other things can matter more than a full disk.
- **An error is also the latest message.** So `status` always holds what happened last, and a failed control command replies with its own text. The kept error field appears only when the newest kept error is not the latest message, so the same text never shows twice.
- **One kept problem per cause.** The bar shows the most severe, then the newest. Its hover text lists the others. *Why:* with one slot, a failed save could hide a lost device, and a later warning must not hide an error.

| Cause | Cleared by |
|---|---|
| Audio output | Sound is playing again, or the player chooses a device. No × button ([device changes](device-changes.md)). |
| Audio input | The stream opens, the player chooses an input, or an input is no longer wanted. × allowed. |
| File | A later successful save, open, or new patch. × allowed. |
| Autosave (a warning) | Autosave works again. × allowed, and it does not come back until autosave recovers and fails again. Autosave that is off for the run has only the ×. |
| Graph commit | A commit succeeds or another patch replaces this one. × allowed. A failed commit also reports separately when its undo history was lost. |
| Other | × or a newer error of this kind. |

Kept problems survive opening another patch, except as the table says.

- **Disabled toolbar buttons say why.** Hold note and Recent have hover text with the reason while disabled, as Undo and Redo do.

### Palette tokens

**Status:** Implemented, M2 ([plan for leaving Iced](../dev/leaving-iced-plan.md), phase 4, P3, 2026-11-27). The panels' colours are constants in `style.rs`, as `loom-ui-core` colours, and every view reads them. The app keeps no theme of a toolkit's: since the cut-over (P4) nothing else draws.

| Token | What reads it | Value | Contrast a test pins |
|---|---|---|---|
| `PANEL_FILL` | The window's panels, fields, menus, the module browser | `#22242A` | The background of every ratio in this spec |
| `TEXT` | Body text on the panels | `#E6E8EE` | 12.66 on `PANEL_FILL`, 8.85 on `RAISED` (4.5 needed) |
| `QUIET` | Details, IDs, a closed tab's title, a switch's edge, the scroll thumb | `rgb(0.66, 0.69, 0.75)` | 7.12 on `PANEL_FILL`, 4.98 on `RAISED` (4.5 needed) |
| `ACCENT` | Links, a highlighted row's outline, a chosen card, a switch that is on | `#F5A623` | 5.35 on a dialog (4.5 needed); 1.65 against `TEXT`, so links are underlined |
| `RAISED` | Open tabs, cards, dialogs, hovered menu items, the highlighted row, hover text, and a select's fill, so a select reads apart from a text field, an outline on the panel (#901) | about `#393D48` | `TEXT` on it 8.85 (4.5 needed) |
| `EDGE` | Rules, the borders of floating panels, and a slider's track | about `#454A59` | 1.76 on `PANEL_FILL`: never a control's only mark (a slider's thumb and fill show its value) |
| `FIELD_EDGE` | The border of a text field, a select, a browser's search and Author fields, the open right-column tab, and the Outline's chosen row, and a switch's track while off: `QUIET` | `rgb(0.66, 0.69, 0.75)` | 7.12 on `PANEL_FILL` (3 needed, SC 1.4.11) |
| `CARD_FILL`, `CARD_BORDER` | A modulation card's fill and border | `RAISED` and `EDGE` at 50% | |
| `SELECTION` | The fill behind selected text in a field, and behind an inspector row lit as a drop target: a dark, muted amber | `#7A5520` | `TEXT` on it 5.45 (4.5 needed) |
| `ERROR_TEXT` | An error in the stats bar, and the 2 px outline of a refused field | `#EB6B6B` | 5.06 on `PANEL_FILL` |
| `WARNING_TEXT` | A warning in the stats bar | `#F5A623` | 7.65 on `PANEL_FILL` |

`RAISED` and `EDGE` were shades Iced's theme worked out from the app's palette, as were the selection and refused-outline colours before #463 replaced them. Their values were recorded by printing what the running app used, as exact `f32`s, not by reading how Iced works shades out (ADR-0018), so no pixel moved: window captures of 23 views were byte-identical before and after. Where a value is "about" a hex colour, `style.rs` holds the exact one.

**Every pair is checked** (#463). One test, `every_colour_pair_the_app_draws_meets_its_minimum` in `style/tests.rs`, lists each colour pair the panels draw as text (4.5:1, WCAG 2.2 SC 1.4.3) or as a control's only mark (3:1, SC 1.4.11) and checks it; a new use of a token is a new row. A developer switch's knob is `PANEL_FILL` on either track (7.12 off, 7.65 on), as a check box marks itself. A slider's track (1.76:1) is the one exempt row, with its reason beside it: its thumb and fill carry the value at 3:1 or more, the track only shows the range (WCAG 2.2 Understanding 1.4.11), and a track grey that passed could not be told from the amber fill (Brylie, 2026-11-27). The fill against the track, 4.35:1, is a pinned row.

*Why:* a theme we did not write chose these colours, and the panels could not all read them once Iced went. Named tokens keep the look and make the next theme (FR-PANEL-06) a change in one file.

### Overlays

**Status:** Implemented, M2 (Agreed by Brylie, 2026-11-20, for plan 3.2, row 3). Each look is built from tokens in `style.rs`, so every overlay reads the same values. A look in capitals with no token of its own (`MENU_PANEL`, `BROWSER_FIELD`, `SWATCH`, `TAG`, `MENU_ITEM`) is the name `style.rs` cites for the tokens its row lists. While both toolkits drew overlays, the tokens kept them alike.

| Look | What it is | Value |
|---|---|---|
| `SCRIM` | The full-window wash behind a dialog (the question, the licence chooser) | Black at 40% opacity, as today |
| `DIALOG` (`DialogLook`) | A dialog's box: fill, text, and radius; help, Your patches, Preferences, the licence chooser, and the inspector's chips read it | Matched to the box Iced drew, measured when the token was built, so the gate showed no change |
| `MENU_PANEL` | A menu's box over the canvas: the base fill, a 1 px quiet border (`MENU_BORDER`), radius 6 (`MENU_RADIUS`) | As today's probe menu |
| `MENU_SHADOW` | The shadow under a menu | Black at 35% opacity, offset 4 px down, blur 12 px, as today |
| `CHOOSER_WIDTH`, `CHOOSER_HEIGHT` | The licence chooser's box: 560 wide, at most 720 high, shorter when the window is; its body scrolls between the title and the buttons | As Iced drew it |
| `RADIO_SPACING` | The room between the radios of a group | 10 px, more than two focus rings, so no ring touches a neighbour's (ui-layer.md, section 6, rule 9) |
| `FIELD` (`FieldLook`, `FIELD_PADDING`) | A text field `loom-ui` draws: `PANEL_FILL`, a 1 px border in `FIELD_EDGE`, radius 2, 5 px inside | As Iced's text field, first used by the licence chooser's Other field (plan 3.2, row 3c) |
| `INVALID_BORDER` | The danger outline of a field whose text is refused: a value field, the MIDI range pair, and patch info's Tags field | 2 px in `ERROR_TEXT`, twice a rule, so it reads without colour ([#897](https://github.com/brylie/LoomDSP/issues/897)) |
| `BROWSER_FIELD` | A browser's search or Author field: the `RAISED` fill, a 1 px border in `FIELD_EDGE`, and radius 4 (`FIELD_RADIUS`) | As Iced's text input drew it (row 5) |
| `SWATCH` | The 8 px family swatch beside a module browser row's name, radius 2 (`SWATCH_RADIUS`) | As today (row 5) |
| `TAG` | A Your patches tag: a 1 px outline (`TAG_BORDER`) and radius 4 (`TAG_RADIUS`); filled and outlined while it filters, quiet text otherwise | As the tab look Iced drew (row 5b) |
| `MENU_ITEM` | A menu item's looks: a 1 px quiet border and radius 3 (`MENU_ITEM_RADIUS`) always; a `RAISED` fill while hovered, pressed, or highlighted, however the highlight got there; the focus ring on top when the keys moved it | As the menu items Iced drew, without its 2 px primary border on the highlight (Brylie's decision, 2026-11-20): the focus ring marks keyboard focus instead |

*Why:* the dialogs and menus were drawn with Iced's own box and its palette, which are not ours. Tokens kept the look the same while they moved, and give later menus and popovers one source.

## Rules

1. **Sizes and colours come only from the token module.** No `.size(N)`, `text_size(N)`, `.radius(N)`, or `.border(N, ...)` literal appears in `crates/loom-app/src`, in any folder, outside `style.rs` and test files, and no `loom-ui` element's `.background(...)` or `.colour(...)` builds a colour inline; a test checks the sources. *Why:* five named sizes are easy to keep consistent, and a future theme (FR-PANEL-06) changes them in one place.
2. **One primary button per view, at most.** *Why:* orange is the colour of values a user can change on the canvas. When every button is orange, nothing stands out and the chrome competes with the knobs.
3. **Panic is danger red.** *Why:* it is the one emergency control. On a dark stage it must be found at a glance, without reading.
4. **Secondary is the default.** A new button is secondary unless this spec gives it another role. *Why:* a quiet default keeps the chrome calm as the app grows.
5. **A knob at its minimum still shows orange.** *Why:* a knob with an empty arc looked switched off, though it is live and playable.
6. **The status bar shows performer information by default.** Developer tools appear only when the app starts with a developer or measuring flag. *Why:* the bar sits under a performer's eyes, and the frame meter is for checking the app, not for playing.
7. **The status bar never pushes an item off the window.** Long lists become counts with the detail in hover text. *Why:* with two controllers plugged in, the list of MIDI inputs pushed the feedback-loop status off the right edge.

## Acceptance criteria

Module families:

- [x] Every module declares a family in its descriptor; one without a family does not compile.
- [x] Every family colour has at least 4.5:1 contrast with the header text, and every tint at least 4.5:1 with the dark text (test in `theme.rs`).
- [x] Every pair of family colours is at least ΔE 14 (CIE76) apart in normal vision and in protanopia, deuteranopia, and tritanopia simulation (Machado 2009, severity 1), and every swatch is at least ΔE 15 from every reserved colour (test in `theme.rs`).
- [x] A tile's header uses its family's colour (test).
- [x] With an empty search, the browser lists modules by family in the order above, then by name; each row shows its family; searching a family or category name finds its modules (headless test).
- [x] Hovering a tile's header shows the module's family and description (test), and help shows the family.

The rest:

- [x] No `.size(N)` or `text_size(N)` literal remains in `crates/loom-app/src` outside `style.rs` (test over the sources).
- [x] Every app text size is one of the five tokens (follows from the test above).
- [x] The toolbar has no primary button while MIDI learn is off, and Panic is danger red (headless window test on the button pixels, as for #460).
- [x] Undo and Redo look different enabled and disabled (existing #460 test still passes).
- [x] A knob at position 0 draws an orange arc piece at the start of its sweep, and a knob at 1 draws the full arc (test on the control geometry).
- [x] Without `--dev` or a measuring flag, the status bar has no developer tools; with `--dev` it has them (headless `Ui` test).
- [x] With four MIDI inputs, the status bar shows "MIDI: 4 inputs" and every item fits at 1280 px wide (headless `Ui` test).
- [x] AGENTS.md links this spec from its architecture list.
- [x] An error stays visible after a later info message, and the snapshot reports the status severity (`App::ui_snapshot()` tests).
- [x] Each row of the kept error table has a test. The same text never shows twice.
- [x] With four MIDI inputs, input drift, `Learning`, a long kept error, a long status message, and both output warnings, every item fits at 1280 px wide (headless `Ui` test).
- [x] Disabled Hold note and Recent have hover text that says why (test on what the view passes to its tooltips, because the `Ui` harness does not reach them).

Signal colours and shapes, and module anatomy (ADR-0052, ADR-0053; after #683):

- [ ] `SignalType::colour` returns the colours of the role table, a different one for each type (test).
- [ ] Every pair of the twelve role colours is at least ΔE 14 in all four visions (test in `theme.rs`, replacing the family pair test).
- [ ] Every role colour is at least 3:1 on the canvas and the tile, and the Phase tint 4.5:1 (test in `theme.rs`).
- [ ] Ports draw the shape of rule 2 for their type, hollow when unpatched and filled when patched (test on the scene).
- [ ] A tile's header is neutral, whatever its family (test, replacing the family header test); the family still shows in the header's hover text, the browser, and help.
- [ ] A selected module or cable has a white outline, and no knob or handle is white (test on the scene).
- [ ] Each port row is at least 26 px high at 100% zoom and is the port's pointer target (headless `Ui` test).
- [ ] At 100% zoom no text on a tile is smaller than `SMALL`, and a patch opens at a default zoom where tiles are about as large on screen as before (test over the canvas text sizes and the camera).
- [ ] A patched port that carries signal shows a `light_on` ring, and an unpatched input shows none (test on the scene; panels.md, Signal activity on ports).

Colour pairs ([#463](https://github.com/brylie/LoomDSP/issues/463)):

- [x] Every colour pair the panels draw as text meets 4.5:1, and every control's only mark 3:1, against what it is drawn on (`every_colour_pair_the_app_draws_meets_its_minimum`), the slider's track an exempt row with its reason, as the palette section says.

Role tokens (plan for leaving Iced, row 2):

- [x] Every ratio in the role token table, the state-to-state ratios included, is checked from the tokens in `style.rs` (`the_role_tokens_meet_their_table`).
- [x] `loom-ui`'s buttons and Iced's role style functions read the same tokens, for every state (`both_toolkits_read_the_same_role_tokens`, until Iced's last button went with the matrix's move in plan 3.2, row 4e; the test went with it).
- [x] A hovered, a pressed, and an off button each paint their token's fill and text (`loom-ui`: `an_element_paints_the_look_of_its_state`, `off_wins_over_hover_and_press`; a capture: `a_capture_draws_enabled_buttons_as_enabled`).
- [x] The toolbar never has two primary buttons (`the_toolbar_has_one_primary_at_most`).
- [ ] Brylie has seen `--screenshot-window` of the toolbar at the top level and inside a sub-patch, of Preferences, and of one overlay with buttons, before row 2 merges.

## Decisions made for this spec

| Decision | Choice | Where |
|---|---|---|
| An unpatched input whose normal moves (Brylie, 2026-11-28) | No activity ring; its hover text names the normal. The ring is for patched ports, measured as panels.md measures activity | Signal colours and shapes, rule 9; panels.md, Signal activity on ports |
| Saved positions when tiles grow (Brylie, 2026-11-28) | The pull request that grows the tiles rewrites the repository's example and test patches once. The loader never scales positions, so a patch does not grow on save and reopen | Module anatomy |

## Out of scope

- Tabs and the matrix layout: [#456](https://github.com/brylie/LoomDSP/issues/456).
- The inspector, help, and browser layouts: [#457](https://github.com/brylie/LoomDSP/issues/457), which uses these tokens.
- Light theme and user themes: FR-PANEL-06, M3.
- Canvas text sizes, which scale with zoom, except the 11 px floor of [Module anatomy](#module-anatomy).

## Open points

None.
