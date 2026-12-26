# Visual System Specification

The shared sizes, button roles, and quiet chrome that every view of the desktop app uses, so the app looks like one instrument and the controls a performer plays stand out.

The short guide to these rules, and the aims behind them, is [Design guidelines](../dev/design-guidelines.md).

- **Kind:** living specification.
- **Status:** Implemented. The M1 visual system (2026-11-01), and the M2.5 design system ([#942](https://github.com/brylie/LoomDSP/issues/942), [#943](https://github.com/brylie/LoomDSP/issues/943), [#944](https://github.com/brylie/LoomDSP/issues/944), [#945](https://github.com/brylie/LoomDSP/issues/945), [#946](https://github.com/brylie/LoomDSP/issues/946), [#947](https://github.com/brylie/LoomDSP/issues/947), [#948](https://github.com/brylie/LoomDSP/issues/948), [#949](https://github.com/brylie/LoomDSP/issues/949), 2026-12-02): [The style definition](#the-style-definition), [Surfaces](#surfaces), [Signal colours and shapes](#signal-colours-and-shapes), [Jacks](#jacks), [Selection and focus](#selection-and-focus), [Marks on controls](#marks-on-controls), [Knobs](#knobs), [Module anatomy](#module-anatomy), [Level of detail](#level-of-detail), [Default zoom](#default-zoom), [Module families](#module-families) with its family icons, [The inspector](#the-inspector), the window's minimum size under [Toolbar](#toolbar), [Status messages](#status-messages), [Token export and gallery](#token-export-and-gallery), [One reference](#one-reference), and [Checklist for a new module](#checklist-for-a-new-module), each with the technical design beside it. [One module at a time](#one-module-at-a-time) (2026-12-03). [Module shapes and playing state](#module-shapes-and-playing-state) records the design direction (2026-11-19). The decisions made while it was built, each with who made it, are in the [Decisions](#decisions) table.
- **Decision behind it:** [ADR-0025](../adr/0025-one-design-language-and-derived-panels.md) (one design language; themes are global), [ADR-0029](../adr/0029-module-families-and-a-shared-palette.md) (module families and a shared palette), [ADR-0052](../adr/0052-signal-colour-and-shape.md) (signal colour and shape; supersedes ADR-0029's family header colours), [ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md) (module anatomy and face archetypes; the faces are specified in [module faces](module-faces.md)), [ADR-0054](../adr/0054-one-style-definition-in-its-own-crate.md) (one style definition in its own crate), [ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md) (a face handle steps as its knob twin), [ADR-0056](../adr/0056-the-header-shows-no-family-word.md) (the header shows no family word), [ADR-0057](../adr/0057-tile-geometry-is-fixed-by-the-dark-style.md) (tile geometry is fixed by the dark style), [ADR-0088](../adr/0088-each-module-has-an-icon-in-a-file-of-its-own.md) (an icon for each module).
- **Use case and requirements:** FR-PANEL-06 (global themes), FR-SIG-02 (a colour and a shape per signal type), FR-CANVAS-11 (level of detail), NFR-UX-01 (keyboard and focus), NFR-UX-03 (colour is never the only cue), NFR-UX-08 (accessibility floors), NFR-OSS-09 (one style definition), NFR-OSS-10 (token export and gallery).
- **Background:** the [M1 UX audit](../research/2026-11-p1-ux-audit.md), findings 4, 11, 13, and 17; the [UX audit round 2](../research/2026-11-p1-ux-audit-2.md), whose findings [#495](https://github.com/brylie/LoomDSP/issues/495) gathers. The explainer [Colour roles and colour vision](../learn/colour-roles-and-colour-vision.md): why each signal has a colour and a shape, ΔE, and the colour-vision simulations.
- **Issues:** [#454](https://github.com/brylie/LoomDSP/issues/454). Category colours and the palette: [#459](https://github.com/brylie/LoomDSP/issues/459). Tabs: [#456](https://github.com/brylie/LoomDSP/issues/456). The M2.5 design system: [#942](https://github.com/brylie/LoomDSP/issues/942) (the style definition), [#943](https://github.com/brylie/LoomDSP/issues/943) (jacks and selection), [#944](https://github.com/brylie/LoomDSP/issues/944) (neutral headers and family icons), [#945](https://github.com/brylie/LoomDSP/issues/945) (tile anatomy and the default zoom), [#948](https://github.com/brylie/LoomDSP/issues/948) (the chrome), [#949](https://github.com/brylie/LoomDSP/issues/949) (the reference, export, and gallery); faces are in [module faces](module-faces.md).
- **Code:** `crates/kudelma-style` (the style definition: `DARK` under `src/dark/`, the measures in `measure.rs`, the floors in `floors.rs`), `crates/kudelma-app/src/style.rs` (the app's names for its tokens, the button roles, and the looks built from them), the literal test in `crates/kudelma-app/src/style/tests.rs` with its behaviour list `style/tests/behaviour.rs`, the token export `crates/kudelma-style/src/export.rs` with the uses table `uses.rs` and the motion limits `limits.rs`, written to `docs/design/style-tokens.json`, the module view and sheet `crates/kudelma-app/src/module_view.rs` and `module_sheet.rs`, the gallery `crates/kudelma-app/src/gallery_tests.rs` with its references in `crates/kudelma-app/gallery/` and the frame record `crates/kudelma-canvas/src/record.rs`, `Family` in `crates/kudelma-core/src/descriptor.rs`, `crates/kudelma-canvas/src/controls.rs` (knob start cap), `crates/kudelma-app/src/stats_bar.rs` (the stats bar).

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

**Implementation scope.** Envelope, LFO, Dynamics, and Phase Warp have calculated, read-only previews. Direct parameter handles remain an open widget design. The current polyphony rules give displays voice 1. A future per-voice activity view needs an agreed change to those rules, including how it reports stage and level, handles coincident voices, and reads bounded telemetry without waking an idle or hidden panel. The studies illustrate those choices for review. [Shape previews](panel-widgets.md#read-only-shape-preview) · [Polyphony, rule 9](polyphony.md) · [Telemetry](telemetry.md)

### The style definition

**Status:** Implemented ([#942](https://github.com/brylie/LoomDSP/issues/942), [#943](https://github.com/brylie/LoomDSP/issues/943), [#945](https://github.com/brylie/LoomDSP/issues/945), [#948](https://github.com/brylie/LoomDSP/issues/948), [#949](https://github.com/brylie/LoomDSP/issues/949)). Every token, size, and floor in the table below is in the definition and checked by the floors' tests.

Every colour, text size, spacing, radius, stroke width, and tile metric that the app and the canvas draw is a token in one style definition. The code that lays out and draws reads the tokens and holds no value of its own. A restyle changes token values, and no other code (NFR-OSS-09). *Why:* a designer can change the look without a refactor, and a new module or view gets the design system by default.

**What a restyle can change:** the value of any token.

**What a restyle cannot change:**

- **What a colour means.** Each role keeps its meaning ([Signal colours and shapes](#signal-colours-and-shapes)). A restyle may choose another Audio colour, but it cannot give a signal colour to a family or make a knob white. A second theme, such as a light one (FR-PANEL-06), is a second value of the same type: its own twelve role colours under the same names, measured the same way and held to the same floors (ADR-0052).
- **Behaviour.** Gestures and timings are not style: a knob's drag throw (at least 200 px for its whole range), Shift-drag 10 times finer, double-click to reset, and the arrow keys' steps ([panel widgets](panel-widgets.md#shared-rules)). They stay apart from the tokens, each with its reason.
- **The floors.**

**The floors.** A floor is a test over the definition, not a fixed value. A restyle may change any token, and CI refuses a definition that breaks a floor (NFR-UX-08). Sizes are logical pixels on screen at 100% zoom. A patch opens at a [default zoom](#default-zoom) below 100%, where the canvas's sizes are under these floors on screen; that section says why, what holds there instead, and that Cmd+0 (Ctrl+0) gives 100%.

| Floor | Value | Why |
|---|---|---|
| Text size | 12 px, the `SMALL` token, in the app; text on a tile is 14 px | The smallest size of the type scale (ADR-0053) |
| Text contrast | 4.5:1 against what it is drawn on | WCAG 2.2, SC 1.4.3 |
| Mark contrast | 3:1 against what it is drawn on: the canvas, the tile, and the face well; on the app's panels, every pair the panels' test lists ([Palette tokens](#palette-tokens)) | WCAG 2.2, SC 1.4.11 |
| Role colours apart | ΔE 14 (CIE76) between every pair of role colours, in normal vision and in protanopia, deuteranopia, and tritanopia | [Signal colours and shapes](#signal-colours-and-shapes), rule 7 |
| Mark width | 1.5 px, for every line that is a mark (below) | A thinner line is hard to see for a player with low vision |
| Jack | At its outside edge: the circle 12 px across, the diamond 13 px tip to tip, the pill 8 × 14 px, the square 11 px on a side. Each is a number of its own in the floors, never read from the jack's size token, so a restyle can grow a jack but not shrink it under these ([How a jack is drawn](#how-a-jack-is-drawn)) | [Jacks](#jacks) |
| Activity ring gap | 2 px between a jack and its ring, where the gap is smallest | The ring reads as a mark of its own, not as the jack's edge |
| Port row | 26 px high, and the whole row is the port's pointer target | WCAG 2.2, SC 2.5.8, asks for 24 px ([Module anatomy](#module-anatomy)) |
| Handle target | 24 px | WCAG 2.2, SC 2.5.8 |
| Focus ring | 2 px wide, with a 2 px gap | [UI layer](ui-layer.md), section 6 |
| A face's size | Each face kind's minimum size ([module faces](module-faces.md#a-face-on-a-tile)) | Smaller, the picture cannot be read, so the face shows its spoken line as text |

**Which lines are marks.** A line is a mark if a player needs it to find, read, or operate something (the designer's rule, E6), and a mark is at least 1.5 px wide: the tile's edge where it draws (with more contrast), an off check box's edge, a text field's border, the knob's ring, the edge of the body of a canvas control a player operates (a number, a select, a toggle, a button, an XY pad) and the XY pad's live ring, and both hover marks ([Jacks](#jacks)). The check box's edge, the field's border, and the canvas controls' body edges are 1.5 px, kind Stroke (Implemented with [#948](https://github.com/brylie/LoomDSP/issues/948), 2026-11-30); the tile's edge is 1.5 px, kind Stroke, since [#945](https://github.com/brylie/LoomDSP/issues/945) ([How the definition is built](#how-the-definition-is-built) lists every one). *Why the controls' body edges:* each outlines a control a player operates, as the knob's ring does (navigator, #948 build review, 2026-11-30). A line that only divides space, such as a menu's border, a tag's border, or a rule between sections, may stay 1 px. *Why:* the floor protects what a player relies on, and a divider is not that.

**Decoration.** A decoration token, such as the face well or the knob body, sits under what carries meaning and never carries meaning alone, as the slider's track, `chrome.slider_track`, does ([Palette tokens](#palette-tokens)). A line that is not a fill and is under about 1.1:1 against what it sits on is not drawn. *Why:* nobody can see it, so it promises a meaning it cannot give.

#### How the definition is built

**Status:** Implemented ([ADR-0054](../adr/0054-one-style-definition-in-its-own-crate.md), Accepted; [#942](https://github.com/brylie/LoomDSP/issues/942)). Every group's metrics are in the definition.

**Its home is `crates/kudelma-style`.** Its one dependency is `kudelma-ui-core`, for `Color` and `Weight`. It builds for `wasm32-unknown-unknown`, and the wasm build task in `mise.toml` builds it. `kudelma-canvas` and `kudelma-app` depend on it. `kudelma-ui` does not: it is a general toolkit and takes every look from its host ([UI layer](ui-layer.md), section 1). `kudelma-ui-core` keeps no dependency.

**One value.** `kudelma_style::Style` is plain data: `Debug`, `Clone`, and `PartialEq`, and not `Copy`, because it is a few kilobytes. `kudelma_style::DARK` is the app's one theme, a `const`. A second theme is a second value of the same type (FR-PANEL-06), and no code changes for it. `DARK` is written as one file per group (`kudelma-style/src/dark/roles.rs`, `surfaces.rs`, `canvas.rs`, `chrome.rs`, `buttons.rs`, `faces.rs`, `icons.rs`, and so on), each assembled into the one `const`, so the issues that fill different groups (#943 the canvas group, #948 the chrome and buttons groups) never edit the same file, whether they are built one after another, as the plan builds them, or side by side. The groups, by what reads them:

| Group | Holds | Filled by |
|---|---|---|
| `roles` | The twelve role colours of [Signal colours and shapes](#signal-colours-and-shapes), by role name (`audio`, `modulation`, `pitch`, `gate`, `phase`, `value`, `assignment`, `focus`, `selection`, `warning`, `light_on`, `light_off`), and the two text tints: `phase_text` (`#C3A6EA`), Phase's, and `warning_text` (`#F09090`), the warning red's, for a warning's or an error's text on a tile or a raised fill | #942 |
| `surfaces` | The canvas's neutral surfaces of [Surfaces](#surfaces) (`canvas`, `tile`, `tile_edge`, `header`, `face_well`, `knob_body`, `canvas_dot`), the controls' fills and edges (`control_body`, `control_track`, `control_edge`), the Keys widget's keys (`key_white` #D3D7DE, `key_black` #262A31, and a held key in one amber that flips its lightness: `key_held_white` #7C4E06, `key_held_black` #F5A623, each at least 3:1 against its key in every colour vision; [Keys](panel-widgets.md#keys)), and the canvas's text (`text`, `text_dim`) | #942; `header`, `knob_body`, and `canvas_dot` are first drawn by #944 and #943 |
| `canvas` | The canvas's own marks (`title_bar`, `text_bar`, `marquee`, `learn_armed`, `drop_target`, `part_focus`, `grip`, `port_label`, `cable_dim`, `veil`, `assignment_off_alpha`), and its metrics: the clock mark (`clock_mark`, a disc and two hands), the header's padding and its icon's gap and zoom edge (`header_pad`, `header_icon_gap`, `detail.icon`), the patch map's tile edge (`map.tile_edge`, 1 px, kind Rule), grid and its dots, header, port row and its hover and focus marks, jack and activity ring, the selected edge, the marks on controls, the controls' and the tile's radii, text sizes, level-of-detail thresholds | Colours #942; metrics #943 (jacks, the activity ring, the selected edge, the marks on controls, the controls' radii) and #945 (the tile, its radius, the port row and its marks, text sizes, level of detail) |
| `chrome` | The window's palette of [Palette tokens](#palette-tokens) and [Overlays](#overlays), and its metrics: bar heights, paddings, radii, spacings, rules, scroll bars, and the focus ring's width and gap (`chrome.focus.width`, `chrome.focus.gap`), which the canvas reads too | Colours and the focus ring's two tokens #942, since the focus ring's floor lands there; the other metrics #948 (Implemented, 2026-11-30) |
| `buttons` | The four role tables of [Role tokens](#role-tokens): each state's fill and text | #942 |
| `swatches` | The 8 user colours of FR-CANVAS-07 and the mix that makes their tints | #942 |
| `type_scale` | The interface's font family (ADR-0098), `small`, `body`, `control`, `heading`, `title`, `switch`, and the line height | #942 |
| `faces` | Each face kind's size, stroke, and marks | #946, #947 |
| `icons` | The nine [family icons](#family-icons), the warning and error triangles (`icons.warning`, `icons.error`, [The icons' path data](#family-icons)), the arrow on a drop's outline (`icons.drop_arrow`, [Selection and focus](#selection-and-focus)), the question mark of a module this build does not know (`icons.unknown`, [Module icons](#module-icons)), the inspector's pins (`icons.pin`, `icons.pinned`, [The inspector](#the-inspector)), the Outline's marks (`icons.submenu`, `icons.expanded`, [The sidebar](#the-sidebar)), their colour, stroke, and sizes | #944, #76 |
| `picture` | The sizes of the [picture of a patch](patch-library.md#the-picture): its squares, icons, gaps, and lines | ADR-0088 |

**Layout, not look** (navigator, 2026-12-02, #945 build reviews). Every geometry token is read one of two ways, and each way keeps what is drawn and what takes a press together:

- **From `DARK` at compile time:** the tile's bounds and the places its text and port marks take, which hit-testing, the auto layout, the clipboard, the control channel, the accessibility tree, and saved positions all read. They are the tile's grid, header, row, panel top, and padding (`canvas.tile`); its text sizes (`canvas.text`); the level-of-detail edges (`canvas.detail`); a port label's start and room (`Style::label_start`, `canvas.label_inset`, `canvas.clock_mark.space`); the jacks' sizes, corners, and Phase's hand (`canvas.jack`), with the activity and hover rings' places round them (`canvas.ring.gap`, `canvas.hover_ring.gap`), which the drawn jack, its press, the label's start, the row's box, and the badge's place all read; the badge's place (`canvas.badge`); the select popup's and the typed field's sizes (`canvas.select`, `canvas.typed_field`); and the port row's box that its hover outline and focus ring take (`Style::row_box`), so a label and its ring cannot drift apart; and a face's geometry, which its handles' presses, its labels' places, and its words' room read: the well's padding, the handle's size and target, the focus inset, the readout row, the legend's sizes, the minimum sizes (`faces.well.padding`, `faces.handle`, `faces.focus_inset`, `faces.readout_row`, `faces.legend`, `faces.min`), and every size, width, and ratio of the number line and the phase ring (`faces.line`, `faces.ring`, apart from their colours `faces.line.axis` and `faces.ring.track` and the zone's opacity `faces.line.zone_alpha`), so the room a ring or a label keeps and the width drawn in it are one value. The canvas reads them as constants or through `Style`'s functions called on `DARK`, never from the borrowed style, and a test checks that the scene's constants equal their tokens. So a style changes no tile's size or place, and moves no saved patch.
- **From the borrowed style, in drawing and hit-testing alike:** geometry inside a tile that only the canvas reads, so a restyle moves the mark and its press together. These are the header's padding, its icon's gap and size (`canvas.header_pad`, `canvas.header_icon_gap`, `icons.header`), the controls' geometry (`canvas.knob`, with the knob's press bands, and `canvas.controls`: the captions', faders', and ranges' places and sizes), and a cable's width and its least on screen (`canvas.cable`), which its hit test reads too.

Everything else is look and reads the borrowed style: colours, line widths (a jack's outline and its rings among them, and a response curve's lines), radii, and the shadow.

**Every token has a path and a kind.** One declarative macro in `kudelma-style`, `group!` (`group.rs`), defines each group's struct and a visitor for it together, so a field cannot be added without both. `Style::visit` calls a function once for every token with its path, its kind, and its value. The path is the group and the field, joined by dots: `roles.audio`, `surfaces.tile`, `canvas.jack.circle`. A nested group adds a part. A field that holds a list gives each item a path of its own, by its index (`canvas.marquee_dash.0`). Items with names are fields of a nested group instead, so their paths carry the name (`swatches.base.red`). This way the walk, the floors, and the export reach every item, and the field count test counts items. The kinds:

| Kind | What it is | Value |
|---|---|---|
| Colour | A colour, with its alpha | `Color` |
| Size | A length at 100% zoom, in logical pixels or world units: a text size, a height, an offset, a blur | `f32` |
| Spacing | Room between two things, or inside one: padding, a gap | `f32` |
| Radius | A corner radius | `f32` |
| Stroke | The width of a line that is a mark, which carries meaning: a jack's edge, the activity ring, a focus ring, an icon's line | `f32` |
| Rule | The width of a line that only separates, such as a panel's border or a divider | `f32` |
| Ratio | A number with no unit: an opacity, a mix, a line height | `f32` |
| Angle | An angle, in radians, such as a knob's sweep | `f32` |
| Duration | A time, in milliseconds, such as how long the pointer rests before a submenu opens. The export writes it as the format's duration, in `ms` | `f32` |
| Weight | A text weight | `Weight` |
| Icon | An icon's path data | two `&'static str` |
| Font family | A font family's name, such as the interface's, `type_scale.family`. The export writes it as the format's `fontFamily` | `&'static str` |

Tests walk every token, and the token export of [#949](https://github.com/brylie/LoomDSP/issues/949) writes the same walk to its file. *Why a declarative macro and not a derive:* a derive needs a procedural macro crate, which would be the crate's second dependency, and a `macro_rules!` list is enough to give each field a path.

**A colour made from tokens is a named function in `kudelma-style`, whose factor is a token or a live value.** The swatch tints (each swatch mixed halfway to white, `swatches.tint_mix`), a card's fill (`chrome.raised` at `chrome.card_alpha`), and the veil over a control that is out of use, such as one in an empty slot (`surfaces.tile` at the `canvas.veil` alpha) are functions such as `Style::swatches`, never a mix or an alpha written where the colour is drawn. Where the factor moves with the patch, the function takes it as an argument: a light's fill between `light_off` and `light_on` at its brightness, a meter's colour at its level, a scope trace fading with its age (`Style::light`, `Style::meter`, and the like). The mix itself, `mix`, lives in `kudelma-style` and is private to it, so no code outside the crate builds a colour.

**Where the values before #942 went.** Every colour has one path, so two values that shared a name before do not collide. No value changed in #942 unless the role table changed it.

| Before #942 | Now |
|---|---|
| `Palette::background`, `tile`, `tile_border` | `surfaces.canvas`, `surfaces.tile`, `surfaces.tile_edge` |
| `Palette::text`, `text_dim` (`#ECEEF2`, `#9AA0AD`) | `surfaces.text`, `surfaces.text_dim` |
| `Palette::title_bar`, `text_bar`, `marquee` | `canvas.title_bar`, `canvas.text_bar`, `canvas.marquee` |
| `Palette::selection` | `roles.selection`, so it turns white, where it marks a selection: a selected tile's outline, the marquee's edge, and the outline while a tile is resized. Two readers mark a control and take tokens of their own, so no control turns white: MIDI learn's armed outline (`canvas.learn_armed`) and the picked part inside a range (`canvas.part_focus`). #942 keeps today's orange in both; #943 gives them the values of [Marks on controls](#marks-on-controls) |
| `Palette::hover` (white) | Two rings: round the port under the pointer (`canvas.port_hover`, a white ring, which #945 replaced with the row's marks in `surfaces.control_edge` and removed, [Jacks](#jacks)) and round a control that would take a dragged output as an assignment (`canvas.drop_target`: white in #942, as today; the dashed orange ring of [Marks on controls](#marks-on-controls) from #943) |
| `Palette::control_track`, `control_edge`, `control_body` | `surfaces.control_track`, `surfaces.control_edge`, `surfaces.control_body` (`#3A3E47`, unchanged: the raised body of a toggle, a number box, a select box, and the typed value field). From #943 the knob and the XY pad take `surfaces.knob_body`, and the patch map's fill takes `surfaces.face_well` (E9; [Surfaces](#surfaces)) |
| `Palette::control_value`, `modulation`, `focus`, `warning`, `light_on`, `light_off` | `roles.value`, `roles.assignment`, `roles.focus`, `roles.warning`, `roles.light_on`, `roles.light_off`. One reader of `focus` is no focus: the grip that resizes a tile, filled in focus blue, takes `canvas.grip`: today's blue in #942, 1.5 px strokes in `#888E9A` from #943 ([Marks on controls](#marks-on-controls)) |
| `Palette::families` | `swatches.base`, kept for the user colours of FR-CANVAS-07. Since #944 no header, row, or mark reads a swatch: headers are neutral and a family shows by its icon |
| `SignalType::colour` | `roles.audio`, `roles.modulation`, `roles.pitch`, `roles.gate`, `roles.phase`, at the role table's new values. The function is removed (ADR-0054) |
| `style.rs`: `PANEL_FILL`, `TEXT` (`#E6E8EE`), `QUIET`, `ACCENT`, `RAISED`, `EDGE`, `ERROR_TEXT`, `SCRIM`, `HELP_SCRIM`, `MENU_SHADOW` | `chrome.panel_fill`, `chrome.text`, `chrome.quiet`, `chrome.accent`, `chrome.raised`, `chrome.edge`, `chrome.error_text`, `chrome.scrim`, `chrome.help_scrim`, `chrome.menu_shadow` (its colour, offset, and blur) |
| `style.rs`: `WARNING_TEXT` (`#F5A623`) | Removed with #948: a warning takes `chrome.error_text`, its word, and an outline triangle (#944) (designer, 2026-11-30, F2; [Status messages](#status-messages)). It was `chrome.warning_text` from #942 until then, so no colour stayed outside the definition |
| The inspector's word on a raised row, and a warning's or an error's text on a tile (new) | `roles.warning_text`, `#F09090`: `chrome.error_text` mixed a quarter of the way to white, the warning red's text tint, as `roles.phase_text` is Phase's ([Signal colours and shapes](#signal-colours-and-shapes)) |
| `style.rs`: `SELECTION` (`#7A5520`, behind selected text) | `chrome.text_selection`, apart from `roles.selection` |
| `style.rs`: `FIELD_EDGE`, `CONTROL_EDGE`, `SCROLLBAR_THUMB` (each `QUIET`) | Names in `style.rs` for `chrome.quiet`, as today |
| `style.rs`: `CARD_FILL` | `Style::card_fill`, from `chrome.raised` at `chrome.card_alpha` |
| `style.rs`: `PRIMARY`, `SECONDARY`, `DANGER`, `PLAIN` | `buttons.primary`, `buttons.secondary`, `buttons.danger`, `buttons.plain` |
| `style.rs`: `SMALL` to `TITLE`, `SWITCH`, `LINE_HEIGHT` | `type_scale` |
| `HintStyle::default` in `kudelma-ui` | Removed. The app fills the hover box from `chrome` |
| The grid dot in `canvas.wgsl` (white at 9%, `GRID_SPACING` 24 units apart, 30 since #945, a radius of 0.9 px, fading out below 8 px apart on screen) | `surfaces.canvas_dot`, `canvas.grid_dot_spacing`, `canvas.grid_dot_radius`, and `canvas.grid_dot_fade`, given to the grid's pipeline as its one instance, as the background fill's colour is. #942 does this, with today's values, so no dot moves. The radius and the fade are numbers inside the shader's arithmetic today (`0.9 * g.scale`, `8.0 * g.scale`), which the literal rule cannot see, so they are named here. The shader's `TAU` is a number of geometry, not of style, and goes on the behaviour list |
| The clock mark's colour (`clock_mark_colour` in `kudelma-canvas`: the family accent mixed halfway to dim text, at 80% alpha) | `Style::clock_mark(accent)` in #942; removed with #944 (2026-11-30), with `canvas.clock_mark_mix` and `canvas.clock_mark_alpha`: the mark is a disc in `surfaces.text_dim` with two hands in `surfaces.tile`, its sizes `canvas.clock_mark` ([What stays of the family colours](#what-stays-of-the-family-colours)) |
| A turned-off assignment's colour (the modulation colour at 40% of its alpha, in the canvas's overlay) | `Style::assignment_off()`, with `canvas.assignment_off_alpha` (0.4, kind Ratio) |
| `CABLE_OPACITY` (0.4, how far cables out of focus dim) | `canvas.cable_dim`, kind Ratio: the least a cable rests at, through `Style::cable_rest` ([Signal colours and shapes](#signal-colours-and-shapes), rule 11) |
| The family accent's mix toward the text in `kudelma-canvas/src/controls.rs` (`mix(module.accent, palette.text, 0.55)`: the meter bar from zero and the shape preview's line) | `Style::family_tint(accent)` in #942; removed with #944 (2026-11-30), with `canvas.family_tint_mix`: the meter bar from zero takes `Style::meter_neutral` ([panel widgets](panel-widgets.md#meter-on-a-display-value)), and the shape preview's line its output's signal colour ([What stays of the family colours](#what-stays-of-the-family-colours)) |
| The trace displays' two mixes in `kudelma-canvas/src/trace.rs` (`mix(light_on, text, 0.5)` and `mix(light_off, light_on, 0.7)`) | `Style::trace_bright()` and `Style::trace_dim()`, with `canvas.trace_bright_mix` (0.5) and `canvas.trace_dim_mix` (0.7), kind Ratio, in #942. `kudelma-style`'s `mix` is `pub(crate)`, so no code outside the crate can write a mix where a colour is drawn, and the compiler enforces it |

`#262B32` is the designer's value for the dots (D2). `surfaces.canvas_dot` is `#262B32`, beside the knob body, the other quiet surface.

**How the canvas reads it.** The canvas reads every colour and metric from the style its model borrows, `CanvasModel::style(&'a Style)`, `kudelma_style::DARK` unless a host sets another. The model takes the style's fingerprint once, when it is given the style. Its draw key holds the style by value, so a new style draws a frame, and the caches below key on the style too, so the frame it draws reaches every built tile, port, cable, knob, and trace.

**A new style reaches the GPU.** Each cached build, the geometry, the controls, the traces, and the modulation lines (`LinesCache`, the assignment lines, keyed on the scene, the overlay, the pin, the hover, the selection, and the matrix line), has a build key (`BuildKey`) that holds what it was built from: its generations and the style's fingerprint, the one number the model took, which the build carries in its key. A cache rebuilds when its key differs. Each build carries its key to the renderer, and the renderer uploads a build when its key differs from the key of what it holds (`needs_upload`), not when the scene's generation alone differs. Whether a build uploads is a pure function of the two keys, so it is tested with no GPU: the same key uploads nothing, a new generation uploads, and a new style with the same generations uploads. Pan, and a zoom within one level-of-detail step, still change neither key and write only the globals (ADR-0010).

**The scene carries roles, not colours.** A colour in the scene would be fixed when the app built it, so a new style could not reach it without a new scene. So the scene's views name a role, and the canvas turns the role into a colour from its style when it builds its GPU data: a port's `PortView::signal` and a cable's `CableView::signal` are a `SignalRole` (Audio, Modulation, Pitch, Gate, Phase), a `kudelma-style` type that `Style::signal(role)` turns into its colour; the patch map's lines are a `MapLineKind`, a signal's role or an assignment; a module's view names its family icon (`ModuleView::icon`), never a colour. A host that draws beside the canvas, such as the cable dragged over the window's panels, reads the model's style too (`CanvasModel::drawn_style`). The app maps a `SignalType` to its `SignalRole` (`signal_role` in `kudelma-app/src/scene.rs`, ADR-0054), and the patch map draws each cable in its canvas cable's role. A test builds one scene, draws it with `DARK` and with a copy of `DARK` whose role, knob, and trace colours differ, and checks that the ports, cables, knobs, traces, and assignment lines take the copy's colours and that the GPU data was uploaded again for the second.

**How the app reads it.** `style.rs` keeps the functions that build `kudelma-ui` looks (`focus_ring`, `check_look`, `scroll`, `select`, the dialog, field, link, row, and floating panel looks, the role tables), and every value in them comes from `kudelma_style::DARK`. Its constants stay as names for the definition's fields, such as `pub const SMALL: f32 = kudelma_style::DARK.type_scale.small;`, so call sites do not change. While there is one theme, the chrome reads the compiled `DARK`; the canvas already reads a borrowed style, so a theme chosen at run time reaches it with no change. `kudelma-ui`'s looks (`RingStyle`, `CheckLook`, `ScrollStyle`, `SelectStyle`, `HintStyle`, `Padding`, `ShadowStyle`) stay `kudelma-ui` types: `kudelma-style` holds their numbers, and `style.rs` builds them.

**The measures are library code.** `kudelma_style::measure` holds the WCAG 2.2 contrast ratio, CIE76 ΔE in CIE Lab, and the colour-vision simulations (Machado 2009, severity 1, in linear sRGB), as library code. Tests and the export use the same functions.

**The floors are data and tests.** `kudelma_style::floors` lists every floor of the table above: the tokens it binds (by path or by kind), its bound, the surfaces a colour is checked on, and its reason. No theme holds a floor, so no restyle can lower one. Each floor's test walks the definition and fails on any token that breaks it. Each bound is a number of its own in `floors`, never read from a theme's token: the jack's are the circle at least 12 px across, the diamond 13 tip to tip, the pill 8 × 14, and the square 11 on a side, so a test that compared a jack with its own token could not pass a smaller jack.

**Which roles are text.** The text contrast floor reads a list in `floors` of the roles drawn as text, each with the token its text takes: the editable value (`roles.value`, a value beside its control and in the inspector), Phase (`roles.phase_text`), and the warning (`roles.warning_text` on a tile or a raised fill, `chrome.error_text` on the app's panels). `roles.value`, `roles.phase_text`, and `roles.warning_text` are each checked at 4.5:1 on the canvas, the tile, and the face well; `chrome.error_text` is checked on the app's panels only, where the panels' pair test lists it, since it is 4.43:1 on the tile and a tile takes the tint. The other roles are marks only, checked at 3:1. Light off is never text: at 3.28:1 on the tile it is a mark, the ring of an unlit lamp, and it has no tint. A role joins the list in the change that first draws it as text, with its tint where it is under 4.5:1, and the gallery's check ([Token export and gallery](#token-export-and-gallery)) fails on a text run drawn in a role colour that the list does not name. A floor's test lands with the issue that first makes it true, because today's values break some:

| Floor | Its test lands with |
|---|---|
| Text contrast, mark contrast, role colours apart, the focus ring | #942 |
| Jack, activity ring gap, mark width | #943 |
| Text size on a tile, port row | #945, which brought `LABEL_SIZE` (9) and `ROW` (16) to 11 and 26 (`canvas.text`, `canvas.tile.row`) |
| A face's size, handle target | #946 |

The text size floor in the app's own widgets already holds and is tested by `the_type_scale_holds` in #942. The mark width floor applies to tokens of kind Stroke only: a rule, such as a menu's 1 px border, only separates, and is kind Rule. By the designer's rule (E6, open point 17), these widths are kind Stroke at 1.5 px: an off check box's edge (`chrome.check.border`, since #948), a text field's border (`chrome.field.border`, since #948), the knob's ring (`canvas.knob.ring`, since #943), the edge of an operated canvas control's body (`canvas.controls.body_edge`, #948: a number, a select, a toggle, a button, an XY pad) and the XY pad's live ring (`canvas.controls.xy_live_ring`, #948), and every other line in [Marks on controls](#marks-on-controls). The tile's edge (`surfaces.tile_edge`'s width, `canvas.tile.edge`), the row's hover outline, the jacks-only hover ring (`canvas.row_hover.width`, `canvas.hover_ring.width`), and the modulation lines' outlines (`canvas.modulation.pin_ring`, `canvas.modulation.end_outline`) are 1.5 px Strokes, since #945. A preview's live shape (`canvas.controls.live_shape_line`) is a 1.5 px Stroke, as its solid line (`canvas.controls.preview_line`) is, since [#282](https://github.com/brylie/LoomDSP/issues/282). These stay kind Rule, at 1 px: a menu's border (`MENU_BORDER`), a tag's border (`TAG_BORDER`), the panels' rules (`RULE`), a floating panel's border, a canvas display's box (`canvas.controls.edge`: a readout, a scope, a meter, a shape preview), and the light outline round a live value's dot (`canvas.controls.live_dot_edge`, 0.8 px). A new line is a Stroke unless it only divides space, and its token says which.

**The swatch tests live with the swatches.** The tests that each swatch has 4.5:1 with its text, that the swatches are ΔE 14 apart in four visions, and that each is ΔE 15 from the five reserved colours, are in `kudelma-style` (`colours/tests.rs`), over `swatches`, with the reserved colours `roles.value`, `roles.assignment`, `roles.light_on`, `roles.focus`, and `roles.warning`. So the [Module families criteria](#acceptance-criteria) stay true. They test the palette kept for user colours (FR-CANVAS-07): since #944 no header or row draws a swatch, and the test that a header uses its family's colour is replaced by `every_header_is_neutral`.

#### The literal rule

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#942](https://github.com/brylie/LoomDSP/issues/942), [#948](https://github.com/brylie/LoomDSP/issues/948), [#949](https://github.com/brylie/LoomDSP/issues/949)). Implemented with #942 (2026-11-30): the test, its fixtures, and the behaviour list. **Implemented with #949** (2026-12-02): no file is allowed a literal, so the test refuses every one outright, with no list of exceptions by file.

One test, `no_style_is_written_outside_the_definition`, reads the non-test sources of `kudelma-app`, `kudelma-canvas`, and `kudelma-ui`: every `.rs` and `.wgsl` file under each crate's `src`, leaving out `tests.rs`, files ending in `_tests.rs`, and files under a `tests` folder. It replaces `sizes_come_only_from_this_module` and lives beside it, in `kudelma-app/src/style/tests.rs`. *Why in `kudelma-app`:* the local check runs a crate's tests when that crate or one it depends on changes (ADR-0051), and `kudelma-app` is the one crate that depends on all three. In `kudelma-style`, a change to `kudelma-ui` alone would not run it. `kudelma-app/src/style.rs` is read too, more strictly: it names the definition's fields and builds looks from them, so the test refuses any number in it, in any call, constant, or expression, not only the kinds below.

**It proves it read the code.** The test fails if it found no `.rs` file under a crate's `src`, or no `.wgsl` file under `kudelma-canvas`'s, so a moved folder or a wrong path cannot make it pass by reading nothing. The scanner is a function of its own, with tests over small fixture strings: each refusal below catches its fixture, each allowed form passes (a token read, `Color::TRANSPARENT`, a 0 in a size argument, a constant built from another, a name on the behaviour list), and a call that rustfmt breaks over two lines is still caught.

The test refuses:

- **A colour built anywhere.** `Color::rgb`, `rgba`, `rgb8`, `rgba8`, a `hex(` call, `Color::WHITE`, `Color::BLACK`, and a `Color { .. }` or `wgpu::Color { .. }` literal with a number in a field. `Color::TRANSPARENT` is allowed: it paints nothing. A `Color { a: .., ..token }` is refused too: its alpha is a token, through a named function in `kudelma-style`. In a `.wgsl` file, a `vec4<f32>(`, `vec4f(`, or `vec4(` whose four arguments are all numbers is a colour written in the shader: a shader takes its colours from its instances or its globals.
- **A size in a call that takes one.** A number as the first argument of `.size(`, `text_size(`, `.radius(`, `.border(`, `.padding(`, `.spacing(`, `.min_width(`, `.min_height(`, `.max_width(`, `.max_height(`, or `Length::Fixed(`, on the call's line or, when rustfmt breaks it, the next. The colour of a `.border(width, colour)` is checked as a colour. The canvas's own constructors that take a size are on the same list, with the place of each size: `Shape::new` (its radius and its border width, as in `Shape::new(track, 1.5, ..)` in `controls.rs` today), `ArcShape::new` (its radius and thickness), and `Segment::new` and `Segment::with_width` (the width); so are `kudelma-ui`'s `Padding::symmetric` (both sizes), `Padding::all`, and `Quad::filled` (its radius). The canvas's arc shape is built only under the name `ArcShape`, since its plain name is also `std::sync::Arc`'s; a test holds that. A 0 is allowed in any of them, as `Color::TRANSPARENT` is: it draws no corner and no border.
- **A size in a struct's field.** A floating-point number, one written with a decimal point, given to a field whose name says a size, in a struct literal: `radius`, `width`, `height`, `size`, `text_size`, `line_height`, `border_width`, `offset`, `gap`, `spacing`, `dash`, `blur`, `min_width`, `max_width`, `padding`, `padding_x`, `padding_y`, and a `Padding`'s `top`, `right`, `bottom`, and `left`, such as `Quad { radius: 4.0, .. }`, which the canvas's typed value field writes today (`input/paint.rs`). These are the names that the three crates give sizes in struct literals today (2026-11-30: `style.rs`, `hint.rs`, the canvas's `input/paint.rs` and `input/map.rs`, `patch_map.rs`, `runtime_app.rs`); a new field that holds a size takes one of them, or joins the list in the change that adds it. A 0 or 0.0 is allowed, as above. A whole number is not read: the same names hold grid units and counts, such as a widget view's `width: 10` in grid units in `kudelma-app/src/scene.rs`, which are the panel's layout, not style. A non-style float in such a field, should one appear, goes on the behaviour list by file and field, as a constant does.
- **A number constant.** A `const` or `static` of type `f32` or `f64`, in Rust or in WGSL, or a WGSL `const` with no type, whose value starts with a number or a minus sign and a number. A constant built from another constant, such as `KNOB_RADIUS + 1.5`, is not refused by this rule, and a constant on the behaviour list is allowed.

**Behaviour constants are not style.** The test lists each by name in `kudelma-app/src/style/tests/behaviour.rs`, with its reason beside it, and a restyle cannot change them ([The style definition](#the-style-definition)). They fall in these kinds, for example: gestures (the knob drag throw `MIN_THROW`, 200 px; the arrow steps `ARROW_SHARE` and `ARROW_SHARE_FINE`; the fine drag `FINE_DRAG`; wheel lines `WHEEL_LINES`), hit slop (`CLICK_SLOP`, `DOUBLE_CLICK_SLOP`), the camera (`MIN_ZOOM`, `MAX_ZOOM`, the framing and reveal margins `FRAME_MARGIN` and `REVEAL_MARGIN`), measuring and signal thresholds (the activity threshold, meter ballistics, the spectrum's analysis), rendering details (the glyph atlas's subpixel `BINS`), and number tolerances (`SAME_POSITION`). `kudelma-app` alone holds about 50 number constants outside `style.rs` today, most of them measuring or timing; each is either in the definition or on the behaviour list, and the test holds the full list. Timings are `Duration`s, which the rule does not read. A new behaviour constant joins the list in the change that adds it, with its reason. **Each entry is a file and a name** (`kudelma-canvas/src/camera.rs`, `MIN_ZOOM`), so a name allowed in one file does not let a constant of the same name through in another, and an entry whose file no longer holds a constant of that name fails the test, so the list cannot keep a name that moved or went. *Why by name:* a name with its reason in one list is reviewed when it is added; a pattern would let a size in a constant's clothes through.

**What the test does not see.** A number inside an expression, such as `radius * 0.3` or `circle(centre, 6.5, ..)`, is arithmetic to the test, which cannot tell a halving from a size. Review catches those, and each issue that brings a part's metrics into the definition replaces them. So the test proves that no colour, no style call, and no number constant holds a style value outside the definition; it does not prove that no number in arithmetic does.

**No list of exceptions.** The test refuses every literal it reads in every file. While M2.5 moved each part's metrics into the definition, a list beside the test named the files still allowed size literals, with a count each that could only fall, and a CI step checked that no merge raised a count. The list is empty and gone, so the step had nothing to check and is gone too; the `main` ruleset requires only "CI success", which no longer waits on it. A file holds no style literal from its first commit.

`kudelma-ui`'s example programs are hosts that do not use Kudelma, outside `src`; they write their own looks and the test does not read them.

### Surfaces

**Status:** Implemented ([#942](https://github.com/brylie/LoomDSP/issues/942)): every surface is a token of `surfaces`, and a test pins the figures below. The knob body, the canvas's dots (`#262B32`), the patch map's fill, the header, and a face's well each draw from it.

The canvas's neutral surfaces. Ratios are by the WCAG 2.2 formula.

| Surface | Colour | What it is | Contrast |
|---|---|---|---|
| Canvas | `#1C1E23` | The background behind the tiles | |
| Tile | `#2B2E35` | A tile's body | |
| Tile edge | `#777D88` | The line round a tile with more contrast; the rest of a knob's arc and of a fader's or a range's track | 3.28 on the tile, 4.03 on the canvas |
| Face well | `#1E2025` | The area a face draws in, and a display; decoration | 1.20 on the tile |
| Well | `#1E2025` | A box a player reads or fills in: a number, a select list | 1.20 on the tile |
| Slot | `#15171B` | An empty step, and the track a readout's strip runs in | 1.32 on the tile |
| Cap | `#565C69` | A part a player takes hold of: a knob's body, a fader's cap, a range's handle, a button | 2.0 on the tile |
| Knob body | `#262A31` | An XY pad; decoration | 1.06 on the tile |
| Canvas dot | `#262B32` | The dots of the canvas grid; decoration | 1.17 on the canvas |

- **A shadow and the fill separate tiles.** A tile has no outline: its fill, a soft shadow, and a light line along its top edge set it apart from the canvas. Selection, focus, and hover draw their own edges, at 3:1 or more. When the system asks for more contrast, each tile has an outline again, `canvas.tile.edge` wide in `surfaces.tile_edge` (4.03:1 on the canvas), and nothing moves: the app draws with `kudelma_style::more_contrast()`, the dark style with `canvas.tile.outline` at 1 in place of 0 ([UI layer](ui-layer.md), section 2, rule 12). *Why:* the outline helped a player with low vision see where a tile ends, and the fill alone is 1.23:1.
- **Every role colour keeps at least its tile figure on the face well,** because the well is darker than the tile. Phase, the lowest, is 3.48:1 there.
- **Not drawn:** a border round the face well (1.06:1), a divider under the header (1.00:1), and a border round a header badge. A header badge, such as POLY, is plain `SMALL` text. The modulation badge beside an output keeps its pill ([modulation](modulation.md#seeing-assignments)).
- **The header's fill is the tile's own,** `#2B2E35`, the same for every family (rule 6 of Signal colours and shapes): the header is a row of the tile, set apart by its place, its icon, and its name.
- **Raised and sunk bodies.** A part a player moves or presses is raised: it is in `cap`, lighter at its top and darker at its foot, with a soft shadow under it. A part they read or fill in is sunk: it is in `well` or `slot`, with a shade inside its top edge. Neither has an outline. *Why:* the body tells the hand what the control wants before the eye reads it, and a line round every part is what makes a panel look busy. The shape stage draws both (`Shape::raised`, `Shape::sunk`), so no new shader runs.

### Shared measures

**Status:** Implemented, 2026-12-17 ([ADR-0093](../adr/0093-controls-share-one-set-of-measures.md)).

Every control takes its size from this list, in logical pixels at 100% zoom. *Why:* parts with the same proportions read as one set, and each is large enough to take hold of.

| Measure | Size | Used by |
|---|---|---|
| Grip | 32 | A knob's body, a fader's cap, a range's handle |
| Grip depth | 20 | A fader's cap, a range's handle |
| Track | 8 | Fader, range |
| Box height | 32 | Select list, number, button, step |
| Switch | 44 × 24 | Switch |
| Column | 56 | Knob, fader |
| Margin | 16 | A tile's sides and foot |
| Gap | a multiple of 4 | Everything: 4 or 8 inside a group, 16 between groups |
| Text | 14 | Every word and value on a tile |

- **Depth says what a part is for.** A part a player moves or presses is raised. A part they read, or fill in, is sunk. A part that only shows never looks like one to press.
- **Orange is a value the player set,** and nothing else on a face. In the window, orange marks the player's hand: a value they set, and the one main action of a view (Primary), which is never more than one. It is never a highlight, a selected row, a focus mark, or a hover (designer, 2026-12-19). One exception stands inside a module's picture: there a handle is orange only while the player points at it, drags it, or has chosen it ([The look of a handle](module-faces.md#the-look-of-a-handle)). In menus, lists, and the window the rule holds. A face has no Primary, so on a tile orange is a value alone.
- **A button or a switch.** A two-state button is for what a player presses while the music plays, such as mute and solo: raised when off, pressed in and lit when on. Its label moves down with the pressed body, so the label stays centred in the box that is drawn, on or off (module designer, 2026-12-19; `a_lit_buttons_letter_moves_down_with_its_body`). A switch is for a setting that is chosen and left, such as Loop.
- **A knob or a value.** Both are played and modulated alike: a value drags, a click types it, and a bar under it shows its modulation, as a knob's ring does. The choice follows what reads best ([ADR-0094](../adr/0094-a-plain-value-may-be-played-and-modulated.md)). A knob or a fader suits a control whose position says something at a glance among others. A value suits one whose number is what matters, with a symbol over it where the symbol can be a picture of what it changes. Where no symbol is clear, the word stays.
- **A link is drawn.** Where a row leads to a group of ports, a dotted thread in `control_edge`, 3:1 or more on the tile, joins the two, and neither has a number. The rows and the groups share one centre line, so the threads mirror each other.
- **Progress shows on the thing that plays,** such as an outline round the playing step.
- **A module is laid out as a whole,** after its parts are known: shared centre lines, shared edges, and nothing that says again what another part shows.

### Type scale

All text, in the app's widgets and on the canvas, is set in **Inter**, a font Kudelma bundles, so it measures the same on every platform ([ADR-0098](../adr/0098-the-interface-is-set-in-a-bundled-font.md); [UI layer, section 8, rule 6](ui-layer.md#8-text-input-and-ime)). Every digit is one width in all text (tabular figures, on the digits only), so a number that changes keeps its place, while a hyphen or a space in a word keeps its own width. The family is the token `type_scale.family`, of kind font family. A theme may name another family only once `kudelma-ui` bundles it, and a test holds the token equal to the family `kudelma-ui` registers.

The app's own widgets (toolbar, inspector, matrix, browser, help, dialogs, status bar) use five text sizes, in logical pixels, with nothing under 12 (Brylie, 2026-12-18, the app frame):

| Token | Size | Used for |
|---|---|---|
| `SMALL` | 12 | Table cells, row details, captions, a port's second line, the status bar's text |
| `BODY` | 14 | Running text, hover text, descriptions |
| `CONTROL` | 14 | Buttons, fields, pick lists, toggles, checkboxes, menu rows, tabs |
| `HEADING` | 16 | Section headings, the patch name |
| `TITLE` | 20 | Help and dialog titles |

*Why these sizes:* a tile's words are 14 px ([Shared measures](#shared-measures)), so the frame around the modules is not smaller, and 11 px failed "seen at a glance". The markers of toggles and checkboxes take one size from the same module (`SWITCH`, 14), so no size is written inline. Help's Markdown notes use the same scale: body 14, first-level headings 20, second- and third-level 16, code 12.

The canvas keeps its own text sizes in world units, the tokens under `canvas.text`, because tile text grows and shrinks with zoom. Every word and value on a tile is 14 px at 100% ([Shared measures](#shared-measures)).

### Button roles

| Role | Look | Used for |
|---|---|---|
| Primary | Orange fill, dark text, raised | The one main action of a view or dialog, such as Add module in the window or Use this licence in the licence chooser. At most one per view: the window with what is open in it is one view, and a dialog over it is another, so the Matrix's Create is Secondary. |
| Lit | Orange fill, dark text, sunk | A mode that is on, such as MIDI learn while learning: pressed in and lit, as a lit button on hardware. While the mode is off, the button is Secondary. |
| Secondary | A raised grey body with light text, as a module's button | Every other button. The default. |
| Danger | Red fill, dark text | Panic, and a dialog's answer that loses work or overwrites a file: Don't Save, Replace, and Quit anyway ([Dialogs](#dialogs)). |
| Plain | No fill, text only | Small inline actions such as the × that removes a row, and the breadcrumb's entries. |

Every filled role is drawn as a module's button is ([Shared measures](#shared-measures), [ADR-0093](../adr/0093-controls-share-one-set-of-measures.md)): raised while it waits and hovers, lighter at its top and darker at its foot, with a light top edge and a soft shadow, and sunk while a press is held: its pressed fill, one step from normal, shaded inside its top edge over the sink (3 px, `Relief::sunk`), with no shadow under it (designer, 2026-12-19). It has a 6 px corner and no outline. While its body is sunk, pressed or lit, its label and icon move down by the sink (3 px), so they stay centred in the sunk body; the box does not move (`a_sunk_body_carries_its_label_down`, `a_sunk_body_carries_its_icon_down` in `kudelma-ui`'s draw tests; designer, 2026-12-19). A coloured fill is kept for the one main action of a view, a danger action, and a mode that is on (Brylie, 2026-12-18, the app frame). A disabled button keeps its role's shape, flat and dimmed, so it reads as unavailable, not as another role.

#### Role tokens

**Status:** Implemented, M2 (Brylie's decisions of 2026-11-18); Lit added 2026-12-18 (the app frame). The colours are the style definition's `buttons` group; `style::PRIMARY`, `LIT`, `SECONDARY`, `DANGER`, and `PLAIN` are built from it, read through `style::Role`.

Each role has a look for each state a button can be in: normal, hovered (the pointer is over it), pressed (a press on it is held, by the pointer or by Space), and off (turned off). The tokens are ours, in the style definition's `buttons` group (`kudelma-style`), as `kudelma-ui-core` colours, and they are **the one source for every button**: `kudelma-ui`'s buttons read them. The states are named for what our buttons need. The values are set on the panel fill, `style::PANEL_FILL` (`#22242A`), one of the palette tokens below.

| Role | State | Fill | Text | Text on fill | Fill on background | Fill against normal |
|---|---|---|---|---|---|---|
| Primary | normal | `#F5A623` | `#2A1A00` | 8.31 | 7.65 | |
| Primary | hovered | `#F9C876` | `#2A1A00` | 10.87 | 10.01 | 1.31 |
| Primary | pressed | `#DC8D0A` | `#2A1A00` | 6.31 | 5.80 | 1.32 |
| Primary | off | `#5C4A2E` | `#CDBD9E` | 4.60 | 1.83 † | 4.19 |
| Lit | normal | `#F5A623` | `#2A1A00` | 8.31 | 7.65 | |
| Lit | hovered | `#F7B444` | `#2A1A00` | 9.28 | 8.54 | 1.12 |
| Lit | pressed | `#DC8D0A` | `#2A1A00` | 6.31 | 5.80 | 1.32 |
| Lit | off | `#5C4A2E` | `#CDBD9E` | 4.60 | 1.83 † | 4.19 |
| Secondary | normal | `#565C69` | `#ECEEF2` | 5.77 | 2.31 § | |
| Secondary | hovered | `#606674` | `#FFFFFF` | 5.75 | 2.70 § | 1.17 |
| Secondary | pressed | `#3A3F49` | `#ECEEF2` | 9.10 | 1.47 § | 1.58 |
| Secondary | off | `#33363E` | `#A8B0BF` | 5.54 | 1.28 † | 1.80 |
| Danger | normal | `#ED8787` | `#0E0E10` | 7.73 | 6.22 | |
| Danger | hovered | `#F5A3A3` | `#0E0E10` | 9.78 | 7.87 | 1.27 |
| Danger | pressed | `#D96464` | `#0E0E10` | 5.47 | 4.40 | 1.41 |
| Danger | off | `#5A3434` | `#C9ABAB` | 5.01 | 1.46 † | 4.26 |
| Plain | normal | none | `#E6E8EE` | 12.66 on the background | ‡ | |
| Plain | hovered | `#40444F` | `#E6E8EE` | 7.94 | 1.59 ‡ | 1.59 |
| Plain | pressed | `#50556A` | `#E6E8EE` | 6.02 | 2.10 ‡ | 2.10 |
| Plain | off | none | `#8E929C` | 4.98 on the background | ‡ | |

Ratios are by the WCAG 2.2 formula (`kudelma_style::measure::contrast_ratio`), against the panel background, for each state's fill at the middle of the button, where its label sits. The filled roles have a 6 px radius and no border; plain has neither. Each state also has its relief, in the same `buttons` group (Lit is sunk in every state but off, so an on mode always reads as pressed in): `shade` and `light` for a raised state (0.16 and 0.22 for the grey, as a module's button; 0.06 and 0.22 for a coloured one, so its dark label keeps its contrast at the foot) and `sink` for a sunk one (3 px).

- **One table, for the one theme.** The app has one theme, a dark one: the palette tokens in `kudelma-style` (below), with the panel fill `#22242A`. The tokens are set for that background and every ratio is measured on it. A light theme (FR-PANEL-06) needs a table of its own, checked the same way.
- **Text is at least 4.5:1 in every state** (WCAG 2.2, SC 1.4.3).
- § **The label identifies the button,** at 4.5:1 or more, so its raised grey body needs no 3:1 against the bar (SC 1.4.11 asks it of what identifies a control), as on a module ([ADR-0093](../adr/0093-controls-share-one-set-of-measures.md)). The body is set apart by its relief and its shadow instead of a line. Primary and danger keep 3:1 or more, since their colour also says what they are.
- **Each state stands apart from normal: our own rule.** For primary, secondary, and danger, the hovered fill is at least 1.1:1 against the normal fill and the pressed fill at least 1.3:1, and a pressed button also sinks and loses its shadow, so a press never rests on colour alone. Plain's hovered fill is at least 1.5:1 against the background it sits on, with pressed a further step. WCAG asks nothing of this. *Why:* a step most people cannot see is a lost state: a press would look like nothing happened.
- † **Off.** An inactive component is exempt from SC 1.4.3 and 1.4.11. Its text still meets 4.5:1, so a player can read what the button is before its hover text says why it is off, and its fill is dimmer than every turned-on state, so it reads as off without colour alone.
- ‡ **Plain** is identified by its text, which meets 4.5:1; its hovered and pressed fills are feedback, not what identifies it, so SC 1.4.11 asks nothing of them. Plain buttons sit on the stats bar and the breadcrumb, which paint no background of their own, so the panel background is what they sit on. Keyboard focus is shown by the focus ring, at 3:1 ([UI layer spec](ui-layer.md), section 6).
- **Closest to a line:** primary's off text, at 4.60:1, and secondary's hovered text, at 5.75:1. The token test pins every value in this table, so a change to any of them shows.
- **Hovered is lighter and pressed darker** than normal for every filled role, so the two can always be told apart.
- **The look a button shows:** off when it is turned off, whatever else holds; otherwise pressed while a press on it is held and the pointer is over it, or while Space is held on it; otherwise hovered while the pointer is over it; otherwise normal. Keyboard focus adds the focus ring to whichever look shows.
- **What else has a look of its own.** Menu items take `MENU_ITEM` (Overlay looks, below). The right panel's tabs (`tabs.rs`) and the browsers' rows have looks of their own and kept theirs. No text field, pick list, slider, checkbox, or radio uses a button style.

Tile and probe menus share a solid panel and the same row style. Menu text, including a disabled row, has at least 4.5:1 contrast with its fill. The edge of a row and the outline on hover or keyboard focus have at least 3:1 contrast. The panel edge also stands out against a tile and the canvas.

Check boxes take one look, `style::check_look`, which every `kudelma-ui` check box reads, so a box looks the same in every view:

| Part | Token | Contrast (WCAG 2.2, SC 1.4.11) |
|---|---|---|
| An off box's 1.5 px edge (`chrome.check.border`, kind Stroke, since it is a mark: [The style definition](#the-style-definition); [#948](https://github.com/brylie/LoomDSP/issues/948)) | `CONTROL_EDGE` (the quiet colour) | 3:1 or more against both panels |
| An on box's fill and border | the canvas's control value colour | 3:1 or more against both panels |
| An on box's check mark | the canvas background, dark | 3:1 or more against the fill |
| The focus ring around either | `focus_ring()` | 3:1 or more against both panels |

`style::tests::the_check_box_look_meets_contrast` checks each pair. The browser
shows each row's family as its icon, in `icons.colour`, at 3:1 or more on both
fills ([#944](https://github.com/brylie/LoomDSP/issues/944); [Family icons](#family-icons)).
Tile edges, inactive knob tracks, and unlit light markers keep at least 3:1
against their adjacent canvas or control fills.

### Switches

A switch turns one thing on and off at once. It is a track, `SWITCH` (14) high and twice as wide, with a round knob at its left end while off and at its right end while on, and a word or a name beside it. The on track is the accent colour, the off track the quiet edge colour, and the knob the panel's colour; each stands out from what is beside it at 3:1 or more (test). The knob's place says the state without colour. One function draws every switch (`kudelma-app/src/switch.rs`), from one set of colours (`SWITCH_LOOK` in `style.rs`):

- **The developer switches** in the stats bar, each with its name beside it.
- **The inspector's switch** for a parameter whose choice names are exactly Off and On, on the parameter's label line in the value column, with the state's own word, On or Off, beside it. Its row is 24 px high, the pointer target's floor. Its accessible name is the parameter's label and does not change with the state ([WAI-ARIA switch pattern](https://www.w3.org/WAI/ARIA/apg/patterns/switch/)).
- **A modulation card's on,** in the inspector and the Matrix: the track alone, since the source beside it says what it turns on, named "Modulation on" (designer, 2026-12-19).
- **The Matrix's Selected module only,** with its name beside it: a setting chosen and left.
- **A MIDI mapping's Invert** and **a sub-patch's Stereo spread** in the inspector, each with its label at the row's left.
- **In Preferences:** Show signal activity on ports, each MIDI input (named by its port), and each output's Send clock.

**A switch in a form** (designer, 2026-12-19): its label at the row's left, and the track at the right, in the value column with the selects and value boxes, so one reading line runs down the form, as on a desktop settings page. The whole row, label and track, is one control named by the label, as a labelled check box is: a press on the label toggles it too, and the row is the larger target (WCAG 2.2, SC 2.5.8; `the_mode_rows_draw_and_answer_clicks`, `stereo_spread_toggles_from_its_track_too`). Preferences' switches, a MIDI mapping's Invert, a sub-patch's Stereo spread, and an inspector parameter's Off and On (with its state word beside the track) sit this way (`switch::in_form`). A modulation card's unlabelled on stays at the card's start, since it heads the card, and the Matrix's Selected module only stays with its name beside it in the Matrix's header line.

**A switch or a check box** (the navigator's and the designer's ruling, 2026-12-19). One setting on or off that takes effect at once is a switch, wherever it is. A check box stays only where the player ticks several items of a list and the ticks then act together, as the patch library's licence filters narrow the list, and as a check item in a menu. A check box looks different, on purpose. *Why:* one control for one kind of setting reads more calmly than two, and desktop convention keeps check boxes for picking several items in a list. A switch says "this is on now", and a box in a list says "these are picked". *Why one look for each:* a player knows a switch at a glance, and it never looks like a choice of two names.


### Selects

A select shows a value the player chose, so it reads as the value box does: a sunk well, `surfaces.well` (`#1E2025`), shaded inside its top edge over `canvas.controls.well_shade` (3 px), with no outline. The value is in `surfaces.text` and the down mark in `surfaces.text_dim`, the sign that it opens. Under the pointer the well lightens one step, to `surfaces.well_hovered` (`#262A31`); open or focused, it has the focus ring. The label stays where it is in every state: only a press or a light sinks a body below its rest and drops its label. Every select of the window takes this look from `style::select()`: the inspector's, the Matrix's cells, Preferences', and the licence chooser's (designer, 2026-12-19).

- **Raised is for buttons only:** a part that does something when pressed. A select does nothing until a choice is made, so it is sunk.
- **On the canvas** a select takes the same rule: a sunk box one step deeper than what it sits on. On the tile it is in `surfaces.well`; in a face's title band, on the face's well, which is the well's colour, it is in `surfaces.slot` (`#15171B`, 1.10:1 on the face well), with the down mark at 6.84:1 and the value at 15.45:1 there. A box, not bare words, so it shows the size of its target and never reads as a title (designer, 2026-12-19). The Envelope's mode, the Transport's unit, and every face select are drawn so.
- **Hover differs by surface, on purpose.** In the window a select's well lightens a step under the pointer, as the window's rows and buttons change their fill. On the canvas it keeps the hover ring every control of the tile draws, so a select is not the one control that lightens there (designer, 2026-12-19). Each surface is consistent within itself.
- **The mark tells a select apart.** The well is no boundary at 3:1 on the panel (1.05:1), so the mark and the value carry it: the mark is 6.21:1 in the well and 5.49:1 hovered, and the value 13.30:1 and 11.76:1 (`a_select_is_told_by_its_mark`, `a_select_lightens_its_well_under_the_pointer`, `a_body_that_rests_sunk_keeps_its_label`). A text field has no mark, so a select never reads as one (#901).

### Text fields

A text field is sunk as a select is, in `surfaces.well` and shaded inside its top edge, and it also has a quiet edge: 1.5 px (`chrome.field.border`) in `FIELD_EDGE` (`chrome.quiet`), 7.12:1 on the panel. *Why:* a text field has a quiet edge, because it is the one control found only by its outline when empty. A select has its mark and a value box its number, but an empty field with no hint shows nothing else at 3:1 (SC 1.4.11), and the well is 1.05:1 on the panel. A hint is not the boundary: it goes when the player types, and helps only where it says something, such as "Type a tag, then Enter or comma". The edge also marks the one thing a player types into, as against what they pick or drag (designer, 2026-12-19). This keeps the outline rule of #463 with its reason; selects and value boxes, which #463 also outlined, have none. Every text field takes this look from `style::SunkField`: the inspector's, patch info's, Credits, the Matrix's filter, the module browser's search, Your patches' fields, and the licence chooser's. A refused field's edge is `INVALID_BORDER`, twice as wide in `ERROR_TEXT`.


### Dialogs

**Status:** Implemented (designer, 2026-12-19, the app frame). The question, help, Your patches, Preferences, the licence chooser, and the larger view share one look, `style::DIALOG`.

- **A raised surface:** the `RAISED` fill, with corners of 12 (`chrome.radius.dialog`), rounder than a menu's 8, as the larger surface, and 24 px of room inside on every side (`chrome.dialog.padding`). The title is `TITLE` (20 px).
- **Buttons at the bottom right,** 8 px apart (`chrome.button.spacing`): at most one Primary, on the right, and Cancel as Secondary just left of it. An answer that loses work or overwrites a file is Danger: Don't Save, Replace, and Quit anyway. So the strongest colour never points at a loss, and where there is no safe action, as in Replace or Quit anyway, the question has no Primary. In the save question, Don't Save stands apart at the left, so Cancel and Save sit together at the right ([files](files.md#asking-before-losing-work)).
- **Keys** follow the APG [Dialog (Modal)](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/) pattern: the focus stays inside, Escape cancels, and the focus goes back to what opened it. The highlight starts on the safe answer, so a stray Enter never loses work.
- **The inspector's chips** keep the dialog's fill with the small overlay corner (`style::CHIP`).

### The empty patch

**Status:** Implemented (designer, 2026-12-19, the app frame). A level that holds nothing the player added shows one centred line on the canvas: "Press A, or choose Add module, to add one.", in `BODY` (14 px) in `chrome.quiet`. With no module on the level it sits in the canvas's middle; with one, such as a new patch's Transport, it sits centred under the modules, 16 px below them (`chrome.space.section`), so it never covers one. Where the canvas has no room for the line under them, it sits 16 px above them; where it has room in neither place, the line is not drawn, and the canvas's description still says it. By the modules it is one line, moved in from a canvas edge so the whole line shows (`the_hint_by_modules_near_an_edge_stays_whole_inside_the_canvas`; `the_hint_goes_above_the_modules_or_nowhere_when_there_is_no_room_under_them`, `the_hint_of_a_new_patch_covers_none_of_its_modules`). Nothing added means no modules, or only the patch's Transport, which every patch has, and an audio output (`App::level_is_new`). A patch that shows one module on purpose, in the module view (`--module`) or on a module sheet, never shows the line, even when that module is the Transport or an audio output: the module is the point there, and the line would cover it (`the_module_view_never_says_how_to_add_a_module`). The line goes away with the first module the player adds. The canvas's node, "Patch canvas", has the same words as its description while the line shows, so a screen reader hears them too. With the sidebar closed as the app starts, this line is what a new player sees, not a form (`an_empty_canvas_says_how_to_add_a_module`, `an_empty_level_paints_its_hint_until_it_has_a_module`).
### Toolbar

The toolbar is one row, `chrome.toolbar.height` (40 px) high, on the panel fill. It has no rule under it: its fill parts it from the canvas. Its parts, from left to right:

- **The patch name,** at the heading size (16), with " •" after it while the patch has unsaved changes. A screen reader hears ", not saved" in words.
- **File ▾ and View ▾,** two menu buttons (WAI-ARIA APG [Menu Button](https://www.w3.org/WAI/ARIA/apg/patterns/menu-button/)): the word, then a chevron. A button is pressed in while its menu is open.
- **Undo and Redo,** icon buttons. Each is named by what it would do, such as "Undo Add Mixer", and its hover text adds the key: "Undo Add Mixer (Cmd+Z)". Turned off, it is named Undo or Redo, and its hover text says why.
- **+ Add module,** the toolbar's one Primary button, in the middle of the window.
- **MIDI learn and Hold note,** toggle buttons with fixed names. Each is lit while it is on ([Button roles](#button-roles)), and a screen reader hears it as pressed.
- **Panic,** Danger, 16 px after the toggles.
- **Sidebar,** an icon toggle at the right end, 16 px after Panic: a window with its right column marked. It is a secondary button pressed in while [the sidebar](#the-sidebar) is open, never lit, and a screen reader hears it as pressed. *Why not lit:* the sidebar is open for most of a session, and orange in the toolbar is kept for a mode that changes what the player's hands do, MIDI learn and Hold note; a view is a place, not a mode (designer, 2026-12-19). Its hover text gives its key: "Sidebar (Cmd+I)".

The two sides of Add module share the room equally, so Add module stays in the middle at every width. Groups are `chrome.toolbar.group_gap` (16 px) apart; buttons in a group, `chrome.button.spacing` (8 px). Every button is `chrome.button.height` (32 px) high.

The menus hold the commands a player needs less often:

| Menu | Items, with their keys |
|---|---|
| File | New (Cmd+N), Open… (Cmd+O), Open recent ▸, Browse library (Cmd+Shift+O); then Save (Cmd+S), Save as… (Cmd+Shift+S), Save to library (inside a sub-patch); then Preferences… (Cmd+,) |
| View | Panel, a check box item, on while the [Panel pane](panels.md#the-panel-pane) is open; Sidebar (Cmd+I), a check box item, on while [the sidebar](#the-sidebar) is open; then the patch map as three radio items: Map when needed, Map always, No map |

On Windows and Linux, Ctrl takes the place of Cmd. Open recent is turned off while the list is empty, and its hover text says why. A turned-off item keeps its place in the menu.

The toolbar is one tab stop with the APG [Toolbar](https://www.w3.org/WAI/ARIA/apg/patterns/toolbar/) keys: the arrows move between its buttons. Each button's hover text also shows while it has keyboard focus.

Inside a sub-patch, the breadcrumb sits under the toolbar: "Patch", then one entry per level, with "›" between them, each a plain button that opens its level ([sub-patches](sub-patches.md)). The toolbar and the breadcrumb take their heights from `style::TOOLBAR_HEIGHT` and `style::BREADCRUMB_HEIGHT`.

*Why menus:* a toolbar with every command in it read as a wall of equal grey buttons, and the actions a player reaches for while playing were lost among the ones used once a session (Brylie, 2026-12-18, the app frame). Each command keeps its key, and the menus list the keys, so a player learns them.

**The window's minimum size** ([#948](https://github.com/brylie/LoomDSP/issues/948); [#495](https://github.com/brylie/LoomDSP/issues/495), Part 3). The window has a minimum width and height. At the minimum width the whole toolbar fits in its one row, with Add module in the middle; a test checks it at the top level and inside a sub-patch. The minimum height leaves room for the toolbar, the breadcrumb, the status bar, and some canvas. So no toolbar button is ever cut, and Panic shows at every size the window can take. The patch name gives way first: it shrinks to `chrome.window.title_min` (120 px) and is cut, and its hover text, what a screen reader hears, and the window's title keep the whole name, so no name can push a button out. The minimum width is the toolbar's widest set, measured with the window's own typesetter on its first layout: the wider side twice, so Add module can stay in the middle, then Add module, the paddings and gaps, and the name at its least. It is never less than `chrome.window.min_width` (1200 px), the floor. The minimum height is `chrome.window.min_height` (300 px): the three bars, 96 px, and 204 px of canvas. Implemented with #948, 2026-11-30. *Why measured:* the labels' widths come from the font and from the words, which a translation changes, so a fixed number either cuts the toolbar on longer words or wastes room on shorter ones; the floor keeps the window from getting smaller than the layout is designed for. *Why:* with no minimum, a narrow window cuts the toolbar from the right: at 800 × 600 Undo, Redo, MIDI learn, and Preferences went, and at 640 × 480 Hold note and Panic too, so a player using the pointer loses the control that silences the patch.

### Knobs

**Status:** Implemented ([#943](https://github.com/brylie/LoomDSP/issues/943)): a knob's metrics are the `canvas.knob` tokens.

A knob is a raised body in `surfaces.cap`, a value arc in the editable-value orange (`control_value`), and a light pointer line in `surfaces.text` that marks the exact value, at 3:1 or more on the body (test). The value arc always shows a short orange start cap, even at its origin: the first 2% of the arc's sweep for a knob whose arc starts at its minimum, and a cap of that length centred on 0 for one whose arc starts from 0 ([An arc from zero](#knobs)). The pointer's angle marks the value, so the knob's position never depends on colour (NFR-UX-03).

**How it is drawn.** The body is a raised circle, 32 px across. The range is an arc in `surfaces.tile_edge`, the value an arc in `roles.value` over it, both the canvas's arc stage. The modulation range is a thinner arc outside them, and the focus ring is outside that, clear of the caption (`a_knob_focus_ring_clears_the_range_arc_and_the_caption`). The pointer is a box 2 px wide, from near the centre to the body's edge, turned to the value's angle with the shape stage's angle (`Shape::turned`, [How a jack is drawn](#how-a-jack-is-drawn)). A value past the end of the knob's range has a small arrow under the body, at that end of the arc, inside the focus ring. Every size is a token under `canvas.knob`. The pointer is part of the control buffer, so turning a knob rebuilds no tile.

**An arc from zero.** A knob whose span holds 0 inside it, and whose 0 means "no change", draws its value arc from the place of 0, not from its minimum: a pan, an offset, a tone tilt, a feedback, an EQ gain, a detune, a depth such as Depth and Offset's depth, or Macro on "-1 to 1". The arc runs one way for a negative value and the other way for a positive one, so it shows which way and how far the value has moved from rest. At 0 it shows the short cap there. A knob whose span starts at 0, or lies wholly on one side of it, draws from its minimum, and so does an absolute value whose span happens to hold 0, such as a note (Melody Chain's Lowest, Pitch Constant's Semitones) or a trigger level (Scope's Threshold): its parameter is marked with `ParamSpec::arc_from_minimum`. The place follows the selected [control range](control-ranges.md), so a Depth and Offset offset on 0 to 1 draws from its minimum and on -1 to 1 from the top. *Why "no change", not every span that holds 0:* the centred arc says "moved this far from rest", which is false for a note, where 0 is only middle C.

### Cable widths

A cable's stroke uses its compiled output width (FR-CANVAS-12). At 100%
zoom it is 2.4 units for a mono voice, 3.6 for a stereo voice, 4.8 for a
mono bundle, and 6 for a stereo bundle. At distant zoom each has a minimum
stroke in the same proportion. The inspector names the exact voice count
and stereo sides. The dashed stroke continues to mark an inserted
one-sample delay, and the signal colours continue to show the port types.

### Signal colours and shapes

**Status:** Implemented ([ADR-0052](../adr/0052-signal-colour-and-shape.md); [#942](https://github.com/brylie/LoomDSP/issues/942), [#943](https://github.com/brylie/LoomDSP/issues/943), [#944](https://github.com/brylie/LoomDSP/issues/944)): the role colours with their tests and pairs table, the jacks' shapes, and the neutral headers with their family icons. Measurements: [UI redesign research](../research/2026-11-ui-redesign.md#the-colour-roles-measured).

Colour belongs to signals and to state, never to a module's family. Every role has one colour and a second cue that is not colour (NFR-UX-03).

| Role | Token before #942 | Colour | Second cue | Contrast on canvas `#1C1E23` / tile `#2B2E35` |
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
| Warning | `warning` | `#E04F4F` (unchanged); text in `ERROR_TEXT` `#EB6B6B` on the app's panels, and in the tint `#F09090` on a tile or a raised fill | an icon and a word | 4.29 / 3.50 (`ERROR_TEXT` 5.44 / 4.43; tint 7.22 / 5.89) |
| Light on, light off | `light_on`, `light_off` | `#7CE08A`, `#777D88` (unchanged) | filled lamp, ring-only lamp; light on is also the ring of a port carrying signal | 10.23 / 8.34, 4.03 / 3.28 |

Rules:

1. **Five signal types, five colours, five shapes** (ADR-0007, ADR-0052). Colour is the main cue, and the shape is the second. A trigger is a Gate port, and a level is a Modulation port.
2. **Jack shapes.** Audio is a circle, Modulation a diamond, Pitch a pill, Gate a square, and Phase a ring with a hand. A cable's width already shows how many voices it carries (Cable widths), so a jack takes no ring for voices: a ring around a jack means only that the port carries signal (rule 9). **A cable has one colour from end to end,** its output's type, whatever type its input expects (designer, 2026-12-03; approved by Brylie, 2026-12-03). The input's jack keeps its own shape and colour, so a conversion shows once, at the jack. *Why:* a cable that fades between two colours seems to carry two types.
3. **Unpatched jacks are hollow, patched jacks filled.** Every jack's ring is at least 3:1 against the tile.
4. **Pink marks only a parameter being modulated:** the arc on a knob, the band on a face. It never colours a cable.
5. **White has two meanings, never on one element.** Inside a face it marks what is happening now. As an outline around a module or cable it marks the selection. A face never draws a white outline. No knob or handle is white, and a jack never fills white under the pointer: hover shows on the port's row ([Jacks](#jacks)).
6. **Headers are neutral.** A module's family shows by its name, a family icon, and its section in the module browser.
7. **Measured.** Every pair of role colours is at least ΔE 14 (CIE76) apart in normal vision and in protanopia, deuteranopia, and tritanopia (Machado 2009, severity 1, linear sRGB); the smallest today is 15.5. Every role colour drawn as a mark is at least 3:1 on the canvas and the tile, and text in a role colour at least 4.5:1, through a tint where needed.

8. **Orange is the handle in use or an editable value.** On a face, only what can be dragged or typed is orange (`control_value`), and a handle only while it is pointed at, dragged, or chosen. *Why:* a colour that is used everywhere stops pointing at anything.
9. **A patched port carrying signal has a ring in `light_on` green** (8.34:1 on the tile), measured as [panels](panels.md#signal-activity-on-ports) measures activity today: an output by its own signal, an input by the output that feeds it. An unpatched input reads its normal (ADR-0043) and shows no ring (Brylie's decision, 2026-11-28), even when the normal moves, such as a bar phase; its hover text names the normal.
10. **A scope's line takes the colour of the signal it shows,** not `light_on` (designer, 2026-12-03; approved by Brylie, 2026-12-03; [panels](panels.md#drawing-the-scope-trace)). An XY scope's line takes the colour of its horizontal signal ([panel widgets](panel-widgets.md#xy-scope)). *Why:* green means a light, the playing step, or a level.
11. **A cable at rest is quiet and still reads.** A cable on no hovered or selected module rests behind the tiles at `canvas.cable_dim` (40%), or higher where its colour would fall under 3:1 on the canvas (WCAG 2.2, SC 1.4.11), in whole hundredths (`Style::cable_rest`). Hover and selection bring a cable to full opacity and change no other cable. *Why:* the cables are the patch, so each must show in the first view; one opacity for every colour left a Phase cable at 1.63:1.

**Pairs drawn side by side** (designer, 2026-11-30, F9). Many role pairs are close in lightness, such as Modulation and Pitch (1.01:1) or the value orange and the focus blue (1.10:1), so in greyscale only a shape or a line tells them apart. With the role table's values, 27 of the 66 pairs of the twelve role colours have a luminance ratio under 1.5:1 (WCAG 2.2's formula). Every one is in this table, with where the two meet and the cue that tells them apart there:

| Pairs (luminance ratio) | Where they meet | The cue that is not hue |
|---|---|---|
| Modulation and Pitch (1.01), Audio and Gate (1.13) | Jacks in one tile, cables that cross | The jack's shape (rule 2) at each end of a cable; a port's hover text names its type |
| Audio and light on (1.07), Gate and light on (1.21) | A patched jack and its activity ring | The ring is a line 2 px outside the jack, the jack a fill or an outline of its own shape |
| Phase and light off (1.07) | A Phase jack beside an unlit lamp | The lamp is a plain round ring; the Phase jack has its hand |
| Pitch and editable value (1.29), Modulation and editable value (1.30), Audio and editable value (1.33), Gate and editable value (1.499) | A jack or a cable beside a knob; the response curve, in the Audio colour, with its handle, orange while in use | The value is a knob's arc and pointer, or a face's handle, a solid round mark on the curve; a signal is a jack of its own shape, a cable's strip, or a curve's line |
| Pitch and focus (1.17), Modulation and focus (1.18), Audio and focus (1.46) | A focused port row beside its jack; a focused tile among cables | The focus ring is a box with corners and a gap round what it marks, and stops 2 px short of the jack's activity ring; a jack is its own shape, a cable a strip |
| Modulation and assignment (1.09), Pitch and assignment (1.10) | A modulation badge beside an output's jack; an assignment's line over cables; a preview's live shape over its line | An assignment is the badge's pill with its count, a knob's outer arc, a face's band, or a thin dashed line; a jack is its own shape, a cable a solid strip, a preview's own line solid |
| Phase and warning (1.14), Modulation and warning (1.47), Pitch and warning (1.49) | A warning on a tile beside its jacks and cables | The warning's icon and word |
| Gate and selection (1.25), Audio and selection (1.41) | A selected cable inside its white edge; a selected tile's edge beside its jacks | The selection is an outline on both sides of the cable or round the tile; the cable is the strip inside it, and a jack is a shape of its own on the edge |
| Editable value and focus (1.10) | The picked part of a range beside its other handle; a focused knob | The picked part's 1.5 px ring ([Marks on controls](#marks-on-controls)); the focus ring is a ring with a gap, the value a fill or an arc |
| Editable value and light on (1.24) | A knob beside a lit lamp | The lamp is a filled circle; the value is an arc and a pointer |
| Editable value and assignment (1.41) | A knob's value arc and its assignment arc | The assignment arc sits outside the value arc (rule 4) |
| Assignment and focus (1.29) | A focused knob with an assignment | The focus ring is a closed box with a gap round the whole control; the assignment is an arc over its depth only, outside the value arc |
| Assignment and warning (1.36) | A modulated knob whose value field refuses its text; an inspector row with a warning beside a modulation line | The warning's word, its border round the field or the row, and in the inspector its icon; the assignment is an arc or a line |
| Assignment and light off (1.44) | A modulated knob beside an unlit lamp | The lamp is a closed ring; the assignment is an arc over the depth only |
| Focus and light on (1.37) | A focused port row beside its jack's activity ring | The focus ring is a box with corners round the label, 2 px clear of the activity ring, which is a circle round the jack |
| Selection and focus (2.06, over 1.5 but close) | A selected, focused tile | The selection is the element's edge, the focus a ring with a gap outside it ([Selection and focus](#selection-and-focus)) |
| Warning and light off (1.06) | A warning beside an unlit lamp | The warning's icon and word |

A test computes the luminance ratio of every pair of role colours from the definition, and fails on a pair under 1.5:1 that this table does not name; the table's pairs are data beside the test, each with its cue. So a restyle that brings a new pair under 1.5:1 fails until its row is written, and a new place where two roles meet joins its row in the change that draws it.

*Why:* audio and warning shared a red, Pitch sat beside the value orange, and family headers competed with cables for the same hues. A player asks first what a cable carries, and the family is easy to find by name.

### Jacks

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#943](https://github.com/brylie/LoomDSP/issues/943): the jack, its fill, and its activity ring; [#945](https://github.com/brylie/LoomDSP/issues/945): the port row's marks, the jacks-only hover ring and its target, and where the activity ring drops, since the rows and the steps are #945's). #943's part is Implemented (2026-11-30), with the port's words: its accessible name and its hover text say its type and whether it is connected. #945's part is Implemented (2026-12-02): the 26 px rows give each jack's activity ring its room, at least 3.4 px between two square ports' rings; the row's marks are `row_marks` in `kudelma-canvas/src/input/overlay.rs`, on `Style::row_box`. A port of an unknown module, whose descriptor is missing, has no type: it draws the circle, hollow, in `surfaces.text_dim`, so it reads as none of the five types. The patch map's assignment lines take `roles.assignment`, as the canvas's do, not the Modulation signal colour.

A jack is drawn at its shape's own size at 100% zoom, measured at its outside edge, stroke included: 12 px for the circle ([How a jack is drawn](#how-a-jack-is-drawn)). It shows four things, and only these:

| What | Cue |
|---|---|
| Signal type | Its colour and shape (rule 2) |
| Patched | Filled; an unpatched jack is hollow (rule 3) |
| In use | A hollow jack that its module does not use as it is set, as an input past Count, is drawn in `surfaces.text_dim`, in its signal's shape. With a cable it is filled in its signal's colour ([module faces](module-faces.md#the-lamp-column), Past the count) |
| Carrying signal | The activity ring: a 1.5 px circle in `light_on`, 2 px outside the jack where the gap is smallest, so 19 px across round a circle and wider round the other shapes (rule 9) |

- **Hover and keyboard focus belong to the port's row,** the 26 px row that is the port's pointer target ([Module anatomy](#module-anatomy)), never to the jack. *Why:* five states on one 12 px mark cannot be read at a glance, and the row has room for two more.
- **Hover** outlines the row with a 1.5 px line in `control_edge` (4.13:1 on the tile) and brightens the port's label to `surfaces.text` (`#ECEEF2`): the text colour, not the selection white, `roles.selection` (`#F4F6F8`) (designer, 2026-11-30, F3). The jack does not change, and no background lightens. *Why:* a hollow jack that filled white under the pointer would read as patched, and white means only "now" and "selected".
- **Keyboard focus** is the focus ring, drawn inside the row's bounds, 2 px in from its edge, so it never covers the row above or below; the label brightens to `surfaces.text` as on hover. With hover too, the hover outline sits 1.5 px inside the ring (designer, 2026-11-30, F1). The ring goes round the port's label and stops short of the jack's activity ring, so the jack keeps its own marks: its fill, its shape, and its activity ring are never crossed by the focus ring (navigator, 2026-11-30; [open point 20](#open-points)). *Why:* inside a 26 px row the ring leaves 18 px clear, and an activity ring is 19 to 22.6 px across, so a ring round the whole row would cross it. The ring is still the outermost mark of what it marks, the row ([Selection and focus](#selection-and-focus)). *Why:* port rows touch, so a ring outside one would draw over its neighbour.
- **Two dim circles.** An unused Audio jack looks the same as a port of an unknown module: a hollow circle in `surfaces.text_dim`. The tile tells them apart, since an unknown module's says that the module is missing, and so do the words.
- **The words match the marks.** A port's accessible name and its hover text say its type, whether it is patched, and, for an unpatched input, what it reads (its normal, ADR-0043). So a screen reader gets the facts the jack shows.
- **Hover in the header-and-jacks step,** where the row is not drawn, is a 1.5 px ring in `control_edge`, 2 px outside where the activity ring sits: 26 px across round a circle, 27 round a diamond, 28 round a pill, and 29.6 round a square, which the designer rounds to 30 ([How a jack is drawn](#how-a-jack-is-drawn)). It is a mark only: the row stays the port's pointer target at every step, since hit areas never change with zoom (round G, G2; Brylie, 2026-12-02, "Row stays the target"). No hover mark is white: white means only "now" and "selected" (rule 5).
- **Zooming out,** the activity ring is the first mark a jack drops: it is not drawn at the header-and-jacks step ([Level of detail](#level-of-detail)).

#### How a jack is drawn

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#943](https://github.com/brylie/LoomDSP/issues/943); the jacks-only hover ring, the port row's marks, and the pointer targets at the header-and-jacks step with [#945](https://github.com/brylie/LoomDSP/issues/945)). The jacks and the activity ring are Implemented with #943 (2026-11-30): `Style::jack_size`, `Style::activity_ring`, and `Style::hover_ring` in `kudelma-style`, the jacks in the scene's geometry (`gpu.rs`), and the ring in the overlay. Sizes from the designer's round 2 (E3, E4, E1; JacksIcons, redrawn 2026-11-29).

Every size is at 100% zoom and **measured at the outside edge, stroke included** (E3). Each shape's size is a token of its own under `canvas.jack`, beside the jack's stroke (`canvas.jack.stroke`, 2 px). The canvas's shape stage draws a box's border inside the box, so each box below is the jack's outside size.

| Jack | Outside size (token) | Drawn with the canvas's shape stage | Farthest outside point from the centre |
|---|---|---|---|
| Audio | A circle 12 px across (`canvas.jack.circle`) | A box 12 × 12, radius 6 | 6 |
| Modulation | A diamond 13 px from tip to tip (`canvas.jack.diamond`) | A square 9.8 px on a side, radius 1, turned 45°, so its tips are 13 px apart | 6.5 |
| Pitch | A pill 8 px wide and 14 px high (`canvas.jack.pill`) | A box 8 × 14, radius 4 | 7 |
| Gate | A square 11 px on a side (`canvas.jack.square`) | A box 11 × 11, radius 1 | 7.78, the corner of the 11 px square, taken as sharp so the ring never comes closer |
| Phase | The circle, and a hand (`canvas.jack.hand`) | The Audio box, and a box 2 px wide, radius 1, from 1 px below the centre to the outline's inner edge, 4 px above it | 6 |

**The rings are worked out, not stored** (E4, E1). Each follows from the jack's farthest outside point `r` and two tokens per ring, so a restyle that changes a jack moves its rings with it, and no ring size can drift from its jack:

- **The activity ring** has an outer diameter of 2 × (`r` + `canvas.ring.gap` + `canvas.ring.width`), with the gap 2 px and the ring 1.5 px. So the gap is 2 px where it is smallest, whatever the shape: 19 px round a circle and the phase ring, 20 round a diamond, 21 round a pill, 22.6 round a square. It is a box of that size with no fill, a radius of half its size, and a 1.5 px border in `light_on`.
- **The jacks-only hover ring**, at the header-and-jacks step, sits `canvas.hover_ring.gap` (2 px) outside where the activity ring is, and is `canvas.hover_ring.width` (1.5 px) wide in `surfaces.control_edge`: its outer diameter is the activity ring's plus 7 px. So it is 26 px round a circle, 27 round a diamond, 28 round a pill, and 29.6 round a square, which the designer gives as 30. It is a mark only: the port's pointer target is its row at every step. These sizes are logical pixels at 100% zoom, as every floor is. The ring's width stays 1.5 px on screen at every zoom ([Selection and focus](#selection-and-focus), On screen at every zoom). It is drawn only under the pointer, from the overlay buffer.
- `Style::activity_ring(shape)` and `Style::hover_ring(shape, px)` in `kudelma-style` give these sizes (`px` is one screen pixel in world units, 1 at 100%, so the hover ring's gap and width stay screen pixels at every zoom), and the floors' tests read them: the gap at least 2 px, and the ring 1.5 px, for every shape.

**The port row's marks** ([#945](https://github.com/brylie/LoomDSP/issues/945); designer, F1 and F3, 2026-11-30). A port's row is its side's half of the tile's 26 px row: an input's runs from the tile's left edge, where its jack sits, to the tile's middle, and an output's from the middle to the right edge, so an input and the output beside it in one row each have a row of their own. All three marks are boxes with no fill, from the overlay buffer, so hover and focus never rebuild a tile, and **all three take one box, worked out by one formula** (navigator, 2026-11-30, from the designer's F1 and open point 20):

- **Across the row,** from 2 px below the row's top to 2 px above its bottom.
- **Along the row,** from the outer edge of the jack's activity ring plus 2 px, `canvas.ring.gap`, to the row's far edge less 2 px: for an input, from the jack's centre plus the activity ring's radius plus 2 to the tile's middle less 2; for an output, the same, mirrored. The activity ring's outer edge is worked out from the jack's shape ([the rings](#how-a-jack-is-drawn), above) whether or not the ring is drawn, so the box does not move when a signal starts or stops.
- **The label stays inside the box.** A port label that grows inward into empty space on its row ([panels](panels.md#labels-and-hover-text)) stops at the focus ring's inner edge, 4 px short of the tile's middle, in place of today's "never past the middle of the tile", so no mark crosses its text.

| Mark | Where | Tokens |
|---|---|---|
| Focus ring | The box: its outer edge on the box, 2 px wide, drawn inward, in `roles.focus`, with the row's corners less 2 | `chrome.focus.width`, `chrome.focus.gap` (the same tokens as every focus ring) |
| Hover outline | The same box, 1.5 px wide, drawn inward, in `surfaces.control_edge` | `canvas.row_hover.width` (1.5, Stroke) |
| Hover outline with focus | 1.5 px inside the focus ring's inner edge: the box less 3.5 px on every side | `canvas.row_hover.width` |

So a focused row keeps 18 px clear inside its ring, 26 less 2 × (2 + 2), and 12 px inside the hover outline when both show, 26 less 2 × (5.5 + 1.5), for an 11 px label. The label brightens to `surfaces.text` under hover and under focus; the jack does not change. Neither mark crosses the jack's activity ring: the box starts 2 px past it, so the ring goes round the label, and the jack keeps its own marks (navigator, 2026-11-30; [open point 20](#open-points), settled). The designer's board draws the ring the row's full width with the jack over it; this formula keeps the jack clear, and the designer sees it in the send-back screenshots. A test draws a focused and hovered row for every jack shape, carrying and not, input and output, and checks each mark's box against the formula, within 0.5 px.

- **Hollow and filled.** A hollow jack is the box with no fill and a 2 px border in its type's colour; a filled jack fills it in that colour. The Phase hand is the type's colour on a hollow jack and the tile's colour on a filled one, as the board draws it.
- **No new shader stage.** The shape stage in `kudelma_ui::paint::SHADER` (`paint.wgsl`) already turns a box about its centre: its fourth parameter is an angle, which painted line segments use today (`Shape::segment` in `kudelma-ui/src/paint/plan.rs`). So the diamond needs only a public way to build a turned box (`Shape::turned`), and every jack is one or two instanced boxes whose fragment shader runs only inside their own quads. Nothing new runs over the whole window, and `canvas.wgsl` does not change for the jacks.
- **Where it is drawn.** The jack is part of the scene's geometry, rebuilt when the scene changes; patched and unpatched change only with cables. The activity ring and the hover ring are drawn from the overlay buffer, as the activity ring is, so a port starting or stopping a signal, or the pointer moving, never rebuilds tiles ([panels](panels.md#signal-activity-on-ports)).

**Pointer targets on screen at the header-and-jacks step.** A port's target is its row at every step, 26 px high in logical pixels at 100% zoom, as every floor is. But that step exists only farther out than the Reduced step, where port labels are under 7.5 px on screen, so below 7.5/14 of 100% (about 68%), and the targets scale with the zoom: a 26 px row is under 18 px on screen there, and shrinks as the canvas zooms out. What holds at that step:

- **The equivalent exception of WCAG 2.2, SC 2.5.8 (Target Size, Minimum) applies:** the same function is available another way that meets the criterion. Every port is reached without the pointer: a screen reader's Focus and the canvas's keys reach a port's node, the outline's connection rows and `[` and `]` follow cables port to port, the cable picker (C) makes a cable from the keyboard ([canvas accessibility](canvas-accessibility.md#patching-by-keyboard-agreed-524)), and the patch map finds any module. Zooming in to the default zoom brings back the port rows, their labels, and their marks, and Cmd+0 gives 100%, where a row is 26 px ([Default zoom](#default-zoom)).
- **The on-screen minimum stays:** round its jack, where the row does not reach outside the tile, a port's hit radius is never under 7 screen pixels, 14 across, at any zoom, and never more than a quarter of a tile's width (`hit_radius` in `kudelma-canvas/src/input.rs`: `PORT_HIT_RADIUS.max(PORT_MIN_PX / zoom).min(TILE_WIDTH * 0.25)`, where `PORT_HIT_RADIUS` is half a row). `PORT_MIN_PX`, 7, is a behaviour constant on the literal rule's list, since it is how far a press reaches, not a look. The header is the tile's handle at every step.

### Selection and focus

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#943](https://github.com/brylie/LoomDSP/issues/943), [#948](https://github.com/brylie/LoomDSP/issues/948)). The canvas's part is Implemented with #943 (2026-11-30): the white edge on a selected tile, the edge on a selected cable (drawn for the cables the app names; no gesture selects a cable in M2.5), the tile's focus ring for a tile the keys or a screen reader reached (`CanvasModel::focused_tile`), and every ring and edge at its token's width on screen.

- **Selection is the element's own edge,** drawn 2 px wide in selection white: a selected tile's edge turns white, and a selected cable is outlined in white along its length.
- **Focus is a 2 px ring in focus blue, with a 2 px gap outside the element's edge.** When the element is also selected, the ring sits outside the white edge. A tile shows it in M2.5. A cable takes no keyboard focus in M2.5, so its ring is specified here for when cables become focus stops, which is outside M2.5.
- **Focus is always the outermost mark of what it marks,** and never draws over a neighbour (designer, 2026-11-30, F1). Nothing of that element is drawn outside its focus ring. Where the element touches its neighbours, as a port row does, the ring goes inside the element's bounds ([Jacks](#jacks)).
- **Where a dragged tile will land** has a dashed outline, 2 px wide in selection white with the marquee's dashes, on the landing's own edge ([free places](free-places.md#dragging)). It shows only while the tile is over a place that is not free. *Why dashed:* the dragged tile has the solid edge at the same time, so the two differ in shape.
- **An item of a panel in Edit** ([panels](panels.md#edit)) has three marks that differ in shape. Every widget and label on screen has a dashed outline, 1.5 px in `control_edge`, with its dashes fixed and at most 12 on a side, longer as the side grows. A frame has no dashes: its own border is its mark, and its selected edge is 2 px outside it. A widget's outline goes round its own text as well, with its outer edge 4 px outside the text, so it is 2 px or more clear of every letter, and a label's outer edge is 4 px outside its box. No mark crosses a text: where another item's is in the way, the mark has a gap that leaves 2 px round that text. *Why a limit:* the overlay is built for every frame drawn, and a panel can have 256 labels. A selected item has the 2 px edge in selection white and a filled 6 px square outside each corner, except where it would cover a text. The focused item has the focus ring, outside the squares. The meter that a highlighted menu item names has the marks of a selected item. The item whose menu is open has the 2 px edge with no squares, so it does not look selected, and a selected one keeps its squares. All are drawn from the overlay buffer, so a selection rebuilds no tile. Their widths are screen pixels at every zoom, and their tokens are in `canvas.panel_edit`. The place a drag [exposes](panels.md#adding-and-removing) onto has a fourth mark: a solid outline `canvas.panel_edit.drop` (2 px) wide in `control_edge`, with no squares, and a filled arrow (`icons.drop_arrow`, `canvas.panel_edit.drop_arrow` (12 px) a side) just outside its top-left corner, with its point on the corner, pointing into the place. Round an item that is exposed already, the outline is `canvas.panel_edit.drop_clear` (3 px) outside the item, selected or not, so it never lands on the item's selected edge. The outline and the arrow are painted last, over the ghost's dashes, in `control_edge`, each on a ring in the panel's fill: under the outline, a line `canvas.panel_edit.drop_ring` (2 px) wider than it, so 1 px shows on each side; under the arrow, its own shape with a line `drop_ring` wide on its edge, so 1 px shows round it. *Why:* the ghost's dashes are in the same colour, and without the ring the arrow would read as a corner of the ghost. The ghost of the dragged control is its box at its size at the pane's zoom: a fill of `control_body` at `canvas.panel_edit.ghost` (60%, `Style::ghost_fill`), the dashed outline, and its label. It is not information, so it has no floor. It leaves the pointer visible. It may cover the labels under it, and a focus ring under it is dimmed while the drag lasts. These two are not drawn from the pane's overlay buffer, as the other marks are: the window's frame draws them above every panel, the ghost first and the outline over it, so the ghost never hides the outline. The outline is cut to the pane, and its width is screen pixels at every zoom. The floors check the outline and its arrow at 3:1 on what is under their ring: the panel's fill, which is a frame's fill too, and the ghost over the panel (`Style::ghost_on_tile`, a surface made from tokens that the uses table names as `made.ghost_on_tile`). The ring handles everything else that can be under them, such as dashes, a frame's border, or a control's body, so those need no rows of their own. The ring and the selected edge are not checked against each other: they differ by place, with the gap between them, as above.

*Why:* the selection white and the focus blue are only 2.06:1 apart, so they must differ by place as well as by colour. A player who sees neither colour well still tells them apart: the edge is on the element, and the ring is outside it.

**How they are drawn**.

- **A tile.** The tile's own edge, drawn with the tile in the scene's geometry, is in `tile_edge`, 1.5 px (`canvas.tile.edge`, kind Stroke, a mark). It goes round the whole tile: the header and a face's well (`faces.well.inset`) are drawn inside it, and a header in the tile's own fill is not drawn at all. The edge becomes 2 px in `roles.selection` while the tile is selected. Selection changes only the selection, never the scene, so the selected edge is drawn from the overlay buffer over the tile's edge, as the selection outline is today (`input/overlay.rs`), and no tile is rebuilt. Once the token's width on screen is thinner than the tile's own edge, the white edge takes the tile edge's width instead, so it covers that edge whole and no grey shows inside it. The focus ring is a box with no fill and a 2 px border in `roles.focus`, 2 px outside the tile's outer edge, with corners that follow the tile's: radius the tile's plus 4.
- **A cable.** A selected cable is drawn over wider strips of the same curve, in the overlay: the focus ring's blue (only when focused), then a strip in the canvas colour for the gap, then the white edge, then the cable itself on top. Each is the cable strip the canvas already draws, wider than the one above it by twice its own width. The white edge is `canvas.selection.edge`, 2 px on each side of the cable, the same one token as a tile's selected edge (E5); the gap and the ring are the focus tokens, 2 px each. So the white strip is the cable's width plus 4, the gap's strip plus 8, and the ring's strip plus 12.
- **The widths are tokens:** `canvas.selection.edge` (2 px, kind Stroke, one token for tiles and cables, E5) and `chrome.focus.width` and `chrome.focus.gap`, which the floors bind (focus ring 2 px with a 2 px gap). The canvas and the runtime's ring read the same two focus tokens (UI layer, section 6, rule 3).
- **On screen at every zoom** (accessibility, plan review round 2). The canvas's rings and edges keep their token's width in screen pixels at every zoom, as the marquee's border does today (its width is the token over the zoom), so zooming out never thins them under their floor: a tile's focus ring and its selected edge, a cable's white edge and its gap and ring strips, the port row's focus ring and hover outlines, a face's and a handle's focus ring ([module faces](module-faces.md#a-face-as-a-focus-stop)), the picked part's ring, the armed and drop-target outlines, and the jacks-only hover ring. Every one of them is drawn from the overlay buffer, which is built for every frame drawn, as today's focus ring, selection outline, picked part's outline, armed outline, and drop target are (`input/overlay.rs`), and a face's and a handle's ring join them there. So a width that follows the zoom changes no build key of the geometry, the controls, or the traces, and zooming still rebuilds no tile. A ring's gap and inset are screen pixels too, so the selection's edge and the focus ring stay apart by the same 2 px at every zoom, which is the cue between them that is not colour. A ring drawn inside a part keeps inside it: when the part on screen is too small for its inset and its width, the inset gives way first, down to 0, and a part less than twice the ring's width across on screen is drawn over whole by its ring. With today's tokens that happens only far out, at the header-and-jacks step, where only the focused tile draws its parts (Level of detail): a port row under 8 px on screen, below about 31% zoom. The tile's own edge and a cable's stroke are drawn with the scene, at their world size, and keep the minimums they have today ([Cable widths](#cable-widths)). *Why:* WCAG 2.2, SC 2.4.7 asks that focus be seen at every zoom a player can choose, and a 2 px ring drawn at `MIN_ZOOM` in world units would be 0.2 px.
- **Where it is tested**. At `MIN_ZOOM`, at the default zoom, and at 100%, each of these marks measures its token's width in screen pixels, within 0.1 px, on the canvas frame's instance data; at `MIN_ZOOM` a focused tile's ring keeps its 2 px gap, and a focused port row's ring stays inside its row ([#943](https://github.com/brylie/LoomDSP/issues/943) for the tile, the cable, and the marks on controls; [#945](https://github.com/brylie/LoomDSP/issues/945) for the port row's marks and the hover ring; [#946](https://github.com/brylie/LoomDSP/issues/946) for a face's).
- **When each shows.** A selected tile holds the canvas's keys ([UI layer](ui-layer.md), section 6, rule 1), so it always shows the white edge. It shows the blue ring as `:focus-visible` works ([UI layer](ui-layer.md), section 6, rule 3), by the kind of the latest input that moved the focus or the selection:
  - A key that moves the focus or the selection shows the ring. That includes a key that brings the focus to the canvas from outside it: Tab or Shift+Tab from the toolbar or the inspector, Escape out of the outline or an inspector field, and Enter on an outline row. A screen reader's Focus or Click counts as a key.
  - Any pointer press anywhere in the window clears it: on the canvas, the inspector, the outline, the matrix, or the browser. So a tile selected by the pointer shows the edge and no ring.
  - Escape from a control on the tile brings the ring back to the tile.
  - A selection made by an app shortcut after a pointer press, such as undo or paste, shows no ring: the shortcut moves no focus, so the pointer's press still decides.
- **A cable** takes no keyboard focus today: the keys follow ports and modules, and a cable is followed with `[` and `]` from a port ([canvas accessibility](canvas-accessibility.md)). So a cable's ring has no state to show in M2.5; it is drawn as above when cables become focus stops, a change of its own with its keys (Decisions).
- **One ring at a time, on what has the focus.** "Outermost" is per element: the ring is outside the marks of the element it marks, not of everything around it. While a part of a tile has the focus (a port row, a control, the face, or a handle), the part draws the ring and the tile draws none, though it stays selected and keeps its white edge. *Why:* two blue rings, one round the tile and one round its knob, would leave a keyboard player asking which one the keys move. The tile's ring comes back when focus returns to the tile itself, such as after Escape from a control.

### Marks on controls

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#943](https://github.com/brylie/LoomDSP/issues/943), [#948](https://github.com/brylie/LoomDSP/issues/948)). The canvas's marks are Implemented with #943 (2026-11-30). MIDI learn's dashed ring round every control it can arm, in the focus blue while learn is on, is a mark too: `canvas.learn_ready_width`, 1.5 px, at its width on screen, with `canvas.learn_ready_dash`, 4 on and 3 off.

A few marks on a control say what a press, a drop, or the keys will act on. Each takes the colour of that meaning: orange is what a press or a drop edits, blue is where the keys act, and white is the selection only.

| Mark | Look |
|---|---|
| A control armed in MIDI learn | A 2 px outline in the editable-value orange |
| A control that would take a dragged output | A 2 px ring in the editable-value orange, with a 2 px gap |
| The picked part of a range, which the keys move | Filled in focus blue (4.81:1 on `control_body`), with a 1.5 px ring in `surfaces.text` (`#ECEEF2`), the text colour, not the selection white, round it (designer, 2026-11-30, F9) |
| A tile's resize grip | 1.5 px strokes in `control_edge`; under the pointer, where a press takes it, a 1.5 px outline in `control_edge` round its mark, and the hover text "Drag to resize." |
| The marquee, the box a drag draws to select | Selection white at 8%, with a 1.5 px dashed white border |

The values are tokens of their own ([How the definition is built](#how-the-definition-is-built)). The designer's values (E7):

| Mark | Tokens | Drawn as |
|---|---|---|
| MIDI learn armed | `canvas.learn_armed` (`#F5A623`), `canvas.learn_armed_width` (2, Stroke) | A box with no fill and a 2 px border round the control's focus-ring shape, from the overlay buffer |
| Drop target | `canvas.drop_target` (`#F5A623`), its width (2, Stroke), its gap (2), and its dash (`canvas.drop_target_dash`, 4 on, 3 off) | A dashed ring 2 px outside the control, where the focus ring would sit (navigator, 2026-11-29) |
| Picked part of a range | `canvas.part_focus` (`#6CB4F0`), `canvas.part_focus_ring` (`#ECEEF2`, the value of `surfaces.text`), `canvas.part_focus_ring_width` (1.5, Stroke) | The part's handle or band filled in `part_focus`, 4.81:1 on `control_body`, with a box with no fill and a 1.5 px border in `part_focus_ring` round it, 9.22:1 on `control_body` (F9). While the part is grabbed, its ring is twice `canvas.part_focus_ring_width` wide (3 px), so a grab differs from a pick by more than its value moving |
| Resize grip | `canvas.grip` (`#888E9A`), its width (1.5, Stroke) | Two short diagonal strokes in the tile's corner, as turned boxes. **Its hover** (#949, for #495 Part 2): with the pointer where a press would take the grip, the overlay draws the hover outline other operable parts take, `surfaces.control_edge` at `canvas.row_hover.width` (1.5 px on screen at every zoom) with `canvas.row_hover.radius`, round the strokes' box, and hover text says "Drag to resize." A control that reaches into the grip's corner keeps its own press, outline, and hover text, since the grip takes only what its tile would take (`a_hover_on_the_grip_shows_its_mark_and_text_but_not_on_a_control_there`) |
| A face's handle | `roles.value`, `faces.handle.size` (13.25), `faces.handle.gap` (2, Stroke) in `surfaces.face_well`, `faces.handle.glow` (4) at `faces.handle.glow_alpha` (0.22) | Hidden at rest. In the colour of the picture's line at `faces.handle.quiet` (0.6) of its size while the player is in the picture. The one in use is a solid orange dot with no edge, a gap round it, and a soft glow outside the gap while the pointer is over it or drags it ([The look of a handle](module-faces.md#the-look-of-a-handle)). *Why no ring and no edge:* orange already means "you can change this", and a small open ring would look like a jack |
| An XY pad's point | `canvas.controls.handle_edge` (`#9AA0AD`, the value of `surfaces.text_dim`, a token of its own so a restyle of one leaves the other), `canvas.controls.handle_edge_width` (1.5, Stroke) | The edge of an XY pad's point. A fader's cap and a range's handles have no edge: each is a raised body with a light line across it at the value, and the line reads on the cap at 3:1 or more (`each_handle_s_place_reads`) |
| Marquee | `canvas.marquee` (`#F4F6F8` at 8%), its border (`#F4F6F8`, 1.5, Stroke), its dash (4 on, 3 off) | A filled box with a dashed border |

- **In learn mode the focus stays the one solid blue ring.** A control that can be armed has a dashed ring, and the focused one shows only its focus ring. An armed control has a solid orange ring, which moves inside the focus ring while the control has the focus. On a focused list or number it becomes an orange bar at each end of the box, inside the focus ring, since a second ring would cover their text or their caption. A control whose focus ring is not drawn, such as while a dialog's own list has the keys, keeps its dashes. *Why:* a keyboard player arms the focused control, so they must see which one it is first (WCAG 2.2, SC 2.4.7), and a dash is a cue that is not colour.
- **The drop target is dashed** (navigator, 2026-11-29). It sits where the focus ring sits, 2 px outside the control, and the two would differ by colour alone, orange against blue, which NFR-UX-03 forbids. A dash, 4 on and 3 off as the marquee's, is a cue that is not colour. *Why:* a keyboard user with a focused control who drags an output to it sees both marks in the same place.
- **The picked part has a ring as well as its blue** (designer, 2026-11-30, F9). The other parts of a range are orange handles, and blue and orange can sit close in lightness, so the ring is a cue that is not hue.
- **Two marks side by side never differ by hue alone** (designer, 2026-11-30, F9). Where two role colours can be drawn next to each other and their luminance ratio is under 1.5:1, so they look alike in greyscale, the spec names the shape or line cue that tells them apart, and a test checks every such pair. *Why:* a player who sees no colour, or a stage light that washes colour out, still sees lightness, shape, and line.
- **The marquee's fill is an area a drag draws, not a mark,** so ADR-0052's "a selection never fills a mark" holds: no jack, control, or tile is filled white.
- **Dashes** are drawn as short turned boxes along the outline, built once per frame of the drag from the overlay buffer, like the marquee today; no new shader stage. The dash length and gap are tokens of kind Size.

### Module anatomy

**Status:** Agreed, 2026-11-27 ([ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md)). The badge wording of item 1 is Agreed at the M2.5 plan sign-off; its header per round G (G1, G3; Brylie, 2026-12-01). The header, the rows, the layout, and the pointer targets are Implemented with [#944](https://github.com/brylie/LoomDSP/issues/944) and [#945](https://github.com/brylie/LoomDSP/issues/945); the face is [#946](https://github.com/brylie/LoomDSP/issues/946)'s.

Every module tile has, from top to bottom:

1. **The header, which is the handle:** 36 px high, with the family icon (16 px), the name in `CONTROL`, and badges such as POLY, right-aligned, as plain `SMALL` text at weight 500 in `text_dim`, with no border. No family word: the icon shows the family, and the tile's accessible name and hover text say it (round G, G3). When room is short, the badge goes first: it shows only while the whole name, a gap, and it fit; then the name is cut with "…" (`tile_text.rs`). POLY shows while the module runs as more than one voice as compiled, on either side: the compiler gives no count of its own, so the widest port's; the tile's accessible description adds "N voices". A click or Enter selects; a drag moves. Its fill is neutral, and hover draws no mark on it (G4).
2. **Inputs on the left edge, outputs on the right.** Each port is a labelled row, and the whole row, at least 26 px high, is its pointer target (WCAG 2.2, SC 2.5.8).
3. **The face,** one of the archetypes in [module faces](module-faces.md).
4. **The controls,** in one knob style, with values in display units (ADR-0016).

Text on a tile uses the five tokens of the [type scale](#type-scale): `SMALL` for port labels (weight 500, in `canvas.port_label`, `#C5CBD3`, at rest), badges, knob labels and values, and face readouts; `BODY` for captions under faces, lane names, and voice rows; `CONTROL` for the module name and button text; `HEADING` for an inspector section and the docked editor's title; `TITLE` for the inspector's title. Nothing on a module is smaller than 14 px at 100% zoom, and a port row is at least 26 px there. The canvas keeps its sizes in world units, because tile text scales with zoom, and they take these values at 100%: `canvas.text.label` is 14, and the other sizes are the tokens under `canvas.text` and `canvas.tile` (`kudelma-style`, read by `kudelma-canvas`). So tiles grow in world units, and a patch opens at a default zoom that keeps tiles about as large on screen as before (ADR-0053, Consequences). The grid, the snap grid and the panel's unit at once, is 15 world units (`canvas.tile.grid`): 1.25 times the 12 it was, the whole number nearest above 11/9, so positions and sizes stay whole and no panel layout changes (navigator, 2026-12-02). Saved positions (Brylie's decisions, 2026-11-28 and 2026-12-02): the repository's example and test patches hold positions on the 15 grid, each the 12-grid position it had times the grid's factor, 1.25, rounded to the grid, written once in the change that grew the tiles. Tiles grow more than 1.25 in height, since the ports sit above the panel and the rows and the header are taller (1.6 to 2.2 times), so scaling alone does not keep every pair apart: where a tile overlaps one before it in reading order, it moves down within its column by whole grid units until it is one grid unit clear of every tile before it. A test checks that no tracked patch has overlapping tiles, at any level. The loader never scales positions, so a patch saved and opened again does not grow. The patch format stays at version 1; a patch from outside the repository keeps its positions and may open crowded until it is moved (AGENTS.md, early alpha).

Buttons on and around a module take the [button roles](#button-roles):

| Role | Buttons |
|---|---|
| Primary | Make module (from a group), Open recipe (on a reference card); at most one per view |
| Secondary | MIDI learn, Open (a sub-patch), Save to library, Undo in a status message, Delete module |
| Danger | Panic only |
| Plain | Icon buttons: Undo, Redo, Rename, add an output |

**The layout** ([#945](https://github.com/brylie/LoomDSP/issues/945)). Under the header come as many 26 px port rows as the side with more ports has, inputs on the left and outputs on the right of each row. Under them, after `canvas.tile.panel_top`, the panel takes the tile's full width, centred when narrower, with the face on its top rows and the controls under it, then `canvas.tile.padding`. The tile is as wide as the wider of its panel and its two port label columns, and at least 11 grid units; its height rounds up to whole grid units (`tile_size` in `kudelma-canvas/src/scene.rs`). The room the rounding leaves, under one grid unit, is between the port rows and the panel, so every tile ends `canvas.tile.padding` under its last control. *Why:* the jacks and the controls are two groups, and room between two groups reads as their parting, where room under the last control reads as an empty row. A port's label starts 2 px inside its row's focus ring (G5) and is cut at the ring's inner edge, short of the tile's middle. A label that does not fit there may first run 2 px on into the column's gap (`canvas.label_overrun`; designer, 2026-12-21), so a name a pixel too long, such as Phase Split's "Part number", stays whole. A resized tile's extra height goes to its trace displays; its ports keep their rows. The tile's corners are 10 px (`canvas.tile.radius`, G1), its edge 1.5 px (`canvas.tile.edge`), and a soft shadow, `canvas.tile.shadow` (0 8 20 at 35%), lies under it (G7): one blurred box per tile in the scene's shape buffer, the tile and its blur only, built with the scene. A keyboard and a screen reader meet the parts in the same order: the header, the ports, the face, the controls ([module faces](module-faces.md#a-face-as-a-focus-stop)).

**Pointer targets** ([#945](https://github.com/brylie/LoomDSP/issues/945); [#495](https://github.com/brylie/LoomDSP/issues/495), Part 2). The minimum is 24 × 24 px at 100% zoom, WCAG 2.2, SC 2.5.8's figure: a port's row, each control, each piece of a control that takes its own press (a range's handles), a face's handle, a modulation badge, and the resize grip. A target's hit area may be larger than its mark, so a toggle or a select box keeps its look and takes its press over its grid area. *Why:* a performer on a trackpad in a dark room misses a small target, and a larger mark would crowd the tile.

- **A test reports every target's hit size at 100% zoom,** for every built-in module, and fails on one under 24 px that the list below does not name.
- **Exceptions,** each with its measured size and its reason, and each only where one of SC 2.5.8's exceptions holds: the spacing exception, where a 24 px circle on the target's centre meets no other target, or the equivalent exception, where the same function is reached by a target that meets the criterion. The resize grip takes a press over a 24 px square in the tile's corner, and a range's handle within 12 px of it along its track, so neither is one. One target is (#945 build review, 2026-12-02):
  - **The modulation badge** takes a press over its pill grown to 24 px each way about its centre, but that margin gives way to the output above it (below), so what stays the badge's is at least 23 × 24 px through its centre outside its tile, and 21 × 19 px inside it beside a close neighbour (`a_badges_own_target_is_its_listed_exception`). The spacing exception does not hold: the output above is within 12 px. The equivalent exception does: a badge pins its output's assignment lines, and the same assignments are reached in the modulation matrix's rows and the inspector's **Drives** section, each a full-size target, and from the keyboard. A new exception joins this list in the change that makes it.
- **Which part takes a press where two meet** (#945 build review). The badge's pill as drawn takes its own presses, over its own tile's ports, and its grown margin gives way to every port but its own output. A port row under a tile drawn later takes no press, since that tile covers it, but its jack, drawn above every tile, still does. The resize grip takes only a press its own tile would take, so a port row or a control in its corner keeps its press. A tile at the header-and-jacks step draws no control, so its panel takes no control's press, nor a knob's depth ring: a press there takes the tile, as on the focused tile it takes the control.
- **A knob's two rings take separate presses.** The value ring and the depth ring outside it, the modulation arc a drag uses to set an assignment's depth ([modulation](modulation.md)), have hit bands that do not overlap, so one press never moves both: the depth ring takes the band from `knob.range_press_inside` outside the value ring to `knob.range_press_outside` past the depth ring, and the value ring the rest of the knob's cell. *Why:* the two rings are about 3 px apart, so a press meant for one can land on the other.
- Below 100% zoom the targets shrink with the canvas; what holds there is in [Default zoom](#default-zoom).

The design canvas made Delete module a danger button. It stays secondary, by rule 3 and rule 4: red is kept for Panic, so a performer finds it at a glance, and deleting a module is undone like any edit.

### Level of detail

**Status:** Implemented ([#945](https://github.com/brylie/LoomDSP/issues/945), [#946](https://github.com/brylie/LoomDSP/issues/946); FR-CANVAS-11): `Detail`, `detail`, and `Steps` in `kudelma-canvas/src/input.rs`, the edges from `Style::detail_zooms`, and a face's steps.

A tile draws in three steps as the canvas zooms out. The thresholds are sizes on screen, so they hold whatever size a tile has in world units.

| Step | When | What a tile draws |
|---|---|---|
| Full | While port labels are at least 9 px on screen, the [default zoom](#default-zoom) included | Everything: the face in full, the controls, labels, values, and jacks with their activity rings |
| Reduced | Farther out, while port labels are at least 7.5 px on screen | The controls, labels, values, and jacks. The face shows only its main mark (the curve, the ring, or the line) and redraws only on change |
| Header and jacks | Farther out, where port labels would be under 7.5 px | The header (its family icon and the module name) and the jacks only, with their shape and fill. No activity ring |

**On a patch's canvas, icons view takes the place of the header-and-jacks step.** Where port labels would be under 7.5 px, the tiles turn into the module icons of the library picture, in a tightened layout of the player's places ([zoom to icons](zoom-to-icons.md)). The header-and-jacks step is still drawn where icons view is not offered: on a panel that is edited (zoom-to-icons.md, rule 25).

*Why:* close up a player reads values and watches a face; zoomed out they read which modules are there and how they connect. Dropping detail in steps keeps a large patch readable and cheap to draw.

**The focused tile draws at Full, at every step** (designer, 2026-11-30, F4). A tile that holds the keyboard focus, or whose part does, draws everything, whatever the zoom, so its focused part and its focus ring always show (WCAG 2.2, SC 2.4.7 and 2.4.11). Focus is never on something that is not drawn. The pan that brings a focused part into view does not change ([UI layer](ui-layer.md), section 6, rule 14).

At the header-and-jacks step a tile draws no face ([module faces](module-faces.md), rule 7; ADR-0053; FR-CANVAS-11). A patch too large to fit at the default zoom opens in the Reduced step, with its faces reduced.

**How the step is chosen** ([#945](https://github.com/brylie/LoomDSP/issues/945)). The step is a function of the zoom, `detail` in `kudelma-canvas/src/input.rs`. Its edges are zooms, each worked out once from two tokens, a size on screen over the size at 100%, and the zoom is compared with them directly, with no rounding:

| Step | Port labels on screen | Its edge, as a zoom | Tokens |
|---|---|---|---|
| Full | 9 px or more | `canvas.detail.full` / `canvas.text.label` = 9/14, about 64% | `canvas.detail.full` (9) |
| Reduced | 7.5 px or more | `canvas.detail.reduced` / `canvas.text.label` = 7.5/14, about 54% | `canvas.detail.reduced` (7.5), the `LABEL_MIN_PX` it replaced |
| Header and jacks | under 7.5 px | below 7.5/14 | |

The title's edge (`canvas.detail.title` / the title's size, 6.5/13 = 50%) and the icon's (`canvas.detail.icon` / `icons.header`, 8/16 = 50%) are worked out the same way. `Style::detail_zooms()` in `kudelma-style` gives the four, and the canvas, the camera's framing, the frame budget, and the export read them there. *Why zooms and not rounded sizes:* today `detail` rounds the label's size to the nearest half pixel, so a step would start a little before its token says.

- **The default zoom is inside the Full step.** It is `canvas.detail.opening` over `canvas.text.label`, so a patch opens at Full with a wheel step to spare: one step out (a factor of 1.15) is still Full (`a_patch_opens_at_full_with_a_step_to_spare`).
- **The focused tile is chosen apart** (F4). Every tile takes the step of the zoom, except the tile that holds the focus or whose part does, which takes Full: the focused tile, the tile of the port the keys follow (`CanvasModel::focused_port`), or the tile of the focused control (`CanvasInput::full_tile`). `input/frame.rs` picks the step per tile (`Steps`), leaving out of each tile's draw what its step does not draw. **Every cache whose content depends on the step keys on the step and on the focused tile** (`BuildKey::steps`): the controls (drawn at Full and Reduced alike, so their key is every tile at Full until the header-and-jacks step, where only the focused tile draws them), the traces, the text bars (one range per tile, so the focused tile's title bar is left out), and the faces' still pictures. So a focus move rebuilds only those caches, and only while the canvas is farther out than Full, where the focused tile's step differs from the others'. A test moves the focus from one tile to another at the Reduced step, where the newly focused tile draws its face in full and the one it left its main mark, and at the header-and-jacks step, where the newly focused tile draws its controls, traces, and text and the one it left drops them; a second frame with nothing changed rebuilds no cache. **What the focused tile reads follows its own step too,** not only what it draws: its lights' and displays' subscriptions (`visible_lights` today returns none at the far step), its face's probes, its trace detail, its activity marks, and the presses its parts take (the clip meter's), so a focused tile at the header-and-jacks step shows live values that move. A test at the header-and-jacks step checks that a focused tile's light follows its display value.
- **The steps replaced the three before them** (`Close`, `Middle`, `Far`). The middle step, which drew control shapes with no text, is gone: in the Reduced step labels are still readable, so controls draw in full with their text, and in the header-and-jacks step no control is drawn. The title keeps its own rule in every step: drawn as text while it is at least `canvas.detail.title` (6.5 px, today's `TITLE_MIN_PX`) on screen, and as a bar below.
- **A face asks the step** before it draws: its full picture at Full, its main mark at Reduced, nothing at Header and jacks ([module faces](module-faces.md#a-face-as-a-panel-widget)). The frame budget's "farther out than the default zoom" is the Reduced step and beyond ([UI layer](ui-layer.md), section 3, rule 9).

### Default zoom

**Status:** Implemented ([#945](https://github.com/brylie/LoomDSP/issues/945): `DEFAULT_ZOOM`, `ZOOM_STEP`, and the zoom keys in `kudelma-canvas`). The size floors of the style definition hold at 100% zoom; at the default zoom the zoom keys are the route to them (WCAG 2.2, SC 2.5.8, by its equivalent exception).

A patch opens at a default zoom of 11.5/14, about 82%: `canvas.detail.opening` (11.5), the size a port label has on screen when a patch opens, over `canvas.text.label` (14).

**A patch opens below the floors.** The canvas's floors are sizes at 100% zoom ([The style definition](#the-style-definition)). At the default zoom everything on a tile is drawn at 82% of its size: port labels at 11.5 px instead of 14, and a handle's target 26 px instead of 32. The rings and edges that mark focus, selection, and hover are the exception: they keep their width on screen at every zoom ([Selection and focus](#selection-and-focus), On screen at every zoom). Contrast and ΔE do not change with zoom, so those floors hold at every zoom. *Why open there* (ADR-0053, Brylie, 2026-11-27): it keeps modules compact on screen (principle 9). A patch that opened at 100% would show about a third less of itself, since 0.82² is about 0.67. The floors make 100% readable, and the default zoom keeps the overview.

- **Cmd+0 (Ctrl+0) goes to 100%,** where every floor holds, from the keyboard as from the pointer. It is one key, so a player who needs the floors gets them at once. There is no first-run hint for it in M2.5; the Keyboard shortcuts help page lists it.
- **At every zoom below 100%, WCAG 2.2, SC 2.5.8's equivalent exception applies:** what a small target does is also reached another way that meets the criterion, the keyboard and a screen reader. On a tile, Tab moves through its controls and its face, the arrows move a focused control or handle, and Enter types a value ([panel widgets](panel-widgets.md#shared-rules)); a screen reader's Focus, Increment, Decrement, and SetValue reach every port, control, and handle node. Between tiles, the outline's connection rows and `[` and `]` follow cables port to port, the cable picker (C) makes a cable, and the patch map finds any module ([canvas accessibility](canvas-accessibility.md)). The same holds at the header-and-jacks step ([How a jack is drawn](#how-a-jack-is-drawn)).
- **Opening a patch fits it on screen, as [panels](panels.md#level-of-detail-68) describes,** with the default zoom in the place of 100%: it never zooms in past the default zoom, and never out past the zoom where port labels are 7.5 px on screen.
- **The default zoom does not follow the interface scale,** because the interface scale preference ([#525](https://github.com/brylie/LoomDSP/issues/525)) is not built ([Out of scope](#out-of-scope)). With it, a player who needs larger text would start at 100% or closer.

**Zoom from the keyboard** ([#945](https://github.com/brylie/LoomDSP/issues/945); navigator, 2026-11-30). The equivalent exception above rests on the keyboard, so the canvas's zoom keys work whenever the canvas holds the keyboard focus (the canvas itself, a tile, a port, a control, a face, or a handle), wherever the pointer is, as well as while the pointer is over the canvas. The keys are `zoom_key` in `kudelma-canvas/src/input/handle.rs`; a shortcut the focused part leaves reaches the canvas through `App::unclaimed_key`. They are an addition to [#945](https://github.com/brylie/LoomDSP/issues/945) for SC 2.5.8: the issue's own text does not ask for them.

- **From a focused toolbar button too.** Cmd+0, Cmd+=, and Cmd+- also work while a toolbar button holds the focus, as the app's other Cmd shortcuts do, so a player who has just pressed a toolbar button can zoom without going back to the canvas. Home and F do not: Home moves to the toolbar's first button there ([UI layer](ui-layer.md), section 6, the toolbar), and F is a canvas key.

| Keys | What they do |
|---|---|
| Cmd+0 (Ctrl+0) | Zoom to 100% |
| Cmd+= or Cmd++ (Ctrl+= or Ctrl++) | Zoom in by one wheel step |
| Cmd+- (Ctrl+-) | Zoom out by one wheel step |
| Home, or F | Frame the patch: fit every tile in the visible canvas ([panels](panels.md#level-of-detail-68), Explicit framing) |

- **Matched by the character typed,** so `=` and `+` both zoom in, with or without Shift, on a layout where `+` needs Shift, and the number pad's `+` and `-` do the same. Cmd+= and Cmd+- need no number pad, and F frames on a keyboard with no Home key. F and Home frame only with no Cmd or Ctrl held, so Cmd+F stays free for find.
- **One step is the wheel's,** a factor of 1.15, named once as a behaviour constant (`ZOOM_STEP`) that the wheel and the keys share, clamped to `MIN_ZOOM` and `MAX_ZOOM` as every zoom is.
- **Where the zoom holds still.** While the pointer is over the canvas, the point under it, as for the wheel. Otherwise the centre of the tile that holds the focus or whose part does, and the centre of the view when no tile does. *Why:* a keyboard player's tile stays where they are looking.
- **The keys are free** (checked against the code, 2026-11-30). The app's and the canvas's Cmd shortcuts are Z, Y, N, O, S, G, C, X, D, V, A, the comma, Enter, the full stop (Panic), and the slash (help) (`kudelma-app/src/lib.rs`, `shortcut.rs`, `question.rs`, `subscriptions.rs`, `panic.rs`, and `kudelma-canvas/src/input/handle.rs`), and none is `0`, `=`, `+`, or `-`; Cmd+0 was already the canvas's own. The canvas starts typing a value on `-` only with no modifier (`open_typed_field`), so Cmd+- never opens a value field. Home is taken only by an open value field, which keeps every key, by a scroll container that holds the focus (`scroll_change` in `kudelma-ui/src/runtime.rs`), and by the panels that are not the canvas (the toolbar, the outline, the matrix, a menu, the tabs), each only while it has the focus, which the canvas then does not.
- **The Keyboard shortcuts help page lists them,** each with what it does.

### Module families

**Status:** Implemented ([ADR-0029](../adr/0029-module-families-and-a-shared-palette.md) for the families; [ADR-0052](../adr/0052-signal-colour-and-shape.md), rule 6 above, and [#944](https://github.com/brylie/LoomDSP/issues/944) for neutral headers and the family icons). The header shows the icon and the name, with no family word ([ADR-0056](../adr/0056-the-header-shows-no-family-word.md)); the family word is in its hover text and the tile's accessible name.

Every module belongs to one of eight families. The module browser lists modules by family. A tile's header is neutral, the same fill for every family: a family shows by its icon, its name, and its section in the browser. No family has a colour on the canvas.

| Family | Icon | Built-in modules |
|---|---|---|
| Sources | A wave | Oscillator, Noise |
| Filters and effects | A falling curve | Multimode Filter, Ladder, Gentle Filter, EQ, Crossover, Dynamics, Simple Delay, Diffuser |
| Modulation | A contour | Envelope, LFO, Random, Sample and Hold |
| Time and rhythm | A ring with a hand | Transport, Clock, Clock Divide, Clock to Phase, Counter, Step Select, Chance, Euclidean Rhythm, Gate Shaper, Phase Generator, Phase Mirror, Phase Ratio, Phase Shift, Phase Warp, Phase Wrap and Fold |
| Notes and pitch | A note | Pitch Constant |
| Logic and math | A plus and a minus | Add, Subtract, Multiply, Divide, Constant, Convert, Compare, Logic, Memory |
| Level and routing | Two faders | Amplifier, Clamp, Depth and Offset, Slew, Mixer, Crossfade, Stereo Join, Stereo Split, Selector, 1-Sample Delay, Voice Assigner, Voice Merge, Voice Split, Voice Spread |
| Interface | A plug | Audio In, Audio Out, MIDI Note, MIDI Controller, Level Meter, Scope, Spectrum, XY Scope, Button, Macro, Sub-patch Input, Sub-patch Output |

#### Family icons

- **Our own drawings** (ADR-0018). Each draws what its family does, and they are told apart by shape alone.
- **One colour,** `#C5CBD3`, at 8.32:1 on the tile. Strokes are 1.5 px with round ends, on a 16 px grid, and stay 1.5 px when the icon is drawn at 12 px. An icon is made of lines, curves, and arcs only, with no fill gradient.
- **Where a player meets them:** on a tile's header at 16 px, before the module name; in each module browser row at 12 px, before the name; and in the app's help overlay, beside the family name ([help pages](help-pages.md#help-in-the-app)). The generated pages in `docs/modules/` name the family in words only, with no icon image (navigator, 2026-11-30).
- **Zoomed out, the icon stays** at every [level-of-detail](#level-of-detail) step, the header-and-jacks step included, while it is at least 8 px across on screen (`canvas.detail.icon`, a token), beside the module name (Decisions). A 16 px icon is 8 px at 50% zoom, the zoom where a 13 px name turns to a bar at 6.5 px, so with these tokens the two go together. *Why:* zoomed out, a player reads which modules are there, and the icon's shape is the last cue to their family that stays readable.
- **An icon is never the only cue.** The family word is beside it, or in the accessible name: the header's hover text names the family, a browser row's accessible name includes it while searching (under a heading, the heading and its group say it), and help prints it.
- **A sub-patch tile has an icon of its own:** a box inside a box, because a sub-patch opens. It shows on the sub-patch's header and on its rows in the module browser's library.
- A tenth icon, for a Systems family, is drawn only if that family is accepted ([Out of scope](#out-of-scope)).

**The icons' path data** ([#944](https://github.com/brylie/LoomDSP/issues/944)). Our own drawings, by the designer for Kudelma (JacksIcons board, 2026-11-29). Each is SVG path data on a 16-unit grid, with `0 0` at the top left: a stroke path, drawn 1.5 px wide with round caps and joins, and a fill path, filled in the same colour. They are tokens of kind Icon in `icons`, by name. Each `Family` carries its icon's name (`Family::icon`, such as `"sources"`), as ADR-0052's Consequences ask, and `kudelma-style` holds the drawing under that name: the engine core keeps a name and no path data, and `Style::icon(name)` finds the drawing. A test checks that every family's name, and the sub-patch's, has an icon. A sub-patch has no family, so the app names `sub_patch` itself.

The plug's prongs stand 6 units apart and its body is filled, so at 8 px, the header's size at 51% zoom, it still shows two prongs on a body. An outline that small closes up into a blob. Tests: `the_plug_shows_its_prongs_at_8_px`, `the_plug_is_unlike_every_other_icon_at_8_px`.

| Token | Stroke | Fill |
|---|---|---|
| `icons.sources` | `M1.5 8C3.5 2.5 5.5 2.5 8 8S12.5 13.5 14.5 8` | |
| `icons.filters_and_effects` | `M1.5 5.5H7.5C9 5.5 9.5 3.5 10.5 4.5C11.5 5.5 12.5 11 14.5 13.5` | |
| `icons.modulation` | `M1.5 14L4.5 2.5L8 8.5H11L14.5 14` | |
| `icons.time_and_rhythm` | `M8 1.75A6.25 6.25 0 1 1 7.99 1.75M8 8L11 5` | |
| `icons.notes_and_pitch` | `M8 12.5V2.5C10 3.5 12.5 4 12.5 7` | `M3 12.5a2.5 2 0 1 0 5 0a2.5 2 0 1 0 -5 0Z` |
| `icons.logic_and_math` | `M2 5.5H7M4.5 3V8M9 11.5H14` | |
| `icons.level_and_routing` | `M5 2V14M11 2V14M3.25 10.5H6.75M9.25 5H12.75` | |
| `icons.interface` | `M5 1.75V6M11 1.75V6M8 11V14.5M3 6H13V7.5A5 4 0 0 1 3 7.5Z` | `M3 6H13V7.5A5 4 0 0 1 3 7.5Z` |
| `icons.sub_patch` | `M1.75 1.75H14.25V14.25H1.75ZM5.5 5.5H10.5V10.5H5.5Z` | |

The other icon tokens: `icons.colour` (`#C5CBD3`), `icons.stroke` (1.5, kind Stroke), `icons.header` (16) and `icons.row` (12), the sizes they are drawn at.

**The warning and error triangles** ([#944](https://github.com/brylie/LoomDSP/issues/944); designer, F2, and the SvfSpec board's path, 2026-11-30). Two more tokens of kind Icon in `icons`, on the same 16-unit grid and by the same rules: our own drawings, made of lines and arcs, with the 1.5 px round stroke. They are not family icons, so they take no family's place and are not among the nine that must differ by shape; they are drawn in the colour of the text they mark, `chrome.error_text` ([Status messages](#status-messages), [The inspector](#the-inspector)), not in `icons.colour`.

| Token | Stroke | Fill |
|---|---|---|
| `icons.warning`, an outline triangle and its mark | `M8 1.75L14.5 13.5H1.5ZM8 6v3.5M8 11.5v.25` | |
| `icons.error`, the same triangle filled, its mark cut out | `M8 1.75L14.5 13.5H1.5Z` | `M8 1.75L14.5 13.5H1.5ZM7.25 6A.75.75 0 0 1 8.75 6V9.5A.75.75 0 0 1 7.25 9.5ZM7.25 11.5A.75.75 0 0 1 8.75 11.5V11.75A.75.75 0 0 1 7.25 11.75Z` |
| `icons.drop_arrow`, the filled corner on the outline of a drop's place, pointing in | | `M16 0V16H0Z` |

- **The error's mark is cut out of its fill,** not drawn over it in another colour. An icon is one coverage image tinted one colour (below), and the triangles sit on the status bar and the inspector, whose fills are the panels', not the tile's, so a mark in a second colour could not be built and would match no background. The fill path holds the triangle and, inside it, the mark's two closed shapes, the same bar and dot that the warning's stroke draws, each 1.5 grid units wide with round ends. **A fill path is filled by the even-odd rule,** so a closed shape inside another is a hole: the mark shows the background through the filled triangle. The stroke path outlines the triangle as the warning's does, so both icons have the same outer edge and round corners. The rule changes nothing for the family icons: the one fill among them, the note's head, is a single shape.
- **Where they are drawn:** before the word `Warning:` or `Error:` in the status bar, and before a warning's or an error's word in the inspector, at `icons.row` (12 px), the size of a browser row's icon, beside 12 px text.
- **Tests:** the icon tests below run over these two as well; the two rasterise to different coverage at 12 px and 16 px; the error's mark is a hole inside the triangle: at 1× (12 and 16 px), where the 1.5-unit bar is about a pixel wide and falls across two pixels, both pixels have under half the fill's coverage, and at 2× (24 and 32 px), where the bar covers whole pixels, its centre is empty; and both lie inside their 16-unit box.

**How an icon is drawn.**

- **Path data only.** An icon uses the commands M, L, H, V, C, S, A, and Z, absolute or relative: lines, cubic curves, and arcs. A test in `kudelma-style` refuses any other letter, and a test in `kudelma-canvas` rasterises every icon and checks that it covers part of its box and nothing outside it.
- **Rasterised once, into the glyph atlas.** `kudelma-ui`'s painting gains a vector icon: two path strings, the grid they are drawn on, and a stroke width, with no patch words. The atlas rasterises it with `zeno`, which `swash` already uses for glyph outlines and exports as `swash::zeno`, so no dependency is added: `zeno` reads SVG path data, arcs included, and strokes with round caps and joins. The stroke and the fill, the fill by the even-odd rule, are drawn into one 8-bit coverage image at the icon's size in physical pixels, and the image is packed into the atlas's coverage page, as a glyph is. Its key is the icon, its size in physical pixels, and its stroke width, so an icon is rasterised once for each size and scale and kept while it is drawn, as glyphs are.
- **Tinted like text.** The glyph stage draws it, in the colour it is given, on whole physical pixels. So an icon costs one quad, like a letter.
- **The stroke keeps its width.** The path is scaled from its 16-unit grid to the size it is drawn at, and the stroke is 1.5 logical pixels at every size, so the 12 px icon is not thinner than the 16 px one.
- **Where it is painted.** On a tile, the canvas paints the header's icon into its paint list, in world units (16 at 100% zoom), beside the title. It has its own edge: it is drawn while it is at least `canvas.detail.icon` (8 px) across on screen, at every level-of-detail step, and left out below, whatever the title does (navigator, call 11). With today's tokens that edge is 50% zoom, the same zoom where the 13 px title becomes a bar at 6.5 px, so the two go together; a restyle that changes either size moves its edge alone ([How the step is chosen](#level-of-detail)).
- **Its data is built in.** An icon's path data is a `&'static str` in `kudelma-style`, compiled into the program. No icon is read from a file, a patch, or the network, so the path parser only ever reads our own drawings, and the test that refuses other letters runs over every one of them. In the module browser and in help, an icon is an element of `kudelma-ui` with a fixed size and no node of its own: the row's or the heading's accessible name holds the family word.

#### Module icons

**Status:** Agreed, M4 ([ADR-0088](../adr/0088-each-module-has-an-icon-in-a-file-of-its-own.md), [ADR-0110](../adr/0110-a-choice-may-pick-a-modules-icon.md)).

Every module a player can add has an icon of its own, beside its family's. A slot role, such as `core.role.filter`, is not a module, though it has a help page: a slot shows the icon of the module in it, and an empty slot shows none. So there are fewer icons than help pages. It shows in the [picture of a patch](patch-library.md#the-picture) and in [icons view](zoom-to-icons.md), and nowhere else: tile headers, the module browser, the inspector, and help show the family icon. A module whose icon follows a choice is the one exception (below).

- **Our own drawings** (ADR-0018). Each draws what its module does, and no two are the same. A few, such as the Oscillator's sine, are the same drawing as their family's icon, since the family shows its best-known module. They use the colour of the family icons, `icons.colour`.
- **One file each:** `crates/kudelma-style/icons/<module ID>.svg`, such as `core.osc.oscillator.svg`. The ID has no version, so all versions of a module share the icon.
- **One for each choice, where the choice changes what the module does in a patch.** The Oscillator has four and the LFO six, one for each Shape, and the Slope Filter two, one for each Response. *Why:* a sine in a patch means something different from a saw in a subtractive patch, and a low-pass from a high-pass (Brylie, 2026-12-25). The LFO's keep the dot of its own icon, so its sine is not taken for the Oscillator's. A list draws only an icon's lines and leaves the dot out, because at 12 px it hides the middle of the wave, and the list stands on its own module (`a_list_leaves_out_the_dot`). Each is a file beside the module's own, named with the parameter and the choice in small letters, a space written as a hyphen: `core.osc.oscillator.shape-saw.svg`. One parameter at most picks a module's icon, and every choice of it has a file. The icon follows the choice that is set, and not modulation of it. *Why:* the picture shows how the patch is built, and an icon that flickers can not be read. The plain icon stays, for a place that has no patch to read. Only these three modules use this.
- **A choice's icon shows on the tile too.** The header shows it in place of the family icon, with the same size, place, and colour, and its hover text still names the family (`the_header_shows_the_set_shape`). The list that sets the choice shows each one's icon before its word ([Select list](panel-widgets.md#select-list)). *Why:* one drawing then means one thing in icons view, in the title, and in the list (Brylie, 2026-12-25). The inspector's title shows it too, so that a module has one icon on the canvas and beside it (`the_title_shows_the_set_shape`). The module browser has no choice to show, so it keeps the family icon.
- **One form.** A file has a 16-unit grid, `0 0` at the top left, and one stroke path, one fill path, or both, as a family icon has. The stroke has round caps and joins, and the fill uses the even-odd rule. A file holds path data only, with no colour of its own, text, style, script, or link:

  ```xml
  <svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 16">
    <path id="stroke" d="M1.5 8C3.5 2.5 5.5 2.5 8 8S12.5 13.5 14.5 8" fill="none" stroke="currentColor" stroke-width="1.2" stroke-linecap="round" stroke-linejoin="round"/>
    <path id="fill" d="M7 7H9V9H7Z" fill="currentColor" fill-rule="evenodd"/>
  </svg>
  ```

  *Why so strict:* the file opens in any browser or drawing program, and the build still needs no SVG reader, only these two lines. The stroke width in the file is for looking at it alone. Where the icon is drawn, a token sets it.
- **How a module finds its icon:** `kudelma_style::module_icon(id)` looks the ID up in a table that the crate's build script makes from the folder. `icon_param(id)` gives the parameter that picks a module's icon, if one does, and `choice_icon(id, choice)` the icon of a choice by the name a player reads. A file is a choice's when the part of its name before the last dot is a module with an icon. No list names the files, so two pull requests that each add a module do not conflict. A file that is not in the form above stops the build with its name and the reason. Hidden files, such as macOS's `.DS_Store`, are skipped.
- **They are not tokens,** so the token export does not list them. Their colour, size, and stroke are.
- **A module this build does not know** has a question mark, `icons.unknown`, a token as the sub-patch icon is.

#### What stays of the family colours

- **The palette** holds 8 colours and a lighter tint of each, 16 swatches in all, for the user colours of FR-CANVAS-07. A tint is its colour mixed halfway to white and takes dark text. No swatch is drawn on a header or in the browser.

  | Swatch | Colour |
  |---|---|
  | Red | `#62222C` |
  | Slate | `#324553` |
  | Blue | `#38589F` |
  | Violet | `#463172` |
  | Brown | `#624222` |
  | Olive | `#716A28` |
  | Green | `#2A7947` |
  | Grey | `#606676` |

- **Reserved colours** are not in the palette: orange for editable values, pink for modulation, light green for lights, the focus blue, and the warning red.
- **The family icon** is also in the inspector's title, 16 px, before the module's name, decorative, since the name and the description say the family (round G, G27; `inspector/panel/rows.rs`). A module whose icon follows a choice shows the choice's there, as its header does ([Module icons](#module-icons)).
- **The family name** shows in the header's hover text and the tile's accessible name, in each module browser row beside the family icon, and in help. The header shows no family word: its icon shows the family (round G, G3).
- **The category** stays as a finer label. Search matches it, and help shows it.
- **No family colour is left anywhere** (Implemented with [#944](https://github.com/brylie/LoomDSP/issues/944), 2026-11-30). Besides the header, the family colour (`ModuleView::accent`) reached five places, and each lost it with the header: a meter bar on a display value that runs from zero, the accent mixed toward the text (`controls.rs`; [panel widgets](panel-widgets.md), Meter on a display value), which takes the neutral fill, `Style::meter_neutral`, as every meter on a value that is not a level does; the clock mark on a transport input, the accent mixed halfway to dim text ([panels](panels.md#clock-mark-on-transport-inputs)); the line of a read-only shape preview, the accent mixed toward the text ([panel widgets](panel-widgets.md#read-only-shape-preview)); the patch map's tiles (`input/map.rs`); and the swatch on a module browser row, which the icon replaces. What each takes instead: the clock mark is a solid clock, a disc in dim text (5.18:1 on the tile) with two hands in the tile's colour, since an open ring with a hand is the Phase jack; a shape preview's line takes the signal colour of the output it describes; and the patch map's tiles take the tile colour with its edge, `surfaces.tile_edge` at `canvas.map.tile_edge` (1 px, kind Rule, since the map's tiles only divide space). Nothing takes a family colour: `ModuleView::accent` is gone, and a tile names its icon instead (`ModuleView::icon`), as do `family_colour`, `Style::clock_mark`, and `Style::family_tint`. A shape preview with no output bound draws its line in `surfaces.text_dim`.

### Status bar

| Shown | When |
|---|---|
| Module and cable count, audio device and rate, load, dropouts, input alerts, output warnings, MIDI, the last status message | Always |
| `Learning` | While MIDI learn mode is on ([MIDI learn](midi-learn.md)) |
| The kept error or warning | While there is one, and it is not the last status message |
| Measure and Move camera switches, the frame summary | Only with `--dev`, `--measure`, `--measure-idle`, or `--bench` |

**Its look** (designer, 2026-12-19). The bar is 28 px high (`chrome.bars.stats`) on `chrome.panel_fill`, with no line above it: the tone sets it apart. Its text is `SMALL` (12 px) in `chrome.quiet`, an alarm's in bold, and a figure turns `ERROR_TEXT` only when something is wrong. Groups stand 24 px apart (`chrome.stats.spacing`). With everything on at once, every fixed item fits at the window's minimum width, 1200 px, and the kept error still has room to be read.

**Room for the kept error** (designer, 2026-12-20; navigator ruling, 2026-12-20). A kept error that cannot be read fails its one job, and a performer does not reach for hover text in the middle of a set. So the bar makes room for it in this order:

1. **Short forms.** The input's underruns and overruns show as "↓12 ↑34", MIDI with no inputs as "MIDI: none", and the output's silenced samples as "Bad samples silenced" (navigator ruling #14, the designer's words: "Output silenced" would read as if the whole output were muted). The words ("input underruns 12, overruns 34", "MIDI: no inputs", "Output: bad samples silenced") are the item's accessible text and the start of its hover text, before any more the hover says, such as how many samples were silenced. The bar always shows these short forms, at every width, not only when it is narrow: the symbol and the exact value carry the meaning, and the word is on hover.
2. **The latest message gives way first.** The message that shows the kept error keeps a floor of 120 px (`chrome.stats.kept_floor`), and the latest message shrinks before it, down to nothing: the kept error takes the width its words need, down to its floor, and the latest message has what is left (`a_short_kept_error_shows_in_full_beside_a_long_latest_message`). An all-clear, such as "no feedback loops" after a change, is the latest message, so it is the first to give way. The floor follows the kept error: it is on the kept error's own field, or on the status line when the status line is the one saying it.
3. **Nothing else drops.** Every fixed item stays, the module and cable count and the audio state above all, since they say whether the patch is alive. The dropout counter stays too, even at 0 (FR-PERF-04).

A message that is cut keeps its whole text in its hover text and its accessible node, so a screen reader hears all of it however little shows (`the_status_bar_fits_with_everything_on`, which measures with the fixed text measure so it gives the same numbers on every system).

MIDI shows a count, such as "MIDI: 2 inputs" or "MIDI: none". Its hover text lists the input names, or says "MIDI: no inputs". The fixed items come first. The kept problem and the status message share the remaining width. Each is cut, not wrapped, and its hover text shows all of it.

**A fixed item's severity** (Implemented with [#948](https://github.com/brylie/LoomDSP/issues/948), 2026-11-30; the triangles Implemented with [#944](https://github.com/brylie/LoomDSP/issues/944); navigator, 2026-11-30, extending the designer's F2 to the fixed items). Load, input underruns, output clipping, silenced bad samples, and a recent dropout count each take a tone: Warning (load from 70%, underruns, clipping) or Alarm (load from 90%, silenced bad samples, a dropout count in the 10 seconds after it grows). Both tones draw in `chrome.error_text`, as F2 makes warnings and errors share one colour, and they differ by more than colour: an Alarm item is bold; a Warning item carries the outline triangle and an Alarm item the filled one, before its text; and each item's accessible value adds its severity in a word: load at Warning "high" and at Alarm "overloaded" ("load 78% (max 80%), high"; "load 95% (max 96%), overloaded"). The load's words move with each reading in the live value table, so its severity word follows them as words a screen reader hears after the value (`Access::value_suffix`), which the bar does not show; input underruns and output clipping "warning"; silenced bad samples and a recent dropout count "alarm". Below its Warning threshold an item is plain text. *Why:* with `WARNING_TEXT` gone, colour alone could no longer tell 75% load from 95% (NFR-UX-03).

### Status messages

**Status:** Agreed, M2 ([#493](https://github.com/brylie/LoomDSP/issues/493), 2026-11-03). Severity follows NFR-UX-03: a word as well as a colour.

- **Three severities.** Info has no label. A warning shows `Warning:` and an error shows `Error:`, each in its own colour. The snapshot reports them as `info`, `warning`, and `error`. **Since M2.5** (Implemented with [#948](https://github.com/brylie/LoomDSP/issues/948), 2026-11-30; the two triangles, `icons.warning` and `icons.error`, Implemented with [#944](https://github.com/brylie/LoomDSP/issues/944)'s icon element; designer, 2026-11-30, F2), a warning and an error share one colour, `ERROR_TEXT`, and differ by word and icon: a warning shows the word `Warning:` and an outline triangle, and an error shows `Error:` in bold, the rest of its line regular (a one-line run of rich text), and a filled triangle. A player reads the severity from the word first, then from the icon's weight, and only then from colour. `WARNING_TEXT`, the orange, is gone. *Why:* orange means one thing on every control and message, a value a player can edit, so a warning in orange would read as something to turn (a meter's middle zone, which is a level, takes `canvas.meter_mid`, a token of its own at today's value, so a restyle can split it from `roles.value`); and a severity that rests on the word and the icon holds for a player who sees no colour.
- **A face's whole state is a message of its own kind** ([#946](https://github.com/brylie/LoomDSP/issues/946)). S on a focused face posts it ([module faces](module-faces.md#reading-a-faces-whole-state)). It has no label and no severity colour, it is never kept, and it goes at the next message or after 10 s. Unlike info, a screen reader speaks it: the status bar reports it as a status (`Role::Status`), with a new node for each press, so a second press is spoken too. The snapshot reports it as `reading` ([module faces](module-faces.md#reading-a-faces-whole-state), How it is built). *Why:* the player asked for it with a key, so it must be heard, and it is not a problem, so it never takes the kept problem's slot.
- **Spoken info.** Progress and the result of work the player waits for, such as `Loading "kick.wav"` and then `Loaded "kick.wav" into "Buffer"`, look as other info does, and a screen reader speaks them too: the status bar reports each as a status (`Role::Status`), with a new node each time, so the same words are spoken again (WCAG 2.2, SC 4.1.3, Status Messages). It ends at the next message. Other info stays a label. *Why:* most info repeats what the player just did, and would talk over their next step.
- **A warning and an error are announced** politely, wherever the focus is: each is a status too ([UI layer](ui-layer.md), section 7, rule 33). The same refusal, caused twice, is announced twice. A problem that the app finds again in the background while it is still on screen is announced once, and so is one that a held key causes again and again. A kept problem is announced when it happens, and not again when it moves to its own field.
- **What each one means.** A kept error is a problem that stays true after the moment passes and that the player must act on, or that lost their work. A refused gesture or a problem that fixed itself is a warning. Info and most warnings show as the latest message only. *Why:* if every failed gesture stayed until dismissed, a performer would be clicking × on stage.
- **Kept warnings.** A staged graph commit keeps a waiting message until the engine takes the edit. A lost autosave also stays on screen. It stays true and leaves the player's work at risk, so it stays on screen. But nothing is wrong until a crash, so it reads as a warning, never as an error, and nothing interrupts playing. *Why:* autosave is a safety net, and on stage other things can matter more than a full disk.
- **An error is also the latest message.** So `status` always holds what happened last, and a failed control command replies with its own text. The kept error field appears only when the newest kept error is not the latest message, so the same text never shows twice.
- **One kept problem per cause.** The bar shows the most severe, then the newest. Its hover text lists the others. *Why:* with one slot, a failed save could hide a lost device, and a later warning must not hide an error.

| Cause | Cleared by |
|---|---|
| Audio output | Sound is playing again, or the player chooses a device. No × button ([device changes](device-changes.md)). |
| Audio input | The stream opens, the player chooses an input, or an input is no longer wanted. × allowed. |
| File | A later successful save, open, or new patch. × allowed. |
| Autosave (a warning) | Autosave works again. × allowed, and it does not come back until autosave recovers and fails again. Autosave that is off for the run has only the ×. |
| Graph commit | A commit succeeds or another patch replaces this one. × allowed. A failed commit also reports separately when its undo history was lost. |
| Graphics (a warning) | A new graphics device draws its first frame. No × button: while no device draws, the window's title says so too ([UI layer](ui-layer.md), section 2, rule 12). |
| Other | × or a newer error of this kind. |

Kept problems survive opening another patch, except as the table says.

- **Disabled toolbar buttons say why.** Hold note and Recent have hover text with the reason while disabled, as Undo and Redo do.

### Palette tokens

**Status:** Implemented, M2 (2026-11-27). The panels' colours are the style definition's `chrome` group (`kudelma-style`, since #942), as `kudelma-ui-core` colours; `style.rs` names each, and every view reads them.

| Token | What reads it | Value | Contrast a test pins |
|---|---|---|---|
| `PANEL_FILL` | The window's panels, fields, menus, the module browser | `#22242A` | The background of every ratio in this spec |
| `TEXT` | Body text on the panels | `#E6E8EE` | 12.66 on `PANEL_FILL`, 8.85 on `RAISED` (4.5 needed) |
| `QUIET` | Details, IDs, a closed tab's title, a switch's edge, the scroll thumb | `rgb(0.66, 0.69, 0.75)` | 7.12 on `PANEL_FILL`, 4.98 on `RAISED` (4.5 needed) |
| `ACCENT` | Links, a highlighted row's outline, a switch that is on | `#F5A623` | 5.35 on a dialog (4.5 needed); 1.65 against `TEXT`, so links are underlined |
| `RAISED` | Cards, dialogs, hovered menu items, the highlighted row, and hover text | about `#393D48` | `TEXT` on it 8.85 (4.5 needed) |
| `EDGE` | The rules between parts of the window | `#686E80` | 3.05 on `PANEL_FILL`, 3.28 on the canvas beside it: a mark (Brylie, 2026-12-02) |
| `RAISED_EDGE` | A rule on a raised fill: a dialog's, such as Preferences' | `#83899C` | 3.11 on `RAISED`: a mark |
| `SLIDER_TRACK` | A slider's track | about `#454A59` | 1.76 on `PANEL_FILL`: it only shows the range, and the amber thumb and fill carry the value at 3:1 or more against it (Brylie, 2026-11-27) |
| `FIELD_EDGE` | The border of a text field, a browser's search and Author fields, and a switch's track while off: `QUIET` | `rgb(0.66, 0.69, 0.75)` | 7.12 on `PANEL_FILL` (3 needed, SC 1.4.11) |
| `CARD_FILL` | A modulation card's fill, in the inspector and the Matrix. A card has no outline | `RAISED` at 50% | |
| `SELECTION` | The fill behind selected text in a field, and behind an inspector row lit as a drop target: a dark, muted amber | `#7A5520` | `TEXT` on it 5.45 (4.5 needed) |
| `ERROR_TEXT` | A warning and an error in the stats bar, told apart by their words, an error's bold, and their triangles ([Status messages](#status-messages); F2, [#948](https://github.com/brylie/LoomDSP/issues/948)), and the outline of a refused field (`INVALID_BORDER`) | `#EB6B6B` | 5.06 on `PANEL_FILL` |

`RAISED` and the slider's track (`chrome.slider_track`) are fixed shades beside the app's palette, recorded by printing what the running app used, as exact `f32`s, not derived from another toolkit's palette code (ADR-0018). `EDGE` is `#686E80`, so a rule reaches 3:1 on the panel (Brylie, 2026-12-02); `chrome.raised_edge` does the same on a raised fill. Where a value is "about" a hex colour, `style.rs` holds the exact one.

**Every pair is checked** (#463). One test, `every_colour_pair_the_app_draws_meets_its_minimum` in `style/tests.rs`, lists each colour pair the panels draw as text (4.5:1, WCAG 2.2 SC 1.4.3) or as a control's only mark (3:1, SC 1.4.11) and checks it; a new use of a token is a new row. A developer switch's knob is `PANEL_FILL` on either track (7.12 off, 7.65 on), as a check box marks itself. A slider's track (`chrome.slider_track`, 1.76:1) is the one exempt row, with its reason beside it: its thumb and fill carry the value at 3:1 or more, the track only shows the range (WCAG 2.2 Understanding 1.4.11), and a track grey that passed could not be told from the amber fill (Brylie, 2026-11-27). The fill against the track, 4.35:1, is a pinned row.

*Why:* named tokens let every panel read the same colours, keep the look, and make the next theme (FR-PANEL-06) a change in one file.

### Overlays

**Status:** Implemented, M2 (Agreed by Brylie, 2026-11-20). Each look is built from tokens in `style.rs`, so every overlay reads the same values. A look in capitals with no token of its own (`MENU_PANEL`, `TAG`, `MENU_ITEM`) is the name `style.rs` cites for the tokens its row lists.

| Look | What it is | Value |
|---|---|---|
| `SCRIM` | The full-window wash behind a dialog (the question, the licence chooser) | Black at 40% opacity, as today |
| `DIALOG` (`DialogLook`) | A dialog's box: fill, text, and radius; help, Your patches, Preferences, the licence chooser, and the inspector's chips read it | The `RAISED` fill, `TEXT`, and radius 2 |
| `MENU_PANEL` | A menu's raised surface over the canvas ([Menus](#menus)): `MENU_FILL` with `MENU_RELIEF`, no outline (`MENU_OUTLINE`), radius 8 (`MENU_RADIUS`), 6 px inside (`MENU_PADDING`) | `#33373F`, from `#363A44` at the top to `#30343D` at the foot |
| `MENU_SHADOW` | The shadow under a menu | Black at 35% opacity, offset 4 px down, blur 12 px, as today |
| `CHOOSER_WIDTH`, `CHOOSER_HEIGHT` | The licence chooser's box: 560 wide, at most 720 high, shorter when the window is; its body scrolls between the title and the buttons | 560 by 720 logical pixels at most |
| `FIELD` (`FieldLook`, `FIELD_PADDING`) | A text field `kudelma-ui` draws ([Text fields](#text-fields)): `WELL`, shaded inside its top edge, a 1.5 px border in `FIELD_EDGE` (`chrome.field.border`, kind Stroke, since it is a mark: [The style definition](#the-style-definition); [#948](https://github.com/brylie/LoomDSP/issues/948)), radius 2, 5 px inside | `WELL` with a 1.5 px `FIELD_EDGE` border, radius 2 |
| `INVALID_BORDER` | The danger outline of a field whose text is refused: a value field, the MIDI range pair, and patch info's Tags field | 3 px in `ERROR_TEXT` (`chrome.field.invalid`), twice the field's 1.5 px edge, so the width alone says the text is refused, without colour ([#897](https://github.com/brylie/LoomDSP/issues/897); navigator, 2026-11-30; [open point 21](#open-points)) |
| Family icon | The family icon beside a module browser row's name | 12 px, in the icon colour `#C5CBD3` ([Family icons](#family-icons)) |
| `TAG` | A Your patches tag: a 1 px outline (`TAG_BORDER`) and radius 4 (`TAG_RADIUS`); filled and outlined while it filters, quiet text otherwise | As the open-tab look |
| `MENU_ITEM` | A menu item's looks ([Menus](#menus)): no fill and no outline at rest; the secondary button's raised look while hovered or highlighted, however the highlight got there, and its sunk look while pressed; radius 6 (`MENU_ITEM_RADIUS`); the focus ring on top when the keys moved it | No 2 px primary border on the highlight (Brylie's decision, 2026-11-20): the focus ring marks keyboard focus instead |

*Why:* tokens give every dialog, menu, and later popover one source for its look.

### Menus

**Status:** Agreed (designer, 2026-12-19, the app frame, from the calmer controls prototype). Every menu `menus/panel.rs` draws looks this way: File, View, Open recent, a tile's menu, the probe's, the Panel pane's Arrange, and the cable picker.

- **A raised surface, with no outline.** The fill (`chrome.menu.fill`, `#33373F`) runs from `#363A44` at the top to `#30343D` at the foot (`chrome.menu.shade`, 6%), with a light line along its top edge (`chrome.menu.light`) and the menu shadow under it. Radius 8. *Why:* a menu is an object lifted over the patch, as a raised button is. The shadow and the lighter fill part it from the canvas, so an outline would only add a line. The outline is a token (`chrome.menu.outline`), 0 by default.
- **Rows** are 32 px high, at `CONTROL` size (14 px), with 6 px between the rows and the menu's edge (`chrome.menu.padding`). A row has no outline of its own.
- **The highlighted row is a raised button.** The row under the pointer or the keys takes the secondary button's raised look (`#565C69`), and its sunk look while it is pressed. Its corners are 6. *Why:* the row reads as something to press, with the same body as every other button.
- **Keys sit at the right, quiet.** A row's shortcut and its second line are in the quiet colour. On the highlighted row they take the row's text colour instead (`StateLook::quiet`), because quiet on the raised grey is 3.08:1, under 4.5:1.
- **Lines part groups.** A 1 px line in `chrome.menu.separator` (`#686E80` at 60%), with 4 px above and below (`chrome.menu.separator_space`), is the one line a menu keeps.
- **Only what is on is marked.** A checked item has a tick before its label, and the chosen radio item of a group has a filled dot (`chrome.menu.dot`, 6 px), each in 14 px of room (`chrome.menu.mark`) with 6 px before the label (`chrome.menu.mark_gap`). An item that is off, or a radio not chosen, shows nothing there. The marks are in the row's text colour, not a value's orange: a menu row is not a value on a module. Every row of a menu that has a mark keeps the mark's column, so all its labels start at one place. The roles stay menu item check box and menu item radio, with their checked state, so a screen reader hears the state of each. *Why:* an empty box or ring is a mark that means nothing is there, and the usual desktop menu shows only the chosen state.
- **A named group has a quiet heading.** View's map items are a group named "Map", and a panel item's Show as is one named "Show as". The heading is `SMALL` text in the quiet colour. It is not focusable and has no node of its own: the group's node carries the name, so a screen reader says it once. A line goes above the heading, never between the heading and its items, and one below the group when an item follows it, so that item does not read as one more choice. The map items' IDs are under the group's: `menu/view/map/auto`, `menu/view/map/always`, `menu/view/map/hidden`.

Contrast, measured (WCAG 2.2 relative luminance):

| Pair | Ratio | Floor |
|---|---|---|
| `TEXT` `#E6E8EE` on the fill, top to foot | 9.29 to 10.18 | Text, 4.5:1 |
| `QUIET` `#A8B0BF` on the fill, top to foot | 5.22 to 5.72 | Text, 4.5:1 |
| `#ECEEF2` on the highlighted row `#565C69` | 5.77 | Text, 4.5:1 |
| `#ECEEF2` on the pressed row `#3A3F49` | 9.10 | Text, 4.5:1 |
| `QUIET` on the highlighted row | 3.08 | Under the floor, so the row's text colour is used there |
| The separator, mixed, on the fill | 1.68 | Decoration: the groups' order and headings carry the meaning |
| The fill on the canvas panel `#22242A` | 1.30 | Surface: the shadow and the top light part them |

### Submenus

**Status:** Agreed (designer, 2026-12-19, the app frame). File › Open recent is the one submenu ([files](files.md#recent-files-the-last-folder-and-dropping-a-file)). It follows the WAI-ARIA APG Menu pattern, with the departures listed below.

- **The item says it opens a menu.** It ends in "▸" at the right, where a key would be, and its node says that it has a menu and whether that menu is open (`aria-haspopup`, `aria-expanded`).
- **Beside its item.** The submenu opens at the right of the menu, its first row level with its item. When it does not fit there, it opens at the left of the menu instead. It is never taller than the window: a longer one scrolls, as every menu does.
- **Keys.** On the item, Right, Enter, and Space open the submenu and focus its first item. In the submenu, Left and Escape close it and put the focus back on its item, with File still open. Up, Down, Home, and End move inside the menu that has the focus. *Departure:* Right on an item with no submenu, and Left in a menu that is not a submenu, do nothing. In the APG they move to the next menu of a menubar, and File and View are menu buttons, not a menubar.
- **The pointer**, so a passing pointer never makes menus flicker and a slow hand never loses one:
  1. Resting on the item for `chrome.menu.open_delay` (250 ms) opens the submenu. Passing over it opens nothing.
  2. Resting on another item of File closes the submenu after `chrome.menu.close_delay` (300 ms). Coming back to the item or into the submenu before then keeps it open. The pointer moving off the menus, or onto their padding or a line, closes nothing, as in native menus: only another item says the hand has moved on.
  3. While the pointer moves from the item toward the submenu, inside the triangle between where it left the item and the submenu's two near corners, it highlights no other item and the submenu stays open.
  4. A press on the item opens the submenu at once. A second press leaves it open.
  5. Once open, it stays open until the pointer has rested on another item for the close delay, a press closes it, or a key closes it (WCAG 2.2, SC 1.4.13).
  6. A submenu the keys opened stays open while the pointer moves.
- **Presses.** A press in the submenu leaves File open. A press on another item of File picks that item, as on a native menu: the press is not taken to close the submenu first. A press outside both closes both. Choosing an item in the submenu closes both menus, and the focus goes back to the File button, as after any menu item.
- **Open recent's mark** is a small triangle pointing right, drawn as an icon at the key text's size, 14 px, in the key column, so it reads as "more here". A glyph in the font drew smaller than the keys beside it.
- **Open recent's rows** are 48 px, with two lines: the patch's name at `BODY` (14 px), without `.ron`, since every recent file is a patch, and its folder under it at `SMALL` (12 px) in the quiet colour. The folder starts with "~" inside the home folder. Its middle is cut by its measured width, never by a count of letters, so the cut fits every font, and the end, a letter longer than the start where they cannot be even, keeps the folder's own name. A screen reader hears the whole path as the row's description, and the hover text shows it. A patch that is not there is dimmed and says so in words, never by colour alone: its folder line starts "Not found · ", and its name for a screen reader ends ", not found". After the rows, a line and Clear recent ([files](files.md#recent-files-the-last-folder-and-dropping-a-file)).

### The sidebar

**Status:** Agreed (Brylie, 2026-12-18, the app frame). The right column, with its tabs Inspector, Matrix, and Outline, is the sidebar. The player opens and closes it.

- **Three ways, one state.** The Sidebar icon at the toolbar's right end, View › Sidebar, and Cmd+I (Ctrl+I off a Mac) each open it and close it. The key is a letter with Cmd or Ctrl, so no fn key is needed.
- **It starts closed** each time the app starts. After that it stays as the player left it, also when they open another patch or start a new one. *Why:* the patch is the first thing a player sees, not a form.
- **Selecting a module does not open it.** *Why:* a selection is for moving and playing; the sidebar opens only when the player asks.
- **A command aimed at one of its parts opens it:** O for the Outline, a branching cable's jump list, a tab chosen by a script, and Edit's rows from the Panel pane.
- **Closed, it takes no room and no keys.** The canvas takes its width, none of its parts is a focus stop, and Ctrl+Tab passes it by. Closing it while the focus is in it puts the focus on the Sidebar button, as closing the Panel pane puts it on View.
- **Beside the canvas, never over it,** at the window's right edge, so it hides no module or jack.
- **One large module.** It is drawn on the tile's surface (`surfaces.tile`, `#2B2E35`), so its sunk boxes read as they do on a tile. No line marks its edge: the difference in tone and a soft shadow over the canvas do (`chrome.sidebar.shadow`, black at 35%, 4 px to the left, a 16 px blur). The shadow is drawn by a panel of its own over the canvas's right edge (`sidebar::edge_id`), after the canvas, so the canvas does not cover it; it has no key, so a press under it still reaches the canvas (`the_shadow_over_the_canvas_takes_no_pointer`). *Why:* a line round every part is what makes a window look busy, and the canvas is 1.23:1 against the tile, so the tone alone is a quiet edge.
- **Tabs.** Inspector, Matrix, and Outline, in `CONTROL` (14 px), with no fill and no outline. The open tab is in `chrome.text` with a 2 px line under it in the same colour (`chrome.sidebar.underline`), 11.10:1 on the sidebar, so it is marked at 3:1 or more without colour (WCAG 2.2, SC 1.4.11). The others are `chrome.quiet` and brighten to `chrome.text` under the pointer. The line is never orange: orange is a value the player set. The keys follow the APG's [Tabs](https://www.w3.org/WAI/ARIA/apg/patterns/tabs/) pattern (ui-layer.md, section 6).
- **Room.** 16 px round the content (`chrome.sidebar.margin`), and 8 px from one row to the next (`chrome.sidebar.row_gap`). The width is fixed at `chrome.right_column`; a player cannot drag it. Brylie asked for a resize from 300 to 520 px only if it is cheap (2026-12-18), and it is not: a resize only by dragging fails the keyboard (WCAG 2.2, SC 2.1.1), and the APG's [Window Splitter](https://www.w3.org/WAI/ARIA/apg/patterns/windowsplitter/) that keeps its width is work of its own.
- **The Outline and the Matrix** take the same look, so switching tabs does not jump between two styles (designer, 2026-12-19). Text is `BODY` or `CONTROL` (14 px). An Outline row, and a jump list's, is at least 32 px high (`chrome.sidebar.row`), with no outline: the current row is raised (`chrome.raised`) and in `chrome.text`, with a 2 px line at its left in the same colour, 11.10:1 on the tile and more on the raised fill (`sidebar::chosen_line`). The other rows are quiet text that fills under the pointer. A row that holds others starts with a drawn mark at the key text's size, 14 px, in the row's text colour, as Open recent's: `icons.submenu`, pointing right, while it is closed, and `icons.expanded`, pointing down, while it is open; a screen reader hears the row's expanded state, not the mark (designer, 2026-12-19). A click on a grouping row, which has nothing else to select, such as Not heard or a feedback loop, opens or closes it anywhere on the row. A click on a module row selects it, as before, and a click on its mark opens or closes it: the mark has a target of 24 px (SC 2.5.8) at the row's left, so it need not be hit exactly. The keys stay the APG [Tree View](https://www.w3.org/WAI/ARIA/apg/patterns/treeview/) pattern's: Right, Left, and Enter (`a_click_on_a_grouping_row_or_a_mark_opens_and_closes_it`). A Matrix card has no outline: its fill groups its parts, its cells are selects, sunk as every select is ([Selects](#selects)), 32 px high, and the chosen card takes the same line at its left. Gallery views `outline` and `matrix`. *Why the text colour:* orange marks the player's hand, and the focus colour marks the keyboard's place, which can be on another row at the same time, so neither can say "current" (designer, 2026-12-19).


### The inspector

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#948](https://github.com/brylie/LoomDSP/issues/948); the ports' jacks and the warning triangles Implemented with [#944](https://github.com/brylie/LoomDSP/issues/944), 2026-11-30, Divide's Reset counts with [#947](https://github.com/brylie/LoomDSP/issues/947)). This section says what the inspector shows. Implemented with #948 (2026-11-30): where each port connects, in the canvas hover's words, under its line, and a warning's word and border; a refused field (a typed value, the MIDI range pair, a tag) shows "Warning:" and its reason under it, which is also what a screen reader hears.

**Its look** (designer, 2026-12-19, the app frame, A3):

- **The header:** the module's family icon, its name at `HEADING` (16 px), and at the right a **?** icon button, Plain, named "Help for Filter" and with the hover text "Help", which opens the module's help. Under them, the description at `BODY` (14 px) in `chrome.quiet`.
- **Sections** (Parameters, Displays, Inputs, Outputs) each start with a heading at `HEADING` in `chrome.quiet`, with 24 px above it (`chrome.sidebar.section_above`) and no line. *Why:* the room and the quiet heading part the sections; a line under every heading is the clutter the [calmer controls](#shared-measures) removed from the tiles.
- **Pins** (designer, 2026-12-19; Brylie chose "pin to expose" for the sidebar, 2026-12-18). A row that can go on a surface ends its label line with a pin, after the value box or the switch; a **Displays** row ends its label line with one. It is a quiet icon button, `icons.pin` at the key-text icon size (16 px, `icons.header`) centred in a target of 24 px, the ×'s:
  - **Off:** the push-pin's outline in `chrome.quiet`, no fill, in the Plain role.
  - **On** (the item is on that surface): `icons.pinned`, its body filled, in `chrome.text`, pressed in with the Secondary role's pressed look and corners (`buttons.secondary.pressed`, #3A3F49, sunk), as the Sidebar icon is while the sidebar is open. Never orange: the item's place is a view, not a mode of the player's hands, as the Sidebar icon is.
  - **Its name** says what it shows where, the same pressed or not, as a toggle's name is, never "Hide Cutoff…" while pressed, which would say the opposite of what a press does: "Show Cutoff on the panel" at the top, "Show Cutoff on Voice" inside a sub-patch. Its pressed state is the button's `aria-pressed`. Where the surface item has another name, its hover text and its description add "As Cutoff 2".
  - **A press** exposes the item, or unexposes it, as the canvas menu's Expose and Unexpose do, with the same status line ([sub-patches, Exposing](sub-patches.md#exposing)). Space and Enter press it. A pin that cannot act says why in its hover text and its name, and stays a stop.
  - **A sub-patch tile's own rows** are its surface's items, so in place of a pin they have the sidebar's quiet ×, named "Remove Cutoff from Voice", which unexposes the item as one step of Undo; nested in another sub-patch, the row's pin for the outer surface follows it. *Why not a second pin:* two pins side by side look like one control told apart only by their names, and a toggle only changes its state: it never takes its own row away (designer, 2026-12-19; the [APG Button pattern](https://www.w3.org/WAI/ARIA/apg/patterns/button/)). Where the two surfaces have one name, the names add "(this tile)" and "(outer)".
  - **A crossing grid's rows.** On a sub-patch tile, the rows of one whole crossing grid go together under the grid's surface name, "Routing", in the inspector's section heading style (`HEADING_TEXT` in `chrome.quiet`). Each row shows only its crossing, "In 2 to out 1" and "Mute in 2 to out 1", whole at the inspector's narrowest width. Its screen reader name and its hover text keep the whole name, "Routing: In 2 to out 1", so the seen words are part of the spoken name ([WCAG 2.5.3](https://www.w3.org/WAI/WCAG22/Understanding/label-in-name.html)), and MIDI learn and the status line still name the grid. A screen reader hears the grid's rows as a group named "Routing". The grid's group, and the first row after it, keep a section's room above them (`chrome.sidebar.section_above`), so a row that follows, such as Cutoff, does not read as part of the grid. *Why:* cut in its middle, every crossing's name kept only its first and last letters, so the rows looked alike, and a row that cannot be told from the next one is no better than a missing control (navigator, 2026-12-24).
- **The label gives way first.** A label too long for its line is cut in its middle with "…", so its start and its end stay seen ("Routing: In 2…out 1"), and its hover text starts with the whole name. The value box, the switch, the × and the pins always keep their room, at the inspector's narrowest width too. *Why:* a control that cannot be seen cannot be used, and a sub-patch's rows carry long names, such as "Routing: Mute in 2 to out 1" (navigator, 2026-12-24).
  - **One pin column.** Every row of a list with pins keeps the column's room at the end of its label line, the most buttons any of its rows has, also a row with none, and a modulation card's depth line keeps it too, so the value boxes and the depth boxes end on one right edge. With a bar under the value box, the pins sit on the box's middle line.
  - *Why a pin:* it says "keep this on the panel" in one mark at the end of the row, in place of a line of words under every parameter.

For a selected module, the inspector shows signals and states in the role colours, each with its second cue, as the tile does:

- **Ports.** Each port's row starts with its jack, drawn as on the tile: its type's colour and shape, hollow when unpatched and filled when patched. Then come its label, its type and range, and where it connects: the module and port at the other end of each cable, or, for an unpatched input, what it reads.
- **Values** are in the editable-value orange, as on the tile.
- **Divide's Reset counts,** a button that resets its two counts, as the meter's Reset clip does ([module faces, Divide near zero](module-faces.md#divide-near-zero)). It comes with Divide's face, in [#947](https://github.com/brylie/LoomDSP/issues/947), not with the rest of this section.
- **Modulation.** A parameter that something modulates shows a pink line for each source, a cable into its input or an assignment, and the row says in words which one it is. An assignment's line is a bar in the assignment colour (`roles.assignment`), `chrome.panels.depth_bar` (2 px) high, under its value box, clear of the focus ring (`chrome.focus.gap` plus `chrome.focus.width` below the box), and as wide as the box's travel (navigator, 2026-12-19):
  - **Under a card's depth box,** it grows from the box's middle, where 0 is, toward the depth's sign, as far as its size: −40% fills 40% of the left half. It is drawn whether the assignment is on or off, as the box's number is.
  - **Under a parameter's value box,** it spans the range the enabled assignments can reach, from `low` to `high`, as the tile's [range arc](modulation.md#seeing-assignments) does, on the box's own travel. It is not drawn when no assignment is on or the range has no length.
  - *Why a bar:* it shows the sign and the size at a glance, as the arc on a tile's knob does, and the sum bar matches it. It is a picture only: the box's number is the value, so nothing rests on the colour (NFR-UX-03). *Why not a line down the card's left edge:* that says nothing about the depth, and in the Matrix it would meet the chosen card's line.
- **One "Add modulation…" button for the module** (Implemented with #948, 2026-11-30), at the end of the parameter list, in place of one under every parameter ([#495](https://github.com/brylie/LoomDSP/issues/495), Part 3; Decisions). It opens the assignment chooser for a parameter the player picks, with the sources listed as today ([modulation](modulation.md)). It is an ordinary button, a Tab stop that Enter and Space press. Nothing in the inspector appears only on hover. *Why:* a button under every parameter makes the inspector about twice as tall as its parameters, and a button shown only on hover cannot be reached from the keyboard (WCAG 2.2, SC 2.1.1) or on a touch screen. Dropping an output on a parameter's row still makes an assignment to that parameter.

**The assignment chooser** ([#948](https://github.com/brylie/LoomDSP/issues/948)). One chooser, opened in the inspector under the button, with two lists, one above the other:

1. **The parameter list:** the module's parameters that take a new assignment, in the inspector's order. They are the rows an output can be dropped on today: a parameter that shapes the graph, such as a voice count, is not listed, and nor is one whose control on the panel takes no modulation. On a sub-patch's tile, the list is its surface's rows, and the sources come from the tile's level ([sub-patches](sub-patches.md)). Each entry is the parameter's label, with its number of assignments when it has any ("Cutoff, 2 assignments").
2. **The source list:** every output at the current patch level, as [modulation](modulation.md) lists them, for the parameter chosen above. An output that already drives that parameter is listed greyed, said as unavailable with the description "Already modulates Cutoff" (the parameter's label), and cannot be picked. A greyed output can still be the highlighted one, and so is said as selected, as the APG's Listbox allows for a disabled option.

Each list has a small caption above it, "Parameter" and "Source", in `SMALL_TEXT` and the quiet colour, and the listbox's accessible label is the same word. *Why:* a sighted player sees which list is which without the screen reader's words.

- **Which parameter is chosen when it opens** (Brylie's decision, 2026-11-30). The parameter of the inspector row last edited since this module was selected: its value changed, its control was pressed, its knob on the tile was turned, or an output was dropped on it; a pick in the chooser marks its row, as a drop does. An edit on another module, such as Space running the Transport, marks nothing. Keyboard focus marks a row only while nothing on this module was edited since it was selected; then the row that last had the focus is chosen. The button and the chooser's two lists never mark a row. With no mark, the first in the list. *Why:* a player who has just turned Cutoff and then tabs to the button means Cutoff, though Tab passed other rows on the way, and the chooser saves them finding it again.
- **Cancel is the button itself.** While the chooser is open, the button reads Cancel, as today's does, and pressing it closes the chooser with no change. There is no second Cancel, and one chooser is open at a time.
- **Keys.** Each list is a listbox, as the APG's [Listbox](https://www.w3.org/WAI/ARIA/apg/patterns/listbox/) pattern describes, with one stop. Opening the chooser puts the focus on the parameter list. Tab moves from Cancel to the parameter list and then to the source list, and Shift+Tab back. Up and Down move the choice inside a list and stop at its ends, Home and End go to the first and the last, and in the parameter list the source list follows it at once. Each move scrolls the inspector so the chosen or highlighted option is on screen, since it is the list, not the option, that has the focus. Enter or Space on a source that can be picked, or a click on it, makes the assignment. Escape closes the chooser with no change, from anywhere in it.
- **After a pick,** the chooser closes and the new assignment's card shows under its parameter's row, as after a drop; the focus goes to that card's depth box, since the depth is what a player sets next. After Escape or Cancel, the focus is on the button, which reads Add modulation… again.
- **When the tile has no row left** that takes an assignment, as when a slot's part is taken out, the button goes and the chooser closes.
- **When nothing can be picked:** when every output at this level already drives the chosen parameter, the source list says so above the greyed outputs: "Every output here already modulates Cutoff.", with the parameter's label. The parameter list still moves, so the player can choose another.
- **A refused value's reason is said in one place.** The line under the field, "Warning: <reason>", is a status node, so a screen reader says the reason as it appears, and the field's node gives it as its description. While the line shows, the status bar does not repeat the reason: a stopped save says "Patch not saved: fix <field> first"; with the field not shown, it says "Patch not saved: <field>. <reason>". When the line is gone, as after the field loses its focus and drops the text, the status line carries the reason. The reason's hover box stays inside the window, `chrome.hint.margin` (6 px) from every edge.
- **A warning** shows as an outline triangle, a word, and a red border, never as colour alone (an error, as in the status bar, has a filled triangle and its word in bold). The triangle and the border are in `ERROR_TEXT`, 3:1 or more on the sidebar and on `RAISED`. The word is in the warning red's text tint, `roles.warning_text`, `#F09090`, because `ERROR_TEXT` is 4.43:1 on the sidebar's tile surface and 3.54:1 on `RAISED`, both under the 4.5:1 that words need. The tint is `ERROR_TEXT` mixed a quarter of the way to white: 5.89:1 on the tile, 4.70:1 on `RAISED`, 6.72:1 on `PANEL_FILL`, and 7.22:1 on the canvas (navigator, by the designer's E12 rule, 2026-11-29 and 2026-11-30; [open point 19](#open-points); the sidebar on the tile, 2026-12-19). It is a role tint, beside Phase's, and the same tint is a warning's or an error's text on a tile. The panels' pair test (`every_colour_pair_the_app_draws_meets_its_minimum`) lists the word in `roles.warning_text` on the sidebar and on `RAISED` at 4.5:1, beside the icon and the border in `ERROR_TEXT` at 3:1.
- **On a raised fill,** a Phase jack takes its tint `#C3A6EA` (5.15:1 on `RAISED`), because the Phase colour is 2.46:1 there. **A role colour under its floor switches to its own tint, never to another hue,** so it keeps its meaning.

*Why:* a player who learns the jack's shapes on the canvas reads the inspector with no second key, and a player who cannot tell the colours apart still has the shape, the fill, and the words.

### Token export and gallery

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#949](https://github.com/brylie/LoomDSP/issues/949)). How the gallery is compared is decided for M2.5 (Brylie, 2026-11-29; [open point 8](#open-points)); [#213](https://github.com/brylie/LoomDSP/issues/213) stays open for the wider question. **Implemented with #949** (2026-12-02), as [As built](#as-built) says. Its views at 200% wait on the interface scale ([#525](https://github.com/brylie/LoomDSP/issues/525)).

**The export.** The code writes every token to one JSON file that a design tool reads, and CI checks that the file is current (NFR-OSS-10). For each token it gives:

- its path and its value;
- the role it plays;
- the surfaces it is checked on, and its floor;
- its measured contrast on each of those surfaces;
- its nearest role colour, with the ΔE and the vision in which that distance is smallest.

It also gives the on-screen thresholds of the [level-of-detail](#level-of-detail) steps, the jack and activity ring sizes for each signal type, the sizes of the selection edge and the focus ring, and the motion limits: the faces' frame rate and how reduced motion steps ([module faces](module-faces.md)).

The contrast and colour-difference tests read the tokens the export reads, through the same walk (`Style::visit`), so the figures a designer sees in the file are the figures CI checks.

**How the file is written and checked**.

- **One fixed path:** `docs/design/style-tokens.json`, in the repository, beside this page. The code that writes it takes no path from an argument, a variable, or a file, so nothing can point it elsewhere.
- **Written only on purpose,** as reference renders are: `KUDELMA_UPDATE_TOKENS=1 cargo test -p kudelma-style` writes it, and a person commits it.
- **Checked in memory.** A `kudelma-style` test builds the JSON from `DARK` in memory and compares it with the committed file, byte for byte, and fails with the first path that differs. It never writes, so CI, which never sets `KUDELMA_UPDATE_TOKENS`, cannot change the file it checks. The JSON's keys are in the walk's order and its numbers in one fixed format, so the same definition gives the same bytes on every platform.

**How the gallery runs in CI**.

- **A fixed text measure.** Each view lays out with a `TextMeasure` of the gallery's own, which gives every character of a style a fixed advance and line height, never the system's font. So every box laid out around text sits in the same place on every platform, and the paint lists and the canvas's instance data compare as [below](#token-export-and-gallery) says; text runs are still compared by their text and style alone, as Brylie decided (B1, below). The PNG captures use the real fonts, since people look at them.
- **Repository fixtures only.** Every view is built from files in the repository (the gallery's own patches beside the test widgets patch) and the built-in modules, with a preferences file the gallery writes itself in a temporary folder, its "Your name" fixed to `Gallery`, so nothing from the machine that runs it, no user's name, path, or device, reaches a picture or a paint list.
- **Pictures stay local.** CI draws no PNG captures: a person draws them with `mise run gallery-pictures` when they want to look. CI's gate is the paint lists and instance data alone.

**The gallery** is a set of pictures that the app's own code draws, so a change that moves a mark by accident shows in review (NFR-OSS-10). It holds:

- every widget, and every button role in each of its states;
- one tile for each face kind that is built, and each face's reduced-motion form;
- the shape previews, each with its live shape;
- one tile at each level-of-detail step;
- the jack states: each signal type hollow and filled, with and without the activity ring, on a hovered row and on a focused row;
- selection and focus, alone and together, on a tile, and a selected cable (a cable takes no keyboard focus in M2.5, [Selection and focus](#selection-and-focus));
- the open [Panel pane](panels.md#the-panel-pane), with a focused knob whose value is past its range, and with the meter that a highlighted item of More names;
- a panel that is [arranged](panels.md#edit): with nothing selected, with an item that is selected and focused at once, with several selected, with the Arrange menu and its items that are off, with an item's menu, and with the inspector of an item;
- a patch of three tiles with cables and a modulation assignment;
- the toolbar's File menu, with its keys and an item that is off, and its View menu, with a check box item and a group of radio items;
- the inspector for a selected module.

Each view also shows in protanopia, deuteranopia, and tritanopia simulations. A view of something not built yet, such as a larger view, joins the gallery with the work that builds it. The [test widgets patch](../../examples/dev/test-widgets.ron) is where it starts.

**How CI compares the gallery** (Brylie, 2026-11-29, extended on 2026-11-30; the plan's question B1). Each view's gate is what it draws, as plain data, in two parts:

- **The panels' paint list:** the boxes, colours, and text runs with their styles that the panels record when they paint, through `kudelma_ui::paint`'s recording painter (`testing::Recorder`). The canvas's own text, its titles, labels, and values, is in its paint list too, and is recorded the same way.
- **The canvas frame's instance data:** most of what the canvas draws is not in a paint list. Its tiles, jacks, cables, knobs, faces' curves and rings, traces, and the overlay's rings and edges are instances its GPU pipelines draw (ADR-0010), so the gallery records, for each canvas view, the frame the renderer would be given: the scene's shapes and cables, the controls' arcs, shapes, and lines, the traces' segments and fills, the overlay's shapes and cables, and the text bars, each as its list of plain numbers and colours. It needs no GPU: the gallery builds the frame, as `CanvasInput::frame` does for the window, and never uploads it.

Both are plain data and need no GPU, so they gate on every CI job, the same on every system. **Numbers compare equal within 1/64 of a logical pixel**, and colours within one step of 8 bits a channel, so the last bits of a logarithm or a sine, which may differ between platforms' maths libraries, never fail a run, while any move a player could see does: a fixture whose one jack is moved by 1 px fails its view, and the same fixture unmoved passes (a test of the gate itself). Text runs are compared by their text and style, and their positions are left out, because the system font differs from one platform to another. A key that a Mac calls by another name, such as "Cmd+A", is stored as the other systems call it, "Ctrl+A"; boxes laid out around text use the fixed text measure above. A single-line text field's selection, caret, and composing underline do too: the recording painter places them by its measure (`Painter::field_geometry`), where the window's painter keeps the field editor's. A test records every view a second time with the interface font swapped for the system's monospace one and requires the same lines, so a box a font places fails on any machine, not only on the one whose fonts differ. A stored reference is updated on purpose, as reference renders are. Over every view's text runs, the gallery also checks that a run drawn in a role colour takes a token the floors' list of text roles names ([How the definition is built](#how-the-definition-is-built)), so light off, or a role under 4.5:1 with no tint, never becomes text unseen. Linux CI also captures each view as a PNG with its software renderer, and attaches the images to the run as artifacts for people to look at; they are never compared. *Why:* pixel captures differ by GPU, driver, and font, so a pixel gate would fail on changes nobody made, while the paint list and the instance data change only when what is drawn changes. A gate on the paint list alone would miss a moved jack, a wrong cable colour, or a thinner ring, which are instance data.

#### As built


**The export's format** is the W3C Design Tokens Community Group's, its first stable release, the Design Tokens Format Module 2025.10, so a tool that reads that format reads the file with no adapter. The file says so in its own `$extensions`.

- **Each token** is a leaf in nested groups that follow its path, `roles.audio` under `roles`. It gives `$type`, `$value`, and its doc comment as `$description`:
  - a colour is `color`, its value sRGB components from 0 to 1, its alpha, and its six-digit hex;
  - a size, spacing, radius, stroke, or rule is `dimension`, a value in `px`;
  - a ratio is `number`, and an angle too, in radians;
  - a weight is `fontWeight`, on the 1 to 1000 scale.
  - a font family is `fontFamily`, its value the family's name.
- **Kudelma's own data** sits under `$extensions."org.kudelma"`:
  - the token's kind;
  - for a colour, its use (role, tint, surface, text, mark, fill, decoration, shade, inactive, or swatch), each surface it is checked on with its floor and measured contrast, and its nearest role colour with the ΔE and the vision in which that distance is smallest;
  - for a number a floor binds, the floor and its bound.
- **The file's own `$extensions`** give the level-of-detail edges, each signal type's jack (shape, size, reach, activity and hover rings), the selection and focus groups, the motion limits, and the icons' path data, which the format has no type for.
- **The motion limits** are constants in `kudelma-style` (`limits.rs`): the faces' tick of 1/30 s, the reduced-motion step of 250 ms, the snapshot of 1 s, and the slide of a tile that grew, 200 ms ([free places](free-places.md#a-tile-that-grows)). A ring the transport drives steps once per beat. The canvas and the app read the constants from there, so the code and the file hold one value. A signal role's jack shape is `SignalRole::jack` in `kudelma-style`, which the app reads, for the same reason.
- **Every colour token has a use** in one table (`uses.rs`), and a colour token with none fails a test, so a new colour says what it is when it is added. The contrast floors iterate that table, reading each colour through `Style::visit`, so the figures in the file are the figures CI checks. A surface can also be a colour made from tokens, such as the ghost over the panel: the table names it `made.` and its function's name (`made.ghost_on_tile`), and the floors and the file both read it through `uses::surface`. A decoration, a shade, an inactive control, and a swatch are checked on nothing (rule 9; WCAG 2.2 exempts an inactive control). The edges, each with its use and every surface it sits on: `chrome.edge` draws the rules between parts of the window, a mark at 3:1 on the panel and on the canvas beside it (Brylie, 2026-12-02), except at the sidebar, which its tone and its shadow part from the canvas; `chrome.raised_edge` draws a rule on a raised fill, a dialog's, at 3:1 on it; a field's border is `FIELD_EDGE`, checked on the panel and on the sidebar; a slider's track has its own quiet token, `chrome.slider_track`, a decoration at 1.76:1, so the amber fill and thumb, which carry the value, read apart from it (the Agreed surfaces table; WCAG 2.2, Understanding SC 1.4.11); the module browser's floating panel and Your patches' picked row are edged in `chrome.quiet`, since the panel has no shadow and a fill close to the canvas's, so its outline is its only edge, and the picked row's outline marks a state. A modulation card has no border: its fill sets it apart.
- **The same bytes everywhere.** The file is written by hand-written code with keys in the walk's order, a token's number as Rust's shortest form, contrast to 2 decimals, and ΔE to 1. Git keeps it with LF line endings on every system (`.gitattributes`).

**The gallery** is `crates/kudelma-app/src/gallery_tests.rs`, with one reference per view in `crates/kudelma-app/gallery/`. `KUDELMA_UPDATE_GALLERY=1 cargo test -p kudelma-app gallery_tests` writes them.

- **How a view is built.** It opens one of the gallery's patches (`examples/dev/gallery-faces.ron`, `gallery-jacks.ron`, `gallery-three.ron`, `gallery-panel.ron`, `gallery-edit.ron`) or the test widgets patch. It lays out with the recording painter's fixed text measure (`Ui::with_fixed_text`), points the canvas with a level's camera, and runs the engine a fixed number of frames, feeding its readings to the app straight from the monitor at the harness's own time. It then records every layer's paint list and the canvas frame (`CanvasFrame::record`, built by `CanvasInput::drawing` with no GPU).
- **The views**, 36 of them:
  - `widgets`;
  - `buttons` (each role normal and turned off), `buttons-focus`, and each role hovered and pressed;
  - `faces` (a response curve, two number lines, three rings), `faces-reduced`, and `faces-focus`;
  - `detail-full`, `detail-reduced`, and `detail-jacks`;
  - `jacks`, `jacks-hover`, and `jacks-focus`;
  - `three-tiles`, `selection`, `selection-focus`, `cable`, `live-shape`, `inspector`, and `inspector-focus`;
  - `panel` and `panel-meter`, the pane in Play;
  - `panel-edit`, `panel-edit-focus`, `panel-edit-several`, `panel-edit-arrange`, `panel-edit-menu`, `panel-edit-label`, and `panel-edit-rows`, the pane in Edit;
  - `question-restore-smallest`, the question about unsaved changes before a recovery copy is restored, in the smallest window.

  A test checks the list against everything this section asks for.
- **A selected cable.** The app selects no cable yet: the canvas draws a selected cable's look when its model names one, and the `cable` view names one there.
- **The three colour-vision simulations** are pictures: the gate stores and compares the normal vision only, since a simulation is a function of the colours it maps.
- **The pictures for people.** `mise run gallery-pictures` draws each view with the real fonts, in the normal vision and the three simulations, as PNG files in `target/gallery`. It needs a GPU adapter (on Linux without one, Mesa's software Vulkan, lavapipe). A drift failure names the command. CI does not run it: the pictures are never compared, and drawing them took 4 minutes of every run.
- **Drawing, not the accessibility tree.** The gallery records what is drawn. What a screen reader meets is checked by the tests that read `ui.a11y_tree()`, which the accessibility criteria rest on.
- **Tests of the gallery itself:**
  - each view records the same twice, shown by the two draws of the font check, with a third draw to tell a changing view from one that reads a font;
  - a jack moved 1 px fails the gate, and the same jack unmoved passes;
  - a move of 1/100 px and one 8-bit colour step pass, and two steps fail;
  - role-coloured text takes a text role;
  - a view reads its preferences from its own temporary folder, "Your name" `Gallery`.

### One module at a time

**Status:** Implemented (2026-12-03).

A developer looks at one module alone, in the app or as one picture. *Why:* a new module must look finished, and a full patch hides small faults. How to use it: [Looking at one module](../dev/module-view.md).

Three words are used here. A **hollow** module has no cables. A **driven** module has test signals cabled into it. A **cell** is one picture on the sheet.

#### The module view

`--module core.filter.multimode` opens a new patch with that module.

1. The ID works with or without its version.
2. The module is number 1, so `--focus 1:cutoff`, `--select`, and control commands have a fixed address. The Transport is number 2. If the module is the Transport, it is number 1 and there is no second one.
3. The module opens hollow and unselected. `--drive` cables the test signals into it.
4. The Transport, the sources, and the Scopes stand 4,000 units or more from the module. The opening view does not show them, except on a canvas wider than about 6,500 px, which can. The patch is made before the window has a size, so no distance is enough for every window. Home and F zoom out until everything shows.
5. The view opens centred on the module, at the largest zoom where the whole tile fits. That zoom is at most 200% and at least the default zoom. `--zoom` and `--center` override it for a picture. Nothing else differs from a normal patch: New, Open, Home, and F frame as they always do. A `--measure` run looks at the middle of the tile, at the default zoom, unless `--zoom` or `--center` says otherwise.
6. It never offers or keeps a recovery copy. *Why:* a test patch is not work to give back after a crash, and a test run must not ask about a player's copy. The "save changes?" question stays, because a real patch can be opened in that window.
7. An ID that cannot open ends the app with status 1, before any window opens. The message says why:
   - unknown: the module browser's matches for the ID's last part, or else the IDs in the same category;
   - internal: the module never shows on the canvas;
   - a `test.` ID: it needs `--test-modules`.

#### The module sheet

`--module-sheet` writes one labelled picture of the module's states and exits, with no window, audio, or MIDI. The pictures are for people: nothing compares them.

8. The cells, in order. A cell that does not apply is left out: a module with no control has no hovered or focused control, for example.

   | Group | Cells |
   |---|---|
   | Close | the opening zoom, first and largest, alone in its row |
   | Level of detail | 100%, default zoom, Reduced, header and jacks |
   | Pointer and keys | the hover text of the first control, with the pointer on it; one control focused, at its widest text; each face handle shown, focused; each with the pointer on it; each dragged; one cell of a step grid focused, in view; one port focused; selected and focused together |
   | Values | every control at minimum; at maximum; one cell for each choice of each mode |
   | Widest text | every control at its widest text, at 100%; left out when no control always shows its text |
   | Modulated | an LFO on every control that takes modulation, depth 0.25 |
   | Cases | the module's own named cases, each a cell |
   | Small faces | a taps face at 120 × 60 px, with no readouts, and at the smallest size with its readouts: 120 × 75 px for one row, 120 × 90 px for two |
   | Driven | full motion; reduced motion |
   | Colour vision | the driven cell in protanopia, deuteranopia, and tritanopia |
   | Step attributes | for each step grid's [attribute picker](panel-widgets.md#step-grid): one driven cell for each view past Value, its steps holding a mix of attributes, on gates and off; the picker focused with its list open |

   That is at most 19 cells, plus three for each face handle shown at default values, two for a taps face at its small sizes (120 × 60 px, and the smallest with its readouts: 120 × 75 px for one row, 120 × 90 px for the Delay's two), one for each mode choice, four for each attribute picker, and one for each named case. The count never grows with the number of controls. A parameter that shapes the graph, such as a voice count, takes no LFO, because no assignment can reach it.
9. A **mode** is a parameter that decides which controls, choices, or graph show, or which span another value reads in, as Drive's Mode sets the dB span of its Drive. Its cells change one mode at a time, with the others at default. The choice that is the default says so in its label. The minimum, maximum, and widest text cells keep every mode at default, so they do not show the extremes of a hidden control. A transient parameter (a held button) is never set.
10. The widest text is measured in the real font. Each parameter is tried at 257 even steps, which include both ends. Named choices are all tried. Each different text is measured once. *Why:* a seed has 65,536 values.
11. Only a number box and a choice box always show their text, unless they are a mode. A module with neither has no widest text cell. *Why:* on knobs and faders that cell looks like the maximum cell, and nobody can tell why it is there. A knob shows its value only while it has the focus. So the focused cell takes the control whose text can be the widest, at that text. Both cells name the control and the text in their label: "Cutoff focused, widest text 20.0 kHz". The text of a face's handles is no part of this: a face's own tests check that it fits ([module faces](module-faces.md)).
12. A face with several handles has the keys on one handle in each focused cell, named in the label: "Face handle focused: Time". A face with one handle has no inside to enter, so the face itself has the keys, and the label names no handle. Each **dragged** cell has its own patch: the canvas's own input presses the handle and moves the pointer 40 px right and 20 px up, without letting go, as a player's pointer does, and what the drag sets reaches the module. So the cell shows the handle and its twin where the drag took them, and what a face shows during a drag. *Why each handle:* the second handle of a face, such as the Delay's Feedback, is as much the face's as the first.
13. Every cell runs the engine before it is drawn: the Modulated and Driven cells for 1.1 seconds, and the others for a quarter of a second. *Why:* with no run nothing is measured, so a ring has no hand and a face says no reading, which a player never sees while audio plays. The reduced-motion cell is left out when the module has no face, light, meter, or other live display. The sheet turns reduced motion on before the run, plays the run in steps of 250 ms, and moves a clock of its own by the same time. So the marks that step every 250 ms, which are the dots, number lines, and rings, are the same each time, on a fast or a slow computer. Lights do not step here: a level light shows its value at the end of the run, and a trigger light counts the triggers of the last 100 ms. Only the sheet and tests use that clock; the running app always follows the system's.
14. **Layout.** Each cell is the tile at its zoom, plus the room that rings and jacks need. The hovered cell is wide enough for any hover text. The close cell is alone in the first row. *Why:* beside it, small cells leave a tall hole under them. Every other row has at most three cells. Cells in a row line up at the top, and the label is above the cell. No cell shows the patch map. Cables to the test signals stop at the cell's edge.
15. **Named cases.** A module may have named cases, kept with the sheet (`module_sheet/cases.rs`), not in its descriptor: each sets some values, by parameter name, with a choice named by its words, and may set the tempo on the patch's Transport, put an LFO on one parameter at depth 0.25, and put the keys or the pointer on the face handle that moves a parameter. A case with an LFO is played as the Modulated cell is. A case that names a parameter, a choice, or a handle the module does not have is an error. *Why:* a face's states that matter, such as a delay time held at its limit or two handles that meet, come from values set together, which neither the extremes nor one mode at a time reach.
16. **Header.** The name, the ID and version, the scale, and what a screen reader says of the face at default values, or "Spoken: none" when the module has no face. The commit shows only when the variable `KUDELMA_SHEET_COMMIT` holds one, as `mise run module-sheets` sets it. *Why:* the app does not know its commit, and finding it in a build script would build the app again at every commit.

#### Flags

| Flag | Value | Allowed with | Refused with |
|---|---|---|---|
| `--module ID` | an ID | `--drive`, `--fake-audio`, `--test-modules`, `--control`, `--screenshot`, `--screenshot-window`, `--dump-ui` | a patch file, `--generate`, `--recovery-dir`, `--bench-autosave-copy` |
| `--module all` | the word | `--module-sheet` only | everything else |
| `--drive` | none | `--module ID`, with no sheet | without `--module`; with `--hold-note` on MIDI Note |
| `--module-sheet PATH` | a PNG file for one ID, a folder for `all` | `--module`, `--scale` (default 2), `--test-modules` | the other picture flags, `--drive`, `--control`, `--control-script`, `--record`, the measuring flags |

17. With `all`, a missing folder is made, and a path that is a file is refused. With one ID, a path that is a folder is refused. Files are named by ID with no version: `core.filter.multimode.png`. The internal modules have no sheet. A cell, a label, or the header is at most 8,192 pixels on a side, as any picture is, and a sheet has at most 268 million pixels (1 GiB in memory). A larger `--scale` is an error.

#### The test signals

18. Every input gets a source of its own, so two inputs of one kind never get the same signal. `k` counts the inputs of one type on the module, from 1.

    | Input type | Source for input k |
    |---|---|
    | Audio | Noise, seed k |
    | Modulation | LFO, free, sine, k + 0.3 Hz |
    | Pitch | Random, seed k, from -0.1 to 0.1, triggered by a Clock at 1/8 |
    | Phase | the Phase output of an LFO at k + 0.3 Hz |
    | Gate | Clock at 1/8, 1/8 triplet, 1/16, then again, half of each cycle high |

    *Why those gate rates:* each gate rises many times in a 1.1-second run, and no two of them have the same rises. So a module that reads several gates, such as Memory or Chance, shows each of them. With slower rates, some outputs stayed silent.

    Exceptions:

    | Module or input | What it gets | Why |
    |---|---|---|
    | an input named `reset`, except the Transport's | no cable | a reset would restart the sequence each time |
    | Audio Out | a Constant at 0 | a driven view must never play a sound a person did not ask for, and noise would go to the speakers at full scale |
    | Transport, `run` | no cable | a low gate would stop the Transport, and the Clocks with it |
    | Transport, `reset` | LFO, 1.3 Hz | a Clock follows the Transport, so it cannot time its reset; the reset makes the position jump, so the Transport restarts during the driven run |
    | Scope, XY Scope | Sines an octave apart | a wave shows more than noise |
    | Button, Macro | on, and 0.7 | they have no input |
    | MIDI Note | the note of `--hold-note` (A3); the two flags together are refused | it reads MIDI |
    | MIDI Controller | one control change, controller 1 at 100 | it reads MIDI |

    Memory needs no exception. Its Reset wins when both gates rise at once, so its output can be low at the end of the run, but it goes high during it.

19. A Scope hangs on every output, so the engine runs the module. A module that is also a source or a Scope here has a number after its name in the driven cells, such as "Scope 1", as in any patch that holds two.
20. The run is 1.1 seconds at 120 BPM, so an envelope is in the middle of a note. The same build shows the same states each time.

#### Limits and tests

**Out of scope:** comparing the pictures, a CI gate, a gallery inside the app, and changing how any module looks.

**Acceptance criteria:**

- [x] Every module a player can add opens as number 1, with one Transport (`every_module_opens_as_number_one`).
- [x] Unknown, internal, and `test.` IDs each give their message and status 1 (`an_id_that_cannot_open_exits_with_1`).
- [x] The opening view holds the whole tile and no other, up to a 5120 x 2880 window (`the_opening_view_holds_the_tile_alone`).
- [x] Only the first view differs from a normal patch (`only_the_first_view_is_the_modules`).
- [x] A measured run and a picture look at the module (`a_measured_run_shows_the_module`, `a_picture_has_the_opening_view`).
- [x] `--drive` plays the MIDI a module reads, in the window and headless (`drive_plays_the_midi_a_module_reads`).
- [x] A module view keeps no recovery copy, and an edit still asks to save (`it_keeps_no_copies_and_asks_to_save`).
- [x] Every driven output carries a signal that changes during the run, except two lists that give a reason for each output (`QUIET` and `STEADY`, `module_view/sources/tests.rs`). No driven patch plays a sound to the audio output (`every_driven_output_carries_a_signal`, `a_driven_audio_out_is_silent`).
- [x] Every module has a sheet, and one face of each kind runs to the end (`every_module_has_a_sheet`, `a_face_of_each_kind_runs_to_the_end`).
- [x] Each cell holds the values, zoom, and vision its label says, and the moving cells are played (`each_cell_holds_what_its_label_says`, `the_moving_cells_are_played`).
- [x] A scale that is too large is an error, with no GPU (`a_huge_scale_is_an_error`).
- [x] The reduced-motion cell is the same each time (`reduced_motion_draws_the_same_each_time`).
- [x] Each pose shows (`each_pose_shows`), and no cell shows the map (`no_cell_shows_the_map`).
- [x] The cell count follows rule 8 (`the_number_of_cells_follows_the_modes`).
- [x] With a GPU, each cell of one sheet has more colours than an empty cell, and the tile's own area differs from the background (`a_sheet_draws`).

### One reference

**Status:** Implemented ([#949](https://github.com/brylie/LoomDSP/issues/949)): every rule of the four ADRs below is traced, in #949's pull request, to the section here or in module faces that states it; the one line that had no home, a second theme's role colours, is in [The style definition](#the-style-definition).

This page is the reference for the design system: its tokens, roles, surfaces, jacks, anatomy, level of detail, icons, and rules, each with its reason. Faces are specified in [module faces](module-faces.md), which this page links and which follows the same tokens. A designer or a contributor needs no ADR and no research note to apply the design: every rule of [ADR-0052](../adr/0052-signal-colour-and-shape.md), [ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md), [ADR-0054](../adr/0054-one-style-definition-in-its-own-crate.md), and [ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md) that a design must follow is written here or in module faces, and the ADRs keep only the decision and its reasons. *Why:* an ADR is frozen once accepted, so a rule that lived only there could not change with the code, and a research note is evidence, not a rule.

How it is checked: before #949 merges, each numbered rule and each Consequences line of those four ADRs is traced to the section here or in module faces that states it, and the pull request lists the trace. A line with no home is written in, not left.

### Checklist for a new module

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#949](https://github.com/brylie/LoomDSP/issues/949)). Implemented with #949 (2026-12-02): the new-module issue form asks each question in a required field, and the contributor guide lists them under Adding a module.

A new module gets the design system by default if its author answers these before drawing anything. The new-module issue form (`.github/ISSUE_TEMPLATE/module.yml`) asks each one, and [CONTRIBUTING.md](../../CONTRIBUTING.md#adding-a-module) lists them:

1. **Its anatomy.** Header, ports, face, controls, in that order ([Module anatomy](#module-anatomy)): which ports, with their signal types, and which controls.
2. **Its face archetype,** chosen as [module faces](module-faces.md#choosing-a-face-for-a-new-module) says, or "none yet" with the archetype it will take.
3. **Its traits and family,** from its [catalogue](../product/module-catalogue.md) entry; the family gives the icon in its header ([Family icons](#family-icons)), and the module needs a drawing of its own for pictures of patches ([Module icons](#module-icons)).
4. **Its spoken line, written first:** what a screen reader hears from its face, name first ([module faces](module-faces.md), rule 2).
5. **Every handle's keyboard path:** its knob twin and its keys, which are the twin's ([module faces](module-faces.md), rule 1).
6. **Its reduced-motion form:** what steps, and what becomes a still picture or text ([module faces](module-faces.md), rule 3).
7. **Its tokens:** the existing tokens it uses, and any new one, by path, with its kind and the floor it meets ([How the definition is built](#how-the-definition-is-built)). No value is written in its code ([The literal rule](#the-literal-rule)).

The [module sheet](#one-module-at-a-time) is the last look before review: it shows whether the answers came true.

*Why:* the spoken line, the keys, and the reduced-motion form are the parts a module most often gets late or never, and each is cheaper to write before the picture than to fit to it after.

## Rules

1. **Sizes and colours come only from the token module.** No `.size(N)`, `text_size(N)`, `.radius(N)`, or `.border(N, ...)` literal appears in `crates/kudelma-app/src`, in any folder, outside `style.rs` and test files, and no `kudelma-ui` element's `.background(...)` or `.colour(...)` builds a colour inline; a test checks the sources. *Why:* five named sizes are easy to keep consistent, and a future theme (FR-PANEL-06) changes them in one place. **Agreed at the M2.5 plan sign-off:** the rule becomes [the literal rule](#the-literal-rule) over `kudelma-app`, `kudelma-canvas`, and `kudelma-ui`, with the definition in `crates/kudelma-style` as the one place values are written.
2. **One primary button per view, at most.** A mode that is on is Lit, not Primary: it is sunk, so it never reads as a second main action. *Why:* orange marks the player's hand, a value they set and the one main action of a view. One accent is easier to learn than two, and when every button is orange, nothing stands out and the chrome competes with the knobs (designer, 2026-12-19). A test counts the raised orange buttons on each layer: the window, with the Matrix's Add form open, and a question over it (`a_view_shows_one_primary_at_most` in `style/tests.rs`).
3. **Panic is danger red.** *Why:* it is the one emergency control. On a dark stage it must be found at a glance, without reading.
4. **Secondary is the default.** A new button is secondary unless this spec gives it another role. *Why:* a quiet default keeps the chrome calm as the app grows.
5. **A knob at its minimum still shows orange.** *Why:* a knob with an empty arc looked switched off, though it is live and playable.
6. **The status bar shows performer information by default.** Developer tools appear only when the app starts with a developer or measuring flag. *Why:* the bar sits under a performer's eyes, and the frame meter is for checking the app, not for playing.
7. **The status bar never pushes an item off the window.** Long lists become counts with the detail in hover text. *Why:* with two controllers plugged in, the list of MIDI inputs pushed the feedback-loop status off the right edge.
8. **A restyle changes token values, never what a colour means, a behaviour, or a floor** ([The style definition](#the-style-definition)). *Why:* the look can change in one place while every player keeps what they rely on.
9. **A decoration never carries meaning alone.** *Why:* the face well, the knob body, and the grid dots are close to their surfaces on purpose, so a player who cannot see them must lose nothing.
10. **Focus is the outermost mark of what it marks, and never draws over a neighbour.** *Why:* a keyboard player looks for one ring, and nothing drawn outside it may hide or crowd it.

## Acceptance criteria

Module families:

- [x] Every module declares a family in its descriptor; one without a family does not compile.
- [x] Every swatch colour has at least 4.5:1 contrast with light text, and every tint at least 4.5:1 with the dark text (test).
- [x] Every pair of the 8 base swatch colours (the former family colours) is at least ΔE 14 (CIE76) apart in normal vision and in protanopia, deuteranopia, and tritanopia simulation (Machado 2009, severity 1), and every one of the 16 swatches is at least ΔE 15 from every reserved colour (test, in `kudelma-style`).
- [x] With an empty search, the browser lists modules by family in the order above, then by name; each row shows its family; searching a family or category name finds its modules (headless test).
- [x] Hovering a tile's header shows the module's family and description (test), and help shows the family.

The rest:

- [x] No `.size(N)` or `text_size(N)` literal remains in `crates/kudelma-app/src` outside `style.rs` (test over the sources: the literal test refuses a number in `.size(`, `text_size(`, `.radius(`, or `.border(` in the app outright).
- [x] Every app text size is one of the five tokens (follows from the test above).
- [x] The toolbar's one primary button is Add module; MIDI learn and Hold note are lit while on and secondary while off; Panic is danger red (`the_toolbar_has_one_primary_and_lights_a_mode_that_is_on`).
- [x] Undo and Redo look different enabled and disabled (existing #460 test still passes).
- [x] A knob at position 0 draws an orange arc piece at the start of its sweep, and a knob at 1 draws the full arc (test on the control geometry).
- [x] Without `--dev` or a measuring flag, the status bar has no developer tools; with `--dev` it has them (headless `Ui` test).
- [x] With four MIDI inputs, the status bar shows "MIDI: 4 inputs" and every item fits at 1280 px wide (headless `Ui` test).
- [x] AGENTS.md links this spec from its architecture list.
- [x] An error stays visible after a later info message, and the snapshot reports the status severity (`App::ui_snapshot()` tests).
- [x] Each row of the kept error table has a test. The same text never shows twice.
- [x] With four MIDI inputs, input drift, `Learning`, a long kept error, a long status message, and both output warnings, every item fits at 1280 px wide (headless `Ui` test).
- [x] Disabled Hold note and Recent have hover text that says why (test on what the view passes to its tooltips, because the `Ui` harness does not reach them).

Signal colours and shapes, and module anatomy (ADR-0052, ADR-0053; built in M2.5):

- [x] The style definition gives each signal type the colour of its role in the role table, a different one for each type: the app's mapping from `SignalType` to `roles` (test). `SignalType::colour` is removed ([open point 1](#open-points), settled; [ADR-0054](../adr/0054-one-style-definition-in-its-own-crate.md)).
- [x] Every pair of the twelve role colours is at least ΔE 14 in all four visions (test, replacing the family pair test for headers).
- [x] Every role colour is at least 3:1 on the canvas, the tile, and the face well, and the canvas text token of every role on the floors' list of text roles (`roles.value`, `roles.phase_text`, and `roles.warning_text`) is at least 4.5:1 on each, with `chrome.error_text` checked on the app's panels only; light off is not on the list (test over `floors`).
- [x] Ports draw the shape of rule 2 for their type, hollow when unpatched and filled when patched (test on the scene).
- [x] Every pair of the twelve role colours whose luminance ratio is under 1.5:1, 27 with today's values, has its row and its shape or line cue in [Pairs drawn side by side](#signal-colours-and-shapes); a copy of `DARK` that brings another pair under 1.5:1 fails until its row is written (test computing every pair from the definition; F9).
- [x] A tile's header is neutral, whatever its family (test, replacing the family header test); the family still shows in the header's hover text, the browser, and help.
- [x] A selected module or cable has a white outline, and no knob or handle is white (test on the scene; an XY pad's point has the edge `canvas.controls.handle_edge` since #948; the cable's edge is drawn for the cables the app names; no gesture selects a cable in M2.5).
- [x] Each port row is at least 26 px high at 100% zoom and is the port's pointer target (test on the scene; the port's node in `ui.a11y_tree()`). Implemented with #945: `a_ports_row_is_its_target` (the scene's hit test, row by row), `a_port_row_holds_its_floor`, and `a_tiles_nodes_follow_its_anatomy` (each port's node is its row).
- [x] At 100% zoom no text on a tile is smaller than `SMALL`, and a patch opens at a default zoom where tiles are about as large on screen as before (test over the canvas text sizes and the camera). Implemented with #945: `the_type_scale_holds` over `canvas.text`, `the_default_zoom_is_the_full_edge`, and `examples_open_readably_and_frame_inside_the_canvas`.
- [x] A patched port that carries signal shows a `light_on` ring, and an unpatched input shows none (test on the scene; panels.md, Signal activity on ports).

The style definition, jacks, families, and the inspector:

- [x] Every floor of [The style definition](#the-style-definition) is a test over the definition, and a definition that breaks one fails it (test), each landing with the issue the floors' table names ([How the definition is built](#how-the-definition-is-built)). Done with #949: `every_floor_fails_a_copy_that_breaks_it` breaks each floor of the table in a copy of the theme, and `the_dark_theme_holds_every_landed_floor`.
- [x] Every token has a path and a kind, and `Style::visit` reaches every field of every group (test: a count of the fields per group against the visit).
- [x] `kudelma-style` builds for `wasm32-unknown-unknown` and depends on `kudelma-ui-core` alone; `kudelma-ui` does not depend on it (the wasm build task, and a test over the `Cargo.toml` files).
- [x] Outside the style definition, the sources of `kudelma-app`, `kudelma-canvas`, and `kudelma-ui` hold none of what [the literal rule](#the-literal-rule) refuses: a colour built anywhere, a number in a call that takes a size, or a number constant not on the behaviour list (a number inside arithmetic is left to review); no file is allowed one (test over the sources, in `kudelma-app`: `no_style_is_written_outside_the_definition`). Done with #949: the list of files once allowed size literals is empty and deleted, with its CI step.
- [x] The literal test refuses any number in `style.rs`, which holds none since #948; fails when it read no `.rs` file of a crate or no `.wgsl` file of `kudelma-canvas`; passes and fails its fixture strings as [the literal rule](#the-literal-rule) lists; fails on a behaviour entry whose file has no constant of that name; refuses a number in a struct literal's field named for a size, as `Quad { radius: 4.0, .. }`; and refuses a number in a size call, a size field, and a number constant not on the behaviour list, in any file (tests in `kudelma-app/src/style/tests.rs`: `the_literal_checks_fail_where_they_should`). The clock mark's colour, a turned-off assignment's alpha, and `CABLE_OPACITY` are in the definition from #942 (test over the sources).
- [x] With one scene, a copy of `DARK` with other role, knob, and trace colours changes the ports', cables', knobs', and traces' colours, and the GPU data is uploaded again; the scene's ports and cables hold a `SignalRole`, never a colour (test in `kudelma-canvas`).
- [x] Whether a build uploads is a pure function of the key it holds and the key it is given: the same key uploads nothing, a new generation uploads, and a new style with the same generations uploads, for the geometry, the controls, and the traces alike (test with no GPU, [#942](https://github.com/brylie/LoomDSP/issues/942)).
- [x] The tile's edge, an off check box's edge, and a text field's border are 1.5 px tokens of kind Stroke, each from the issue the floors' table names (test over the definition). The tile's edge is Implemented with #945 (`canvas.tile.edge`; `every_mark_is_at_least_its_width`).
- [x] Each jack is drawn at its shape's size, measured at its outside edge, and its activity ring is a 1.5 px circle at least 2 px from the jack where the gap is smallest, for every shape, in today's 16-unit rows ([#943](https://github.com/brylie/LoomDSP/issues/943); test on the scene).
- [x] Hovering a port outlines its row with a 1.5 px line and leaves its jack as it was, hollow or filled; at the header-and-jacks step, hover is a 1.5 px ring, a mark only, 26, 27, 28, or 29.6 px across by shape at 100% zoom, each within 0.5 px (the designer's 30 for the square is 29.6 rounded), and the row stays the port's pointer target at every step; no hover mark is white ([#945](https://github.com/brylie/LoomDSP/issues/945); test on the scene; test on the scene's hit test for the target). Implemented with #945: `the_row_marks_take_the_one_box` and `far_out_hover_rings_the_jack_and_the_activity_ring_drops`; the ring's sizes by shape are `Style::hover_ring`'s tests.
- [x] A hovered or focused port's label is drawn in `surfaces.text`, never in `roles.selection`; a focused port row's ring, and its hover outline alone, take the one box of [The port row's marks](#how-a-jack-is-drawn): 2 px in from the row's top and bottom, from the jack's activity ring's outer edge plus 2 px to the row's far edge less 2, mirrored for an output, whether or not the activity ring is drawn; with hover too, the hover outline lies 1.5 px inside the ring; so no mark covers a neighbouring row, the port beside it in its row, or a jack's marks (test on the scene, each box within 0.5 px, for every jack shape, input and output, carrying and not; [#945](https://github.com/brylie/LoomDSP/issues/945); F1, F3, open point 20). Implemented with #945: `the_row_marks_take_the_one_box`; the label's colour in `paint_tile_text`.
- [x] A tile that holds the focus, or whose part does, draws at Full detail at every zoom, with its focus ring (test on the scene at three zooms; F4). Implemented with #945: `the_focused_tile_paints_in_full_at_every_zoom`, `far_out_hover_rings_the_jack_and_the_activity_ring_drops`, and `detail_follows_the_steps_edges`.
- [x] At the header-and-jacks step no activity ring is drawn ([#945](https://github.com/brylie/LoomDSP/issues/945), with the steps; test on the scene). Implemented with #945: `far_out_hover_rings_the_jack_and_the_activity_ring_drops`.
- [x] At `MIN_ZOOM`, at the default zoom, and at 100%, a tile's focus ring and its selected edge, a selected cable's edge, the picked part's ring, and the armed and drop-target outlines ([#943](https://github.com/brylie/LoomDSP/issues/943)), the port row's ring and hover outlines and the jacks-only hover ring ([#945](https://github.com/brylie/LoomDSP/issues/945)), and a face's and a handle's ring ([#946](https://github.com/brylie/LoomDSP/issues/946)) are each their token's width in screen pixels, within 0.1 px; their gaps are their tokens' too; and a ring drawn inside a part stays inside it, at `MIN_ZOOM` as at 100% (test on the canvas frame's instance data; [Selection and focus](#selection-and-focus), On screen at every zoom). #943's and #945's parts are Implemented (#945: `the_row_marks_take_the_one_box` and `far_out_hover_rings_the_jack_and_the_activity_ring_drops`); #946's face and handle rings with #949: `every_face_ring_lies_inside_the_face` (the focus ring's width on screen within 0.1 px at 100%, the default zoom, and `MIN_ZOOM`, and inside the face).
- [x] Every cache whose content depends on the level-of-detail step keys on the step and the focused tile: moving the focus between two tiles at the Reduced and the header-and-jacks steps redraws what each tile's step draws, and a frame with nothing changed rebuilds no cache ([#945](https://github.com/brylie/LoomDSP/issues/945); test on the canvas frame). Implemented with #945: `a_focus_move_rebuilds_only_what_its_step_draws`.
- [x] Every line that is a mark, as [The style definition](#the-style-definition) lists them, is at least 1.5 px wide (test over the definition). The modulation lines' outlines join with #945 (`canvas.modulation`).
- [x] Each mark on a control takes the look of [Marks on controls](#marks-on-controls), and the clock mark is a disc in dim text with two hands in the tile's colour (test on the scene; the clock mark with #944, `a_clock_mark_shows_with_the_port_rows`).
- [x] Every tile lays out as [Module anatomy](#module-anatomy) says: the header, the port rows, then the panel at full width with the face above the controls (test over every built-in module), and the accessibility tree and Tab meet its parts in the same order: the header, the ports, the face, the controls (`ui.a11y_tree()` test). Implemented with #945: `every_pointer_target_is_at_least_24_px` checks the order over every built-in tile, and `a_tiles_nodes_follow_its_anatomy` the tree's. Tab adds no stop for a port (navigator, 2026-12-02): its stops, the tile and then its controls, keep the order.
- [x] A test reports the hit size of every pointer target on every built-in tile at 100% zoom, and none is under 24 × 24 px unless [Module anatomy](#module-anatomy) lists it as an exception, with its reason; a knob's value ring and depth ring cannot both be hit by one press (test over the canvas's hit areas; [#495](https://github.com/brylie/LoomDSP/issues/495), Part 2). Implemented with #945: `every_pointer_target_is_at_least_24_px` and `a_knobs_two_rings_take_separate_presses`; no target is under 24 px, so the exceptions list is empty.
- [x] Cmd+0 (Ctrl+0) gives 100% zoom from the keyboard, wherever the pointer is; Cmd+= and Cmd++ zoom in and Cmd+- zooms out by one wheel step; Home and F frame the patch; each works while the pointer is over the canvas and while the canvas, a tile, a port, a control, a face, or a handle holds the keyboard focus with the pointer elsewhere; Cmd+0, Cmd+=, and Cmd+- also work while a toolbar button holds the focus, and Home there still moves to the toolbar's first button; off the canvas, the focused tile's centre stays in place, or the view's centre when no tile holds the focus; an open value field keeps these keys (headless `Ui` test). Implemented with #945: `the_zoom_keys_work_with_the_pointer_anywhere`, `home_and_f_frame_the_patch_up_to_the_default_zoom`, `command_minus_on_a_focused_control_zooms_and_types_nothing`, and `the_zoom_keys_work_from_a_focused_toolbar_button`.
- [x] The Keyboard shortcuts help page lists Cmd+0, Cmd+= and Cmd++, Cmd+-, Home, and F, each with what it does ([Zoom from the keyboard](#default-zoom); test over the page's text). Implemented with #945: `help_text_lists_every_canvas_shortcut`.
- [x] The Full edge is the default zoom exactly, and the Reduced, title, and icon edges are the zooms of [How the step is chosen](#level-of-detail), with no rounding: the default zoom is at Full, and one wheel step out is at Reduced (test on the camera and the step). Implemented with #945: `the_default_zoom_is_the_full_edge` and `detail_follows_the_steps_edges`.
- [x] The token export is written only with `KUDELMA_UPDATE_TOKENS=1`, to `docs/design/style-tokens.json` alone, and the check compares it in memory; the gallery's views lay out with the fixed text measure and read only repository files, with "Your name" fixed (tests). Done with #949: `the_export_is_current`, `the_export_has_one_fixed_path` (kudelma-style); `a_gallery_view_reads_no_machine_settings`, and every view laid out with `Ui::with_fixed_text` (kudelma-app).
- [x] A port's accessible name and hover text say its type, whether it is patched, and what an unpatched input reads (`ui.a11y_tree()` test).
- [x] On a tile that is both selected and focused, the white edge is on the tile and the focus ring 2 px outside it; a selected cable has its white edge (test on the scene; drawn for the cables the app names; no gesture selects a cable in M2.5).
- [x] While a part of a tile has the focus, that part draws the one focus ring and the tile draws none; Escape back to the tile brings its ring back (test on the scene).
- [x] A knob draws an orange pointer line on the knob body, and no part of a knob is white (test on the control geometry).
- [x] Every family has its icon on tiles, in the browser, and in the app's help overlay (the generated `docs/modules` pages keep the family word and no icon), and a sub-patch tile has its own; each icon is at least 3:1 on the header; the accessible names of a tile and of a browser row include the family word (test; `ui.a11y_tree()` test).
- [x] The nine family icons are told apart by shape alone: all take the one icon colour, and no two rasterise to the same coverage at 12 px or at 16 px (test).
- [x] Every module a player can add has an icon file (`every_module_has_an_icon`).
- [x] Every icon file names a registered module (`the_module_icons_are_modules_and_differ`).
- [x] A module with an icon for one choice has one for every choice, and each such file names a choice (`every_choice_of_a_module_with_choice_icons_has_one`).
- [x] No two module icons, those of choices with them, rasterise to the same coverage at the picture's icon size, and none is empty. One of a module's choices may look like that module's own icon, as the Oscillator's sine does (`the_module_icons_are_modules_and_differ`).
- [x] A file with anything but the two paths, or with path data the app cannot draw, is refused with its name (`a_file_in_another_form_is_refused`; the build script adds the name).
- [x] `icons.warning` and `icons.error` rasterise to different coverage at 12 px and 16 px, the error's mark is a hole in its filled triangle (under half the fill's coverage across the mark at 12 and 16 px, and none at its centre at 24 and 32 px), fill paths are filled by the even-odd rule, and both lie inside their box ([#944](https://github.com/brylie/LoomDSP/issues/944); test).
- [x] At the header-and-jacks step a tile draws its family icon while the icon is at least `canvas.detail.icon` across on screen, and none below it (test on the scene at a zoom on each side of the threshold). The icon's own edge is Implemented with #944 (`the_header_icon_shows_before_the_name_down_to_its_edge`); the step clause ticks with #945, which brings the steps. The step clause is Implemented with #945: the icon keeps its own edge at every step (`paint_header_icons`), and `the_header_icon_shows_before_the_name_down_to_its_edge` runs on either side of it.
- [x] At each level-of-detail step a tile draws what its row says, switching at the on-screen thresholds (test on the scene at three zooms). Implemented with #945: `text_too_small_to_read_is_not_painted`, `a_frame_carries_the_camera_and_the_detail_the_zoom_shows`, and `only_a_small_title_leaves_a_bar`.
- [x] Opening a patch never zooms in past the default zoom, or out past the zoom where port labels are 7.5 px on screen (test on the camera). Implemented with #945: `opening_and_framing_keep_to_their_zooms`.
- [x] The inspector says where each port connects, and shows a warning's word and border in `ERROR_TEXT`, the word in `roles.warning_text` on a highlighted row ([#948](https://github.com/brylie/LoomDSP/issues/948); `App::ui_snapshot()` test). No inspector warning sits on a highlighted row today, so only the pair test (`every_colour_pair_the_app_draws_meets_its_minimum`) covers the word on a raised fill.
- [x] The inspector draws each port's jack in its type's colour and shape, a Phase jack in its tint on a raised fill, and a warning's outline triangle, or an error's filled one, before its word ([#944](https://github.com/brylie/LoomDSP/issues/944); `App::ui_snapshot()` test). The jacks and the warning's outline triangle are drawn and tested in the real inspector. Two clauses are none today: no port line sits on a raised fill, so the Phase tint is tested on a jack drawn on one (`a_phase_jack_takes_its_tint_on_a_raised_fill`), and the inspector shows no error, so only the status bar draws the filled triangle.
- [x] A row's pin ends its label line after the value box, is a target of 24 px or more, keeps its name ("Show Cutoff on the panel") pressed or not, and Space presses it in, which puts the item on the panel, and lets it out (`a_rows_pin_shows_it_on_the_panel_and_says_when_it_is_pressed`); a pin that cannot act stays a stop and says why (`a_slots_display_says_why_it_cannot_be_exposed`).
- [x] A warning in the status bar shows an outline triangle and an error a filled one, both `icons.warning` and `icons.error` drawn by the icon element in `ERROR_TEXT`, before the word ([#944](https://github.com/brylie/LoomDSP/issues/944); `App::ui_snapshot()` test; F2).
- [x] The token export is current (CI check), and CI compares each gallery view's recorded panel paint list and, for a canvas view, its frame's instance data (the scene's shapes and cables, the controls, the traces, the overlay, and the text bars) with their stored references, numbers equal within 1/64 px and colours within one 8-bit step, text positions left out; a fixture whose one jack moves by 1 px fails its view, and the unmoved fixture passes; the PNG captures are drawn locally with `mise run gallery-pictures` and never compared (CI check; a test of the gate). Done with #949: `the_export_is_current`; `every_gallery_view_matches_its_reference`, `no_gallery_view_reads_a_font` (whose two draws also show each view records the same twice), `a_fields_selection_takes_the_fixed_measure`, `a_jack_moved_one_pixel_fails_the_gate`; the task `gallery-pictures`.
- [x] A text run that the gallery's views draw in a role colour takes a token on the floors' list of text roles (test over the gallery's paint lists). Done with #949: `role_coloured_text_takes_a_text_role`.
- [x] The gallery holds every view [Token export and gallery](#token-export-and-gallery) lists, the focus ring, the selection edge, and each built face's reduced-motion form among them, each also in the three colour-vision simulations (test over the gallery's list of views). Done with #949: `the_gallery_holds_every_view_in_every_vision`; the simulations are the pictures, as [As built](#as-built) says.
- [x] The contrast and ΔE tests read the same tokens as the export, through `Style::visit` (test). Done with #949: `the_floors_read_the_exported_tokens`, `every_colour_token_has_a_use`, `every_checked_colour_meets_its_floor`.
- [x] Every numbered rule and Consequences line of ADR-0052, ADR-0053, ADR-0054, and ADR-0055 that a design must follow is stated in this page or in module faces ([One reference](#one-reference); a check listed in #949's pull request, with the trace). Done with #949: the trace is in its pull request.
- [x] The new-module issue form and CONTRIBUTING.md ask every question of the [checklist for a new module](#checklist-for-a-new-module) (a test that reads both `.github/ISSUE_TEMPLATE/module.yml` and `CONTRIBUTING.md` for each item, and fails on either one that leaves one out). Done with #949: `the_new_module_checklist_is_in_the_form_and_the_guide` (kudelma-style).

The chrome ([#948](https://github.com/brylie/LoomDSP/issues/948); [#495](https://github.com/brylie/LoomDSP/issues/495), Part 3; Agreed at the M2.5 plan sign-off):

- [x] The chrome's spacings, paddings, and radii, and `kudelma-ui`'s widget sizes (`element.rs` among them), are tokens in the style definition, and the literal rule refuses a new literal of each (test over the sources). The canvas's radii are tokens too: the controls' with [#943](https://github.com/brylie/LoomDSP/issues/943), and the tile's with [#945](https://github.com/brylie/LoomDSP/issues/945).
- [x] The status bar's severity colours and the right column's width are tokens, and no source writes either as a number (test over the sources).
- [x] A warning in the status bar shows `Warning:` and an error `Error:` in bold, both in `ERROR_TEXT`; no status text is orange, and `WARNING_TEXT` is gone (`App::ui_snapshot()` test and test over the sources; F2). The triangle the icon element draws (above) stands before the word.
- [x] Each fixed item in its tone differs from plain text by more than colour, and load's Warning (75%) differs from its Alarm (95%) by more than colour: an Alarm item is bold, each item's accessible value names its severity in a word, and each carries its triangle (`App::ui_snapshot()` and `ui.a11y_tree()` tests; [Status bar](#status-bar)).
- [x] After the tile growth, no tracked patch, at any level, has two tiles that overlap (`no_tracked_patch_has_overlapping_tiles`, over patch-library/patches, examples/dev, and the built-in library; [Module anatomy](#module-anatomy), #945).
- [x] At the window's minimum size the whole toolbar shows in one row, Panic included, with Add module in the middle, at the top level and inside a sub-patch with Save to library; the window cannot be made smaller (headless `Ui` test).
- [x] No light sits just above a knob, in its column with at most a row between, where the two read as one control (test over every built-in descriptor's panel, `no_light_sits_above_a_knob`). "Above a knob" means just above it, since a panel's knobs can fill every column of their row. The Envelope has no Level light: its contour face's dots show the level ([module faces](module-faces.md#the-contour-form)).
- [x] The inspector has one "Add modulation…" button per module, at the end of the parameter list, which opens the assignment chooser for a parameter the player picks; it is a Tab stop, and nothing in the inspector shows only on hover (headless `Ui` test).
- [x] The assignment chooser opens with the parameter of the row last edited since the module was selected chosen (a changed value, a press on its control, a knob turned on the tile, a drop), or with no edit the row that last had the keyboard focus, or the first with none; the button and the lists mark no row; it lists only parameters that take a new assignment; it opens with the focus on the parameter list, the button reading Cancel; Tab moves from Cancel to the parameter list to the source list, Up and Down move inside a list, and the source list follows the chosen parameter; Enter on a source makes the assignment and puts the focus on its depth slider; a greyed source cannot be picked; with every output already on the parameter, the list says "Every output here already modulates" and the parameter's label; Escape, or Cancel, closes it with no change and the focus on the button; Space and a click pick as Enter does, Home and End go to a list's ends, and each move keeps the option on screen; a greyed source says "Already modulates" and the parameter's label; each list has a caption that is its accessible label; it works the same in a slot's and a sub-patch's inspector, and it closes when its tile has no row left (headless `Ui` test; `ui.a11y_tree()` test for the two listboxes).

Colour pairs ([#463](https://github.com/brylie/LoomDSP/issues/463)):

- [x] Every colour pair the panels draw as text meets 4.5:1, and every control's only mark 3:1, against what it is drawn on (`every_colour_pair_the_app_draws_meets_its_minimum`), the slider's track (`chrome.slider_track`) an exempt row with its reason, as the palette section says.

Role tokens:

- [x] Every ratio in the role token table, the state-to-state ratios included, is checked from the tokens in `kudelma-style` (`the_role_tokens_meet_their_table`).
- [x] Every button reads its role's tokens, for every state (`the_role_tokens_meet_their_table` checks the tokens; `an_element_paints_the_look_of_its_state` checks what a button paints).
- [x] A hovered, a pressed, and an off button each paint their token's fill and text (`kudelma-ui`: `an_element_paints_the_look_of_its_state`, `off_wins_over_hover_and_press`; a capture: `a_capture_draws_enabled_buttons_as_enabled`).
- [x] The toolbar never has two primary buttons (`the_toolbar_has_one_primary_and_lights_a_mode_that_is_on`).
- [x] The app starts with the sidebar closed; the Sidebar button, View › Sidebar, and Cmd+I or Ctrl+I open and close it; closed, it takes no room and no stop, and the Sidebar button is pressed in, not lit, only while it is open (`sidebar/tests.rs`: `the_app_starts_with_the_sidebar_closed`, `the_key_closes_and_opens_the_sidebar`).
- [x] Closing the sidebar from inside it puts the focus on the Sidebar button, and Ctrl+Tab passes a closed sidebar by (`closing_it_from_inside_puts_the_focus_on_its_button`, `ctrl_tab_passes_a_closed_sidebar_by`).
- [x] Selecting a module and opening another patch leave the sidebar as the player left it; a command aimed at one of its parts opens it: a matrix tab from a script, O, a branching cable's jump list, and Enter on an item in Edit (`it_stays_as_the_player_left_it`, `a_command_for_one_of_its_parts_opens_it`, `o_opens_it_on_the_outline`, `the_jump_list_opens_a_closed_sidebar`, `enter_opens_a_closed_sidebar`).
- [x] A press on the Sidebar button and the control channel's `toolbar sidebar` open and close it; Cmd+I waits under an overlay (`a_press_on_the_button_toggles_it`, `a_script_opens_and_closes_the_sidebar`, `the_key_waits_under_an_overlay`).
- [x] Closing the sidebar settles its field's draft as leaving the field does, and Tab and Shift+Tab never land in a closed one, also from the status bar (`closing_the_sidebar_settles_its_draft`, `tab_never_lands_in_a_closed_sidebar`, `shift_tab_from_the_bar_passes_a_closed_sidebar_by`).
- [x] File › Open recent is a submenu beside its item: Right, Enter, and Space open it on its first row with File open; Left and Escape go back to Open recent; Right elsewhere does nothing, and Up or Down in File closes it (`recent/tests/submenu.rs`: `the_keys_go_in_and_out_of_the_submenu`, `right_elsewhere_does_nothing_and_a_move_in_file_closes_the_submenu`).
- [x] A press on Open recent opens it at once and a second keeps it; a row chosen opens its patch, closes both, and focuses the File button; a press outside closes both, and a press on another item of File reaches it (`a_click_opens_it_and_a_row_click_chooses`, `a_press_outside_closes_both`; `kudelma-ui`: `a_press_in_the_menu_under_a_submenu_reaches_its_item`).
- [x] The pointer opens it after resting 250 ms, closes one it opened after 300 ms on another item, and keeps one the keys opened; on the way to it, the item it crosses takes no focus (`the_pointer_opens_and_closes_it_after_its_delays`, `a_submenu_the_keys_opened_stays_for_the_pointer`; `kudelma-ui`: `the_way_to_a_submenu_keeps_its_item`, `the_triangle_points_from_the_item_to_the_submenu`, `a_submenu_at_the_left_mirrors_it`, `a_root_placed_beside_an_element_flips_at_the_edge`).
- [x] Its rows show the folder from "~", cut in its middle to fit, the whole path as description; Open recent says it has a menu and whether it is open; Clear recent empties the list only (`a_row_shows_its_folder_from_home`, `the_home_folder_is_a_tilde`, `a_long_folder_is_cut_in_its_middle`, `clear_recent_empties_the_list_only`; `kudelma-ui`: `a_line_is_cut_in_its_middle_to_fit`, `a_cut_line_never_widens_its_holder`).
- [x] Brylie has seen `--screenshot-window` of the toolbar at the top level and inside a sub-patch, of Preferences, and of one overlay with buttons (manual, done: Brylie saw the four pictures when [#968](https://github.com/brylie/LoomDSP/pull/968) merged).

## Decisions made for this spec

| Decision | Choice | Where |
|---|---|---|
| An unpatched input whose normal moves (Brylie, 2026-11-28) | No activity ring; its hover text names the normal. The ring is for patched ports, measured as panels.md measures activity | Signal colours and shapes, rule 9; panels.md, Signal activity on ports |
| Saved positions when tiles grow (Brylie, 2026-11-28) | The pull request that grows the tiles rewrites the repository's example and test patches once. The loader never scales positions, so a patch does not grow on save and reopen | Module anatomy |
| The tile edge (designer, 2026-11-29) | Keep the code's neutral surfaces: the edge, at 3.28:1 on the tile and 4.03:1 on the canvas, separates tiles, and a shadow only adds depth | Surfaces |
| The quiet surfaces (designer, 2026-11-29) | The face well, the knob body, and the canvas dots are decoration tokens. The well's border, the header divider, and the header badge's border are dropped, and badges are plain text | Surfaces |
| What a restyle can change (designer, 2026-11-29) | Any token. Floors are tests over the definition. A restyle cannot change what a colour means or the behaviour constants | The style definition |
| A jack's states (designer, 2026-11-29) | 12 px; it shows type, patched, and signal only. Hover and focus belong to the 26 px row | Jacks |
| Selection with focus (designer, 2026-11-29) | Selection is the element's own 2 px white edge; focus is the 2 px blue ring with a 2 px gap outside it, always outermost | Selection and focus |
| The knob pointer (designer, 2026-11-29) | An orange line on the knob body; no part of a knob is white | Knobs |
| Family icons (designer, 2026-11-29) | Eight icons of our own, one colour, 1.5 px strokes on a 16 px grid, and a ninth for a sub-patch | Module families |
| Level of detail (designer, 2026-11-29) | Three steps: everything; the face reduced to its main mark; the header and jacks only | Level of detail |
| The inspector (designer, 2026-11-29) | Ports as jacks with where they connect; values orange; a pink line per modulation source; a warning as icon, word, and border | The inspector |
| The export and the gallery (designer, 2026-11-29) | What each token carries, and which views the gallery holds | Token export and gallery |
| Hover marks (designer, 2026-11-29) | 1.5 px in `control_edge`; at the header-and-jacks step a ring whose outer edge is the target, 26 to 29.6 px by shape (the designer's 30 for the square, rounded); sizes are logical pixels at 100% zoom; no hover mark is white | Jacks |
| The activity ring when zoomed out (designer, 2026-11-29) | Dropped at the header-and-jacks step | Jacks, Level of detail |
| Jack sizes (designer, 2026-11-29) | Measured at the outside edge, each shape its own size; the ring's gap measured where smallest | Jacks, How a jack is drawn |
| A cable's selected edge (designer, 2026-11-29) | 2 px, as a tile's | Selection and focus |
| Which lines are marks (designer, 2026-11-29) | A line a player needs to find, read, or operate something; a divider may stay 1 px | The style definition |
| Marks on controls (designer, 2026-11-29) | Orange for what a press or drop edits, blue for where the keys act, white for the selection only | Marks on controls |
| The header's fill (designer, 2026-11-29) | The tile's own colour: the header is a row of the tile | Surfaces |
| Control bodies (designer, 2026-11-29) | Raised for press or type, recessed (the knob body) for turn or drag; the patch map on the face well | Surfaces |
| What replaces the family colour (designer, 2026-11-29) | The clock mark in dim text; preview lines in their signal colour; map tiles in the tile colour | What stays of the family colours |
| The clock mark (Agreed, 2026-12-26) | A solid clock in dim text, with its hands in the tile's colour: bare hands read as an "L", and an open ring is the Phase jack | What stays of the family colours |
| A role colour under its floor (designer, 2026-11-29) | Its own tint, never another hue; the inspector's warning in `ERROR_TEXT` | The inspector |
| A warning's word on a raised row (navigator, by the designer's E12 rule, 2026-11-29) | The word takes the warning red's text tint (`#F09090`, 4.70:1 on `RAISED`); the icon and the border keep `ERROR_TEXT` | The inspector |
| Warning text on a tile, and the tint's home (navigator, 2026-11-30) | `ERROR_TEXT` is 4.43:1 on the tile, so a warning's or an error's text on a tile or a raised fill takes the tint `#F09090` (5.89:1 on the tile); it is a role tint, `roles.warning_text`, beside `roles.phase_text` | How the definition is built, Signal colours and shapes, The inspector |
| `WARNING_TEXT` until #948 (architecture, by the designer's F2, 2026-11-30) | `chrome.warning_text` held the orange from #942, so no colour stayed outside the definition and no value changed there; removed with #948 (2026-11-30) | How the definition is built |
| The scene's colours (architecture, plan review, 2026-11-30) | The scene names a signal role, and the canvas turns it into a colour from its style, so a new style reaches built tiles | How the definition is built |
| The literal rule's gaps (architecture, plan review, 2026-11-30) | Every number in `style.rs` counted, and refused once #948 empties it; a scan that read nothing fails; fixture tests; behaviour entries by file and name, a stale one fails; the canvas's constructors on the size-call list; an owner and an exact count per ratchet file | The literal rule |
| Level-of-detail edges (architecture, plan review, 2026-11-30) | Zooms worked out from tokens and compared with no rounding; the default zoom is the Full edge itself | Level of detail |
| Zoom from the keyboard (navigator, 2026-11-30; keys checked by architecture) | Cmd+0, Cmd+= and Cmd++, Cmd+-, Home, and F act whenever the canvas holds the keyboard focus; one step is the wheel's 1.15; the zoom holds the focused tile still when the pointer is elsewhere | Default zoom |
| The token export's file and the gallery's runs (architecture, plan review, 2026-11-30) | One fixed path, written only on purpose and compared in memory; gallery views from repository fixtures only, laid out with a fixed text measure | Token export and gallery |
| The drop target ring (navigator, 2026-11-29) | Dashed, 4 on and 3 off, so it differs from the focus ring in the same place by more than colour (NFR-UX-03) | Marks on controls |
| Jack and ring geometry (designer, E3, E4, E1, 2026-11-29) | Sizes at the outside edge; the rings worked out from the farthest point, 2 px gap, 1.5 px width; at the header-and-jacks step, WCAG 2.2 SC 2.5.8's equivalent exception and today's 7 px hit minimum | How a jack is drawn |
| The tile layout (designer, 2026-11-29) | Port rows under the header, then the panel at full width, face above controls | Module anatomy |
| Where each port connects, in the inspector (navigator, 2026-11-29) | Built in #948, from the patch map's model | The inspector |
| What the literal test promises (navigator, 2026-11-29) | What the literal rule lists; numbers inside arithmetic are left to review. NFR-OSS-09 says the same | The literal rule, Acceptance criteria |
| A focused cable (navigator, 2026-11-29) | No cable takes keyboard focus in M2.5. The criterion tests a selected and focused tile and a selected cable; the cable's ring is specified for when cables become focus stops | Selection and focus |
| The inspector's modulation button (navigator's call 1, 2026-11-29; settled by the designer, 2026-11-30, F6) | One "Add modulation…" per module, at the end of the parameter list, opening the chooser for a chosen parameter; nothing appears only on hover | The inspector |
| The assignment chooser's flow (product owner, plan review round 2, 2026-11-30) | One chooser: a parameter list, then a source list, each a listbox; the last focused or edited row's parameter chosen when it opens; Tab between the lists, Up and Down inside one; after a pick the focus goes to the new depth slider; an empty state when every output already drives the parameter | The inspector |
| Zoom keys from the toolbar (product owner, plan review round 2, 2026-11-30) | Cmd+0, Cmd+=, and Cmd+- also work from a focused toolbar button; Home and F stay the toolbar's and the canvas's own | Default zoom |
| The family icon zoomed out (navigator, call 11, 2026-11-29) | It stays at every step while it is at least 8 px on screen (`canvas.detail.icon`), as the designer's SvfSpec board draws | Family icons |
| Below 100% zoom (navigator, call 15, 2026-11-29) | The default zoom stays as ADR-0053 decided; the spec says the floors are at 100%, why a patch opens below them, that Cmd+0 gives 100%, and that SC 2.5.8's equivalent exception holds at every zoom below 100% | Default zoom |
| Pointer targets on a tile (product owner, for #495 Part 2, 2026-11-30) | 24 × 24 px at 100% zoom, SC 2.5.8's figure, as hit areas that may be larger than their marks; the grip and the badge grow or are listed with reasons; a knob's two rings take separate presses | Module anatomy |
| The window's minimum size (navigator, plan review, 2026-11-29) | A minimum width at which the whole toolbar fits inside a sub-patch, so Panic always shows | Toolbar |
| The square's hover ring (navigator, plan review, 2026-11-29) | 29.6 px by the formula; the designer's 30 is that, rounded; tests allow 0.5 px | Jacks |
| A face's whole state in the status bar (navigator, call 13, 2026-11-29) | A message of its own kind, spoken as a status, gone at the next message or after 10 s | Status messages |
| The port row's ring against the jack (navigator, 2026-11-30; open point 20) | The focus ring goes round the label and stops short of the jack's activity ring; the jack keeps its own marks | Jacks |
| A refused field's border (navigator, 2026-11-30; open point 21) | `INVALID_BORDER` 3 px, twice the 1.5 px field border | Overlays |
| A port row's focus ring (designer, 2026-11-30, F1) | Inside the row, 2 px in; with hover, the hover outline 1.5 px inside the ring; focus is the outermost mark of what it marks and never draws over a neighbour | Jacks, Selection and focus |
| Warning and error colours (designer, 2026-11-30, F2) | Both `ERROR_TEXT`; a warning's word and an outline triangle, an error's bold word and a filled triangle; `WARNING_TEXT` removed with #948 (2026-11-30) | Status messages, Palette tokens |
| A hovered or focused port label (designer, 2026-11-30, F3) | `#ECEEF2` (`surfaces.text`): the text colour, not the selection white | Jacks |
| Focus at a distance (designer, 2026-11-30, F4) | The focused tile draws at Full detail at every step | Level of detail |
| The picked part of a range, and pairs by hue (designer, 2026-11-30, F9) | Blue plus a 1.5 px ring in `#ECEEF2`, the text colour, not the selection white; two marks that differ only in hue at equal lightness also differ in shape or line, checked as role pairs under 1.5:1 | Marks on controls, Signal colours and shapes |
| The port row's marks in one box (navigator and architecture, plan review round 2, 2026-11-30) | A port's row is its side's half of the tile's row; the focus ring and the hover outline take one box, 2 px in across the row and from the activity ring's outer edge plus 2 px to the row's far edge less 2, mirrored for outputs; with both, the outline 1.5 px inside the ring | How a jack is drawn |
| Rings at every zoom (accessibility, plan review round 2, 2026-11-30) | Rings and edges, and their gaps and insets, keep their token's size in screen pixels at every zoom; a ring inside a part too small for it gives up its inset first, then covers the part; tested at `MIN_ZOOM` | Selection and focus |
| A new style reaches the GPU (architecture, plan review round 2, 2026-11-30) | Each cached build carries a build key that includes the style, and the renderer uploads when the key differs, a pure function tested with no GPU | How the definition is built |
| Which pairs need a cue (accessibility, plan review round 2, 2026-11-30) | Every role pair under 1.5:1, computed by the test, has its row; 27 today | Signal colours and shapes |
| Which roles are text (product owner and architecture, plan review round 2, 2026-11-30) | A list in `floors`: the editable value, Phase's tint, and the warning's tint and `chrome.error_text`; light off is never text; the gallery fails on a text run in a role colour not on the list | How the definition is built |
| The warning and error icons (product owner, plan review round 2, from the designer's SvfSpec path, 2026-11-30) | `icons.warning`, the outline triangle and its mark, and `icons.error`, the same triangle filled with the mark cut out by the even-odd rule, drawn in `chrome.error_text` at 12 px | Family icons |
| What the gallery compares (Brylie, B1 extended, 2026-11-30) | The panels' paint list and the canvas frame's instance data, numbers equal within 1/64 px and colours within one 8-bit step, so a 1 px move fails and platform maths does not | Token export and gallery |
| The literal rule's last gaps (architecture, plan review round 2, 2026-11-30) | Struct fields named for a size are refused; the clock mark's colour, a turned-off assignment's alpha, and `CABLE_OPACITY` move into the definition in #942; a CI step fails on a ratchet entry that rose; in plan review round 3 the step became a first-parent walk, each merge commit against the branch before it, so working commits inside an issue's branch are free and a new file never joins the list | The literal rule |
| Where the step and the focus key the caches (architecture, plan review round 2, 2026-11-30) | Every cache whose content depends on the step keys on the step and the focused tile | Level of detail |
| Where the definition lives (the plan's questions B3 and B2; Brylie, 2026-11-29; ADR-0054) | `crates/kudelma-style`, depending on `kudelma-ui-core` alone; the canvas and the app read it, `kudelma-ui` takes every look from its host; the literal test lives in `kudelma-app` | How the definition is built, The literal rule |

## Out of scope

- Tabs and the matrix layout: [#456](https://github.com/brylie/LoomDSP/issues/456).
- The inspector, help, and browser layouts: [#457](https://github.com/brylie/LoomDSP/issues/457), which uses these tokens.
- Light theme and user themes: FR-PANEL-06, M3.
- Canvas text sizes, which scale with zoom, except the 12 px floor of [Module anatomy](#module-anatomy).
- Interface scale ([#525](https://github.com/brylie/LoomDSP/issues/525)), with the default zoom that follows it, so a player who needs larger text starts at 100% or closer, and the gallery's views at 200%.
- A tenth family icon, for a Systems family, unless that family is accepted.
- Fonts: the app keeps the system's UI font.

## Open points

Each is for the M2.5 plan sign-off, with a recommendation. A point marked Settled keeps its number, because other specs link to points by number.

1. **Where a signal type's colour lives** (the plan's question B2). Settled (Brylie, 2026-11-29): `SignalType::colour` is removed; the style definition holds the five signal colours by role name, and the app maps a signal type to its role ([ADR-0054](../adr/0054-one-style-definition-in-its-own-crate.md); [How the definition is built](#how-the-definition-is-built); the first criterion of [Acceptance criteria](#acceptance-criteria)).
2. **Hover marks and the 1.5 px floor.** Settled (designer, 2026-11-29): both 1.5 px in `control_edge`; the jacks-only target is the ring's outer edge, 26 to 29.6 px by shape, which the designer rounds to 30 ([Jacks](#jacks); Decisions).
3. **When the activity ring drops.** Settled (designer, 2026-11-29): at the header-and-jacks step ([Level of detail](#level-of-detail); Decisions).
4. **The header's fill.** Settled (designer, 2026-11-29): the tile's own `#2B2E35` ([Surfaces](#surfaces); Decisions).
5. **Where each port connects, in the inspector.** Settled (navigator, 2026-11-29): built in [#948](https://github.com/brylie/LoomDSP/issues/948), from the patch map's model ([The inspector](#the-inspector); Decisions).
6. **Marks on a highlighted inspector row.** Settled (designer, 2026-11-29): Phase takes its tint; the warning takes `ERROR_TEXT` ([The inspector](#the-inspector); Decisions). The word on a raised row is point 19.
7. **Level of detail and the default zoom against panels.md and panel widgets.** [Level of detail](#level-of-detail) and [Default zoom](#default-zoom) differ from what is implemented: the two Level of detail tables in [panels](panels.md#level-of-detail) and [panels, module panels](panels.md#level-of-detail-68) keep widget shapes at middle zoom, their framing rule fits a patch between 83% and 100%, and [panel widgets](panel-widgets.md#shared-rules), rule 9, gives every widget a middle-zoom shape. Settled at the M2.5 plan sign-off (Brylie, 2026-11-30): those sections change with this one, to the three steps and the default zoom here, in [panels](panels.md#level-of-detail) (both tables and the framing rule) and [panel widgets](panel-widgets.md#shared-rules), rule 9, each built by #945. Done with #945 (2026-12-02): those sections now read the three steps.
8. **How the gallery is compared** (the plan's question B1). Settled (Brylie, 2026-11-29, extended on 2026-11-30), for M2.5: CI compares the panels' recorded paint list and the canvas frame's instance data, numbers equal within 1/64 px, with text positions left out, and PNG captures are pictures for people, drawn locally (Brylie, 2026-12-08: CI no longer draws them) ([Token export and gallery](#token-export-and-gallery)). [#213](https://github.com/brylie/LoomDSP/issues/213) stays open for the wider question.
9. **A jack's size, and the ring's gap at the corners.** Settled (designer, 2026-11-29): sizes at the outside edge, the gap measured where smallest ([How a jack is drawn](#how-a-jack-is-drawn); Decisions).
10. **The knob body and the other controls' body.** Settled (designer, 2026-11-29): raised for press or type, recessed for turn or drag ([Surfaces](#surfaces); Decisions).
11. **What takes the family colour's place.** Settled (designer, 2026-11-29): as recommended ([What stays of the family colours](#what-stays-of-the-family-colours); Decisions).
12. **Marks on a control that read a role colour today.** Settled (designer, 2026-11-29): [Marks on controls](#marks-on-controls) (Decisions).
13. **The clock mark beside a Phase jack.** Agreed (2026-12-26): a solid clock, with no open ring ([What stays of the family colours](#what-stays-of-the-family-colours); Decisions).
14. **What the literal test can prove.** Settled (navigator, 2026-11-29): NFR-OSS-09 and the criterion promise what [the literal rule](#the-literal-rule) refuses; numbers inside arithmetic are left to review (Decisions).
15. **A focused cable.** Settled (navigator, 2026-11-29): no cable takes keyboard focus in M2.5 ([Selection and focus](#selection-and-focus); Decisions).
16. **The width of a cable's selected edge.** Settled (designer, 2026-11-29): 2 px, as a tile's ([Selection and focus](#selection-and-focus); Decisions).
17. **Which lines are marks.** Settled (designer, 2026-11-29): as recommended ([The style definition](#the-style-definition); Decisions).
18. **The tile's layout under the anatomy.** Settled (designer, 2026-11-29): as recommended ([Module anatomy](#module-anatomy); Decisions).
19. **A warning's word on a highlighted inspector row.** Settled (navigator, by the designer's E12 rule, 2026-11-29): a role colour under its floor switches to its own tint, never another hue, so on a raised fill the word takes the warning red's text tint, `roles.warning_text` (`#F09090`), and the icon and the border keep `ERROR_TEXT` ([The inspector](#the-inspector); Decisions). The same tint is a warning's or an error's text on a tile (navigator, 2026-11-30).
20. **A port row's focus ring against the activity ring.** Settled (navigator, 2026-11-30): option (a), as recommended below; the ring goes round the label and stops short of the jack's activity ring, and the jack keeps its own marks ([Jacks](#jacks); Decisions). The designer sees it in the send-back screenshots. The question: F1 puts the focus ring inside the 26 px row, its outer edge 2 px in and 2 px wide, which leaves 18 px clear inside it, and with hover the hover outline 1.5 px inside the ring, which leaves 12 px. The activity ring is 19 px across round a circle, 20 round a diamond, 21 round a pill, and 22.6 round a square (E4), so on a focused port that carries signal the two rings cross where the jack sits, whichever edge of the row the jack is on. This spec reads "1.5 px inside the ring" as a 1.5 px gap; if the designer meant the outline drawn just inside the ring with no gap, it leaves 15 px. A taller row would not help, because the jack sits at the row's end, where the ring's side passes 2 to 4 px in. *Options:* (a) the focus ring goes round the row's label only, so the jack and its activity ring stay outside it; (b) the activity ring is not drawn while its row has focus, since the focus ring is the outermost mark there. *Recommendation:* (a): the ring still marks the row, and every mark keeps its meaning.
21. **A refused field's border.** Settled (navigator, 2026-11-30): `INVALID_BORDER` is 3 px, twice the 1.5 px field border, as recommended below ([Overlays](#overlays); Decisions). The question: `INVALID_BORDER` is 2 px, "twice a rule", so it reads without colour ([#897](https://github.com/brylie/LoomDSP/issues/897)). When a field's border becomes a 1.5 px mark, 2 px is a step of 0.5 px, which few players can see. *Recommendation:* 3 px, twice the field's border, so the width alone still says the text is refused.
