# Panel Widgets Specification

The baseline set of panel widgets that LoomDSP modules, sub-patches, and front panels share, so each kind of interaction has one common way to work.

- **Kind:** living specification.
- **Status:** Agreed, M2. The plan and its open points were settled with the maintainer on 2026-11-01 ([#278](https://github.com/brylie/LoomDSP/issues/278)); see [Settled in review](#settled-in-review). The [read-only shape preview](#read-only-shape-preview), the [select list](#select-list), and the [segmented control](#segmented-control) are Implemented. The widgets that exist today (knob, toggle, radio buttons, button, light, meter) are specified and Implemented in [panels.md](panels.md#module-panels-on-tiles-m1). Sizes marked "starting size" may be tuned while building, against the estimated label widths ([#120](https://github.com/brylie/LoomDSP/issues/120)), without a spec change. **Agreed at the M2.5 plan sign-off** (2026-11-30): the [face](#face) widget, the new rule 9, and the M2.5 changes marked in [Read-only shape preview](#read-only-shape-preview), [Bindings](#bindings), and [Open points](#open-points).
- **Decision behind it:** [ADR-0024](../adr/0024-widgets-follow-the-kind-of-value.md) (widgets follow the kind of value, and structured data has shared kinds with one editor each). Builds on [ADR-0013](../adr/0013-modules-carry-their-own-panel.md) (modules carry their own panel).
- **Use case and requirements:** UC2, UC3. FR-PANEL-02, FR-PANEL-03, FR-PANEL-04, FR-LIB-02, FR-LIB-12, FR-LIB-16, FR-LIB-17, FR-LIB-18, FR-LIB-19, FR-LIB-29, FR-MOD-04, FR-VIS-02, FR-VIS-03, NFR-UX-01, NFR-UX-02, NFR-UX-03.
- **Builds on:** [panels.md](panels.md) (widgets, layout, interaction, level of detail, redraw), [modulation.md](modulation.md) (range arcs, dots, live value), [telemetry.md](telemetry.md) (probes), [port and parameter text](port-and-parameter-text.md) (labels and descriptions).
- **Prior art:** hardware synthesizers and other patching tools have knobs, faders, rotary switches, scopes, and drawn envelopes. They are named here only to explain a convention, such as "an XY scope shows one signal against another, like an oscilloscope in XY mode". The widget set, names, and gestures below come from our own catalogue and requirements (ADR-0018).
- **Issues:** [#278](https://github.com/brylie/LoomDSP/issues/278) (agree this plan), widgets [#279](https://github.com/brylie/LoomDSP/issues/279) (select list), [#280](https://github.com/brylie/LoomDSP/issues/280) (XY scope), [#281](https://github.com/brylie/LoomDSP/issues/281) (curve editor), [#282](https://github.com/brylie/LoomDSP/issues/282) (shape from parameters), [#283](https://github.com/brylie/LoomDSP/issues/283) (fader), [#284](https://github.com/brylie/LoomDSP/issues/284) (number), [#285](https://github.com/brylie/LoomDSP/issues/285) (readout), [#286](https://github.com/brylie/LoomDSP/issues/286) (XY pad), [#287](https://github.com/brylie/LoomDSP/issues/287) (step grid), [#288](https://github.com/brylie/LoomDSP/issues/288) (waveform, and its frames), [#289](https://github.com/brylie/LoomDSP/issues/289) (keyboard inside composite widgets), [#313](https://github.com/brylie/LoomDSP/issues/313) (range), [#314](https://github.com/brylie/LoomDSP/issues/314) (step grid ring and keys layouts). Related: [#7](https://github.com/brylie/LoomDSP/issues/7) (umbrella, closed), [#50](https://github.com/brylie/LoomDSP/issues/50) (module data), [#60](https://github.com/brylie/LoomDSP/issues/60) and [#62](https://github.com/brylie/LoomDSP/issues/62) (scope), [#61](https://github.com/brylie/LoomDSP/issues/61) (resizable tiles), [#76](https://github.com/brylie/LoomDSP/issues/76) (panel editor), [#99](https://github.com/brylie/LoomDSP/issues/99) (stepped and decibel mappings), [#101](https://github.com/brylie/LoomDSP/issues/101) (keyboard without a mouse), [#109](https://github.com/brylie/LoomDSP/issues/109) (spectrum), [#114](https://github.com/brylie/LoomDSP/issues/114) (lights and triggers), [#118](https://github.com/brylie/LoomDSP/issues/118) (display value labels), [#120](https://github.com/brylie/LoomDSP/issues/120) (estimated label widths), [#160](https://github.com/brylie/LoomDSP/issues/160) (choice names), [#199](https://github.com/brylie/LoomDSP/issues/199) and [#208](https://github.com/brylie/LoomDSP/issues/208) (test modules).

## Goal

A user who has learned to turn the cutoff knob, pick a filter slope, and shape an envelope on one module can do the same on every other module, on a sub-patch tile, and on a front panel, without learning anything new. When they meet the Segment Envelope, the Curve Reader, and the Shaper's drawn curve, all three edit a curve in exactly the same way. When they meet "Unison voices" and "Filter slope", both show a word or a number they can click to see the other choices.

The panels spec already lists a widget set ([panels.md, Widgets](panels.md#widgets)). This document checks that list against the [module catalogue](../product/module-catalogue.md), fills the gaps, and says for each widget:

- what it binds to;
- how it shows modulation;
- how it works by pointer and by keyboard, and what it tells a screen reader;
- which catalogue entries use it.

## Read-only shape preview

**Status:** Agreed and Implemented for Envelope, LFO, Dynamics, and Phase Warp, with the live shape ([#282](https://github.com/brylie/LoomDSP/issues/282)). Ladder's response is its [face](#face). This is the parameter-driven display slice of the Curve widget. It does not edit curve data.

- A module can declare a pure sampler on a display widget. The sampler takes its current parameter values and a horizontal position from 0 to 1, and returns a vertical position from 0 to 1. The app samples it on the control thread when panel values change. The canvas draws those values from its separate control buffer. No drawing or allocation runs on the audio thread.
- The preview is 5 grid units high and sits above the related controls. It uses the width declared by the panel. Modules without a useful result have no preview and no reserved gap. Its bounded surface and caption mark it as a display; orange remains the editable-value colour. No family has a colour, so the line takes the signal colour of the output it describes, as a face's curve does, so Envelope's and LFO's contours are the Modulation colour (designer, 2026-11-29; the visual system's [open point 11](visual-system.md#open-points), settled; Implemented with [#944](https://github.com/brylie/LoomDSP/issues/944), 2026-11-30). A preview bound to no output draws its line in the dim text, `surfaces.text_dim` (navigator, 2026-11-30). It has no handles or editing pointer, and a drag on it moves the tile.
- Envelope puts the shape first, with the live Level light beside it at the end of its row, then a row with the Mode list and the Loop toggle, then its seven knobs in the order the stages run: Delay, Attack, Hold, Decay, Sustain, Release, and Curve ([Panel layout](panels.md#panel-layout); [Envelope](envelope.md#panel)). A knob the mode does not use is hidden and the others close up ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)). The shape shows one cycle, a loop included, in the order the stages run: delay at 0, attack, hold at 1, decay, the sustain's plateau, and release, each only where the mode has it. Timed stages, the delay, and the hold use their durations with a minimum schematic width of 12 percent of the total or 30 ms, whichever is longer, so a short attack remains visible. The plateau is one fifth of the total. AD has no plateau or release, and AR no hold or decay, with its plateau at 1. The view shows the selected bend but cannot predict the gate's release time. The Level light sits beside what it reports, as [panels](panels.md#panel-layout), rule 4, asks: at the right end of the shape's row, beside the contour whose level it shows, with the shape 18 units wide to leave it room. No light sits just above a knob (Implemented with [#948](https://github.com/brylie/LoomDSP/issues/948), 2026-11-30; [#495](https://github.com/brylie/LoomDSP/issues/495), Part 3). *Why:* above the Curve knob, the light and the knob read as one control.
- **A decorative preview** (`Widget::decoration`) is left out of the accessibility tree. A module marks one so when the preview only repeats what its controls and its spoken line already say, as the Delay's row of repeats does until its face is built ([delay effect, Panel](delay-effect.md#panel)). *Why:* a screen reader would otherwise meet a node with nothing new in it.
- Phase Warp shows where each place in the cycle goes, from its shape and amount. Two readouts beside it give two of its points as text.
- LFO shows one cycle of the selected shape. Rate and sync change playback, not the shape of that cycle.
- Ladder has no preview. Its response curve [face](#face) draws its small-signal low-pass response from 20 Hz to 20 kHz on a logarithmic horizontal axis and -60 to +12 dB vertically. The model uses the selected number of one-pole stages and its feedback gain, including the bass reduction at high resonance. Drive and nonlinear saturation are omitted because they depend on the input signal. The curve is not a measurement of the live audio. See [How a ladder filter sings](../learn/ladder-filter.md).
- By rule 9's steps, the shape shows with its caption at the Full and Reduced steps and is not drawn at the header-and-jacks step. No separate timer runs for a preview.
- **The live shape.** The solid line shows the shape at the knobs' values. While an assignment that is on moves one of the module's parameters, a thin dashed line over it shows the shape at the values the module plays now, in the assignment colour (`roles.assignment`, `canvas.controls.live_shape_line`, 1.5, and `canvas.controls.live_shape_dash`, 4 on, 3 off). *Why dashed:* the two lines are equally wide, and differ without colour (NFR-UX-03). Why there are two lines: [Two lines in one picture](../learn/modulation-without-cables.md#two-lines-in-one-picture).
  - **Its values.** It takes each modulated parameter's live value ([modulation.md, Live value](modulation.md#live-value)), mapped back to the parameter's own unit, and rounded for a whole number or a choice. So a modulated Mode draws the shape of the mode that plays. A parameter with no live value counts at its knob's value. A parameter with no control on the tile counts too.
  - **No dashed line** while every assignment is off, before the engine has run, when no moved parameter has a live value, or when the line would be nowhere more than a tenth of a pixel from the solid one at 100% zoom. So LFO's Rate, which does not change the shape of a cycle, draws none, and neither does Sustain in AD mode. *Why a tenth:* the two lines are equally wide, so at any distance the dashed one's edge is outside the solid one's. A tenth of a pixel of it is too little to see. A larger limit would hide a difference that shows, and the line would blink as a value moved past it.
  - **When it moves.** With the live dots: once per drawn frame while the tile is on screen at a step where its controls draw. It is sampled on the control thread, and goes into the control buffer, so it rebuilds no tile, port, or cable. With reduced motion on it moves every 250 ms, also when something else refreshes the panel ([module faces, Reduced motion](module-faces.md#reduced-motion)). The values are held, not the line. So the line follows at once the knob of a parameter that nothing moves. A moved parameter's own knob shows in its dot and in the line with the next step.
  - **A module in a slot** shows it on the slot's tile too.
  - **A screen reader** hears nothing more from the preview: each knob already says that it is modulated.
- Knobs remain the default control for a single ranged parameter on built-in module tiles. A fader needs a specific task, such as comparing mixer levels or a user-arranged performance panel. The [fader](#fader) section does not change that default.

The [larger view](#larger-view), stored-curve editing ([Curve](#curve)), and [faders](#fader) are agreed in their own sections. Handles bound to parameters are deferred ([Open points](#open-points)).

## The baseline set

Widgets are grouped by the **kind of value** they show or edit, not by the module that first needs them (ADR-0024). Within a group, every widget shares its gestures, its keyboard model, and its way of showing modulation.

| Group | Widget | Binds to | Exists today | Proposed phase |
|---|---|---|---|---|
| One number | Knob | A parameter | Yes | M1 |
| | Fader | A parameter | Yes | M2 |
| | Number | A parameter | Yes | M2 |
| One choice | Toggle | A whole-number parameter, 0 to 1 | Yes | M1 |
| | Segmented control | A whole-number parameter | Yes | M1 |
| | Radio buttons | A whole-number parameter | Yes | M1 |
| | Select list | A whole-number parameter | Yes | M2 |
| Action | Button | A whole-number parameter, 0 to 1, and a mode parameter | Yes | M1 |
| Two numbers | XY pad | Two parameters | Yes | M2 |
| | Range | Two parameters on one axis: a low and a high | Yes | M2 |
| Module state | Light | A display value | Yes | M1 |
| | Readout | A display value | Yes | M2 |
| | Meter | An output, or a display value | Yes | M1, display value in M2 |
| Signals | Scope | An output | Yes | M1 |
| | XY scope | Two outputs | Yes | M2 ([#280](https://github.com/brylie/LoomDSP/issues/280)) |
| | Level history | An output | Yes | M2 |
| | Spectrum | An output | Yes | M2 |
| Shapes and data | Curve | Curve data, or a shape the module computes from its parameters | Read-only shape preview only | M3 |
| | Step grid | Pattern data. Drawn as rows, a ring, or keys | Rows drawn, on the test modules | M3 |
| | Waveform | Buffer data, with markers bound to parameters. Whole, or as the frames of a wavetable | No | M3 |
| Faces | Face | Parameters through its handles, display values, and the module's own pure functions ([Face](#face)) | Yes | M2.5 |
| Static | Label | Text written in the panel | On a sub-patch's panel | M3 |

[FR-PANEL-02](../product/requirements.md) lists this set, with these names, since ADR-0024 was accepted. Earlier names: "slider" is now the **fader**, "selector" the **select list**, and "graph" the **curve**. Each widget is still built only once its section here is Agreed.

*Why these and no more:* every widget above is used by at least three catalogue entries (see [Which modules use which widget](#which-modules-use-which-widget)), or by one entry that cannot work without it. Radio buttons and the segmented control are the exceptions: a saved panel can name them, and no catalogue entry uses them. A widget that only one module wants is a sign that the module needs a different control, not a new widget.

## Bindings

Today a widget binds to a parameter, a display value, or one output (panels.md, Bindings). The baseline adds four kinds of binding.

| Binding | Used by | New? | What it needs |
|---|---|---|---|
| One parameter | Knob, fader, number, toggle, segmented control, radio, select list, button | No | Choice names for whole-number parameters ([#160](https://github.com/brylie/LoomDSP/issues/160), [#99](https://github.com/brylie/LoomDSP/issues/99)), so the select list, the segmented control, and radio buttons can show words. |
| Two parameters | XY pad, range | Yes | Two names on one widget. The registry checks both. A range's two parameters must have the same range and mapping, because they share one track. |
| Parameter as a marker | Waveform (start, end, loop points). Later: handles on a curve. | Yes | A widget part bound to a parameter, drawn on a data view. |
| Parameter as a handle | Face (M2.5) | Yes | A handle on a face, with one axis or two, each bound to a parameter that also has a one-number widget on the same panel, its twin ([Face](#face)). |
| Display value | Light, readout, meter | No | A label, a unit, and a range for each display value ([#118](https://github.com/brylie/LoomDSP/issues/118)), so a readout can format it and a meter can scale it. |
| One output | Meter, scope, spectrum | No | Probes, as today. |
| Two outputs | XY scope | Yes | A **paired probe**: one telemetry stream that carries both outputs' samples from the same block. See [XY scope](#xy-scope). |
| Module data | Curve, step grid, waveform | Yes | Module data ([#50](https://github.com/brylie/LoomDSP/issues/50), OQ-17) in one of four shared **data kinds**: curve, pattern, buffer, and notes. See [Data kinds](#data-kinds). |
| Shape from parameters | Curve (read-only) | Yes | A pure function in the descriptor that turns parameter values into points. See [Curve](#curve). |

### Data kinds

Structured data that a module keeps beyond its parameters comes in four shared kinds. Each kind has exactly one editor widget (ADR-0024).

| Data kind | What it holds | Editor | Used by, for example |
|---|---|---|---|
| Curve | Up to 64 points with a bend per segment, and optional named markers | Curve | Segment envelope, curve reader, drawn transfer curve, drawn LFO shape |
| Pattern | Up to 8 lanes of up to 64 steps. Each lane holds gates, values, both, or [chords](module-data.md#chords). A slot can also give each step attributes: chance (0 to 1), repeat (1 to 4), and accent (on or off). | Step grid | Multi-lane sequencer, parameter sequencer, matrix, a set of pitch classes (a scale) |
| Buffer | Audio frames, mono or stereo, up to a maximum length the module declares. Up to 64 slice points. A module can set a frame length, so the buffer holds a table of frames. A slot can widen its module, so a stereo recording makes it stereo ([ADR-0070](../adr/0070-a-module-can-widen-by-its-audio.md)), and can have a Keep with patch switch ([module data](module-data.md#in-the-patch-file)). Both are not built yet ([#836](https://github.com/brylie/LoomDSP/issues/836)). It is loaded from a file in the inspector ([module data](module-data.md#loading-audio-into-a-slot)). | Waveform | Buffer, buffer reader, slice map, grain engine, audio cycle |
| Notes | A clip of up to 1,024 notes, each with a pitch, start, length, velocity, and chance ([module data](module-data.md#notes)). Its editor gets its own specification with the note cycle ([#52](https://github.com/brylie/LoomDSP/issues/52)). *Why a kind of its own:* a note has any pitch and any length, and a pattern has one cell for each step. | Note editor (not in the baseline, see below) | Note cycle |

- A module declares its data slots by name and kind, as it declares parameters. A widget binds to a slot by name. The registry refuses a curve widget on a pattern slot.
- The limits above are fixed capacities. *Why:* new data is built on the control thread and swapped into the engine whole (ADR-0001), so the audio thread never allocates. A fixed capacity also keeps every editor's layout predictable.
- **A buffer's length is not one number for every module.** A one-shot sample and a 10-minute recording need very different sizes, so the module declares its maximum, such as a length in seconds. A buffer that is only loaded takes the memory of what it holds (ADR-0060). One that a module records into is allocated at the maximum, on the control thread; the module writes into that space and stops at its end. Slice points are part of the buffer data, so a slice map's slices travel with its audio when the buffer is copied.
- **A wavetable is a buffer in frames.** A module that reads wavetables marks its slot as a wavetable, with a default frame length such as 2048 samples. The table then plays whole frames only, up to 256 of them, and the file's samples are kept whole. *Why not a fifth data kind:* a wavetable is audio. It loads, stores, and copies like any buffer. Only the way it is read differs, and that belongs to the module. A table's frame length is chosen per file, and how it is read without aliasing is in [wavetables](wavetables.md).
- *Why shared kinds:* the catalogue already says the segment envelope and the curve reader "use the shared curve data". If each module kept its own curve format, each would need its own editor, and users would learn a new gesture set per module. One kind also lets a user copy a curve from an envelope and paste it into a shaper.

## Shared rules

These rules hold for every widget. Each widget section below says only what differs.

1. **The same gesture means the same thing everywhere.** Each group has one set of gestures, and the groups follow the M1 widgets (panels.md, Interaction):

   | Gesture | One number (knob, fader, number), XY pad, range, and the parts of a data editor (see below) | One choice (toggle, segmented control, radio buttons, select list) | Display, and empty space in a display |
   |---|---|---|---|
   | Drag | Changes the value | Moves the tile | Moves the tile |
   | Shift-drag | 10 times finer | | |
   | Click | Selects the module | Acts: flips, picks, or opens the list | Selects the module |
   | Double-click | Resets to the default | Resets to the default | Opens the larger view, if the module has one. On a meter bound to an output, resets its clip light and peak hold ([panels](panels.md#meter-widget)) |
   | Mouse wheel | Zooms the canvas | Zooms the canvas, except over an open select list | Zooms the canvas |

   The button is its own case (panels.md, Interaction). Data editors (curve, step grid, waveform) follow the first column for drags, Shift, and double-click, but a click acts on the part under the pointer: it selects a curve point or segment, adds a point on empty curve space, or flips a gate cell. Each widget's section gives the details. *Why:* a part of a data editor is a small control of its own, and clicking it should do the obvious thing, as clicking a toggle does. *Why:* a gesture learned once must work on every widget, or users hesitate on stage. *Why a choice control does not change on a drag:* toggles and radio buttons already move the tile on a drag, and a value that changes during a drag meant to move the tile is heard at once.
2. **Drags are relative, never jumps.** Pressing a control does not move its value. Only movement does. There are two exceptions, both only while Alt is held, so Alt always means "the value follows the pointer": pressing an XY pad jumps the point to the pointer ([XY pad](#xy-pad)), and dragging across a value lane of a step grid draws the values ([Step grid](#step-grid)). *Why:* a value that jumps to the pointer is heard at once on stage. *Why one modifier for both:* a user who learns "Alt draws" on one widget knows it on the other.
3. **Modulation shows the same way for the same kind of value.**

   | Value | Range | Live value | When all assignments are off |
   |---|---|---|---|
   | One number (knob, fader, number) | Arc or bar beside the control | Dot on the arc or bar | Hollow ring, no range |
   | One choice (toggle, segmented control, radio, select list, button) | None. A filled dot beside the control. | None | Hollow ring |
   | Two numbers (XY pad) | A bar along each axis | A hollow point in the pad | Hollow ring at that axis's edge, no bar for it |
   | Two numbers on one axis (range) | A bar beside the track for each handle | A thin line at each handle's live value | Hollow ring at that handle, no bar for it |
   | Marker on a data view | A band along the marker's axis | A thin line | Hollow ring on the marker |
   | Data (curve points, steps, buffer) | Not modulated. Modulate the module's parameters instead. | | |

   *Why:* the rules for knobs, toggles, and radio buttons are Agreed in [modulation.md](modulation.md#seeing-assignments). Every new control reuses the rule of the closest existing one. On a two-number widget each parameter has its own mark, so one axis can show a bar while the other shows a ring. *Why:* the two assignments are separate, and one mark would hide which one is off. *Why data is not modulated:* a curve point or a step is not a parameter, so it has no cell for an assignment. A module that reads data has parameters, such as a curve reader's offset and scale, and those can be modulated.
4. **Composite widgets have an inside.** A widget with more than one editable part (range, curve, step grid, waveform) takes focus as one control. The XY pad has one point, so it has no inside. Enter goes inside. Inside, the arrow keys move between parts and stop at the ends without wrapping, Space or Enter grabs a part, the arrows then change it, and Enter or Escape lets it go and keeps the change. Escape again leaves the widget. Tab always leaves the widget and moves focus as usual, from any state. A grab counts as a drag in progress, so Escape lets go before it hides pinned lines. Leaving focus, deselecting the module, or hiding or removing the widget ends the inside and any grab. Arrow presses during a grab join one undo step within 500 ms, as on a knob. *Why Tab leaves:* a keyboard user must never be trapped in a control. *Why:* without an inside, Tab would have to visit every step of a 64-step pattern before reaching the next control. A grab step means the arrows never both move focus and change a value, so a keyboard user always knows which one they do.
5. **Text comes from the descriptor.** Captions are labels. Hover text is the label and description. Choice names come from the parameter, display units from the display value, data slot labels from the slot. A screen reader gets the widget's label, its kind, and its value as text (NFR-UX-02). *Why:* the same rule as ADR-0016. Text written in the descriptor reaches the tile, the inspector, hover text, and screen readers alike.
6. **Displays never change the sound.** Reading display values, probes, or data never changes output (AGENTS.md rule 3). Editors change the sound only through parameters and module data, and every edit is one undo step per gesture.
7. **Draw only what changes, only when seen.** Live widgets (lights, readouts, meters, scopes, playheads) get data only while on screen at a zoom where they are drawn, and wake the UI only when what they draw changes. Data views (curve, step grid, waveform) build their GPU data when the data changes, never per frame (ADR-0010, panels.md, Redraw).
8. **Colour is never the only signal.** States that colour shows (on and off, modulated, playing step, clipping) also differ by shape, fill, or position (NFR-UX-03). *Why:* colour vision deficiency is common, and stage light changes colours.
9. **Every widget follows the three level-of-detail steps** ([visual system](visual-system.md#level-of-detail); [#945](https://github.com/brylie/LoomDSP/issues/945)). At the Full and Reduced steps a widget draws in full, with its text, because port labels are still readable there; a face draws its full picture at Full and only its main mark at Reduced. At the header-and-jacks step no widget is drawn. So no widget needs a shape of its own for a zoom between the steps. A display widget whose picture moves (a scope, a meter) simplifies at the Reduced step (a scope becomes its level). A widget on the focused tile draws at Full at every step. *Why:* where labels can be read, a control with its text costs little more than its shape, and where they cannot, a player reads which modules there are and how they connect, not their values.
10. **One-number widgets take typed values.** See [Typing a value](#typing-a-value).
11. **Data editors open a larger view.** See [Larger view](#larger-view).

### Typing a value

**Status:** Implemented. **Settled:** every one-number widget (knob, fader, number) takes a typed value when it has keyboard focus. *Why:* an exact value, such as a tempo of 128 or a cutoff of 440 Hz, is faster to type than to drag.

- **Start:** with the widget focused, typing a digit, a minus sign, or a decimal point (or a comma, read as one) opens a small text field over the widget, holding that character. Enter on a focused one-number widget opens the field holding the current value, selected. Clicking does not open it. *Why:* double-click already resets, and a drag must stay a drag. Keyboard focus comes from Tab or from clicking the widget.
- **What it accepts:** a number in the parameter's display unit, optionally followed by that unit, in any case and with or without a space ("440", "440 Hz", "440hz", "-6 dB"). A `k` after the number multiplies by 1000 ("2k" and "2 kHz" for 2000 Hz). A comma is read as a decimal point. *Why:* players type what the label shows, in their own locale's habit.
- **Commit:** Enter commits. The value is rounded for a whole-number parameter and clamped to the parameter's range. If it is outside the selected [control range](control-ranges.md), the smallest range that holds it is selected, as when a patch loads. One commit is one undo step.
- **Cancel:** Escape closes the field and changes nothing. So does moving focus away.
- **Bad text:** text that is not a number in that unit gives the field an outline in the warning style with a short reason on a line below it, or above it at the canvas's bottom edge ("Type a number"). The reason names no unit: a descriptor holds only its short form, such as "st", which many players do not read as a word, and the field shows the unit beside the value. Enter then does nothing, and the text stays to be corrected. *Why:* a typo must never become a value.
- **MIDI learn and modulation** are unchanged. A typed value sets the base value, as a drag does.
- **The field:** the canvas draws it at a fixed screen size. It has a caret, with Left, Right, Backspace, and Delete. There is no paste. While it is open it takes every key except the panic shortcut. The caret does not blink, because a blink would wake the UI (rule 7).
- **Long text:** Scroll the text within the field to keep the caret visible.
- **Moving focus away:** Tab, a press outside, a pan, a zoom, the window losing focus, or the widget being removed or hidden closes the field with no change. Tab then moves focus as usual.
- **Unchanged text:** Enter closes the field with no edit and no undo step. *Why:* the text shown is rounded, so committing it would change the value.
- **MIDI learn:** no field opens. Digits do nothing, and Enter arms the control.
- **Inspector:** a one-number parameter has an always-visible field beside its slider, with the same rules. In learn mode it is plain text, so a click arms the row. Text that is not a number gets the warning outline, with the reason in hover text.
- **Inspector focus:** a field selects its text when it gets focus, and again after a commit, so a typed number replaces the value, as Enter on a canvas control does. Moving focus away commits the draft, as Enter does: Tab or Shift+Tab, a press elsewhere, another field, or a selection change. An overlay or a question that opens and takes the focus is not leaving: the field keeps its draft, and gets the focus back when it closes (ui-layer.md, section 6, rule 4), so nothing changes the patch under it. Text that is not a value keeps the last good value, and the status line says why. Escape drops the draft. The MIDI mapping's Low and High fields are one pair: Tab between them keeps the draft, and leaving the pair commits both, the same way (Brylie's decision, 2026-11-25). *Why:* without the selection, typing 440 on "1000 Hz" gives "1000 Hz440"; and a value typed then left with Tab is meant, as a form's field is.
- **Saving with a draft:** Save, Save As, and the unsaved-changes question's Save commit an inspector field's draft first, as Enter does. The question taking the focus, and a press on a Save or Save As button, do not leave the field (the focus rule above), so the draft is still there when the save commits it. Cancel gives the field the focus back with its draft; every other move of the focus is unchanged. Text that is not a value stops the save: the focus goes to the field, which keeps its text and its reason ([files](files.md#asking-before-losing-work), Text still being typed; Brylie, 2026-11-25). *Why:* a notice would close with the window on Quit, and the typed value would be lost unseen.
- **Keys in a text field:** while a text field in the app has focus, the canvas takes no key press, Tab included. In the inspector, every part is a Tab stop, except patch info's tags, which are one stop as a toolbar ([UI layer](ui-layer.md), section 6, rule 3, Patch info's stops), and Tab from a field moves to the next stop in the column, the WAI-ARIA default, as in patch info ([UI layer](ui-layer.md), section 6, rule 3; Brylie's decision, 2026-11-25). Escape gives the keys back to the canvas. In a view with several text fields of its own, Tab moves between them, and the canvas does not take it ([panels](panels.md#keyboard-without-a-mouse)). The panic shortcut and the app's own Command shortcuts still work. Command+V, Command+A, and Command+0 do not reach the canvas, because a field uses the first two and they would otherwise also act on the patch. A press on the canvas ends the field's focus, so the pointer needs no such rule. *Why:* an arrow that moves the caret must not also move a tile, and Backspace must not delete the module.
- **During a drag:** no field opens. *Why:* the drag's next move would overwrite the typed value, and the commit would join the drag's undo step.
- **A step grid's cell:** a value or both cell takes a typed value through its menu's Set value… ([step grid](#step-grid), Context menu).

### Larger view

**Settled:** curve, step grid, and waveform open a larger editor over the canvas.

- A small corner mark (a shape, not only a colour, rule 8) on the widget opens it. On a waveform, double-clicking the outline opens it too, because the outline is a display (rule 1). A curve and a step grid have no display area, so they use the corner mark only. With the widget focused, **Ctrl+Enter** (Cmd+Enter) opens it.
- The view has a fixed screen size (at least 640 × 360 pixels, and up to 80% of the window), whatever the canvas zoom. It edits the same data with the same gestures, keyboard, and undo as the widget. The widget on the tile follows every edit at once.
- Escape, the close mark, or a click outside the view closes it. Audio keeps playing.
- *Why an overlay and not only a bigger tile:* a bigger tile pushes the patch around, and a fixed screen size is readable at any zoom.

## One number

### Knob

Implemented ([panels.md](panels.md#module-panels-on-tiles-m1)). Listed here as the reference for the other number controls.

### Fader

A vertical fader on a built-in panel can be wider than its own 2 units ([a given size](panels.md#a-given-size)), so its value has room and it stands over a toggle of 3: the Mixer's four strips.

**Status:** Implemented on the test modules. Typed values are in [Typing a value](#typing-a-value).

A straight track with a handle, vertical or horizontal. Same binding, mapping, and gestures as a knob.

- **Binds to:** any parameter. The author or panel editor picks the direction.
- **Drag:** relative, like a knob (rule 2). Movement along the track changes the value; the full range is the track length on screen, and at least 200 screen pixels, like a knob. *Why the minimum:* a short fader zoomed out would otherwise be too coarse.
- **Modulation:** a bar beside the track in the modulation colour, from the lowest to the highest reachable value. The live value is a dot on that bar. Dragging the bar changes the depth of one assignment, as dragging a knob's arc does ([modulation.md, Arc drag](modulation.md#arc-drag)).
- **Keyboard:** as a knob.
- **Reduced step:** drawn in full, with its text (rule 9).
- **Size (starting size):** 2 × 6 grid units vertical, 6 × 2 horizontal.
- *Why a fader as well as a knob:* a row of faders shows several levels at a glance, as on a mixing desk, and a long throw gives finer control on a front panel.

### Number

**Status:** Implemented on the test modules. Typed values are in [Typing a value](#typing-a-value).

A value shown as text, such as "120.0 BPM" or "7". For parameters where the exact number matters more than a position.

- **Binds to:** any parameter. Most useful for whole numbers with many values, such as a division, a step count, or a seed, and for tempo.
- **Drag:** vertical, relative, through the parameter's mapping, like a knob. Whole-number parameters step by one: each value takes `max(4, 200 / steps)` pixels, and 10 times that with Shift. *Why:* a small range then feels like a knob, and a large range, such as a seed, never skips a value.
- **Modulation:** a dot, as on a toggle. The text shows the base value. *Why not the live value:* text that changes every frame cannot be read. The inspector and a readout can show it.
- **Keyboard:** as a knob, and takes typed values ([Typing a value](#typing-a-value)). A parameter whose useful step is a whole unit can declare its own arrow step, with Shift 10 times finer: Transport's Tempo moves 1 BPM, or 0.1 BPM with Shift. Arrows and drags then land exactly on tenths of that step. A typed value is kept as typed, and the next arrow or drag brings it back to a tenth. The registry refuses a step on a parameter with control ranges. *Why:* on 20 to 300 BPM, 1% of the range is 2.8 BPM, so an arrow could never land on a chosen tempo. Exact tenths keep rounding errors out of the value and the saved patch. A step is a size in the parameter's units, while a position is a share of the selected control range, so the two do not combine.
- **Reduced step:** drawn in full, with its text (rule 9).
- **Size (starting size):** 5 × 2. The caption is above the box. *Why not 3 × 2:* "120.0 BPM" needs 5 units to show whole.

## One choice

Toggle, segmented control, radio buttons, and select list are Implemented. All four bind to a whole-number parameter, and the last three are ways to show the same named choices.

### Choice names

A whole-number parameter can name its values, such as "6 dB", "12 dB", "18 dB", "24 dB" for a filter slope. Segmented controls, radio buttons, and select lists show these names. A parameter without names shows its number and unit, such as "4 voices". Choice names live in the `ParamSpec`, so the inspector shows them too ([#160](https://github.com/brylie/LoomDSP/issues/160)). `WidgetKind::Radio` carries no labels of its own: the radio widget reads them from the parameter. *Why:* two places for the same names can disagree, and a panel that switches one choice widget for another must show the same words. This is the "stepped" mapping of FR-PANEL-04 ([#99](https://github.com/brylie/LoomDSP/issues/99)).

### Select list

**Status:** Implemented. It is the default for a named choice that is not off and on, such as LFO Shape. The closed selector sits in the choices row, under the module's result view when it has one, or at the left end of the row of controls it changes. The list opens at a readable screen size above or below the box, stays inside the canvas or the Panel pane, and marks the current choice. Click, keyboard, drag, reset, modulation, and MIDI learn follow the rules below. Lists longer than 12 choices scroll, and in any open list, typing a character jumps to the next choice that starts with it (type-ahead).

The current choice is shown as text. Clicking it shows the other choices in a list.

- **Binds to:** a whole-number parameter with up to 128 values. Its choice names, or its numbers with the unit. The registry refuses more. *Why:* a longer range is faster to reach on a [number](#number).
- **Closed:** a box with the current choice and a small down-pointing mark at the right end, which says "there is a list here" without colour.
- **Click:** opens the list. The list shows every choice, the current one marked by a tick and a filled row. It opens below the box, or above when there is no room below, and always inside the canvas, or in the [Panel pane](panels.md#the-panel-pane) inside the part beside its scrollbars. Clicking a choice picks it and closes the list: one undo step. Clicking outside the list, pressing Escape, panning, or zooming closes it without a change, and so does scrolling the pane.
- **List size:** fixed screen size with 12 px text, whatever the zoom. Up to 12 rows show at once, and fewer on a canvas too short for them. A longer list scrolls inside that size, with the mouse wheel or the keyboard, and a bar at its right edge shows how much is out of view. *Why fixed size:* the list is for reading and picking, so it must be readable at every step.
- **Wheel:** over an open list it scrolls the list, and a list too short to scroll stays open. Elsewhere it closes the list, as rule 1 says for the canvas.
- **Type-ahead:** in an open list, typing a character jumps to the next choice that starts with it, ignoring case and wrapping round. Any character counts, so "1/16" can be found. A key that matches nothing is used up. *Why:* a letter must not reach the canvas behind the list, where `a` opens the module browser.
- **Drag on the closed box:** moves the tile, as on toggles and radio buttons (rule 1). *Why not step through the choices:* a select list is a choice control, and choice controls do not change on a drag. A performer sweeps through choices with a MIDI controller or the arrow keys instead.
- **Double-click:** resets to the default.
- **Modulation:** a dot, as on radio buttons. The box shows the base choice.
- **Keyboard:** focused, Down and Right step to the next choice at once, and Up and Left to the one before, stopping at the ends: a performer changes a choice with one key. Space or Enter opens the list, unlike toggles. The closed list steps in the order the open list shows, whether the choices are names or numbers. *Why not Up for the next, as on a knob or a number:* a list is read from top to bottom, and the open list moves down with Down. In the list, Up and Down move the highlight, Enter or Space picks, and Escape closes without a change. In the list, Home, End, Page Up, Page Down, and Alt with Up work as in the inspector's list, and Tab picks the highlighted choice, closes the list, and moves on, or back with Shift. The focus stays on the control while the list is open and after it closes. A closed list keeps the canvas's own keys: Home frames the patch, and on a growable tile Alt with an arrow resizes the tile and opens no list. *Why these differ from the [WAI-ARIA select-only combobox pattern](https://www.w3.org/WAI/ARIA/apg/patterns/combobox/):* on a closed list the pattern gives those keys, and Up and Down, to opening it; here they already have a canvas meaning, and Space and Enter open it.
- **Screen reader:** a combo box that opens and closes its list, with the options inside ([ui-layer](ui-layer.md), section 7, rule 15). An inert list opens for nobody, and its description says why.
- **MIDI learn mode:** a press, Space or Enter, or a screen reader's Expand on the control arms it and opens no list.
- **MIDI learn:** a controller sweeps through the choices, as on radio buttons.
- **Reduced step:** drawn in full, with its text (rule 9).
- **Size:** 6 × 2, or wider where the panel says so. The caption is above the box. The box is tall enough for its text: no letter touches the box's edge, letters that reach below the line included, at 100% and at 200% (test). The focus ring stays inside the control's cell, over the outer part of the box's edge, and covers no letter (test). *Why inside:* a ring with its 2 px gap would need a taller cell, and on an element that touches its neighbours the ring goes inside the bounds ([ui-layer](ui-layer.md), section 6, rule 15).

Wheel scrolling keeps the highlighted row visible. When it would leave the list's visible rows, the highlight moves to the nearest visible row, so Enter always picks a visible option.

### App list

**Status:** Implemented. The attribute picker of a [step grid](#step-grid) is its first user.

An app list is a select list whose choices and current choice come from the app, not from a parameter. It looks and works like a select list, with its hover text, its screen reader node, its keys, and its open list, with these differences:

- **A pick:** the canvas reports it as an event, and the app decides what it changes. The attribute picker changes view state, which is not saved and not undone. Another app list may make an edit, which is then one undo step.
- **Double-click:** resets it to the choice the app names.
- **No modulation and no MIDI learn.** A cable or an assignment dropped on it does nothing. In MIDI learn mode it picks as usual and arms nothing. *Why:* it binds no parameter, so there is nothing to modulate or to map.
- *Why one carrier:* every list the app fills goes through the same places as a select list, so a new one needs no new branch in them.

### Segmented control

**Status:** Implemented ([#453](https://github.com/brylie/LoomDSP/issues/453)).

A row of joined buttons, one per choice name. The chosen one is filled in the value colour; the others are outlined. All choices are visible, and one click picks any of them.

- **Binds to:** a whole-number parameter with 2 to 5 choice names. The registry refuses one without names, or with more than 5. Five needs a wider row; the usual compact panel uses at most four.
- **Size:** `width` × 2 grid units, declared on the widget, as for a shape preview. The caption sits in the top row and the segments in the bottom row. Segments share the width equally. The author picks a width that fits the longest name; the cut-label test catches one that does not.
- **Click:** on a segment picks it: one undo step. **Drag:** moves the tile, as on radio buttons (rule 1). **Double-click:** resets to the default.
- **Keyboard:** focused, Space or Enter picks the next choice, wrapping round; Up and Right step up, Down and Left step down, as with every whole-number control.
- **Modulation:** a dot, as on radio buttons. The filled segment shows the base choice.
- **MIDI learn:** a controller sweeps through the choices.
- **Reduced step:** drawn in full, with its text (rule 9).
- *Why a new widget, not radio buttons in a row:* a segment is a button the size of its name, which is easier to hit than a small dot, and the filled segment reads as the current choice from across a room.

### Which choice widget?

They bind to the same parameter, so the author or the panel editor can switch one for the other. A [default panel](panels.md#default-panels) applies these rules when the module gives no hint.

- **Select list** for every named choice that is not off and on, up to 128 names. *Why:* see [Panel layout](panels.md#panel-layout), principle 6.
- **Toggle** for exactly two states that read as off and on. Two named states that are not off and on, such as "Linear" and "Equal power", are a select list.
- **Segmented control** and **radio buttons** are widgets a saved panel can name, and **Show as** offers them on a sub-patch's panel. No built-in module uses them.

## Action

### Button

Implemented ([panels.md](panels.md#interaction-68), [clock.md](clock.md#button-details)). No change.

## Two numbers

### XY pad

**Status:** Implemented on the test modules.

A square area with a point. The point's horizontal position is one parameter, its vertical position another.

- **Binds to:** two parameters, `x` and `y`. They may have different mappings. The registry refuses a pad whose two names are the same, a pad whose two parameters are not `shown_when` the same choices, and a whole-number parameter. *Why:* half a pad cannot be hidden. Arrows move by a share of the pad, which would skip whole numbers or never reach the next one, so whole numbers wait until a module needs them. The pad's caption is written on the widget, because neither parameter's label names the pair.
- **Drag:** moves the point by the pointer's movement, relative, like a knob in both directions at once. With Alt held, pressing jumps the point to the pointer. *Why relative by default:* rule 2. *Why a jump at all:* a pad played like a touch surface wants to jump; the modifier keeps it a choice, not an accident.
- **Shift-drag:** 10 times finer. **Double-click:** resets both parameters to their defaults.
- **Modulation:** a bar along the bottom edge for `x` and along the left edge for `y`, each like a fader's bar. Dragging a bar changes the depth of one assignment, as on a fader. The live value is a hollow point inside the pad.
- **Dropping a cable:** the drop goes to the nearest edge, bottom for `x` and left for `y`. That edge is highlighted during the drag, so the player can see which parameter will get it.
- **Keyboard:** one point, so no inside (rule 4) is needed. Left and Right change `x`, Up and Down change `y`, in 1% steps, 0.1% with Shift. Enter does nothing, and Space does what it does on a knob. There is no typed value: each parameter's inspector row has its own field.
- **MIDI learn and hover text:** per axis. Each edge of the pad has the hover text of its parameter, which names a mapped controller. Learn for each axis is set in the inspector. In learn mode a click, Space, or Enter on the pad arms nothing, and the status line says to use the inspector. *Why:* one press cannot say which axis the player means, and arming only `x` would be a silent surprise.
- **Reduced step:** drawn in full, with its text (rule 9).
- **Size (starting size):** 6 × 6, resizable once tiles are ([#61](https://github.com/brylie/LoomDSP/issues/61)).

### Range

**Status:** Implemented, on Random and Clamp.

A track with two handles, for a low and a high value on the same scale. The band between the handles is filled.

- **Binds to:** two parameters, `low` and `high`, with the same range, mapping, offered [control ranges](control-ranges.md#ranges-on-a-range-widget), default control range, and `shown_when`. The registry refuses a range whose two parameters differ in any of these, and a whole-number parameter, as on the XY pad. *Why:* both handles sit on one track, so one position must mean one value for both. The range's caption is written on the widget, because neither parameter's label names the pair.
- **Drag a handle:** moves it, relative, like a fader. A handle stops at the other handle and cannot pass it. It takes the other handle's exact value there ([UI layer](ui-layer.md), section 7, rules 5 and 16). *Why stop and not push:* pushing would change a value the user is not touching.
- **Handles that overlap:** when a press could take either handle, the first movement decides. It takes the handle on that side of the other: toward the low end of the track, the one drawn lower, and toward the high end, the one drawn higher. *Why:* otherwise a press at the top of the track could take the handle that cannot move up, and the pair would look stuck.
- **Drag the band:** moves both handles together and keeps the width. It stops when either handle reaches the end of the track.
- **Drag on the track outside the band:** moves the tile, as on empty space in a curve. *Why:* a press there must never jump a handle to the pointer (rule 2).
- **Shift-drag:** 10 times finer. **Double-click:** on a handle, resets that parameter. On the band, or where the handles overlap, resets both, as one undo step. On the track outside the band, it only selects the module.
- **Low above high:** modulation, a MIDI controller, or a typed value can put `low` above `high`. The widget draws each handle where its value is, and the module reads the lower value as the low end. A drag moves a crossed handle freely away from the other, and stops on reaching it. It never jumps. *Why:* a module must never fail or go silent because of a modulation setting.
- **Modulation:** each handle has its own bar and a thin line at its live value (rule 3). `low`'s bar is on one side of the track and `high`'s on the other, so they never overlap. Dragging a bar changes the depth of one assignment, as on a fader.
- **Dropping a cable:** the drop goes to the nearest handle, which is highlighted during the drag.
- **Keyboard (rule 4):** Enter goes inside, on the low handle. Left and Right (Up and Down on a vertical range) pick the low handle, the band, or the high handle. Space or Enter grabs. The arrows then move it in 1% steps, or 0.1% with Shift. A handle stops at the other handle, and the band stops at the ends, as with the pointer. Enter or Escape lets go. When focused but not inside, Space does what it does on a knob. There is no typed value: each parameter's inspector row has its own field.
- **Screen reader:** the label and both values in the parameter's units, such as "Range, 0.20 to 0.70".
- **MIDI learn and hover text:** per handle, as on the XY pad. In learn mode a click, Space, or Enter on the range arms nothing, and the status line says to use the inspector.
- **Reduced step:** drawn in full, with its text (rule 9).
- **Size (starting size):** 6 × 2 horizontal, or 2 × 6 vertical.
- *Why one widget and not two knobs:* the band shows the span at a glance, and a drag can never cross the two ends.

## Module state

### Light

Implemented. Lights for one-sample triggers are [#114](https://github.com/brylie/LoomDSP/issues/114).

### Readout

**Status:** Implemented on the test modules.

A display value shown as text: a count, a current step, a detected pitch, a position in bars and beats.

- **Binds to:** a display value of the Level kind. Its format comes from the display value's range: a plain number with a set number of decimals and the unit, a note name with cents, such as "A4 +12¢", or choice names (for example, which input a selector passes). A value that is not finite reads "--". The registry refuses a Trigger display value. *Why:* reading a trigger takes it, and the watcher is its only reader ([Lights for one-sample triggers](panels.md#lights-for-one-sample-triggers)).
- **Its own text:** a module may form the text itself, from its display values and its parameters, with a text function on the widget (`Widget::readout_text`), as a shape preview has its sampler. The Delay writes "1/8 dotted, 375 ms" this way ([delay effect, Panel](delay-effect.md#panel)). The readout still binds one display value. The text reads every level display value of the module from one reading of the light thread's, the same reading a spoken line from the module's panel uses, so the two always agree, and a new reading or a parameter change refreshes it. A trigger reads 0, because reading one takes it. On a sub-patch's surface the readout keeps the module's text. *Why:* some text joins several values, and only the module knows how. Values read at different moments could join into a text that was never true, and a text read straight from the engine would change with no new reading, so a screen reader's copy of it would go stale.
- **Update rate:** at most 10 times a second, and only when the shown text changes, even while a light on the same screen fades at 30 Hz. *Why:* text that changes faster cannot be read, and each change lays out text again.
- **Pointer:** a display. Pressing or dragging selects or moves the tile.
- **Screen reader:** reads the text, but does not announce each change. *Why:* a value read out 10 times a second would drown everything else.
- **Reduced step:** the text, drawn in full (rule 9).
- **Size (starting size):** 3 × 2, or 6 × 2 for longer text. A readout with its own text may be 12 × 2. *Why:* its text joins several values, such as the Delay's "1/32 triplet, held at 16 ms", which does not fit 6 units.

### Meter on a display value

**Status:** Implemented.

The meter exists for outputs. The baseline also lets it bind to a display value, scaled by the display value's range. *Why:* gain reduction in a dynamics module, or an envelope follower's level, is module state, not an output level in decibels. One meter shape keeps "how much" looking the same everywhere.

A display value whose range runs below and above zero draws from zero, so a tuner's cents or a slope detector's direction read left or right of it. *Why:* the display value's range already says where zero is. The meter follows that, so no new widget is needed.

## Signals

### Scope

Specified in [panels.md](panels.md#scope-module), built in [#60](https://github.com/brylie/LoomDSP/issues/60) and [#62](https://github.com/brylie/LoomDSP/issues/62).

### XY scope

**Status:** Implemented ([#280](https://github.com/brylie/LoomDSP/issues/280)). Code: `crates/loom-app/src/xy.rs`, `WidgetKind::XyScope`.

One signal against another: the first moves the trace left and right, the second up and down. A circle means two sines a quarter cycle apart. A line means the two signals are the same. A stereo signal shows how wide it is.

- **Module: `loom.display.xy`**, category Display, the XY mode of the Probe (MT-VIEW-01). It is its own module because its widget, ports, and parameters differ from the scope's ([merge rule](../adr/0017-primitives-traits-and-abstractions.md)).

| | |
|---|---|
| Inputs | `x`, `y` (default 0). Each runs per channel |
| Outputs | `x_out`, `y_out`, each passing its input through bit for bit |
| Parameters | `range`: a choice, 0 to 2 for ±0.1, ±1, ±10 (default 1). `time`: 0.001 to 0.1 s, logarithmic, default 0.02. `rotate`: toggle, default 0 |
| Panel | 6 × 11: the XY scope widget on top, then a select list for `range`, then a knob for `time` and a toggle for `rotate` |

- The app probes the pair `(x_out, y_out)` with a [paired probe](telemetry.md#paired-probes). An unconnected input reads 0 and draws a dot or a line along an axis.
- **`time`** is how much history the trace shows. The trace draws at most 2048 points. When `time` holds more frames than that, the app keeps every Nth pair, with `N` the frame count divided by 2048, rounded up (at 48 kHz, 0.1 s is 4800 frames, so `N` is 3). *Why:* the knob then changes the length of the trace over its whole range, and the point count never exceeds 2048. Older points fade, so the newest part is brightest.
- **`rotate`** (mid and side view) turns the trace by 45 degrees, with `(y − x) / √2` across and `(x + y) / √2` up. A mono signal (`x` equal to `y`) is then a vertical line, and a signal only on `x` leans up and to the left. Rotation happens before clamping, so a full-scale mono sine reaches 1.41 and clamps at the top and bottom edges in this view. The audio is untouched.
- **Stereo cables.** With cables in both `x` and `y`, each port reads the mean of its sides, as a scope does ([stereo](stereo.md), rule 22). A stereo cable in `x` with no cable in `y` draws its left side across and its right side up. *Why:* otherwise that case is a flat line, and a stereo signal should show how wide it is with one cable.
- **Binds to:** two outputs of its module, `x_out` and `y_out`. The module is the Probe (MT-VIEW-01) in XY mode: two inputs, each passed through to an output, as the level meter does.
- **Data: a paired probe.** One telemetry probe carries both outputs' samples from the same block, interleaved, in one chunk. *Why not two scope probes:* each queue drops chunks on its own when full, so two probes can pair a sample of `x` with a sample of `y` from another block. The trace would then show shapes that are not in the signal.
- **Drawing:** a line through the last points, as many as fill the module's time window. Older points fade, so the newest part of the trace is brightest. A faint cross marks 0 on both axes.
- **Range:** from -1 to 1 on both axes by default. The module offers other ranges, as the [control ranges](control-ranges.md) do for parameters, for example -0.1 to 0.1 for small control signals and -10 to 10 for large ones. Points outside the range are clamped to the edge, never wrapped.
- **Mid and side view:** a module parameter turns the trace by 45 degrees, so a mono signal is a vertical line and a wide stereo signal spreads sideways. *Why a parameter and not a widget setting:* it is part of what the module shows, saved with the patch, and it can sit on a front panel.
- **Pointer:** a display. Pressing or dragging selects or moves the tile. Double-click opens the larger view when there is one (panels.md, Interaction on the canvas).
- **Keyboard:** not focusable. Its module's controls are.
- **Values that are not finite:** a pair with a NaN is dropped, because it has no place on either axis. Infinity clamps to the edge.
- **Invalid window:** an all-NaN window uses the same cross and “Not a number” description as the [scope trace](panels.md#drawing-the-scope-trace).

- **Screen reader:** the label, and "XY scope of" the two input labels.
- **Redraw:** every frame while on screen and the signal moves. A still or silent signal draws no frames.
- **Reduced step:** the frame and a single point at the latest position.
- **Reduced motion:** a still snapshot of the trace, refreshed at most once a second and labelled "1 s ago" in a row under it ([module faces, Reduced motion](module-faces.md#reduced-motion)).
- **Size:** 6 × 6 grid units, resizable with the tile ([panels](panels.md#resizable-tiles)). The frame, the cross, and the trace stay in the largest centred square of the widget. *Why:* both axes then have the same scale, so a circle stays a circle and `rotate` looks like 45 degrees. A stretched frame would draw a circle as an ellipse, which reads as a different phase.
- **Explainer:** `docs/learn/reading-an-xy-scope.md` (phase, stereo width, and why a circle means a quarter cycle), written with the widget and linked from this section and the module's help.
- **Acceptance criteria**, following the checklist in [Acceptance criteria](#acceptance-criteria): the registry refuses an XY scope bound to anything but two outputs of its own module; a sine on `x` and a quarter-cycle-later sine on `y` draw a circle (geometry test on the point list); the frame stays square on a grown tile; equal signals draw a diagonal and, with `rotate`, a vertical line; points outside `range` clamp to the edge and never wrap; two samples in a trace always come from the same block (paired-probe test); the widget is in `App::ui_snapshot`; the Reduced step draws the frame and one point; a silent or still signal draws no frames; the widget is on a test module from [#208](https://github.com/brylie/LoomDSP/issues/208).

### Level history

**Status:** Implemented. Code: `crates/loom-app/src/history.rs`, `WidgetKind::LevelHistory`.

How loud a signal has been over the last seconds ([#97](https://github.com/brylie/LoomDSP/issues/97)).

- **Binds to:** an output, through the same meter probe as the [meter](panels.md#meter-widget).
- **Drawing:** the RMS level from −60 to 0 dB over a time window, newest at the right, as a filled shape; the peak as a lighter line above it. Colour is not the only signal: peak and RMS differ in fill (rule 8).
- **Levels:** each column holds the true RMS and peak of its frames, with none of the meter's one-second fall. A tone that stops scrolls away, so the history reaches the floor after one full window. A stereo output uses the higher side in each column.
- **Data:** the telemetry thread keeps the history, one column per 1/100 of the window, and places each reading by its frame stamp. A column with no reading shows the floor. A reading that is not finite is skipped. The thread wakes the UI when a column it would draw moves more than half a physical pixel. This avoids frames caused by rounding noise on a steady tone. A silent history draws no frames (rule 7). [Redraw rules](panels.md#drawing-the-scope-trace)
- **Pointer:** a display (rule 1). **Reduced step:** the RMS shape only. **Reduced motion:** a still snapshot, refreshed at most once a second and labelled "1 s ago" in a row under it ([module faces, Reduced motion](module-faces.md#reduced-motion)). **Starting size:** 9 × 6, growable, so it matches the meter's height beside it.
- **Used by** the Level Meter (below).

**Level Meter options** (settled; the module is in [panels](panels.md#level-meter-module)): `view`: 0 Meter (default), 1 Meter and history. `window`: 0 1 s, 1 5 s (default), 2 30 s. Both are choices, kept in the inspector. With history, the panel is 12 × 6, with the level history beside the meter. With Meter, the history's columns close up and the panel is 3 × 6 again. The tile widens in place, as one undo step with the parameter edit. It never moves a neighbour, so it can overlap one until the user moves it. A size the user saved is kept, so going back to Meter restores it. *Why an option and not a new module:* it is the same probe and the same job; the merge rule of ADR-0017 makes it one type with a setting.

### Spectrum

**Status:** Implemented. Code: `crates/loom-app/src/spectrum.rs`, `WidgetKind::Spectrum`.

The frequency content of a signal ([#109](https://github.com/brylie/LoomDSP/issues/109)). The module is in [M2 modules](p2-modules.md#spectrum-mt-view-03).

- **Binds to:** an output, through a scope probe ([telemetry](telemetry.md)). The FFT runs on the app's telemetry thread, never the audio thread.
- **Analysis:** 4096 points, Hann window, half overlap (about 12 Hz per bin at 48 kHz). The FFT comes from the `rustfft` crate (MIT or Apache-2.0), used in `loom-app` only, so the engine crates stay portable (AGENTS.md rule 6). A sample that is not finite counts as 0, so it cannot spoil a whole analysis. Nothing draws before the first 4096 samples. See [Reading a spectrum](../learn/reading-a-spectrum.md).
- **Level:** a full-scale sine reads 0 dB, with the window's loss made up.
- **Stereo:** a stereo output shows the mean of its two sides, as a scope does ([stereo](stereo.md), rule 22). A full-scale sine on one side only reads -6 dB, and sides in opposite phase cancel, so they read nothing. *Why:* it needs no change on the audio thread, and one line is easier to read. A stereo mode that shows both sides may come later ([Open points](#open-points)).
- **Columns:** 256, fixed on the telemetry thread, whatever the tile's width, so a resize needs no new analysis. A column takes the highest bin inside it. A low column can be narrower than a bin, and holds none. It is interpolated in dB between its two neighbouring bins, so the line stays continuous. The line stops at half the sample rate.
- **Drawing:** one line, log frequency from 20 Hz to 20 kHz across, −90 to 0 dB up. Bins are reduced to one value per drawn column (the highest), so low and high frequencies read alike. After a peak, the line falls at 20 dB per second. *Why:* a raw spectrum flickers too fast to read.
- **Tilt:** Flat, or +4.5 dB per octave around 1 kHz, so a full mix reads closer to level across the range. It changes only the drawing.
- **Reduced motion:** a still snapshot, refreshed at most once a second and labelled "1 s ago" in a row under it ([module faces, Reduced motion](module-faces.md#reduced-motion)).
- **Hold:** an optional peak line that stays for 2 s, then falls at 20 dB per second.
- **Data and redraw:** the thread wakes the UI when a column it would draw moves more than half a physical pixel, so a steady tone stops waking the UI once its line settles. A silent spectrum draws no frames (rule 7). [Redraw rules](panels.md#drawing-the-scope-trace)
- **Pointer:** a display. **Full step:** a faint grid at 100 Hz, 1 kHz, and 10 kHz. **Reduced step:** the line only, no grid. **Starting size:** 9 × 5, growable.

## Shapes and data

### Curve

One widget draws and edits every curve: envelope shapes, transfer curves, drawn LFO shapes, and curves over bars.

**Binds to one of two sources:**

- **Curve data** (editable): a module data slot of the curve kind.
- **A shape from parameters** (read-only): the module's descriptor has a pure function that turns parameter values into curve points, such as an ADSR's shape from its four times and sustain level, or a shaper's built-in transfer curve. The UI calls it when a parameter changes. It never runs on the audio thread. *Why:* a module whose shape comes from knobs can still show that shape, the same way as a drawn curve, without its own drawing code.

**The curve data kind:**

- Points from left to right. Each has `x` from 0 to 1 and `y` from 0 to 1. The first point is at `x = 0` and the last at `x = 1`. Up to 64 points.
- Each segment between two points has a **bend** from -1 to 1. At 0 it is straight; positive bends toward its upper side, negative toward its lower side.
- The module maps the axes to what they mean. An envelope maps `x` to time through a length parameter and `y` to level. A shaper maps both axes to -1 to 1. *Why 0 to 1 and a separate length:* the shape and the time stay apart, so a length parameter can be modulated or synced to the transport while the shape stays put.
- **Options set by the module, not the user:**
  - **Wrap:** the curve repeats (an LFO shape). The last point's `y` is kept equal to the first's, and the editor draws a little of the next cycle at each end.
  - **Odd symmetry:** a transfer curve that is the same turned upside down around the centre. The user edits the right half; the left half follows.
  - **Markers:** named points the module reads, such as a hold point, or loop start and loop end. Each is attached to a point and drawn as a labelled flag.

**Pointer:**

| Gesture | On a point | On a segment | On empty space in the curve |
|---|---|---|---|
| Drag | Moves the point. It cannot pass its neighbours. End points move only up and down. | Up and down change the bend. | Moves the tile, so a drag on empty space never edits the curve by accident. |
| Shift-drag | 10 times finer | 10 times finer | |
| Click | Selects the point | Selects the segment | Adds a point on the curve, at the pointer's `x` |
| Double-click | Removes the point (not the end points) | Resets the bend to straight | Adds one point, as a click does |
| Drag a marker flag | Moves the marker to the nearest point | | |

*Why click adds and double-click removes:* double-click means "back to the default" everywhere (rule 1). A curve's default is to have no extra point there, and a segment's default bend is straight.

*Why double-click on empty space does not open the larger view, as on a display:* empty space in a curve is part of an editor, not a display. Its first click has already added a point. The curve's larger view opens from its corner mark ([Larger view](#larger-view)).

- **Live position:** a module that reads the curve publishes where it reads, as a display value from 0 to 1. The curve draws a thin vertical line there and a dot where it meets the curve. The line moves with rule 7.
- **Modulation:** not shown on the data (rule 3). For a shape from parameters, the shape follows the base values. While any of those parameters is modulated, the shape at the live modulated values is drawn as well, as a thin line in the assignment colour, dashed (rule 8), as [Read-only shape preview](#read-only-shape-preview) says. It reads the live value table ([modulation.md, Live value](modulation.md#live-value)) and is sampled on the control thread as that section says, with rule 7. *Why:* the player sees what the module plays now, and needs no new engine data.
- **Snap:** holding Ctrl (Cmd) while dragging a point snaps its `x` and `y` to a grid. The module declares the grid: 16 divisions by default; a curve that runs over bars snaps `x` to the bar's beats times 4, so it follows the time signature. Releasing the key drags freely again. The grid is drawn faintly only while the key is held.
- **Keyboard (rule 4):** Enter goes inside and selects the first point. Left and Right move between points and segments. Space or Enter grabs; then arrows move a point, or Up and Down change a segment's bend; Enter or Escape lets go. The plus key adds a point in the middle of the selected segment. Delete removes the selected point.
- **Screen reader:** each point reads as "point 3 of 7, time 0.25, level 0.8" in the module's units.
- **Undo:** one step per gesture or key press.
- **Size (starting size):** at least 9 × 6. Editing small curves on a tile is cramped, so the curve also opens in a [larger view](#larger-view).

### Step grid

**Status:** Agreed. Implemented on `test.sequence`: the binding and its registry checks, the rows layout's cells, lane names, and a one-lane grid's caption (`GridSpec`, `loom-canvas/src/data_view.rs`, `loom-app/src/data_widgets.rs`), and the pointer, the context menu with Set value…, the hover text, the length mark, the status line, the busy engine, and reduced motion (`loom-canvas/src/input/grid_input.rs`, `loom-canvas/src/input/typed_field.rs`, `loom-app/src/grid_edits.rs`), the keyboard and the focus (`loom-canvas/src/input/grid_keys.rs`), the screen reader's groups and cells (`loom-app/src/canvas/access.rs`, `loom-app/src/a11y/actions.rs`), and scrolling (`loom-canvas/src/input/grid_scroll.rs`, the scrollbar's node in `loom-app/src/canvas/access.rs`), on `test.sequence`'s Rows grid and Chord's chords, the attribute picker (`loom-app/src/data_widgets/pickers.rs`, `loom-app/src/app_lists.rs`) and the attributes it shows on the cells (`loom-canvas/src/grid_attribute.rs`, `loom-app/src/grid_edits.rs`), and the playing step (`loom-canvas/src/input/overlay/playing.rs`, `loom-app/src/data_widgets/playing.rs`), on `test.sequence` and Chord. The read-only binding to a pattern the module computes, the [larger view](#larger-view), and the other layouts are Agreed and not built yet.

Rows of steps. Each row (lane) holds gates or values. A column shows the playing step.

- **Binds to:** a module data slot of the pattern kind. Or, read-only, to a pattern the module computes from its parameters, such as a Euclidean rhythm from its hits, steps, and rotation.
- **Declared as:** `Widget::grid(x, y, slot, &GridSpec)`. The spec names each lane of the slot in order, with its label, and optionally a whole-number length parameter and a playing-step display value, and says how many steps it draws across, from 1 to 16 and no more than the slot holds. The registry refuses a grid on a slot that is not a pattern, a second grid on one slot, lanes that do not match the slot's, a lane with no label, a length that is not a whole-number parameter from 1 up to the slot's steps, a playing step that is not a display value of the module or is a trigger, and a caption. A grid binds no parameter or display, so a slot may share its name with either.
- **Cells:** a gate cell that is on is filled with the value colour, and one that is off is an outline. A value cell is an outline with a bar as high as its value, and at least an edge line high (the `edge` token, 1 px at 100% zoom) when its value is above 0. *Why:* a value that is set shows, however small. In a lane of both, a cell whose gate is on is a filled bar at least a strip high (the `cell_strip` token, 4 px at 100% zoom), so a gate on at value 0 still shows filled, and a cell whose gate is off is never filled: it shows its value as a hollow bar at least two strips high. *Why two strips:* the hollow bar's inside then shows, and an off gate at a low value stays 2 px or more taller than an on gate at 0 even at the Reduced step, so the two never read alike. *Why:* the gate shows by shape, not by colour alone (WCAG 2.2, SC 1.4.1). No bar is taller than its cell. A chord lane's cell is filled when the step holds a chord; chords are edited elsewhere ([module data](module-data.md#chords)). A Rest has no fill until the chord picker gives it a shape of its own, so it never reads as a chord. The chord picker gives a Rest its own mark, a short centred bar, so a Rest never looks like an empty step. A lane with a length parameter draws as many steps as the parameter's base value; the steps past it keep their data and are not drawn, so the tile is blank there. *Why the base value:* cells are data, and a length that moves under modulation would move them under the pointer (rule 3).
- **Lane names:** a grid of more than one lane has a column 3 units wide to the left of its lanes, with each lane's name, cut at the end with "…" when it is too long; the hover text gives the whole name. A click in the column does nothing. A grid of one lane has no column: its lane's name is its caption, centred in a row under its cells, as a knob's caption sits under the knob. *Why the names show:* touch and keyboard users cannot hover, and a label must be visible where input is asked for (WCAG 2.2, SC 3.3.2); step sequencers show their lane names for the same reason. *Why not the title for one lane:* the title names the module, not the control, and a quantiser's title does not name its scale. The registry refuses a caption of the grid's own. Its hover text is its slot's; over a name in the column it gives that lane's whole name. Every lane name of a built-in module fits the column whole, and no two lanes of one grid read alike there, even cut (tests check both), so "…" is only a safety net. A focused lane shows its whole name in the focus's hover text, and its group gives it to a screen reader.
- **Lanes:** a gate lane has cells that are on or off. A value lane has cells drawn as bars from 0 to 1. The module maps values to what they mean, such as pitch through the scale, or level.
- **Playing step:** from a display value counted from 1, where 0 says nothing plays yet. *Why from 1:* one display then serves a readout and the grid, and "nothing yet" has a value. Each lane with a playing display marks its own cell: an outline on the cell and a filled marker above its column, in the marker row over the lanes. When one display serves every lane, the whole column has one outline. Both are in the lit colour (`roles.light_on`), the outline 1.5 screen pixels wide at every zoom. *Why both:* colour alone is not enough (rule 8). *Why not white:* a white outline means a selection. A step past the lane's length has no mark. A playing step out of view rings the scrollbar's arrow at that end, and the grid never scrolls by itself. The marks are drawn over the grid every frame from live values, so a new step builds no picture, and the window wakes only when a step changes (rule 7). They draw at the Full and the Reduced step (rule 9). A screen reader never hears the playing step move. *Why:* a step every 100 ms would drown out everything else it says. With reduced motion on, the marker moves at most once a [reduced-motion step](module-faces.md#reduced-motion) (250 ms) and stays an outline and a filled marker, so a fast tempo never makes it flash (WCAG 2.2, SC 2.3.1 and 2.3.3): it skips the steps in between.
- **Pointer:** a press on a grid selects its tile and never moves it. A press on the lane names, the step marker's row, or the gap after a lane's last cell does nothing more.
  - Gate lane: a press flips the cell at once. Dragging across the lane sets each cell the pointer passes to the state the first cell got, and fills the cells a fast move skips. *Why:* painting a run of hits is one gesture. *Why at the press:* a drag from the press paints, so the press already knows what it does.
  - Value lane: drag up and down in a cell to change its value, relative, as a fader: the whole range is 200 px of drag, and Shift makes it 10 times finer. The drag stays on the cell where it started.
  - Lane of both: the gate flips at the release, and only if the pointer stayed within the click slop (4 px). Past it, a drag up and down changes the value, as on a value lane, and leaves the gate alone. *Why at the release:* a press on this cell may start a value drag, so its flip waits to see which it is. Until then the cell shows that it is pressed: a fill in the `cell_pressed` colour, exactly a strip high (`cell_strip`), at the top of the cell, over a band of tile colour 1 px high, so the fill never touches the bar. Where the bar reaches higher, the fill and its band cover the bar's top. The pressed fill ends when the pointer passes the click slop, so a value drag shows the true bar. *Why a fill:* it is 3:1 against the tile (`Floor::Mark`), and no grey is 3:1 against both the tile and the value colour, so the band keeps the two apart.
  - Value lane or lane of both, with Alt held: press and drag across the lane to draw. Each cell the pointer passes takes the value of the pointer's height in the lane, on a straight line from the cell before, so a fast move leaves no gap. This is one of the two exceptions to rule 2. *Why:* drawing a line or a ramp across 16 cells must be one gesture, and only an absolute value can follow the pointer's path. *Why only with Alt:* a plain press must never change a step that is playing.
  - Double-click a cell to reset it. A reset gives the cell the gate and the value of that step in the slot's default, and keeps its chance, repeat, and accent, which the cell does not show. On a cell of both, gate and value reset together. On a gate cell, the first click is heard as a flip and the second as the reset, and the two are one undo step ([undo](undo.md#gestures)).
  - A chord cell takes no press: chords are set by the module.
  - Escape during a drag cancels it: the pattern goes back to what it was before the press, and the drag leaves no undo step. On the second press of a double-click, "before the press" is the first click, even while that click waits for room in the engine. When the engine has no room for the pattern Escape puts back, it waits as any pattern does (A busy engine, below). If it is given up, the drag's pattern stays, as the engine has it, and the drag is an undo step of its own, so Undo takes it back. *Why:* a pointer action can be taken back before it ends (WCAG 2.2, SC 2.5.2).
  - A drag reaches the engine once a frame. A press, a reset, and a menu item reach it at once. In learn mode a press acts as usual and arms nothing.
- **Context menu** ([panels](panels.md#canvas-context-menu)): a right-click on a value or both cell gives **Set value…** and **Reset to default**, and on a gate cell **Reset to default** alone, then a line, then the tile's own items. A chord cell gives the tile's items only. The reset is one undo step, in learn mode too. Inside the grid, the menu key, Shift+F10, or Alt+Enter opens the focused cell's menu at the cell, as a right-click on it does.
  - **Set value…** opens the [typed field](#typing-a-value) over the cell, holding its value from 0 to 1 with two decimals ("0.75"), selected, and puts the keys inside the grid on the cell. It takes a number, with a comma read as a decimal point, and rounds it to 1%. A number outside 0 to 1 is set to the nearest end, so 5 sets 1 and -2 sets 0. Other text gets the field's reason, "Type a number from 0 to 1." Enter sets the value as one undo step and closes the field onto the cell, and Enter on the text it opened with changes nothing. Escape closes it with no change, onto the cell, and Tab closes it and leaves the grid. It opens in learn mode too, as the grid's keys work there. A lane made shorter under the field closes it, and the keys go to the lane's last drawn cell. For a screen reader the field takes only its cell's place while it is open: the grid, its lanes, and its other cells stay, as in the edit mode of the APG grid pattern, and the focus comes back to the same cell's node when it closes. The field is named for its cell ("Pitch, step 3 of 16 value"). *Why:* a value cell must be settable with no drag (WCAG 2.2, SC 2.5.7), and the typed field is the canvas's one way to type a value.
- **Hover text:** over a cell it gives the lane's name, the grid's own text, and a line with the step and what the cell holds: "Step 3 of 16, off" on a gate, "Step 3 of 16, 0.75" on a value, "Step 3 of 16, on, 0.75" on a cell of both. "Of 16" is the lane's drawn length. A chord cell gives the chord in words, or "no chord": the root as written ("Bb") or "degree 5", the shape ("major", "dominant 7", "minor 7 flat 5", "chord of 3 scale notes"), then the inversion ("first inversion") and the spread ("spread 2 octaves") when the chord sets them above 0, so a chord in root position with no spread reads "C major"; a Rest gives "Rest"; a name this build does not know gives "unknown chord". A lane's name in the column gives the whole name, which the column may cut.
- **Length mark:** a lane with a length parameter that draws fewer steps than its slot holds has a thin upright line in the gap after its last drawn cell, while that gap is in view, the `edge` width in `control_edge`, which is 3:1 or more against the tile (`Floor::Mark`). Its hover covers the whole gap and gives the lane's name, then "Length: 12 steps. The most is 16. Set it with the Length knob." "Length" in the last sentence is the knob's label, and with no knob for the length on the panel, that sentence is dropped. While a modulation moves the length off its base value it says "Length: 12 steps, now 10. …": 12 is the base value, which the grid draws, and 10 is the value playing. The words follow the value playing without drawing the grid again. A press in the gap does nothing. A lane at its full length has no mark and no hover.
- **Status line:** over a cell it says what the pointer does there. A gate: "Click to flip. Drag to paint a run." A value: "Drag up or down to change. Alt-drag to draw. Double-click to reset." A cell of both: "Click to flip. Drag up or down to change the value. Alt-drag to draw." A chord: "Chords are set by the module." On a grid that has somewhere to scroll, each of these ends with "Shift and the wheel scrolls.", and over its scrollbar row and its column of lane names the line says "Shift and the wheel scrolls the steps." On the focused cell, inside a grid, it says what the keys do, and this comes before the pointer's line. A gate: "Space or Enter flips. Delete resets." A value: "Enter to change. Delete resets." A cell of both: "Space flips. Enter to change the value. Delete resets." A grabbed value: "Up and Down change it. Page Up and Page Down by 10%. Enter or Escape lets go.", which the grab announces after "Grabbed." (Screen reader, below). A chord: "Chords are set by the module."
- **A busy engine:** when the audio engine's command queue has no room for a pattern, the pattern waits and is sent once the engine has made room. The status line says "The audio engine is busy. Your change is waiting." until it is sent, the same line a waiting change to the patch's modules shows. During a drag it says so once the wait has lasted 250 ms, so a wait of one frame does not flash. The press's undo step stays open while the pattern waits. Another edit, Undo, or Save first tries it once more. If there is still no room, the pattern is given up, the step ends at what the engine has, and the status line says "The last pattern change was not made. The audio engine was too busy." A screen reader speaks each of these lines once.
- **Reduced motion:** a drag, a flip, and a reset show at once with no animation, and nothing on the grid flashes.
- **Keyboard (rule 4),** as the WAI-ARIA APG's [grid pattern](https://www.w3.org/WAI/ARIA/apg/patterns/grid/) gives it: Enter goes inside. One cell holds the focus at a time (roving focus), and Tab leaves the grid. The arrow keys move a step or a lane and stop at the ends: they do not wrap. Home and End go to the first and the last cell of the lane, Ctrl+Home and Ctrl+End (Cmd on a Mac) to the first cell of the first lane and the last cell of the last lane, and Page Up and Page Down to the first and the last lane in the same step. On a grid of one lane, Page Up and Page Down move a page of steps instead, the steps across, as a press on the scrollbar's track does, and stop at the ends. For a keyboard with no Home, End, or Page keys, Ctrl+Left and Ctrl+Right (Cmd on a Mac) do what Home and End do, and Ctrl+Up and Ctrl+Down what Page Up and Page Down do ([UI layer](ui-layer.md), section 6, rule 13). Enter goes back inside on the cell the keyboard left, the grid's current cell, or on the first cell, and scrolls it into view, as the APG grid pattern returns the focus to the last focused cell: a press on the scrollbar, which takes the keyboard's focus off the grid, leaves that cell where it was. A move between lanes of two lengths lands on the nearest drawn cell. The keys reach every drawn step, also one scrolled out of view: a move to a cell out of view scrolls the grid the least that shows it, at once, with no easing (Scrolling, below).
  - Gate cell: Space or Enter flips it. Value cell: Space or Enter grabs it. Cell of both lanes: Space flips the gate and Enter grabs the value, so Space has one meaning on every cell. Chord cell: the keys move onto it and do nothing else.
  - During a grab, Up and Right raise the value by 1%, Down and Left lower it, Shift makes a step 0.1%, and Page Up and Page Down step 10%. The value stops at 0 and 1. An arrow never moves the focus during a grab, and Home and End do nothing. Enter or Escape lets go. The presses join one undo step, as arrows on a knob do ([undo](undo.md#gestures)). A move to another cell ends the step, so edits on two cells are two steps.
  - Delete or Backspace resets the cell, as a double-click does, as one undo step.
  - On a value cell or a cell of both lanes, **Set value…** types a value: it is on the cell's menu, which the menu key, Shift+F10, or Alt+Enter opens at the focused cell (Context menu, above).
  - The arrows and a grab's steps repeat while held. Space, Enter, Delete, and Backspace act once per press; their repeats are taken and do nothing.
  - Outside the grid, Space and the arrows are taken and do nothing. *Why:* an accidental Space never toggles Run, and an arrow never moves the tile, while the grid has the focus.
  - Inside, the grid also takes `+`, `=`, and G with no modifier, and their repeats. With Delete and Backspace taken, no key meant for a cell reaches the canvas: Delete never deletes the module. A key with Cmd or Ctrl goes on, so the zoom keys still work, except Ctrl+Home, Ctrl+End, and Ctrl with an arrow.
  - Escape does one thing a press, in this order: it hides hover text that shows, lets go of a grab, leaves the inside, and then leaves the grid, as on any control.
  - A lane made shorter by an edit or an undo ends a grab on a cell it no longer draws, and the keyboard moves to its last drawn cell.
  - In learn mode the keys act as usual and arm nothing, as a press does.
  - The focus shows only when the keyboard gave it. The grid has the focus ring round it, wholly outside it with the focus gap between, so it never crosses a lane name or a cell. Inside, the focused cell also has a ring in `part_focus_ring`, `part_focus_ring_width` (1.5 px) wide, whose outer edge is the cell's bound, with a band of tile colour 1 px wide just inside it, over the cell's frame. A grab doubles the ring's width. *Why the band:* the ring is light, and only 1.7:1 against the value colour, so the band keeps the ring touching tile colour alone, 11.7:1 on both sides, whatever the cell holds. *Why width for a grab:* a grab shows by shape, not by colour alone (rule 8). The ring's widths are screen pixels at every zoom, so at the Reduced step the tile still shows outside it before the next cell's frame.
- **The current cell:** each grid has one: the cell the keys were on last, or a press was on, a chord cell too. A key, a press, a screen reader's Focus, and a scroll that takes the keys' cell along each move it, and the canvas tells the app once per move. The app keeps it per grid, with a count that moves on every move, so a move back to the same cell still counts. It is view state: not saved, not undone, and gone after New and Open. *Why the app keeps it:* a list that edits the cell, as Chord's chord lists do, needs the cell the player last chose, also while the focus is on the list.
- **Screen reader:** groups and the controls inside them, not a grid. Its keys follow the APG grid pattern; its roles do not ([UI layer](ui-layer.md#decisions-made-for-this-spec), the row of 2026-12-05). The grid is a group named by its caption or its slot's label, and its description says that Enter goes inside. Each lane is a group named by its whole lane name. A grid of one lane is one group, named by its caption (its lane's name) or its slot's label, with its cells inside; its description gives the lane's summary first, then says that Enter goes inside. A lane's description sums up its steps and is updated on every edit: a gate lane lists the steps that are on ("Steps on: 1, 5 of 16"), and above 8 steps on it gives a count instead ("12 of 64 steps on"). A value, both, or chord lane says on how many steps a value or a chord is set ("values set on 7 of 16 steps"), where a value is set when it is above 0. A chord lane also counts its rests ("chords set on 4, rests on 2 of 16 steps"). Each cell is named with its lane and its place ("Pitch, step 3 of 16") and reports its position in the lane and the lane's size. "Of 16" is the lane's drawn length, and a step past the length has no node. On a grid that scrolls, a step out of view has no node either: it has no place on screen to report, and the keys still reach it. Its cells' names and the lane's size keep the whole count ("Row 1, step 17 of 64"), and while not every step of a lane is in view, its description ends with the steps that are: "Showing steps 17 to 32 of 64.", or "No steps in view." for a lane shorter than where the grid is scrolled to. The scrollbar has a node after the lanes while the grid has somewhere to scroll: a slider named for the grid's steps ("Rows steps"), whose number is the first step in view, from 1, and whose description gives the steps in view ("Steps 17 to 32 of 64."). It has no text value, as no slider has one ([UI layer](ui-layer.md), section 7, rule 4): with one, VoiceOver could not step it. Increment and Decrement scroll a step, ScrollRight and ScrollLeft a page of the steps across, and SetValue shows the step it names first. A scroll is no edit and joins no undo step. A gate cell is a switch, on or off. A value cell is a slider from 0 to 1 in steps of 1%, and its value text is the module's meaning where the module gives one. A cell of both lanes is a slider whose value text gives the gate first ("on, 0.75"), then "Press to turn the gate on or off", and its Click flips the gate. A slider's value text is in its description, as for every slider ([UI layer](ui-layer.md), section 7, rule 4). A chord cell is read-only and can hold the focus: a read-only text input named like every cell ("Chord, step 2 of 16"), whose value is its chord in spoken words ("B flat major", where the hover text writes "Bb major"), "Rest", or "no chord". *Why not a label:* the platform adapters speak a label's value as its name, so the lane and the step would be lost. A gate lane with no step on, or more than 8, gives the count ("0 of 16 steps on"). The focused cell has the focus, and a grabbed cell's description adds "Grabbed." and the keys that change it. A reader says no change of description, so the status line also announces each grab and let-go as a new polite message ([UI layer](ui-layer.md), section 7, rule 33; WCAG 2.2, SC 4.1.3). The grab announcement carries the grab hint whole: "Grabbed. Up and Down change it. Page Up and Page Down by 10%. Enter or Escape lets go.", so the line keeps every word of the grabbed hint and a reader hears the keys once. A let-go says "Let go." A grab's steps and a move to another cell announce nothing, and the next move to another cell gives the line back to that cell's hint, also when its words are the same. A screen reader's Focus on a cell puts the keys inside on that cell. Its Click, Increment, Decrement, and SetValue make the same edits as the keys, each at once: Increment and Decrement step 1%, as an arrow on a grab does, and join one undo step on one cell, as a grab's presses do; a Click is a step of its own. ShowContextMenu on a cell opens its menu. The playing step is not announced as it moves (as a readout, above). *Why groups:* AccessKit's adapters report no grid columns, cell positions, or headers, so a grid role would announce a table that VoiceOver and Narrator cannot walk.
- **Modulation:** cells are data and are not modulated (rule 3).
- **Size:** two grid units per step and per lane, so a cell is a 24 px target with room around it at 100% zoom, plus a row for the step marker, the lane names' column on a grid of more than one lane, a row for a scrollbar when the slot holds more steps than the grid draws across, and a row for the caption under a grid of one lane. The scrollbar's row is 2 units high. A grid of 4 lanes and 16 steps is 35 by 9 units; one of 1 lane and 16 steps is 32 by 4. One of 1 lane drawing 16 steps across a slot of 64 is 32 by 6, and one of 8 lanes drawing 16 across 64 is 35 by 19. Lanes longer than the tile scroll sideways (Scrolling, below), or show in the [larger view](#larger-view). *Why two units a step:* one unit is 15 px, smaller than the 24 px target WCAG 2.2 asks for (SC 2.5.8). A cell is 30 px at 100% zoom and under 24 px on screen below 80%: there the keyboard and the larger view are the equivalent control that SC 2.5.8 allows. Below the Reduced step (about 68%) a tile draws no widget, so no cell takes a press. Leave at least the focus gap (about 4 px) between a grid and the next control. *Why:* the grid's ring stands outside it, and would touch or cover a control placed against it. On a panel that is a unit of room.
- **Scrolling:** a grid whose slot holds more steps than it draws across scrolls sideways, all its lanes together. *Why one scroll for every lane:* a step is a column, so the lanes stay lined up on the same steps.
  - **Scrollbar:** a row 2 units high under the lanes, with a step arrow 24 px wide at each end, drawn as a plain triangle, a track, and a thumb whose share of the track is the share of steps in view. The whole row takes the pointer, though the track and the thumb are thinner. A press on an arrow scrolls a step; held, it waits 400 ms, then steps every 100 ms, or every 250 ms (the [reduced-motion step](module-faces.md#reduced-motion)) with reduced motion on. A press on the track pages a whole width of steps toward the press, once; holding it does not repeat. The thumb drags the view in proportion. The thumb's hover text says "Scroll to see more steps. The arrow keys reach every step." The track's outline, the thumb, and the arrows each meet 3:1 on the tile, as a cell's outline and its focus ring do. The row is kept by the descriptor, so the tile never changes size. While every drawn step fits, as when a length makes the lanes short, the row stays empty: no track, no thumb, no arrows, and no node.
  - **How far:** to the longest drawn lane's last step. A lane made shorter moves the view back to show the last steps there are.
  - **Shift and the wheel:** anywhere over the grid, its caption and the marker row included, it scrolls a step per notch, and a trackpad's pixels add up to a cell's width per step. Down and right go on to later steps, on either axis, since Shift turns a wheel sideways on some systems. Without Shift the wheel zooms as everywhere on the canvas, and a sideways trackpad pan pans the canvas, so a pan across a patch never catches on a grid. Over a grid with nowhere to scroll, Shift and the wheel go on to the canvas as they do elsewhere.
  - **Keys:** see Keyboard, above: a move to a cell out of view scrolls to it.
  - **Autoscroll:** a paint or an Alt-drag draw held past the cells, to the left or the right, scrolls a step every 100 ms, or every 250 ms with reduced motion on, and paints or draws to the cell that is then at the edge, filling any gap, so a held pointer keeps painting. It starts only outside the cells, not on the last cell in view, and stops when the pointer comes back over the cells, on the release, and on Escape, which also cancels the drag as usual. The canvas wakes for it by its deadline and reads no clock.
  - **A pointer's scroll and the keyboard's cell:** a pointer's scroll that takes the keyboard's cell out of view moves the keys to the nearest cell in view in the same lane, so the focus never sits on a cell with no node. When that lane has no cell in view, as a lane shorter than where the grid is scrolled to, the keys go to the nearest cell in view in the nearest lane that has one, the upper of two as near; with no cell in view in any lane, they leave the cells for the grid. A screen reader speaks the new cell's name, as for any move of the focus, and nothing else is said. A grab on that cell lets go and says "Let go.", and an open Set value… field or cell menu on it closes with no edit, as when its cell goes. If the same scroll brings the old cell back into view, the keys stay where they went. A press on the scrollbar, as on a cell, takes the keyboard's focus off the grid. A screen reader's scroll takes the cell along in the same way. *Why move the focus:* a cell out of view has no node, so a reader would lose the focus.
  - **The scrollbar is not a Tab stop.** *Why:* in the APG grid pattern the grid's focus moves its own view, so the keys reach every step through the cells. A screen reader reaches the scrollbar through its node.
  - **View state:** the scroll is not saved and not undone. New and Open start every grid at its first step. The Panel pane shows a tile's grids at the same scroll as the canvas.
- **Layouts.** The panel picks one. Gestures, keyboard, screen reader text, and data are the same in every layout. *Why:* ADR-0024 gives each data kind one editor. A layout changes where the cells are drawn, not how they work.
  - **Rows** (the default): as above.
  - **Ring:** the cells of a lane go around a circle, clockwise from the top. Up to 4 lanes draw as rings inside each other, the first lane outermost. Each ring marks its own playing step: the cell is outlined, with a filled dot on the ring's outer edge. *Why:* lanes of different lengths (polymetric patterns, M3) are on different steps at the same time. If the module also publishes a phase display value, a thin hand from the centre shows it, so a slow cycle visibly moves between steps. Left and Right move around a ring. Up and Down move between rings. *Why a ring:* a rhythm is a cycle. On a ring, the evenness of a Euclidean pattern and the turn of a rotation show at once.
  - **Keys:** for one gate lane that holds a set of pitch classes, one cell per pitch class. With 12 cells, the cells are drawn as one octave of a piano keyboard. With any other number of cells, they are drawn as a ring. The layout follows the number of cells, so a live change of tuning never leaves a broken drawing. Left and Right move in pitch order, black keys included. *Why a piano at all:* most players read a scale fastest on a keyboard. *Why not only a piano:* LoomDSP does not assume 12-tone equal temperament. A tuning with 19 or 31 notes per octave draws as a ring of 19 or 31 cells.
  - **Which cell is which key:** cell 0 is the tuning's reference pitch class (C in a 12-note tuning, pitch 0.0 in FR-SIG-05), not the scale's root. *Why:* if cells counted from the root, every major scale would draw as the white keys, and the keys would not match the notes. The module marks the root cell with a small bar under the key, or outside the ring at that cell. *Why:* outline and dot already mean the playing step.
  - **Cell names:** in the keys layout, the module names each cell for hover text and the screen reader, such as "C sharp" in a 12-note tuning or "degree 5 of 19" in another. The names change when the tuning does. The module publishes them as a list of display texts, read as a readout reads its text ([#118](https://github.com/brylie/LoomDSP/issues/118)). *Why:* names depend on the active tuning, so they are module state, not descriptor text.
  - The ring and keys layouts draw gate lanes only. The registry refuses them on a data slot that can hold value lanes. *Why:* a value cell is set by height, and a ring has no single up and down.
- **Step attributes.** When the slot has attributes, an attribute picker above the grid offers Value, Chance, Repeat, and Accent. It is an [app list](#app-list) captioned Show, declared as `Widget::grid_show(x, y, slot)` on the grid's slot, and a Tab stop before the grid. A double-click resets it to Value. Each grid keeps its own choice, as view state: not saved, not undone, and Value again after New and Open. *Why not saved:* it says what the grid shows, not what plays. The registry refuses a picker whose slot has no grid, a picker on a grid whose slot has no attributes, two pickers on one grid, and a picker that overlaps its grid, each by the widget's name. Picking one makes every cell show and edit that attribute. Value is the normal view. *Why one picker and not more rows:* the grid keeps one cell per step, so its gestures, layouts, and keyboard stay as they are.
  - **Lanes in a view:** in the Chance and Repeat views every gate, value, and both lane takes the pointer, the keys, and the screen reader as a value lane does, and in the Accent view as a gate lane does. A chord lane shows and takes its chords in every view. *Why:* a chord step has no chance, repeat, or accent.
  - **Gestures:** those of the lane form the view gives. A chance drags by height, Alt-drag draws it, and a click on it does nothing; a repeat does the same and lands on its nearest stop, 1, 2, 3, or 4; an accent flips at the press, and a drag paints a run. A double-click, Delete, and the menu's Reset to default bring back the slot's default for the shown attribute alone. Each edit changes the shown attribute and keeps the rest of the step, its gate and value too, and it is one undo step as in the Value view. An edit that leaves the step as it was, such as a repeat drag that rounds to the same stop, makes no undo step.
  - **Drawing:** a chance is a bar of its height, a repeat a bar a third of the cell higher for each part past 1, so a repeat of 1 is empty, and an accent a filled cell. A step whose gate is on draws in `roles.value`. A step whose gate is off, in a gate or both lane, draws its attribute faint, in `canvas.controls.cell_faint`, with a tick in its top right corner: a square of `cell_tick_side` in `canvas.controls.cell_tick`, inside a band of tile colour an `edge` wide, so it touches the tile alone. In the Value view the tick marks an off gate that holds an attribute other than its default (a chance below 1, a repeat above 1, or an accent). Both colours meet 3:1 on the tile, which is a cell's inside (`Floor::Mark`). *Why a tick:* faint colour alone would tell an off gate from an on one by colour only (rule 8).
  - **Keys:** as on a lane of the form the view gives. A chance grabs and steps as a value does. A grabbed repeat moves one stop with Up and Down, Shift too, and Page Up and Page Down, or Ctrl+Up and Ctrl+Down (Cmd on a Mac), go to 4 and to 1. Its grab hint says so: "Up and Down change it by one. Page Up goes to 4, Page Down to 1. Enter or Escape lets go." The status line's hints follow the form too: a chance or repeat cell gives a value's, and an accent cell a gate's.
  - **Context menu:** in the Chance and Repeat views every cell but a chord's has **Set value…** and **Reset to default**, and in the Accent view **Reset to default** alone. Set value… types a chance as a value is typed, from 0 to 1 at 1%, and a repeat as a whole number, "2". A typed repeat is rounded to a whole number, and one outside 1 to 4 is set to the nearest end; other text gets the reason "Type a whole number from 1 to 4."
  - **Hover text:** the step and the attribute in words, then ", gate off" for an off gate: "Step 3 of 16, chance 50%", "Step 3 of 16, repeat 2 times" ("repeat 1 time" at 1), "Step 3 of 16, accent on, gate off".
  - **Screen reader:** a chance cell is a slider from 0 to 1 in steps of 1%, a repeat cell a slider from 1 to 4 in steps of 1, and an accent cell a switch. Cells keep their names ("Pitch, step 3 of 16"), and their description gives the attribute in the hover text's words ("chance 50%, gate off"), not as a text value ([UI layer](ui-layer.md), section 7, rule 4). Increment and Decrement move a chance 1% and a repeat one stop, SetValue takes a chance from 0 to 1 and a repeat from 1 to 4, rounded, and Click flips an accent. A grab in the Repeat view says the repeat's grab hint. A lane's summary stays the Value view's. A chord lane's description, and a one-lane chord grid's, ends with "Chords have no chance, repeat or accent." in every view but Value.
- *Why one grid for gates and values:* the multi-lane sequencer mixes both in one pattern, and a matrix of levels (MT-ROUTE-04) is a grid of value cells. One widget keeps them alike.

### Waveform

A buffer drawn as its outline, with markers for where a module reads.

- **Binds to:** a module data slot of the buffer kind. Each marker binds to a parameter: start, end, loop start, loop end, a grain position. Slice points come from the module's data.
- **Drawing:** the outline (lowest and highest sample per column) is computed on a control thread when the buffer changes, not per frame. *Why:* a buffer can hold millions of samples.
- **Playheads:** from display values. A module that plays several reads at once (a grain engine) publishes the range they cover, drawn as a band.
- **Frames (wavetables):** when the buffer has a frame length (see [Data kinds](#data-kinds)), the waveform draws two things. Above, a large outline of the frame at the current position, mixed between its two neighbours the way the module reads it. Below, a strip with one small outline per frame. The position is a marker bound to a parameter, like the other markers, so its modulation band shows which frames modulation can reach (rule 3). The module's live read position comes from a display value and is drawn as a thin line on the strip. *Why not an XY scope:* an XY scope shows two live signals against each other. A wavetable is stored data with a position, which is what the waveform's markers are for.
- **Pointer:** dragging a marker sets its parameter, relative. Shift for fine. Double-click a marker resets its parameter. The outline itself is a display (rule 1): pressing it selects or moves the tile, and double-clicking it opens the larger view.
- **Modulation:** each marker shows its reachable range as a band along the time axis, and its live position as a thin line (rule 3).
- **Keyboard (rule 4):** markers are the parts. Arrows move between them; grab and move as on a curve.
- **Size (starting size):** at least 9 × 4, resizable.

## Faces

### Face

**Status:** Implemented ([#946](https://github.com/brylie/LoomDSP/issues/946), [#947](https://github.com/brylie/LoomDSP/issues/947); ADR-0053). The response curve with #946, the number line and the phase ring with #947: `WidgetKind::Face`, drawn by `loom-canvas/src/face.rs`. What each face draws, its spoken line, and its reduced-motion form are in [module faces](module-faces.md); this section is the widget.

A face is a picture of what the module does with its settings and signals: one of the twelve archetypes of ADR-0053. It is a widget like the others (ADR-0013's one panel model): it sits on the panel's grid and fills its area, so a tile, a sub-patch's derived panel, and later a front panel show it with no second system.

- **Binds to:** the parameters its handles edit (through `Widget::handles()`: a face is not a control, so a lookup of the control for a parameter finds its twin, [module faces](module-faces.md#a-face-as-a-panel-widget)), the display values it shows, and the pure functions its archetype needs from the module (such as a filter's magnitude at a frequency), which run on the control thread when a parameter changes, as a shape preview's sampler does. Never on the audio thread.
- **Handles.** A handle edits one parameter along each of its axes, one or two. Each axis's parameter has a one-number widget on the same panel, its **twin** (rule 1 of [module faces](module-faces.md)). A drag on a handle moves its parameters through their mappings, as a drag on the twin does, Shift 10 times finer (rule 1 above); a drag elsewhere on the face moves the tile, as on any display. Double-click on a handle resets its parameters to their defaults (rule 1). The arrow keys move a focused handle exactly as they move its twin: `arrow_step` in `loom-canvas/src/controls.rs`, called with the twin's widget kind for each axis ([ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md)). Its pointer target is at least 24 px across ([visual system](visual-system.md#the-style-definition), the floors).
- **Modulation** on a handle's parameter shows as the face's band or line in the modulation assignment colour (`roles.assignment`, pink; not the Modulation signal colour), never on the handle itself (rule 3's marker row; [module faces](module-faces.md), rule 4).
- **Typing a value:** none on the face. A handle takes no typed value; its twin does (rule 10), so there is one field for each parameter.
- **Level of detail:** rule 9. Under its kind's minimum size it shows its spoken line as text ([module faces](module-faces.md#a-face-on-a-tile)).
- **Screen reader and keys:** [module faces](module-faces.md#a-face-as-a-panel-widget).
- **Size:** each archetype's minimum, at 100% zoom ([module faces](module-faces.md#a-face-on-a-tile)); the tile's layout gives it at least that.

## Static

### Label

Text placed in a panel by the user or the author, for section titles and notes on front panels. It has no binding and is not focusable. Its text is part of the panel data, saved with the patch, and translatable later (NFR-UX-04).

## Which modules use which widget

The catalogue entries that would use each new widget. The knob is used by nearly every module and is not listed.

| Widget | Catalogue entries |
|---|---|
| Fader | MT-MIX-01 levels, MT-MIX-02, MT-UI-02, MT-EQ-01 band gains, MT-ARR-06, MT-SRC-03 group levels |
| Number | MT-IO-03 voices, MT-VOICE-04 voices and unison, MT-VOICE-02 first voice, MT-CLOCK-01 tempo, MT-CLOCK-03 division, MT-PHASE-02 ratio, MT-PHASE-06, MT-GATE-02 hits, steps, and rotation, MT-LOGIC-04 count, MT-LOGIC-05 steps, MT-PITCH-01 offsets, MT-IO-04 controller number, MT-ARR-01 and MT-ARR-02 length in bars, TR-07 seed |
| Segmented control | None |
| Radio buttons | None |
| Select list | MT-SRC-08 unison voices, MT-LEVEL-01 unit, MT-MATH-02 function, MT-MATH-03 conversion, MT-LOGIC-01 mode (until its list of choices is settled: two are built), MT-LOGIC-02 operation (until its list of choices is settled: three are built), MT-SHAPE-01 curve, MT-DYN-01 mode, MT-FX-01 mode, MT-SEQ-04 algorithm, MT-PITCH-02 and MT-PITCH-03 scale, MT-IO-03 mode, MT-VOICE-04 mode, MT-VOICE-01 merge mode, MT-VOICE-03 spread mode, MT-FILTER-04 slope, MT-DELAY-04 mode and time change, MT-SRC-02 colour, TR-02 timebase, TR-03 retrigger, MT-MIX-02 law, MT-LEVEL-02 response, MT-PHASE-08 wrap or fold, MT-ROUTE-02 how to choose, MT-ENV-01 mode, MT-GATE-02 source, MT-RAND-01 mode and shape, MT-DYN-01 detect, MT-EQ-01 slopes, TR-01 basic shape, TR-02 musical division, TR-05 character, TR-06 quality, MT-LOGIC-04 first trigger, MT-GATE-01 length mode, delay mode, and retrigger, MT-PHASE-05 shape |
| Toggle | MT-MIX-01 mute, MT-ENV-01 loop, MT-DELAY-04 ping-pong, MT-SRC-01 sync |
| XY pad | MT-UI-03, MT-STATE-02, MT-FX-10 position |
| Range | MT-RAND-01 range, MT-LEVEL-05 limits, MT-LEVEL-03 range map, MT-LOGIC-01 window, MT-NOTE-07 pitch and velocity ranges, MT-SAMPLE-05 zones, MT-SEQ-04 note range |
| Readout | MT-VIEW-01 number mode, MT-VIEW-04, MT-VIEW-05, MT-PITCH-04, MT-LOGIC-04 count, MT-CLOCK-01 position, MT-ROUTE-01 current input, MT-ARR-05 current part |
| Meter on a display value | MT-DYN-01 gain reduction, MT-ENV-04 level, MT-DYN-02, MT-VIEW-05 and MT-PITCH-04 (centre-zero), MT-ENV-05 |
| XY scope | MT-VIEW-01 XY mode, MT-MIX-03 stereo width, MT-SRC-04 attractors, MT-SRC-12, MT-FILTER-10 (the two outputs make a circle), MT-PHASE-05 (phase in against phase out shows the warp), MT-RAND-01 walk (its two outputs as X and Y) |
| Curve, data | MT-ENV-02, MT-MOD-02 (drawn LFOs, section curves for FR-LIB-16, velocity and keytracking curves), MT-SHAPE-01 drawn curve, TR-01 drawn shape (so MT-SRC-01 and MT-MOD-01) |
| Curve, shape from parameters | MT-ENV-01, MT-ENV-03, MT-PHASE-05, MT-SHAPE-01 built-in curves, MT-MIX-02 law, MT-LEVEL-03 range map, MT-DYN-01 transfer curve, MT-FILTER-01 to MT-FILTER-04 and MT-EQ-01 response |
| Step grid, data | MT-SEQ-01, MT-SEQ-02, MT-ROUTE-04, MT-SRC-03 partial levels |
| Step grid, from parameters or display | MT-GATE-02, MT-LOGIC-05, MT-LOGIC-06, MT-RAND-03 |
| Step grid, ring layout | MT-GATE-02, MT-LOGIC-04, MT-LOGIC-05, MT-LOGIC-06, MT-CLOCK-03, MT-PHASE-06, MT-ARR-03 |
| Step grid, keys layout | MT-PITCH-02, MT-PITCH-03, MT-NOTE-02, MT-MOD-03 (read-only: one gate per pitch class) |
| Waveform | MT-SAMPLE-01, MT-SAMPLE-02, MT-SAMPLE-03, MT-SAMPLE-04, MT-SAMPLE-06, MT-SAMPLE-08, MT-ARR-02, MT-FX-04 |
| Waveform, frames | TR-01 wavetable shapes (so MT-SRC-01 and MT-MOD-01), and the wavetable reader in FR-LIB-02 |

**Modules that exist today and keep another control, with the reason:**

| Module | Table says | Today | Why |
|---|---|---|---|
| EQ (MT-EQ-01) band gains | Fader | Knobs | Knobs are the default on a tile. Its gains sit under their frequencies in columns of knobs, and a fader would break those columns without a task that needs it. |
| Macro (MT-UI-02) | Fader | Knob | One value has nothing to compare, so a fader has no task here. |
| Compare (MT-LOGIC-01) | Range for a window | No such parameter | It has `mode` and `hysteresis`. A window waits for a module that compares against one. |
| Scale (MT-LEVEL-03) | Range for a range map | Knobs | It has `factor` and `offset`, not two ends of a range. |
| Crossover (MT-FILTER-07) splits | Range | Knobs | [Its splits](dynamics-eq-crossover.md) have different ranges and hide differently, which the range widget refuses. |
| Transport (MT-CLOCK-01) position | Readout | None | The module publishes no position display value. It needs one first. |
| Step Select (MT-LOGIC-05), Counter (MT-LOGIC-04) | Step grid | Readout of the step | The step grid widget does not exist yet. The readout says the same step until it does. |
| Selector (MT-ROUTE-01) current input | Readout | None | The module has no display values. It needs one first. |

**Not in the baseline.** These catalogue entries need a view of their own. Each gets its own spec when its module is designed, and joins the set then if a second module needs it.

- A note editor (piano roll) with notes of any length and pitch: MT-ARR-01 note cycle.
- A playable keyboard: MT-UI-04. It sends notes as per-voice signals, like Note input ([polyphony](polyphony.md), ADR-0038). The keys layout of the step grid is not this. It edits a set of pitch classes and sends no notes.
- A note and controller monitor list: MT-VIEW-04 beyond its readouts.
- A diagram of states: MT-LOGIC-07.
- A list of sections: MT-ARR-07.
- A 2D field with several stored points: MT-STATE-02 beyond one XY pad point.

## Acceptance criteria

Every widget is done when this checklist passes for it, written as tests as for the M1 widgets in [panels.md](panels.md#acceptance-criteria-module-panels), together with the widget-specific checks below it:

- [ ] The registry refuses each kind of bad binding for the widget, with a message that names the widget.
- [ ] Pointer gestures follow rule 1 and rule 2, tested with the `Ui` harness by name, not by pixel.
- [ ] Keyboard use reaches every part, with a visible focus ring (rule 4, NFR-UX-01).
- [ ] Modulation shows as rule 3 says, tested on the geometry.
- [ ] The UI snapshot (`App::ui_snapshot`) reports the widget, its value as text, and its world place, so the control channel can find it.
- [x] The level-of-detail steps follow rule 9. For the widgets that exist, Implemented with #945 (`text_too_small_to_read_is_not_painted`, `a_frame_carries_the_camera_and_the_detail_the_zoom_shows`); a face's steps with #946 (`a_face_at_reduced_draws_its_main_mark_only`, `a_handle_at_reduced_takes_no_press`).
- [ ] Nothing redraws while nothing it shows changes (rule 7).
- [ ] The test modules from [#208](https://github.com/brylie/LoomDSP/issues/208) gain the widget.

Widget-specific checks:

| Widget | Checks |
|---|---|
| Fader | A 6-unit fader zoomed out still needs 200 screen pixels for its full range. Dragging the modulation bar changes one assignment's depth. |
| Number | A whole-number parameter steps by one per drag step, also with at least 1000 values. The text shows the base value while modulated. |
| Typing a value | "2k" on a Hz parameter commits 2000; "abc" leaves the value and blocks Enter; Escape cancels; a value above the selected control range selects a wider range; one commit is one undo step. |
| Select list | Over 12 choices the list scrolls; type-ahead jumps to the next match; a parameter without names shows its numbers with the unit. |
| XY pad | Alt-press jumps the point; a plain press does not. Each axis shows its own modulation bar. Each axis has its own arrow keys, and Enter does nothing. |
| Range | The two handles cannot cross. Each has its own modulation bar and live line. Overlapping handles follow the first movement. The two parameters share one control range. |
| Readout, meter on a display value | Text uses the display value's unit; the meter follows the display value at rule 7's rate. |
| Level history | A tone that stops shows RMS falling to the floor over the window; a silent input sends the UI nothing; a steady tone stops sending once settled. |
| Spectrum | A 1 kHz sine peaks in the column holding 1 kHz, within one bin; hold keeps the peak for 2 s; a silent input sends the UI nothing; a steady tone stops sending once settled; one sample that is not finite does not spoil the line. |
| Read-only shape preview | [x] The live modulated shape appears only while modulated (`the_live_shape_is_the_sampler_at_the_played_values`, `a_live_position_maps_back_and_rounds`, `no_line_without_a_live_value`, `a_parameter_the_shape_does_not_use_draws_no_line`, `a_parameter_with_no_cell_keeps_its_knobs_value`, `a_hidden_parameter_draws_no_line`, `a_modulated_mode_draws_the_shape_of_the_played_mode`), dashed (`a_live_shape_is_a_thin_dashed_line_over_the_solid_one`), and not where it would be too close to see (`a_line_too_close_to_see_is_not_drawn`). [x] Dynamics draws it in every mode (`dynamics_draws_its_live_curve_in_every_mode`), and a module in a slot on its slot's tile (`a_part_in_a_slot_shows_its_live_shape_on_the_slots_tile`). [x] A frame samples only what shows, and a still value redraws nothing (`a_preview_out_of_scope_is_not_sampled`, `a_frame_moves_only_the_live_shape`). [x] With reduced motion on it moves only at 250 ms boundaries, showing the shape there ([module faces, Reduced motion](module-faces.md#reduced-motion); `with_reduced_motion_a_live_shape_steps_every_250_ms`, `with_reduced_motion_a_held_line_follows_the_knobs`). |
| Curve | Click adds, double-click removes, segment drag bends, Ctrl-drag snaps; wrap and odd symmetry hold their constraint. |
| Step grid | Rows, ring, and keys layouts give the same cell for the same key presses; ring and keys are refused on value lanes. [x] Alt-drag draws values (`alt_draws_a_line_across_the_lane`, `a_draw_fills_the_steps_between_its_ends`). [x] A gate flips at the press and a drag paints a run (`a_gate_flips_on_press_and_a_drag_paints_a_run`); a value drag is relative and stays on its cell (`a_value_drag_is_relative_and_stays_on_its_cell`); a cell of both flips at the release and drags its value past the slop (`a_cell_of_both_lanes_flips_on_release_and_drags_its_value`), showing its pressed fill until then, with a frame for each change (`a_pressed_cell_of_both_shows_until_it_is_a_drag`, `the_pressed_fill_asks_for_a_frame_when_it_changes`, gallery views `step-grid-pressed` and `step-grid-pressed-low`); a chord cell and the column take no press (`a_press_on_a_chord_or_off_the_cells_does_nothing`); a press selects the tile, never moves it, and in learn mode arms nothing (`a_press_selects_the_tile_never_moves_it_and_arms_nothing`). [x] A double-click resets and is one step, and keeps what the cell does not show (`a_double_click_is_one_step`, `a_reset_keeps_what_the_cell_does_not_show`). [x] Escape puts the pattern back and leaves no step (`escape_cancels_a_drag`, `escape_puts_the_slot_back`, `escape_after_no_change_sends_nothing`). [x] A drag reaches the engine once a frame (`a_drag_sends_once_per_frame`). [x] The menu's Reset to default is one step, also in learn mode, and a chord cell has none (`a_cell_s_menu_resets_it`, `a_right_click_on_a_cell_opens_its_menu`). [x] Set value… on a value or both cell, also in learn mode, types its value as one step, rounded to 1% and kept from 0 to 1, and a gate cell's menu has none (`set_value_types_a_cell_s_value_as_one_step`, `set_value_opens_a_field_on_a_value_or_both_cell`, `enter_on_a_cell_s_field_sets_its_value_as_one_step`, `escape_and_tab_close_a_cell_s_field`, `a_cell_s_field_stays_in_learn_mode_and_closes_when_its_cell_goes`). [x] The keys follow the APG grid pattern: Enter goes inside, the arrows and their shortcuts move and stop at the ends, Space and Enter flip or grab, a grab steps by 1%, 0.1%, and 10% as one step, Delete resets, Escape goes out one level, Tab leaves, and learn mode arms nothing (`the_keys_move_between_cells_and_stop_at_the_ends`, `a_move_to_a_shorter_lane_lands_on_its_last_cell`, `a_lane_made_shorter_moves_the_focus_to_its_last_cell`, `space_or_enter_flips_a_gate_once_per_press`, `a_grabbed_value_steps_with_the_arrows_and_the_page_keys`, `a_grabbed_value_stops_at_its_ends`, `on_a_cell_of_both_space_flips_and_enter_grabs`, `delete_resets_a_cell_and_a_chord_cell_takes_the_keys`, `inside_the_grid_takes_plus_equals_and_g`, `escape_goes_out_one_level_a_press`, `tab_leaves_and_enter_comes_back_to_the_same_cell`, `outside_space_and_the_arrows_do_nothing`, `a_move_to_another_cell_ends_the_group`, `in_learn_mode_the_keys_act_and_arm_nothing`, `the_status_line_says_what_the_keys_do`). [x] The grid's ring stands outside it and the cell's ring touches only tile colour (`the_grid_s_ring_stands_outside_it`, `the_cell_ring_touches_only_tile`, `the_cell_ring_shows_inside_only`). [x] A screen reader meets lane groups and cells with their roles, names, places, and summaries, and its actions edit as the keys do (`a_step_grid_is_a_group_of_lanes_and_cells`, `a_grid_of_one_lane_is_one_group_as_long_as_its_lane`, `a_screen_reader_edits_cells_as_the_keys_do`, `focus_on_a_cell_puts_the_keys_inside_on_it`, `a_cell_s_menu_opens_from_the_keys_and_the_reader`, `a_gate_lane_lists_its_steps_on_up_to_eight`, `a_value_lane_counts_values_above_zero`, `a_one_lane_grid_says_its_lane_first`, `a_chord_cell_is_spoken_with_its_lane_and_step`, `a_rest_is_spoken_with_its_lane_and_step`, `a_grab_and_a_let_go_are_announced`, `uncover_gives_the_line_back_to_a_hint_of_the_same_words`). [x] Hover text over a cell, a lane name, and the length mark (`a_cell_hovers_with_what_it_holds`, `a_lane_name_and_a_length_mark_hover`, `a_short_lane_s_mark_names_its_knob`, chord words in `chord_words/tests.rs`); the mark sits in the gap of a short lane only (`a_short_lane_has_a_length_mark_in_its_gap`). [x] The status line says what a press does (`a_cell_says_what_a_press_does`, `the_status_line_says_what_a_press_does`). [x] A busy engine holds the pattern and the undo step, says so after 250 ms in a drag, and gives up on the next edit (`a_click_waits_for_room`, `a_drag_says_it_waits_only_after_a_while`, `a_waiting_value_holds_the_step_until_it_is_sent`, `another_edit_gives_up_a_waiting_pattern`, `save_tries_a_waiting_pattern_once_more`, `an_idle_engine_takes_a_waiting_pattern_in_the_same_turn`, `a_playing_engine_wakes_a_waiting_pattern`). [x] A grid that scrolls: the arrows step, repeat after 400 ms at 100 ms or the reduced 250 ms, the track pages, and the thumb drags in proportion (`the_arrows_step_and_the_track_pages`, `a_held_arrow_repeats_after_a_wait`, `a_held_arrow_repeats_at_the_reduced_step`, `the_thumb_drags_in_proportion`, `the_bar_shows_where_the_view_is`); Shift and the wheel scrolls, on either axis, and falls through where nothing scrolls (`shift_and_the_wheel_scrolls_the_steps`, `shift_and_the_wheel_fall_through_where_nothing_scrolls`); the whole bar row takes the pointer, its arrows are plain triangles, and its marks meet 3:1 on the tile (`the_whole_bar_row_takes_the_pointer`, `the_bar_s_arrows_are_plain_triangles`, `the_grid_s_marks_meet_the_mark_floor_on_the_tile`); Ctrl with an arrow stands for Home, End, and the Page keys, and on one lane the Page keys page the steps (`the_command_arrows_stand_for_home_end_and_the_page_keys`, `the_page_keys_page_the_steps_of_one_lane`); autoscroll starts outside the cells, paints, stops on each end, and steps at 250 ms with reduced motion (`autoscroll_starts_outside_the_cells_and_paints`, `autoscroll_runs_back_and_escape_stops_it`, `autoscroll_steps_at_the_reduced_step`); a key move scrolls to the focus, and a pointer's or a reader's scroll keeps the keys' cell in view, lets go of a grab and says so, and closes the cell's menu (`a_key_move_scrolls_to_the_focus`, `a_pointer_scroll_keeps_the_cell_in_view`, `a_pointer_scroll_lets_go_of_a_grab`, `a_scroll_from_the_app_brings_the_cell_along`, `a_reader_scroll_takes_the_cell_along`, `a_let_go_by_a_scroll_is_said`, `a_scroll_closes_the_menu_of_a_cell_it_hides`), closes an open Set value… field it hides, hands a lane's cell to another lane when its lane has none in view, and is heard as the new cell's name (`a_scroll_that_hides_an_open_field_closes_it`, `a_lane_scrolled_out_of_view_hands_its_cell_to_another`, `a_scroll_that_moves_the_cell_is_heard`); a scrolled grid draws a length mark in view only (`a_scrolled_grid_draws_the_length_mark_in_view`); the Panel pane shares the scroll (`the_pane_shares_a_grid_s_scroll`); only the steps in view have nodes, the lanes say which, and the scrollbar is a slider whose actions scroll and edit nothing (`only_the_steps_in_view_have_nodes`, `the_scrollbar_is_a_slider_of_the_first_step`, `a_grid_that_fits_has_no_scrollbar_node`); the hints end with the wheel's (`the_hints_on_a_grid_that_scrolls`); a scroll builds that grid's picture alone (`a_scroll_builds_only_its_grid_s_picture`); a shorter length clamps the scroll, and New starts at the first step (`a_shorter_length_clamps_the_scroll`, `new_starts_every_grid_at_its_first_step`). On one lane the Page keys stop on the first and the last step (`the_page_keys_stop_at_the_ends_of_one_lane`). [x] The attribute picker is an app list of Value, Chance, Repeat, and Accent, a Tab stop before its grid, one choice per grid, not undone, reset by New and by a double-click, and in learn mode it picks and arms nothing (`the_picker_is_an_app_list_of_the_attributes`, `each_grid_keeps_its_own_choice`, `the_panel_values_show_the_choice`, `a_screen_reader_picks_an_attribute`, `undo_leaves_the_choice`, `new_resets_the_choice`, `tab_goes_from_the_picker_to_the_grid`, `learn_mode_picks_and_arms_nothing`, `a_double_click_resets_the_picker`); the registry refuses a picker with no grid, on a grid with no attributes, a second one, and one that overlaps (`an_attribute_picker_is_no_control`, `the_registry_refuses_each_bad_attribute_picker`); the control channel names it `show:SLOT` (`a_data_widget_shares_its_name_and_round_trips`). [x] The current cell follows a key, a press, a chord cell's press, a reader's Focus, and a scroll, with a count that moves on every move, and New forgets it (`each_grid_keeps_its_cell_and_every_move_counts`, `a_focus_a_key_and_a_press_move_the_current_cell`, `a_reader_scroll_takes_the_cell_along`). [x] The playing step counts from 1: 0 draws no mark and 1 the first column; each lane marks its own cell, one display marks the whole column, a step past the length has no mark, and one out of view rings the scrollbar's arrow at its end; the outline keeps its width on screen; reduced motion moves it at most once a quarter second (`a_playing_display_counts_from_one`, `the_grid_marks_the_step_its_display_plays`, `each_lane_marks_its_own_cell`, `one_display_marks_the_whole_column`, `a_step_out_of_view_rings_the_arrow_at_its_end`, `a_step_falls_in_view_at_an_end_or_nowhere`, `the_outline_keeps_its_width_on_screen`, `reduced_motion_steps_the_playing_step`, gallery views `step-grid-playing` and `step-grid-playing-reduced`). [x] Step attributes: each view takes a lane as its attribute needs and a chord lane stays (`a_view_takes_each_lane_as_its_attribute_needs`, `a_view_reads_its_attribute_from_the_cell`); a chance drags by height, an accent flips at the press, and each edit carries its view (`a_chance_drags_by_height_and_a_click_does_nothing`, `an_accent_flips_on_a_press`); an edit and a reset write the shown attribute alone (`an_edit_writes_the_attribute_its_grid_shows`, `a_reset_brings_back_the_shown_attribute_alone`, `the_menu_resets_the_shown_attribute`); a repeat moves by whole stops, with the keys and the reader (`a_repeat_moves_by_whole_stops`, `the_keys_move_a_repeat_by_whole_stops`), and is typed as a whole number (`set_value_types_a_repeat_as_a_whole_number`); the menu follows the view (`a_cell_s_menu_follows_the_shown_attribute`); the words, roles, and ranges a reader meets, and the chord lane's sentence (`a_cell_says_its_attribute`, `a_cell_is_the_attribute_its_grid_shows`, `a_screen_reader_edits_the_shown_attribute`); an off gate draws faint with a tick, and the Value view ticks one that holds attributes (`an_off_gate_shows_its_attribute_faint_with_a_tick`, gallery views `step-grid-ticks`, `step-grid-chance`, and `step-grid-accent`); both colours meet the mark floor on the tile (`canvas.controls.cell_faint` and `cell_tick` in the floors). |
| Waveform | The outline is built once per buffer change; markers set their parameters; frames draw the strip and the current frame. |
| Larger view | Opens from the corner mark, Ctrl+Enter, and (waveform) double-click; edits in it show on the tile at once; Escape closes it. |

## Out of scope

- Themes, skins, and custom images (FR-PANEL-06, FR-PANEL-07).
- The panel editor ([#76](https://github.com/brylie/LoomDSP/issues/76)). It places these widgets; it does not change how they work.
- The format of module data in the patch file, and how it reaches the engine. That is the [module data](module-data.md) specification ([ADR-0032](../adr/0032-module-data-in-typed-slots.md)). This document only names the four data kinds (curve, pattern, buffer, and notes) and their limits.
- Touch gestures.

## Settled in review

Settled with the maintainer on 2026-11-01 ([#278](https://github.com/brylie/LoomDSP/issues/278)):

- **Larger view:** a corner mark opens an overlay editor ([Larger view](#larger-view)).
- **Typing a value:** on every one-number widget ([Typing a value](#typing-a-value)).
- **Snap on a curve:** hold Ctrl (Cmd); the module sets the grid, which follows the bar for curves over bars ([Curve](#curve)).
- **Live shape under modulation:** drawn as a dashed line ([Read-only shape preview](#read-only-shape-preview), [Curve](#curve)).
- **Select list type-ahead:** yes, in every open list, so a short list behaves like a long one ([Select list](#select-list)). Corrected on 2026-11-03 from "for lists that scroll".
- **Keys layout:** cell names are display texts the module publishes; the root is a bar under the key ([Step grid](#step-grid)).
- **Widget sizes:** the listed sizes are starting sizes, tuned with [#120](https://github.com/brylie/LoomDSP/issues/120).
- **Slow history of a display value:** a long time window on the scope, fed by display values instead of audio samples, specified when a module first needs it. The RMS history of a signal is the [level history](#level-history).

## Open points

Deferred on purpose, each with the moment it will be decided:

- **Handles bound to parameters on a curve.** An ADSR shape could have handles that set its times and levels directly. Decide after the read-only shape preview has been used for a while. **With M2.5**: handles bound to parameters are a [face](#face)'s, on the response curve first ([module faces](module-faces.md)); an ADSR's handles come with the transfer curve face, which is not in M2.5, so this point stays open for the curve widget until then.
- **Matrix as data or as parameters.** Decide in the matrix module's own spec (MT-ROUTE-04).
- **Tunings with more than 64 notes per octave.** Wait until someone asks.
- **A stereo mode on the spectrum** that shows both sides. For now it shows their mean. Decide when someone needs to compare the sides.
- **Polar views** on the XY scope and the XY pad. Decide when the spatialiser (MT-FX-10) is designed.
