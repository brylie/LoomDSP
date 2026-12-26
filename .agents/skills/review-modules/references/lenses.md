# Lenses for a module design audit of Kudelma

Each lens says what to compare, where to find it in the table, and what to check before calling something a finding. The examples are from the audit of December 2026 on `main` at f0f8e509f (`docs/research/2026-12-06-module-audit.md`). Module code, names, and line numbers have moved since; use an example to find the pattern, not the place.

The examples are that audit's conclusions. They are a map of where to look, and they anchor: a reader who knows what the last audit found tends to find it again and little else. So read the table and the code for the case in front of you before the example that matches it. At least one of that audit's proposals, the joining style for IDs, was argued the other way within a day. The spec at HEAD is the rule. This file is not.

## Contents

1. Purpose
2. Names
3. Categories
4. Units, ranges, and saved values
5. Ports
6. Behaviour against text
7. Panels
8. Example and library patches
9. Catalogue and specs
10. Choices that look like drift and are not
11. Traps that gave false findings

---

## 1. Purpose

Does each module have one job, and is it the only module with that job?

- For each module, write its job in one sentence from its summary. Two modules with the same sentence, or one module whose sentence needs "and", is a candidate.
- Look for a parameter that turns a module into its neighbour: a fixed gain on a module beside an amplifier, an offset on a module beside an adder. Ask what a user loses if the parameter goes.
- Look at slot roles in the script's Roles view. A module that fills a role should work with only the role's ports patched. A modulator that makes nothing until a trigger arrives fills the role on paper only.
- A role no module fills, and a module that fits a role and does not declare it, are both worth a line.

Before reporting: the catalogue may say why two similar modules both exist. Read both entries.

## 2. Names

A user learns a word once and expects it to mean the same thing on the next module.

- **A word with two jobs.** The Words view, and "One parameter ID, several meanings". In 2026-12, "Rate" was a frequency in Hz on one module and a note length on another, and "Step" was a mode, an input, an output, and a unit of movement. For each word used widely, write what it means on each module; report it when the meanings differ and a user would trip on it.
- **A job with several names.** Read the gate-inputs view. In 2026-12 the input that moves a sequence one step on had four names across five modules, and three different answers to "what plays first after a reset". Pick a job (advance, reset, hold, pick one of N, wet and dry mix, output trim) and list every module that does it.
- **A choice value that is also a port or parameter of the same module.** The script lists them. "Select" as a mode beside an input called Select reads twice.
- **A lone output: `out`, or the signal's name?** `in` and `out` are the common names, and a module may still call its one output `gate` because its spec says so. When each module follows its own spec and no rule covers the collection, the missing rule is the finding, and usually a small one.
- **ID styles.** The ID styles view. A convention with three exceptions is a convention; say which side is the odd one, and check whether a spec has chosen. Look at how numbered ports are written (`in1`), at one-letter and abbreviated IDs, and at whether an output that passes its input through has the input's name.
- **Labels.** Sentence case or Title Case is a rule in the text spec; check the spec says what the code does. Jargon in a label is a finding when a plain word exists.
- **Module IDs against categories** are in section 3.

Before reporting: a name is frozen, a label is not. Say which one you mean. `in` and `out` carrying different signal types on different modules is the design.

## 3. Categories

- The Families and categories view. A category with one module, and a module whose ID prefix names another category, are candidates.
- Ask where a user would look for the module in the browser, not where its code lives.
- Two families that each hold half of one idea (a time-based effect split between "time" and "effects") cost a user a search.

Before reporting: the module browser spec may group by something other than the ID prefix. A thin category may be waiting for modules the catalogue already plans.

## 4. Units, ranges, and saved values

This lens finds the costliest drift, because a saved patch holds the number.

