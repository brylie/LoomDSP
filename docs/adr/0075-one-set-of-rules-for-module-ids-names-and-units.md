# ADR-0075: One set of rules for module IDs, names, and units

- **Status:** Accepted
- **Date:** 2026-12-06
- **Related requirements:** FR-CANVAS-03 (module browser), FR-LIB-11 (module text), FR-SDK-01 (third-party modules), NFR-UX-04
- **Refines:** [ADR-0029](0029-module-families-and-a-shared-palette.md). It adds that each category belongs to exactly one family, and that a module's ID prefix is its category's slug. The eight families, their colours, and the browser's groups do not change.
- **Related decisions:** [ADR-0007](0007-polymorphic-signal-model.md) (signals and their units), [ADR-0014](0014-modulation-without-cables.md) (assignments), [ADR-0016](0016-ports-and-parameters-carry-their-own-text.md) (port and parameter text), [ADR-0018](0018-clean-room-module-development.md) (clean room), [ADR-0043](0043-unpatched-means-normalled.md), [ADR-0066](0066-a-patched-phase-cable-always-wins.md)
- **Specification:** [Port and parameter text](../design/port-and-parameter-text.md#module-ids-and-categories) (the category table, the ID and name rules), [Modulation](../design/modulation.md#rules) (rule 12, jacks), [Modulation, Parameter mapping](../design/modulation.md#parameter-mapping) (units)
- **Research:** [Module design audit](../research/2026-12-06-module-audit.md) (findings A-02, A-03, A-05, A-07, A-08, A-09, A-11, A-18, A-23)
- **Decided by:** the navigator, for the maintainer, before 0.1.0.

## Context

Module IDs, port names, parameter names, and the values a patch file saves freeze at the first release (AGENTS.md, hard rule 5). Before that, a change costs one scripted pull request. After it, every change costs a migration for every patch.

[p1-modules.md](../design/p1-modules.md) rule 1 says a module ID is `loom.<category>.<name>`. The built modules do not follow it well:

- There are 24 categories for 77 modules. Eleven hold one or two: Envelope, Modulation (the LFO alone), Effects, EQ, Dynamics, Routing, Gate, Control, Clock, I/O, and MIDI.
- Categories cut across the eight families of ADR-0029. Logic holds Compare (Logic and math) and Clock Divide (Time and rhythm). Random holds Chance (Time and rhythm) and Sample and Hold (Modulation). Time holds the All-Pass and the Delay Line (Filters and effects) and the 1-Sample Delay (Level and routing).
- Some prefixes do not match the category. Button and Macro are in Control but use `ui`. `loom.time.delay` is the Delay Line, while `loom.fx.delay` is the Delay.
- "Gain" names a level in dB on the Amplifier and Audio In, and a plain multiplier on the All-Pass, Sum, and an output of Dynamics.
- A cable into a parameter's jack adds in a unit that each module chooses, and no rule says which.
- The [module audit](../research/2026-12-06-module-audit.md) found more of the same kind. Port and parameter names use three separators (A-07). A share is saved 0 to 1 on most modules and 0 to 100 on a few (A-02). A level in dB is saved as a linear gain on some modules and as dB on others (A-03). One note-length list has four names (A-05), and the input that moves a step on has four (A-08).

## Options considered

1. **Leave the names, fix the text.** No rename. The mismatches freeze into 0.1.0, and a new module has no rule to follow.
2. **One category per family.** Eight categories, the ID prefix a short slug of the family. About 70 modules are renamed. Family names hold two jobs ("Filters and effects", "Logic and math"), so the slugs say less than today: a filter's ID would not say "filter".
3. **Categories nest in families, and each names one job, sized to the whole module catalogue.** The family stays the colour and the browser's group (ADR-0029). The category is the finer label for search, help, and the ID prefix. A job with enough entries in the [module catalogue](../product/module-catalogue.md) is a category before its first module is built, so no module is given a prefix it would later outgrow.

## Decision

Option 3, with the rules below for IDs, names, and saved values.

### Categories

A **category** names one job a player looks for. It belongs to exactly one family. Its **slug** is the ID prefix.

- **The bar is a job with at least three entries in the module catalogue,** built, specified, planned, or idea. So a category exists before its first module, and the first module of a job gets the job's prefix.
- **A category with no built module is shown nowhere.** The browser groups by family, and search and help read only built modules' descriptors. No view lists a category that holds no built module.
- **The table is code.** `loom-core` has one public table, `CATEGORIES`, of name, slug, and family. A registry test checks every built-in descriptor against it, and the specification's table matches it. Third-party modules choose a category from it (FR-SDK-01). The descriptor keeps its `family` field.
- **Source files are not bound to the slug.** A module's source can stay where it is when its ID moves.
- **The category of the envelopes and LFOs is "Modulation source",** so help never reads "Modulation · Modulation".

The table as decided. "Built" counts the modules on `main` at 4b4640bd5, after the rename, and goes stale as modules merge; `CATEGORIES` is the live table. "Catalogue" counts entries, with abstractions; the entries are the catalogue's `MT-` IDs.

| Family | Category | Slug | Job | Built | Catalogue | Catalogue entries |
|---|---|---|---|---|---|---|
| Sources | Oscillator | `osc` | Makes a periodic wave or noise. | 5 | 12 | SRC-01, SRC-02, SRC-03, SRC-04, SRC-05, SRC-06, SRC-07, SRC-08, SRC-09, SRC-10, SRC-11, SRC-12 |
| Sources | Sample | `sample` | Records and plays audio. | 0 | 11 | SAMPLE-01, SAMPLE-02, SAMPLE-03, SAMPLE-04, SAMPLE-05, SAMPLE-06, SAMPLE-07, SAMPLE-08, SAMPLE-09, SAMPLE-10, ARR-02 |
| Filters and effects | Filter | `filter` | Shapes the spectrum, from a low-pass to an EQ and an all-pass. | 6 | 14 | FILTER-01, FILTER-02, FILTER-03, FILTER-04, FILTER-05, FILTER-06, FILTER-07, FILTER-08, FILTER-09, FILTER-10, FILTER-11, FILTER-12, DELAY-03, EQ-01 |
| Filters and effects | Effect | `fx` | A whole sound process with its own controls: echo, reverb, a compressor, chorus, pitch shift. | 4 | 26 | SHAPE-03, SHAPE-04, DELAY-02, DELAY-04, DELAY-05, FX-01, FX-02, FX-03, FX-04, FX-05, FX-06, FX-07, FX-08, FX-09, FX-10, FX-11, FX-12, FX-13, FX-15, FX-16, FX-17, DYN-01, DYN-02, DYN-03, DYN-04, DYN-05 |
| Filters and effects | Distortion | `distort` | Bends a signal through a curve, or lowers its resolution. | 0 | 3 | SHAPE-01, SHAPE-02, FX-14 |
| Filters and effects | Spectral | `spectral` | Works on a sound frame by frame in the frequency domain. | 0 | 4 | SPEC-01, SPEC-02, SPEC-03, SPEC-04 |
| Modulation | Modulation source | `mod` | A control signal that moves on its own: envelopes, LFOs, random values. | 4 | 13 | ENV-01, ENV-02, ENV-03, ENV-04, ENV-05, MOD-01, MOD-02, MOD-04, MOD-10, MOD-13, RAND-01, RAND-02, RAND-04 |
| Modulation | Physics | `phys` | A simulated physical body: springs, pendulums, orbits. | 0 | 13 | MOD-05, MOD-06, MOD-07, MOD-08, PHYS-01, PHYS-02, PHYS-03, PHYS-04, PHYS-05, PHYS-06, PHYS-07, PHYS-08, PHYS-09 |
| Modulation | Life | `life` | Simulated living behaviour: flocks, tiring, growth. | 0 | 13 | LIFE-01, LIFE-02, LIFE-03, LIFE-04, LIFE-05, LIFE-06, LIFE-07, LIFE-08, LIFE-09, LIFE-10, LIFE-11, LIFE-12, LIFE-13 |
| Modulation | Field | `field` | A surface or field read at a point. | 0 | 6 | MOD-09, FIELD-01, FIELD-02, FIELD-03, FIELD-04, FIELD-05 |
| Modulation | Geometry | `geo` | A figure or solid walked by a phase. | 0 | 6 | GEO-01, GEO-02, GEO-03, GEO-04, GEO-05, GEO-06 |
| Modulation | Number | `num` | A number system played as a signal. | 0 | 7 | MOD-11, MOD-12, NUM-01, NUM-02, NUM-03, NUM-04, NUM-05 |
| Time and rhythm | Clock | `clock` | Makes and counts musical time. | 4 | 6 | CLOCK-01, CLOCK-02, CLOCK-03, CLOCK-04, CLOCK-05, LOGIC-04 |
| Time and rhythm | Gate | `gate` | Makes, passes, or shapes gates and triggers. | 4 | 6 | RAND-03, LOGIC-05, GATE-01, GATE-02, GATE-03, GATE-04 |
| Time and rhythm | Phase | `phase` | Makes or changes a phase. | 10 | 11 | PHASE-01, PHASE-02, PHASE-03, PHASE-04, PHASE-05, PHASE-06, PHASE-08, PHASE-07, PHASE-09, PHASE-10, PHASE-11 |
| Time and rhythm | Sequencer | `seq` | Steps through stored values, notes, or parts. | 0 | 22 | SEQ-01, SEQ-02, SEQ-04, SEQ-05, SEQ-06, SEQ-07, SEQ-08, SEQ-09, SEQ-10, SEQ-11, SEQ-12, SEQ-13, SEQ-14, SEQ-15, SEQ-16, ARR-01, ARR-03, ARR-04, ARR-05, ARR-06, ARR-07, ARR-08 |
| Notes and pitch | Pitch | `pitch` | Makes or changes a pitch, with scales and tuning. | 3 | 4 | PITCH-01, PITCH-02, PITCH-03, PITCH-04 |
| Notes and pitch | Note | `note` | Makes or changes notes and chords. | 0 | 9 | MOD-03, RAND-05, NOTE-01, NOTE-02, NOTE-03, NOTE-04, NOTE-05, NOTE-06, NOTE-07 |
| Logic and math | Logic | `logic` | Compares, combines, and remembers gates. | 3 | 8 | LOGIC-01, LOGIC-02, LOGIC-03, LOGIC-06, LOGIC-07, LOGIC-08, LOGIC-09, LOGIC-10 |
| Logic and math | Math | `math` | Arithmetic and unit conversion. | 6 | 4 | MATH-01, MATH-02, MATH-03, MATH-04 |
| Level and routing | Level | `level` | Changes a signal's size or range. | 6 | 5 | LEVEL-01, LEVEL-02, LEVEL-03, LEVEL-04, LEVEL-05 |
| Level and routing | Mix | `mix` | Combines signals, or opens and closes a stereo cable. | 4 | 4 | MIX-01, MIX-02, MIX-03, MIX-04 |
| Level and routing | Route | `route` | Chooses where a signal goes, or where a loop breaks. | 2 | 6 | ROUTE-01, ROUTE-02, ROUTE-03, ROUTE-04, ROUTE-05, DELAY-01 |
| Level and routing | Voice | `voice` | Works on the voices of a polyphonic cable. | 4 | 4 | VOICE-01, VOICE-02, VOICE-03, VOICE-04 |
| Interface | I/O | `io` | Audio, MIDI, and control in and out of the patch. | 4 | 10 | IO-01, IO-02, IO-03, IO-04, IO-05, IO-06, IO-07, IO-08, IO-09, IO-10 |
| Interface | Display | `display` | Shows a signal. | 4 | 6 | VIEW-01, VIEW-02, VIEW-03, VIEW-04, VIEW-05, VIEW-06 |
| Interface | Control | `control` | A control played by hand, and stored scenes. | 2 | 7 | UI-01, UI-02, UI-03, UI-04, UI-05, STATE-01, STATE-02 |
| Interface | Structure | `struct` | The ports and parts of a sub-patch. | 2 | 5 | STRUCT-01, STRUCT-02, STRUCT-03, STRUCT-04, MULTI-01 |

The categories Envelope, Random, Dynamics, EQ, Time, and MIDI end. Their modules move to the category whose job they share. Effects becomes Effect, and Routing becomes Route. No module changes family.

### IDs

- **A built-in module ID is `loom.<slug>.<name>`.** `<name>` is the module's name in lowercase words joined by **hyphens**. It may leave out the category's word ("Phase Mirror" is `phase.mirror`), may drop other words for a short form that still reads as the name (`factor-offset`, `from-clock`, `xy`, `join`, `sample-hold`), and may use a common abbreviation (`lfo`, `amp`, `mul`, `delay1`).
- **Outside this rule:** `loom.role.*` (roles are not modules), `loom.internal.*`, and IDs outside `loom.`, such as the `test.*` modules, which never reach a player.
- **After the first release an ID never changes,** even if its module later moves category or family. The category shown in help can then differ from the prefix.
- **Catalogue IDs (`MT-…`) do not change.** They name module types, not modules.

### Port, parameter, and choice names

- **A port, parameter, display, or data-slot name is lowercase words joined by underscores** (`low_cut`, `bend_range`). A number follows its word with no separator (`level1`). Never a hyphen, so a name is never mistaken for a module ID, and never a bare abbreviation such as `n` or `op`. A registry test checks it.
- **A thru output has its input's name.**
- **An input that moves a position one step on is `clock`. An input that makes one thing happen is `trigger`.**
- **Rate is how often or how fast, per second. A length is a Time in seconds, or a Note length at the tempo.** Modules that offer note lengths share one list, in one order. A module's note length is `note`, "Note length". Any other note-length parameter on the same module is named for its job with the suffix `_note`, such as Gate Shaper's `delay_note`, and uses the same list.
- **One word has one job in a module, and a mode never shares a name with a parameter.**
- **Labels and choice names are in sentence case;** module names are in Title Case. A registry test checks labels, with a short list of acronyms and symbols allowed (MIDI, LFO, ADSR, AD, AR, RMS, BPM, dB, Hz, Q, the unit "dB/oct", and the gate operations). Category names follow the same rule ("Modulation source"); "I/O" is a symbol.

### Gain and its neighbours

For the parameters of modules a player can add, the label says what the control is:

| Label | The control reads | Used for |
|---|---|---|
| **Gain** | dB | A fixed change of level to a signal that passes through: Amplifier, Audio In, an EQ band. |
| **Level** | dB | How loud a channel or a made signal is: a Mixer channel, Level Constant, a player's level. |
| **Output** | dB | The level after an effect's processing. Its top is +12 dB on Delay and Reverb, and +24 dB on Dynamics. The tops differ on purpose: Dynamics' Output is its only make-up gain. |
| **Factor** | a plain number, which may be negative | A multiplier: Factor and Offset, Sum. |
| **Feedback** | a share, which may be negative | A loop's own gain: Delay, All-Pass. |
| **Drive** | 0 to 1 | How hard a signal is pushed into a curve. Its value text may show the gain in dB. |
| **Mix** | a share | The share of the processed signal. |

- **"Gain" never names a plain multiplier.** Gain, Level, and Output are one unit, dB, named by use, so a learner can tell a trim from a fader from an effect's last stage.
- **An input jack carries a signal, not a control reading.** A level signal is a linear factor (ADR-0007), so the Amplifier's Level jack is linear while its Gain knob reads in dB.

### Values in the patch file

- **A share of a whole is saved 0 to 1, and a descriptor may show it as a percent.** Only the saved range is frozen.
- **A level trim is saved as a linear gain and shown in dB** (the decibel mapping): Amplifier, Audio In, Mixer, and every effect's Output. **A value that is itself a number of dB, not a trim on the signal, is saved in dB:** Level Constant's value, an EQ band's boost or cut, a threshold. *Why:* a trim must reach silence at the bottom of its knob, which the decibel mapping gives; a number of dB is read as written.
- **The help page gives the saved range, then how it reads,** such as "0 to 2 (shown as −∞ to +6.0 dB)".

### Jacks for parameters

A **parameter's jack** is an input that changes a parameter. It follows [modulation rule 12](../design/modulation.md#rules), made exact:

1. **It adds, after the assignments,** and the result is clamped to the parameter's range.
2. **It adds in the unit of the quantity:**
   - A frequency's jack takes pitch, 0.1 per octave, so equal steps are equal intervals. A full-swing LFO, ±1, moves it 10 octaves each way.
   - A time's jack adds seconds, on a straight line, even where the knob turns on a curve.
   - A share's jack adds in shares of 0 to 1: a jack at 0.25 adds 25 points to a percent knob. A dB parameter's jack adds dB.
   - Any other parameter's jack adds in the parameter's own unit.
3. **A jack that does anything other than add has a name of its own,** not the parameter's. A jack on a level multiplies by a linear factor, so it is named apart, as the Amplifier's Level is. An oscillator's Pitch sets the frequency, and Tune and Octave add to it.
4. **A gate jack on a switch decides over the switch while it is connected,** as Transport's Run does.
5. **Phase, gate, and trigger inputs follow their own rules** (ADR-0043, ADR-0066), not this one.

## Consequences

- Two pull requests, after the modules in flight merge, so no open branch meets a renamed ID:
  - **IDs and categories,** by `scripts/rename_modules.py` from one mapping file: 20 module IDs, the categories, the help pages moved with `git mv`, and every patch, test, and document that names them. Frozen history (`docs/adr/`, `docs/research/`, `docs/plans/`, `docs/benchmarks/`) is not rewritten. The script can run again on any branch that brings an old ID.
  - **Names and units,** by hand from listed files: port and parameter names, labels, choice names, the saved units, and the help text.
- No alias or migration is kept (AGENTS.md, Project stage). A patch that names an old ID opens with that module as an unknown module that names the old ID ([unknown modules](../design/unknown-modules.md)); `loom check` exits 1. A patch that names an old port or parameter key fails to load with an error that names it.
- Reference renders stay bit-identical through the ID rename: no sound depends on a descriptor ID. Reference file names stay as they are. The Swap menu of a slot sorts by name, so the rename does not reorder it. The unit changes re-render the patches they touch, and the pull request lists them.
- This decision merges with the IDs and categories pull request, which adds the specification section it links to.
- The browser's groups and colours do not change, because no module changes family.
- Registry tests check the ID rule, the name rule, the label case, and that each category is in one family. A new module that breaks them fails the build.
- Whether a patch file saves a choice by its name or by its position is a separate decision (audit A-01). Either way the choice names renamed here change before the first release.

## Prior art

- **Eurorack** names a module by its job, and treats a pitch input as 1 V per octave, so equal steps are equal intervals. Our pitch at 0.1 per octave is the same idea ("1.0 = 10 V"), and jack rule 2 follows it. Hardware mixers and VCAs mark gain in dB, while an attenuverter is a plain factor; our Gain and Factor follow that split. A clock input on a sequencer moves it one step, and a trigger input fires an event once, as here.
- **VCV Rack** gives each module a slug inside its plugin, and lets modules carry several tags instead of one category. We keep one category, because the ID prefix is one word.
- **Bitwig Grid** groups its modules by job in its browser. We use the same idea, with our own list and names, under ADR-0029's families.
