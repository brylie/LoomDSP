# Wavetables Specification

How a wavetable is held, made ready, and read without aliasing, by the Wavetable oscillator and by the LFO's Wavetable shape.

- **Kind:** living specification.
- **Status:** Agreed, 2026-12-04. Built in part: the FFT and the direct DFT of rule 9, the levels (rules 4 to 8), the built-in tables' frames (rules 17 to 21), the reader (rules 1 to 3 and 10 to 12, and the ramp of rule 14), and in kudelma-core and kudelma-patch the `wavetable` option, its registry checks, the frame length on `Buffer`, `misfit`, `SlotData::Builtin`, the patch format, and in `Controller` the levels each place plays, built apart and swapped in (rules 13, 14, and 16, the engine side). `kudelma render` and the module harness build every table's levels before they play (rule 15). The app builds each table's levels off the UI thread while the old table plays (rules 13 and 14), builds them all before it plays in a run with no window (rule 15), and makes Basic when it starts (rule 22). The desktop loader keeps a table's original whole, gives a chosen file the default frame length, and reads the length a patch states, refusing one that cannot be read. The one count holds a loaded table's levels (rule 26) and each built-in table once (rule 27), the same when a patch opens and while it is open. The Wavetable oscillator is built and ships. Its table slot, and the LFO's, hold [built-in tables only](module-data.md#built-in-tables-only) until each audio file can state its rights; loading a file is built and runs on the test module `test.wavetable`. The oscillator's panel shows no wave until the frames view ([#288](https://github.com/brylie/LoomDSP/issues/288), M4) is built. The inspector shows a table's words, its Table list, and its Frame length list, and a load says its frames. The Building and Built messages, and a failed build's words, are built. Edits that grow the levels are refused past the limit (rule 28), and an unknown built-in table has its row and warning. The LFO's Wavetable shape is built on `core.mod.lfo`. A data slot hides by a mode as a parameter does (`DataSlotSpec::shown_when`, ADR-0030), and a hidden slot keeps its table, which still counts. Every criterion left unticked is not built yet.
- **Decision behind it:** [ADR-0065](../adr/0065-wavetables-are-band-limited-by-levels-built-at-load.md) (band-limited levels built at load). It builds on [ADR-0042](../adr/0042-unpatched-phase-inputs-are-wired-for-the-player.md) (the own phase), [ADR-0032](../adr/0032-module-data-in-typed-slots.md) and [ADR-0060](../adr/0060-loaded-audio-keeps-its-original.md) (audio in typed slots, which keeps its original), [ADR-0064](../adr/0064-audio-in-a-patch-has-hard-limits.md) (hard limits), and [ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md) (pure algorithms).
- **Use case and requirements:** FR-LIB-02 (the wavetable reader), FR-LIB-04 (the LFO), FR-LIB-19 (module data). Catalogue entries [MT-SRC-01 and MT-MOD-01](../product/module-catalogue.md), the "wavetable" choice of trait TR-01 (shape source).
- **Builds on:** [Oscillators](oscillators.md) (the phase rules), [Module data](module-data.md) (buffer slots, files, limits, undo), [LFO](p1-modules.md#lfo-mt-mod-01), [Panel widgets: Waveform](panel-widgets.md#waveform) (the frames view), [Live patching](live-patching.md) (rule 9, the ramp), [UI layer](ui-layer.md) (section 7, the accessibility tree).
- **Background:** [Wavetables](../learn/wavetables.md) explains what a wavetable is, why reading one fast aliases, and how levels stop it. [Phase and cycles](../learn/phase-and-cycles.md) explains the phase. The measurements behind the numbers here are in the research snapshot [Wavetable aliasing](../research/2026-12-wavetable-aliasing.md).
- **Prior art:** many hardware and software synthesizers read single cycles from a table and move a position through several of them. Tables of 256 frames of 2,048 samples are a common size in today's tools. We take that convention, not any tool's design, names, or tables.
- **Issues:** [#1027](https://github.com/brylie/LoomDSP/issues/1027) (the wavetable shape of MT-SRC-01 and MT-MOD-01). The frames view is [#288](https://github.com/brylie/LoomDSP/issues/288).
- **Code:** the FFT and the direct DFT are `crates/kudelma-dsp/src/fft.rs`; the levels, the built-in tables' frames, and the reader are `crates/kudelma-dsp/src/wavetable/`, with the cubic in `crates/kudelma-dsp/src/interpolate.rs`. The oscillator is `crates/kudelma-modules/src/osc/wavetable.rs`, beside the other oscillators, and the LFO's shape is in `crates/kudelma-modules/src/lfo.rs`.

## Goal

> I add a Wavetable oscillator and play a note: it sounds at once, a sine. I turn Position and it moves through a triangle, a ramp, and a square. I load a table I made, turn Position again, and hear it morph. I play it from the lowest note to the highest, and it never whistles with tones that are not in the wave.

> On an LFO I pick the Wavetable shape and load the same table, so a slow sweep follows a shape I drew.

Loading a table of one's own waits until each audio file can state its rights. Until then the shipped slots hold built-in tables only, and the player picks Harmonics or Pulse width in the Table list where the stories load a file ([module data](module-data.md#built-in-tables-only)).

## Behaviour

### The Wavetable oscillator

`core.osc.wavetable` ("Wavetable") is one more module of the Oscillator type (ADR-0017), beside the Oscillator. It has the Oscillator's Tune and Octave and its rules ([oscillators](oscillators.md#rules)): an own phase with no cable, a phase cable that replaces it, a `phase_mod` input that moves where the table is read, and the Sound source role.

- **No `sync` input.** It has the other oscillators' ports except hard sync's. A Phase Generator ahead of the `phase` input restarts the wave on a trigger instead. *Why:* hard sync smooths the jump at each restart by the shape of the wave ([hard sync](oscillators.md#hard-sync)), and a loaded table has no known shape. A restart from a phase is a phase's job, which the Phase Generator already does.
- **Built-in tables only, for now.** It ships in the module list with its help page. Its `table` slot takes no audio file until each audio file can state its rights: it plays Basic, Harmonics, or Pulse width ([module data](module-data.md#built-in-tables-only)).

| | Name | Signal | With no cable | What it does |
|---|---|---|---|---|
| Input | `pitch` | pitch | 0, middle C | Sets the frequency, at 0.1 per octave. |
| Input | `phase` | phase | own phase | Position in the cycle, from 0 to 1. A cable replaces the own phase. |
| Input | `phase_mod` | modulation | 0 | Moves where the table is read, in cycles, as on the [oscillators](oscillators.md#phase-modulation). |
| Output | `out` | audio | | The wave, as the table holds it. |

| Knob | Range | Default | What it does |
|---|---|---|---|
| `tune` | -48 to 48 semitones | 0 | As on the other oscillators. |
| `octave` | -10 to 10 octaves | 0 | As on the other oscillators. |
| `position` | 0 to 1 | 0 | Which frame plays: 0 is the first, 1 the last, and between them two neighbours are mixed. |

| Data slot | Label | Kind | What it holds |
|---|---|---|---|
| `table` | Table | buffer, mono, a wavetable | The wavetable. With nothing loaded, it plays the built-in table **Basic**. |

- **The panel** shows Tune, Octave, and Position. The Waveform widget with its frames ([#288](https://github.com/brylie/LoomDSP/issues/288)), bound to `table` with `position` as its marker, joins them above when #288 is built; until then the panel shows no wave. *Why not the shape preview:* the preview samples a function of the parameters, and cannot read a slot's table.
- **A display value,** `position`, labelled Read position, gives the frame that is read now, from 0 to 1, with modulation. The frames view draws it as the thin line on its strip, once [#288](https://github.com/brylie/LoomDSP/issues/288) is built.
- **`position` is smoothed over 5 ms,** the default for a parameter ([P1 modules](p1-modules.md), rule 3). The time is set with `ParamSpec::smooth`, so modulation is added unsmoothed ([modulation](modulation.md), rule 7). The module implements `param_glide` for it, so the first assignment on `position` does not step.

### The LFO's Wavetable shape

The LFO's `shape` gains a sixth choice, 5 Wavetable, after Square.

- With it come a `table` slot and a `position` knob, as on the oscillator, with the same smoothing. The slot keeps its table when another shape is chosen.
- The LFO's phase stays its own: Free or Synced while `phase` is unplugged, with bar phase as the input's default. A cable drives it in either mode ([ADR-0066](../adr/0066-a-patched-phase-cable-always-wins.md)). It has no own phase in the sense of ADR-0042.
- **Off the Wavetable shape the readers rest.** They read nothing while the shape, modulated or not, is another one, and they start again on the frame the shape becomes Wavetable, with no ramp and a first step of 0 (rules 11 and 14). A table swapped in meanwhile plays at once. *Why:* a reader that rested has no output to ramp from, and a resting reader costs nothing.
- **The panel:** the LFO's [Waveform face](module-faces.md#the-waveform-face) shows on every shape. On shape 5 it draws the cycle the LFO really played, captured from its outputs, since the parameters cannot say what a table holds, and names the table and the two frames Position sets at its top left, clear of the Amount handle at the top right: `Basic · triangle → ramp`, by name for Basic and by number for the others (`Harmonics · 24 → 25`), and one frame alone when Position is on it. The words follow the Position knob, so they change on an edit and not as modulation moves the frame; the Read position display value gives the frame read now. The tile keeps its size on every shape. Position sits on the row of Rate, Amount, Offset, and Skew, and shows on shape 5 only. *Why Position hides and is not dimmed:* a module's own panel hides a control its mode does not use ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)); it is last in its row, so hiding it empties no row.
- **A display value,** `read_position`, labelled Read position, gives the frame read now, from 0 to 1, with modulation, as the oscillator's `position` does. Its name differs from the knob's, as the readout and the knob share one panel.
- `out90`, `out180`, and `out270` read the same table at `fract(p + 0.25)`, `fract(p + 0.5)`, and `fract(p + 0.75)`, as for the other shapes. Each of the four wave outputs has a reader of its own.
- It uses the same reader and the same level pick as the oscillator. At LFO rates that is level 0 almost always, so the table plays as stored. From about 17 Hz at 48 kHz it blends in level 1, and at 50 Hz it reads levels 3 and 4.
- A loaded table plays as stored, so it can pass 1. The built-in tables peak at 1 at level 0, which is what an LFO reads.

### What shows when

| Module | Table row in the inspector | Table list | Frame length list | Position knob and frames view |
|---|---|---|---|---|
| Wavetable oscillator | Always | Always | While a file is loaded | Always |
| LFO, shapes 0 to 4 | Hidden | Hidden | Hidden | Hidden; the face draws the shape |
| LFO, shape 5 Wavetable | Always | Always | While a file is loaded | Always; the face draws the captured cycle and names the table |

*Why the LFO hides the row:* a control that does nothing is hidden, on the panel and in the inspector alike ([ADR-0030](../adr/0030-panels-hide-controls-a-mode-does-not-use.md)).

### The table

A table is a list of **frames**. Each frame is one cycle of a wave. A table plays 1 to 256 frames, all of one length.

- **Built-in tables** are made by the app and cost no file. A slot holds one by its name.
- **A loaded table** comes from a FLAC or WAV file, as any [buffer](module-data.md#loading-audio-into-a-slot). Stereo is mixed to mono as it is read. The oscillator's and the LFO's slots take no file yet: they hold [built-in tables only](module-data.md#built-in-tables-only).

| Built-in table | Frames | Frame j, counted from 0 |
|---|---|---|
| Basic | 4 | A sine, a triangle, a ramp, and a square, in that order. |
| Harmonics | 64 | Harmonics 1 to j + 1, at `1/h`, with the signs of the ramp: a sine that gains one harmonic per frame, up to a rising ramp of 64 harmonics. |
| Pulse width | 64 | A pulse that is high for a part `w` of the cycle, from `w = 1/2` at frame 0 to `w = 1/32` at frame 63, in equal steps, with its mean removed. |

### Frame length

A file holds no mark that says how long its frames are, so the player says it. The inspector row of a table has a **Frame length** list while a file is loaded.

| Choice | Frames of |
|---|---|
| One cycle | The whole file is one frame. It is offered for a file of 2 to 65,536 samples. |
| 256, 512, 1,024, 2,048, 4,096 | That many samples. The table plays the whole frames that fit, up to 256 of them. |

- **The default** is One cycle when the file is shorter than 2,048 samples, or when it is not a whole number of frames of 2,048 and is at most 65,536 samples long. Otherwise it is 2,048. *Why:* a single cycle of 3,000 samples must not be cut into a frame whose end does not meet its start, and a table of 64 frames of 1,024 is also a whole number of frames of 2,048.
- **The list** keeps the order of the table above, and offers only the choices that hold at least one frame of the file. A power of two that is the file's whole length is not offered, as One cycle is the same table. A file whose frame length is its whole length shows One cycle, also a file of exactly 2,048 samples at the default.
- **The original is kept whole,** up to 1,048,576 samples (256 frames of 4,096) whatever its frame length, or the whole file for One cycle. The limit is in samples, not in frames: a table of frames of 2,048 keeps 1,048,576 samples too, and plays its first 256 frames. It is counted and saved whole. Only the build of the levels cuts it to whole frames. *Why:* a later change of frame length needs the samples that the first length did not use, and the file it came from may be gone.
- **A change** builds the levels again from the original, and is one undo step: **change frame length of Wavetable**. *Why:* a wrong length plays an octave off, or a sub-octave, with nothing to warn. The player can hear that and fix it in one step.

### In the inspector

The Table row's words, which are also the slot node's value for a screen reader:

| The slot holds | The row says |
|---|---|
| Nothing loaded | `Basic, 4 frames` |
| A built-in table | `Harmonics, 64 frames` |
| A file | `64 frames of 2,048, mono` |
| A file whose levels are being built | `Building 64 frames` |
| A file whose levels could not be built | `Could not build 64 frames`. The table it played before plays on |
| A file being read | `Loading`, as for [any slot](module-data.md#loading-audio-into-a-slot) |
| A file that is missing, cannot be read, or has no room in memory | `Missing: a-6-table.1.flac`, `Could not read: a-6-table.1.flac` with its reason, or `Not loaded: a-6-table.1.flac`, as for any slot. Reasons are such as `its frame length, 1,024, is longer than the file` and `its frame length, 300, is not one that this version reads`. The slot plays its default, Basic |
| A built-in table this build does not know | `Unknown table "wobble": plays Basic` |

- **The Table list** is a [select list](panel-widgets.md#select-list) with a fixed order: Basic, Harmonics, Pulse width, and last `From file`, which is in the list only while a file is loaded. `From file` is that label, not the file's name.
- **Choosing a built-in table over an unknown name** replaces the name, also when the choice is Basic, which the slot plays already. It is one undo step, **change table of Wavetable**, and the warning goes with the name. *Why:* the player needs a way to clear the warning without editing the file.
- **Choosing a built-in table replaces the file,** with no question. It is one undo step, **change table of Wavetable**, and undo brings the file back, as the step holds its audio. This is on purpose. *Why:* a choice in a list acts at once, as every other list does, and undo is the safety.
- **The Load audio file button** works as for any buffer slot. In a slot of [built-in tables only](module-data.md#built-in-tables-only), as on the oscillator and the LFO, a press opens no dialog and says why.
- **The amount line,** `Patch audio: 3.2 MB of 10 MB`, sits under the Table row, as under any audio slot ([module data](module-data.md#limits)). It counts the patch's audio files, so a built-in table adds nothing to it. On an LFO it hides with the Table row, as nothing above it is shown.

### Words

| When | The status bar says | As |
|---|---|---|
| A file was loaded | `Loaded "pad.wav" into "Table": 32 frames of 2,048. Change Frame length if it sounds wrong.` With One cycle: `Loaded "cycle.wav" into "Table": One cycle: 1 frame of 600. Change Frame length if it sounds wrong.` | Spoken info |
| A file was loaded, and its end is not a whole frame | The same, then ` The last 952 samples are not played.` It is said only when what is left is shorter than one frame. A file with more frames than a table holds plays its first ones, and the cut says so | Spoken info |
| A loaded file is longer than 1,048,576 samples | The cut among the load's changes, in frames of the table's length, the file's last one counted when it is not whole: `kept the first 512 frames of 624` for frames of 2,048. The frames and their length still come first, as in any load: `256 frames of 4,096, kept the first 256 frames of 258`. *Why:* the cut counts frames, and only the head says how long they are | Spoken info |
| A loaded file has 1 sample | `Could not load "click.wav": it is shorter than one frame of 2 samples.` | Warning |
| A build after a change of frame length or of table takes more than 250 ms | `Building "Table"`, then `Built "Table"` | Spoken info |
| A build fails, as when there is not enough memory | `Could not build "Table": there is not enough memory. It plays the table it played before.` | Warning |
| A stated frame length cannot be read | `Could not read "Song.audio/a-6-table.1.flac": its frame length, 1,024, is longer than the file. "Table" plays Basic.` | Warning |
| A table would pass the memory limit | For a change to 256 frames of 1,024, whose levels take 25.3 MB: `Cannot change frame length: its levels need about 30 MB, and the patch's audio would need more than 1 GB of memory`. Each way in has its own start, such as `Could not load "pad.wav":` or `Cannot change table:`. The first LFO of a patch counts Basic's 0.4 MB, also on a sine: `Cannot add LFO: its built-in wavetable needs about 10 MB, and the patch's audio would need more than 1 GB of memory` | Warning |
| The pointer rests on the Table list | `Table: the frames this slot plays. A built-in table replaces a loaded file.` | Hover text |
| The pointer rests on the Frame length list | `Frame length: the samples in one cycle of the file. A wrong length plays at the wrong pitch.` | Hover text |
| A refusal names the tables' levels | A load: `Could not load "pad.wav": its levels need about 30 MB, and the patch's audio would need more than 1 GB of memory`. A paste or a library item that adds two tables that no place plays: `Cannot paste: its built-in wavetables need about 20 MB, and ...`. A refusal for any other limit, such as the files' limit, says that limit alone | Warning |
| A patch names an unknown built-in table | `Wavetable "Table": this version does not know the table "wobble". It plays Basic, and saving keeps the name.` | Warning |

- **A load** has no build message of its own. Its row says `Loading` while the file is read, then `Building 64 frames` while the levels are built. The status bar says `Loading "pad.wav"` through both, then the Loaded message.
- **Only the player's own changes speak:** a choice in the Table list or the Frame length list, and a load. A build that an undo, a redo, a paste, or opening a patch starts says nothing, as the step's own words are what the player waits on. A build shared by two places is said by the label of the place that was changed.
- **A build stopped** by New, Open, or Quit says nothing, as the patch it served is gone. **A build that another edit replaces** says nothing either: `Built` follows only the latest build.
- **The count of frames** reads `1 frame` for one, and `frames` for more. The load message names the frame length as the Frame length list shows it, so a file of exactly 2,048 samples loads as `One cycle: 1 frame of 2,048`.
- **Status messages about the slot name it by its label,** as the load does: `"Table"`. Undo steps keep the convention of [undo](undo.md), named after the module: **change table of Wavetable**, which on an LFO reads **change table of LFO**.
- A build of 250 ms or less says nothing. *Why:* the old table plays meanwhile, and two messages for a change the player just made are noise for a screen reader.
- A change of the row's words is not announced. The status bar carries what must be heard.
- Memory is rounded up to ten MB and says `about`, as in [module data](module-data.md#limits).

### Accessibility

It follows [UI layer](ui-layer.md), section 7, and [panel widgets](panel-widgets.md#shared-rules), rules 4 and 5.

- **The Table list and the Frame length list** are combo boxes, as every select is (section 7, rules 15 and 32), named `Table` and `Frame length`. Their values read as their choices, such as `Basic`, `2,048 samples`, or `One cycle`. They work by keyboard alone, as every select list does, and the Frame length list can still be used while a build runs.
- **The frames view** reads as one line: `Table, 64 frames of 2,048, position 0.37, frame 24 of 64`. The position is the base value, not the live one. The frame number counts from 1: `round(position × (frames - 1)) + 1`. The live read position is never announced.
- **The view is a composite** with one part, the Position marker (panel widgets, rule 4). The marker and the Position knob are one parameter node, so a screen reader does not meet the same value twice.
- **Reduced motion:** the live position line moves only at 250 ms steps, as a live shape does ([module faces](module-faces.md#reduced-motion)). The frame outlines never move, and the large outline of the mixed frame follows the same steps.
- **The position line** is a token of the style definition, at 3:1 or more against the strip (NFR-UX-08). It differs from the marker by its shape: a thin line, where the marker is a handle.
- **Focus:** after a Table choice, focus stays on the Table list, also when the Frame length list goes away. When an undo or a redo takes the Frame length list away while it has focus, focus moves to the Table list. When the LFO's shape changes and Position goes away while it has focus, focus moves to the Shape list. When Wavetable is chosen, focus stays on the Shape list, and Position and the frames view follow it in reading order.

### In the patch file

- A slot with Basic is at its default, and is not written.
- A slot with another built-in table writes its name, and no file: `"table": Buffer(builtin: "harmonics")`. The names are `basic`, `harmonics`, and `pulse_width`. They are IDs, as a module's are. Such an entry holds its name alone: with `frame_length`, `slices`, or a `scale`, which belong to a file, it is not an entry this build can read.
- **An entry has `file` or `builtin`.** One with both, or with neither, is not an entry this build can read. It is kept as text and named as data this build cannot read, as any malformed entry is ([in the patch file](module-data.md#in-the-patch-file)), and the slot plays Basic.
- **A name that this build does not know** keeps its text in the same way, plays Basic, and says so (Words, above).
- **`frame_length` is written** with the file, and left out when it is 2,048. One cycle is written as the file's length: `Buffer(file: "Song.audio/a-6-table.1.flac", frame_length: Some(600))`.
- **A stated length** is 256, 512, 1,024, 2,048, or 4,096, or the file's whole length when that is 2 to 65,536 samples. Any other length, or one longer than the file, makes it a file that [cannot be read](module-data.md#the-look): the slot plays Basic, with the warning above.

### Data and types

- **`BufferSpec` has an option, `wavetable`.** A slot with it holds a wavetable: a frame length for each file, levels, and the built-in tables. A slot in frames without it keeps the rules of [module data](module-data.md#data-slots). The slot's own `frame_length` is the default length for a new file.
- **The frame length is a field of the audio,** on `Buffer`. In a wavetable slot, `Buffer::misfit` and `Buffer::plays_at` use it, and the slot's only for audio that states none. A slot in frames without the option keeps its own. A change of frame length makes another value, which shares the audio.
- **In a wavetable slot, `misfit` refuses only** empty audio, more than 1 channel, more than 1,048,576 samples, a frame length that is not a [stated length](#in-the-patch-file) it reads, and fewer samples than one frame. It does not ask for whole frames, as only the build of the levels cuts to whole frames. A slot in frames without the option keeps the check for whole frames. A wavetable slot holds 1,048,576 samples whatever its frame length. *Why the frame length:* `misfit` is the one check that every way into a slot passes: a load, a paste, an undo, and `Controller::set_data`.
- **The levels sit in their own `Arc`.** They are paired with the table only in the value that goes to the engine, so they travel to the audio thread, and come back to be freed, with the table they belong to. Places that share a build share the levels' `Arc`.
- **The graph, the history, the last copy, and the clipboard hold the table alone:** the original, or the name of a built-in table. *Why:* levels held there would take about 11 times the memory that [undo](module-data.md#undo) counts. An undo or a paste builds the levels again, with the old table playing meanwhile (rule 14), and counts them as audio coming in (rule 28).
- **A chosen built-in table is a slot value of its own,** `SlotData::Builtin`, which holds the table (`Builtin`, with its ID, from `kudelma_dsp::wavetable::builtin`). In a slot with no built-in default, Basic is the default, so it is not written. `PatchData::from_slot` writes it as `Buffer(builtin: ...)`, and Basic, the default, not at all. `SlotData::check` and `SlotData::fitted` refuse it on a slot without the `wavetable` option.
- **The engine's value is `SlotData::Wavetable`:** a `Wavetable`, which pairs the table with its `Levels`. Only `Controller` makes it, and `SlotData::check` refuses it, so it never enters the graph. A module reads it with `PortIo::wavetable`, which gives the reader's `TableView`.
- **`Controller` keeps the levels each place plays,** with the `TableKey` they were built from: the audio and its frame length, or a built-in table. Two places whose keys are equal share one build: the same audio, whatever its slice points, in frames of the same length. `Controller::levels_to_build` names each key that some place holds and does not play yet, once, so a build whose levels never reached a place is asked for again. A host builds one with `TableKey::build`, off the audio thread, and hands it to `Controller::set_levels`, which swaps it into every place that holds that key now. `Controller::build_levels_now` does both at once, for a host that does not run in real time (rule 15). A new engine copies the levels of the old one (rule 16).
- **The built-in tables' levels are built once for the process,** in a cache that `TableKey::build` fills. `builtin_levels` only reads it.
- **`DataDefault` has a variant for a built-in table.** The registry refuses it on a slot that has no `wavetable` option.
- **The registry checks the `wavetable` option:** the slot is mono, and its `frame_length` is set, to a power of two from 256 to 4,096.
- **The written buffer's `file` is optional,** with `builtin` beside it.

## Rules

### Reading

1. **The phase comes from `phase`,** with the own phase as its default (ADR-0042, the [oscillators](oscillators.md#rules)' rules 1 to 8). The LFO reads its used phase. A phase outside 0 to 1 wraps with `fract`. A phase that is not a number reads as 0, and the last phase becomes 0, so the next good phase makes one large step, which reads a higher level for that sample. *Why:* phase drives everything, and one reader serves both.
2. **Within a frame, the reader is a 4-point cubic** with Catmull-Rom weights, as `DelayLine` uses. Between two frames it is a straight crossfade by position.
   - The position is held to 0 to 1, and the frame index is `position × (frames - 1)`. Its whole part and the next frame are mixed by its fraction. At the last frame, the next frame is the last one again.
   - *Why cubic:* a straight line between samples leaves images of the upper harmonics that fold back, 10 to 50 dB louder than the cubic's in our measurements.
   - *Why a crossfade:* it is the convention. It is no spectral morph: two frames whose harmonics are out of phase cancel half-way between, so a table should hold frames that line up.
3. **Position moved at audio rate is not band-limited.** Fast changes of position make new tones, as any fast modulation does, and those can fold. *Why:* a band limit for them would cost one reader for each new tone.

### Levels

4. **Each frame is brought to 2,048 samples through its spectrum,** when the levels are built. Its DFT is cut, or padded with zeros, to harmonics 0 to 1,023. When the frame's length is even, its Nyquist bin is set to 0 first, as Smith requires for zero padding.
   - *Why:* a frame is one period of a periodic wave, and its harmonics are that wave exactly. Resizing them changes no harmonic that both lengths hold. *Why not resample:* a frame has no sample rate, only a cycle.
   - *What is lost:* the harmonic at the frame's own Nyquist bin, whose phase a frame of that length cannot tell, so a frame of 2 samples keeps only its mean. A frame longer than 2,048 also loses every harmonic above 1,023, which only a pitch below about 23 Hz could play.
5. **Levels** are copies of each frame with fewer harmonics. Level k keeps every harmonic up to its top, and nothing above it:

   | Level | 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 18 |
   |---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
   | Top harmonic | 1,024 | 724 | 512 | 362 | 256 | 181 | 128 | 90 | 64 | 45 | 32 | 22 | 16 | 11 | 8 | 5 | 4 | 2 | 1 |
   | Samples | 2,048 | 2,048 | 2,048 | 2,048 | 4,096 | 4,096 | 2,048 | 2,048 | 1,024 | 1,024 | 512 | 512 | 256 | 256 | 128 | 128 | 128 | 128 | 128 |

   - The tops are half an octave apart, rounded down, as far as 8. Above that they are as far apart as whole numbers allow, and level 18 is a sine.
   - Each level has 16 samples for each cycle of its top harmonic, as a power of two from 128 to 4,096, and at most 2,048 for a top above 256. *Why:* the cubic's images, not the band limit, set how much a level aliases ([research snapshot](../research/2026-12-wavetable-aliasing.md)).
6. **Level 0 is the frame as stored,** when the frame has 2,048 samples, and shares its memory. For any other length it is the resized frame of rule 4.
7. **Every level keeps the frame's mean** (harmonic 0). *Why:* the table plays as stored, DC included, and a mean that changed between levels would step as they blend.
8. **The cut is brick-wall:** each harmonic up to the top is kept whole, and each above it is removed. *Why:* it is the convention, and the blend of rule 10 already tapers the top. A jump in a frame then overshoots by about 9% of the jump in every level above 0, as any series cut at a top harmonic does: a ramp from -1 to 1 peaks near ±1.18.
9. **The FFT is our own,** in `kudelma-dsp`, as hard rule 6 requires of that crate: radix 2, with a fixed order of operations and no dispatch on CPU features.
   - A frame whose length is not a power of two (One cycle) has its DFT computed directly, for harmonics 0 to 1,023 only: about 1,024 × N multiply-adds for a frame of N samples. Its twiddles are read at `h × n mod N`.
   - *Why:* levels must be the same bit for bit within one build on one target ([ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md)), and the reduced index keeps the twiddles exact up to N = 65,536.

### The level pick

10. **The level comes from the phase step.** The step is the shortest wrapped distance between this sample's phase and the last one, `min(dt, 1 - dt)` with `dt = fract(phase - last)`, as the band-limited shapes use ([oscillators](oscillators.md), rule 7).
    - The reader finds the first level `a` whose top `h(a)` keeps `h(a) × step ≤ 1/2`, so its top harmonic stays below half the sample rate.
    - It mixes level `a` with level `a + 1`, by a weight `t` that moves in a straight line with the logarithm of the step: 0 where level `a - 1` stops being free of aliasing, and 1 where level `a` stops. For level 0, the start is a step `h(1) / h(0)` times lower than where level 0 stops.
    - **The blend is strict:** both levels it mixes are free of aliasing. *Why:* a blend where the lower level may fold a little measured -17 to -23 dB of aliasing.
    - *Why from the step:* a cable and the own phase at the same speed then play the same, and a phase that runs backwards is band-limited too.
11. **Guards.** A step of 0, or one that is not a number, plays level 0. From a step of 1/4, where level 17 stops, level 18 plays alone. After `reset`, the last phase is the first phase read, so the first sample's step is 0. *Why:* a still phase reads the table exactly, and the step is never more than 1/2, where level 18 still holds.
12. **A jump in the phase** gives one sample with a large step, which reads a high level. Hard sync and a phase cable that jumps are not band-limited. *Why:* the step is all the reader knows. A band limit for jumps belongs to sync ([#547](https://github.com/brylie/LoomDSP/issues/547)).

### Building and swapping

13. **Levels are built when a table loads or changes,** never in `process`. They are built off the UI thread, one table at a time, and can be stopped, as the conversion of audio is ([module data](module-data.md#another-sample-rate)). Places that name the same file, with the same frame length, share one build and its memory. The count still counts the levels once for each place, as it counts all audio ([one count](module-data.md#one-count)).
14. **While a new table's levels are built, the old table plays,** or Basic when there was none. When the new table reaches the engine, the module holds its last output and ramps from it to the new table over 5 ms, sample by sample, as a cable change does ([live patching](live-patching.md), rule 9).
    - The module sees the change itself, from the identity of the table it is given. That state is cleared by `reset` and taken over by `copy_state_from`.
    - The first table after `reset` is taken with no ramp, as nothing fades before the engine has played its first block (live patching, rule 9).
    - The first sample of the ramp is the held value, as in a cable change, so a swap and a cable change sound the same.
    - A held value that is not finite is not ramped from: the new table plays at once, as a cable change does.
    - A swap during a ramp starts a new ramp from the output at that sample.
    - The module never keeps the old table past the swap, which hands it back at once.
    - It reads 16 samples for each sample of each output, during the ramp too. The LFO holds and ramps each of its four wave outputs on its own.
    - *Why:* a swap at any phase steps the wave and clicks. This departs from the rule that converted audio is [silent until converted](module-data.md#another-sample-rate), because a wavetable always has a table to play.
15. **A host that does not run in real time,** such as `kudelma render` and the tests that run the engine with `App::process`, builds every table's levels before the first block, built-in tables too. *Why:* a render must not depend on how fast the levels build (hard rule 3).
16. **The levels are the same at every engine rate.** A change of rate builds nothing again, and a table is never silent for a rate.

### Built-in tables

17. **A built-in table's levels are made from its harmonic sums,** each cut at the level's top, in `f64`, then rounded to `f32`. The sines come from one table of the level's length, read at `h × n mod length`. There is no FFT. *Why:* no rounding of a transform touches them, and the sum is the definition.
18. **Every built-in frame rises through its middle at phase 0.** The sine, the triangle, the ramp, and the Harmonics frames cross 0 going up there, and the square and the pulses jump up there.
    - *Why:* frames that morph then line up (rule 2). The LFO's own shapes are at their middle at phase 0 too, though its Ramp down falls there.
    - The ramp and the last Harmonics frame rise, as the Oscillator's Saw does. But they jump at the half cycle, half a cycle away from the Saw, which jumps at phase 0. The Saw follows the convention of an oscillator's ramp, and a table follows the LFO's.
19. **The samples of each frame's level 0 peak at 1:** its harmonic sum is scaled by one factor, the same for all its levels. A higher level, and the cubic between samples, can pass 1: the square's top level is a sine of 1.08.
    - *Why:* at slow rates an LFO reads these tables at level 0, so a target it drives stays near ±1.
    - The cost: frames differ in loudness. In RMS, Basic and Harmonics stay from 3.2 dB below a sine to 1.6 dB above it (the square). Pulse width falls from 1.6 dB above a sine to 12.7 dB below it at its narrowest pulse, as a narrow pulse holds little energy.
20. **The frames of Pulse width have their mean removed.** The Oscillator's Pulse keeps its DC; these frames do not. *Why:* a position sweep would move the DC with the width, and under audio-rate modulation of position that is a loud sub-bass.
21. **The formulas,** for a phase `p` from 0 to 1 and harmonics up to 1,023, before the scale of rule 19:

    | Frame | Sum |
    |---|---|
    | Sine | `sin 2πp` |
    | Triangle | `(8/π²) Σ odd h (-1)^((h-1)/2) sin(2πhp) / h²` |
    | Ramp | `(2/π) Σ h (-1)^(h+1) sin(2πhp) / h` |
    | Square | `(4/π) Σ odd h sin(2πhp) / h` |
    | Harmonics, frame j | `Σ h = 1 to j+1 (-1)^(h+1) sin(2πhp) / h` |
    | Pulse width, frame j | `w = 1/2 - j × (1/2 - 1/32) / 63`; `Σ h (2(1 - cos 2πhw) / (πh)) sin 2πhp + (2 sin(2πhw) / (πh)) cos 2πhp` |

22. **Basic is made when the app starts.** Harmonics and Pulse width are made the first time a slot plays them, off the audio thread and once for the app, so they count against memory once (rule 27). A host that does not run in real time makes them before the first block (rule 15). *Why:* an empty slot must play at once, and the other two take about 12.6 MB that most patches never use.

### Output

23. **A table plays as stored.** Nothing scales it, and no DC is removed. *Why:* the player hears what they loaded, and DC can mean something to the LFO. [Output safety](output-safety.md) blocks DC at the speaker, and cables are never clipped.
24. **The slowest pitches play level 0 alone,** below a step of 1/2,897 of a cycle (16.6 Hz at 48 kHz). The cubic then plays harmonic 1,023 of the frame 6.1 dB down, and harmonic 724 1.9 dB down. A frame whose end does not meet its start clicks once per cycle there. Every higher level is band-limited, so the click is gone from a step of 1/2,048. *Why accepted:* level 0 is what makes the read-back exact, and at those pitches a frame is mostly an LFO.
25. **Low notes alias more than high ones.** Below a step of 1/724 of a cycle (66 Hz at 48 kHz), levels 1 to 3 have only 2.8 to 5.7 samples per cycle of their top harmonic. A frame with full-band content then aliases at -14 to -18 dB near 20 to 26 Hz (about MIDI notes 15 to 20), and at up to -35 dB just below 66 Hz. A frame like a saw, whose harmonics fall as `1/h`, stays below -71.6 dB at every step. *Why accepted:* it is the cost of the memory budget ([ADR-0065](../adr/0065-wavetables-are-band-limited-by-levels-built-at-load.md)).

### Memory

26. **The levels count with the memory of the originals** ([one count](module-data.md#one-count)): for each frame, 11.06 frames of 2,048 samples at 4 bytes each, or 12.06 when the frame is not 2,048 long. A full table of 256 frames of 2,048 takes 23.2 MB of levels beside its 2.1 MB original. *Why with the originals:* the levels do not depend on the engine's rate. Counted there, audio past the limit is refused when it is added ([ADR-0064](../adr/0064-audio-in-a-patch-has-hard-limits.md)), and every patch within the limits still plays whole.
27. **A built-in table counts its levels once,** however many places play it, at 12.06 frames of 2,048 for each frame, as it has no stored original: about 0.4 MB for Basic, and 6.3 MB each for Harmonics and Pulse width. It counts no file and no place. Basic counts once a patch has any wavetable slot, also an LFO on shapes 0 to 4, as it is small and an empty slot plays it.
28. **Edits that grow the levels are counted before they change the patch,** and refused past the limit with the words above: a change of frame length, a Table choice, the first place of a patch that plays Harmonics or Pulse width, and the first wavetable slot of a patch, for Basic ([adding past a limit](module-data.md#adding-past-a-limit)). A paste, a duplicate, a library item, and Add member count the levels they build in the same way, by the rules for each way in: a table that some place plays already adds nothing. An undo and a redo never refuse a built-in table. *Why:* a table has no file that the step could leave out, and the patch held it before.

## Determinism

- A loaded frame of 2,048 samples read at level 0 is exact on every target: no arithmetic touches it.
- The other levels and the built-in tables use `sin` and `cos`. They are the same bit for bit within one build on one target. Across targets they can differ only through the last bit of those functions ([ADR-0035](../adr/0035-pure-dsp-algorithms-in-loom-dsp.md)).
- The reader picks its levels with one `ln` a sample. Like `sin` and `cos`, it is the same within one build on one target and can differ in the last bit across targets.
- The reader's state is the last phase, the smoothed position, the own phase, and the ramp of rule 14 for each output: its start value and how far it has run. Each moves one sample at a time, so the output is the same at every block size.

## Sources

The marks are those of the [DSP algorithms specification](dsp-algorithms.md#algorithms-and-sources).

| Part | Source | Mark | What was checked |
|---|---|---|---|
| Wavetables, background | D. C. Massie, "Wavetable Sampling Synthesis", in M. Kahrs and K. Brandenburg (eds.), *Applications of Digital Signal Processing to Audio and Acoustics*, Kluwer, 1998, chapter 8, pages 311 to 341 | Record | Publisher record, DOI 10.1007/0-306-47042-X_8. We found no open copy of the text. Background on wavetable sampling synthesis only |
| Wavetables, background | R. Bristow-Johnson, "Wavetable Synthesis 101, A Fundamental Perspective", AES 101st Convention, 1996, paper 4400 | Record | The AES library record. We could not open the text. Background only |
| The level pick, the strict blend, and the lengths | None | No citation | Levels per pitch range are a known method, and we found no text that states these rules and that we could open. The [research snapshot](../research/2026-12-wavetable-aliasing.md) measured them, and tests check the aliasing and the gain of the top harmonics |
| Resizing a frame through its spectrum | J. O. Smith, *Mathematics of the Discrete Fourier Transform (DFT)*, second edition, W3K Publishing, 2007, ISBN 978-0-9745607-4-8 | Read | The Zero Padding page, whose definition of zero padding requires the value at the Nyquist bin to be 0 for an even length, and the page "Periodic Interpolation (Spectral Zero Padding)", where zeros added to a spectrum interpolate a periodic signal in time. Tests resize band-limited frames of 256 to 4,096 samples and of 600, and check each level's harmonics, the Nyquist bin, and the mean |
| The FFT | J. W. Cooley and J. W. Tukey, "An Algorithm for the Machine Calculation of Complex Fourier Series", Mathematics of Computation 19(90), 1965, pages 297 to 301 | Record | Publisher record, DOI 10.1090/S0025-5718-1965-0178586-1. Tests compare it with a direct DFT |
| The cubic | E. Catmull and R. Rom, as `DelayLine` cites | Record | As there |
| The built-in formulas | None | First principles | The Fourier series of each shape. Tests compare each frame with its shape away from its edges |

## Acceptance criteria

A step is the part of a cycle that the phase moves in one sample. Aliasing is the loudest part of the output, from 0 to 20 kHz, that is not a harmonic of the pitch, relative to the fundamental. Each check of the sound runs at 44.1 and 48 kHz. "At every step" is checked as the [research snapshot](../research/2026-12-wavetable-aliasing.md) measured it: at five weights in each level pair, 0.01, 0.25, 0.5, 0.75, and 0.99, each moved to the nearest odd number of cycles in a render of 65,536 samples, so no alias lands on a harmonic.

### Sound

- [x] **A saw frame** (harmonics 1 to 1,023 at `1/h`) aliases below -75 dB at every step from 1/1,600 to 1/4, and below -68 dB at every step up to 1/4. Above 1/4, level 18 plays alone, a sine.
- [x] **A flat frame** (harmonics 1 to 1,023 all equal) aliases below -60 dB at every step from 1/720 to 1/4.
- [x] **The top band:** from a step of 1/1,400, every harmonic up to 0.26 of the sample rate plays within 1.5 dB of its level in the frame. A dense sweep of the step checks it.
- [x] **A pitch sweep** has no jump: at every change of level pair, the weight reaches 1 on the last level of one pair exactly where the next pair starts at 0, so both sides play the same mix. A test checks the weight on both sides of each change.
- [x] **Read back bit for bit:** a frame of 2,048, at position 0 and at position 1, gives exactly the stored samples: with a held phase on each sample `n/2048`, and with a step of 1/4,096 on every second output, the ones whose phase lands on a sample.
- [x] **Block sizes 1, 77, and 512** give the same output, bit for bit, for the oscillator with its own phase, with a phase cable, with `phase_mod` at audio rate, with a step of `position` (`kudelma-test` harness), and with `position` modulated at audio rate and during a table's ramp (`tests/wavetable_data.rs`, in an engine).
- [x] **Block sizes** likewise for the LFO's Wavetable shape, with the shape changed across its edge both ways while it plays. On `core.mod.lfo`: `lfo::wavetable_tests::block_sizes_give_the_same_output`.
- [x] **No allocation** in `process`, also while a table is swapped in and ramped (`tests/no_alloc.rs`: the oscillator in the shared walk, and on eight voices through three swaps and their ramps).
- [x] **The own phase:** the Wavetable oscillator moves with no cable (`tests/own_phase.rs`), and with a slot left empty it plays Basic's sine.
- [x] **`param_glide`:** the first assignment on `position` does not step (`tests/param_glide.rs`).
- [x] **The guards:** a step of 0, and a phase that is not a number, play level 0; a phase of 1.25 reads as 0.25; a step of 0.3 plays level 18 alone; the first sample after `reset` reads level 0; a position of 1 reads the last frame alone.

### Levels and tables

- [x] **Levels:** each level of a random frame holds exactly its harmonics: those above its top are more than 140 dB below the frame's RMS, those below it are within 1e-6 of the frame's, and its mean equals the frame's.
- [x] **Resizing:** a band-limited frame of 256, 512, 1,024, and 4,096 samples, and one of 600, brought to 2,048, holds the same harmonics within 1e-6. A frame of 256 with energy at harmonic 128, its Nyquist bin, has none there once resized (more than 140 dB below its RMS). A frame of 2 samples, `[1, -1]`, becomes silence, and `[1, 0]` its mean, 0.5.
- [x] **The FFT** equals a direct DFT within 1e-9 in `f64`, for every power of two from 2 to 65,536, and gives the same bits on two runs. The direct DFT of a band-limited wave sampled at 65,535 points matches the FFT of the same wave sampled at 65,536 within 1e-6 for harmonics 0 to 1,023.
- [x] **The built-in tables:** every frame has nothing at harmonic 1,024, the samples of its level 0 peak at 1 within 1e-6, and it rises through its middle at phase 0. More than 64 samples from its jumps and corners, each frame of Basic and of Pulse width is within 4e-3 of its shape, once scaled. The last frame of Harmonics rises, as Basic's ramp does. The mean of every Pulse width frame is below 1e-8: its sum has no mean, and what is left is the rounding of its samples to `f32`.
- [ ] **A swap:** the output starts from the held last output and reaches the new table's output after 5 ms. Each sample mixes the held value and the new table by a weight that grows by the same amount each sample, from 0 to 1. A swap from a table of constant 1 to one of constant -1 moves in a straight line, in steps of 2 divided by the samples in 5 ms, starting at the held value. A held value that is not finite is not ramped from. While its levels are built, the old table plays. `reset` clears the ramp, and `copy_state_from` takes it over. The first table after `reset` plays at once, with no ramp. A swap during a ramp starts a new ramp from the output at that sample.
- [ ] **A render** with a loaded table, and one with Harmonics, gives the same bits however long the build takes (`kudelma render`, twice, with the build slowed in one run).

### Frame length and memory

- [ ] **The original is kept whole:** a file of 3,000 samples loads as One cycle. Choosing 256 then gives 11 frames, and One cycle again gives the whole 3,000 samples. A file of 256 × 4,096 samples loads as 256 frames of 2,048, which play its first half, and choosing 4,096 gives 256 frames of 4,096. Both save and reopen with every sample.
- [x] **The defaults and the list:** a file of 1,500 samples loads as One cycle, and its list offers One cycle, 256, 512, and 1,024. A file of 1,024 samples offers One cycle, 256, and 512, not 1,024. A file of 64 × 1,024 samples loads as 32 frames of 2,048. Choosing 1,024 gives 64 frames, as one undo step, and the patch writes `frame_length: Some(1024)`.
- [ ] **Stated lengths:** for a file of 3,000 samples, 300 and 8,192 cannot be read, and neither can 4,096, which is longer than the file. 3,000 is read as One cycle. A file that cannot be read plays Basic, with the warning.
- [ ] **Memory:** a table of 256 frames of 2,048 counts 2.1 MB for its original and 23.2 MB for its levels. One of 256 frames of 1,024 counts 1.05 MB and 25.3 MB. Harmonics counts 6.3 MB once, for two places.
- [x] **Refusals:** past the memory limit, a load, a change of frame length, a Table choice, and a paste of a module that plays Harmonics are refused with the words above, and change nothing. The first wavetable slot of a patch is refused for Basic.
- [x] **Refusals on the LFO:** a patch with one LFO on shape 0 counts Basic, 0.4 MB. On `core.mod.lfo`: `a_hidden_table_still_counts`.

### Patch file and inspector

- [x] **The patch file:** Basic is not written; Harmonics writes `Buffer(builtin: "harmonics")`; an unknown name keeps its text, plays Basic, and says so on the row and in the status bar; an entry with both `file` and `builtin`, or neither, is kept as text and plays Basic.
- [x] **The registry** refuses a built-in default on a slot that has no `wavetable` option, and a `wavetable` option on a stereo slot, on a slot with no `frame_length`, and with a `frame_length` of 300 or of 8,192.
- [x] **`misfit` in a wavetable slot** takes a file of 3,000 samples at 256, and refuses empty audio, stereo audio, 1,048,577 samples, 200 samples at 256, and a frame length of 300 or 8,192. It takes 3,000 samples in frames of 3,000, One cycle. A slot in frames without the option still refuses 3,000 samples at 256.
- [ ] **Undo memory:** after Table choices that replace ten full tables loaded from files, the history holds their originals and no levels, and stays within its 256 MB. Undo builds the levels again, with the old table playing meanwhile.
- [ ] **The row's words** are as in the table above, for each state, and each is the slot node's value for a screen reader.
- [x] **The Table list** keeps its order, and has `From file` only while a file is loaded. Choosing Harmonics over a file, then undo, brings the file back.
- [x] **The words:** a load names the chosen length and the samples not played, and a file of 2,048 samples says `One cycle: 1 frame of 2,048`; a build of 250 ms or less says nothing; a longer build says its two messages; a build that a second change of frame length replaces says nothing, and only the second says `Built "Table"`; each failure is a warning.
- [x] **The LFO:** shape 5 shows Position, the Table row, and a readout of the table in the Wave preview's place, and the other shapes show the preview and hide the rest. The tile keeps its size on every shape (`the_tile_keeps_its_size_on_every_shape`), and the readout names the table and its frames (`the_readout_names_the_table_and_its_frames`). Each wave output reads its quarter cycle ahead. Synced to the bar phase, it follows the transport. On `core.mod.lfo`: `lfo::wavetable_tests`, `audio_data::tests::lfo`, and `the_lfo_is_block_size_invariant_with_its_shape_modulated`.
- [ ] **The LFO's frames view:** shape 5 shows the frames view where the Wave preview was. Waits for #288.

### Accessibility

Each is tested through `ui.a11y_tree()` and `ui.a11y_action`, except the contrast, which the floors test checks.

- [x] The Table list is a combo box named `Table`, whose value is `Basic` in an empty slot and `From file` with a file loaded. The Frame length list is a combo box named `Frame length`, whose value is `2,048 samples` for a table of 32 frames of 2,048 and `One cycle` for a file of 600 samples. Each works by keyboard alone.
- [ ] The frames view reads `Table, 64 frames of 2,048, position 0.37, frame 24 of 64` from the base position, and a moving read position changes nothing that is announced. Waits for [#288](https://github.com/brylie/LoomDSP/issues/288).
- [ ] The Position knob and the marker are one parameter node. Waits for #288.
- [ ] With reduced motion on, the position line steps every 250 ms. Waits for #288.
- [x] A build or a failure is announced as the Words table says; a change of the row's words is not.
- [x] After a Table choice, focus is on the Table list, and after an undo that takes the focused Frame length list away, too. After the LFO's shape changes away from Wavetable while its Table list has focus, focus is on the Shape list (`the_focus_moves_to_the_shape_list`). A Position knob that hides on the panel hands its focus to the nearest control, as any control a mode hides does ([panels](panels.md)).
- [ ] The position line is a style token, and meets 3:1 against the strip in the floors test. Waits for #288.

## Out of scope

- **A drawn curve as a wave shape,** the other choice of trait TR-01. It reads curve data, not a table. On an LFO it is met by the LFO's `phase` output into a Curve reader (MT-MOD-02). On the Oscillator it is out of scope here: a curve played at audio rate aliases, so it needs a path that turns a curve into a band-limited table, and the curve editor ([#281](https://github.com/brylie/LoomDSP/issues/281)) to draw it.
- **Spectral morphing** between frames, and frames made from a spectrum the player draws.
- **Reading a frame length from a file's marker.** The one marker in common use has no published specification, so it is not read (ADR-0018).
- **Stereo tables,** and a table that a module writes while it plays.
- **A band limit for hard sync,** which is [#547](https://github.com/brylie/LoomDSP/issues/547).
- **Interpolation of higher order** than cubic, and a Quality choice (trait TR-06) for the reader.
- **Normalising a loaded table.** Rule 23 plays it as stored.

## Open points

None.
