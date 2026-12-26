# Scale and Tuning Specification

How a patch holds one tuning and a set of scales, how pitch modules follow them without cables, and how the patch changes key by itself.

- **Kind:** living specification.
- **Status:** Agreed, M3 (2026-11-01). The choices marked "Settled" were made with the maintainer. Built: the tunings and scales (`kudelma-theory`), the Scale and Tuning module with its built-in tunings, Scala import, the follow edge, the one-per-patch refusals, and the panel with its keys grid.
- **Decision behind it:** [ADR-0033](../adr/0033-one-scale-and-tuning-per-patch.md) (one scale and tuning per patch). Settles OQ-22.
- **Use case and requirements:** FR-LIB-29, FR-SIG-05, FR-LIB-19. Trait TR-08 (scale awareness).
- **Builds on:** [Module data](module-data.md) (the scales are a pattern slot), [Panel widgets: step grid](panel-widgets.md#step-grid) (the keys layout), [Clock and transport](clock.md) (the same pattern of patch-wide state).
- **Background:** [Equal divisions and just intonation](../learn/equal-divisions-and-just-intonation.md).
- **Prior art:** the Scala tuning file format (`.scl`) is a published, plain-text format used by many tools. We read it; we do not copy any tool's behaviour or tuning list.
- **Issues:** [#309](https://github.com/brylie/LoomDSP/issues/309). Users: [#308](https://github.com/brylie/LoomDSP/issues/308) (Pitch quantiser), [#307](https://github.com/brylie/LoomDSP/issues/307) (Multi-lane sequencer).
- **Code:** the tunings and scales are plain values in `crates/kudelma-theory` ([ADR-0067](../adr/0067-music-theory-lives-in-loom-theory.md)): `tuning.rs`, `scale.rs`, and the Scala reader `scala.rs`. An imported tuning is `kudelma_core::ImportedTuning`; the app reads a file through `kudelma-host-desktop`'s `scala_file.rs` and imports it in `crates/kudelma-app/src/tuning_import.rs`. `kudelma_core::scale` holds the patch's `ScaleTables`; `ModuleRole::Scale`, the follow edge in `compile/steps.rs`, and `ProcessContext::scale_at` carry them to modules. The module is `crates/kudelma-modules/src/pitch/scale.rs`.

## Goal

> My patch plays in A minor. At the end of the chorus, a bar trigger switches every quantiser and sequencer to C major at once. Another day I try the same patch in 19 equal divisions of the octave, and it still sounds in key.

## Terms

| Term | Meaning |
|---|---|
| **Tuning** | How the octave (or another period) is divided: a list of pitch classes, each an offset in cents from the reference, and the period. |
| **Pitch class** | One step of the tuning, in any octave. Class 0 is the reference: pitch 0.0, middle C in a 12-note tuning (FR-SIG-05). |
| **Scale** | A root (a pitch class) and a set of pitch classes that are in. |
| **Active scale** | The one scale the patch follows now. |

## Tunings

**Settled:** built-in equal divisions and two just sets, plus Scala import.

| Built-in tuning | Classes |
|---|---|
| Equal divisions of the octave | 5, 7, 12 (default), 17, 19, 22, 24, 31, 41, 53 |
| Just, 5-limit, 12 notes | 1/1, 16/15, 9/8, 6/5, 5/4, 4/3, 45/32, 3/2, 8/5, 5/3, 9/5, 15/8 |
| Just, 7-limit, 12 notes | 1/1, 15/14, 8/7, 7/6, 5/4, 4/3, 7/5, 3/2, 8/5, 5/3, 7/4, 15/8 |

- **Import:** a Scala `.scl` file, read on the control thread. Its pitches become cents; its last pitch is the period, the common reading of the format (its text does not say it). The tuning is stored in the patch, so it travels with it ([module data, Tunings](module-data.md#tunings)). *Why 64 classes at most:* a scale is one pattern lane of 64 cells ([data kinds](panel-widgets.md#data-kinds)).
  - **How a player imports.** The inspector of the Scale and Tuning module has a **Tuning file** row: what the slot holds (`None`, `Werckmeister III, 12 notes`, or `Bohlen-Pierce, 2 notes, period 3/1` when the period is not an octave, with its unit when it is in cents: `period 1901.955 cents`; a long name is cut to fit, and the hover text and a screen reader have it whole), an **Import Scala file** button, and, while it holds a tuning, **Clear**. The row is with the module's other data, near the end of the inspector. Import asks for a `.scl` file. A file that reads goes into the slot and Tuning moves to Imported, in one undo step; the status line says `Imported "Werckmeister III": 12 notes.` Cancelling the dialog changes nothing. **Clear** empties the slot in one undo step and leaves the choice, so Imported then plays 12 equal: `Cleared "Werckmeister III". Imported plays 12 equal.` The focus moves to Import Scala file after a refusal and after Clear.
  - **The name** is the file's description line, or the file's name without `.scl` when that line is empty. It loses control and invisible characters and is cut after 80 characters.
  - **What is read** ([the format's published description](https://www.huygens-fokker.org/scala/scl_format.html)): a line that starts with `!` is a comment; the first other line is the description, which may be empty; the next is the number of notes; then one pitch per line. A pitch with a point is cents (`701.955`, `408.`, `+100.0`); without one it is a ratio (`3/2`) or a whole number (`2`, meaning 2/1). Spaces and tabs before a pitch, and anything after it on its line, are ignored. 1/1 is not written. Lines end in LF, CRLF, or CR. The file is UTF-8, or Latin-1 when it is not UTF-8. After the description, blank lines are skipped anywhere.
  - **Kudelma's own rules,** apart from the format's text, so a file that breaks one is refused: the last pitch is the period; 1 to 64 notes (the format allows 0, which is 1/1 alone with no period); every pitch above 1/1, each higher than the one before, and the period higher than every other pitch (the format says nothing on order); a period of at least 1 cent (*why:* the quantiser counts periods in a 32-bit number, which a smaller period would overflow); no pitch above 76,800 cents (64 octaves); no ratio part past 18,446,744,073,709,551,615 (`u64`); cents written as digits with a point and an optional sign, with no exponent. A file larger than 64 KiB, a folder, or a file with a NUL byte is not a Scala file.
  - **Across platforms:** a ratio's cents come from the platform's `log2`, so the last bit of a pitch may differ between targets, wasm included. On one target the output is bit-identical.
  - **A refusal** changes nothing and says the line, counted from 1 with comments and blank lines, as an editor shows them: `Could not import "my.scl". Line 7: "abc" is not a pitch. Write cents with a point (701.955) or a ratio (3/2). The tuning is unchanged.` Each rule has its words: `expected a number of notes, such as 12.`, `the file says 0 notes. A tuning needs at least 1.`, `the file says 80 notes. Kudelma holds at most 64.`, `"3/0" divides by zero.`, `"0/1" is not a pitch above zero.`, `"…" has a number too large to read.`, `"80000.0" is higher than 64 octaves, the most Kudelma holds.`, `this pitch is not above 1/1. Kudelma needs pitches in rising order, above 1/1.` (the first pitch), `this pitch is not above the one before. Kudelma needs pitches in rising order.`, `the last pitch is the period, and it must be higher than every other pitch.`, `the period is under 1 cent. Kudelma needs a period of at least 1 cent.`, `the file says 12 notes, but only 10 pitches follow.` (at the file's last line), and `the file says 12 notes, so this extra pitch is not expected.` A file that is not a Scala file has no line: `"x.wav" does not look like a Scala file. Pick a .scl file. The tuning is unchanged.` One that cannot be opened: `Could not read "my.scl". The tuning is unchanged.` A quoted part of a file is cleaned and cut as a name in a message is ([module data](module-data.md)).
  - **The control channel** cannot answer a file dialog, so it cannot import, and says so: `Import Scala file opens a file dialog, which a script cannot answer.`
- **Pitch of a note:** class `k` in octave `o` has pitch `(o × period + cents_k) / 12000`, in Kudelma pitch units (0.1 per octave of 1200 cents). The octave numbering puts class 0 of octave 0 at pitch 0.0.

## The Scale and Tuning module (MT-PITCH-03)

`core.pitch.scale`:

| | |
|---|---|
| Inputs | `next` (trigger, default 0), `select` (default 0), `reset` (trigger, default **transport reset**) |
| Outputs | `root` (pitch of the active root in octave 0), `changed` (trigger when the active scale changes), `scale` (the active scale as a phase, 0 to 1: scale k of N, from 0, is `k / N`, rounded up to the smallest `f32` whose `floor(x × N)` is k) |
| Parameters | `tuning`: a choice of the built-in tunings, named "5 equal" to "53 equal", "Just 5-limit", and "Just 7-limit" (default "12 equal"), and "Imported", which plays the `tuning` slot's tuning, and 12 equal until one is imported. Picking Imported with nothing imported says so in the status line: `No tuning imported yet. Playing 12 equal. Use Import Scala file, near the end of the inspector.` While Imported is chosen, a screen reader hears after the select's value `Imported, none yet` or `Imported: Werckmeister III`. `mode`: 0 Step (default), 1 Select. `scales`: whole number 1 to 8, default 1. `root1` to `root8`: whole number 0 to 63, default 0, clamped to the tuning's classes. `tuning`, `scales`, and the roots change the patch's tables, so an edit recompiles, and modulation and MIDI cannot target them |
| Data | `scales`: a pattern slot of 8 gate lanes, one cell per pitch class; every cell of every lane starts on. `tuning` ("Tuning file"): the imported tuning, when there is one |
| Panel | A select list for `tuning`; a [step grid in the keys layout](panel-widgets.md#step-grid) with the notes of the active scale and its root marked, whose caption names the scale ("Scale 2", the display value `active`); after one empty unit, so the caption reads with its keys, a select list for `mode`; a number for `scales` ([panels](panels.md), principle 11). In the grid's [larger view](panel-widgets.md#in-the-larger-view) a list picks which scale in use to see and edit. The roots are set in the inspector. |

**Settled:** one tuning and up to eight scales.

- A new module has scale 1 = every class in (chromatic), root 0.
- **A scale lane with every cell off holds no notes.** A lane the stored pattern does not have reads as off, as a missing pattern lane does ([module data](module-data.md)); an empty `scales` slot means every class of every scale is in. A module that follows the scale decides what it plays when the scale holds no notes.
- **Step:** each `next` trigger moves to the next scale, wrapping after `scales`. **Select:** the active scale is `floor(select × scales)`, clamped. Mode is a setting, not chosen by a cable ([M1 modules](p1-modules.md#sample-and-hold-corerandsample-hold)).
- `next` moves to the next scale, but the first `next` after the start or a reset stays on scale 1 and the second moves to scale 2. This is the rule every stepping module follows ([clock.md](clock.md)): after a reset, the first clock plays the first step. `reset` goes back to scale 1 and waits, so a `reset` and a `next` on the same sample also give scale 1. A new patch that steps on the Transport's `bar` trigger starts in scale 1 with no reset: the bar trigger on the first playing frame is the first `next`. To start in scale 1 after each jump too, cable the Transport's `jump` to `reset`.
- The module runs as one voice: it reads voice 0 of each input, and a bundle on `next` gives one active scale.
- **A change applies on the trigger's sample.** *Why:* the patch chooses the moment. A bar trigger from the Transport changes key on the bar; a Chance in front makes it "sometimes".
- Changing the tuning or editing a scale is an edit, applied at a buffer boundary and covered by undo, like any module data. A data edit to the scales reaches the engine's tables in the same buffer as the slot itself.
- **One per patch, at the top level.** Adding a second is refused: `A patch has one Scale and Tuning module.` Adding one inside a sub-patch is refused, even when the patch has none: `A sub-patch cannot hold the Scale and Tuning module. Add it at the top level.` A file with one inside a sub-patch definition does not load, as one with a Transport there does not. A paste never adds one, as it never adds the Transport ([clipboard](clipboard.md), rule 6). Copy and duplicate leave it out. Pasted text that holds one leaves it out with its cables. The rest of the paste goes ahead, and the status bar says so: `The Scale and Tuning module was left out: a patch has one, at the top level.` The same applies inside a sub-patch ([sub-patches, rule 8](sub-patches.md#rules)). Collapse leaves it outside, and inserting a file drops it and turns its cables into ports. *Why:* "patch-wide" must mean one answer. The second refusal is made where a module is added, not when a patch loads, so a file with two still loads (see More than one Scale and Tuning module, under [Following the scale](#following-the-scale)).

## Following the scale

- The engine gives every module the active scale and the tuning through `ProcessContext`, as fixed-size tables (64 classes). No allocation on the audio thread (AGENTS.md rule 1).
- A module set to Patch reads the tuning with `ctx.tuning()` and the active scale at frame `i` with `ctx.scale_at(i)`. A module set to Own reads its own scale with `ctx.own_scale(&scale)`, in the patch's tuning.
- **The active scale is a phase.** The `scale` output reads "which one of N" as a Selector's `select` does: 0 picks the first, and each 1 / N further picks the next. A reader takes scale `floor(value × N)`, held to the last, with N from the tables of the same block (`ScaleTables::index`). *Why:* the output can then drive a Selector, a Step Select, or a sequencer's `select` with no scaling, and Selector and Scale and Tuning use one rule for "which one" (module audit A-12).
- A patch with no Scale and Tuning module gives 12 equal divisions, every class in, root 0.
- **The follow edge (ADR-0033's hidden cable).** The compiler orders every module that follows the patch scale after the Scale and Tuning module, as if a cable joined them. *Why:* a key change must reach them on the same sample. A module follows when its `scale` setting is Patch; the setting is a graph-shaping choice, so a module set to Own has no edge and is never pulled into a loop by it. The Scale and Tuning module is always scheduled, even with no cable of its own, because its tile shows the active scale, a display value ([FR-GRAPH-09](../product/requirements.md)).
- **A loop through the follow edge** is broken with a one-sample delay and reported, as any loop is ([ADR-0002](../adr/0002-graph-execution-and-feedback.md)). The delay goes on a cable or an assignment in the loop, never on the follow edge. Every such loop has one, because the edge only leaves the Scale and Tuning module, and only a cable, or an assignment to `mode`, reaches it. The status line adds "1 loop through the patch scale" (or "N loops through the patch scale") to its count of loops, and the patch map's loop says "Runs through the patch scale, which no cable shows".
- **More than one Scale and Tuning module.** A file with two still loads. The one with the lowest module ID gives the patch its tables and its follow edges, as the lowest-ID Transport does, and the status bar warns, naming the used one by its tile's caption, since a player cannot see module IDs: `This patch has 2 Scale and Tuning modules. Only Scale and Tuning 3 is used.` A module that is not used still runs on the used one's tables, so its `root`, `changed`, and `scale` outputs follow the used one's tuning and roots, with its own active scale.
- **Counting scale steps.** A scale's steps are its classes in order upward. Step 0 is the first class in the scale at or below the root, going round, so it is the root when the root is in; a class above the root reached that way is in the octave below. Every module that counts scale steps uses this one rule ([ADR-0067](../adr/0067-music-theory-lives-in-loom-theory.md)): the sequencer's pitch lanes, and Chord, which counts from a chord root outside the scale the same way. *Why at or below:* it matches Chord's count from the nearest scale note below, and the quantiser's lower class on a tie.
- **A module that reads the scale at moments of its own** gets the new scale from the switch's sample, and uses it at its next such moment. [Chord](p2-modules.md#chord-sequencer-mt-seq-07) and the [sequencer's pitch lanes](p2-modules.md#multi-lane-sequencer-mt-seq-01) use it when they next enter a step, and a switch on the same frame as a step entry uses the new scale. The [pitch quantiser](p2-modules.md#pitch-quantiser-mt-pitch-02) in On trigger mode uses it at its next trigger, and a trigger on the switch's frame uses the new scale. *Why:* a chord or a note that changes in the middle of its step sounds like a mistake.
- **Scale awareness (TR-08).** A scale-aware module has a `scale` setting: 0 Patch (default) or 1 Own. Own uses a one-lane scale pattern stored in the module, over the patch tuning. A module that numbers scale steps from the root also stores a `root`; a module that moves a note by steps counted from the note itself ([note effects](note-effects.md#rules), rule 5) has none, since a root would change nothing. *Why the tuning is never the module's own:* every pitch module must agree on what a note is.

## Rules

1. **One tuning per patch.** *Why:* notes mean the same everywhere in a patch.
2. **Key changes are sample-accurate and block-size invariant.** *Why:* AGENTS.md rules 2 and 3.
3. **Imported tunings live in the patch.** *Why:* a patch must play the same on another computer without the `.scl` file.
4. **No module means 12-tone equal temperament, chromatic.** *Why:* patches without a scale behave as today.

## Acceptance criteria

- [x] Each built-in tuning gives the listed cents for each class, and pitch 0.0 is class 0 of octave 0 (unit tests: `crates/kudelma-theory/src/tuning/tests.rs`).
- [x] A Scala file imports, saves in the patch, and reloads without the file; a broken file is refused with its line number (tests: `crates/kudelma-theory/src/scala/tests.rs`; `a_tuning_survives_the_file` and `a_bad_tuning_loads_empty_with_a_message` in `crates/kudelma-patch/src/data/inline/tests.rs`; `an_imported_tuning_reaches_the_quantiser`, `a_tuning_change_alone_reaches_the_quantiser`, and `an_imported_tritave_snaps_in_every_period` in `crates/kudelma-modules/tests/quantise.rs`; `an_import_is_one_undo_step`, `a_saved_tuning_reopens_without_its_file`, `a_broken_file_changes_nothing`, `clear_is_one_undo_step` (a quantiser heard through the engine), and `a_cancel_changes_nothing` in `crates/kudelma-app/src/tuning_import/tests.rs`).
- [x] A `next` trigger switches the scale, and a quantiser later in the patch uses the new scale on the same sample, at block sizes 1, 77, and 512 (engine test: `a_key_change_reaches_the_quantiser_on_the_trigger_sample` in `crates/kudelma-modules/tests/quantise.rs`).
- [x] A quantiser placed before the Scale module in the module list still switches on the same sample (the same test, with the quantiser's ID first: the follow edge orders them).
- [x] After the start or a reset, the first `next` stays on scale 1 and the second moves to scale 2 (test: `scale_and_tuning_plays_its_first_scale_on_the_first_clock` in `crates/kudelma-modules/tests/first_step.rs`).
- [x] The `scale` output, cabled to a Selector's `select` with Count set to the number of scales, picks the input of the same number, for 2 to 8 scales (test: `the_active_scale_picks_the_same_selector_input` in `crates/kudelma-modules/tests/scale_phase.rs`).
- [x] A second Scale and Tuning module is refused (test: `the_scale_module_is_one_per_patch_and_lives_at_the_top_level` in `crates/kudelma-app/src/levels/tests.rs`).
- [x] Adding a Scale and Tuning module inside a sub-patch is refused, even when the patch has none; pasting a group that holds one inside a sub-patch adds the rest without it (tests). Same test; a file with one inside a sub-patch definition is refused (`crates/kudelma-patch/src/flatten/tests.rs`).
- [x] A patch without the module quantises to 12 equal divisions, chromatic (test: `with_no_scale_module_the_quantiser_is_chromatic_in_12_equal`).
- [x] A module set to Own ignores a patch key change, but follows a patch tuning change (test: `own_ignores_the_key_but_follows_the_tuning`).
- [x] Switching scales does not allocate on the audio thread, with a follower and two pitch quantisers reading it (`no_alloc` test: `switching_scales_never_allocates` in `crates/kudelma-modules/tests/no_alloc.rs`).

## Out of scope

- Tunings with more than 64 classes ([panel widgets, open points](panel-widgets.md#open-points)).
- Tunings that change on a trigger. Only the scale switches.
- Retuning MIDI input notes to the tuning. The note model is settled ([polyphony](polyphony.md), ADR-0038), so this can now be specified; it is not part of M2's note input.
- Keyboard mapping files (Scala `.kbm`).

## Open points

None.
