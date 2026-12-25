# Control Ranges Specification

A choice of ranges for wide controls, such as Depth and Offset's depth, so a player can make a knob fine and safe for the job it does in a patch.

- **Kind:** living specification.
- **Status:** Implemented ([#122](https://github.com/brylie/LoomDSP/issues/122)), except the manual check below. Refined on 2026-11-15 for [#675](https://github.com/brylie/LoomDSP/issues/675): [Showing the value](#showing-the-value) and Voice spread's `amount`.
- **Decision behind it:** none yet. It extends [parameter mapping](modulation.md#parameter-mapping) (Agreed) and does not change a decision.
- **Use case and requirements:** FR-MOD-09 (proposed here), FR-MOD-03, FR-MOD-08, FR-SIG-03.
- **Background:** [Why feedback FM turns to noise](../learn/feedback-fm.md): exponential pitch, the one-sample loop, and aliasing at high depth.
- **Issues:** [#121](https://github.com/brylie/LoomDSP/issues/121) (the problem that started this), [#122](https://github.com/brylie/LoomDSP/issues/122) (this spec).
- **Code:** `ParamRange`, `ParamSpec::ranges`, `in_range`, `ParamSpec::load_range`, and `check_ranges` in `kudelma-core/src/descriptor/param.rs`, and `ModuleDescriptor::load_range` in `kudelma-core/src/descriptor.rs`; `Node::spec` in `graph.rs`; `Controller::set_range`; the ranged specs in `ParamFill` (`compile/schedule.rs`) and `MidiMapOp` (`midi_map.rs`, built in `compile/midi_maps.rs`); `WIDE_RANGES` in `kudelma-modules/src/math.rs` and `SCALE_RANGES` in `kudelma-modules/src/level.rs`; `ranges` in `kudelma-patch`; the **Range** selector in `kudelma-app/src/inspector.rs`; the value text in `param::format` (`kudelma-app/src/param.rs`).

## Goal

Constant and Depth and Offset are general math modules. Their parameters go from -10 to 10, because a cable may carry anything from a tiny pitch offset to a full "10 V" signal (ADR-0007). One knob over that whole span is too coarse for most jobs.

In `patch-library/patches/fm-feedback.ron`, a Depth and Offset's depth sets the feedback FM depth. The musical zone is about 0 to 0.1. The knob goes to 10, which is 100 octaves of pitch swing, and a small turn makes harsh noise ([#121](https://github.com/brylie/LoomDSP/issues/121)). The player wants to say "this knob goes from -0.1 to 0.1 here", and then turn it freely.

Eurorack modules do this with a range switch (for example an offset generator with a 5 V and a 10 V setting). VCV Rack and Bitwig Grid modules often let you choose an output or value range the same way.

## Behaviour

- A parameter that offers ranges shows a **Range** selector next to its slider in the inspector. The tile's knob has no selector; it uses the selected range.
- The choices are a fixed list for each parameter. For Constant `value` and Depth and Offset `depth` and `offset` (Depth and Offset's list starts with the first row; Constant's with the second):

| Name | Value at the knob's minimum | At its maximum |
|---|---|---|
| -0.01 to 0.01 | -0.01 | 0.01 |
| -0.1 to 0.1 | -0.1 | 0.1 |
| -1 to 1 | -1 | 1 |
| 0 to 1 | 0 | 1 |
| -5 to 5 | -5 | 5 |
| 0 to 5 | 0 | 5 |
| -10 to 10 | -10 | 10 |
| 0 to 10 | 0 | 10 |

- The knob, the inspector's value box, keyboard steps (1% and 0.1% of the range), and double-click reset all work inside the selected range. A full knob turn covers the selected range, so -0.1 to 0.1 is 100 times finer than -10 to 10.
- Each module instance keeps its own choice. Two Depth and Offset modules can have different ranges.
- The choice is saved in the patch file, next to the parameter values:

```ron
PatchModule(id: 5, kind: "core.level.depth-offset@1", params: {"depth": 0.08}, ranges: {"depth": (-0.1, 0.1)}),
```

- To move a signal further than a range allows, the player chooses a wider range, or adds a second Depth and Offset after the first.

## Rules

1. **A range limits the control, not the signal.** The selected range clamps the parameter value only. A signal arriving on a cable is never clamped by it. *Why:* cables are polymorphic and unclipped (ADR-0007, FR-SIG-03). Protection against hot signals belongs to the modules that need it and to the final output ([#121](https://github.com/brylie/LoomDSP/issues/121)), not to a knob setting.
2. **Ranges are declared by the module author.** `ParamOptions`, in each `ParamSpec`, gets an optional list of ranges and a default choice. Every range lies inside the parameter's `min` and `max`, which stay the outer limits the engine enforces. *Why:* the author knows which spans make sense. A fixed list keeps the inspector simple and keeps patches portable.
3. **Only linear, not whole-number parameters can offer ranges.** The registry refuses others. *Why:* a logarithmic range needs a minimum above 0, and whole-number parameters already step one value at a time. Neither need has come up yet.
   - **A time that must reach 0 takes the [time mapping](modulation.md#parameter-mapping) instead of a range:** 0 at the bottom, then logarithmic from 1 ms, so the short times get the travel a short range would give them. Its value itself snaps: `ParamSpec::clamp` makes a time between 0 and 1 ms exactly 0, so 0.0005 s is stored, played, and shown as "0 ms", and the first stop above 0 is 1 ms. The Envelope's `delay` and `hold` are the exception: they keep a range switch ([envelope](envelope.md)).
4. **The selected range replaces `min` and `max` in the mapping.** `normalize` and `denormalize` take the selected range (`ParamSpec::in_range`), so the inspector, the tile knob, MIDI control changes, and the engine's modulation all agree. A mapped MIDI control sweeps the selected range, as the knob does. A sub-patch's exposed range narrows it further for MIDI, so hardware sweeps what the surface control spans ([sub-patches](sub-patches.md#exposing)). *Why:* rule 3 of [Modulation](modulation.md#rules): every user of a control maps through the same functions. Modulation depth then means "a share of the selected range" (FR-MOD-08), which is the point: depth 0.1 on a -0.1 to 0.1 gain is a small, musical move.
5. **Modulated values clamp to the selected range** (FR-MOD-03). *Why:* the player chose that range to be safe. Modulation must not leave it.
6. **Switching to a smaller range clamps the value into it. Switching to a wider range keeps the value.** *Why:* the knob always shows the real value, as the modulation arc does. A player who picks a smaller range is asking for safety, so the value moves into it. A wider range never moves the value, so switching up is never a jump in sound. Rescaling the value to keep the knob position (the other option) would make -0.1 to 0.1 to -10 to 10 a 100 times jump in one click.
7. **Ranges never change a saved value on load.** "Smallest" means the first range in the list that holds the value: the list goes from the smallest up, and for equal spans a bipolar range comes before a unipolar one, so gain 5 gets -5 to 5, as the acceptance criteria say. If no listed range holds the value, the module gets the parameter's full range. Only ranges other than the default are saved. This covers every value the loader accepts today: finite and inside the parameter's outer `min` and `max`. Other values are handled as now, by `ParamSpec::clamp` (out of range is clamped, NaN becomes the default). Ranges add no new change. A module saved without a range for a parameter gets the default range if its value fits. Otherwise it gets the smallest range in the list that holds the value. Where a surface gives the parameter a narrower range, the range it gets holds that too ([sub-patches](sub-patches.md#flattening), rule 12). A saved range that is not in the list, or that does not hold the saved value (for example gain 5 saved with -0.1 to 0.1), is treated the same way: the smallest range in the list that holds the value is selected, and the loader reports it. *Why:* patches made before ranges existed, or with a later build, must sound exactly as saved.
8. **The range goes to the audio thread only as prepared data.** It lives in the graph and the patch. Once built, and before modulation exists, the controller clamps values to it before sending them, and the engine keeps clamping to the outer `min` and `max`. When modulation is built, the engine needs the selected bounds for rules 4 and 5, because it maps and clamps modulated values per sample. The compiler then puts each modulated parameter's bounds into the schedule, as it does for other prepared data, so the audio thread only reads them. It does the same for each MIDI-mapped parameter: the span a control change sweeps, the selected range narrowed by an exposed range (`Node::midi_spec`). *Why:* the engine must enforce the range that modulation uses, and preparing it on the control thread keeps the audio thread free of allocation and locks.
9. **A range change keeps a modulated glide going.** The engine's base smoother runs in the control's 0 to 1 position. When the range changes, the glide continues from the value it had reached, placed in the new range, toward the new base. *Why:* resetting would jump the sound, and carrying the old position over would pass through values that were never set. (Decided while building, as asked in [#122](https://github.com/brylie/LoomDSP/issues/122).)
10. **Range names come from their bounds.** The inspector shows "-0.1 to 0.1", never a word like "fine". *Why:* plain numbers need no translation and say exactly what the knob does.
11. **While a narrower range is set, the list offers only the choices that hold it.** A narrower range is the one a [sub-patch's surface or the front panel](panels.md#edit) gives, and of several the part they share. An exposed parameter has no Range list, since its surface gives its range. So the rule shows on a [range widget](#ranges-on-a-range-widget) with one parameter exposed: the other one's list offers what holds the narrower range of both. Full is always offered. A file or a swapped part can come with a selected range that does not hold it: that one stays selected and in the list until another is picked. *Why:* a smaller control range would push the value out of the narrower one. *Why not dimmed:* as with the rows of a widget, what does not apply is not there.

## Ranges on a range widget

Two parameters on one [range widget](panel-widgets.md#range) share one selected control range.

- Selecting a range on either parameter selects it for both, as one undo step. Rule 6 applies to both values.
- On load, the pair keeps a saved range they share, if it is listed and holds both values. With no saved range, it uses the default range if that holds both values. Otherwise both use the smallest listed range that holds both values. A typed value outside the selected range also selects the smallest listed range that holds both values. Rule 7 still holds: no saved value changes. A saved pair of different ranges is reported as a note, as a saved range that does not hold its value is.
- A mapped controller or a modulation assignment on either parameter uses the shared range.
- *Why:* both handles sit on one track, so one position must mean one value. With separate ranges, a handle would stop partway along the track with nothing on screen to explain it, and the two modulation bars would use different scales.

## Showing the value

The text that shows a linear parameter's value has enough decimals that one 1% step of the selected range changes it, on any range whose span is 0.01 or more.

- **Which parameters.** The rule applies only to a parameter with `ParamMapping::Linear` that is not a whole number. A whole number always shows no decimals, on any range. A logarithmic parameter and a choice keep their text. A level in dB has the one format of a knob and a face ([module faces](module-faces.md), rule 8): one decimal, with its sign when it can be negative. A level whose span is 10 dB or less, which only an exposed range gives, shows the digits of the rule below instead, so one 1% step still changes it. A time in seconds has the one format for seconds ([module faces, The taps face](module-faces.md#the-taps-face)). A linear time takes, in each band of that format, at least the decimals that make one 1% step of the selected span change its text, as a short dB range does: a linear time on 0 to 2 s reads "1.50 s" where the format alone would read "1.5 s". The decimals follow the span, never the value, so a knob's text keeps its width within a band. A surface control that reads as [a share of its range](panels.md#values-on-the-front-panel) shows a percent instead.
- **The rule.** `param::format` takes the span, `max - min`, from the spec it is given. The callers pass the ranged spec (`ParamSpec::in_range`, as `Node::spec` gives it), so the span is the selected range's. When the span is under 0.1, the value shows 4 decimals. Otherwise the value's size gives its decimals: 0 for 1,000 and up, 1 from 100, 2 from 1, and 3 below 1. These are the most decimals a value shows. A tile, a knob, and a face then show no more than the decimals of the parameter's larger bound, by the same size rules, but at least enough that one 1% step of the span changes the text (`a_parameters_values_read_alike`). So every value of one parameter reads alike: Remap's −1 to 1 reads "+0.00" beside "+1.00", not "+0.000" (a bipolar value shows its sign: [panel widgets, Number](panel-widgets.md#number)), and 0 to 1000 reads "5" and "440". *Why:* a third decimal that a 1% step never moves is noise, and a column of values in mixed widths is harder to read at a glance. The typed field keeps every digit (`param::format_exact`). A value typed from a book or a design tool rather than swept, such as Biquad's five coefficients, keeps a fixed number of decimals on the tile and in the field alike (`ParamSpec::typed`, 4 for a coefficient), so the tile confirms what was typed: "-1.8227" (`a_typed_coefficient_shows_its_digits`). So -0.01 to 0.01 shows 0.0004, -0.1 to 0.1 shows 3 decimals, and 0 to 1 shows 1.00 and 0.25. A span under 0.01, which only a sub-patch surface's exposed range can give, still shows 4 decimals, so a 1% step there may not show.
- **Bad spans.** The span is computed in `f64`, so `max - min` of two finite `f32` bounds cannot overflow. A span that is not finite, or not above 0, uses the value's size alone. *Why:* a sub-patch surface's exposed range comes from a patch file and is checked only by `is_span` (`kudelma-patch/src/hierarchy.rs`), so the span must not be trusted. The rule itself never asks for more than 4 decimals; a cap of 6 decimals guards any span the rule cannot otherwise reach, and is never met by it. *Why a threshold for the fine span:* below a span of 0.1 the rule asks for 4 decimals outright. The 1% step of a wider span is computed in `f64`, with a small allowance, because `ceil(-log10(span / 100))` in `f32` gives 3 decimals for a span of 1.0.
- **Who calls it.** The tile's knob and range values (`scene.rs:585` and `:601`), the inspector row (`inspector.rs:648` and `:676`), a sub-patch surface's controls (`surface.rs:461`), the range note that shows what a mapped controller sweeps (`inspector.rs:759`), and the inspector draft's baseline, the text Enter compares a typed value with (`shown_value_text` in `controls.rs`). Hover text shows no value, so it does not call it.
- **A true minus sign.** A negative value shows the minus sign (U+2212), never a hyphen: "−1.00", "−0.938 dB". `param::format` and `param::format_exact` write it for every kind of value, and a face's `value_words` does too, as do the shared texts a readout, a time, a note's cents, a percent, a ruler's ticks, and a meter's words are written with (`kudelma_core::minus_signs`), so a module never writes its own. Typing either sign reads back (`ParamSpec::read_value_text`). The screen reader hears "minus", and the node's number stays negative. *Why:* every digit is one width (ui-layer.md, section 8, rule 6), the minus is as wide as the plus, so "+0.42" and "−0.42" are one width, and beside a digit of one width a hyphen sits apart and can read as a dash or a subtraction (designer, 2026-12-20).
- **The screen reader hears the shown text.** A control's node in the accessibility tree (a knob, a fader, a number) and an inspector row take their description from the text the screen shows: `widget_node` in `crates/kudelma-app/src/a11y/tree.rs` uses `widget.text` for a tile control, and `value_control` in `crates/kudelma-app/src/inspector/access.rs` uses the row's shown value. So a screen reader hears the same "+0.0003" the screen shows. The node's numeric value is still the parameter as a number. `ParamSpec::value_text` describes only the pieces of an XY pad and a range (the piece path, about `a11y/tree.rs:1110`). `value_text` is unchanged.
- **The inspector's draft.** Enter on a value field commits nothing when the text is the text the field already showed (`submit_value_draft` in `crates/kudelma-app/src/controls.rs`). That baseline must be the text the row shows: taken from the shown row's text, or formatted with the spec of the row's `control_target` (`crates/kudelma-app/src/surface.rs`), so a sub-patch surface row uses its exposed range. It must not come from a lookup by module and parameter, because a surface row and the inner module's row share that key. With the descriptor spec, an untouched 0.0004 would compare as "+0.000" against "+0.0004", and Enter would commit a change and add an undo step. Typing (`type_value_draft`) keeps parsing with the descriptor spec, on purpose: parsing does not round, and a typed value is clamped later as any edit is.
- **Which step is visible.** On a span of 0.01 or more, the 1% arrow-key step ([panels](panels.md), Keyboard) always changes the text. The Shift fine steps may not: Shift with an arrow key moves 0.1% of the range, and Shift-drag is 10 times finer than a drag. *Why only 1%:* showing every 0.1% step would need a fifth decimal on a fine range, more digits than a tile or a row reads at a glance.
- *Why the rule:* on a fine range a value such as 0.0004 would show as "0.000", and a 1% step would change nothing on screen. The player cannot tell what the knob is set to.

## Acceptance criteria

- [x] The registry refuses a range outside the parameter's `min` and `max`, a range with `min >= max`, a default range not in the list, a default value outside the default range, and ranges on a logarithmic or whole-number parameter.
- [x] Constant `value` offers the seven ranges in the table from -0.1 to 0.1, and Depth and Offset `depth` and `offset` all eight, each with the default range from Open points (-1 to 1).
- [x] `normalize` and `denormalize` with a selected range map its bounds to positions 0 and 1, and clamp out-of-range values and NaN as they do today.
- [x] Selecting a smaller range clamps the value into it. Selecting a wider range leaves the value unchanged.
- [x] The tile knob and the inspector's value box span the selected range. Keyboard steps are 1% and 0.1% of it.
- [x] A patch saves and reloads the selected ranges.
- [x] Every example patch loads with the same values as before. A value outside the default range (for example a gain of 5) loads with the smallest range that holds it.
- [x] A saved range that does not hold the saved value (gain 5 with -0.1 to 0.1) loads with the value unchanged, the smallest range that holds it (-5 to 5), and a report. The report is a note that `kudelma` prints and the app shows in its status bar.
- [x] Two instances of one module keep separate ranges.
- [x] [Showing the value](#showing-the-value) (tests in `crates/kudelma-app`):
  - 0.0004 on -0.01 to 0.01 shows "+0.0004" (signed, as a bipolar value), and one 1% arrow-key step on the tile knob changes the text;
  - a knob's and an inspector row's accessibility node read the same text the screen shows;
  - 1.0 on 0 to 1 shows "1.00";
  - 0 on -1 to 1 shows "+0.00" on a signed parameter and "0.00" on an unsigned one, and 0.25 on 0 to 1 shows "0.25": a parameter's values read alike (`a_parameters_values_read_alike`, `a_bipolar_value_shows_its_sign`);
  - a whole number shows "1", on any range;
  - a logarithmic parameter shows the same text as today;
  - spans of 0, 1e-45, -3e38 to 3e38, and NaN give a short string with no panic;
  - Enter on an untouched draft of a value on -0.01 to 0.01 commits nothing and adds no undo step;
  - typing "0.000" and Enter sets the value to 0.
- [ ] Manual: in `fm-feedback.ron`, with the feedback Depth and Offset's depth on -0.1 to 0.1, a full knob turn moves from a pure tone to a bright one without the harsh noise from #121.

## Out of scope

- Ranges the player types in. A fixed list first; a custom range can come later if the list proves too small.
- A range selector on the tile. The inspector is enough for now; a panel selector widget is part of FR-PANEL-02 (M3).
- Ranges on logarithmic or whole-number parameters (rule 3).
- Clamping or limiting signals on cables, and clipping at the output. Those are separate fixes, tracked in [#121](https://github.com/brylie/LoomDSP/issues/121).
- Exposing a parameter's range from a sub-patch (FR-ENCAP-03, M2).

## Open points

- **Default range: -1 to 1** for every parameter on these lists (decided in [#122](https://github.com/brylie/LoomDSP/issues/122)). It is safe and fits pitch and audio. Depth and Offset's default depth of 1 sits at the top of the knob, which is the natural place for "unity", and 0 in the middle, so the knob is an attenuverter. *Why not -10 to 10:* it keeps today's feel but is not safe by default, which is the reason for this spec.
- **Rule 6 is confirmed:** a smaller range clamps the value, a wider range keeps it.
- **Clamp** `low` and `high` offer the same list, with the default range -1 to 1. A patch whose limits lie outside it loads with the first listed range that holds them.
- **Depth and Offset** ([M1 modules](p1-modules.md)) `depth` and `offset` offer one list: -0.01 to 0.01, then the seven above, with the default range -1 to 1 ([ADR-0072](../adr/0072-math-modules-are-single-purpose.md)). *Why the extra -0.01 to 0.01:* a vibrato or drift depth of 0.002 is one 1% step on -0.1 to 0.1, and sits at 60% of the knob on -0.01 to 0.01. *Why one list for both:* an offset on a pitch is as fine as a depth: a semitone is about 0.0083. A Depth and Offset saved with a depth or an offset outside -1 to 1 loads on the first listed range that holds it, so a depth of 4 loads on -5 to 5. A patch that wants a finer range than the default saves it.
- **Voice spread** `amount` ([polyphony](polyphony.md#voice-spread-mt-voice-03)) offers -0.01 to 0.01, -0.1 to 0.1, -1 to 1, and -10 to 10, with the default range -0.1 to 0.1. *Why its own list:* a detune of a few cents is about 0.0003, which no knob on the math list can set; and a Spread on a pitch cable should start within ±1 octave.
- **Ranges from what is connected.** Could a range follow the signals around the module? [Port ranges](port-ranges.md) (Draft) proposes that ports declare nominal ranges and that the inspector offers a one-click **Match** for the Range selector. It never changes a range or value on its own, because that would break rules 6 and 7 here. Nothing in this spec waits for it.
- **Other parameters.** Phase `tune` and `octave` are already in musical units and probably need no ranges. Check each new module as it comes.
- **Explainer.** Written: [Why feedback FM turns to noise](../learn/feedback-fm.md).
