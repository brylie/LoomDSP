# Port and Parameter Text Specification

Every port and parameter carries a short label and a one-sentence description, so users can learn what a control does where they use it.

- **Kind:** living specification.
- **Status:** Implemented, for ports, parameters, and display values ([#118](https://github.com/brylie/LoomDSP/issues/118)). [Module names and summaries](#module-names-and-summaries): Agreed and implemented, M1 ([#458](https://github.com/brylie/LoomDSP/issues/458)). [Module IDs and categories](#module-ids-and-categories): Agreed and implemented, M3 (ADR-0075). [Levels and saved values](#levels-and-saved-values): Agreed and implemented, M3 (ADR-0076). [A label that follows a mode](#a-label-that-follows-a-mode): Agreed and implemented, M3 (ADR-0104).
- **Decision behind it:** [ADR-0016](../adr/0016-ports-and-parameters-carry-their-own-text.md)
- **Use case and requirements:** FR-LIB-11, FR-SDK-01, NFR-UX-04
- **Issues:** #115 (fields and checks), #43 (help pages), [#118](https://github.com/brylie/LoomDSP/issues/118) (display values)
- **Code:** `PortSpec`, `ParamSpec`, `ParamOptions`, and `DisplaySpec` in `kudelma-core/src/descriptor/` (`port.rs`, `param.rs`, `display.rs`), and `assert_documented` and `ModuleDescriptor::undocumented` in `kudelma-core/src/descriptor/lint.rs`; `Registry::notes` in `kudelma-core/src/registry.rs`; `Harness::allow_undocumented` in `kudelma-test`.

## Goal

A user hovers over the `division` knob on Clock Divide and wants to know what it does. The knob should say "Division", and the tooltip "How many clocks make one firing."

## Behaviour

A port or parameter has three texts:

| Field | Example | Stored in patches | Can change |
|---|---|---|---|
| `name` | `division` | Yes | Never, once released |
| `label` | Division | No | Any time |
| `description` | How many clocks make one firing. | No | Any time |

Write each spec as a struct literal:

```rust
params: &[
    ParamSpec {
        name: "division",
        label: "Division",
        description: "How many clocks make one firing.",
        min: 1.0,
        max: 64.0,
        default: 2.0,
        unit: "",
        options: ParamOptions::DEFAULT,
    }
    .integer(),
],
```

**Agreed (2026-11-19).** Hover text for an editable one-number control includes “Enter to type a value”. The [panel rules](panels.md#labels-and-hover-text) give the matching keyboard focus hints.

## Rules

1. **Every field is named and required.** There is no `new()`. *Why:* a missing field is then a compile error, and rust-analyzer shows it while typing. With five positional numbers, it was hard to tell the minimum from the default.
2. **Optional parameter settings live in `ParamOptions`.** Start from `ParamOptions::DEFAULT` and change them with builder methods such as `.integer()` and `.logarithmic()`. *Why:* a new option later then breaks no module. `ParamSpec` as a whole has no default, because the label and description must always be written. It is a constant, not `Default::default()`, because descriptors are `static`.
3. **Labels and descriptions are not stable IDs.** Reword them whenever it helps. *Why:* patch files store only names, so a new text never breaks a patch. A choice's name is the exception: files hold it ([Choices go by name](#choices-go-by-name)). Translation can look text up by module ID plus name.
4. **A label is a short display name in sentence case**, usually one or two words: "Bend range", "Low cut". Acronyms, symbols, and units keep their capitals (MIDI, LFO, Q, dB, Hz). Choice names follow the same rule. Text that names a label copies it as shown. *Why:* it sits under a knob on a tile, and one rule for labels and choices reads calmly (ADR-0075).
5. **A description is one short sentence that fits a tooltip.** Follow the writing style in AGENTS.md: plain words, no em dashes. Longer theory goes in an explainer in `docs/learn/` and in the help page. *Why:* many readers use English as a second language, and a tooltip has little room.
6. **A port's shown label can come from module data.** Only where the module declares it, as the Automation module does for its lanes; one function gives the shown label to every view, and the descriptor's label stays the port's name ([automation lanes](automation-lanes.md#a-port-label-from-module-data), ADR-0077). Agreed, not built: M3.5.
7. **Missing text is checked in three places.** Text that is empty or only spaces counts as missing.
   - Built-in modules: `const _: () = kudelma_core::assert_documented(ALL);` in `kudelma-modules`, so a missing text is a compile error that names the module and port.
   - Other modules: the `kudelma-test` harness fails every render of a module with missing text. `.allow_undocumented()` turns this off for a quick experiment.
   - Loading: `Registry::register` still loads the module, and adds a note to `Registry::notes`. `kudelma check` prints the notes. *Why:* missing help text is worth fixing, but not worth refusing a patch.

## Acceptance criteria

- [x] `PortSpec` and `ParamSpec` have required `label` and `description` fields and no `new()`.
- [x] Every built-in port and parameter has a label and a description, and the crate does not compile if one is empty.
- [x] The harness fails on missing text unless `.allow_undocumented()` is called.
- [x] The registry loads a module with missing text and keeps a note; `kudelma check` prints the notes.

## A label that follows a mode

A jack whose job changes with a mode has a label for each choice of that mode ([ADR-0104](../adr/0104-module-names-say-what-a-player-hears-or-does.md)). Memory's two inputs read Set and Reset, Toggle and Reset, or Data and Clock.

1. **The label follows the choice that is set, not a modulated one.** *Why:* a label that changes with modulation cannot be read. The words for an unplugged jack follow the set choice too (ADR-0066). The mode's description says that modulation changes what the jacks do, but not their labels.
2. **Every view of a placed module uses the same word:** the tile, the hover text, the inspector, the other end of a cable, a port made when a sub-patch is made, and the accessibility tree. They all ask `ModuleDescriptor::input_label`.
3. **The saved name, the cable, and the description do not change with the mode.** The description is one text that explains every mode.
4. **The tile keeps its size in every mode.** *Why:* a tile that changes size with a mode moves the patch around it.
5. **Help lists every label once,** as "Set, Toggle, or Data". The module is not placed there, so it has no set choice.
6. **The labels stand on the mode parameter,** one list for each input:

    ```rust
    .choices(&["Set/Reset", "Toggle", "Data"])
    .input_labels(&[
        InputLabels { input: "a", labels: &["Set", "Toggle", "Data"] },
        InputLabels { input: "b", labels: &["Reset", "Reset", "Clock"] },
    ])
    ```

    The registry refuses labels on a parameter without choice names, an input the module does not have or that has its labels already, a count that is not the count of choices, an empty label, and a default choice whose label is not the input's own `label`.

Only inputs have such labels. A face, a crossing grid, and the words for a control that a cable takes over name a jack by its own label, as no module with such words has a jack that follows a mode.

### Acceptance criteria: a label that follows a mode

- [x] The label follows each choice, and a value past the last choice reads as the last. The registry refuses each mistake in rule 6.
- [x] The tile, the inspector, the other end of a cable, and the accessibility tree name Memory's jacks by the mode, after a change of Mode and after an undo.
- [x] Modulation of the mode leaves the labels.
- [x] A port made by a collapse, or by a patch dropped as a sub-patch, takes the label of the saved mode.
- [x] A change of mode leaves the tile's size and its cables.

## Display values

**Status:** Implemented ([#118](https://github.com/brylie/LoomDSP/issues/118)). Code: `DisplaySpec` in `kudelma-core/src/descriptor/display.rs`, `panel_view` and `display_text` in `kudelma-app/src/scene.rs`, `hover_content` in `kudelma-canvas/src/widget/hover_text.rs`.

A module's display values (the lights and step positions of [panels](panels.md#display-values-69)) get the same treatment.

- A `ModuleDescriptor` lists them as `displays: &[DisplaySpec]`. `DisplaySpec { name, label, description, kind }` is a struct literal with every field required, like `PortSpec`. `name` is the stable ID (used by panels and `Module::displays`), `label` is the caption, `description` is one sentence, and `kind` is `Level` or `Trigger` ([panels](panels.md#lights-for-one-sample-triggers)). At most 4 per module, as now.
- **The same three checks** as ports and parameters: `assert_documented`, the `kudelma-test` harness, and `Registry::notes`. The same label and description rules (rules 4 and 5) apply. The label of a light is its caption, so "Level" for ADSR's `level` becomes "Envelope Level" if that reads better.
- **Light captions show the label,** not the name.
- **Lights show hover text:** the label in bold, then the description, then the current value as text: the label and the value, such as "Gate: 1.00". A `Level` value shows as a number with two decimals. A `Trigger` value shows "lit" while its light is lit, else "dark". A lamp beside a jack shows its port's label and description instead, and says "fired", "on", or "off" ([A lamp beside one jack](module-faces.md#a-lamp-beside-one-jack)). *Why:* a light with no explanation is a mystery on a front panel. *Why a number, not words such as "high":* a display value has no unit yet, so the UI cannot tell a gate from a level. Words can come with display value units (see the open question in [#118](https://github.com/brylie/LoomDSP/issues/118)).
- **Meters get hover text from the output they show.** A meter is bound to an output port, which already has a label and a description, so it shows those, the label first whether or not the tile draws it, plus the RMS level in dB ("Out: -12.0 dB", or "below -60 dB"). It gets no `DisplaySpec` of its own. *Why:* two texts for one signal could disagree.
- This changes the descriptor API and every module with display values (ADSR, MIDI Note, Memory, and the test descriptors). Early alpha allows it: update them all in the same pull request.

### Acceptance criteria: display values

- [x] `DisplaySpec` has required `label` and `description` fields, and the crate does not compile if one is empty.
- [x] The harness and the registry check them as for ports and parameters.
- [x] A light's caption is its label, and hovering it shows the description and the value. A test beside `tiles_show_labels_not_names` in `crates/kudelma-app/src/scene.rs` checks the labels.
- [x] A meter's hover text is its output's label, description, and level.

## Module names and summaries

**Status:** Agreed and implemented, M1 ([#458](https://github.com/brylie/LoomDSP/issues/458)). Code: `module_text_follows_the_rules` in `crates/kudelma-modules/src/lib.rs`.

A module's name and one-line summary are the first text a user meets: in the browser, hover text, the inspector, and help. They speak to a musician.

1. **Names are Title Case.** Every major word starts with a capital, including the part after a hyphen: Diffuser, Gentle Filter, 1-Sample Delay, Phase Wrap and Fold, Sample and Hold. Short joining words (and, or, of, the, a, to, in) stay lower case unless they come first. Acronyms keep their capitals (Multimode Filter, LFO, MIDI). *Why:* one rule, so names read as names and sort predictably.
2. **The kind of value comes first in a name.** Constant, Pitch Constant. *Why:* parentheses read as an afterthought, and "Pitch Constant" says what it makes.
3. **A summary is at most two sentences, and the first says what the module does for the user.** "A filter that keeps the low, band, high, or notch part of a sound", not "State variable filter (trapezoidal integration)". *Why:* the summary shows in a tooltip and the browser's description line.
4. **No internal method names, no requirement IDs, no claims of sound quality** in a summary or any descriptor text. How it is built (polyBLEP, trapezoidal integration, cubic interpolation) goes in the hand-written notes, with an explainer link where a term needs one. Words like warm, rich, classic, pristine, or ideal are left out: the user can hear the sound. *Why:* the plain style in AGENTS.md, and readers with English as a second language.
5. **A choice parameter's range is its choices,** such as "ADSR or AD", in help and the generated pages. It leaves out [choices held back](panels.md#choices-held-back). A parameter with several control ranges gives its full range, then the control ranges as their own sentence.
6. **Hand-written notes follow the same style:** short sentences, plain words, facts that match the code, and module names as they are now.

### Acceptance criteria: module names and summaries

- [x] Every built-in module name is Title Case with the hyphen rule above (test over the registry).
- [x] No descriptor text contains `FR-`, `NFR-`, or a word from the deny list (polyBLEP, polyBLAMP, trapezoidal, Nyquist, warm, rich, classic, pristine, ideal) (test over the registry).
- [x] Every module summary is at most two sentences (test).
- [x] Choice parameters show their choices, not "0 to 1, whole numbers", in help and the generated pages (test on the range text).
- [x] The hand-written notes that used sales words, unexplained jargon, or old names are rewritten, and the help pages are regenerated.

## Module IDs and categories

**Status:** Agreed and implemented, M3 ([ADR-0075](../adr/0075-one-set-of-rules-for-module-ids-categories-and-names.md)). Code: `CATEGORIES` in `crates/kudelma-core/src/descriptor/category.rs`; tests `module_ids_follow_their_category` in `crates/kudelma-modules/src/tests.rs` and `test_the_mapping_matches_categories_in_kudelma_core` in `scripts/tests/test_rename_modules.py`.

A **category** names one job a player looks for, such as Filter or Clock. It belongs to exactly one family ([ADR-0029](../adr/0029-module-families-and-a-shared-palette.md)), which sets the module's icon and its group in the browser. The category is the finer label: search matches it and the module's help page shows it, but a row in the browser does not, since the browser groups by family. Its **slug** is the prefix of a built-in module's ID.

1. **A built-in module ID is `core.<slug>.<name>`.** `<name>` is the module's name in lowercase words joined by hyphens. It may leave out the category's word (Phase Mirror is `core.phase.mirror`), may drop other words for a short form that still reads as the name (`factor-offset`, `sample-hold`). Words are spelled out (`multiply`, `amplifier`), except an acronym (`lfo`, `svf`, `midi`, `adsr`). A word that is one word in the module's label stays one word in the ID, and words the label spells apart are joined by hyphens (`all-pass`, `one-pole`). A number in the label is spelled out, so an ID never starts with a digit (`one-sample-delay`). Where the name is an abbreviation or a single general word, the ID may use a descriptive word instead (Phase is `core.phase.generator`); the module's description then holds that word, so a search for it finds the module, and the help page shows both the name and the ID. *Why hyphens:* port and parameter names use underscores, so an ID is never mistaken for one.
2. **The descriptor's `category` is its slug's name, and its `family` is its slug's family.**
3. **Outside the rule:** `core.role.*` (slot roles, not modules), `core.internal.*`, and IDs outside `core.`, such as the `test.*` modules.
4. **A job is a category once the [module catalogue](../product/module-catalogue.md) holds three entries for it,** built or not, so the first module of a job finds its prefix waiting. No view lists a category that holds no built module: the browser groups by family, and search and help read only built descriptors.
5. **A module's source file need not sit in a folder named for its slug.**
6. **After the first release an ID never changes,** even if its module later moves category. Help then shows the new category beside the old prefix.
7. **Search finds a module by its name, ID, category, family, and description.** A word from an old prefix (`time`, `rand`, `env`) finds a module only where one of those holds it. Before the first release that is accepted: IDs and categories are still moving.

The table, in family order. It matches `CATEGORIES`.

| Category | Slug | Family | Job |
|---|---|---|---|
| Oscillator | `osc` | Sources | Makes a periodic wave or noise. |
| Sample | `sample` | Sources | Records and plays audio. |
| Acoustic | `acoustic` | Sources | An instrument that is calculated as it is played: struck, plucked, bowed, or shaken. |
| Filter | `filter` | Filters and effects | Shapes the spectrum, from a low-pass to an EQ and an all-pass. |
| Effect | `fx` | Filters and effects | A whole sound process with its own controls: echo, reverb, a compressor, chorus, pitch shift, or a delay or space building block such as a delay line. |
| Distortion | `distort` | Filters and effects | Bends a signal through a curve, or lowers its resolution. |
| Spectral | `spectral` | Filters and effects | Works on a sound frame by frame in the frequency domain. |
| Modulation source | `mod` | Modulation | Makes a control signal, on its own or each time a trigger arrives: envelopes, LFOs, random values. |
| Physics | `phys` | Modulation | A simulated physical body: springs, pendulums, orbits. |
| Life | `life` | Modulation | Simulated living behaviour: flocks, tiring, growth. |
| Field | `field` | Modulation | A surface or field read at a point. |
| Geometry | `geo` | Modulation | A figure or solid walked by a phase. |
| Pattern | `pattern` | Modulation | Plays a pattern found in numbers: primes, factors, iterated maps, fractals. |
| Clock | `clock` | Time and rhythm | Makes and counts musical time. |
| Gate | `gate` | Time and rhythm | Makes, passes, or shapes gates and triggers. |
| Phase | `phase` | Time and rhythm | Makes or changes a phase. |
| Sequencer | `seq` | Time and rhythm | Steps through stored values, notes, or parts. |
| Pitch | `pitch` | Notes and pitch | Makes or changes a pitch, with scales and tuning. |
| Note | `note` | Notes and pitch | Makes or changes notes and chords. |
| Logic | `logic` | Logic and math | Compares signals, and combines and remembers gates. |
| Math | `math` | Logic and math | Arithmetic and unit conversion. |
| Level | `level` | Level and routing | Changes a signal's size or range. |
| Mix | `mix` | Level and routing | Combines signals, or opens and closes a stereo cable. |
| Route | `route` | Level and routing | Chooses where a signal goes, or where a loop breaks. |
| Voice | `voice` | Level and routing | Works on the voices of a polyphonic cable. |
| I/O | `io` | Interface | Audio, MIDI, and control in and out of the patch. |
| Display | `display` | Interface | Shows a signal. |
| Control | `control` | Interface | A control played by hand, and stored scenes. |
| Structure | `struct` | Interface | The ports and parts of a sub-patch. |

### Module names

A module's name follows [ADR-0104](../adr/0104-module-names-say-what-a-player-hears-or-does.md), and its ID follows its name.

- **A name says what the player hears or does.** Where no plain word does, it uses the word modular players know, as Slew does.
- **Two modules never share a word that means two things.** "Scale" is for musical scales, so the module that scales a signal is Depth and Offset.
- **The word a textbook uses stands in the description,** so a search for "Melody Chain" finds Melody Chain.
- **An input is `clock` when the module takes its timing from the pulses,** as a sequencer does. An input that moves a position on, or makes one thing happen, is `trigger`, as on Counter and Selector.
- **A renamed module keeps its random numbers.** It states the name its streams were first drawn for (`Streams::first_named`). *Why:* a new name must not change how a patch sounds.

### Acceptance criteria: module IDs and categories

- [x] Every built-in module ID's prefix is a slug in `CATEGORIES`, its `category` is that slug's name, its `family` is that slug's family, and its name is lowercase words joined by hyphens (test over the registry).
- [x] Category names and slugs are unique, and every family holds at least one category (test).
- [x] The rename mapping's category table matches `CATEGORIES` (test in `scripts/tests`).
- [x] A renamed random module draws the numbers of its first name (`a_renamed_module_keeps_its_random_numbers`).

## Levels and saved values

**Status:** Agreed and implemented, M3 ([ADR-0076](../adr/0076-level-names-saved-values-and-parameter-jacks.md)). Code: `ParamSpec::percent` and `ParamSpec::range_text` in `crates/kudelma-core/src/descriptor/param.rs`; the tests `keys_follow_the_name_rule`, `labels_are_in_sentence_case`, and `every_allowlist_entry_names_a_real_key` in `crates/kudelma-modules/src/tests.rs`, `saved_values_follow_their_unit` in `crates/kudelma-modules/src/tests/mappings.rs`, and `a_percent_reads_the_value_times_100` in `crates/kudelma-core/src/descriptor/param/tests.rs`.

A patch file saves each parameter as one number, or as the name of a choice ([Choices go by name](#choices-go-by-name)). These rules say which number, so the same idea is saved the same way on every module, and a value written by hand or sent on the control channel means what it says.

### Names for level and gain

For the parameters of modules a player can add, the label says what the control is:

| Label | The control reads | Saved as | Used for |
|---|---|---|---|
| **Gain** | dB | a linear factor, with the decibel mapping | A fixed trim on a signal that passes through: Amplifier, Audio In. An EQ band's boost or cut ("Low gain") is a number of dB, saved as dB. |
| **Level** | dB | a linear factor, with the decibel mapping; dB on Constant, whose level is its result | How loud a channel or a made signal is: a Mixer channel, Constant. |
| **Output** | dB | a linear factor, with the decibel mapping | The level after an effect's processing: 0 to 3.98, shown as −∞ to +12 dB, with 0 dB at 83% of the travel. On Dynamics it is 0 to 15.85, shown as −∞ to +24 dB, with 0 dB at 71%, because Dynamics' make-up gain can be set by hand here, and Auto make-up stops at +24 dB too. |
| **Factor** | a plain number, which may be negative | the number | A multiplier: Sum, Hold, Dynamics' Factor output. Depth and Offset's is Depth, as its name says. |
| **Feedback** | a share, which may be negative | -1 to 1 | A loop's own gain: Delay, Diffuser. |
| **Drive** | 0 to 1; the text may show the gain in dB | 0 to 1 | How hard a signal is pushed into a curve. |
| **Mix** | a share | 0 to 1 | The share of the processed signal. |

"Gain" never names a plain multiplier. An input jack carries a signal, not a control reading: the Amplifier's Level jack multiplies by a linear factor while its Gain knob reads in dB.

### Rules

1. **A share of a whole is saved 0 to 1, or -1 to 1 where it has a sign.** `.percent()` shows it as the value times 100: 0.55 reads "55%", and a typed "55%" sets 0.55. A parameter never has the unit "%". A percent past 100 is allowed only for a factor whose usual display is a percent, as a stereo width saved 0 to 2 would be shown 0 to 200%; the registry test lists each by module and key, and none is built yet. *Why:* a saved 0.5 then means half on every module (audit A-02). A share of one of two ways, as Chance's share of A, also names the way in its hover text and its spoken value, "70% A", while its field shows "70%" (`.share_of("A")`). *Why:* a bare "70%" does not say which way gets it.
2. **A trim on a signal is saved as a linear factor** and uses the decibel mapping ([modulation](modulation.md#parameter-mapping)), so its knob reaches silence at the bottom. *Why:* the gain modules multiply, and one form for every trim means `"output": 0.5` is −6 dB everywhere (audit A-03).
3. **A value that is itself a number of dB is saved in dB:** a threshold, a knee, a reduction range, an EQ boost or cut, Constant's level. It is read as written.
4. **A parameter with a unit has no other scale in the file.** Seconds are seconds and hertz are hertz.
5. **When a saved value changes meaning, the module's version goes up,** so an old patch opens it as an [unknown module](unknown-modules.md) and `kudelma check` fails, instead of loading a wrong number in silence.
6. **The help page gives the saved range, then how it reads,** such as "0 to 3.981072 (shown as −∞ to +12.0 dB)" or "0 to 1 (shown as 0% to 100%)". `ParamSpec::range_text` writes it from the descriptor.
7. **A note is saved in semitones from middle C and reads as its name.** `.reads_as_note()` shows 0 as "C4" and 4 as "E4", and a value between two notes with its cents, "E4 +30¢". A typed name sets the value: "E4", "c#3", "Db3", "C-1". A typed number is semitones. Key state's Key and Note filter's two ends read this way. *Why:* a player watching a key thinks "E4", not "+4 st", and the saved number stays the one pitch maths uses (navigator, #1171 review).
8. **A value of 0 that means something other than a number reads as a word.** `.reads_zero_as("All")` shows a MIDI channel of 0, which listens to every channel, as "All", and a typed "All" sets 0. Every other value reads as a number. Every MIDI channel parameter reads this way. *Why:* "0" is no channel, and a player should not have to read the description to learn it listens to all. A level in decibels may have the word too, in place of "−∞ dB": Tape's Hiss reads "Off" at 0 and "−60.0 dB" above, and a typed "-inf" still sets 0. A level with no word reads "−∞ dB". *Why:* a trim turned down is silent, but a noise at 0 is not there at all. A percent may have words for both ends, `.reads_zero_as("Off")` and `.reads_one_as("Full")`, when each end is a setting of its own: the Delay's Ping-pong reads "Off" at 0, "Full" at 1, and its percent between, "50%". Only the saved 0 and 1 read as the words, so 99.6% reads "100%", and a front-panel control narrowed to 0 to 50% reads "50%" at its top, not "Full". Typing a word sets its end. *Why:* "Full" says that each repeat changes side, where "100%" reads as just more of a share.

### Choices go by name

A parameter with choices is saved as the name the player sees, in quotes: `"shape": "Triangle"`, `"loop": "On"` ([ADR-0092](../adr/0092-a-patch-file-names-a-choice.md)). *Why:* a list can then be put in another order, or grow in the middle, and every patch still means the same choice.

1. **It holds everywhere a file keeps a parameter's value:** a module's `params`, the `params` of a sub-patch instance whose exposed item is a choice, what a slot holds, what an empty slot keeps for its next part, and the clipboard. The engine, the control channel, a control range, a modulation depth, a MIDI range, and a sub-patch's spread use the number, which is the place in the list.
2. **A value that does not fit stops the patch from loading,** with a message that names the module, the parameter, and what it takes. That is a name the list does not have, a number on a parameter with choices, or a name on a parameter without. A value that an empty slot keeps has to fit one of the parts that can go in it. A paste is refused in the same words, and then adds nothing. *Why not take the nearest or the default:* the patch would play something nobody chose, and the next save would keep it.
3. **A part swapped into a slot keeps its own value** where it has no choice of the name the part before it had. *Why:* parts differ, and a swap during a performance is never refused for it.
4. **A module this build does not know keeps its names as the file wrote them** ([unknown modules](unknown-modules.md)), also through copy and paste, and behind the tile of a sub-patch. An empty slot that held one, or a sub-patch, keeps what it got from it without a check, as such a part can have a list of its own.
5. **No two choices of one parameter have the same name.** The registry refuses the module.
6. **Renaming or removing a choice breaks the patches that use it.** Before the first release, change every patch in the same pull request.
7. **The screen shows a minus sign where the name has a hyphen before a digit,** at its start or after a space: Macro's "-1 to 1" reads "−1 to 1" on the tile's list, in the inspector, and in the value text, as a number in dB does ("−60.0 dB"). The file keeps the hyphen. *Why:* a hyphen is easy to type in a file, and a minus sign is what a reader expects to see before a number.

### Keys

A key is a port, parameter, display, or data-slot name (ADR-0075).

- **Lower case words joined by underscores,** a number right after its word (`level1`, `out90`).
- **A key splits where its label splits, and uses the label's words:** "Low cut" is `low_cut`, "Pre-delay" is `pre_delay`, "Low-pass" is `low_pass`.
- **Words are spelled out,** except the allowed short words `lfo`, `svf`, `midi`, `adsr`, `mod`, and `freq`, and the symbol `q`. Never an abbreviation such as `n` or `op`. A single letter is a key word only where the label is that letter, as `a`, `b`, `x`, and `y` are. An input whose [label follows a mode](#a-label-that-follows-a-mode) has no single label to spell, so Memory's keys stay `a` and `b`.
- **A key word of four letters or fewer is on the short-word list or the whole-word list.** The registry test `keys_follow_the_name_rule` checks every key word against both lists, so a new clipped word is a visible decision (ADR-0076).
- **Keys join words with underscores, module IDs with hyphens.** A key and an ID then never look alike. Neither is changed to match the other.

### Acceptance criteria: levels and saved values

- [x] Every key of every built-in module follows the key rules: the form, and every word is a whole word or on the allowed list (test over the registry). Implemented: `keys_follow_the_name_rule`.
- [x] Every label and choice name is in sentence case, with the allowed acronyms and symbols (test over the registry). Implemented: `labels_are_in_sentence_case`.
- [x] No parameter has the unit "%"; every percent parameter lies within -1 to 1, except a listed factor shown past 100% (test over the registry). Implemented: `saved_values_follow_their_unit`, and `literal_shares_and_trims_are_in_their_saved_unit` for numbers written in the source.
- [x] Every parameter labelled Gain, Level, or Output, or ending in one of them, reads in dB: the decibel mapping, or the unit dB and on the list of numbers of dB (test over the registry). Implemented: `saved_values_follow_their_unit`.
- [x] `.percent()` text: 0.55 reads "55%", -0.95 reads "-95%", and "55%" typed sets 0.55 (test). Implemented: `a_percent_reads_the_value_times_100`.
- [x] A choice is saved and read by its name, also through nested sub-patches, and a list in another order gives the same choice (`saved_values/tests.rs` in `kudelma-patch`, `saved_value/tests.rs` in `kudelma-core`).
- [x] A tile's choice comes back from copy and paste, also behind an unknown module, and a part's choice comes back from a swap out and in (`clipboard/tests/choices.rs` in `kudelma-app`, `saved_values/tests.rs`).
- [x] A name the list does not have, a number on a parameter with choices, and a name on a parameter without are refused, with the reason (the same tests).
- [x] Two choices with the same name are refused by the registry (`descriptor/param/tests.rs`).
- [x] The help page of a decibel-mapped or percent parameter gives the saved range, then how it reads (test on `range_text`). Implemented: `decibel_text_reads_as_the_spec_shows`, `centred_words_follow_the_value` (a percent), and `help_names_the_choice_a_span_follows`.
- [x] A note value reads "C4" at 0 and "E4" at 4, takes a typed name or number, and gives its saved range first; a MIDI channel reads "All" at 0 and takes a typed "All"; a level in decibels can read "Off" at 0; a percent can read "Off" at 0 and "Full" at 1, and a narrowed range never reads "Full" at its top (test). Implemented: `a_note_value_reads_and_is_typed_as_a_name`, `a_word_for_zero_reads_and_is_typed`, `a_level_in_decibels_can_have_a_word_for_zero`, `note_values_and_zero_words_are_checked`, `a_percent_can_have_words_for_its_ends`, `words_for_one_are_checked`.
- [x] A patch that names an old key fails to load with an error that names it, and so does a control-channel set (test). Implemented: `an_old_key_or_an_old_version_does_not_load_as_the_new_one`.

## Out of scope

- Showing labels on tiles and in the inspector, and descriptions on hover: [Labels and hover text](panels.md#labels-and-hover-text) in panels.md (Implemented).
- Generating help pages: [module help pages](help-pages.md) (#43).
- Text for panel widgets. (Display values are above.)