- **What a patch saves.** Read how the patch format stores a parameter and a choice. In 2026-12 a choice was saved as its position in the list, so adding a value at the front of one list changed what every saved patch meant, and three modules that shared a list of note lengths numbered it three ways. Check the Choices view for lists that overlap without being equal, and for a list with a value added at the front.
- **One idea, one saved unit.** The Units view. A share of a whole as 0 to 1 on some modules and 0 to 100 on others. A level in dB saved as dB on one module and as a linear gain shown in dB on another. The help page shows the displayed range; the descriptor shows the saved one. Read both, and check what a hand-written patch must contain. A quick render settles it: give two modules the "same" value and measure.
- **Curves.** The Ranges and defaults view. A time or a frequency on a linear knob puts most of the useful range in the first few percent. A default at 1% of the travel is the sign.
- **Whole numbers.** A parameter the code rounds should be declared whole, so the knob steps and the text shows no decimals.
- **Two-value parameters.** One form for on and off across the collection. Read how the inspector decides to draw a switch; a parameter with no choice names may be drawn as a slider.
- **Ceilings and floors.** Where a control signal is clamped at 0, ask what happens above 1, most of all through an exponential curve. Render it with a small input, so the output stays below the clip.
- **Defaults.** Add the module to an empty patch in your head, or in a render: does it make a sound, pass its input, or do something a user must first undo?
- **Ranges of the same parameter on sibling modules.** Cutoff from 20 Hz on one filter and 1 Hz on another may be right; say why or report it.

Before reporting: read section 11 on modulation depth. Storage units do not always reach the user.

## 5. Ports

- **Declared against real.** An output declared unipolar that goes negative, or declared a trigger and held high. `docs/design/port-ranges.md` says what a declaration means. Noise shaped by a filter can exceed 1; measure the peak.
- **Unpatched means normalled** (the ADR on normalled inputs; `ls docs/adr | grep -i -E 'normal|gate|signal'` finds it and its neighbours, and `crates/kudelma-modules/tests/normals.rs`). Search for `is_connected` and `uses_default`; each use must be one of the switched inputs the ADR lists. A module must not make its own default in code. Then check the other side: does an unpatched module behave like its patched siblings? In 2026-12 two modules that follow the bar with no cable ignored the transport's stop and reset, because their `process` never read the transport.
- **A jack that shares a parameter's name.** The script lists them. What does a cable add, and in which unit: pitch on a cutoff, seconds on a time? One answer per unit across the collection.
- **Stereo and voices.** `docs/design/stereo.md`: an input that only steers may fold to mono; an input that carries audio should run per channel. A math module that suits audio and folds a stereo cable loses a channel silently. Render a left-only signal through it.
- **Gates and triggers.** The gate threshold and its hysteresis are in an ADR; find the current one. A trigger output is one sample; a trigger input counts rising edges through the shared edge detector.
- **Index and share.** A "which one of N" output that is an index, wired to an input that reads a share of the range, selects the wrong item with no error.

Before reporting: follow the value from the descriptor through `process` to the output. "Unclamped" and "clamped somewhere else" look the same in a descriptor.

## 6. Behaviour against text

- For each module, read the summary, every port and parameter sentence, the hand-written notes, and the spec section, then the code. Quote both sides where they differ.
- Look hardest at numbers in text: a time constant, a threshold, a "60 dB", a "one sample". They are the first to go stale.
- A sentence true of the algorithm and false at the ends of the range (zero time, zero steps, crossed limits) is still wrong.
- Edge cases the text does not mention: NaN or infinite input, division near zero, a minimum above its maximum. If the code guards them and the text says so, that goes in "What looked right".

Before reporting: decide which side is wrong. If the code follows an Agreed spec and the help text does not, it is a text fix (low freeze risk). If the code departs from the spec, say so and do not guess which the designer meant.

## 7. Panels

Read panels from the help pages' Panel list and the descriptors. For how one module looks on screen in all its states, the tool is `/ux-review` and a module sheet; this audit only compares.

