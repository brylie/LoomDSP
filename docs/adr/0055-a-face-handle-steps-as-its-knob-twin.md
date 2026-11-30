# ADR-0055: A face handle steps as its knob twin

- **Status:** Accepted
- **Date:** 2026-11-29
- **Related requirements:** NFR-UX-01 (keyboard and focus), NFR-UX-06 (screen readers), FR-CANVAS-14 (module faces)
- **Related decisions:** [ADR-0053](0053-module-anatomy-and-face-archetypes.md) (module anatomy and face archetypes), [ADR-0041](0041-own-ui-layer.md) (our own UI layer), [ADR-0054](0054-one-style-definition-in-its-own-crate.md) (one style definition, decided with this one)
- **Supersedes:** [ADR-0053](0053-module-anatomy-and-face-archetypes.md) in part: in "Every handle has a knob twin", the sentence "A focused handle moves by one display step with the arrow keys, and by ten with Shift". Everything else in ADR-0053 still holds.
- **Specification:** [Module faces](../design/module-faces.md), rule 1, [A face as a panel widget](../design/module-faces.md#a-face-as-a-panel-widget), and [The response curve's handle](../design/module-faces.md#the-response-curves-handle); [Panel widgets, Face](../design/panel-widgets.md#face)

## Context

A handle on a module face edits a parameter that also has a knob, its twin (ADR-0053). ADR-0053 gives the handle "one display step with the arrow keys, and ten with Shift". But every knob, fader, number, and XY pad moves 1% of its range per arrow and 10 times finer with Shift. One function says so, `arrow_step` in `crates/loom-canvas/src/controls.rs`, and a screen reader's Increment and Decrement call it too. ADR-0053's own reason for twins is that a player who learned the knob knows the handle. With ADR-0053's sentence, a handle and its twin would answer Shift in opposite ways.

## Options considered

1. **C. A handle moves exactly as an arrow on its knob twin does,** 1% of the range and 10 times finer with Shift, through the same `arrow_step`, called with the twin's widget kind. One parameter has one step, on the knob, the handle, and a screen reader's slider.
2. **D. ADR-0053's line: one display step, and ten with Shift,** on handles only. A handle and its twin would then answer Shift in opposite ways.
3. **E. Shift coarser on every control,** knobs included. This changes how every control feels today, and departs from the UI layer's slider keys (section 6, rule 10) and the canvas's ([panels](../design/panels.md), Interaction).

## Decision

Option C (Brylie, 2026-11-29, in answer to the M2.5 plan's question B4, before the plan sign-off, as the plan recommended). A face handle uses its knob twin's arrow step on each axis, and Shift is finer. A parameter that needs a musical step declares it once, for its knob and its handle together. That step is later work, not M2.5.

*Why:* a handle is a shortcut to a parameter that already has a knob, so a player who learned the knob knows the handle, as ADR-0053's own reason for twins says. The arrow steps of every control are already one function that the keyboard and the screen reader share. The WAI-ARIA slider pattern gives larger steps to Page Up and Page Down and says nothing of Shift, so Shift keeps one meaning on every control.

## Consequences

- **`arrow_step` stays the one place** that says what an arrow does to a parameter: on a knob, on a handle, and on a screen reader's slider for either.
- **ADR-0053's rule** now reads: a focused handle moves as an arrow on its knob twin does, and Shift is finer. Rule 1 of [module faces](../design/module-faces.md) says so.
- **A musical step is new work.** Today `ParamSpec::key_step` acts only on a number widget and the registry refuses it on a logarithmic parameter, so a musical step on a cutoff, declared once for knob and handle, is new work. Until it exists, a handle on SVF's cutoff moves 1% of its 20 Hz to 20 kHz range per arrow, about 1.2 semitones.
