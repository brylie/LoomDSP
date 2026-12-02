# Module Faces Specification

What a module tile shows between its ports and its controls, so a player can see how the module works, not only its values. Twelve face archetypes cover the whole catalogue. Each archetype is specified once here: what it draws, what can be dragged, when it redraws, what a screen reader hears, and how it looks with motion reduced.

- **Kind:** living specification.
- **Status:** Agreed, 2026-11-27, with ADR-0053. Nothing here is built yet: M2.5 builds the response curve ([#946](https://github.com/brylie/LoomDSP/issues/946)), then the number line and the phase ring ([#947](https://github.com/brylie/LoomDSP/issues/947)). **Agreed at the M2.5 plan sign-off** (2026-11-30): [A face on a tile](#a-face-on-a-tile), [A face as a panel widget](#a-face-as-a-panel-widget), the new wording of rule 1, [Modes](#modes), [The response curve's handle](#the-response-curves-handle), [Spectrum's face](#spectrums-face), [The band](#the-band), [Reading a face's whole state](#reading-a-faces-whole-state), [Reduced motion](#reduced-motion), [Divide near zero](#divide-near-zero), [Which phase ring is which](#which-phase-ring-is-which), [Handles on the number line and the phase ring](#handles-on-the-number-line-and-the-phase-ring), [One voice](#one-voice), steps 5 and 6 of [Choosing a face for a new module](#choosing-a-face-for-a-new-module), rule 8, the new wording of rules 2, 3, and 7 and of the Continuous redraw policy, and the acceptance criteria marked M2.5. The technical design beside them is Agreed at the same sign-off: the face's data, where its live values come from, its lookups, its frequency axis, and its nodes in [A face as a panel widget](#a-face-as-a-panel-widget), the face as a stop, the handle as a target, their rings, the hidden handle, and the WAI-ARIA departures in [A face as a focus stop](#a-face-as-a-focus-stop), how S is built and checked by ear, how a phase ring steps under reduced motion, how Divide's counts are kept, and open point 13. The Curve module's docked editor is not in M2.5. Questions still open are under [Open points](#open-points).
- **Decision behind it:** [ADR-0053](../adr/0053-module-anatomy-and-face-archetypes.md) (module anatomy and face archetypes), with [ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md) (a face handle steps as its knob twin), building on [ADR-0013](../adr/0013-modules-carry-their-own-panel.md) and [ADR-0025](../adr/0025-one-design-language-and-derived-panels.md). Colours: [ADR-0052](../adr/0052-signal-colour-and-shape.md).
- **Use case and requirements:** FR-CANVAS-10, FR-CANVAS-11, FR-CANVAS-14 (faces), FR-PANEL-09, NFR-UX-01, NFR-UX-03, NFR-UX-06 (a face's spoken line), NFR-UX-08 (floors), NFR-UX-09 (reduced motion), NFR-PERF-04.
- **Builds on:** [visual system](visual-system.md#module-anatomy) (anatomy, colours, shapes, text tokens), [panels](panels.md) and [panel widgets](panel-widgets.md) (controls, read-only shape previews), [UI layer](ui-layer.md) (custom elements, section 9; the accessibility tree and its 250 ms cap, section 7, rule 7; regions, section 6, rule 7), [telemetry](telemetry.md).
- **Research:** [UI redesign canvas](../research/2026-11-ui-redesign.md), the Faces and Face spec boards.
- **Background:** the explainers [Reading a module face](../learn/reading-a-module-face.md) and [Reduced motion](../learn/reduced-motion.md) (planned, written with [#946](https://github.com/brylie/LoomDSP/issues/946)).
- **Issues:** [#946](https://github.com/brylie/LoomDSP/issues/946) (the foundation and the response curve), [#947](https://github.com/brylie/LoomDSP/issues/947) (the number line and the phase ring), [#950](https://github.com/brylie/LoomDSP/issues/950) (values for each voice), [#951](https://github.com/brylie/LoomDSP/issues/951) (the other nine faces), [#952](https://github.com/brylie/LoomDSP/issues/952) (the Curve module and its docked editor).

## Goal

A module's controls say what is set. Its face says what that means: which frequencies pass, where a cycle is, what adding does. Principles 11 and 13 ask for this. Principle 12 asks that a player learns it once, so faces come from a small set of archetypes shared across families: Multiply and Compare both show "what happens to a signal over time", so both use the time trace.

## Behaviour

### Redraw policies

| Policy | Meaning |
|---|---|
| Never | Redraws only when the patch structure changes. |
| On change | Redraws when a parameter changes, or an input crosses a display step. Near-zero cost at rest. |
| While playing | Moves only while the transport runs or a gate is high. Still otherwise. |
| Continuous | Moves every frame, within the shared frame budget below. Off screen, or farther out than the default zoom ([visual system](visual-system.md#level-of-detail)), it falls back to On change. |

### The archetypes

Module names are the built modules' labels, or the catalogue's working names for planned ones. "Build first" marks the three to build before the rest.

| Face | Used by | Draws | Drag | Redraw | Screen reader hears, and when | Reduced motion |
|---|---|---|---|---|---|---|
| **Response curve** (build first) | SVF, Ladder, One-Pole, EQ, Crossover, Spectrum | Magnitude on a log-Hz axis with an octave grid; a cutoff handle; a pink band for how far the inputs move the cutoff now | Cutoff along x; resonance or gain along y | On change. The band's edge moves While playing when the cutoff input is patched or an assignment moves the cutoff ([The band](#the-band)). Spectrum is Continuous. | "SVF: Lowpass and bandpass. Cutoff 1.2 kHz, resonance 0.40. Cutoff input moves the cutoff 1.2 to 1.8 kHz." Name and settings always; the sweep range while focused, at most every 250 ms. Spectrum: "Spectrum. Peak at 220 Hz, minus 12 dB." The peak at most every 250 ms ([Spectrum's face](#spectrums-face)). | The band is the range over the last second, as a still shape. No moving edge. Spectrum: a still snapshot, refreshed once a second and labelled with its age, as the scope's. |
| **Number line** (build first) | Add, Subtract, Divide, Scale, Clamp, Constant, Level Constant, Pitch Constant, Convert, Macro, Quantizer | An axis in the port's units; dots for the inputs and the output; arrows for adding; brackets for limits | Offset, limits, the constant's value | On change, in any transport state, for settings, the equation, and the dots for inputs. | "Add. A 0.64 plus B minus 0.58 plus offset 0.10 equals 0.16." The equation on focus, then at most every 250 ms while it changes. | Dots step every 250 ms; the equation text carries the values. |
| **Phase ring** (build first) | Phase, Phase Reset, Phase Reverse, Phase Scale, Phase Shift, Phase Trigger, Phase Wrap and Fold, Clock, Transport, Euclidean Rhythm, Euclidean Rings, Coupled phases | A track ring, an arc from 0, and a hand. Phase modules: the outer ring is the input, the inner ring the output. Event modules: marks on the ring | The hand, for shift or rotation; on Phase Shift, the orange arc between its hands. No scroll gesture ([Handles on the number line and the phase ring](#handles-on-the-number-line-and-the-phase-ring)) | While playing | "Phase Scale, 3 over 2. Input 0.37, output 0.56. Both meet at 0 every 2 bars." Ratio and meeting point always; positions while focused, at most every 250 ms. | The hand steps instead of sweeping, and the arc fills in steps: once per beat while the transport runs and drives the ring, every 250 ms otherwise ([Reduced motion](#reduced-motion)). |
| **Waveform** | Sine, Saw, Triangle, Pulse, Noise, LFO, Scope | One cycle of the shape at the current settings; a dot at the current phase | Pulse width, shape handles | On change. The phase dot is While playing; Scope is Continuous. | "Saw, 3 voices: C4, E4, G4. Level minus 2 dB." On focus, and when the voice list changes. | No phase dot. Scope shows a still snapshot, refreshed once a second and labelled with its age. |
| **Time trace** | Multiply, Compare, Slew, Sample and Hold, Random, Bounce, Fractal noise | The last few seconds: input faint, output bright, thresholds dashed | Thresholds and times on the trace | Continuous. Decimated to the face's width in pixels. | "Compare. Gate high. A crossed B 3 times in the last 2 seconds." Gate state on change while focused; counts on request. | No scrolling: a snapshot that refreshes each second, labelled "1 s ago". |
| **Transfer curve** | Envelope, Amplifier, Dynamics, Crossfade, Curve, Shaper | The input-to-output curve, or the contour a gate starts; one dot per active voice. For Curve, the input is its phase: the value over the whole phase span (16 bars, say), drawn left to right, with a white playhead. It is the same picture as any transfer curve whose input is a phase, never an x-to-y shaper of a signal | Breakpoints; threshold and ratio | While playing. The curve is On change; only the voice dots move. | "Envelope ADSR. Attack 4 ms, decay 180 ms, sustain 0.40, release 220 ms. 3 voices: C3 decay, E3 sustain, G3 sustain." Settings on focus; voice stages when they change, at most every 250 ms. | Voice dots hidden; a voice table below the face carries the stages. |
| **Event lanes** | Chance, Clock Divide, Logic, Memory, Selector, Button, Shift register, Automaton, Polymeter | Gate blocks and trigger ticks per lane; a lamp per output | Chance per lane, counts, selection | While playing. A lamp holds at least 100 ms, so a one-sample trigger is visible. | "Clock Divide by 3. Count 2 of 3." The count while focused and changed, at most every 250 ms. | A lamp holds for 250 ms after each event, with no fade, at any tempo and with the transport stopped; one that fires again within the hold stays lit. No flashing. |
| **Voice lanes** | MIDI Note, Voice Assigner, Voice Merge, Voice Split, Voice Spread, Markov, Phrase, Fugue | A row per voice or playhead: note, gate, level. Unused voices are dim | A per-voice offset (Voice Spread) | On change: note events, and changes to a per-voice offset or level | "3 of 8 voices: C4, E4, G4." When the held notes change, while focused. | No change needed: nothing moves between notes. |
| **Levels** | Mixer, Level Meter, Audio In, Audio Out, Join, Split, MIDI Controller | Peak and average meters in dB beside faders; mute state | Faders; a click mutes | Continuous for the meters; the fader is On change | "Mixer. Saw minus 3 dB, Pad minus 6 dB muted, Drums 0 dB. Out peak minus 9 dB." Fader values on focus; meter values on request. | Meters keep their ballistics, as on every panel: a meter's bar is information, not decoration ([Reduced motion](#reduced-motion)). A level history beside one takes the still snapshot. Faders and mutes move only when set. |
| **Taps** | Delay Line, 1-Sample Delay, All-Pass | Stems along a time axis in ms and beats; faded stems for feedback repeats | A tap along the time axis | On change. An optional playhead is While playing. | "Delay 375 ms, a dotted eighth. Feedback 0.50, 6 repeats above minus 60 dB." On focus and on change. | No playhead. |
| **Structure** | Patch Input, Patch Output, the seven slot roles, a closed sub-patch | Boundary rails with port names; dashed slots with their role; a small map of what is inside | A module from the browser into a slot | Never | "Voice sub-patch. Inputs Pitch, Gate. Output Out. Filter slot: Ladder. Envelope slot: empty, passes through." On focus. | No change needed. |
| **State space** | Attractor, Pendulum, Brownian, Voronoi field, Iterated map, Escape-time fractal, XY Scope | The system's state as a point in a plane, with a trail or the shape it lives on | The probe or the start point | Continuous. A fixed trail length; still backgrounds (a fractal, an attractor's cloud) are cached and redrawn On change. | "Lorenz attractor, left wing. X minus 0.40, Z 0.53." Wing or cell changes while focused; values on request. | Trail frozen; the point steps every 250 ms over the cached shape. |

### Choosing a face for a new module

1. Ask what a player checks first: where in a cycle, which frequencies, which value, or which events.
2. Take the archetype that answers it. Add a thirteenth only when none can, by a new decision (ADR-0053).
3. Put the main control on the face as a handle, and keep the same control as a knob.
4. Write the face's screen-reader line first. If it is hard to say, the face is doing too much.
5. Say how each handle moves from the keyboard: its twin, and its keys, which are the twin's (rule 1).
6. Write its reduced-motion form before drawing it: what steps, and what becomes a still picture or text (rule 3).

These steps are part of the [checklist for a new module](visual-system.md#checklist-for-a-new-module).

### Rules

1. **Every handle has a knob twin.** A handle on a face edits a parameter that also has a control on the tile. Dragging is a shortcut, never the only way. A focused handle moves exactly as an arrow on its knob twin does, and Shift is finer ([ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md), which supersedes ADR-0053's "one display step, and ten with Shift"; [open point 1](#open-points)). *Why:* a pointer gesture must have a keyboard path (NFR-UX-01, WCAG 2.2 SC 2.5.7), and a player who learns the knob already knows the handle.
2. **A face's accessible name is stable: its module, its kind of face, and its mode** where the module has one, such as "SVF response curve" or "Ladder response curve, 24 dB slope": the mode is its choice's name, then its parameter's label, as "Crossover response curve, Three bands". Its settings and live values are its description, never its name, so a value that moves never renames the node. A screen reader reaches the face and reads the name, then the description: together they are the spoken line of the table, and the table's "Name and settings always" means both are read on focus. For short, the lines in this spec leave out the kind of face: "SVF: Lowpass and bandpass. Cutoff 1.2 kHz" is read "SVF response curve. Lowpass and bandpass. Cutoff 1.2 kHz", the responses named by their ports' labels. While a screen reader is active, every face on screen keeps its description and its live value nodes current, focused or not, at most every 250 ms and only when they changed ([UI layer](ui-layer.md), section 7, rule 7). Live values never go through a live region. The table's "when" column says what a face announces when it has focus. S on a focused face puts its full live state in the status line, once per press ([Reading a face's whole state](#reading-a-faces-whole-state)). *Why a stable name:* a screen reader may read a name again each time it changes, so a name that holds a moving value would talk over the music, and a stable name is how a player finds the face again. *Why the status line:* it is the one place a screen reader speaks text it was not moved to, other than a live region ([UI layer](ui-layer.md), section 7, the role table), and one line for one key press cannot talk over the music. *Why:* a live region on a moving face would talk over the music and every other announcement.
3. **Reduced motion: nothing sweeps, scrolls, or flashes.** Moving marks step: a phase ring's hand once per beat while the transport runs and drives it, and every other moving mark every 250 ms; traces and the other displays that move on their own become still snapshots, refreshed once a second and labelled with their age; and lamps and trigger lights hold for 250 ms instead of flashing ([Reduced motion](#reduced-motion)). The sound never changes with this setting. *Why:* WCAG 2.2, SC 2.2.2 (Pause, Stop, Hide, level A) asks for a way to stop what moves on its own, and this setting is that way; it also serves SC 2.3.3 (Animation from Interactions, level AAA), beyond the AA we aim for.
4. **Colour follows ADR-0052.** White inside a face marks only what is happening now: the playhead, the sounding note, the live point. A face never draws a white outline, because a white outline means a selected module or cable. Orange marks only what can be dragged or typed. Pink marks only modulation acting on a parameter. A curve, trace, or ring takes the colour of the signal type it shows. Lamps use the light colours, never white or a signal colour. Marks are at least 3:1 against the face.
5. **One shared frame budget.** Moving faces share one animation tick, at most 30 fps, and a fixed slice of each frame, and step down when they miss it. The budget covers every moving element, so it is [ui-layer.md](ui-layer.md#3-change-and-cost-model), section 3, rule 9. A Continuous face is one that asks for frames under that rule.
6. **Faces read bounded telemetry.** A face that shows live values reads display values or probes through the existing queues, and never wakes an idle or hidden panel ([telemetry](telemetry.md)).
7. **Level of detail** follows the three steps of the [visual system](visual-system.md#level-of-detail). Farther out than the default zoom, a face shows only its main mark and redraws only on change. At the header-and-jacks step, a tile draws no face (FR-CANVAS-11).
8. **A number that moves keeps its place.** A number a face shows that changes while the patch plays uses tabular figures, one fixed format for each unit, and a box of fixed width, and a value that can be negative always shows its sign. *Why:* a number whose width changes makes the text beside it jump, and a sign that comes and goes hides a crossing of zero.

### A face on a tile

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#946](https://github.com/brylie/LoomDSP/issues/946)).

- **A face is a panel widget** (ADR-0013). It fills its area of the panel's grid, as any widget does. On a tile it sits between the ports and the controls ([visual system](visual-system.md#module-anatomy), ADR-0053). *Why:* tiles, a sub-patch's derived panel, and later front panels share one panel model (FR-PANEL-09), so a face needs no second system to appear there.
- **Its well.** A face draws on the face well surface ([visual system](visual-system.md#surfaces)).
- **Minimum sizes,** at 100% zoom:

  | Face | Minimum size |
  |---|---|
  | Response curve | 120 × 48 px |
  | Number line | 120 × 32 px |
  | Phase ring | 48 px across with one ring; 72 px with two |

- **Given less room than its minimum,** a face shows its spoken line as text in its area instead of its picture. *Why:* a picture too small to read still costs drawing, and the words say the same. The text:
  - wraps inside the face's area, and is never smaller than `SMALL` at 100% zoom;
  - starts with the name and the mode, which are never cut;
  - when it does not all fit, drops the live values first, then the settings, from the end, and ends with "…" where it was cut;
  - shows in full in the face's hover text, and a screen reader always gets the whole line, as from a drawn face (rule 2).
- **Ladder's and EQ's responses** are drawn by their response curve faces, not by read-only shape previews ([panel widgets](panel-widgets.md#read-only-shape-preview)), so no module draws its response twice (navigator, 2026-12-02).

Which built modules use each of the faces M2.5 builds:

| Face | Built modules |
|---|---|
| Response curve | SVF, Ladder, One-Pole, EQ, Crossover, Spectrum |
| Number line | Add, Subtract, Divide, Scale, Clamp, Constant, Level Constant, Pitch Constant, Convert, Macro |
| Phase ring | Phase, Phase Reset, Phase Reverse, Phase Scale, Phase Shift, Phase Trigger, Phase Wrap and Fold, Clock, Transport, Euclidean Rhythm |

That is 26 of the built modules. All-Pass sets a time and a gain, and its magnitude is flat at every frequency, so a magnitude curve would show nothing: it takes the taps face, which draws a time. The taps face is one of the nine that [#951](https://github.com/brylie/LoomDSP/issues/951) builds, so All-Pass has no face in M2.5.

### A face as a focus stop

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#946](https://github.com/brylie/LoomDSP/issues/946), [#947](https://github.com/brylie/LoomDSP/issues/947)).

- **Every face is one focus stop in its tile,** between the ports and the controls, in the tile's reading order ([visual system](visual-system.md#module-anatomy)). Tab reaches it before the controls, because it sits above them ([panels](panels.md#focus-order)). *Why:* anything S can read can take focus.
- **With one handle,** the arrows move it, as on an XY pad. **With several,** the face has an inside: Enter goes in, the arrows move between handles, and a grab moves one, as on every composite widget ([panel widgets](panel-widgets.md#shared-rules), rule 4). **With none,** such as Divide's, the face is still a stop: it says its line, and S reads its whole state.
- **Every face's focus, its own and its handles', is a real stop of the canvas.** Tab and Shift+Tab reach the face in the tile's order, a press on a handle treats the focus as a press on its knob twin treats the twin's, with no ring, since the canvas rings keyboard focus only, and a screen reader's Focus on the face's node or a handle's slider moves the canvas's focus there. A face that holds the focus holds the canvas's keys, as a focused control does, and everything that says what has the focus says the face's name, or the handle's, where it would say a control's. A test tabs from a tile's last port to its face and on to its first control, and presses a handle.
- **A handle is a hit target.** A press within a handle's target, at least 24 px across, takes the handle, ahead of the tile under it, and a drag from there moves the handle's parameters, as [How a handle moves](#a-face-as-a-panel-widget) says; the hover text names the handle's parameter and value, as a knob's does. A press on the face away from every handle is the tile's: it selects the tile, and a drag moves it, as on a read-only shape preview ([panel widgets](panel-widgets.md#face)), and a double-click there is the face's own where its archetype gives one, as Divide's reset is. A test drags SVF's handle and checks that the cutoff and the resonance move by their twins' mappings and the tile does not move, and drags the face beside the handle and checks that the tile moves.
- **Its rings never cross a neighbour** (accessibility, plan review round 2). A focused face draws its focus ring inside its own area, the outer edge 2 px in from the area's edge, so the ring never covers the port rows above it or the controls below. A focused handle's ring, 2 px outside the handle with a 2 px gap, is kept inside the same line: each face keeps its handles a margin in from its edges (`faces.handle_margin`: the handle's half size, the ring's gap and width, and the 2 px), so at 100% a handle at the end of its axis, such as One-Pole at 1 Hz, still has its whole ring inside the face. Farther out, where the ring's screen-pixel width ([visual system](visual-system.md#selection-and-focus), On screen at every zoom) is wider than that margin on screen, the ring is moved in to stay inside the area, as far as the area allows. A test focuses the face and each handle at each end of its axis, at 100% and at the default zoom, and checks that every ring lies inside the face's area less 2 px.
- **A handle's name is its parameter's label and the word "handle":** "Cutoff handle". Two nodes for one parameter never share a name, so a screen reader user tells the handle from its knob twin.
- **A handle a mode hides hands its focus to the face**. When a mode change hides the handle that has focus ([Modes](#modes)), focus moves to the face itself, the tile's stop, and the key that arrives next is used up there, as a knob a mode hides gives up the key meant for it today. A face whose last handle a mode hides keeps its stop. *Why:* focus is never on something that is not drawn, and the face is the nearest part that still is.

**The WAI-ARIA patterns, and where a handle departs from them**. Each axis of a handle is a slider node, as the APG's [Slider](https://www.w3.org/WAI/ARIA/apg/patterns/slider/) pattern describes, and a face with several handles is a group of sliders, as its [Slider (Multi-Thumb)](https://www.w3.org/WAI/ARIA/apg/patterns/slider-multithumb/) pattern describes. Each node has its value, minimum, maximum, and its value as text with its unit. A handle departs from the patterns in these ways, each with its reason:

| The pattern | A handle | Why |
|---|---|---|
| Home and End set the minimum and maximum; Page Up and Page Down take a larger step | Not the handle's: they go on to the canvas, as from a focused knob ([The response curve's handle](#the-response-curves-handle)) | A handle answers the keys its knob twin answers, and a knob takes none of these today |
| Right and Up both increase the one value | On a handle with two axes, Left and Right move one parameter and Up and Down the other | The face is a plane: x is frequency and y resonance or gain, as on an XY pad |
| Each thumb of a multi-thumb slider is a Tab stop | The face is one Tab stop; Enter goes inside, and the arrows move between its handles | A tile with a dozen handles would otherwise take a dozen Tab presses to pass ([panel widgets](panel-widgets.md#shared-rules), rule 4, as every composite widget does) |
| Says nothing of Shift | Shift is 10 times finer, as on the twin | One meaning of Shift on every control ([ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md)) |

The fast way to an exact value is not on the handle: a player types it on the twin (Enter on the focused knob opens its value field, [panel widgets](panel-widgets.md#shared-rules)), and a screen reader sets it with SetValue on the handle's slider, which takes the value in the twin's units.

### A face as a panel widget

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#946](https://github.com/brylie/LoomDSP/issues/946), [#947](https://github.com/brylie/LoomDSP/issues/947)). The widget's gestures are in [panel widgets](panel-widgets.md#face).

**The descriptor names its face in its panel** (ADR-0053: "as it names its panel"; ADR-0013's one panel model). A face is a widget of the panel, so a module names its archetype once, in that widget, and `ModuleDescriptor::face()` reads it from the panel. There is no second field to keep in step.

```rust
// loom-core, descriptor/face.rs: plain static data, like PortSpec and ParamSpec.
pub enum FaceKind { ResponseCurve }                             // non_exhaustive: #947's and the other nine join as they are built
pub struct FaceSpec {
    pub kind: FaceKind,
    pub handles: &'static [Handle],
    pub reads: &'static [&'static str],                         // display values it shows: only what no port carries; at most one until #947
    pub mode: Option<&'static str>,                             // the choice parameter that is the module's mode, which ends the face's name
    pub draws: FaceDraw,                                        // what its archetype needs from the module
}
pub struct Handle { pub along: &'static str, pub across: Option<&'static str> }  // parameter names
pub type Magnitude = fn(&[f32], usize, f32, f32) -> f32;        // parameters, response index, frequency in Hz, sample rate -> dB; NaN: not there in this mode
pub enum FaceDraw {
    ResponseCurve {
        responses: &'static [&'static str],                     // the outputs that have a response, in output order
        magnitude: Magnitude,
        range_db: [f32; 2],                                     // the axis's dB range, bottom and top: part of the picture, not a token
        every_response: bool,                                   // draw every response the mode has (Crossover), or each patched output's (SVF)
    },
    Measured { output: &'static str },                          // Spectrum: the output whose spectrum probe it draws
}
// WidgetKind::Face { face: &'static FaceSpec, width: u8, height: u8 }, placed with Widget::face(x, y, width, height, &SVF_FACE).
```

`along` is the archetype's main axis: frequency on the response curve, the value on the number line, the turn of the phase ring's hand. `across` is the second axis, such as resonance on the response curve. A magnitude of NaN means the response is not there in the module's mode, as Crossover's mid band with two bands, so the face does not draw it. The filters' range is −48 to +24 dB and EQ's ±24 dB. The number line's and the phase ring's arms join with #947. The shape of the data is what this spec fixes: one static spec per face, named by the panel's widget, with pure functions that run on the control thread when a parameter changes, as a shape preview's sampler does ([panel widgets](panel-widgets.md#read-only-shape-preview)).

- **A magnitude for each output.** `magnitude` answers for one response at a time, by its index in `responses`, so SVF gives four curves (Lowpass, Bandpass, Highpass, Notch), Crossover one for each band, and Ladder, One-Pole, and EQ the outputs they have ([SVF's responses](#the-response-curves-handle)). It is called only for the responses the face draws.
- **Spectrum measures, it does not compute.** Its face draws the spectrum of the output it names, from the same spectrum probe the Spectrum widget uses today ([telemetry](telemetry.md)), on the same frequency axis as every response curve. The face takes the Spectrum widget's place on that module's panel, so the module does not draw its spectrum twice; the Spectrum widget stays for any other panel. A probe exists only while the face is on screen and drawn, as for a meter today ([panels](panels.md)). Today the app finds the output a probe widget watches from that widget's `bind` (`Widget::spectrum(x, y, "out")`); a face binds nothing (below), so one function, `Widget::probed_output()`, gives a probe widget's `bind` and a measured face's `output`, and the code that places probes reads that, never `bind`. The control channel names the face as `face`, as its UI ID does, not as a display (`display:` finds only widgets that bind a name).

**Where a face's live values come from** (architecture, plan review round 2). A value a port carries is read from a probe ([telemetry](telemetry.md)), and a display value is only for what no port carries. So a number line's dots and a phase ring's hands read:

| What the face shows | Where it comes from |
|---|---|
| An output: the number line's output dot, a ring's output phase, the phase of Phase, Clock, and Transport | A probe on that output |
| A patched input: an input's dot, a ring's input phase | A probe on the output its cable comes from, so a face that draws an input never asks its module for it |
| An unpatched input with a fixed normal: every number line module's inputs, such as Add's B at 0 and Divide's B at 1, and Phase Wrap and Fold's In | Its normal, from the descriptor (ADR-0043), with no probe |
| An unpatched input whose normal moves: the bar phase that Phase Reset, Phase Reverse, Phase Scale, Phase Shift, Phase Trigger, and Euclidean Rhythm read | A probe on the bar phase the engine makes for inputs that read it (below) |
| What only the module knows: Divide's two counts, Euclidean Rhythm's step in Clock mode, and the response curve's band (SVF's, Ladder's, and One-Pole's `cutoff`, [The band](#the-band)) | Display values: `guards` and `clips` ([Divide near zero](#divide-near-zero)), `step` (Euclidean Rhythm, the step it is on, counted from 1; [Which phase ring is which](#which-phase-ring-is-which)), and `cutoff` |

- **The probe's reading.** A dot needs a signed value at one instant, and a ring a phase at one instant, but a `Meter` probe's reading gives the peak and the RMS of a block, which have no sign and no phase. So each `MeterReading` also carries the block's last sample, `last`, voice 1 (or the left side of a stereo port), signed, as it is in the buffer: one more number in a message the engine already sends once per block per probe, so a face costs the queues no more than a meter does. A `Scope` probe would give the same value at about 750 messages a second per probe. Probes never change the sound, and their readings are per block, as every reading is ([telemetry](telemetry.md), rules 6 and 7).
- **A probe on the transport's phases.** An unpatched phase input reads the transport's bar phase, which no output carries: the engine fills one buffer with it, and one with the beat phase, for the inputs whose normal each is, and the compiler makes each only when some input reads it. A probe may name one of these two buffers instead of an output, and while one does, the compiler makes it. A probe on the beat phase tells the face when a beat falls, for reduced motion: the beat phase wraps once per quarter-note beat ([Reduced motion](#reduced-motion)).
- **Only while drawn.** As for a meter, a face's probes exist only while it is on screen and drawn at Full or Reduced, and the app keeps one probe of each kind per output, so a face and a meter on one output share it ([telemetry](telemetry.md), open points).
- **The count fits.** A module publishes at most `MAX_DISPLAYS` (4) display values, which the registry checks for every module, and a face's `reads` are among them, so a face never needs more: SVF, Ladder, and One-Pole publish one, Divide two, and Euclidean Rhythm one. A test checks the face's reads against the module's display values and their count against `MAX_DISPLAYS`.

**A face is not a control.** `WidgetKind::Face` is not `Widget::is_control()`, `Widget::binds` is false for every name, and `Widget::params()` gives nothing. Its parameters are reached only through `Widget::handles()`, which gives each handle's `along` and `across` names. So every lookup of "the control for a parameter" finds the knob twin and never the face: MIDI learn and its arming, modulation drops, the inspector's rows, the matrix, a sub-patch's exposed controls (`surface.rs`), the control channel's `set` and `locate` (`control/run.rs`), and the display lookups that take the first widget that is not a control (`targets.rs`), since `binds` is false for a face. *Why:* two widgets for one parameter would make every lookup by name pick one by position, and a lookup that picked the face would put a value, an arming ring, or a focus on a widget with no value field. Being a focus stop is apart from being a control: the canvas's focus holds a face, and a handle's axis inside it, as kinds of their own, so the code that drops a focus on a widget that is not a control (`focus_keys` in `loom-canvas/src/input/panel_input.rs`) keeps a face's.

**The registry checks it** (`ModuleDescriptor` validation, with the panel's other checks):

- A panel holds at most one face.
- Each handle's parameters are the module's own, mapped one-number parameters (no whole number, no choice), and no parameter is on two axes.
- **Each has a twin:** a knob, fader, or number widget bound to the same parameter on the same panel, or one piece of a range control bound to it, as Clamp's Low and High are the two pieces of its range (navigator, 2026-11-30). So rule 1 is checked for every descriptor, and the registry test the criteria ask for is the descriptor tests over every built-in module.
- Each value the face reads is one of the module's display values, and the module's display values, the face's among them, are at most `MAX_DISPLAYS`.
- The archetype's own rules: a response curve's `along` parameter is in Hz, so the face can place it on its frequency axis; a response curve names at least one response, and a measured face an output of its module; a number line's handles have no `across`.
- **On a module's own panel, no control sits above the face,** so every tile reads header, ports, face, controls (ADR-0053). A front panel (FR-PANEL-01) may place it anywhere.

The minimum sizes are pixels at 100% zoom, which `loom-core` does not know. So the size check is a test in `loom-app`, which has both the descriptors and the style definition: every built-in face's area, in grid units times `canvas.grid`, is at least its kind's minimum (`loom_style::floors`).

**Its place on a tile.** The face takes its grid area like any widget. A handle's axis is shown exactly while its twin is: a mode that hides the twin (ADR-0030) hides the axis, and a handle with no axis left is not drawn and is no focus stop; if it had focus, the face takes it ([A face as a focus stop](#a-face-as-a-focus-stop)). So the face needs no condition of its own, and [Modes](#modes) holds by construction.

**The frequency axis.** Every response curve face, and Spectrum's, draws on one axis: 20 Hz at its left end to 20 kHz at its right, by the logarithm of the frequency, with an octave grid. The axis, and so the curve, the grid, and each handle's x, spans the face's area less `faces.handle_margin` on each side, and its y range spans the height less the same margin, so a handle at either end of the axis sits where the curve draws that frequency and keeps its ring inside the face ([A face as a focus stop](#a-face-as-a-focus-stop)). The axis is a behaviour constant of the face's code, not a token, because it says what the picture means. A handle's x is its `along` parameter's value in Hz placed on that axis, not the twin's mapped position, so faces with different parameter ranges read alike: EQ's low cut (10 Hz to 1 kHz) and its mid frequency (40 Hz to 16 kHz) sit where their frequencies are. A value outside the axis puts the handle at that end, as One-Pole's lowest cutoff, 1 Hz, does, and the handle's value still says the real frequency (designer, 2026-11-30, F8). A test places SVF at 1 kHz at its log position and One-Pole at 1 Hz at the left end of the axis, inside the margin.

**Drawing.** Each archetype is a renderer in `loom-canvas` (`face/` and a file per kind), on the canvas's existing primitives: rounded boxes for the well and the handle, the scope trace's clipped segments for a curve, arcs for rings, and text in the paint list. The face draws in its well, `surfaces.face_well`, cut to its area. Its still picture (a curve from the parameters) is built when the parameters, the patched outputs, or the sample rate change, cached on all three, in the control buffer, as a shape preview is, and never per frame. The response curve's band is in the control buffer too, behind the curves it tints: it is a live value, rebuilt only when it changes, with the exact compare and 100 ms cap of a readout, never per frame, so the frame budget skips it. Its other moving marks (a dot, a hand, #947) are built from the live values in the overlay buffer, and only on the frames rule 5 gives the face; so are a face's focus rings and the thicker curve under focus or hover. Its sizes, strokes, and colours are tokens in `faces` ([visual system](visual-system.md#how-the-definition-is-built)). So a face's curves, rings, hands, and handles are the canvas frame's instance data, and only its text is in the paint list; its tests and the gallery read both ([visual system, Token export and gallery](visual-system.md#token-export-and-gallery)). Before it draws, it asks the level-of-detail step ([visual system](visual-system.md#level-of-detail)).

**Its accessibility nodes.** A face is a part of the canvas's custom element, not an element of its own, so its nodes are among the canvas's (UI layer, section 9, rule 3; `loom-app/src/canvas/access.rs`), under the tile's, in the tile's reading order between the ports and the controls.

| Part | UI ID | Node |
|---|---|---|
| The face | `canvas/<module>/face` | A group, with or without handles, named by its module, its kind of face, and its mode (rule 2), a name that does not change while values move. Its description holds its settings and live values, and ends "Press S to hear the whole state." It offers Focus: every face is a focus stop ([A face as a focus stop](#a-face-as-a-focus-stop)). *Why a group with no handle too:* a screen reader may skip an image's description, and the description is where the face's words are |
| One axis of a handle | `canvas/<module>/face/<parameter>` | A slider named by the parameter's label and the word "handle" ("Cutoff handle"), with its value and unit as the twin's node says them. Increment, Decrement, SetValue, and Focus. Its step is the twin's (`arrow_share`), so what it says and what an arrow does cannot differ (UI layer, section 7, rule 16, as for the XY pad) |
| A face on a slot's tile, and its axes | `canvas/<slot>/<part>/face`, and `canvas/<slot>/<part>/face/<parameter>` | As above. The slot's flat ID and its part's module type, as for a slot's controls ([UI layer](ui-layer.md), section 4), so when the slot swaps its part the face and its handles are new nodes, and a screen reader never hears a Ladder's face under an SVF's ID |

The live values are the canvas's live text: they move the canvas's `Custom::live_version`, so they are built at most every 250 ms and only when they changed, with the mechanism the canvas's lights and meters use today (`PanelValues::set_live`; UI layer, section 9, rule 3). No face pushes anything to a live region.

**How a handle moves.** For each axis, the canvas calls `arrow_step` (`loom-canvas/src/controls.rs`) with **the twin's** widget kind and the parameter's position, as if the arrow were pressed on the twin, and a screen reader's Increment and Decrement on the axis's slider do the same ([ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md)). For a twin that is a range's piece, it is the arrow on that piece. It never uses the XY pad's arm of `arrow_step`, which has no whole-number steps or declared steps. Left and Right move `along`, Up and Down move `across`; with no `across`, Up and Down move `along` too, as on a knob. A drag moves the parameters through their mappings with the twin's throw, Shift 10 times finer. Each gesture or group of arrow presses is one undo step, as on the twin.

**Reduced motion.** The canvas's model carries whether motion is reduced, resolved by the app from the player's preference and the system's setting ([preferences](preferences.md#reduced-motion), [UI layer](ui-layer.md), section 2, rule 12). A face reads it when it builds its moving marks. Its steps each 250 ms, or each second for a snapshot, come from deadlines the canvas gives from the moment the driver passes, so nothing reads the clock (UI layer, section 2, rule 11). A phase ring's step once a beat comes from the readings themselves: the face redraws its hand on the first reading after the transport's beat phase wraps, from its probe ([Where a face's live values come from](#a-face-as-a-panel-widget)), and holds it until the next.

### Modes

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#946](https://github.com/brylie/LoomDSP/issues/946)).

When a module's mode changes, its face's picture changes and its size does not:

- **The tile is sized for its largest mode,** so it never moves or grows when the mode changes.
- **The spoken line names the mode first.**
- **A handle exists only for a parameter the mode uses,** as a panel hides the controls a mode does not use ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)).

Among the response curve's modules: Ladder's Slope (12, 18, or 24 dB) changes how steeply the curve falls, and Crossover with Two bands, where its panel hides High split, draws two bands and no High split handle.

### The response curve's handle

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#946](https://github.com/brylie/LoomDSP/issues/946)).

- **One handle, two axes.** Along x it sets the cutoff, along y the resonance. A drag moves both at once, and Shift-drag is 10 times finer, as on every widget ([panel widgets](panel-widgets.md#shared-rules)).
- **Keys.** With the handle focused, Left and Right move the cutoff, and Up and Down move the resonance. Home, End, Page Up, and Page Down are not the handle's: they go on to the canvas, as they do from a focused knob today, so Home frames the patch as it does from the canvas, and End and the Page keys do nothing there. *Why:* a knob and its handle answer the same keys, and a key the handle has no use for keeps the meaning it has everywhere on the canvas. Each press moves its parameter exactly as an arrow on its knob twin does: 1% of the range, and 10 times finer with Shift ([panel widgets](panel-widgets.md#shared-rules)). On SVF that is about 1.2 semitones of cutoff per press, whose range is 20 Hz to 20 kHz, and 0.01 of resonance. Brylie decided this on 2026-11-29 ([open point 1](#open-points), [ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md)).
- **A musical step is later work.** A parameter that declares its own step in its own terms, such as a semitone on a cutoff, for its knob, its number, its handle, and a screen reader alike, is not in M2.5.
- **Its target** is at least 24 px across ([visual system](visual-system.md#the-style-definition), the floors).
- **Its twins** are the Cutoff and Resonance knobs (rule 1).
- **Readouts** (G8, Brylie's decision, 2026-12-01). Under the curve, inside the face, readouts say each handle's parameters in the knob's own words, in the face's one format per unit (rule 8): "Cutoff 1.2 kHz", "Resonance 0.40", never "Q" or a pitch rule such as "+0.1 = ×2". *Rule:* a face uses the same words as the knob. Only a face with handles has readouts: SVF, Ladder, and One-Pole show their handle's parameters, and Crossover its splits. EQ, with five handles, shows the picked or hovered handle's section and nothing at rest. Spectrum has no handle, so no readout: its peak is in its spoken line and S. They take one row where they fit at 11 px, and else each handle parameter takes its own row, as on SVF, Ladder, and Crossover, whose faces are 11 units wide, the tile's own minimum. So no readout on a built-in face is cut; "…" is a last resort only for a face narrower than its panel gives it (navigator, 2026-12-02).

**On each module that uses it:**

| Module | Handles |
|---|---|
| SVF, Ladder | One handle: cutoff along x, resonance along y |
| One-Pole | One handle along x for the cutoff. It has no y: Up and Down move the cutoff too, as on its knob |
| EQ | One handle per section: its frequency along x, and its gain along y where it has a gain. A cut section has none, so its handle moves along x only. The face has an inside ([A face as a focus stop](#a-face-as-a-focus-stop)) |
| Crossover | One handle per split, along x. With Two bands, the High split handle is not there ([Modes](#modes)) |
| Spectrum | No handle. It draws what it measures, so it redraws as a Continuous face ([Spectrum's face](#spectrums-face)) |

**SVF's responses.** SVF has four outputs at once and no mode. Its face draws the response of each patched output. With no output patched, it draws the low-pass response. The curves all take the Audio colour, and differ by where their names sit and by line weight, never by a second hue (designer, 2026-11-30, F7):

- **Each name sits at its response's feature:** Lowpass at its pass band, Bandpass at its peak, Highpass at its pass band, Notch at its dip.
- **When two names would overlap,** as at the minimum size or with the cutoff near an edge, the names stack as a small legend at the face's right edge, in the order of the outputs.
- **The curve of the focused or hovered output** is drawn 1 px thicker, so a player sees which name belongs to which curve. An output is focused when its port row has focus.
- **The spoken line names every response drawn,** by its port's label, whatever fits on the face: "SVF: Lowpass and bandpass. Cutoff 1.2 kHz, resonance 0.40."

**Where the handle sits** (designer, 2026-11-30, F8). The handle is on the first response drawn, in the order of the outputs, at the cutoff. Its x is the cutoff in Hz on the face's one frequency axis, 20 Hz to 20 kHz, shared by every response-curve face; a cutoff outside it, such as One-Pole's lowest, 1 Hz, puts the handle at the edge, and the handle's value still says the real cutoff. Its y is the parameter on that axis through the knob twin's own mapping, so the handle's height means what the twin's turn means. A drag moves each axis through its twin's mapping.

### Spectrum's face

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#946](https://github.com/brylie/LoomDSP/issues/946)).

Spectrum's face measures, so it has no handle and no band. It draws the Spectrum widget's line, from the same probe, with the same analysis, level, tilt, hold, and fall ([panel widgets](panel-widgets.md#spectrum)), on the response curve's 20 Hz to 20 kHz axis ([A face as a panel widget](#a-face-as-a-panel-widget)).

- **Its spoken line** is the module's name, then the peak: the frequency and the level of the highest bin of the analysis, as measured before the tilt, so the words give the true level whatever the drawing's tilt. "Spectrum. Peak at 220 Hz, minus 12 dB." The numbers take the face's fixed formats (rule 8). Before the first analysis, and while no bin is above the axis's floor, −90 dB, as measured before the tilt, the line is "Spectrum. Silent." So the peak and the silent line read the same measure, and the tilt changes neither.
- **Its description** holds the peak, then the settings that change the drawing, each only when it is on: "Tilt 4.5 dB per octave." and "Hold on." The peak in it is kept current at most every 250 ms, and only when it changed (rule 2).
- **S** reads the name, the peak as it is at the press, and those settings: "Spectrum. Peak at 220 Hz, minus 12 dB. Tilt 4.5 dB per octave, hold on." ([Reading a face's whole state](#reading-a-faces-whole-state)).
- **With reduced motion on,** the face shows a still snapshot of its line, refreshed once a second and labelled with its age, as the scope does ([Reduced motion](#reduced-motion)). Its description then speaks the snapshot's peak, so the words match the picture and change at most once a second. S still reads the peak as it is at the press: a line read once moves nothing.

### The band

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#946](https://github.com/brylie/LoomDSP/issues/946)).

The response curve's pink band shows how far the module's inputs and assignments move a frequency now: from the frequency the knob sets to the frequency the module uses. It is one band for each handle's frequency, in the modulation colour (rule 4), behind the curve. Both kinds of source count: a cable into a cutoff input and an assignment on the cutoff parameter. The face's description says which move it, such as "Cutoff input and 1 assignment move the cutoff 1.2 to 1.8 kHz."

**Where the values come from.** A cable into a cutoff input acts inside the module, so only the module knows the cutoff it uses, and it publishes it as display values. An assignment acts before the module, so the app already reads its result, `Controller::modulated` ([modulation](modulation.md)). Voice 1 only, as every display ([One voice](#one-voice)).

| Module | Display values it publishes for its face | The band |
|---|---|---|
| SVF, Ladder, One-Pole | `cutoff`, in Hz: the cutoff the module used on the last sample it ran, voice 1, after its cutoff input and every assignment | From the cutoff the knob sets to that value |
| EQ | None | Each section's frequency, from `Controller::modulated` for that parameter; it has no input that moves a frequency |
| Crossover | None | Each split, as for EQ |
| Spectrum | None | No band: it has no frequency parameter |

One of a module's four display values (`MAX_DISPLAYS`) is enough. It is the last sample's value, not a lowest and highest over a block: `Module::displays` takes `&self` and is called once a block, and inside a feedback loop a module runs one sample per call, so a module cannot tell where a block began, and the last sample's value is the same thing at any block size (hard rule 2). The face reads it as lights are read, about 30 times a second, only while it is on screen and drawn ([panels](panels.md), Redraw).

- **While playing** (the archetype table), the band's moving edge is the latest reading, so it follows the modulation.
- **With reduced motion,** the band is the range over the last second, drawn as a still shape: the face keeps the lowest and highest reading of each quarter second, four quarters, in a fixed ring, and draws the band from the lowest to the highest of the four and the knob's frequency, so it covers every place the moving band reached in that second. A still offset, such as a constant into the cutoff input, so keeps its band from the knob to the reading, as with full motion. So it changes at most every 250 ms, and keeping it allocates nothing after the face is built. A face that reads a display value keeps its ring on the light thread, which reads about 30 times a second; EQ's and Crossover's, which follow `Controller::modulated`, keep theirs in the app, fed on each live frame. The description's sentence says the same range.
- **What the readings miss.** A reading is one instant, about 30 a second, so an excursion that comes and goes between two readings, in under about 33 ms, is not seen, and a modulation faster than about 15 Hz shows as readings scattered over its range rather than a smooth edge. A modulation that repeats is caught over a second: its readings fall at many places in its cycle, so the reduced-motion band covers most of its range. *Why accept it:* the band shows where the cutoff goes, not every sample, and catching more would need the module to keep a range across calls for the UI, which `displays` cannot reset.
- **A display value keeps a module running.** The compiler schedules every module that declares a display value (FR-GRAPH-09, `reaches_a_root` in `loom-core/src/compile/order.rs`), so SVF, Ladder, and One-Pole are scheduled even when nothing they output is heard ([open point 13](#open-points)).

### Reading a face's whole state

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#946](https://github.com/brylie/LoomDSP/issues/946)).

- **S on a focused face puts its whole line in the status line, once per press:** its spoken line with every live value as it is now. It is one answer to one key: no face streams its values through a live region (rule 2).
- **It is a status message of its own kind.** It has no `Warning:` or `Error:` word and no severity colour, and the status bar reports it to a screen reader as a status (`Role::Status`), so a screen reader speaks it without the player moving there; a sighted player reads it there ([visual system, Status messages](visual-system.md#status-messages)). *Why its own kind:* an info message is shown, not spoken, and the whole point of S is that a player who cannot see the face hears it.
- **How long it stays.** Until the next status message, or 10 s, whichever comes first. A line longer than the status bar is cut there, like any message, and its hover text shows all of it; a screen reader always gets the whole line.
- **Once per press.** A held S posts nothing more: key repeat is ignored. Pressing S again posts the line again, with the values as they are then, and a screen reader speaks it again, even when nothing changed.
- **A player finds it** from the face's description, which ends "Press S to hear the whole state."
- **S is free on the canvas.** The canvas's single letters are A, C, F, M, and O, and Cmd+S (Ctrl+S) saves. S needs no fn key on any keyboard. While a value field is open, the field takes every key, so S does nothing there.
- **S acts only on a focused face**. With focus anywhere else, on a knob, a port, or a tile, S does nothing. So it meets WCAG 2.2, SC 2.1.4 (Character Key Shortcuts): a shortcut of one letter is allowed when it works only while its component has focus, and a speech user who says a word with an S in it moves nothing.

**How it is built**.

- **Its own kind.** `alerts::Severity` gains a value for it, beside Normal, Warning, and Alarm, that is never kept and has no tone, so it never takes the kept problem's slot. The snapshot reports it as `reading`, beside `info`, `warning`, and `error` ([visual system, Status messages](visual-system.md#status-messages)). The status bar's field gives it `Role::Status` with the whole line as its value, as it does a warning today (`stats_bar.rs`), not the text cut to the bar's width.
- **A new node for each press.** The tree sends only what changed, so a second press with the same text would change nothing and be heard by no one. So each press keys the message's element with a number of its own (`status/reading/<n>`), and the runtime's ID table, which never reuses a node ID, gives it a new node: a screen reader meets a new status and speaks it. The next message of any kind replaces it. A test presses S twice with nothing changed and checks that the status node's ID differs and its text is the same.
- **10 s is a deadline from state.** The app keeps when the message is due to go in its state and gives it from `App::next_deadline`, as its other periodic checks are kept ([UI layer](ui-layer.md), section 2, rule 8), so a test moves the time on and reads it gone.
- **Repeat.** A key event with `repeat` set posts nothing; the next press without it posts again.
- **Checked by ear** (accessibility, plan review round 2). The tree tests prove the node is new and holds the line, not that a screen reader speaks it. So the pull request's manual checks include a pass with VoiceOver, and NVDA where one is at hand: S on a focused face is spoken once, a second press with nothing changed is spoken again, a held S is spoken once, and nothing is spoken between presses. **If a press is silent there,** the status node also takes the polite live setting (AccessKit's `Live::Polite`) while it holds a reading, and the pass runs again. That is still no live region on a face (rule 2): the status node holds one line for one key press, never a value that moves, and a polite region waits for the screen reader to finish what it is saying.

### Reduced motion

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#946](https://github.com/brylie/LoomDSP/issues/946); NFR-UX-09).

- **It follows the system's setting:** Reduce motion on macOS, the animation effects setting on Windows, and on Linux the desktop portal's reduced-motion setting (`org.freedesktop.appearance`, `reduced-motion`) on a desktop that gives one ([UI layer](ui-layer.md), section 2, rule 12). Preferences offers Follow system, On, and Off ([preferences](preferences.md#reduced-motion)). Under Follow system the app reads the system's setting when it starts and each time its window gains focus, and at no other time.
- **It covers everything on the canvas that moves on its own,** not faces alone. In M2.5 that is six things, and the marks that follow modulation (below):
  - the faces built, each as the table's last column says, Spectrum's included ([Spectrum's face](#spectrums-face)). **A phase ring steps once per beat while the transport runs and drives it, and every 250 ms otherwise** (navigator, 2026-11-30). The transport drives a ring when the ring's phase is the transport's: Transport's and Clock's rings, a phase input that reads the bar phase, its normal, and a phase input whose cable comes from Transport's bar or beat phase or from Clock's phase, directly or through a chain of Phase Reset, Phase Reverse, Phase Scale, and Phase Shift, each of which keeps the transport's timing (navigator, 2026-11-30). A ring whose cycle is one beat or shorter steps every 250 ms instead, because stepping once per beat would show it standing still at the same place (navigator, 2026-11-30). Which rings those are is read from the readings, not worked out from the graph, by the length of the ring's cycle: a ring steps every 250 ms when the time between its last two wraps is no longer than the time between the beat phase's last two wraps, within one reading, and the face decides again at each wrap of the ring (architecture, plan review round 3, 2026-11-30). So Transport's bar ring and Phase Shift on the bar phase, whose cycles are a bar, step once per beat, while Phase Scale at Multiply 4 on the bar phase in 4/4, Clock at Rate 1/4, and Transport's beat phase step every 250 ms, and a Rate change is followed at the ring's next wrap. On those driven rings, the hand moves to the phase it reads on the first reading after each beat starts, as the transport's beat phase wraps, and holds there until the next; the arc fills to it. Every other ring, Phase's own, which runs at its own frequency, and any input whose cable comes from another output, steps every 250 ms, the step the lights and the live values use. So does every ring while the transport is stopped, which the face sees as a beat phase whose readings hold still, so a jump of the transport still shows within 250 ms. A two-ring face steps both its rings together, by its input ring's rule. Euclidean Rhythm in Clock mode steps every 250 ms like every other mark: its clock input can be any gate at any rate, so its hand and its lit step show the step it is on at each 250 ms boundary, and the spoken line ("step 5 of 16") carries the exact step (product owner, plan review round 3, 2026-11-30). A ring at a very slow tempo, such as one beat in 3 s at 20 BPM, steps once per beat and holds still between, as intended;
  - trigger lights, which hold for 250 ms instead of flashing: lit when they fire, then dark 250 ms later with no fade, at any tempo and with the transport stopped. 250 ms is the step at which the UI shows live values (rule 2). A light that fires again within the hold stays lit. *Why not a beat:* a beat is 1 s at 60 BPM and 200 ms at 300 BPM, and with the transport stopped there is none, while a fixed hold is the same for every patch;
  - the scope;
  - the Level Meter's level history ([panel widgets](panel-widgets.md#level-history));
  - the XY Scope ([panel widgets](panel-widgets.md#xy-scope));
  - the Spectrum widget, on any panel that has one ([panel widgets](panel-widgets.md#spectrum)).

  **The four displays,** the scope, the level history, the XY Scope, and the Spectrum widget, each show a still snapshot of what they draw, refreshed once a second and labelled with its age ("1 s ago"), as the time trace does. The snapshot is the display's own picture at that moment, so it reads as it does with motion; only its movement stops. The XY Scope keeps its trace as a still shape; the State space face's stepping point is the form of the later face ([#951](https://github.com/brylie/LoomDSP/issues/951)), not of this widget.

  **The age label.** It is the fixed text "1 s ago": a snapshot is never more than a second behind what the display would draw, so the label does not count up. A snapshot is redrawn only when what the display would draw changed, at most once a second, so a silent display, which draws no frames, keeps its last snapshot and its label.

  **The age label says why.** Its hover text says "Reduced motion is on. Change it in Preferences." A screen reader gets the same words: the display's description holds its age and that sentence ("1 s ago. Reduced motion is on. Change it in Preferences."), after its values. On a face they come before the closing "Press S to hear the whole state." (rule 2). So a player who does not use the pointer also learns why the display is still and where to change it, and the description does not change from one second to the next.

  **Marks on controls that follow modulation** (navigator, 2026-11-30, by Brylie's rule that reduced motion covers everything that moves on its own). The live-value dot on a modulated knob and the dashed live shape on a modulated shape preview ([modulation](modulation.md), [panel widgets](panel-widgets.md#read-only-shape-preview)) step every 250 ms, as rule 3's every other moving mark does, so an LFO does not sweep them round. A light drawn at its brightness, such as Envelope's Level light, steps every 250 ms too, showing its value at each boundary: unlike a meter's bar, it has no ballistics to smooth it, so a retriggered percussive envelope (attack 0, decay 50 ms, at 8 Hz) would otherwise flash it (product owner, 2026-11-30). Its value still shows; it changes at most four times a second. These marks are #946's, which brings the motion setting to the canvas.

  **Meters keep their ballistics:** a level meter's bar follows the level, which is information, not decoration. That is the meter only; the level history beside it is a display above, and takes the snapshot. A port's activity ring needs no other form: it shows or hides as a signal starts or stops, held 400 ms ([panels](panels.md#signal-activity-on-ports)), so it never flickers or moves.
- **It changes motion only,** never the sound and never what a player can learn: every value still shows, as a still picture or as text (rule 3).

### Divide near zero

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#947](https://github.com/brylie/LoomDSP/issues/947)).

Divide outputs 0 while B is within 1e-9 of zero, and holds a result too large to store at the largest value it can. A band 1e-9 wide cannot be seen on any axis a player reads, and **a face never draws a zone the module does not have.** So Divide's number line draws:

- **a line at zero** on B's axis;
- **a count of guard firings:** how many times B was close enough to zero that the output was 0;
- **a count of clips:** how many times a result was held at the largest value.

The spoken line ends with both counts. **A count counts events, not samples:** one each time B comes within the guard, and one each time a result starts to clip, so a B held at 0 counts once. **Both counts reset** when the patch opens, and when the player resets them (designer, 2026-11-30, F10):

- **"Reset counts", a button in the inspector** for a selected Divide, as the meter's Reset clip is. It is a Tab stop, and Enter and Space press it, so the reset has a keyboard path, as every pointer action must.
- **A double-click on the face,** as a meter's clip light resets ([panel widgets](panel-widgets.md#shared-rules), rule 1).
- **The face's hover text says how:** "Double-click, or Reset counts in the inspector, to reset the counts."
- **A reset is not an undo step.** The counts are readings of what the patch did, not settings, so Undo never brings them back. Delete does not reset them: it deletes the module.

**How the counts are kept**.

- **On the audio thread, two whole numbers.** Divide's state holds the two counts as `u32`s and whether B was inside the guard and the result clipping on the last sample, so it counts each event once. It publishes them in `Module::displays` as two display values, `guards` and `clips`, once per block. Nothing allocates, locks, or waits: the counts are fields of the module, and the display table is atomics ([panels](panels.md)). A count stops at 9,999,999, which a display value's `f32` holds exactly. While the module's count is at that cap, the face shows its count with a "+" after it, in the fixed width of rule 8, whether or not the player has reset it since, so a count that has stopped always says so. *Why a cap:* a B that touches zero every other sample counts 24,000 events a second at 48 kHz, so it would pass 16,777,216, past which an `f32` no longer holds every whole number, in under 12 minutes, and the count would then stop moving with no sign.
- **The reset is the app's, as the meter's Reset clip is** (`App::reset_clip` keeps a meter's clip hold on the UI thread). Nothing is sent to the engine: the app keeps, for each Divide, the counts it read at the last reset, and the face shows each count less that number. Both reset ways (the button and the double-click) send one message, and a control channel `press` on the button sends the same one, so a script and a test reset the counts as a player does. A new engine (a patch opened, a device change) starts its counts at 0, so each kept number holds the engine's generation it was read from, and one from another generation is dropped: a count never shows below 0, nor less than a new engine has counted. *Why:* a reset of a reading needs no audio-thread change, and keeping it on the UI thread puts no new command on the engine's queue.
- **Tests.** `tests/no_alloc.rs` runs Divide with B at 0 and with a result that clips, so the counting path runs under the allocation check; a module test checks that a B held at 0 counts once and a B that leaves and comes back counts twice, at block sizes 1, 77, and 512.

### Which phase ring is which

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#947](https://github.com/brylie/LoomDSP/issues/947)).

**A ring always shows a phase the module is using** (the designer's rule; navigator, 2026-11-30). So the face takes one of three forms, by what the module reads and makes:

| Module | Form | What the player sees |
|---|---|---|
| Phase | One ring | The phase it generates |
| Clock | One ring | The phase of its cycle, from the transport |
| Transport | One ring | The bar phase |
| Phase Wrap and Fold | One ring | Its output phase. Its input, In, is a Modulation value, not a phase, so it has no ring: the spoken line says it as a value ("In 1.37") |
| Phase Reset, Phase Reverse, Phase Scale, Phase Shift | Two rings | The phase input outside, the output phase inside |
| Phase Trigger | One ring with event marks | The phase it reads, with a mark where each trigger fires, at the wrap. Its output is a gate, so it has no inner ring |
| Euclidean Rhythm, Source Phase | One ring with event marks | The phase it reads, with a mark for each step, filled for a hit, and the current step lit. Its outputs are gates, so it has no inner ring |
| Euclidean Rhythm, Source Clock | One ring with event marks | The same marks, with the hand at its step position, counted by the clock: the step it is on over the number of steps, which the module publishes as its display value `step`, since no port carries it ([Where a face's live values come from](#a-face-as-a-panel-widget)). It ignores its phase input in this mode, so the ring does not show it |

- **An unpatched phase input still draws its ring,** showing the bar phase it reads (its normal, ADR-0043): the outer ring of a two-ring module, or the one ring of Phase Trigger and of Euclidean Rhythm in Phase mode.
- **Euclidean Rhythm's mode** changes its picture and not its size ([Modes](#modes)), and its spoken line names the mode first.
- **The spoken line names each ring by what it is, and says where its phase comes from:** "Transport. Bar phase 0.25." "Clock, 1/4. Cycle phase 0.50, from the transport." "Phase Scale, 3 over 2. Input: bar phase 0.37, output 0.56." "Phase Wrap and Fold, Fold. In 1.37, output phase 0.63." "Phase Trigger. Input: bar phase 0.80, fires at the wrap." "Euclidean Rhythm, Clock. 4 hits in 16 steps, step 5 of 16." Clock and Transport never say "own phase": their phases are locked to the transport, and "own phase" names an oscillator's free phase ([oscillators](oscillators.md)).

### Handles on the number line and the phase ring

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#947](https://github.com/brylie/LoomDSP/issues/947); the navigator's call 5, 2026-11-29).

A handle exists only where the module has a parameter for it, and only for what the archetype's Drag column offers: an offset, a limit, or a constant's value on the number line, and a shift on the phase ring. Each handle has one axis (`along`), and its twin is the control the module's panel already has for that parameter (rule 1). With no `across`, Up and Down move it as Left and Right do, as on a knob ([A face as a panel widget](#a-face-as-a-panel-widget)). A face with no handle is still a focus stop ([A face as a focus stop](#a-face-as-a-focus-stop)). The tables follow the descriptors and the designer's Arithmetic and Phase boards (navigator, 2026-11-30): the number line drags offsets, limits, and constants, and the phase ring drags a hand, or on Phase Shift the arc that is its shift.

**The number line:**

| Module | Handles | Twin |
|---|---|---|
| Add | Offset, as the arrow it adds | The Offset knob |
| Subtract | None: it has no parameter | |
| Divide | None: it has no parameter ([Divide near zero](#divide-near-zero)) | |
| Scale | Offset, as the arrow it adds. Factor has no handle: it stretches the line, it is not an offset, a limit, or a constant on it, so it stays a knob (the Arithmetic board) | The Offset knob |
| Clamp | Two, Low and High, as the brackets. The face has an inside | The low and the high piece of the Low to High range control, which the registry's twin check takes as twins ([A face as a panel widget](#a-face-as-a-panel-widget)) |
| Constant | Value, as the output's dot | The Value knob |
| Level Constant | Level, as the output's dot | The Level knob |
| Pitch Constant | Semitones, as the output's dot | The Semitones knob |
| Convert | None: Mode is a choice, and the picture changes with it ([Modes](#modes)) | |
| Macro | Value, as the output's dot | The Value knob |

**The phase ring:**

| Module | Handles | Twin |
|---|---|---|
| Phase | None: Tune and Octave set its speed, not a place on the ring | |
| Phase Reset, Phase Reverse, Phase Trigger | None: they have no parameter | |
| Phase Scale | None: Multiply and Divide are whole numbers | |
| Phase Shift | One, for Offset, drawn as the orange arc between the input's hand, outside, and the output's hand, inside: the arc is the shift (the Phase board). The arc runs from the input's hand through the Offset knob's turn. Its far end takes the press, a target at least 24 px across, so an Offset of 0, with no arc, is still grabbed there. A drag turns that end round the ring. With nothing patched into the Offset input, the output's hand sits at that end and turns with it. With a cable into the Offset input, which adds to the knob, the output's hand shows the shift the module uses and the arc stays the knob's, as a knob's value arc does | The Offset knob |
| Phase Wrap and Fold | None: Mode is a choice | |
| Clock | None: Rate is a choice, and Width, the gate's length, has no handle, since the phase ring drags only a shift or a rotation (a hand, or Phase Shift's arc) and Width is neither (the Phase board); it stays a knob | |
| Transport | None | |
| Euclidean Rhythm | None in M2.5: Rotation is a whole number, and a handle edits only a parameter with a continuous range ([A face as a panel widget](#a-face-as-a-panel-widget)) | |

**No scroll gesture on a face** (designer, 2026-11-30, F5): the design canvas's "scroll on the ring to multiply" is not built. A face never takes a gesture the canvas already uses, and the wheel zooms the canvas over every tile. A rotation handle that steps by whole numbers waits for the faces of [#951](https://github.com/brylie/LoomDSP/issues/951).

### One voice

**Status:** Agreed at the M2.5 plan sign-off, 2026-11-30 ([#946](https://github.com/brylie/LoomDSP/issues/946), [#947](https://github.com/brylie/LoomDSP/issues/947)).

Until displays carry a value for each voice ([#950](https://github.com/brylie/LoomDSP/issues/950)), a face shows voice 1 only, with one dot labelled "voice 1", as displays do today ([polyphony](polyphony.md), rule 9). *Why:* one dot that says which voice it is cannot be mistaken for the whole chord.

### The Curve module's docked editor

**Status:** Agreed, 2026-11-27. **Not in M2.5:** [#952](https://github.com/brylie/LoomDSP/issues/952) builds it, and settles there where it opens ([open point 8](#open-points)).

The design canvas's "Arrange" is a Curve module (MT-MOD-02): breakpoint curves read by a phase, each lane one Modulation output. There is no timeline (ADR-0011). Its face is the transfer curve in compact form, with all lanes stacked and the playhead in white. Its full editor docks below the canvas:

- **Where.** Full width, in a bottom dock region. One docked editor at a time; opening another replaces it. It is resizable by its top edge, and the height is remembered per patch. It never covers the right column.
- **Opening** (Brylie's decision, 2026-11-28). The Edit button on its face, by pointer, or Enter or Space while it has focus. The header stays the module's select-and-move handle, so a click or Enter on it only selects. The canvas does not move, and the module keeps its selection outline while its editor is open. Focus moves to the editor's first lane.
- **Focus.** The dock is a region, not a modal. It joins the region cycle of [ui-layer.md](ui-layer.md), section 6, rule 7: Ctrl+Tab and Ctrl+Shift+Tab, or F6 and Shift+F6 as an alias, move through the canvas, the dock, the right column, and the toolbar.
- **Panel model.** The dock is a panel of its own in the window's root panel, in a slot below the canvas, built from the Curve module's model only (ui-layer.md, section 3, rule 3). It is not an overlay: it takes no input from the canvas, and the canvas keeps its keys while the dock does not have focus. Inside, Tab moves between lanes, the arrows move between breakpoints, and a handle has the same keys as any handle (rule 1).
- **Closing.** Escape, or Close in its title bar, closes it and returns focus to the Curve module that opened it. Deleting that module closes the editor.

## Acceptance criteria

None is ticked yet.

- [ ] `ModuleDescriptor` names one archetype for each module's face, and the registry checks it. (M2.5: through its face widget, by the checks in [A face as a panel widget](#a-face-as-a-panel-widget); a test for each refusal, with a message that names the widget.)
- [ ] The response curve, number line, and phase ring faces are built, each with its screen-reader line and reduced-motion form, and tested with the `loom-test` and `Ui` harnesses.
- [ ] Every face handle has a knob twin on the same parameter (a registry test over every descriptor).
- [ ] While a screen reader is active, every face on screen, focused or not, updates its live value nodes at most every 250 ms, only when they change, and never through a live region (`ui.a11y_tree()` test).
- [ ] With reduced motion on, no face moves between its steps: a phase ring the transport drives at the start of each beat, and every other moving mark at 250 ms boundaries (headless test on the frames drawn).
- [ ] No face draws a white outline (test on the canvas frame's instance data and paint list: a face's curves, rings, hands, and handles are instance data, its text is in the paint list).
- [ ] With 300 modules on screen and every face moving, face drawing stays within its slice, and faces step down in the order of rule 5 (`--measure` bench).
- [ ] The Curve module's docked editor joins the Ctrl+Tab cycle in the order of the Curve section, returns focus to its module on Escape, and closes when the module is deleted (headless `Ui` test). Not in M2.5.

M2.5, for each face it builds:

- [ ] A face draws its picture at its minimum size or larger, and shows its spoken line as text when a panel gives it less: wrapped inside its area, at `SMALL` or larger, the name and the mode never cut, the live values dropped first, and the whole line in its hover text (test).
- [ ] A face keeps its size in every mode of its module, its spoken line names the mode first, and it has handles only for the parameters its mode uses (test).
- [ ] A face's accessible name is its module, its kind of face, and its mode, and stays the same while its values move; its settings and live values are in its description (`ui.a11y_tree()` test, with a parameter changed and the patch playing).
- [ ] The response curve's handle moves the cutoff with Left and Right and the resonance with Up and Down, each press as far as an arrow on that parameter's knob moves it, Shift included; Home, End, Page Up, and Page Down go on to the canvas, so Home frames the patch as it does from a focused knob (headless `Ui` test).
- [ ] S on a focused face posts its whole line as a status message whose node has the status role (`Role::Status`) and whose text is the line, values included; a held S posts it once, and a second press posts it again; the message goes at the next message or after 10 s; the face's description ends "Press S to hear the whole state." (`ui.a11y_tree()` test).
- [ ] With reduced motion on, a modulated knob's live dot, a modulated shape preview's dashed live shape, and a light drawn at its brightness move only at 250 ms boundaries, each showing its value there, under an LFO at 8 Hz and a retriggered percussive envelope (headless test on the frames drawn; #946).
- [ ] Reduced motion follows the system's setting under Follow system, read when the app starts and when its window gains focus, and On and Off override it; with it on, no face, trigger light, or display moves between its steps (a phase ring the transport drives at each beat's start, every other moving mark at 250 ms boundaries, each snapshot once a second); a trigger light holds for 250 ms with no fade, at any tempo and with the transport stopped, and stays lit when it fires again within the hold; the scope, the Level Meter's level history, the XY Scope, the Spectrum widget, and Spectrum's face each show a still snapshot refreshed once a second and labelled with its age, whose hover text says "Reduced motion is on. Change it in Preferences." and whose display's description holds the age and the same sentence after its values, before a face's closing "Press S to hear the whole state."; a level meter keeps its ballistics; the sound is bit-identical with it on and off (test, for each of the six; `ui.a11y_tree()` test for the descriptions).
- [ ] With reduced motion on, a phase ring the transport drives (Transport's, Clock's, an unpatched phase input on the bar phase, and an input cabled from Transport or Clock, directly or through Phase Reset, Phase Reverse, Phase Scale, and Phase Shift) moves its hand and fills its arc only on the first reading after each beat starts, while the transport runs; Phase's own ring, a ring cabled from any other output, a ring whose cycle is one beat or shorter, Euclidean Rhythm in Clock mode under a clock faster than 4 a second, and every ring while the transport is stopped step every 250 ms; a two-ring face steps both rings together; and the number line's dots step every 250 ms while its equation text carries the values (headless test on the frames drawn, at 60 BPM and at 300 BPM, running and stopped; Transport's bar ring across a bar line and Phase Shift 0.1 on the bar phase step once per beat, and Phase Scale at Multiply 4 on the bar phase every 250 ms).
- [ ] A number line's dots and a phase ring's hands read probes on the outputs that feed them, and their own outputs' probes, with each probe's reading carrying the block's signed last sample; an unpatched input shows its fixed normal with no probe, or the bar phase from a probe on the transport's bar phase; display values carry only what no port carries, Divide's two counts and Euclidean Rhythm's `step` among them; every module's display values, a face's reads among them, are at most `MAX_DISPLAYS` (registry test; a telemetry test that `last` is the block's last sample and that probes leave the output bit-identical).
- [ ] The spoken line of each face built matches its row in the archetype table, for every module the table of built modules lists (test).
- [ ] The number line and the phase ring have exactly the handles of [Handles on the number line and the phase ring](#handles-on-the-number-line-and-the-phase-ring), each with its twin, and each moves with the arrows as an arrow on its twin does, Shift included (registry test and headless `Ui` test).
- [ ] Divide's face draws a line at zero and shows its two counts, which count events, not samples, and reset when the patch opens, on a double-click on the face, and on the inspector's Reset counts, reached by Tab and pressed with Enter or Space; a reset adds no undo step; the face's hover text names both ways; its spoken line ends with the counts (test; headless `Ui` test for the keys).
- [ ] Every face is one focus stop between its tile's ports and controls; a face with several handles has an inside; a handle's node is named with "handle" and shares no name with its knob twin (`ui.a11y_tree()` and headless `Ui` tests).
- [ ] Tab from a tile's last port lands on its face, and Tab again on its first control; a screen reader's Focus on the face or a handle's slider moves the canvas's focus there; a press on a handle treats the focus as a press on its twin does, with no ring, and a drag from it moves its parameters by their twins' mappings without moving the tile; a press and drag on the face away from every handle moves the tile (headless `Ui` test, on SVF, EQ, and Clamp).
- [ ] A focused face's ring, and a focused handle's ring at either end of its axis, lie inside the face's area with their outer edge at least 2 px in, at 100% and at the default zoom, so no ring covers a port row or a control (test on the canvas frame's instance data, with One-Pole at 1 Hz and at 20 kHz).
- [ ] Manual check, in the pull request: with VoiceOver, and NVDA where available, S on a focused face is spoken once per press, a second press is spoken again, a held S once, and nothing is spoken between presses; if a press is silent, the status node takes `Live::Polite` while it holds a reading, and the check is run again.
- [ ] SVF's face draws the response of each patched output, named at its feature, the names stacked as a legend at the right edge when two would overlap, the focused or hovered output's curve 1 px thicker, all in the Audio colour; the low-pass response when none is patched; and its spoken line names every response drawn (test on the canvas frame's instance data for the curves and its paint list for the names, at the minimum size and larger).
- [ ] A response curve's handle sits on the first response drawn, at the cutoff, on the 20 Hz to 20 kHz axis, at its edge for a cutoff outside it; its y follows the twin's mapping (test on the canvas frame's instance data, with One-Pole at 1 Hz).
- [ ] An unpatched phase input draws its ring with the bar phase, and the spoken line says "input: bar phase"; Clock and Transport never say "own phase" (test).
- [ ] Each phase ring module draws the form [Which phase ring is which](#which-phase-ring-is-which) gives it: one ring for Phase, Clock, Transport, and Phase Wrap and Fold; two rings, the input outside, for Phase Reset, Phase Reverse, Phase Scale, and Phase Shift; one ring with event marks for Phase Trigger and for Euclidean Rhythm in both modes, the hand at the step position in Clock mode; Phase Wrap and Fold's spoken line says its input as a value (test on the canvas frame's instance data, for each module and each Euclidean mode).
- [ ] With more than one voice on its inputs, a face shows voice 1, with one dot labelled "voice 1" (test).
- [ ] A number on a face keeps its width as its value changes, and a value that can be negative shows its sign (test on the paint list).
- [ ] The table of built modules for each face matches the archetype each descriptor names (registry test).
- [ ] Every built-in face's area at 100% zoom is at least its kind's minimum size (test in `loom-app` over the descriptors and the style definition).
- [ ] A handle's axis hides with its twin, under every mode (test over the descriptors' `shown_when`).
- [ ] A face's nodes sit between the ports and the controls in its tile's reading order, and each handle axis is a slider whose step is its twin's (`ui.a11y_tree()` test).
- [ ] A face is a group in the tree, with or without handles (`ui.a11y_tree()` test).
- [ ] For every built-in module with a face, each lookup of the control for a handle's parameter (MIDI learn, a modulation drop, the inspector's row, the matrix, a sub-patch's exposed control, and the control channel's `set` and `locate`) lands on the knob twin, never on the face; `Widget::binds` is false on a face for every name (test over the descriptors, and a control channel test).
- [ ] A focused face keeps its focus through a key it does not use, and a handle that a mode change hides hands its focus to the face (headless `Ui` test).
- [ ] A face on a slot's tile has the ID `canvas/<slot>/<part>/face`, and a swap of the slot's part gives the face and its handles new node IDs (`ui.a11y_tree()` test).
- [ ] SVF, Ladder, and One-Pole publish `cutoff`, the same at block sizes 1, 77, and 512; the band spans from the knob's cutoff to it with a cable on the cutoff input and with an assignment on the cutoff; with reduced motion on, it is the range of the last second's readings and changes at most every 250 ms (test).
- [ ] Spectrum's face draws its probe's spectrum on the 20 Hz to 20 kHz axis, and has no Spectrum widget beside it (test on the canvas frame's instance data).
- [ ] Spectrum's face says "Spectrum. Peak at", a frequency, and a level for a sine, naming a frequency within one bin of the sine's and a level within 1.5 dB of it, the same with Tilt on as off; "Spectrum. Silent." before its first analysis and for a silent input; its description adds "Tilt 4.5 dB per octave." and "Hold on." only while each is on; S reads the name, the peak at the press, and those settings; with reduced motion on, its description speaks the snapshot's peak and changes at most once a second (`ui.a11y_tree()` test).
- [ ] Two presses of S with nothing changed give two status nodes with different IDs and the same text; the snapshot reports the message as `reading`; S on a focused knob, port, or tile posts nothing (`ui.a11y_tree()` test).
- [ ] Divide counts each guard event and each clip once, at block sizes 1, 77, and 512; its counts stop at 9,999,999, and a count at the cap shows a "+", reset or not; a reset sends nothing to the engine, and a reset kept from an older engine generation is dropped; `tests/no_alloc.rs` runs Divide with the guard and the clip active (tests).

## Decisions made for this spec

| Decision | Choice | Where |
|---|---|---|
| How the Curve module's docked editor opens (Brylie, 2026-11-28) | The Edit button on its face, by pointer, Enter, or Space. The header stays the select-and-move handle, because a click and Enter on it both select (ui-layer.md, `App::clicked`) | The Curve module's docked editor |
| A face's place (designer, 2026-11-29) | A panel widget that fills its grid area, between the ports and the controls on a tile, with a minimum size per face | A face on a tile |
| A face across modes (designer, 2026-11-29) | The picture changes with the mode, the size does not; the spoken line names the mode first | Modes |
| The response curve's handle (designer, 2026-11-29) | One handle, two axes, in the first build; Left and Right for cutoff, Up and Down for resonance; no Home, End, or Page keys | The response curve's handle |
| The key that reads a whole face (designer, 2026-11-29) | S on a focused face | Reading a face's whole state |
| Where reduced motion is set (designer, 2026-11-29) | It follows the system, with Follow system, On, and Off in Preferences; motion only | Reduced motion |
| Divide near zero (designer, 2026-11-29) | A line at zero and two counts; a face never draws a zone the module does not have | Divide near zero |
| Rings without a phase input (designer, 2026-11-29) | One ring; with an input, the input outside and the output inside | Which phase ring is which |
| A face's display values and scheduling (navigator, 2026-11-30; open point 13) | They keep the module scheduled, as a light's display values do today; narrowing the rule is not M2.5 | Open point 13 |
| Reduced motion at a Linux start (navigator, 2026-11-30) | Follow system reports Reading for at most 500 ms, while the first portal read is on its way, and treats it as motion reduced | Reduced motion; [preferences](preferences.md#reduced-motion) |
| Rings for modules that read no phase or make events (navigator, 2026-11-30, by the designer's rule that a ring shows a phase the module uses) | Phase Wrap and Fold: one ring, its output, its input spoken as a value; Phase Trigger and Euclidean Rhythm: the phase they read, with event marks; Euclidean in Clock mode: its step position on the ring | Which phase ring is which |
| Polyphony before per-voice data (designer, 2026-11-28) | Voice 1, with one dot labelled "voice 1" | One voice |
| Handles beyond cutoff and resonance (designer, 2026-11-29) | One-Pole one x handle; EQ one per section; Crossover one per split; Spectrum none, Continuous; All-Pass to the taps face, so no face in M2.5 | The response curve's handle |
| Which responses SVF draws (designer, 2026-11-29) | Each patched output's, all in the Audio colour; low-pass when none is patched. Where the names sit: F7, below | The response curve's handle |
| A face and focus (designer, 2026-11-29) | Every face is one focus stop between ports and controls; anything S can read can take focus | A face as a focus stop |
| A handle's name (designer, 2026-11-29) | Its parameter's label and "handle"; two nodes for one parameter never share a name | A face as a focus stop |
| How Divide counts (designer, 2026-11-29) | Events, not samples; both counts reset when the patch opens and on a double-click on the face (and on Reset counts, F10, below) | Divide near zero |
| Naming a phase ring (designer, 2026-11-29) | By what it is and where its phase comes from; an unpatched input's ring shows the bar phase, "input: bar phase" | Which phase ring is which |
| What reduced motion covers (Brylie, 2026-11-29; widened by Brylie, 2026-11-30) | Everything that moves on its own: the faces built, trigger lights (they hold 250 ms, below), the scope, the Level Meter's level history, the XY Scope, and the Spectrum widget and face, each of these displays a still snapshot refreshed once a second and labelled with its age; meters keep their ballistics. The list of 2026-11-29 was the faces, trigger lights, and the scope; Brylie widened it after plan review round 2 | Reduced motion |
| How S speaks (Brylie, 2026-11-29) | The face's whole line in the status line, once per press; no face streams values through a live region | Reading a face's whole state, rule 2 |
| A musical step on a handle (navigator, 2026-11-29) | Not in M2.5: a handle takes its knob twin's step; a parameter's own step is later work | The response curve's handle |
| Moving numbers (designer, 2026-11-28) | Tabular figures, a fixed format per unit, a fixed-width box, and a sign on a value that can be negative | Rule 8 |
| Keys a handle has no use for (navigator, plan review, 2026-11-29) | Home, End, Page Up, and Page Down go on to the canvas, as from a focused knob, so Home frames the patch | The response curve's handle |
| A face's accessible name (navigator, call 14, 2026-11-29) | Stable: its module, its kind of face, and its mode; settings and live values in its description | Rule 2 |
| How S is spoken (navigator, call 13, 2026-11-29) | A status message of its own kind, reported as a status; until the next message or 10 s; hover shows it all; key repeat ignored; a second press speaks it again; the face's description says "Press S to hear the whole state." | Reading a face's whole state |
| Reduced motion's lights and scope (navigator, call 6, 2026-11-29; decided by Brylie, 2026-11-30) | A trigger light holds 250 ms, not a beat, at any tempo and with the transport stopped; the scope's snapshot refreshes once a second, and its age label's hover text names the setting; the activity ring needs no other form. This replaces Brylie's "a light holds for a beat" of 2026-11-29; the Event lanes row and rule 3 follow it | Reduced motion |
| Why the display is still, for a screen reader (accessibility, plan review round 2, 2026-11-30) | The display's description holds its age, the fixed "1 s ago", and the age label's sentence after its values, so the reason is not in hover text alone | Reduced motion |
| Spectrum's face in words (product owner, plan review round 2, 2026-11-30) | "Spectrum. Peak at 220 Hz, minus 12 dB.", the level before the tilt, "Spectrum. Silent." with nothing to show; S adds the tilt and hold when on; with reduced motion, the scope's snapshot form | Spectrum's face |
| Phase Shift's, Scale's, and Clock's handles (navigator, from the designer's boards, 2026-11-30) | Phase Shift's handle is the orange arc between its hands, taking the press at its far end; Scale's Factor has no handle, since the number line drags offsets, limits, and constants; Clock's Width has no handle, since the phase ring drags only a shift or a rotation | Handles on the number line and the phase ring |
| A face under its minimum size (navigator, plan review, 2026-11-29) | Its line as text, wrapped, at `SMALL` or larger, name and mode never cut, live values dropped first, the whole line in hover text | A face on a tile |
| Handles on the number line and the phase ring (navigator, call 5, 2026-11-29) | Only where a parameter exists, from each descriptor | Handles on the number line and the phase ring |
| A scroll on a face (designer, 2026-11-30, F5) | No scroll gesture; a face never takes a gesture the canvas already uses | Handles on the number line and the phase ring |
| SVF's names (designer, 2026-11-30, F7) | Each at its response's feature, stacked as a legend when they would overlap; the focused or hovered curve 1 px thicker; curves of one colour differ by name place and line weight, never by a second hue | The response curve's handle |
| The handle's place (designer, 2026-11-30, F8) | On the first response drawn, at the cutoff; each axis through its twin's mapping; one shared 20 Hz to 20 kHz axis, clamped at its edges | The response curve's handle |
| Resetting Divide's counts (designer, 2026-11-30, F10) | A Reset counts button in the inspector besides the double-click; the hover text says so; not an undo step; every pointer action has a keyboard path | Divide near zero |
| A face and the lookups by name (architecture, plan review, 2026-11-30) | A face is not a control and `binds` nothing; its parameters come from `Widget::handles()`, so every lookup of the control for a parameter finds the knob twin; a focus stop is apart from a control | A face as a panel widget |
| The frequency axis (architecture, by the designer's F8, 2026-11-30) | A handle's x is its frequency in Hz on the fixed 20 Hz to 20 kHz axis, clamped at the edges, not the twin's mapped position; the axis is a behaviour constant | A face as a panel widget |
| A magnitude per output, and Spectrum's probe (architecture, plan review, 2026-11-30) | `magnitude` answers per response; Spectrum's face draws its probe and takes the Spectrum widget's place on its panel | A face as a panel widget |
| A face's role with no handle (architecture, plan review, 2026-11-30) | A group, as with handles, so its description is read | A face as a panel widget |
| The band's values (architecture, plan review, 2026-11-30) | SVF, Ladder, and One-Pole publish the cutoff of their last sample, `cutoff`; EQ and Crossover read their assignments' result; reduced motion keeps four quarter-second ranges | The band |
| Each S press is heard (architecture, plan review, 2026-11-30) | A message kind of its own, reported as `reading`, with a new node for each press, so a press with the same text is spoken again | Reading a face's whole state |
| Divide's counts (architecture, plan review, 2026-11-30) | Two `u32`s in the module, capped at 9,999,999; the reset is the app's, as the meter's Reset clip is, and sends nothing to the engine | Divide near zero |
| A phase ring under reduced motion (navigator, after the product owner's revision 3, 2026-11-30) | Once per beat while the transport runs and drives the ring, directly or through a chain of Phase Reset, Reverse, Scale, and Shift, from a probe on the transport's beat phase; every 250 ms for a free-running phase, a ring cabled from another output, a ring whose cycle is one beat or shorter, and every ring while the transport is stopped | Reduced motion |
| Where a face's live values come from (architecture, plan review round 2, 2026-11-30) | Probes on the outputs that feed it and on its own outputs, each reading carrying the block's signed last sample; a probe on the transport's bar or beat phase for an unpatched phase input; display values only for what no port carries: Divide's two counts and Euclidean Rhythm's `step`, beside the band's `cutoff` | A face as a panel widget |
| A face as a stop and a handle as a target (architecture, plan review round 2, 2026-11-30) | The face is a real stop of the canvas, reached by Tab and a screen reader's Focus; a press on a handle takes the handle ahead of the tile and drags its parameters; a press elsewhere on the face is the tile's | A face as a focus stop |
| A face's and a handle's ring (accessibility, plan review round 2, 2026-11-30) | Inside the face's area, 2 px in; handles kept a margin in from the edges so their rings fit | A face as a focus stop |
| If S is silent (accessibility, plan review round 2, 2026-11-30) | A manual pass with VoiceOver and NVDA; if a press is silent, the status node takes `Live::Polite` while it holds a reading | Reading a face's whole state |
| The WAI-ARIA patterns (architecture, plan review, 2026-11-30) | Each axis is the APG Slider, several handles the Slider (Multi-Thumb) as one Tab stop; the departures are listed with their reasons | A face as a focus stop |

## Out of scope

- The other nine archetypes' renderers, until the first three are built and reviewed.
- Faces on front panels (FR-PANEL-01): they follow once tiles have them.
- The cue bus and listening to a port, shown on the design canvas's patch view.
- Values for each voice on a face ([#950](https://github.com/brylie/LoomDSP/issues/950)); until then, [One voice](#one-voice).

## Open points

The frame budget's rule is agreed; its slice, 4 ms to start, is set by measurement when the first moving face is built (ui-layer.md, section 3, rule 9). The rest are for the M2.5 plan sign-off, each with a recommendation. A point marked Settled keeps its number, because other specs link to points by number.

1. **What Shift does on a handle** (the plan's question B4). Settled (Brylie, 2026-11-29): a handle uses exactly its knob twin's `arrow_step`, Shift finer; a parameter's own musical step is later work, not M2.5 ([ADR-0055](../adr/0055-a-face-handle-steps-as-its-knob-twin.md); rule 1; [The response curve's handle](#the-response-curves-handle); point 9). *Why:* every knob, fader, and XY pad moves 1% of its range per arrow, and 10 times finer with Shift ([panel widgets](panel-widgets.md#shared-rules)), so a handle that stepped otherwise would answer Shift the opposite way to its twin, and rule 1's reason, that a player who learns the knob knows the handle, would not hold.
2. **Response curve modules beyond cutoff and resonance.** Settled (designer, 2026-11-29): as recommended, with All-Pass on the taps face and no face in M2.5 ([The response curve's handle](#the-response-curves-handle); Decisions).
3. **Which response SVF draws.** Settled (designer, 2026-11-29): each patched output's; low-pass when none is patched. Where the names sit settled by the designer, 2026-11-30 (F7) ([The response curve's handle](#the-response-curves-handle); Decisions).
4. **A face as a focus stop.** Settled (designer, 2026-11-29): every face is one stop between ports and controls ([A face as a focus stop](#a-face-as-a-focus-stop); Decisions).
5. **What reduced motion covers beyond faces.** Settled (Brylie, 2026-11-29, and widened on 2026-11-30): everything that moves on its own, which in M2.5 is the faces built, trigger lights, the scope, the Level Meter's level history, the XY Scope, and the Spectrum widget ([Reduced motion](#reduced-motion); Decisions).
6. **How Divide counts.** Settled (designer, 2026-11-29): events, not samples; reset when the patch opens and on a double-click ([Divide near zero](#divide-near-zero); Decisions).
7. **What a single ring is called, and the unpatched phase input.** Settled (designer, 2026-11-29): a ring is named by what it is; an unpatched input's ring shows the bar phase ([Which phase ring is which](#which-phase-ring-is-which); Decisions).
8. **The Curve module's docked editor.** The design canvas now draws it as a larger view over the canvas, as [panel widgets](panel-widgets.md#larger-view) describes, not as a dock below the canvas. It is settled in [#952](https://github.com/brylie/LoomDSP/issues/952), which builds it, not in M2.5; the conflict is recorded there (2026-11-29).
9. **The musical step on a handle.** Settled (navigator, 2026-11-29): not in M2.5; a handle takes its knob twin's step ([The response curve's handle](#the-response-curves-handle); Decisions).
10. **S without a live region.** Settled (Brylie, 2026-11-29): S puts the line in the status line, once per press ([Reading a face's whole state](#reading-a-faces-whole-state); Decisions).
11. **A face and its knob twin in the tree.** Settled (designer, 2026-11-29): a handle's name adds "handle" ([A face as a focus stop](#a-face-as-a-focus-stop); Decisions).
12. **Reading the system's motion setting.** Settled (Brylie, 2026-11-29), as recommended: the window shell reads it through `objc2-app-kit` on macOS, `windows-sys` on Windows, and `zbus` to the desktop portal with a short deadline on Linux, as target-only dependencies inside `loom-ui`'s `shell/`. The first read reports Reading, counted as motion reduced, for at most 500 ms, then `Unknown` if nothing answered; a later answer is applied when it arrives, and a read on window focus that fails keeps the last value (navigator, reconciling security, accessibility, and architecture, 2026-11-30). How, with the versions, the thread, and the deadline: [UI layer](ui-layer.md), section 2, rule 12; what the player sees: [preferences](preferences.md#reduced-motion).
13. **A face's display values keep its module running.** Settled (navigator, 2026-11-30): accepted for M2.5, as recommended below; a face's display values keep its module scheduled, as a light's display values do today (Decisions). The question: The compiler schedules every module that declares a display value, whether or not anything shows it (FR-GRAPH-09, `reaches_a_root` in `loom-core/src/compile/order.rs`). So once SVF, Ladder, and One-Pole declare `cutoff` ([The band](#the-band)), Divide `guards` and `clips` ([Divide near zero](#divide-near-zero)), and Euclidean Rhythm `step` ([Which phase ring is which](#which-phase-ring-is-which)), each runs even when nothing it outputs is heard, as Envelope and the other modules with a display value run today. *Recommendation:* accept it for M2.5: one filter or one divide per block is small, and the face of an unpatched module still shows what it would do. Narrowing the rule, so that a display value keeps a module running only while its face is on screen, is a change to the compiler and to FR-GRAPH-09's roots, which no M2.5 issue makes.
