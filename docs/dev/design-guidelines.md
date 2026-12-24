# Design guidelines

How to design and change what Kudelma looks like: a module's face, a control, or the app around the canvas. This page is a short guide to the decisions we have made. Each rule links to the specification or the decision record that holds it, with its numbers and its reasons. When this page and a specification disagree, the specification wins; fix this page.

The goals behind these rules are in the [design philosophy](../product/philosophy.md#trust-at-first-sight). The approved look they come from is the calmer-controls prototype of 17 December 2026, recorded in [ADR-0093](../adr/0093-controls-share-one-set-of-measures.md).

## The aim

> "We want a user to open this application, or see a screenshot, and immediately have a sense of trust that it is a reliable creative tool and worth their time." (Brylie, 2026-12-18)

Kudelma should feel familiar, tactile, reliable, polished, elegant, and inspiring. Accessibility and usability come first. Parts look solid, as if you could touch them, so a hardware player feels at home, but they never try to look real.

## Three questions for every design

Ask these of a whole module, or a whole view, not of one part:

1. **Does it say how it works at a glance?** A player should grasp what a module does from its face, with almost no help page.
2. **Is the whole calm?** Shared edges and centre lines, even margins, no part that repeats what another shows, nothing drawn that means nothing.
3. **What moves?** Movement shows the module working and its state changing. A playing patch should look alive.

*Why whole:* fixing one part at a time gave us odd layouts, lopsided tiles, and chart junk (Brylie, 2026-12-18).

## Show, don't tell

- **The value is the control.** Where the exact number matters, show the value, its unit, and a symbol that pictures what it changes, as Constant, Level Constant, and Pitch Constant do. Drag it, or click it to type. A value is played, modulated, MIDI-mapped, and automated like any knob ([ADR-0094](../adr/0094-a-plain-value-may-be-played-and-modulated.md)).
- **A knob or a value, whichever reads best.** A knob or a fader suits a control whose position says something at a glance among others. A value suits one whose number matters ([Shared measures](../design/visual-system.md#shared-measures)).
- **The picture can be the control.** Where a picture shows what a number cannot, draw it, and let the player drag it, as a response curve's handle moves its filter ([module faces](../design/module-faces.md)). Not built yet: dragging an envelope's points or a reverb's tail.
- **Symbols where they are clear, words where none is.** A symbol can stand for a word inside a repeated group, such as a sequencer row's gate, value, and accent outputs, with the word on hover. Where no symbol is clear, the word stays. A screen reader always hears the full name.

## No chart junk

**If nothing is there, draw nothing.** A shape that means "nothing here" is still something to read. Steps past a sequencer row's length are not drawn: the row's ragged end shows its length by itself ([Step grid, Cells](../design/panel-widgets.md#step-grid)). No outline round every part, no divider under a header, no border round a well ([Surfaces](../design/visual-system.md#surfaces)).

The one exception is a mark that makes an empty place usable: an empty step inside a row's length has a faint dot, because it is a step you can press ([ADR-0096](../adr/0096-an-empty-step-shows-a-faint-dot.md)).

## Raised to touch, sunk to read

- **Depth says what a part is for.** A part you move or press is raised: lighter at its top, with a soft shadow. A part you read or fill in is sunk into a well. Neither has an outline ([Surfaces](../design/visual-system.md#surfaces)).
- **One set of measures.** A 32 px grip, a 32 px box, a 56 px column, 14 px text, 16 px margins, and gaps in steps of 4: 4 or 8 inside a group, 16 between groups ([Shared measures](../design/visual-system.md#shared-measures)).
- **Orange marks the player's hand:** a value they set, and the one main action of a view (Primary), which is never more than one. It is never a highlight, a selected row, a focus mark, or a hover ([Shared measures](../design/visual-system.md#shared-measures), [Button roles](../design/visual-system.md#button-roles)).
- **White marks what is happening now:** the playing step, the sounding note, the live point. A white outline means a selected module or cable, so a face never draws one ([module faces, rule 4](../design/module-faces.md#rules)).
- **A button or a switch.** A two-state button is for what you play while the music runs, such as Mute and Solo: raised when off, pressed in and lit when on. A switch is for a setting you choose and leave, such as Loop.
- **One look for a button everywhere.** A button in the window is drawn as a module's button is: raised while it waits, sunk while it is pressed. A coloured fill is kept for the one main action of a view, a danger action, and a mode that is on ([Button roles](../design/visual-system.md#button-roles)).
- **Tokens only.** Every colour and size comes from the style definition, never a literal in the UI code ([The literal rule](../design/visual-system.md#the-literal-rule)).

## Layout

- **Lay a module out as a whole,** after its parts are known: shared centre lines, shared edges, symmetry where the parts allow it ([Shared measures](../design/visual-system.md#shared-measures)).
- **Group what repeats, and draw the link.** Repeated outputs sit in one sunk band per row, and a dotted thread joins the row to its band, so neither needs a number.
- **Progress shows on the thing that plays,** such as an outline round the playing step, not on a separate marker.
- **A tile does not resize while you play.** A sequencer row that gets shorter leaves empty room on its tile, so no jack or cable moves.

## Movement

- **Movement shows work.** A playing step, a dot riding a curve, a level falling, a ring turning. Each face moves by its redraw policy: on a change, while the music plays, or every frame within a shared budget, and it falls back to on a change when it is off screen ([Redraw policies](../design/module-faces.md#redraw-policies)). Movement never rebuilds the canvas's GPU data each frame ([Working on the canvas and app](../../CONTRIBUTING.md#working-on-the-canvas-and-app)).
- **A playing patch looks alive; a silent one is still.** Cables do not animate: the life is in the faces, where the work happens ([Cables do not animate](../design/panels.md#cables-do-not-animate)).
- **Reduced motion.** With the system's reduced-motion setting on, movement steps calmly, at most every 250 ms ([Reduced motion](../learn/reduced-motion.md)). A meter's bar keeps its movement: a level is information, not decoration ([Why the meter keeps moving](../learn/reduced-motion.md#why-the-meter-keeps-moving), [module faces, Reduced motion](../design/module-faces.md#reduced-motion)).

## Accessibility and use

These are top-tier, not a later pass ([Accessible from day one](../product/philosophy.md#accessible-from-day-one)).

- **Contrast.** Text is 4.5:1 or more, and whatever identifies a control is 3:1 or more, checked by the floor tests (WCAG 2.2, SC 1.4.3 and 1.4.11).
- **Never by colour alone.** State shows by shape, depth, or a letter as well ([colour roles](../learn/colour-roles-and-colour-vision.md)).
- **Nothing essential on hover only.** A hover gives the full name or more detail; the face itself must still make sense.
- **Keys follow the WAI-ARIA Authoring Practices** for the pattern in use: grid, menu button, toolbar, listbox, dialog. Where a behaviour is in doubt, follow the pattern and cite it.
- **Every command has a key a compact keyboard reaches without fn** ([UI layer, section 6, rule 13](../design/ui-layer.md)).
- **Increased contrast** brings back an outline round each tile, and moves nothing ([Surfaces](../design/visual-system.md#surfaces)).
- **Every control has a name and a role** for a screen reader from the day it is built.

## Modules

- **One job each.** Modules stay simple and close to one purpose, and combine in a patch.
- **Small quality-of-life features, with care.** When a feature is so close to a module's purpose that players expect it, and it saves repetitive patching or opens a technique they might miss, build it in, even if another module can do the same. Example: Skew on the LFO (not built yet), though a Phase Warp on its Phase input gives the same shape. Each such feature must earn its place on the face, and the general tool stays for other uses. *Why:* the goal is happy, creative players, and a simple patch beats a clever one (Brylie, 2026-12-18).
- **Our own design.** Design from the module's purpose and published theory. Never copy another product's panel, names, or manual ([ADR-0018](../adr/0018-clean-room-module-development.md)).

## How to check a look

1. Brief the module designer before you build a new face or change a look, and build from their drawing.
2. Draw the module's sheet and look at all of it, not a crop ([Looking at one module](module-view.md)). The sheet shows every state, including focus, modulation, increased contrast, reduced motion, and the colour-vision views.
3. Look at the sheet in grey as well. What still reads in grey does not rest on colour.
4. Regenerate the gallery and read what changed.
5. Ask for a review of the look with the sheets ([Asking for a review of its look](module-view.md#asking-for-a-review-of-its-look)).

## Where decisions live

A new rule of how things look goes in its specification, usually [visual-system.md](../design/visual-system.md), [panel-widgets.md](../design/panel-widgets.md), or [module-faces.md](../design/module-faces.md), and a decision that changes an accepted one gets its own ADR. Then add a line here that points to it.
