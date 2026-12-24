# Designer Brief

What a UI designer needs on day one with Kudelma: where the tokens are, which decisions bind a design, how we measure accessibility, and what the renderer can and cannot do. This page only links. The documents it links are the source, so when one changes, this page needs no edit.

- **Kind:** living guide.
- **Status:** Agreed, 2026-11-27. The M2.5 homes of the tokens, the floors, and the zoom and motion lines are Agreed at the M2.5 plan sign-off (2026-11-30).
- **Why it exists:** the [UI redesign canvas](../research/2026-11-ui-redesign.md) was first drawn with placeholder colours, seven signal types, and text under our smallest size, because none of this was in one place. Two review rounds then carried it to the designer by hand.

## Design in our tokens

Propose a change as a token diff, by name, not as new values in a mockup. A token's name is its path in the style definition, such as `roles.audio` or `surfaces.tile` ([visual system, How the definition is built](visual-system.md#how-the-definition-is-built)).

| What | Where today | With M2.5 ([#942](https://github.com/brylie/LoomDSP/issues/942), Agreed at the plan sign-off) |
|---|---|---|
| Canvas colours: tile, text, value orange, modulation pink, lights, focus, warning, the 16 swatches | `crates/kudelma-style`: the `surfaces`, `roles`, `canvas`, and `swatches` groups, values under `src/dark/` | Done with #942 |
| App colours, text sizes, button roles | `crates/kudelma-style`: the `chrome`, `type_scale`, and `buttons` groups; `crates/kudelma-app/src/style.rs` keeps names for them and holds no number of its own | Colours and text sizes done with #942; the chrome's sizes with [#948](https://github.com/brylie/LoomDSP/issues/948) (2026-11-30) |
| Signal colours | `roles` in `crates/kudelma-style`, by role name; the app maps a signal type to its role (`signal_role`, [ADR-0054](../adr/0054-one-style-definition-in-its-own-crate.md)) | Done with #942 |
| Port shapes | `signal_shape` in `crates/kudelma-app/src/scene.rs` | The same, with each shape's size a token under `canvas.jack` ([#943](https://github.com/brylie/LoomDSP/issues/943)) |
| Family icons | The nine family icons and the two triangles, drawn by `kudelma-ui`'s vector icon | `icons` in `crates/kudelma-style` ([#944](https://github.com/brylie/LoomDSP/issues/944)) |
| The rules for all of them, with measured contrast | [Visual system](visual-system.md): type scale, button roles, role tokens, palette tokens, [the style definition](visual-system.md#the-style-definition) and its floors, [signal colours and shapes](visual-system.md#signal-colours-and-shapes), [module anatomy](visual-system.md#module-anatomy) | The same page |
| Module faces | [Module faces](module-faces.md) | The same page |

The text sizes are five: `SMALL` 12, `BODY` 14, `CONTROL` 14, `HEADING` 16, `TITLE` 20. The app's panels use nothing smaller than 12 px. Tiles keep that 12 px floor at 100% zoom and sit well above it: port labels and control names are 14 units, readouts 16, badges 12, and the title 15 (ADR-0093; [ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md)), and a patch opens at a default zoom of 9/11, about 82% ([visual system, Default zoom](visual-system.md#default-zoom)).

**Floors.** Every accessibility floor (text size, contrast, ΔE, mark width, jack and target sizes, the focus ring) is a test over the style definition with M2.5, so a restyle may change any token, and CI refuses one that breaks a floor ([visual system, The style definition](visual-system.md#the-style-definition); NFR-UX-08).

**The token export:** [`style-tokens.json`](style-tokens.json), every token in the W3C Design Tokens Format Module 2025.10, which design tools read, with each colour's use, its measured contrast on what it is drawn on, and its nearest role. CI checks that it is current, so it is the place to read values from. **The gallery:** every widget, jack state, button role, and face, drawn by the app's own code; each CI run attaches its pictures as the `gallery` artifact, in the normal vision and three colour-vision simulations ([visual system, Token export and gallery](visual-system.md#token-export-and-gallery); [#949](https://github.com/brylie/LoomDSP/issues/949)).

## Signals

There are five signal types, and every cable is a 32-bit float at the sample rate. Types are hints: any output can be patched to any input (ADR-0007).

| Type | Meaning | Shown to the player as | Jack shape (ADR-0052) |
|---|---|---|---|
| Audio | Sound | dB, waveforms | circle |
| Modulation | Envelopes, LFOs, levels, macros | the parameter's units | diamond |
| Pitch | 0.1 per octave, 0.0 is middle C | note names and Hz | pill |
| Gate | High above 0.2, low again below 0.1. A trigger is a one-sample pulse on a Gate port | on and off; a lamp | square |
| Phase | 0 to 1, wrapping | a ring with a hand | ring with a hand |

Explainers: [pitch](../learn/pitch.md), [triggers and gates](../learn/triggers-and-gates.md), [phase and cycles](../learn/phase-and-cycles.md), [normals](../learn/normals.md) (what an unpatched input reads).

**Ports and parameters carry their own text and units** (ADR-0016): a label, a one-sentence description, and a display unit, so "1.2 kHz" comes from the descriptor, not from the design. See [port and parameter text](port-and-parameter-text.md).

## Modules

The [module catalogue](../product/module-catalogue.md) lists every planned module type, with an `MT-` ID and a milestone. A new module starts from its entry. Use the catalogue's names, or say which entry a new idea belongs to.

## Decisions that bind a design

- [ADR-0007](../adr/0007-polymorphic-signal-model.md): five signal types, hints and never locks.
- [ADR-0011](../adr/0011-everything-is-a-module.md): everything is a module; there is no arranger of clips or tracks. [ADR-0077](../adr/0077-a-modules-lanes-over-song-time-edited-in-a-bottom-dock.md): the Automation module's lanes are edited in a dock along the bottom of the window.
- [ADR-0016](../adr/0016-ports-and-parameters-carry-their-own-text.md): ports and parameters carry their labels, descriptions, and units.
- [ADR-0018](../adr/0018-clean-room-module-development.md): clean room. Our own names, words, and layouts; never another product's panels or text.
- [ADR-0029](../adr/0029-module-families-and-a-shared-palette.md): eight module families, the reserved colours, and how we measure colour.
- [ADR-0043](../adr/0043-unpatched-means-normalled.md): an unpatched input reads its default; an empty slot passes through.
- [ADR-0052](../adr/0052-signal-colour-and-shape.md): colour for signals and state, not families; jack shapes.
- [ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md): one module anatomy and twelve face archetypes.
- [ADR-0054](../adr/0054-one-style-definition-in-its-own-crate.md): one style definition in its own crate, `kudelma-style`; a signal type's colour is a role there.
- [ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md): a face handle answers the arrow keys as its knob twin does, Shift finer.

## Keys

The keyboard rules and their reasons are in [UI layer](ui-layer.md), section 6. The app's shortcut list is the Keyboard shortcuts help page ([help pages](help-pages.md)). Check a new key against both before drawing it: for example, `[` and `]` already follow cables, and Ctrl+Tab, with F6 as an alias, moves between regions.

**Every key must work without fn** (Brylie, 2026-11-27). Many laptops have no Page Up, Page Down, Home, End, or keypad, and their F-keys need fn. So a command on any of those keys also needs a binding without fn, or a visible route such as a button or a menu item. F6 passes, because Ctrl+Tab does the same. Check every proposed key against this rule.

## Accessibility, and how we measure it

- **WCAG 2.2, level AA.** Text 4.5:1 (SC 1.4.3). A graphic that carries meaning, or a control's only mark, 3:1 (SC 1.4.11). Pointer targets at least 24 px (SC 2.5.8); a port's target is its whole 26 px row.
- **Colour is never the only cue** (NFR-UX-03): every role also has a shape, a pattern, or a word.
- **Colour difference:** every pair of role colours at least ΔE 14, by CIE76, in normal vision and in protanopia, deuteranopia, and tritanopia, simulated by Machado, Oliveira and Fernandes (2009) at severity 1 in linear sRGB. Measure against the colours the code draws on (the tile is `#2B2E35`), not against a mockup's fills.
- **Screen readers:** every control has a name and a value in its units; live values reach a screen reader at most every 250 ms, and never through a live region ([UI layer](ui-layer.md), section 7, rule 7).
- **Motion:** anything that moves can be stopped, and each face has a reduced-motion form (SC 2.2.2, 2.3.3; [module faces](module-faces.md)). With M2.5, reduced motion follows the system's setting, with Follow system, On, and Off in Preferences ([preferences](preferences.md#reduced-motion)). With it on, trigger lights hold for 250 ms, and the scope, the level history, the XY Scope, and the Spectrum widget and face show still snapshots, refreshed once a second and labelled with their age ([module faces](module-faces.md#reduced-motion)). Draw each moving part's reduced-motion form beside it.
- **Zoom:** the size floors hold at 100% zoom. A patch opens a little farther out, about 82%, and Cmd+0 gives 100% ([visual system, Default zoom](visual-system.md#default-zoom)). Measure a design at 100%.
- **Keyboard:** everything a pointer can do, a key can do (NFR-UX-01). Where a key or a role is in doubt, follow the WAI-ARIA Authoring Practices pattern.

## Product principles

Read [the vision](../product/vision.md), above all principle 2 (patch anything to anything), 11 (every decision teaches), 12 (one design language), and 13 (let players see how a sound is made).

## What the renderer can do

- **The canvas draws on the GPU** with our own pipelines: rounded boxes, cable curves, glyphs, and shadows ([UI layer](ui-layer.md), [ADR-0041](../adr/0041-own-ui-layer.md)). No gradients, blurs, or blend modes today; ask before relying on one.
- **The system UI font**, through Parley. The app embeds no UI font, so do not rely on a mockup font's metrics.
- **Frames cost.** The canvas redraws only when something visible changes (NFR-PERF-04), and moving faces share one frame budget ([UI layer](ui-layer.md), section 3, rule 9). Say for each moving part whether it must move, or can redraw on change.
- **Desktop first.** Plugin windows and the web come later, on the same UI layer.

## Scope

The [roadmap](../product/roadmap.md) says what each milestone builds. M3, "Living systems", holds front panels, performance mode, scenes, sequencers, and most new modules. A design for something later is welcome, but say which milestone it is for.

## Wanted

Explainers in [`docs/learn/`](../learn/README.md), suggested by the design canvas and not yet written: phase drawn as a ring, arithmetic as geometry, and a template for reference cards (an idea, a picture, its theory, and cited sources). Three more came with M2.5: [colour roles and colour vision](../learn/colour-roles-and-colour-vision.md) (with [#942](https://github.com/brylie/LoomDSP/issues/942)), [reading a module face](../learn/reading-a-module-face.md), and [reduced motion](../learn/reduced-motion.md) (both with [#946](https://github.com/brylie/LoomDSP/issues/946)).