- Sibling modules (the oscillators, the filters) lay the shared controls out in the same order.
- A named choice is a compact select list (the visual system and widget specs say which widgets exist).
- **For every choice, ask what the player decides** (panel-widgets.md, "Which choice widget?"). "Does it do this or not" is a switch with one name, and any amount is a setting of its own. Two equal names are a two-way box. A list is for three or more. Flag every two-name list on a tile, and every list that starts with "Off" or mixes "Off" with amounts. The registry test `a_choice_widget_fits_its_choices` catches part of this. The split between a switch and a two-way box needs a reader.
- A parameter with no widget, and a widget for a parameter a mode ignores, are worth a line.
- Number box or knob for a whole number: one answer for one kind of value.

Say in "Not checked" that panels were not looked at on screen, unless sheets were drawn.

## 8. Example and library patches

An example is copied. A habit it shows becomes the idiom.

- The Patches view says which modules the examples lean on and which no example uses. A module no example uses may be fine; a common job shown with the wrong module is not.
- For each patch and each help page example, ask: is this the module a careful user would reach for? In 2026-12 many examples used a general multiplier as a volume control beside a module made for it, and cabled full-scale signals straight into a cutoff jack.
- Constants written as long decimals where a typed constant module exists; an envelope with sustain 0 where a two-stage mode exists.
- Comments in a patch that no longer match its wiring.
- Newer patches often show the better habit. Name them as the model.

Before reporting: check the open pull requests. Example sweeps are often in flight.

## 9. Catalogue and specs

- A catalogue entry marked planned or specified for a module that is built, or the reverse.
- A spec that states a rule the code does not follow across the board (label case, a threshold). Report it once, against the spec, with a count from the table.
- AGENTS.md's one-page summary against the ADRs it cites. A superseded number there misleads every new session.
- "See also" lists on help pages that name modules that no longer exist or miss the obvious neighbour.

These are low freeze risk and cheap. Group the small ones into one finding.

## 10. Choices that look like drift and are not

Check each still holds at HEAD before you rely on it.

- **`in` and `out` with different signal types** on different modules. The name says the role; the type is a hint (signals are all `f32`).
- **Different ends for the same parameter** where the algorithm differs (a one-pole filter reaching lower than a resonant one).
- **A level that is itself a value in dB** saved in dB, beside a gain trim saved as a factor and shown in dB. This split may be deliberate; check the modulation spec's parameter mapping section.
- **Switched inputs** on the ADR's list reading `is_connected`.
- **Seeds** sharing one range and one sentence on every random module. That is the consistency this audit hopes to find.
- **A module in no example patch.** Not every module needs one.

## 11. Traps that gave false findings

Each of these produced an unsupported sentence in a first draft.

- **"Different units make modulation behave differently."** A modulation depth is a share of the control's travel, so the saved unit does not change what an assignment does. Read the modulation spec's rules before any claim about modulation.
- **Reading a choice list backwards.** "A higher value is a longer note" was false; the list ran from long to short. Print the list and its numbering before saying what a number means.
- **Counts by hand.** Ports, parameters, pages, "thirteen examples": every hand count in the first draft was wrong. Take them from the script, or count with a command you put in the report.
- **A reviewer's render reported as yours.** Keep the run table honest: who ran what, at which commit. Re-run a reviewer's render yourself before a Must finding rests on it.
- **A title that states a count the evidence does not carry.** "Four are sliders" became "the unnamed ones are sliders" when only the rule had been verified, not each case.
- **Describing a pull request you did not read.** Say only what you saw in it.
- **"Read" for a spec you searched.** List specs read through and specs only searched apart.
- **A local `main` behind `origin/main`.** Fetch first, and name the commit.
- **Clipped evidence.** An output above the engine's final clip reads as exactly 1. Scale the test signal down so the number you quote is the module's own.
- **Python's `wave` on a render.** It refuses the format. Use `wav_probe.py`.
- **A clean-room claim you cannot make.** Whether a name is too close to another product's cannot be checked without opening that product's material, which this audit does not do. Put it under "Not checked".
