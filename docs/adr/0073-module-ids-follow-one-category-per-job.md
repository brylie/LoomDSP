# ADR-0073: Module IDs follow one category per job

- **Status:** Accepted
- **Date:** 2026-12-06
- **Related requirements:** FR-CANVAS-03 (module browser), FR-LIB-11 (module text), FR-SDK-01 (third-party modules), NFR-UX-04
- **Related decisions:** [ADR-0007](0007-polymorphic-signal-model.md) (signals and their units), [ADR-0014](0014-modulation-without-cables.md) (assignments), [ADR-0016](0016-ports-and-parameters-carry-their-own-text.md) (port and parameter text), [ADR-0018](0018-clean-room-module-development.md) (clean room), [ADR-0029](0029-module-families-and-a-shared-palette.md) (families)
- **Specification:** [Port and parameter text](../design/port-and-parameter-text.md#module-ids-and-categories) (the living category table), [Modulation](../design/modulation.md#rules) (rule 12, jacks)
- **Decided by:** the navigator, for the maintainer, before 0.1.0.

## Context

Module IDs, port names, and parameter names freeze at the first release (AGENTS.md, hard rule 5). Before that, a rename costs one scripted change. After it, a rename costs a migration for every patch.

[p1-modules.md](../design/p1-modules.md) rule 1 says a module ID is `loom.<category>.<name>`. The built modules do not follow it well:

- There are 24 categories for about 80 modules. Nine hold one or two modules: Envelope, Modulation (the LFO alone), Effects, EQ, Dynamics, Routing, Gate, Control, and Clock.
- Categories cut across the eight families of ADR-0029. Logic holds Compare (Logic and math) and Clock Divide (Time and rhythm). Random holds Chance (Time and rhythm) and Sample and Hold (Modulation). Time holds the All-Pass and the Delay Line (Filters and effects) and the 1-Sample Delay (Level and routing).
- Some prefixes do not match the category. Button and Macro are in Control but use `ui`. Clock Divide uses `logic`. `loom.time.delay` is the Delay Line, while `loom.fx.delay` is the Delay.
- "Gain" means a level in dB on the Amplifier and Audio In, and a plain multiplier on Multiply and the All-Pass.
- A cable into a parameter's jack adds in a unit that each module chooses. The SVF's Cutoff jack adds pitch while its knob is in Hz. No rule says which unit a jack uses.

## Options considered

1. **Leave the IDs, fix the text.** No rename. The mismatches above freeze into 0.1.0, and every new module has no rule to follow.
2. **One category per family.** Eight categories, the ID prefix a short slug of the family. Every module but a few is renamed. Family names hold two jobs ("Filters and effects", "Logic and math"), so the slugs say less than today: a filter's ID would not say "filter".
3. **Categories nest in families, and each names one job.** The family stays the colour and the browser's group (ADR-0029). The category is the finer label for search, help, and the ID. Each category belongs to exactly one family. Small categories that are not a job of their own fold into the category whose job they share.

## Decision

Option 3.

### Categories

A **category** names one job a player looks for. It belongs to exactly one family. Its **slug** is the ID prefix.

| Family | Category | Slug | Job |
|---|---|---|---|
| Sources | Oscillator | `osc` | Makes a periodic wave or noise. |
| Sources | Sample | `sample` | Plays recorded audio. |
| Filters and effects | Filter | `filter` | Shapes the spectrum: low-pass to EQ and all-pass. |
| Filters and effects | Effect | `fx` | A finished sound process: delay, reverb, dynamics, ring modulation. |
| Filters and effects | Distortion | `distort` | Bends a signal through a curve, or reduces its resolution. |
| Modulation | Modulation | `mod` | Makes a control signal that moves on its own: envelopes, LFOs, random values. |
| Time and rhythm | Clock | `clock` | Makes and counts musical time. |
| Time and rhythm | Gate | `gate` | Makes, passes, or shapes gates and triggers. |
| Time and rhythm | Phase | `phase` | Makes or changes a phase. |
| Time and rhythm | Sequencer | `seq` | Steps through stored values. |
| Notes and pitch | Pitch | `pitch` | Makes or changes a pitch, with scales and tuning. |
| Notes and pitch | Note | `note` | Makes or changes notes and chords. |
| Logic and math | Logic | `logic` | Compares, combines, and remembers gates. |
| Logic and math | Math | `math` | Arithmetic and unit conversion. |
| Level and routing | Level | `level` | Changes a signal's size or range. |
| Level and routing | Mix | `mix` | Combines signals, or splits a stereo cable. |
| Level and routing | Route | `route` | Chooses where a signal goes, or where a loop is broken. |
| Level and routing | Voice | `voice` | Works on the voices of a polyphonic cable. |
| Interface | I/O | `io` | Audio and MIDI in and out of the patch. |
| Interface | Display | `display` | Shows a signal. |
| Interface | Control | `control` | A control played by hand. |
| Interface | Structure | `struct` | The ports and parts of a sub-patch. |

- Envelope, Random, Dynamics, EQ, Time, and MIDI are no longer categories. Their modules move to the category whose job they share. No module changes family.
- **A new category** needs a job that no category names, at least three modules built or specified for it, and one family. It is added to the living table in the specification, not here. Until then a new module joins the nearest category.

### IDs and keys

- **A built-in module ID is `loom.<slug>.<name>`.** `<slug>` is its category's slug. `<name>` is its name in lowercase words joined by hyphens. It may leave out the category's word ("Phase Mirror" is `phase.mirror`) and may use a common short form (`lfo`, `amp`, `mul`, `delay1`).
- **Port, parameter, display, and data slot names are lowercase words joined by underscores** (`low_cut`, `bend_range`). Never hyphens. *Why:* one form, so a name typed in a patch file or the control channel is never a guess.
- **`loom.role.*` and `loom.test.*` are outside this rule.** Roles are not modules, and test modules never reach a user.
- **After the first release an ID never changes**, even if its module later moves category or family. The category shown in help can then differ from the prefix. Before the release, a test over the registry holds every built-in ID to its category's slug and every category to its family.
- **Catalogue IDs (`MT-…`) do not change.** They name module types, not modules.

### Gain and its neighbours

A parameter's label says what its control reads:

| Label | The control reads | Used for |
|---|---|---|
| **Gain** | dB | A fixed change of level to a signal that passes through: Amplifier, Audio In, an EQ band. |
| **Level** | dB | How loud a channel or a made signal is: a Mixer channel, Level Constant, a player's output. |
| **Output** | dB | The level after an effect's processing. |
| **Factor** | a plain number, which may be negative | A multiplier: Scale. |
| **Drive** | 0 to 1 | How hard a signal is pushed into a curve. |
| **Mix** | 0 to 1 | The share of the processed signal. |

- **"Gain" never names a plain multiplier.** A multiplier is a Factor, or a name that says what it does, such as the All-Pass's Feedback.
- **An input jack carries a signal, not a control reading.** A level signal is a linear factor (ADR-0007), so the Amplifier's Level jack is linear while a Mixer's Level knob reads in dB.

### Jacks for parameters

A **parameter's jack** is an input that changes a parameter. It follows [modulation rule 12](../design/modulation.md#rules), which this decision makes exact:

1. **It adds, after the assignments,** and the result is clamped to the parameter's range.
2. **It adds in the unit of the quantity:**
   - A frequency's jack takes pitch, 0.1 per octave, so equal steps are equal intervals.
   - A time's jack adds seconds.
   - Any other parameter's jack adds in the parameter's own unit.
3. **A jack that does anything other than add has a name of its own,** not the parameter's. The Amplifier's Level multiplies, so it is not named Gain. An oscillator's Pitch sets the frequency, and Tune and Octave add to it.
4. **A gate jack on a switch decides over the switch while it is connected,** as Transport's Run does.
5. **Phase, gate, and trigger inputs follow their own rules** ([ADR-0043](0043-unpatched-means-normalled.md), [ADR-0066](0066-a-patched-phase-cable-always-wins.md)), not this one.

## Consequences

- About 20 built-in IDs, a few names, and four port or parameter names change once, in one scripted pull request. Every example patch, library item, test, reference file name, help page, and spec moves with them. No alias is kept (AGENTS.md, Project stage). Reference renders stay bit-identical: no seed, order, or sound depends on a descriptor ID.
- The browser's groups and colours do not change, because no module changes family.
- A test over the registry checks the ID rule, the key rule, and that each category is in one family. A new module that breaks them fails the build.
- Search and help gain fewer, wider categories. A player looking for "envelope" or "random" still finds them by name.
- Third-party modules (FR-SDK-01) keep their own ID prefix. They choose a category from the table, so they show beside built-in modules of the same job.

## Prior art

- **Eurorack** names a module by its job and treats a pitch input as 1 V per octave, so equal steps are equal intervals. Our pitch at 0.1 per octave is the same idea ("1.0 = 10 V"), and rule 2 of the jacks follows it. Mixers and VCAs on hardware mark gain in dB, while an attenuverter is a plain factor. Our Gain and Factor follow that split.
- **VCV Rack** gives each module a slug inside its plugin and lets modules carry several tags instead of one category. We keep one category, because the ID prefix must be one word.
- **Bitwig Grid** groups its modules by job in its browser. We use the same idea, a short list of jobs, with our own list and names.
