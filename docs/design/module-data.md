# Module Data Specification

How modules keep data beyond parameters (curves, patterns, notes, and audio), how it is saved with a patch, how it reaches the audio thread, and how undo treats it.

- **Kind:** living specification.
- **Status:** Agreed. Audio that is loaded from a file, curves, patterns, chords, and notes are built: their slots, the patch file, undo, the clipboard, and recovery. Patterns are used by shipped modules (Scale, Quantiser, and Chord). No shipped module takes an audio file yet. The Wavetable oscillator and the LFO ship with wavetable slots of [built-in tables only](#built-in-tables-only). The Buffer Reader ([#836](https://github.com/brylie/LoomDSP/issues/836), [spec](buffer-reader.md)) is built as a test module, until each audio file states its rights. How audio files are written, and their sizes, hold for the test modules only. The [limits](#limits), the [count](#one-count), the [look](#the-look), the refusals when a patch opens and when [audio is added](#adding-past-a-limit), and [Escape](#escape) are built. Every line that says "not built yet" is Agreed and not built yet. Recording is not built: it comes with the first module that records ([#311](https://github.com/brylie/LoomDSP/issues/311)). The choices marked "Settled" were made with the maintainer on 2026-11-01, 2026-12-03, and 2026-12-04.
- **Decision behind it:** [ADR-0032](../adr/0032-module-data-in-typed-slots.md) (typed slots, sidecar audio, swap and return). [ADR-0060](../adr/0060-loaded-audio-keeps-its-original.md) (what a loaded buffer keeps and reserves, and the resampler). [ADR-0063](../adr/0063-audio-in-a-patch-is-flac.md) (FLAC, and the scale). [ADR-0064](../adr/0064-audio-in-a-patch-has-hard-limits.md) (hard limits, with no question). [ADR-0070](../adr/0070-a-module-can-widen-by-its-audio.md) (a slot that widens its module). [ADR-0024](../adr/0024-widgets-follow-the-kind-of-value.md) for the data kinds and their editors. Notes and the Chords lane were settled with the maintainer on 2026-11-06 and 2026-12-03 and extend ADR-0024's three kinds.
- **Use case and requirements:** FR-LIB-19, FR-FILE-11 (sizes), FR-LIB-02 (wavetable reader), FR-ENCAP-08. Settles OQ-17.
- **Builds on:** [Panel widgets: data kinds](panel-widgets.md#data-kinds) (what each kind holds and its limits), [Undo](undo.md), [Open, Save, and Save As](files.md), [Autosave](autosave.md), [Copy, paste, and duplicate](clipboard.md), [Stereo cables](stereo.md), [Pure DSP algorithms](dsp-algorithms.md) (the resampler), [Audio codecs](audio-codecs.md) (FLAC and WAV).
- **Background:** [Audio in a patch](../learn/audio-in-patches.md), [Notes and chords in a patch](../learn/notes-and-chords.md).
- **Prior art:** DAWs keep audio in a project folder next to the project file. Named only to explain the convention.
- **Issues:** [#50](https://github.com/brylie/LoomDSP/issues/50). Users of the data: [#281](https://github.com/brylie/LoomDSP/issues/281) (curve), [#287](https://github.com/brylie/LoomDSP/issues/287) (pattern), [#288](https://github.com/brylie/LoomDSP/issues/288) (buffer and waveform). The [polyphony](polyphony.md) specification ([#665](https://github.com/brylie/LoomDSP/issues/665)) asked for [chords](#chords) and [notes](#notes).
- **Code:** in `kudelma-core`, `descriptor/data.rs` (slots), `data.rs` and the files in `data/` (what a slot holds), `controller/data.rs`, and the swap in `engine.rs`; `resample.rs` in `kudelma-dsp`; `data.rs`, `data/name.rs`, `data/inline/`, and `data/fit.rs` in `kudelma-patch` (the patch file, the names, what is written inline, and what is cut and told); `audio_file.rs` and `audio_folder.rs` in `kudelma-host-desktop` (reading and writing files); `audio_data.rs`, `saving.rs`, `whole_audio.rs`, `undo/audio.rs`, and `clipboard/audio.rs` in `kudelma-app`. The modules `test.data` (buffers) and `test.sequence` (the other kinds) read slots for the tests.

## Goal

> I draw an LFO shape, program a 16-step pattern, and load a wavetable. I save, close, and reopen: all three are back. I undo my last step edit and only that step changes. I record a loop into a buffer during a set, save, and the loop is there next time.

## Data slots

A module declares data slots in its descriptor, next to its parameters, as `DataSlotSpec`s (`descriptor/data.rs`). It finds a slot's index by its name with `ModuleDescriptor::data_index`, at compile time, as it does for ports and parameters. A slot that a mode does not use declares `shown_when`, as a parameter does (ADR-0030): its row is hidden in the inspector, and `ModuleDescriptor::is_slot_shown` says whether it shows. A hidden slot keeps what it holds, and its audio still counts. `SlotData::fitted` cuts a value to what its slot holds, and says what it cut.

| Field | Meaning |
|---|---|
| `name` | Stable ID within the module, like a parameter name. |
| `label`, `description` | Text, as for ports and parameters (ADR-0016). |
| `kind` | Curve, pattern, buffer, notes, tuning, or [lanes](#lanes), with the options of [Panel widgets: data kinds](panel-widgets.md#data-kinds): wrap, symmetry, pinned ends, and markers (each an ID, a label, and a flag shape) for a curve; for a pattern, what each lane holds (gates, values, both, or chords), the number of steps, and whether steps have attributes; channels, maximum length in seconds, frame length, the `wavetable` option, whether the slot widens its module ([ADR-0070](../adr/0070-a-module-can-widen-by-its-audio.md)), and whether it has a Keep with patch switch, for a buffer. The last two are not built yet ([#836](https://github.com/brylie/LoomDSP/issues/836)). In a [wavetable](wavetables.md#data-and-types) slot, the frame length is the default for a new file. |
| `saved` | Whether the slot is written with the patch. **Settled:** each slot decides. A loaded or drawn slot is normally saved; a scratch buffer can be declared never saved. This is fixed for the slot; Keep with patch is the player's choice for one place ([in the patch file](#in-the-patch-file), not built yet). |
| `default` | What the slot holds in a new module: the kind's own empty value, a curve, for a pattern the steps that are on or the values in each lane, or, for a wavetable slot, a built-in table ([wavetables](wavetables.md#the-table)). The registry refuses a built-in table on any other slot. *Why:* a scale starts with every pitch class in ([#309](https://github.com/brylie/LoomDSP/issues/309)). |

- A module declares at most 8 slots.
- The registry refuses two slots with one name, a name that is not a plain ID (lowercase ASCII letters, digits, and `_`), and limits that make no sense: a buffer with no length or more than 2 channels, a pattern with more than 8 lanes or 64 steps, a curve with more than 8 markers, two of one ID, or a marker with no label, or [ends pinned](panel-widgets.md#pinned-ends) where they cannot be, or a default that does not fit the slot. A curve slot that wraps needs a default that ends where it starts, so it cannot take the straight curve. Port and parameter names are not checked by this rule.
- A widget bound to a slot of another kind is refused too (ADR-0024). Each widget brings that check: the curve editor ([#281](https://github.com/brylie/LoomDSP/issues/281)), the step grid ([#287](https://github.com/brylie/LoomDSP/issues/287)), and the waveform ([#288](https://github.com/brylie/LoomDSP/issues/288)).
- Unless the module declares another default, such as a curve, steps, or notes of its own, a new slot holds a straight curve from (0, 0) to (1, 1), an empty pattern, a silent buffer, no notes, or no lanes.
- A buffer slot can have a **Keep with patch** switch, on for a new module. The Buffer Reader's audio slot is the first ([Buffer Reader](buffer-reader.md), rule 17). What it writes is in [in the patch file](#in-the-patch-file). Not built yet ([#836](https://github.com/brylie/LoomDSP/issues/836)).
- The module gets its own data from the engine with `PortIo::buffer`, `PortIo::curve`, `PortIo::pattern`, `PortIo::notes`, and `PortIo::lanes` (not built yet: M3.5), beside its ports. A slot at its default reads as that default. It is lent for one call, and never changes during it. Nothing in the descriptor names another module, so storage belongs to one module. *Why:* sharing between modules needs rules for who owns and who writes. A reader owns its audio; a Buffer module that readers name comes with recording ([ADR-0069](../adr/0069-a-buffer-reader-owns-its-audio.md)).

## In the patch file

Curves, patterns, notes, lanes, and imported tunings are written inline, under the module. The module IDs below are examples:

```ron
PatchModule(id: 4, kind: "core.seq.lanes@1", data: {
    "pattern": Pattern(lanes: [
        Steps(on: [0, 4, 8, 12], values: [0.0, 0.25], chance: {6: 0.5}, repeat: {12: 2}, accent: [0, 8]),
        Steps(values: [0.0, 0.25, 0.5, 0.25]),
    ]),
}),
PatchModule(id: 5, kind: "core.mod.curve@1", data: {
    "curve": Curve(points: [(0.0, 0.0, 0.0), (0.5, 1.0, -0.3), (1.0, 0.0, 0.0)]),
}),
PatchModule(id: 6, kind: "core.osc.wavetable@1", data: {
    "table": Buffer(file: "Song.audio/a-6-table.1.flac", frame_length: Some(1024)),
}),
PatchModule(id: 7, kind: "core.seq.chords@1", data: {
    "chords": Pattern(lanes: [
        Chords(chords: {0: Chord(root: Name("C"), shape: "major"), 7: Chord(root: Degree(5), shape: "scale7", inversion: 1)}),
    ]),
}),
PatchModule(id: 8, kind: "core.seq.note-cycle@1", data: {
    "clip": Notes(notes: [
        Note(pitch: 0.0, start: 0.0, length: 1.0, velocity: 0.8),
        Note(pitch: 0.04, start: 0.5, length: 2.0, velocity: 0.6, chance: 0.5),
    ]),
}),
PatchModule(id: 9, kind: "core.mod.automation@1", data: {
    "lanes": Lanes(lanes: {
        0: Lane(label: "Filter sweep", points: [(0.0, 0.2, 0.0), (256.0, 0.9, 0.4), (512.0, 0.2, 0.0)]),
        2: Lane(points: [(128.0, 0.0, 0.0), (192.0, 0.6, 0.0)]),
    }),
}),
```

- Step attributes are written only where they differ from their defaults (chance 1, repeat 1, no accent). Lists that are empty, and lanes and values past the last one that is not at its default, are left out.
- A slot that still has its default is not written. *Why:* patches stay short, and the example patches do not change when a module gains a slot.
- What a slot with `saved: false` holds is never written, and neither is audio that has no file yet.
- `frame_length` and `slices` are left out at their defaults. `slices` are frame numbers in the file.
- **In a wavetable slot, `frame_length` belongs to the file.** The player chooses it when the file is loaded, and loading reads it. The slot's own frame length is only the default for a new file ([wavetables](wavetables.md#frame-length)). It is left out only when it is 2,048, so a file shorter than that always states its length, and the rule that a file shorter than one frame [cannot be read](#the-look) holds. *Why:* a file holds no mark of its frame length that we can read.
- **A buffer entry has exactly one of `file`, `builtin`, or `kept: false`.** Any other entry is malformed, and is kept as data this build cannot read. An explicit `kept: true`, and `channels` on a slot that does not widen, are ignored, and a save leaves them out. `kept`, `name`, and `channels` are not built yet ([#836](https://github.com/brylie/LoomDSP/issues/836)): today an entry needs `file` or `builtin`.
- **`name`** is the name of the file the audio was loaded from, such as `"drum loop.wav"`, so the inspector and a screen reader can say it after the patch opens again. It is text to show only: cleaned and cut as [a name in a message](#names), and never opened, checked, or read as a path. It is written for a slot with a Keep with patch switch, and left out when not known. Not built yet ([#836](https://github.com/brylie/LoomDSP/issues/836)).
- **`channels: 2`** is written for a slot that widens its module when it holds stereo, and left out for mono. It is the module's width, read when the patch compiles, so it holds while the audio is missing, loading, not kept, or cannot be read ([ADR-0070](../adr/0070-a-module-can-widen-by-its-audio.md)). It changes only when the player loads or clears the slot. Not built yet ([#836](https://github.com/brylie/LoomDSP/issues/836)).
- **Keep with patch** belongs to one place, in a slot that declares the switch. `saved` says whether a slot is ever written; Keep says, for a saved slot, whether its audio is. Off, the slot is written as `Buffer(kept: false, name: "snare.wav")`, with `channels` as above, and with no audio, title, author, or licence. An empty slot with Keep off is written `Buffer(kept: false)`, so the switch stays off. Audio that is not kept is never written anywhere: not by a save, a [recovery copy](autosave.md#audio-in-the-recovery-copy), or a save to the library. Duplicate, Copy and Paste, and the undo history carry it in memory within the session, and the copy keeps the switch off. A new load does not change the switch. When the patch opens again, the slot is empty and keeps its name and width. Not built yet ([#836](https://github.com/brylie/LoomDSP/issues/836)).
- **A wavetable slot can hold a built-in table** by its name, with no file: `"table": Buffer(builtin: "harmonics")` ([wavetables](wavetables.md#in-the-patch-file)). Such an entry holds its name alone: one that also has `frame_length`, `slices`, or a `scale` is malformed, as these belong to a file.
- A part that a slot holds and does not play has the same `data` map ([sub-patches](sub-patches.md#slots)).
- **Data this build does not know** (a later kind, an unknown slot, or an unknown module) is kept as the patch's own text and written back exactly as it was, comments too, up to 256 KB per slot. All such data in one patch file has room for 4 MB of text. The shortest entries go first. What is past that is dropped, and a message says that saving the patch loses it. The patch still opens. *Why:* opening a patch in an older build and saving it must not lose work. *Why a limit:* every save and every autosave writes all of it.
- **Data that this build knows has no such limit:** curves, patterns, notes, lanes, and audio names are never dropped because there are too many. This holds in an unknown module and an unknown slot too: it does not count towards the 4 MB. *Why:* the app must not save what it drops at the next open. The limit of 64 MB for a whole patch file is the only one, and a save that would pass it is [refused](files.md#when-something-fails).
- **Adding past 4 MB is refused.** A paste, a duplicate, a library item, a library part in a slot, or a new member that would take the patch past it changes nothing, and the status bar says why: `Cannot paste: the patch would hold more than 4 MB of data that this version does not know`. A save and an autosave never refuse for this limit. *Why:* the app must not save what it drops at the next open.
  - **Two exceptions** can pass it: unlinking a tile that other tiles share, and a library item that grew. The next open then drops the longest entries, which are data from a newer version, with the message above.
  - A patch within a few hundred bytes of 4 MB can be saved slightly past it: a longer name of an audio file in text this build does not know, on Save As, adds bytes.
- **A new file name** in such text changes only the name. Text where the name is not exactly once, or that would be longer than 256 KB, keeps the old name when this build does not know it. A buffer this build does know gets its new name all the same, and loses its comments.
- **Audio for a slot that this build never saves** is kept in the same way. The slot starts empty, the patch keeps the name of the file, and the file stays. Audio that a module puts in the slot plays, but does not replace the name, so it is gone after an undo or a change inside its sub-patch. *Why:* that audio is lost with the session anyway, and the file is not.
- **Data nested too deep** refuses the whole file, as anything else that deep in a patch does. *Why:* the reader of the patch format goes 128 levels deep, counted from the start of the file.
- A value that does not fit the slot (too many points, a step past the end) is **cut to fit** when loading, and a message says what was left out, limited, or changed. The next save writes what was kept. The sections below say what is kept of each kind. What is not a number becomes 0, then moves into its range. Infinity becomes the nearest limit. *Why:* a patch must always open.
- **The messages** name the module, as its tile does, and the slot's label: `Drums "Pattern": 3 steps were left out`, and for a sub-patch `Drums "Pattern" in sub-patch "Voice": 3 steps were left out`. `Left out` is said only of what is gone. A step that lost only its value or an attribute was `changed`. A curve of fewer than 2 points says `the curve had fewer than 2 points, so the default is used`. A tuning cannot be cut to fit, so one that does not read says `the imported tuning could not be read, so 12 equal plays` ([Tunings](#tunings)). One message names three slots at most, those that lost something first, and how many more there are: `; and 9 more`. When no other file has what was cut, it ends with `Saving the patch loses what did not fit.`
- **Every way in is cut and told:** opening a patch, a paste, a library item, a library part that goes into a slot, and a linked item that is refreshed. A linked item is compared as it was cut, so it is not refreshed again at each open.
- **Data that the slot cannot show** is kept as text, and one message says so when the patch opens, or when a paste, a library item, or a library part brings it in: `Drums "Pattern": this version cannot show it, and drawing here replaces it`. For a slot that holds audio it says `this version cannot read it, and loading audio here replaces it`. The text stays until the player draws there or loads audio. *Why:* otherwise the slot looks empty, and the first stroke would lose the data without a word.
- A module this build does not have keeps the text of its data as it is, uncut. So does a slot that has no place for its data. **One exception:** in such a module or slot, a curve, a pattern, or notes whose text is longer than 256 KB are cut to the limits of their kind, with the message.
- **Memory:** a patch keeps data as its text until a slot holds it. It holds the values of patterns up to 64 MB, and past that the text of each, which is read again when a module takes it. The player notices no difference. Past the 64 MB, stack copies each hold a value of their own, read from that text. A patch with more modules than the engine holds is refused before any of them is built, with the message `too many modules`. Stereo copies and the parts of slots are counted later, when they are added. *Why:* a pattern can take 40 times the memory of its text, and a patch can come from anyone.
- Each kind is one variant of one tagged enum (`Curve`, `Pattern`, `Buffer`, `Notes`, `Tuning`, `Lanes`), and each pattern lane is one variant of another (`Steps`, `Chords`). *Why:* a new kind or a new lane kind is then a new variant, which old patches never contain, so adding one is not a format change.

### Curves

- A curve is written when it is not the straight line from (0, 0) to (1, 1) that a new slot holds, or another shape the module declares as its default. A declared default can set markers on its points (`DataDefault::MarkedCurve`), as the Segment envelope's `hold` is; the registry refuses one whose markers do not fit the slot.
- Each point is `(x, y, bend)`. The bend belongs to the segment that starts at the point, so the last point's is 0. How a reader reads between two points, the bend's shape included, is in [the curve data kind](panel-widgets.md#curve). `smooth` lists the numbers of the [smooth points](panel-widgets.md#smooth-points), counted from 0, as in `smooth: [1, 3]`; it is left out when there are none, so a file without it holds corners alone. A number in it that names no point is left out, with a message. `pinned: false` says that the player [unpinned the ends](panel-widgets.md#pinned-ends); it is left out otherwise, and has no effect in a slot that pins none. `markers` gives each marker that is set the number of its point, counted from 0.
- **Cut to fit:** of more than 64 points, the first 63 and the last are kept. The first point is moved to `x = 0` and the last to `x = 1`. A point left of the one before it is moved to the same `x`. Values outside 0 to 1, and bends outside -1 to 1, are limited. A curve of fewer than 2 points becomes the slot's own default, with a message. A marker stays on its point. One that the slot does not have, that names no point, or whose point is left out, is left out.
- A slot that **wraps** gets its first `y` at the end too. With odd symmetry as well, it starts and ends at 0.5.
- A slot with **odd symmetry** takes its left half from its right half, turned around the centre (0.5, 0.5). A curve that is odd already is not changed.
  - A point at `x = 0.5` gets `y = 0.5`. Two or more points there are a jump, which stays: the last one is kept, and its twin goes before it.
  - With no point in the centre, the segment across it is straight.
  - A right half of more than 31 points keeps its first 30 and its last.
  - A marker on a point of the left half goes to the new point at the same place, if there is one, and is left out if not.

### Lanes

**Status:** Agreed (2026-12-08, [ADR-0077](../adr/0077-a-modules-lanes-over-song-time-edited-in-a-bottom-dock.md)). Not built: M3.5. The Automation module is the only user ([automation lanes](automation-lanes.md)).

A Lanes slot holds up to 8 lanes of values over song position. It is a kind of its own, `Lanes`, beside `Curve`, `Pattern`, `Buffer`, `Notes`, and `Tuning`.

| Field | Meaning |
|---|---|
| `lanes` | A map from the lane's place, 0 to 7, to the lane. A place that is not listed holds no lane. |
| `label` | The player's name for the lane, up to 64 characters, cleaned as [a name in a message](#names). Left out when empty. |
| `points` | `(beat, value, bend)`: the position in quarter-note beats from bar 1, as an `f64`, 0 or more; the value from 0 to 1; the bend from -1 to 1 of the segment that starts at the point, so the last point's is 0. In the order of their positions. |

- **A beat is a quarter note,** as in [notes](#notes), in every time signature. A time signature change moves the bar lines, not the points.
- **Each segment follows the curve's segment rule** (`Curve::value_at`, [panel widgets](panel-widgets.md#curve)). Two points at one beat are a jump.
- **Up to 4,096 points in a lane.** In memory a point is 16 bytes, so a full slot is 512 KB. Written in full, at up to about 50 bytes a point, it is at most about 1.6 MB of patch text ([automation lanes](automation-lanes.md#limits-and-sizes)).
- **A slot that holds no lane is not written,** as a slot at its default. The form in the file is in [In the patch file](#in-the-patch-file).
- **Lane heights are not data.** They are saved with the patch's view ([automation lanes](automation-lanes.md#in-the-patch-file)).
- **Cut to fit:** places past 7 are left out. Of more than 4,096 points, the first 4,095 and the last are kept. A point left of the one before it is moved to the same beat. A negative or non-finite beat becomes 0; values and bends are limited to their range. A label is cleaned and cut to 64 characters.
- **Reaching the audio thread, undo, and copies** are as for curves ([rule 1](#reaching-the-audio-thread)): built on the control thread, swapped at a buffer boundary, one undo step per gesture. Each lane is stored on its own, so a step and a swap copy only the lane that changed, at most 64 KB ([Undo](#undo), [Copies](#copies)).
- **The patch file's 64 MB is the only limit** on how many lanes and Automation modules a patch holds.

### Patterns

- Each lane is one variant of a tagged enum: `Steps` or [`Chords`](#chords). A slot declares for each lane which of these it holds, and for a `Steps` lane whether it holds gates, values, or both.
- A `Steps` lane holds **both sets of cells**: `on` lists the steps whose gate is on, and `values` the values from the first step on. *Why:* a module can let the player change a lane from gates to values ([multi-lane sequencer](p2-modules.md#multi-lane-sequencer-mt-seq-01)), and changing it back must not lose the cells. The module's own parameter says which set plays. The step attributes belong to the step, whichever set plays.
- **The number of steps is not stored.** The module's own parameter says how many play. *Why:* one length, in one place, that can be modulated and mapped.
- Steps count from 0. A step or a lane that the file does not list is at its default: off, value 0, chance 1, repeat 1, no accent.
- **Cut to fit:** lanes and steps past the slot's own number, cells of a set that the lane does not hold, and attributes that the slot does not have are left out. A step that keeps its gate but loses a value or an attribute counts as changed. Values and chances outside 0 to 1, and repeats outside 1 to 4, are limited.
- A pattern whose lane is of the other variant than its slot's, or of a variant this build does not know, is kept as text ([data this build does not know](#in-the-patch-file)). The slot starts at its default.

<a id="room-for-notes-and-chords"></a>

### Chords

A `Chords` lane holds at most one entry in each step: a chord, or `Rest`, which is silence until the next entry, written `4: Rest`. The lane stores a symbol. The [Chord module](p2-modules.md#chord-sequencer-mt-seq-07) (MT-NOTE-02) turns it into pitches when the patch plays, so a step written as a scale step follows a scale change ([polyphony: chords](polyphony.md#chords)).

| Field | Values |
|---|---|
| `root` | `Name("C")`: a letter from A to G, alone or with `#` or `b`. Or `Degree(5)`: a step of the patch scale ([scale and tuning](scale-and-tuning.md)), from 1 to 64, where 1 is the scale's root. |
| `shape` | `major`, `minor`, `dim`, `aug`, `sus2`, `sus4`, `7`, `maj7`, `min7`, `dim7`, `min7b5`, or `6`, which are sizes of intervals from the root. Or `scale3` or `scale7`, which follow the patch scale. |
| `inversion` | How many of the lowest notes are moved up, from 0 to one less than the shape's notes. May be left out. |
| `octave_spread` | Over how many more octaves the notes are spread, from 0 to 3. May be left out. |

- **A name is kept as the player wrote it.** Bb stays Bb, and is not turned into A#. *Why:* a player reads the key in the spelling.
- **In a tuning without 12 notes,** a name means the pitch class nearest to that 12-note pitch. *Why:* the same patch still plays a chord near the one that was written.
- **The shapes** in semitones above the root: `major` 0 4 7; `minor` 0 3 7; `dim` 0 3 6; `aug` 0 4 8; `sus2` 0 2 7; `sus4` 0 5 7; `7` 0 4 7 10; `maj7` 0 4 7 11; `min7` 0 3 7 10; `dim7` 0 3 6 9; `min7b5` 0 3 6 10; `6` 0 4 7 9.
- **`scale3` is three notes of the active scale, every other one, from the root: its 1st, 3rd, and 5th scale note counted from there. `scale7` adds the 7th.** In C major, `Degree(5)` with `scale3` is G, B, and D, and with `scale7` it is G, B, D, and F. The count goes on into the next octave where the scale ends. [Chord](p2-modules.md#chord-sequencer-mt-seq-07) says how, also for a root that is not in the scale.
- A degree past the end of the active scale counts on into the next octave ([Chord](p2-modules.md#chord-sequencer-mt-seq-07)).
- **An inversion or a spread that is left out follows the Chord module's own setting** while the step plays. A value that is written, 0 too, replaces it. *Why:* a progression can fix the voicing of one step and leave the others to the knob.
- **A shape or a name this build does not know** is played as a Continue step, so the entry before it goes on, and is written back as it was. One message says how many when the patch opens, or when a paste, a library item, or a library part brings them in: `Chords "Chords": 2 chords are not known to this version and are played as Continue steps`. A name longer than 256 bytes keeps the whole entry as text.
- **Cut to fit:** lanes and steps as in a pattern. Degrees, inversions, and spreads are limited to their range.

### Notes

A clip of notes, which the [Note Cycle](note-cycle.md) and the [Phrase Sequencer](phrase-sequencer.md) play, and the [note editor](note-editor.md) edits. The rules here say what a clip is and which events it gives.

| Field | Meaning |
|---|---|
| `pitch` | 0.1 per octave, as on a cable. |
| `start` | In beats from the start of the loop, 0 or more. |
| `length` | In beats, 0 or more. |
| `velocity` | 0 to 1. |
| `chance` | 0 to 1, how likely the note plays. 1 when left out. |

- **A note has start values only.** It holds no pressure or bend that changes over its length. *Why:* a curve for each note can be added later as a new field.
- **A clip holds up to 1,024 notes,** in the order they are stored. It has no length of its own: the module has a length parameter for each clip.
- **A beat in a clip is a quarter note,** as the transport's position counts, in every time signature: the transport's own beat follows the bottom number, a clip's does not. A change of the time signature moves the bar lines and not the notes, so it can change how many notes are inside the loop.
- **Notes that start at or past the end of the loop** are kept and not played.
- **A note that is longer than the loop** plays for one loop, and is stored as it is.
- **A note that goes past the end of the loop is held:** there is no end and no start at the loop point.
- **A note that is exactly one loop long** ends on the frame where it starts again, so it is struck again in each loop.
- **A note with no length** is a gate of one sample.
- **Several events on one frame** come in this order:
  1. the ends of notes that started on an earlier frame;
  2. starts;
  3. the ends of notes that started on this frame, so they are shorter than one sample.

  Inside each group the order is the stored order. *Why ends first:* a voice is free before the next note asks for one ([polyphony](polyphony.md#allocation), rule 26).
- **An end is ignored when a later note of the same pitch started since.** With A from beat 0 to 4 and C from beat 2 to 6 at one pitch, C's start strikes the voice again (rule 22), A's end at 4 does nothing, and the voice ends at 6.
- **Cut to fit:** of more than 1,024 notes, the first 1,024 are kept. A negative start or length becomes 0. Velocities and chances outside 0 to 1 are limited, and so are pitches outside -1000 to 1000, as samples are.
- **A note that sounds keeps its end** when the clip or the length of the loop changes. *Why:* no note is left on.
- **At most 1,024 notes sound at once.** When the list is full, the note that would end first ends before another starts, also when the new one then does not play.
- **A loop shorter than 0.000001 beats is no loop:** no note starts, and the notes that sound keep their ends.

The player of a clip (`NotePlayer` in `kudelma-core`) follows a position in beats, which a module gives it for each frame:

- **A step forward** of any size strikes each note on the way once.
- **A step back** plays the clip backward: it strikes each note at its end and ends it at its start. When the direction turns, a note under the position sounds on.
- **A jump** ends every note that sounds, and starts each note that the position is inside, for what is left of it. A pitch held on both sides of the jump sounds on ([Phrase Sequencer](phrase-sequencer.md#the-place), rule 6). A module gives the beat where play starts as the jump, and then the position of the first frame, so a first frame that lands just after a start plays that note ([polyphony](polyphony.md#allocation), rule 27).
- **A step back is the mirror of a step forward,** also in the order on one frame and where two notes share a pitch. A turn exactly on the edge of a note goes back into it. *Why:* the position is then inside the note.
- **At the first start, a note that is held over the loop point from the end of the phrase does not sound at its beginning,** because no loop came before. A start inside a note of the same loop plays the rest of it. The module says where the first loop begins.
- **A module can wait at a loop point:** the notes that are over then end on time, and those that start on the way do so when it goes on.
- **A position that is not a finite number** is ignored.
- **A reset** forgets the notes that sound, with no ends. The module that resets it must have silenced its outputs itself.
- **A change of the clip or of the loop's length** is heard on the next frame.

When a change of the phase is a step or a jump, where play starts, what happens when play stops, and how chance is drawn are in the specifications of the two modules.

### Tunings

A tuning imported from a Scala `.scl` file ([scale and tuning, Import](scale-and-tuning.md#tunings)). The Scale and Tuning module's `tuning` slot is the only one that holds it.

```ron
"tuning": Tuning(name: "Werckmeister III", pitches: ["90.225", "192.18", "294.135", "390.225", "498.045", "588.27", "696.09", "792.18", "888.27", "996.09", "1092.18", "2/1"]),
```

| Field | Meaning |
|---|---|
| `name` | The tuning's name, from the file's description line or its file name. At most 80 characters, with no control or invisible characters. |
| `pitches` | The pitches above 1/1, as the file writes them, the last of them the period: cents with a point, or a ratio. |

- **The pitches are kept as written.** *Why:* a ratio such as `3/2` then never turns into rounded cents, so a just tuning stays exact through every save.
- **Reading goes through the same checks as the file:** each pitch is read as a file's line is, and the pitches must make a tuning: 1 to 64 of them, each above 1/1 and higher than the one before, a period of at least 1 cent, none above 76,800 cents. A pitch longer than 64 characters is not a pitch.
- **Written on one line,** and only while the slot holds a tuning. An empty slot is the default, which no patch writes.
- **A tuning cannot be cut to fit,** since leaving out a pitch moves the period or the classes. A tuning that does not read, or that has more than 64 pitches, loads as an empty slot, so Imported plays 12 equal, and the message says `Scale and Tuning "Tuning file": the imported tuning could not be read, so 12 equal plays. Saving the patch loses what did not fit.` A name longer than 80 characters is cut as it is read, with no message.
- **The engine never reads the slot.** The Scale and Tuning module's tables carry the tuning to the audio thread, built on the control thread.

### Text

Text the player types, such as a [Send's name](routing.md#send-and-receive-mt-route-05).

```ron
"name": Text("drums"),
```

- **A slot says how many characters it holds,** at most 256, counted in characters and not bytes. Text past it is cut as it is read, and the message counts what was left out: `Send "Name": 12 characters were left out`.
- **Written on one line, quoted as RON quotes a string,** and only while the slot holds text. An empty slot is the default, which no patch writes, and holds the text its descriptor declares (`DataDefault::Text`). The registry refuses a text default on another kind of slot.
- **Text is a label, never code** ([ADR-0086](../adr/0086-no-module-evaluates-typed-formulas-or-code.md)). The engine never gets a Text slot, and nothing parses or runs its content. A module that needs the text, such as Send and receive matching names, reads it on the control thread.

## Buffer data

**Settled:** audio is saved in a sidecar folder next to the patch.

### Names

- The folder has the patch file's name without `.ron`, and `.audio`: `Song.ron` has `Song.audio`. A patch with no saved audio has no folder. In a name that some system does not accept, each unusable character is written as `_`, and a long name is cut. Such a name ends in `~` and a hash of 16 hexadecimal digits of the whole file name (FNV-1a, 64 bits), and so does that of a patch file that does not end in `.ron`, or whose name ends like that itself. *Why the hash:* two patches never share a folder, so a save never deletes another patch's audio.
- A file is named `a-<where>-<slot>.<n>.flac`. `<where>` is the module's ID. Inside a sub-patch it is the [definition's key](sub-patches.md#patch-file), `.`, and the ID. For a part that a slot holds, it is the slot's ID with `.held.` and the part's module kind after it. Examples: `a-6-table.1.flac`, `a-voice.3-table.2.flac`, `a-9.held.test%2Edata%401-table.4.flac`.
- Everything but ASCII letters and digits is written as `%` and two hexadecimal digits. When `<where>-<slot>` is longer than 120 bytes, its first 60 bytes are kept, then `~` and a hash of 16 hexadecimal digits of the whole (FNV-1a, 64 bits).
- `<n>` is a whole number from 1 to 1,000,000: one more than the highest in the folder, or else the first whose name is free. A higher number in a name counts for nothing. *Why a number:* changed audio never replaces a file that the saved patch still names. *Why a highest:* a file that a stranger put in a shared folder cannot stop a save.
- A folder that the disk finds by another letter case, or another Unicode spelling, is the same folder. It keeps its name on disk, and the patch names it that way. *Why:* another system may tell the two apart.
- Names in the patch are relative to the patch file, so the patch and its folder can move together. A name is one folder that ends in `.audio`, and one file in it that ends in `.flac`. A folder may have any plain name, in any language, with none of `/ \ : * ? " < > |`, and no control or invisible character. Invisible characters include the marks that change the direction of text, and U+FEFF. A folder is never a link, and never has a name that Windows keeps for a device: the folder of such a patch gets a hash, as above. A name is checked when the patch is read, and again before every read, write, copy, and delete. A name that is not allowed is dropped with a message and never written back. *Why:* a patch can come from anyone, and must not reach other files.

**A name in a message** comes from a file or a patch, so it can hold anything. In every message of this specification it has no invisible character and no control character, and is cut after 80 characters. A whole path is cut only after 4,096, as its end says which file it is, and so is the name in the title. This holds in the window, for a screen reader, in a reply of the control channel, and on a terminal. *Why:* a direction mark can make a name read as another, and an escape character can command a terminal.

*Why `<where>`:* module IDs are unique only inside one definition, and every tile has its own definition, so two copies of a sub-patch must not write the same file. *Why `a-` and the encoding:* the name is never one that a system reserves, and a player's own file is not taken for ours.

### Saving

- Files are FLAC, mono or stereo as the slot holds, **at the audio's own sample rate**: the rate of the file it was loaded from. They have 16 bits when those hold every sample, and 24 when not. *Why:* a save loses nothing, whatever rate the engine runs at, the files are small, and most audio programs read them.
- **Audio is encoded once, when it is loaded,** off the UI thread. The encoded bytes stay in memory until a save of the patch to its own file has written them, or the audio is gone. A save to the library and a recovery copy write them too, and let none go. The app keeps them beside the audio, for the patch, the history, the last copy, and the [recovery copy](autosave.md#audio-in-the-recovery-copy) together. *Why:* to encode 1 GB of audio takes about 10 seconds, and a save must not stop the window that long. [The scale](#bits-and-scale) stands in the patch.
- **A save that has to write audio works off the UI thread** ([a save that waits](#a-save-that-waits)). One whose audio is all in the patch's own folder writes at once. *Why:* on a slow disk, 10 MB takes half a second to write.
- **Encoded bytes count with their audio** in the 256 MB of the [history](undo.md#memory) and of the [last copy](clipboard.md#audio).
- **Save** writes every buffer that is not yet in the patch's own folder, and leaves the rest. So the first save of a renamed or copied patch gives it a folder of its own.
- The order is: new audio, the patch, then the files the patch no longer uses are deleted. Every file is written under a temporary name, then renamed. A save waits until the new audio is on the disk before it writes the patch, and until the patch is before it deletes anything, so a power cut never leaves a patch without its audio. A disk that has no such wait, as some network ones, gives no such promise. A save that fails deletes the audio it wrote, and the earlier patch still has its audio.
- **Clean-up** deletes a file only when all of these hold: it is a regular file directly in the patch's own folder; its name follows the pattern; this session wrote it, or the patch used it when it was opened; and its size and time are as they were then. For a file the patch used, "then" is the [look](#the-look): a file that changed after the look, as while the question about unsaved changes was open, is not deleted. The folder goes when it is empty. *Why:* a player's own files in that folder are never deleted. A save that left a file behind deletes nothing: the file that nothing names now may hold the only copy.
- **A file whose audio the undo history or the last copy holds** stays, also when that audio is in memory, and when the copy is from before the patch was opened again. A later save cleans it up, when neither holds it any more. *Why:* a save after an undo then finds the file, and encodes nothing.
- **Save As** writes a new folder for the new name. The old folder is left as it was.
- **A link or another file in the folder's place** refuses the save before anything is written. The folder is checked by its path: before each file is made, when all are made, and before files are deleted. So a program that swaps the folder for a link between a check and what follows it sends those files elsewhere. *Why that is enough:* it needs the right to write beside the patch, and can then replace the audio anyway.
- **A missing file** keeps its name in the patch. *Why:* a file that was only moved can be put back.
- **A file that is there but cannot be read** stays where it is when the patch is saved in its place. When the patch goes to another folder, the file is copied byte for byte under a new name, up to the [limit of files](#limits) for one save. Each save counts from zero. When it cannot be copied, the patch keeps the name, and the status bar says which and why: `saved /home/ana/Copy.ron. "Song.audio/a.flac" was not copied: it is larger than 10 MB`. The other reasons are `this save would copy more than 10 MB`, `this version cannot rename it` (it is in text this build does not know), and why the file could not be read or the copy could not be written. This holds for unknown modules, unknown slots, and held parts too.
- **A crash during a save** may leave audio files that no patch names, and a hidden file whose name is `.`, 16 hexadecimal digits, and `.tmp`. The patch's own temporary file, such as `.Song.ron.<number>.tmp`, may remain too. They are never deleted. *Why:* the next session did not write them and cannot tell them from the player's.
- **A copy of a patch file, made in the file manager,** shares the first one's folder until its first save.
- **A recovery copy** has the same folder beside it ([autosave](autosave.md#audio-in-the-recovery-copy)).

#### The same file

A save may use a file in place of audio only when the file holds that audio.

- **In the patch's own folder,** a file is the same when it has the size and time it had when this session loaded it or last wrote it. Such a save reads no audio file. One that finds another time reads the file off the UI thread, as below, and can be stopped. A program that changes a file and puts its size and time back is not noticed.
- **In another folder, or with another time,** the file is the same when the MD5 of all of its bytes is as it was then (RFC 1321). The load and the save work the MD5 out as they read and write, to the end of the file. A file larger than the [limit of files](#limits) has none, and is never the same. So a file that only got a new time, as cloud folders do, is the same.
- **A file that does not hold exactly the audio** is never the same by its MD5, so it is never copied: one of which the slot keeps only a part, that was mixed to mono, has more than 24 bits, or had samples that were made safe. One in the patch's own folder stays there while its size and time are as they were. *Why:* it loads the same again, and what the slot does not keep is not lost.
- **The MD5 notices a change, and nothing more.** It is never used to say that two files are the same audio, or who made one. *Why it is enough:* who can swap a file in the player's folder can replace the audio there anyway.
- *Why not the MD5 in the file's own header:* to check that one, all of the audio has to be decoded.

#### A save that waits

A save waits when it has to write an audio file. That is so after a load, for a new place of audio that the patch has, and on Save As, which fills a new folder. The rare cases are a file that another program deleted or changed, one that only got a new time (it is read whole, off the UI thread), and audio that a module made or that was pasted from a patch that is gone.

1. **The status bar says `Saving "Song.ron"`.** The work goes on off the UI thread, one sound at a time. Audio plays, and editing goes on. The mark for unsaved changes stays until the write.
2. **For each place of audio,** the bytes in memory are written. When there are none, a file that holds the audio is copied, through one open handle: never through a link, only a regular file, and the MD5 is worked out on the bytes that are written. When it is not the same, the new file is deleted and the audio is encoded. Each goes to a file with a temporary name in the patch's audio folder. Memory is taken for one sound at a time.
3. **The patch is written as it is at the end of the wait,** as any save writes it. The new audio gets its real names then, the folder goes to the disk, and the patch follows. Which files stay for the history and the last copy is worked out then too. A drag is waited for: `Saving "Song.ron" when the drag ends`. An edit after the write sets the mark again. *Why as it is then:* a second Save during the wait loses nothing.
4. **Audio that the patch got during the wait,** or a new place for audio, as after an undo or a duplicate, may have no file yet. Then the work goes round again, at most twice. A round does not count when all that is new is audio whose load has ended, from files that the patch named before: there are only so many. A copy that was made of such a file is used when its MD5 is that of the file the audio came from. After that the save fails: `Could not save "Song.ron": its audio changed while it was being saved. Save again.`
5. **Audio whose load has not ended** is not waited for. The patch keeps the name, or the empty slot, that it has.
6. **A draft that is typed** during the wait is not in the file, and the patch stays unsaved for it. But when New, Open, or Quit waits for the save, each draft commits at the write, as at any Save. One that cannot commit stops the save and what waits for it, and has the focus ([files](files.md#asking-before-losing-work)).
7. **A second Save joins the first,** also when the first is a Save As. A patch with no name opens no second dialog then. **A Save As takes the place of the first** once its file is chosen, and New, Open, or Quit that waited for the first goes on after it. Cancel in its dialog leaves the first as it is. The title, the current file, and Recent change at the write.
8. **New, Open, and Quit that the player chose with Save** wait: `Saving "Song.ron", then quitting`, `Saving "Song.ron", then opening "Choir.ron"`, `Saving "Song.ron", then opening a new patch`. For an example, it is `then opening an example`, and for a [recovery copy](#every-way-in) `then restoring the unsaved changes`. When the save fails they do not go on, and the message ends with `Kudelma did not quit.`, `"Choir.ron" was not opened.`, `No new patch was opened.`, or `The unsaved changes were not restored yet.` An example has its name there, as a patch does: `"Drone" was not opened.` While a question is open they do not go on.
9. **New, Open, or Quit during the wait** asks about unsaved changes, also when the patch has none: a save that waits counts as unsaved for this question. The title shows no mark for it. *Why:* a Save As to a USB stick would be lost without a word. Save waits for the save that is under way, and then goes on. Don't Save stops the work between two blocks, writes nothing, and goes on at once. The work deletes its temporary files, and a folder it made for them, unless another save has files there: then the last one deletes it. Quit gives it up to 2 seconds for that, as it gives [autosave](autosave.md). After that, or after a crash, they can stay. Cancel goes back to the patch, and the save goes on, without what waited for it. Open asks in [step 5](#before-a-patch-opens), so also for a file that is picked in a dialog that was open before the save.
10. **A save that fails** leaves the old file and its audio, and the patch as unsaved as it was. No room on the disk is one reason, and no memory for a sound is another. `Kudelma could not make the file` says that the audio could not be turned into FLAC, and not that the disk failed.
11. **A Save As whose file changed** since it was chosen, or that came up there meanwhile, fails, and so does a Save to library to a file that was chosen: `Could not save "Song.ron": it changed on the disk meanwhile. Save again.` *Why:* the player agreed to replace another file, or none. A file that this app wrote there meanwhile is no change for the saves that were asked for after it. A save to the library that was asked for before it fails in the same way, also when its file was not chosen, as that of a linked item. *Why:* older work must not replace newer work without a word.

- **A file that another program changed** is never replaced or deleted. This patch's audio gets a file with the next free number: `Saved "Song.ron". Another program changed "a-6-table.1.flac", so this patch keeps its audio in "a-6-table.2.flac".` For several: `Another program changed 2 audio files, so this patch keeps its audio in new files.`
- **A missing file** is written again: `Saved "Song.ron". "a-6-table.1.flac" was missing, so it was written again.` For several: `2 audio files were missing, so they were written again.` With both, the sentence on changed files is first.
- **On Save As,** nothing is said of a missing or changed file in the old folder. *Why:* the new folder has all of the audio, and the old one is not touched.
- **Save to library** waits in the same way: `Saving "Voice"`. It writes the sub-patch as it was at the press, and the app keeps its records of files apart from those of the patch. It goes after a save of the patch that waits already, and several go in the order of the presses. A save of the patch that comes later does not wait for it. New and Open do not stop it, and Quit waits for it: `Saving "Voice", then quitting`. A second Quit meanwhile asks: **"Voice" is still being saved to the library. Quit anyway?** with **[Cancel]  [Quit anyway]**, and the focus on Cancel, which also takes back the Quit. The question names the sub-patch that is being saved now. It closes by itself when the last save has ended, and when Quit is taken back. A Quit that waited asks about unsaved changes again when the patch changed meanwhile. Another patch takes it back: one that New, Open, or a restore put in its place, and one that Open starts to [check](#whole-files), or to [look at](#the-look). A Quit that comes after such an open drops the open, and says so. *Why:* it is a file of its own, and must not be lost without a word. But a network disk that does not answer must not keep the app open.
- **The name of a file that a save is still to write** is not suggested for another: Save to library skips all of them, and Save As those of the library. When the player picks one anyway, and no file is there yet, the app asks whether to replace it: **Replace "Voice.ron"?** `"Voice.ron" is still being saved. Replace it?` *Why:* the dialog cannot know of it.
- **At most 16 saves to the library wait.** One more is refused: `Could not save Voice to "<path>": 16 saves to the library wait already. Save again later.` A script that answers the Replace question hears it in the reply, and any other finds it in the snapshot's `status`. The same sub-patch to the same file again is one save. At most 16 commands of the control channel wait for one save, and one more fails: `16 commands wait for this save already`. *Why:* each holds a copy of what it saves.
- **The control channel's** `new`, `open`, and `quit` stop a save that waits, as Don't Save does. Its own `save` replies only when it has ended, so this is for a save that `key` or `toolbar` started. Its `quit` stops a save to the library too. Its `save` fails at once during a drag: `cannot save during a drag`. *Why:* the channel does one command at a time, so the release would never come.
- `Saving` and `Saved` are [status messages](visual-system.md#status-messages). `Saved` with one of these sentences is a warning, so a screen reader hears it, and it stays in front of plain messages.

### Limits

| Amount | Limit |
|---|---|
| Audio files of one patch | 10 MB |
| Memory for originals, and the levels of wavetables | 1 GB |
| Memory for converted audio, at the engine's rate | 1 GB. Audio that does not fit is [silent](#another-sample-rate) |
| Places with audio | 4,096 |

- **This table is the one place that gives these numbers.** Each is one constant in the code (`audio_file/limits.rs` in `kudelma-host-desktop`), which the words and the tests use. Elsewhere, this specification names a limit, and numbers appear only inside example messages. *Why:* a limit can change in one small commit.
- **The app never makes a patch past a limit.** Every way that audio comes in is counted before the patch changes, and refused when it would go past a limit ([adding past a limit](#adding-past-a-limit)). There is no question and no override. *Why:* a patch that the app makes must open on every computer. Settled with the maintainer on 2026-12-04.
- **A patch file past a limit** was made outside the app, by hand or by another program. It is refused when it opens, as a safety net ([before a patch opens](#before-a-patch-opens)).
- **Every patch within the limits opens,** on every computer and at every rate. Converted audio is the one amount that depends on the computer, as the engine runs at the rate of the audio device. Past its limit, audio is silent, and the status bar names the silent sounds. *Why not refused:* the same patch is valid on the next computer.
- **Every patch within the limits plays whole** when the engine runs at the lowest rate of its audio, or lower. Then the converted audio takes no more memory than the originals, and its limit is at least as large as theirs. A check when the code is built holds that. The one exception is a file that needs more than the [memory for one file as it is read](#limits): only its start plays, and the count counts only that start. When the engine runs faster than some of the audio, the converted audio can pass its own limit. Then the sounds that do not fit are silent, and the status bar names them.
- **The levels of a wavetable count with the originals,** as they do not depend on the engine's rate ([wavetables](wavetables.md#memory), [ADR-0065](../adr/0065-wavetables-are-band-limited-by-levels-built-at-load.md)). A table past the limit is refused when it is added, so every patch within the limits still plays whole.
- **There is no limit on length.** *Why:* length is not what runs out. A minute of stereo at 192 kHz takes four times the memory of a minute at 48 kHz, so the limits count memory. A small file that says it holds hours counts the memory of what its slot keeps. When that is more than the room left, it is refused before any of it is decoded. The time to read and convert a patch's audio is bounded by the two memory limits. That work stops between two blocks of samples on New, Open, or Quit.
- **MB and GB** are 1,000,000 and 1,000,000,000 bytes for all audio: here, in the history, in the last copy, and for one file. The 64 MB of a patch's text and the 4 MB of data this version does not know are no audio, and count 1,048,576 bytes for each MB.
- **An amount that the player reads** is rounded up to a whole MB, or to 0.1 GB from 1 GB. Memory is rounded up to ten MB, or to 0.1 GB from 1 GB, and says `about`. *Why up:* 10.2 MB must not read as 10 MB beside `A patch can hold 10 MB of audio`. The amount line below steps by 0.1 MB, also rounded up, and says the limit in whole MB: `3.2 MB of 10 MB`, `0.1 MB` for one byte, and `0 MB` for none. *Why finer there:* in whole MB, a patch with 9.2 MB would read `10 MB of 10 MB` and look full when it is not. Messages keep whole MB.
- **Undo and redo leave out audio that does not fit.** One that would leave more than a limit, and more than there is now, brings back everything but the [audio that does not fit](undo.md#audio-that-does-not-fit). They are refused only when a step that names files, and holds no audio, would go past a limit: `Cannot undo delete Wavetable: ...` ([undo.md](undo.md#audio-that-does-not-fit)). *Why:* an undo mostly goes back to a patch that was within the limits. But it may not, when other audio was dropped for [memory](undo.md#memory) or a file took the room meanwhile.
- **A patch that is already past a limit** can still take changes that do not make it grow past that limit. Only a change that adds to an amount that is past its limit is refused. *Why:* such a patch can only come from outside the app, and the player must still be able to remove audio from it.
- **When the engine's rate rises while a patch is open,** audio that no longer fits is [silent](#another-sample-rate).
- Audio that had no room is tried again once other audio leaves the patch. A second failure of the same audio is not said again.
- **A save refuses audio in one case.** Audio that was counted by a file has to be encoded again, as another program changed or deleted that file or the slot keeps a part of it, and the new file is larger. When the patch's files are then past their limit: `Could not save "Song.ron": its audio files would be larger than 10 MB. Your changes are not saved. Remove some audio, then save again.` *Why:* what is saved must open again. Autosave goes on, so the recovery copy keeps the work in the same session. It [does without](autosave.md#audio-in-the-recovery-copy) audio that goes past the limit. A save never checks memory, as writing a file does not change it.

| Limit of one file or slot | Value | What happens past it |
|---|---|---|
| Length of one slot | The module's own ([panel widgets](panel-widgets.md#data-kinds)), and 256 frames for a slot with a frame length. A wavetable slot keeps up to 256 frames of 4,096 samples, or the whole file for One cycle ([wavetables](wavetables.md#frame-length)) | The start is kept, and the status bar says so: `kept the first 10.0 s of 42.3 s`, `kept the first 256 frames of 300` |
| Memory for one file as it is read | 512 MB | The start is kept, as above |
| Size of one file | The limit of a patch's files | A patch cannot hold it |

The length of one slot is its own limit. A module declares its slot's length, up to 30 minutes (`MAX_BUFFER_SECONDS` in `kudelma-core`). A patch has no limit on the length of all its audio: the memory limits count it.

The words past a limit:

| Opening: `Could not open "Song.ron":` and then | Adding: `Could not load "choir.wav":` and then |
|---|---|
| `it holds more than 10 MB of audio` | `the patch would hold more than 10 MB of audio` |
| `its audio needs more than 1 GB of memory` | `the patch's audio would need more than 1 GB of memory` |
| `it has audio in more than 4,096 places` | `the patch would have audio in more than 4,096 places` |
| | `the patch's audio would need more than 1 GB of memory at 192 kHz. Choose a lower sample rate in Preferences` |

- **Each line for opening** goes on with `, which this app never makes. The current patch is unchanged.` *Why:* the player learns that the file came from somewhere else.
- **A file that the player loads** and that goes past the limit of files has its own words, as it is counted once it is encoded: `Could not load "choir.wav": as a patch file it is 7 MB, and the patch has room for 5 MB more. A patch can hold 10 MB of audio.` ([adding past a limit](#adding-past-a-limit)).
- A paste, a duplicate, a library item, a library part, and **Add member** of a layer or a select have the words for adding, after the start they have for any refusal: `Cannot paste: ...`, `Cannot add member: ...`. [Undo](undo.md#audio-that-does-not-fit) puts them in brackets.
- *Why a load can be refused for the rate and a patch cannot:* the player who loads a file still has the old audio, and can choose. A shared patch must not open or fail by the sound card.

#### One count

One piece of code counts, for a patch that opens, for what is added, and for the open patch. The count depends on the patch, its files, and the engine's rate. It does not depend on what is loaded by now. *Why:* what the app saves, it opens.

- **Places** are those that hold or name audio: every module at every level, every part that a slot holds, and unknown modules. A stack's copies are one place, as they share their definition. Those inside sub-patches and linked items count too, so nesting cannot pass the limit.
- **Files** count once for each place, as each place has its own file when the patch is saved. Audio that is [not kept](#in-the-patch-file) has no file, and counts nothing here; it counts as memory and as a place (not built yet, [#836](https://github.com/brylie/LoomDSP/issues/836)). A place counts the first of these that it has:
  1. the whole size of the file it names, also when the slot keeps only a part of it;
  2. the size of a file in another place that holds [exactly this audio](#the-same-file), or of the encoded bytes of it;
  3. 3 bytes for each sample, 0.5% more, and 1,000 bytes.

  *Why these numbers:* the writer never makes a block longer than the plain samples ([audio codecs](audio-codecs.md)), at most 3 bytes each. In blocks of 4,096 samples, the rest is less than 0.2%, and the start of the file less than 1,000 bytes. A test holds it. *Why a save does not change the count:* it writes the bytes that were counted, or fewer than in 3.
- **Memory** counts once for each place, also where places share it. It is the frames and channels that the slot keeps, with 4 bytes for each sample: once for the original, and once for what the engine plays, when that is not the same. What the engine plays has as many frames as the converter makes, so never fewer than are reserved. Audio that will be silent at this rate counts for its original only. *Why also where it is shared:* a save gives each place its own file, and two files share no memory when the patch opens again.
- **Room for converted audio** goes first to the places whose audio is converted for this rate already, and then to the others. That is what plays now, and what a held part has ready to play. Each go in the order of the places: the top level, then each sub-patch by its key, and in each by module id, the order a saved patch lists them in. *Why not the order of a file:* a save lists modules by id, so a file in another order would play another sound once it was saved. A place that does not fit gets none, and takes no room, so a later and smaller one can still fit. **What plays keeps its room:** nothing falls silent because of an undo, a group, or an added sound. When a patch opens, nothing plays yet, so the order alone decides, and another sound can be the silent one. *Why:* the app is for the stage. A file counts as silent once, when any place of it is silent.
- **Adding is refused** when what is added gets no room, or when it would take the room of audio that has room.
- **A wavetable's levels** count as memory of originals, once for each place, and once for each built-in table that any place plays, and Basic once a patch has any wavetable slot: 11.06 frames of 2,048 samples for each frame, or 12.06 for a frame of another length or a built-in table ([wavetables](wavetables.md#memory)). A wavetable has no converted audio.
- **Audio of parts that are not in use** counts in all four amounts. *Why:* a slot swap must never find that there is no room.
- **A file that cannot be read,** and one that only an unknown module or slot names, counts its size and its place, and nothing else. **A missing file** counts its place.

### Before a patch opens

The app reads the text of the patch, and of the library items it links, as for any open. It reads them once, and what was read is what opens. A patch and an item must be a regular file, so a pipe is refused at once. Then:

1. **Look** at the audio files. A patch that names none skips to step 4.
2. **Refuse** past a [limit](#limits). The open patch stays.
3. **Check** that the files of linked library items are [whole](#whole-files).
4. **Ask about unsaved changes** ([files](files.md#asking-before-losing-work)), when there are some. *Why last:* a patch that does not open must not cost a save.
5. **Open.** Only now does the old patch go, and audio is decoded.

Nothing is decoded for playing before step 5. Step 3 reads samples to see that a file is whole, and keeps none. Step 5 loads every file that could be read, whole for its slot, except what is silent at this rate. The status bar then names the silent sounds, in the words for [another sample rate](#another-sample-rate).

- **Save in step 4** [waits](#a-save-that-waits) as any save does. When it has written, the app reads the patch and the items again and goes back to step 1, as after [any save during an open](#whole-files). The player may be opening the file that was just written.
- **After the check in step 3** the app counts again, as the check says which items are taken.
- **The rate** that counts is the engine's. With no device at start, it is 48 kHz. When a device was lost, it is the rate the engine last had. A new rate before step 5 means that the app counts again, without reading a file. When the device starts at another rate than it had told, the patch opens, and audio that does not fit at that rate is silent.
- **Your patches, Recent, and the module browser** list and preview a patch from its text only, and never touch audio.

#### The look

- **A patch that names more than 4,096 different audio files** is refused before any is opened. *Why:* each is a place of its own.
- **Of the linked items,** the app reads at most 1,024 different ones, with 64 MB of text and 4,096 different audio files in all. A file that it cannot read counts too. It reads those that the patch links first, and then those that these link. For the others [their stored copies](sub-patches.md#linked-library-items) play, and one message names the first: `Not read: "Choir" and 3 more library items. The patch links too many library items, or they are too large. Their stored copies are used.` For one it is `Not read: "Choir". The patch links ...`, with the same words. A large item hides no later one. *Why:* a patch can come from anyone, and reading must end.
- It runs off the UI thread. The open patch plays and can be edited meanwhile, and the app says `Checking "Choir.ron". Press Escape to cancel.`, as spoken info. A restore follows no library, so it waits for no check of items.
- **Each audio file that the patch or a linked item names** is opened once, by the [rules for names](#names): never through a link, without waiting, and then it must be a regular file. Its size comes from the open handle. Its rate, channels, bits, and number of frames come from its own header. At most the first 64 KB are read, and nothing is decoded. A short read goes on.
- **A file cannot be read** when it is no FLAC file, or its header alone shows that a load refuses it: it does not state its number of frames, states none, states more than its bytes can hold, has more than two channels, or a sample rate outside 8 to 384 kHz. A slot that holds frames cannot read a file that is shorter than one frame. Such a file, and a missing one, plays the slot's default (silence, or a [built-in table](wavetables.md#the-table)) as [without audio](#loading-audio-into-a-slot) until the patch is opened again.
- **What drops an open that waits** is the same for the look and for the [check of whole files](#whole-files): a newer open, New, Quit, and [Escape](#escape). What is dropped is said as there.
- **It has 30 seconds.** Then: `Could not open "Song.ron": checking its audio took too long. The current patch is unchanged.` Its late result is not used. The check in step 3 has 30 seconds of its own.
- **One look runs in a folder at a time,** by the folder of the patch, or of the library item or part. A look that was dropped stops within one file. A newer open in its folder waits for that, within its own 30 seconds. *Why:* two files opened quickly, or one file twice, must open, and a disk that does not answer must hold one look and not four.
- **Items and parts take turns,** and the 30 seconds of each start with its turn. An open does not queue behind them: it waits for the look that runs in its folder, within its own 30 seconds, and goes before items that have not started.
- **A look that runs out of time gives up its turn** in the patch's folder, and keeps its place among the four. So does a dropped look that a newer open waited for until its time ran out. Until that look ends, an open fails at once when it would read an audio file in the folder where that look hangs. It starts no look: `Could not open "Song.ron": earlier checks of audio have not ended. Check the disk, or restart Kudelma. The current patch is unchanged.` A look that was only dropped is no reason.
- **At most four looks** run at a time. They count apart from the [checks of whole files](#whole-files). When looks in four folders have not ended, an open in a fifth fails at once with the same words. When four looks run, an item or a part waits while one of them goes on. A dropped look that has not ended after 30 seconds more counts as hung, also when it only holds the turn of the item's folder. Then the item or part is refused when it would read there, or when all four hang, and else it starts.
- **A library item and a library part** have the same look, time, and limits. The words are then `"Choir" was not added: checking its audio took too long`, or `"Choir" was not put in: ...`, and the same with `earlier checks of audio have not ended. Check the disk, or restart Kudelma`.
- **A linked item** counts, for each amount, with the larger of its own audio and its stored copy's. So the count holds for either. Files, originals, and places are the sums of the larger of each item. Converted audio of an item is the larger of what fits when it is counted alone, and all of it is at most 1 GB. A nested sub-patch that two stored copies use, as in a file written by hand, counts once with the patch. It is taken off for neither of them, as the other may still need it, so the count can be too large and never too small. An item that would take the patch past a limit is not taken, in the order in which the patch lists the items: `"Choir" in the library now has too much audio for this patch, so the patch keeps its own copy.` *Why:* an item that grew must not lock the player out of a patch.

#### Escape

Escape cancels an open that waits for its look or for the [check of its linked items](#whole-files). It says `"Choir.ron" was not opened.`

- **It is the last thing that an Escape does,** when nothing else took the key: an open panel, a menu, a field, a drag, a selection, MIDI learn, and the way up out of a sub-patch come first, each as it is without an open. One Escape does one thing. A key that is held down, and an Escape during a drag, cancel nothing. *Why:* one long press must not go up a level and then cancel.
- **When no open waits for a look or a check,** Escape drops the library item or part that was asked for last: `"Choir" was not added.`, or `"Choir" was not put in.`
- **An open that waits for a save** which the player chose in [the last question](#before-a-patch-opens) is not cancelled, as the save is under way.
- **A Quit that the open took back** does not come back.
- The control channel's `open` that the player cancels fails: `the open was cancelled`.
- *Why:* a look and a check can take a minute, and a player who picked the wrong file on stage must be able to stop. Escape is the key for that everywhere.

#### Words when opening

- **Cancel in the question about unsaved changes** says `"Choir.ron" was not opened.`, and for an example `"Drone" was not opened.` The focus goes back to where it was. A patch that was never saved has the name that the [window title](files.md#window-title) gives it.
- **A recovery copy** speaks of restoring. The question about unsaved changes is `Save changes to "Song.ron" before restoring "Untitled"?`, with the name that the copy has, and its save waits with `Saving "Song.ron", then restoring the unsaved changes`. Cancel, Escape, and a save that fails say `The unsaved changes were not restored yet.`, as the [recovery question](autosave.md#the-offer-at-start) comes again.
- **Names in quotes.** A file, patch, item, or module name in a status line message or in a question is in quotes: `Loaded "kick.wav" into "Buffer"`. A row in the inspector has no quotes, as it sits under its own label: `Loading kick.wav`. A `"` inside a name becomes `'`. Hidden characters go, and a long name is cut at 80 characters. Lines in the terminal have their names cleaned and cut in the same way. *Why:* a name can read as a sentence, and the quotes show where it ends.

#### What the look found is what opens

- **When a file is loaded,** its size, rate, channels, bits, and number of frames must be **equal** to what the look found. The reader stops at that number of frames. A file that is not equal is not decoded, and stays silent: `"kick.flac" changed while the patch was opening`. When it is loaded later, as by an undo, the words are `"kick.flac" changed on the disk, so its audio was not loaded`. A file with other samples and all else equal is loaded. A file whose channels differ from its entry's `channels` ([in the patch file](#in-the-patch-file)) has changed in the same way, and the module's width stays as the entry says (not built yet, [#836](https://github.com/brylie/LoomDSP/issues/836)).
- **What opens a patch is one value.** It owns the patch, the texts of the linked items, what the look found, the amounts, and the rate. Only a look that finds the patch within the limits makes it, and it opens only that patch. The app, a patch at start, a restore, and the tools with no window all take it. *Why:* a new way to open cannot forget the rule.
- **What the look found** belongs to the open patch and goes with it. The open that waits and its look belong to the app. The engine's side knows none of it.
- **Audio that loads later,** as after an undo, is compared in the same way, with the look or with what the app wrote.

#### Every way in

| Way | Past a limit |
|---|---|
| Open, Recent, Your patches, an example, a dropped file | Refused. The open patch stays |
| A patch on the command line | Refused. The window starts with an empty patch, and the status bar says why |
| A recovery copy | Refused after Restore. The copy stays, and the message says where it is ([autosave](autosave.md#the-offer-at-start)) |
| A library item, a library part | The [look](#the-look), the count with it added, then refused as [adding](#adding-past-a-limit) |
| Paste, duplicate | The count with no look, as they bring no file name, then refused |
| The control channel, also with a patch on the command line | The same refusals, in the reply ([control channel](control-channel.md#commands)) |
| `--screenshot`, `--dump-ui`, `--measure`, and other app runs with nobody to ask | Refused, with exit code 1 |
| `kudelma render`, `kudelma check` | Refused, with exit code 1. The rate is that of the run, and 48 kHz for `kudelma check`. The look has no time limit. *Why:* a pipe or a link is refused without waiting, and any file tool waits for a disk that does not answer |

- **A run with no window** writes to the terminal which modules are silent at its rate, in the words for [another sample rate](#another-sample-rate). *Why:* a render that leaves audio out says what.
- **A run that the control channel drives,** with a patch at start, waits for the look before its window opens. A patch past a limit, and a look that takes too long, leave it with an empty patch, and the terminal says why, in the words for opening.
- A set list counts its patches when the list is loaded, never between two songs ([#667](https://github.com/brylie/LoomDSP/issues/667)).

#### What a patch can take

Sums of the limits, for audio alone.

| | Memory | Disk |
|---|---|---|
| Looking | The text, and 64 KB of one file. Four such looks at most | 0 |
| Opened | The memory for originals, and the memory for converted audio | 0 |
| After an edit | The same, and one sound that has to be encoded again | One recovery copy, at most the limit of files |
| The player's own loads add | The encoded bytes not yet saved, at most the limit of files. 256 MB for the history and 256 MB for the last copy, and the newest undo step keeps its audio whatever its size. A file that is being loaded: its sound, and its bytes. What saves to the library that wait still hold | One save, at most the limit of files, besides the old files: a Save As keeps the old folder too |

**The old patch's audio goes before the new patch's is decoded.** Two things can hold it longer, each for one patch at most: a recovery copy that is being written, and a load that stops at its next block. A save to the library that waits holds the audio of its sub-patch.

### Adding past a limit

Every way that audio comes in is counted before the patch changes. When the patch would go past a [limit](#limits), nothing changes, and the status bar says why. The focus stays where it was.

| Way in | When it is counted |
|---|---|
| A file that the player loads into a slot | Once it is encoded, before it goes in. The loader is given the room that is left, so a file that is far too large stops while it is read |
| Paste, duplicate | Before the edit |
| A library item | After its [look](#the-look), before it goes in |
| A library part into a slot | After its look, before the swap |
| A part that the slot held before | Never refused: its audio is counted in the patch already |
| **Add member** of a layer or a select | Before the edit |
| Turning **Keep with patch** on | Before the change, as its audio becomes a file. The words are those for adding, after `Cannot keep the audio with the patch: `, such as `Cannot keep the audio with the patch: the patch would hold more than 10 MB of audio`. Not built yet ([#836](https://github.com/brylie/LoomDSP/issues/836)). |
| A change of a wavetable's frame length | Before the change, as its levels change size. The words name the levels: `Cannot change frame length: its levels need about 30 MB, and the patch's audio would need more than 1 GB of memory` ([wavetables](wavetables.md#words)) |
| A choice in a wavetable's Table list | Before the change, for a built-in table that no place plays yet |
| The first place of a patch that plays a built-in table, by any edit, and the first wavetable slot, for Basic | Before the edit, for that table's levels |
| Undo, redo | Before the step. What does not fit is [left out](undo.md#audio-that-does-not-fit), and the step goes on |
| A restore | As [opening](#before-a-patch-opens) |
| A higher rate of the engine | Not refused: audio that does not fit is [silent](#another-sample-rate) |

- **A file that the player loads** is counted as a patch file, once it is encoded, as the limit counts the files that a save writes. *Why not its size on disk:* a WAV file is often about half its size once encoded as FLAC, so its size on disk cannot tell. The words name the room that is left, counted as the limit is: `Could not load "choir.wav": as a patch file it is 7 MB, and the patch has room for 5 MB more. A patch can hold 10 MB of audio.` Encoding stops as soon as the file is larger than that room, so a large file is never encoded whole only to be refused. Its size is then not known, and the words say `as a patch file it is more than 5 MB`. A file that goes past another limit has the words for adding in [the table](#limits).
- **Recording** ([#311](https://github.com/brylie/LoomDSP/issues/311), not built yet) sets the memory of what it records before it starts. That counts as added audio, so a recording never grows past a limit.
- **The amount line** shows the patch's audio, as its limit counts it, against that limit, in two places. [Patch info](patch-metadata.md#patch-info) says `Audio: 3.2 MB of 10 MB` under its fields, and has no line for a patch with no audio. The inspector of a module with an audio slot says `Patch audio: 3.2 MB of 10 MB` under the slot rows, also at `0 MB`. *Why `Patch audio` there:* under a module, `Audio` would read as that module's own. *Why at 0 MB:* the room matters most before the first load. Both are plain text in the quiet colour, with the hover text and screen reader description `The patch's audio, as its limit counts it, and the most a patch can hold.` *Why not "files":* the limit counts what a save would write, which is not always the bytes on disk now ([one count](#one-count)). The line is no live value: the amount changes only with the patch or with what the app learns of a file, and then the inspector is built again anyway. It is counted again only when the patch changed or the app learned more of a file's size, so most messages cost a comparison, also while audio loads.
- **Larger audio** than a patch can hold is for the File streamer (MT-SAMPLE-08 in the [catalogue](../product/module-catalogue.md)), which plays from disk.

### Bits and scale

Audio in memory has 24 bits, as the files do, so a save and an open change nothing. Audio is rounded once, as it is loaded.

| Audio that is loaded | What is kept | Is it exact? |
|---|---|---|
| WAV with 8, 16, or 24 bits, FLAC with up to 24 bits | Scale 1 | Yes |
| WAV or FLAC with more than 24 bits, 32-bit float | 24 bits of its own scale | Only when 24 bits of that scale hold it. Otherwise the error is up to half a step of those 24 bits, or a whole step for a sample of exactly the scale, as below: 138 to 144 dB below the loudest sample, or less for audio whose loudest sample is below 2^-24 |
| Stereo of up to 24 bits, mixed to mono | Scale 1 | Only when the average needs no more than 24 bits: the error is half a step |

- **The scale** says what full scale in the file stands for. It is a power of two from 2^-24 to 2^10. The patch states it, as in `scale: 0.125`, and leaves out 1.
- **Audio that 24 bits hold exactly at scale 1 has scale 1,** also when its file has more bits. Other audio with more than 24 bits has the smallest scale that is not below its loudest sample. Audio quieter than 2^-24 has that scale, and silence has 1.
- **Audio that a patch names** is at the scale the patch states. Its samples are rounded to 24 bits of that, once.
- **Samples are made safe first** ([below](#other-samples)). *Why:* one huge bad sample must not raise the scale and take the bits from the rest.
- **A sample of exactly the scale** becomes the last step below it, as the numbers of a file go from -1 to one step below 1.
- **Only the part that a slot keeps** counts for the scale.
- **A scale in a patch that is none of these** is taken as 1, and the open says so: `Wavetable "Table": the scale of its audio is not valid, so it plays at scale 1`.
- **No noise is added** (dither). *Why:* files of 24 bits stay exact, and a wavetable stays clean.

### Other samples

- A sample that is not a number or is infinite becomes 0, on load and after resampling. `3 bad samples were silenced` says so. *Why:* one such sample can silence a filter for good.
- Other samples are limited to ±1000, and `2 too loud samples were limited` says so. *Why:* that is 60 dB above full scale, so nothing a player meant is lost, and no sum in a filter overflows.
- Samples below 1e-30 become 0, with no message. *Why:* numbers that small cannot be heard and make some processors slow.

## Loading audio into a slot

- The inspector shows each buffer slot that is saved as a row: the label, the length, the channels, and a **Load audio file** button. A slot with a frame length says its frames: `64 frames, mono`. An empty slot says `No audio`. Under the rows is the [amount line](#limits): `Patch audio: 3.2 MB of 10 MB`.
- A slot whose file the patch names says what became of it: `Loading` while it is read, `Missing: a-6-table.1.flac` when it is not there, `Could not read: a-6-table.1.flac` when it is and cannot be read, and `Not loaded: a-6-table.1.flac` when there is not enough memory for it. *Why:* a slot whose file was only moved must not look empty, or the player loads something else over it. Its button can be pressed in all four cases.
- The button opens a file dialog for FLAC and WAV files, in the folder the last audio came from since the app started. Before the first, that is the [last folder](files.md#recent-files-the-last-folder-and-dropping-a-file) of the patch dialogs, or the library folder. A script cannot answer a dialog, so it gets a message and no dialog.
- **What is read:** 1 or 2 channels, from 8 to 384 kHz. FLAC, with up to 32 bits. WAV, as PCM with 8, 16, 24, or 32 bits, or as 32-bit float. What a file is comes from its first bytes, and not from its name. A file the player picks may be reached through a link.
- **A file that a patch names** is FLAC that says how long it is, and is never read through a link. *Why:* the app wrote it, so it need not be anything else, and its length is known before it is read.
- **A FLAC file that the player picks and that does not say how long it is** is counted first, no further than the slot's end or the room left in the patch, whichever comes first. *Why the room:* a file that cannot fit is refused without reading it to its end.
- **What a slot leaves out of a FLAC file** is not said: `kept the first 10.0 s`. *Why:* the length a FLAC file states is only known to be right when all of it is read.
- **Audio that is kept whole is checked whole.** Each frame of a FLAC file has a checksum, and the file has one over all samples, at its end. A slot that keeps the start only, or whole frames only, stops reading there. What it keeps is then checked by the checksums of its frames, and not by the one over all samples. *Why:* a file can be much longer than the slot.
- **A FLAC file that states more frames than its bytes can hold** is refused before memory is taken for them: `the file is incomplete`. The bound is in [audio codecs](audio-codecs.md).
- Loading replaces the slot's contents. It is one undo step, **load audio file into Wavetable**, for every stack copy of the module together.
- Reading, converting, and encoding run off the UI thread, one file at a time. In the app, `audio_data.rs` runs them as background `Work` ([UI layer](ui-layer.md), section 2). Places that name the same file, with the same scale, slice points, and limits of the slot, share one reading, one converting, and the memory. They can be stopped between two blocks of samples, and while the blocks before the samples in a FLAC file are passed over. Audio that the player loads goes into its slot once it is encoded, so a stop leaves nothing behind. Audio keeps playing, and every other edit goes on. While a file the player picked loads, the slot's row says `Loading kick.wav`. Its button keeps the focus, and a press opens no dialog and says `Loading "kick.wav"` again, as a status message.
- A file that a patch names must be as the [look](#what-the-look-found-is-what-opens) found it. Audio that the player loads is [counted](#adding-past-a-limit) before it goes in.
- A file that its slot refuses, or that a bug in the reader stops, is tried once. The rest of the patch's audio still loads.
- Audio that arrives during a drag waits until the drag ends. When the engine's queue is full, it waits for room.
- Audio that arrives after its module was deleted is dropped: `"kick.wav" was not loaded: its module was deleted`. New, Open, and Quit stop the load.
- The status bar says what happened: `Loading "kick.wav"`, then `Loaded "kick.wav" into "Buffer": 1.20 s, stereo`. A file with more than 24 bits adds `, kept as 24 bits`, which is no warning. When the audio was changed on the way in, it says how. A load that fails changes nothing, and says why: `Could not load "kick.wav": it has 6 channels; use mono or stereo`.
- **A screen reader hears these messages** without moving there (WCAG 2.2, SC 4.1.3, Status Messages). Progress and plain success are [spoken info](visual-system.md#status-messages). A load that changed the audio, and one that failed, is a warning. When several files were picked, the result of one stays in front of the next, so a failure is not missed.
- **Stereo into a mono slot** is averaged as it is read, so a load never takes more memory than was counted for it, and the status bar says `mixed to mono`. **Mono into a stereo slot** stays one channel, and plays on both sides.
- **A slot that holds a wavetable** has its own row words in place of `64 frames, mono` and `No audio` above: `64 frames of 2,048, mono` with a file, and `Basic, 4 frames` with nothing loaded. It has a Table list and a Frame length list, and its new table plays once its levels are built ([wavetables](wavetables.md#in-the-inspector)).
- **Slice points** past the end of the audio, or past the 64 a buffer holds, are left out, and the status bar says so: `2 slice points were left out`.
- **Opening a patch** loads its audio in the same way after the patch plays, and encodes nothing, as files hold it. That is no edit: no undo step, and no unsaved mark. A save meanwhile keeps the names of what is not loaded yet. After the opening message the status bar says `Loading audio`, and `Audio loaded` takes its place when all of it is in, unless another message came meanwhile. Otherwise it names what is missing: `Missing audio for "Wavetable": "Song.audio/a-6-table.1.flac"`. It names three at most, and how many more there are: `; and 9 more`. What the status bar said of the patch before, such as data that a save would lose, stays in front. A tool with no window, such as `kudelma render`, loads everything before it starts.
- The waveform widget that draws a buffer is [#288](https://github.com/brylie/LoomDSP/issues/288).
- The inspector has no button that clears a buffer. Clearing one while the patch plays is the writer's, in [#311](https://github.com/brylie/LoomDSP/issues/311).

### Built-in tables only

A patch has no place yet for the rights to an audio file: its author, its licence, and its source (A4b). Until it has, a shipped module's audio slot takes no file. It holds built-in tables only.

- **The slot says so in its spec.** `BufferSpec::files` is false, and the slot is a wavetable slot, as a slot of no files and no built-in tables would hold nothing. The registry refuses `files: false` without the `wavetable` option. Every audio slot of a shipped module has `files: false`, and test modules may take files.
- **Every way in refuses a file.** `misfit`, `SlotData::check`, and `SlotData::fitted` refuse audio and a named file in such a slot: `the slot plays built-in tables only`. So a load, a paste, an undo, and `Controller::set_data` all refuse it. A built-in table goes in, as in any wavetable slot.
- **Load audio file** stays in the slot's row, so the player who looks for it learns why. A press opens no dialog and says, as a warning: `Wavetable "Table" plays built-in tables only, until audio files can state their rights. Choose one in its Table list.`
- **A patch, a library item, or a library part that names a file** in such a slot opens. Its slot plays its built-in table, and the entry is kept as it is and saved again, as data the slot [cannot show](#in-the-patch-file) is. The file is not loaded and takes no room in the [count](#one-count). The message is: `Wavetable "Table": this version loads no audio file here until audio files can state their rights. It plays its built-in table, and saving keeps the file's name`. The [look](#the-look) still checks the file whole, as it checks every file a patch names, because a save copies it.
- **Dropping a file on the window** opens patches only, so no audio goes into a slot that way ([files](files.md#recent-files-the-last-folder-and-dropping-a-file)).
- *Why:* a patch's licence never covers the audio in it, and a player must see what they may do with a sound before they share it. Built-in tables are the program's own, so they need no rights of their own.
- When audio files can state their rights (A4b), these slots take files, and this section goes.

### Whole files

A [restore](autosave.md#audio-in-the-recovery-copy) needs to know that an audio file is whole, before a save may clean up. So do [linked library items](#library-items), before a patch that links them opens, a library item that links them is added, or a library part that links them goes into a slot.

- All of the file is read, as only its end tells that it is whole. It is never loaded.
- **The check runs off the UI thread,** after the [look](#the-look), and stops between two blocks, with New, Open, Quit, and Escape.
- **A restore does not wait for it.** The names, sizes, and times of the files are taken as the player chooses Restore. Until the answer is there, a save cleans up nothing, and the recovered copy stays on disk. *Why then:* a file that another program changes during the look, the question, or the check must not count as this app's.
- **An open, an added item, and a library part wait for it,** only when linked items have audio. The open patch plays and can be edited meanwhile, and the app says `Checking "Song.ron". Press Escape to cancel.`, as spoken info, and [Escape](#escape) stops it. A patch that is given at the start opens after its check too, and the app has an empty patch until then. The warnings of the start are said again beside it. A stored copy that does not load is checked too, as the library may have one that does.
  - **A newer open takes the place of an older open.** New and Quit drop it too. **Items and parts wait in order,** and leave an open alone. A newer choice for a slot drops a part that waits for it: another part, also one that cannot be read, a module, Remove part, or Dissolve slot. New, and an open that goes on, drop all items and parts.
  - **What is dropped is said,** after the message on what was done: `"Song.ron" was not opened.`, `"Choir" was not put in: another choice was made for its slot.`, or one of the two messages below. A Quit that ends the app says nothing, and neither does the same thing asked for again.
  - **A run that the control channel drives, or that measures itself,** waits for the check before its window opens, as its first command or frame must find the patch. It writes `Checking Song.ron` to the terminal first. So it can wait 30 seconds for the look, and 30 more for the check.
  - **They wait at most 30 seconds** for the check. Then they go on, and what was not read by then does not count as whole. A driven run writes to the terminal that it goes on: `"Song.ron": its library items were not checked in 30 seconds. Where that is so, the stored copy is used.` When the check cannot start, it writes `"Song.ron": the check of its library items did not start. The stored copies are used.` *Why:* a disk that does not answer must not change the patch minutes later, in the middle of a set.
  - **An edit during the wait** is asked about with the other unsaved changes, as Open asks [last](#before-a-patch-opens). While a question is open, what is ready waits for its answer. *Why:* nothing behind a question changes. During a drag, an open that has waited goes on only after its end, and so does its question. *Why:* a question that comes up by itself must not take a control out of the player's hand.
  - **A save that writes during the wait,** also one to the library, means that the patch and the items are read again from the start, with a check of their own. *Why:* the player may open the file that the save has just written.
  - An added item and a part wait for a drag to end. An item goes to the level it was added to, also when the player shows another one by then, and that one stays shown. When what they are for is gone, they are dropped: `"Choir" was not added: the place for it is gone`, and for a slot `"Choir" was not put in: its slot is gone`.
  - A file that the check did not see does not count as whole. Neither does one that is gone or changed since its check, or one whose size, rate, channels, bits, or frames differ from what the [look](#the-look) found. *Why:* what opens is loaded against the look, so a file swapped between the look and the check would be silent, while the stored copy plays. Its size and time tell, as the disk gives them when the patch opens, or the item or the part goes in. The window waits for these, so a library that stops answering can hold it there. *Why:* a question can be open for a long time after the check.
- **At most four checks** run at a time, apart from the [looks](#the-look). When four have not ended, as on a disk that does not answer, no file of a fifth counts as whole. A check that was dropped counts until it has stopped, so the fifth of five quick opens may use stored copies.
- All files of one restore, or of all the library items that one patch links, together have the room of one patch: its [limits](#limits) of memory for originals and of files. A file that states more than is left, or more than its bytes can hold, is not read and does not count as whole. This check counts all of the length that a file states, not only what its slot keeps, so it is stricter than opening: a tiny file that states hours can fail the check and still open in its slot. *Why:* a patch can come from anyone, and a small file can state hours. *Why one room:* a patch can name many files.
- Each file is read once, however many places name it.
- A bug in the reader means that the file does not count as whole. It does not end the app.
- **A file that does not count as whole deletes nothing.** After a restore that finds one, a save does not clean up the folder of the song, and all else goes on as usual. A linked library item that has one is not taken, so the patch keeps its stored copy.

## Another sample rate

- A buffer keeps its **original**, at the rate of its file, and what the engine plays, at the engine's rate. When the rates are the same, they are one block of memory. *Why keep the original:* going to another rate and back gives the same samples, and a save loses nothing.
- **Audio that is not empty stays at least one sample long.** *Why:* a click of one sample at 96 kHz is less than half a sample at 44.1 kHz, and must still play.
- The work for one sample is fixed: 128 steps of the filter, at the higher of the two rates. *Why it matters:* the limits on a patch's audio then also limit the time.
- **A slot with a frame length is never resampled.** Its frames are shapes with no rate of their own, so its samples are the same at every engine rate. In a wavetable slot, a frame that is not 2,048 samples long is resized to 2,048 through its spectrum for its levels. That changes no rate, and no harmonic that both lengths hold. It drops the harmonic at the frame's own Nyquist bin, and, from a frame longer than 2,048, every harmonic above 1,023. In a wavetable slot, the original is kept whole, and only a frame of 2,048 reads back its own samples exactly ([wavetables](wavetables.md#levels), rule 4). A wavetable has no converted copy, so it is never silent for a rate.
- **After the engine's rate changes,** sound starts first. Then the status bar says `Converting audio for 44.1 kHz`, each buffer is converted from its original, and `Converted audio for 44.1 kHz` takes their place, unless another message came meanwhile. A buffer is silent until it is converted. A warning, such as that the output device was lost, stays in front of these words.
- A conversion is no edit. Undo steps and the last copy hold audio only as it was loaded. Audio that comes back by undo, redo, or paste is converted then, and is silent for that time, unless a slot with the same limits plays it already. Audio that is silent keeps no converted copy, and a part that is not in use keeps one only for the engine's rate. *Why:* so the memory for converted audio stays within its limit.
- Converted audio past its [limit](#limits) stays silent, also when a patch opens. Which sounds have room is as in [one count](#one-count). The status bar says `Could not convert the audio of "Buffer" for 96 kHz: the patch's audio would need more than 1 GB of memory. It is silent until the rate is lower`, and the slot's row says `1.20 s, stereo, silent at 96 kHz`.

## Library items

- A library item has its own `<name>.audio` folder in the library. Saving an item writes it, as a patch does.
- Inserting an item loads its audio from there. The next save of the patch writes it to the patch's own folder.
- A linked item is compared with its file when a patch opens ([sub-patches](sub-patches.md#linked-library-items)). Names of audio files are left out of the comparison, since every patch has its own. A copy with audio always takes the item's audio, and says nothing when nothing else changed.
- When the item's audio is missing, or is no whole audio file this build reads, or there is [too much to check](#whole-files), the patch keeps its stored copy, with a message. *Why:* the stored copy has its audio, and the next save would lose it.
- Loading audio inside a linked item unlinks it, as any other edit inside it does.

## Reaching the audio thread

Rules for implementers, from ADR-0001 and ADR-0032. The graph holds a `SlotData` for each slot, and shares its `Arc` with the engine.

1. **Curve, pattern, and notes:** a new value is built on the control thread, never larger than its kind's limits, sent to the engine through the command queue, and swapped in at a buffer boundary. The old one goes back on the return queue to be freed on the control thread. A module only reads it, so no copy of it is made on the audio thread.
2. **Buffer that is loaded:** the control thread builds the audio at its own length, and swaps it in as in rule 1. A slot reserves no memory for audio it does not hold (ADR-0060). The control side keeps a handle on the same memory, and lets go of it only after the engine did, so the audio thread never frees it.
3. **Buffer that is recorded into:** its storage is allocated on the control thread at the slot's maximum. The module writes into it on the audio thread, and publishes how much it has written. The control thread reads that for saving and drawing, without locks and without stopping the audio thread.
4. A data change applies at a buffer boundary. *Why:* the same rule as schedule swaps. Block-size invariance (AGENTS.md rule 2) holds because a data change is an edit, like a parameter change from the screen.
5. Same patch, same data, same output (AGENTS.md rule 3).
6. A change of several slots is one batch: all of them change, or none when the queue has no room for all. `Controller::set_data_all` sends it, and the old data comes back to be freed. A wavetable whose levels are not built yet is left out of what reaches the engine, and the old table plays until its levels arrive ([wavetables](wavetables.md), rule 14).

## Undo

**Settled:** undo covers what the player does, not what the engine records.

- Drawing on a curve, editing steps or notes, loading a file, and clearing a buffer are undo steps. One gesture is one step ([undo](undo.md)), named after the module and the slot's label: **change Envelope Shape**.
- Audio a module records live is not an undo step. *Why:* recording is a performance action, like playing a note, and keeping every take would grow memory without limit. A module that wants overdub undo offers it as its own control.
- An editor of drawn data (a curve, notes) makes its edit through `App::set_module_data`. The step grid sends its pattern with `App::send_grid` instead, inside the step that is open, so a press is not settled first.
- Curve, pattern, and notes steps keep the slot before and after. A lanes step keeps only the lane it changed, before and after, because each lane is stored on its own ([lanes](#lanes)).
- Buffer steps keep their audio in memory, shared with the patch. The history may hold up to **256 MB** of audio that neither the patch nor the last copy holds. A step never holds a wavetable's levels: an undo builds them again ([wavetables](wavetables.md#data-and-types)). [Undo: Memory](undo.md#memory) says what is dropped past that, and what the player reads.

## Copies

- **Copy and paste** of a module copies its data. Curves, patterns, notes, and lanes are in the clipboard text. A full Automation module is about 1.6 MB of text. Buffer audio is not: pasting in the same app copies the audio from memory, and pasting into another app gives a silent buffer with a status message ([clipboard](clipboard.md#audio)). *Why:* the clipboard is text ([clipboard](clipboard.md)), and megabytes of audio do not belong there.
- **Stereo copies** of a module share its data (ADR-0020). A stereo buffer is one buffer with two channels.
- **Stack copies and select members** in a sub-patch share the data of their one definition ([sub-patches](sub-patches.md#modes)).
- **Slot swaps** (OQ-21): each part's data stays in the patch, keyed by the part, and comes back when the player swaps back. Data is never converted between parts ([sub-patches](sub-patches.md#slots)).

## Rules

1. **The audio thread never allocates or frees data.** *Why:* AGENTS.md rule 1.
2. **A patch always opens.** The exceptions are [text nested too deep](#in-the-patch-file), a patch file over [64 MB](files.md#when-something-fails), audio past a [limit](#limits), which the app never makes, and a [look](#the-look) that does not end. Data that does not fit is cut, and missing audio plays the slot's default (silence, or a built-in table), with a message. *Why:* a moved file must not lose a set.
3. **Save never deletes what it did not write.** *Why:* the sidecar folder is in the player's files.
4. **Undo is bounded.** *Why:* a long session must not run out of memory.

## Acceptance criteria

Audio from files:

- [x] A module with a buffer slot, loaded from a file, saves to the sidecar folder and reloads with the same samples (`audio_folder/tests.rs`: `audio_comes_back_bit_for_bit`).
- [x] Files are FLAC, with 16 bits when those hold every sample and 24 when not, and audio of every scale comes back bit for bit (`audio_folder/tests.rs`: `a_file_has_the_bits_it_needs`, `every_scale_comes_back`; `kudelma-patch`, `data/tests.rs`: `every_scale_survives_the_graph`; `audio_data/tests.rs`: `loud_audio_keeps_its_scale`).
- [x] A file of up to 24 bits is exact, one with more is rounded once to 24 bits of its own scale, and the status bar says so (`audio_file/decode/tests.rs`: `every_kind_is_read_at_its_level`, `more_than_24_bits_are_rounded`; `audio_data/tests.rs`: `only_a_file_with_more_bits_is_kept_as_24`).
- [x] A scale that audio cannot have is taken as 1, with a message (`a_bad_scale_becomes_one`).
- [x] A file that a patch names is FLAC that says how long it is, and what a file is comes from its first bytes (`the_first_bytes_say_what_a_file_is`).
- [x] A damaged FLAC file is refused when the slot keeps all of it, and is no whole audio file (`a_flac_file_is_whole_or_its_start_is`, `only_a_whole_file_has_audio`).
- [x] Seeing whether files are whole has the room of one patch, reads each file once, reads no frame of a file that states too much, and survives a bug in the reader (`audio_file/check/tests.rs`).
- [x] A FLAC file that states more than its bytes can hold takes no memory for it (`a_claim_past_what_a_file_can_hold_is_refused`; `kudelma-codecs`, `the_smallest_frame_sets_the_bound`).
- [x] No module a player can add takes an audio file: each shipped audio slot is a wavetable slot of built-in tables only (`kudelma-modules`, `tests/module_data.rs`: `no_shipped_module_takes_an_audio_file`). Such a slot refuses audio and a named file, and takes a built-in table (`a_shipped_wavetable_slot_refuses_a_file`). Load audio file there says why and opens no dialog (`kudelma-app`, `audio_data/tests/lfo.rs`: `load_audio_file_says_the_slot_takes_built_in_tables_only`). A patch that names a file there is told, and saving keeps the entry (`kudelma-patch`, `data/inline/tests.rs`: `a_file_in_a_slot_of_built_in_tables_is_kept_and_told`). The registry refuses a slot of no files without the `wavetable` option (`registry/tests.rs`: `the_registry_checks_the_wavetable_option`). A check of whole files has the room of one patch (`audio_file/check/tests.rs`: `the_files_share_one_room`).
- [x] A picked FLAC file that does not say its length loads up to the slot's end, and is counted no further than the room (`a_file_that_does_not_say_its_length_is_counted`, `a_file_that_does_not_say_its_length_is_counted_up_to_the_room`).
- [x] Two copies of a sub-patch, each holding a buffer in a module with the same ID, save to two files and reload with their own samples (`each_place_has_its_own_file`).
- [x] Loading a 48 kHz file into a 44.1 kHz engine resamples it off the audio thread (`audio_file/tests.rs`: `a_file_at_another_rate_is_resampled`).
- [x] A missing sidecar file opens the patch with a silent buffer and a status message; saving writes its name back (`missing_audio_keeps_its_name`, and in the app `a_missing_file_is_said_and_its_name_is_kept`).
- [x] Save removes an unused file it wrote, and leaves a file of another name (`save_deletes_only_what_it_wrote`). A file replaced after the look of an open is never deleted (`audio_folder/tests.rs`: `a_file_replaced_after_the_look_is_never_deleted`).
- [x] A save that fails leaves the earlier patch with its audio (`a_failed_save_changes_nothing`).
- [x] A renamed patch and Save As get a folder of their own (`a_renamed_patch_gets_its_own_folder`).
- [x] A name that could reach another folder is dropped with a message, and data this build does not know is written back unchanged, up to its limits (`kudelma-patch`, `data/tests.rs`).
- [x] A file is read only from its folder, never through a link, and never from something that is no file (`a_named_file_stays_in_its_folder`).
- [x] Samples that are not a number or are infinite become 0, on load and after resampling (`no_sample_is_unsafe`, and `data/buffer/tests.rs` in `kudelma-core`).
- [x] A patch holds 10 MB of files and 1 GB of originals, and what it saves opens whole (`a_full_patch_refuses_audio`, `a_full_patch_refuses_more_audio`, `a_full_patch_comes_back_whole`, `a_patch_saved_at_its_limit_opens_whole`), also after undo and redo (`a_step_never_fills_the_patch_past_its_limit`, `a_step_brings_back_the_audio_that_fits`).
- [x] Loading a file is one undo step; undo restores the earlier audio (`audio_data/tests.rs`: `a_load_is_one_step`).
- [x] Another engine rate converts from the original, and back to the first rate gives the same samples (`audio_data/tests/rate.rs`).
- [x] Undo memory for audio stays under 256 MB, and dropped steps say so (`audio_data/tests/undo.rs`).
- [x] Stack copies share one allocation, and a slot swap and swap back keeps the audio (`kudelma-patch`, `hierarchy/tests/data.rs`).
- [x] A screen reader hears a load, opening a patch, and a copy without its audio, and a failed load stays in front of the next (`audio_data/tests/messages.rs`: `a_screen_reader_hears_a_load`, `opening_says_when_the_audio_is_in`, `a_copy_without_audio_is_a_warning`, `a_failed_load_is_said_beside_the_next`).
- [x] Audio that had no room is tried again once there is more room (`audio_data/tests.rs`: `a_patch_saved_at_its_limit_opens_whole`; `audio_data/tests/rate.rs`: `audio_without_room_says_so_and_is_tried_again`).
- [x] What plays keeps its room in an undo and a group, and the count, the message, the row, and the memory agree. The order decides in an opened patch (`audio_data/tests/rate.rs`: `an_undo_silences_nothing_that_plays`, `a_group_silences_nothing_that_plays`, `the_order_decides_which_sound_of_an_opened_patch_plays`).
- [x] Audio is counted only when some of it changed (`audio_is_counted_when_some_changed`).
- [x] A recovery copy records whether it has all of the audio and whether it has the only copy of some; only a whole copy may clean up the song's folder, and a save that left audio behind deletes nothing (`autosave_tests/audio.rs`: `a_whole_copy_may_clean_up`, `a_copy_without_audio_never_costs_the_song_its_own`, `a_save_that_leaves_audio_behind_deletes_nothing`, `a_save_of_another_patch_keeps_the_only_copy`, `restored_audio_is_copied_once`).
- [x] Data past 4 MB is not read, and a paste, a duplicate, and a library item that would go past it are refused (`kudelma-patch`, `data/tests.rs`: `data_past_the_limit_is_not_read`; `audio_data/tests/clipboard.rs`: `data_past_the_limit_is_refused`).
- [x] No allocation on the audio thread when a buffer is swapped in (`no_alloc.rs` in `kudelma-modules`).

Saving without stopping the window:

- [x] A save of audio that was loaded encodes nothing, and the recovery copy gets the same bytes (`audio_folder/tests.rs`: `a_save_writes_the_bytes_that_are_held`; `audio_data/tests/encoded.rs`: `a_save_writes_what_the_load_encoded`).
- [x] A stop during a load, between two blocks and among the blocks before the samples, leaves nothing behind. Picked audio is in its slot only once it is encoded, also when a save comes during the load (`audio_file/tests.rs`: `a_load_stops_wherever_it_asks`, `a_chosen_file_is_encoded_at_once`; `audio_data/tests/encoded.rs`: `a_stopped_load_leaves_nothing`). The stop in the middle of a file is tested in `kudelma-host-desktop` only, as held work runs whole.
- [x] A save to the same file reads no audio file. A file with the same bytes and another time is the same. A file with the same size, time, and header but other samples is not copied by Save As: the new file goes, and the audio is encoded (`audio_folder/tests.rs`: `a_save_in_place_reads_no_audio`, `a_file_with_a_new_time_is_the_same`, `a_file_that_changed_is_not_copied`; `audio_file/digest/tests.rs`).
- [x] A file of which the slot keeps a part is encoded by Save As, and never copied (`audio_folder/tests.rs`: `a_file_kept_in_part_is_not_copied`).
- [x] A file whose audio the history or the last copy holds is not deleted, and a save after the undo encodes nothing. A later save deletes it (`audio_data/tests/encoded.rs`: `a_file_stays_while_its_audio_may_come_back`, `a_file_stays_for_a_copy_of_before`).
- [x] A save to the library and a recovery copy let no bytes go, and the next save of the patch writes them (`audio_folder/tests.rs`: `a_save_writes_the_bytes_that_are_held`).
- [x] A save that waits: an edit during it is in the file; the mark stays until the write, and an edit after it sets the mark again; a drag is waited for; a second Save joins it, also a Save As of a patch with no name, with no second dialog; Save As takes its place once its file is chosen, and not when its dialog is cancelled, and a waiting Quit goes on after it. Title, current file, and Recent change at the write (`saving/tests.rs`: `a_save_writes_the_patch_as_it_is_at_the_end`, `a_drag_is_waited_for`, `a_second_save_joins_the_first`, `save_as_takes_the_place_of_the_first`, `recent_changes_at_the_write`, `a_screen_reader_hears_a_save`).
- [x] Quit, New, and Open during the wait: Save, Don't Save, Cancel, and Escape do what is said, also on a clean patch, whose title has no mark. A save that fails says what did not happen. A draft that cannot commit stops a waiting Quit and has the focus (`saving/tests.rs`: `what_drops_the_patch_asks_during_the_wait`, `cancel_takes_back_what_waited`, `save_goes_on_after_the_wait`, `a_save_that_fails_says_what_did_not_happen`, `what_has_no_file_waits_too`, `a_draft_typed_during_the_wait`, `a_draft_that_cannot_commit_stops_quit`).
- [x] Don't Save leaves no temporary file and no folder. A Quit then waits for the work, and no longer than 2 seconds (`saving/tests.rs`: `dont_save_leaves_nothing`, `quit_waits_two_seconds_for_what_it_stopped`; `audio_folder/tests/waits.rs`: `work_stops_wherever_it_asks`, `files_that_are_not_used_go`, `a_folder_goes_with_the_last_save_that_stops`, `a_folder_that_goes_is_made_again`, `work_that_panics_leaves_no_folder`). The stop in the middle of a file is tested in `kudelma-host-desktop` only, as held work runs whole.
- [x] A missing file is written again, a changed file is kept, and both are said. An undo or a duplicate during the wait goes round again, and the third round fails the save. No room on the disk fails it, and so does no memory, audio that FLAC cannot hold, or a bug, and no temporary file is left (`saving/tests.rs`: `lost_files_are_said`, `several_lost_files_are_one_sentence`, `the_work_goes_round_twice`, `an_undo_and_a_duplicate_go_round`, `a_patch_that_cannot_be_written_leaves_nothing`, `work_that_panics_fails_the_save`; `audio_folder/tests/waits.rs`: `lost_files_are_said`, `audio_that_flac_cannot_hold_says_so`, `work_that_fails_leaves_nothing`, `a_patch_that_is_not_written_takes_its_audio_back`).
- [x] A Save As to a file that changed or came up since it was chosen fails, and leaves that file (`saving/tests.rs`: `a_save_as_leaves_a_file_that_changed`, `a_save_to_the_library_leaves_a_file_that_changed`). A save to the library leaves what a later save wrote, unless it is asked for again (`an_older_library_save_leaves_a_newer_file`, `a_library_save_asked_for_again_is_newer`).
- [x] Two saves to the library end in the order of the presses. New and Open leave them, a later save of the patch does not wait for them, and Quit does. A second Quit asks, and Quit anyway quits (`saving/tests.rs`: `saves_to_the_library_go_in_order`, `the_library_goes_after_the_patch`, `quit_waits_for_the_library`, `the_question_goes_with_its_reason`, `an_edit_during_a_waiting_quit_asks`, `a_library_save_that_fails_stops_quit`, `the_question_names_what_is_saved`, `another_patch_takes_back_a_waiting_quit`, `a_quit_and_a_checked_open_give_way_to_the_newer`).
- [x] Loads that end during a Save As of a patch that was just opened do not fail it, and their copies are used (`saving/tests.rs`: `loads_of_the_opened_patch_do_not_count`; `audio_folder/tests/waits.rs`: `a_copy_is_used_once_its_audio_is_loaded`, `a_round_for_a_named_file_does_not_count`).
- [x] Two saves to one name: the dialog suggests another, a name picked anyway is asked about, both are written, and a file of another program between the two stays (`saving/tests.rs`: `two_saves_to_one_library_name`, `a_save_as_to_a_library_name_asks`, `a_question_knows_the_file_that_was_written`, `the_credit_question_knows_the_file_that_was_written`; `files/tests.rs`: `save_as_suggests_a_free_name_from_the_patch_name`).
- [x] A file picked in an Open dialog does not stop a save that waits without a question (`saving/tests.rs`: `a_file_picked_during_a_save_asks`).
- [x] A seventeenth save to the library, and a seventeenth command for one save, are refused (`saving/tests.rs`: `at_most_sixteen_saves_to_the_library_wait`; `control/tests.rs`: `at_most_sixteen_commands_wait_for_a_save`).
- [x] The control channel's `save` during a drag fails at once, and the drag can be released. Its `new`, `open`, and `quit` stop a save that a key started (`control/tests.rs`: `the_save_command_fails_during_a_drag`, `the_save_command_answers_when_the_save_has_ended`, `commands_that_drop_the_patch_stop_its_save`, `only_quit_stops_a_save_to_the_library`).
- [x] Opening, restoring, adding a library item, and swapping a library part read whole audio files only off the UI thread (`whole_audio/tests.rs`: `an_open_waits_for_the_check`, `a_patch_at_the_start_waits_for_the_check`, `a_driven_run_starts_with_its_patch`, `a_bad_stored_copy_waits_for_the_check`, `a_bad_stored_copy_with_no_item_does_not_open`, `the_warnings_of_the_start_stay`, `an_open_with_no_audio_waits_for_nothing`, `an_added_item_waits_for_the_check_and_a_drag`, `a_part_waits_for_the_check_and_a_drag`; `autosave_tests/audio.rs`: `a_copy_damaged_before_its_check_may_not_clean_up`; `audio_file/check/tests.rs`: `a_check_stops_between_blocks`, `the_list_is_read_in_the_middle_of_a_file`). The control channel's `open` replies after it (`control/tests.rs`: `the_open_command_answers_after_the_check`).
- [x] An edit during the check of an open is asked about when the patch can open, once, with those from before. A save during the check reads the patch again: the same file, and a linked item that was saved to the library. What is ready waits for a question and for a drag (`whole_audio/tests.rs`: `unsaved_changes_are_asked_about_last`, `a_saved_patch_is_not_asked_about`, `a_save_during_the_check_reads_again`, `an_open_waits_for_a_question`, `an_open_with_no_audio_waits_for_a_question_too`, `an_open_waits_for_a_drag`, `what_is_newer_takes_its_place`, `what_was_found_is_used_once`). An item whose look took too long is read again after a save (`whole_audio/tests/looking.rs`: `an_item_saved_while_its_look_hangs_is_read_again`).
- [x] An open, an added item, and a library part whose check does not end go on after 30 seconds, with the stored copy and its message. What is for a slot or a level that is gone is dropped, and said (`whole_audio/tests.rs`: `a_check_that_does_not_end_is_not_waited_for`, `an_added_item_goes_to_its_level`, `a_part_waits_for_the_check_and_a_drag`, `a_part_is_not_waited_for_either`, `what_is_found_after_the_limit_is_not_used`, `the_limit_takes_what_was_found`, `a_limit_is_for_its_own_check`, `a_driven_run_waits_no_longer_either`, `a_driven_run_says_why_it_goes_on`). A look whose result comes after its 30 seconds is not used, and the deadline of a stage that has ended does not end the next (`whole_audio/tests/looking.rs`: `a_late_look_is_not_used`; `whole_audio/tests.rs`: `a_late_deadline_does_not_end_the_next_stage`).
- [x] A file that goes or changes after its check, as while a question is open, does not count as whole (`whole_audio/tests.rs`: `a_file_changed_since_its_check_is_not_whole`; `audio_file/check/tests.rs`: `a_file_that_changes_is_whole_no_more`). Neither does a file swapped between the look and the check (`opening/tests.rs`: `an_item_swapped_before_the_check_keeps_the_stored_copy`; `audio_file/check/tests.rs`: `a_file_swapped_before_the_check_is_not_whole`). An item or a part that goes in late is autosaved (`whole_audio/tests.rs`: `what_goes_in_late_is_autosaved`).
- [x] A save before the answer of a restore's check deletes nothing. A file that is changed during the check is never deleted. The recovered copy stays until the check ends (`autosave_tests/audio.rs`: `a_save_before_the_check_deletes_nothing`, `a_file_changed_during_the_check_stays`, `the_recovered_copy_stays_until_its_check_ends`; `audio_folder/tests.rs`: `a_restored_patch_cleans_up_after_its_check`).
- [x] A newer open drops an older one, a newer choice for a slot drops a part, items wait in order, and what is dropped is said. Nothing goes in behind a question (`whole_audio/tests.rs`: `what_is_newer_takes_its_place`, `a_newer_choice_for_a_slot_wins`, `items_wait_in_order`, `what_goes_with_its_patch_is_said`, `nothing_goes_in_behind_a_question`).
- [x] The amount line says the patch's audio, as its limit counts it, against that limit, in steps of 0.1 MB rounded up: in patch info when there is audio, and under a module's audio slots also at 0 MB. It moves after a load, and while another load still works. A screen reader hears it with its description (`audio_file/limits/tests.rs`: `amounts_step_by_a_tenth_up`; `audio_data/tests/amount.rs`: `the_audio_line_shows_the_amount_and_the_limit`, `a_module_with_an_audio_slot_shows_the_patch_amount`, `a_screen_reader_hears_the_amount`).
- [x] A fifth check, with four that do not end, finds nothing whole (`whole_audio/tests.rs`: `a_fifth_check_finds_nothing`, `a_fifth_check_of_a_restore_finds_nothing`).
- [x] A name with a direction mark, a zero-width character, U+2028, U+FEFF, or an escape character has none of it in the window, for a screen reader, in a control reply, and on stderr (`whole_audio/tests.rs`: `names_in_messages_hide_nothing`, `the_terminal_hears_of_a_patch_once`; `kudelma-patch`, `data/name/tests.rs`: `a_shown_name_hides_nothing`; `warning/tests.rs`: `linked_items_are_named_with_no_hidden_character`). A long name is cut (`warning/tests.rs`: `long_names_are_cut`; `whole_audio/tests.rs`: `a_long_name_of_an_item_is_cut`).
- [x] A linked item with a panel and audio: both are refreshed together. An undo that leaves audio out, on a patch with a front panel: the panel comes back whole (`whole_audio/tests.rs`: `a_panel_and_audio_of_an_item_come_together`; `audio_data/tests/undo.rs`: `a_step_without_its_audio_brings_the_front_panel_back`).

Sizes and opening. Limits are values that a test makes small, also for the allocator:

- [x] Each limit is one constant, and the words of every refusal come from it. Audio within the limits plays whole when the engine runs at its rate or lower, and past the memory for converted audio a sound is silent. Files that say they hold hours are refused by memory before anything is decoded (`audio_file/limits/tests.rs`: `each_limit_has_its_words`; `audio_file/count/tests.rs`: `audio_within_the_limits_plays_whole_up_to_its_own_rate`; `audio_file/check/tests.rs`: `a_claim_past_the_room_is_not_read`; `opening/tests/large.rs`: `tiny_files_that_state_hours_count_what_their_slots_keep`).
- [x] Nothing of a patch past a limit is decoded, nothing is asked, and the open patch plays on (`whole_audio/tests/refusing.rs`: `each_way_in_refuses`, `the_open_patch_plays_on`).
- [x] [Every way in](#every-way-in) refuses a patch past a limit: Open, Recent, Your patches, an example, and a dropped file (`each_way_in_refuses`).
- [x] A patch past a limit on the command line leaves an empty patch, and the status bar says why (`a_patch_at_the_start_is_refused`).
- [x] A recovery copy past a limit is kept, nothing is asked, and the message says where it is (`autosave_tests/audio.rs`: `a_copy_past_a_limit_is_kept`).
- [x] The control channel's `open` fails past a limit. A driven run with such a patch starts empty, and its terminal says why (`control/tests.rs`: `the_open_command_refuses_too_much_audio`; `refusing.rs`: `a_driven_run_says_why_it_starts_empty`).
- [x] An app run with nobody to ask, `kudelma render`, `kudelma check`, and `kudelma stress` refuse a patch past a limit, with exit code 1. Nothing on the command line changes that. A run names the modules that are silent at its rate (`opening/tests.rs`: `a_measured_run_refuses_a_patch_past_a_limit`, `a_run_with_no_window_refuses_a_patch_past_a_limit`; `kudelma-cli`, `tests/check.rs`: `a_patch_past_a_limit_is_refused`, `src/tests.rs`: `a_run_says_what_is_silent`).
- [x] A patch that names no audio opens with no wait and no `Checking` (`whole_audio/tests.rs`: `an_open_with_no_audio_waits_for_nothing`).
- [x] Escape stops a look and a check of whole files, and says that the patch was not opened. On an open panel, a menu, a field, a selection, MIDI learn, and inside a sub-patch, the first Escape does its own thing and the open goes on. With no open, it drops the item or part asked for last. A Quit that was taken back stays away (`whole_audio/tests/escape.rs`).
- [x] A tiny file can state hours, and counts the memory of what its slot keeps. Files that need more memory than a patch holds are refused before any is decoded (`opening/tests/large.rs`: `tiny_files_that_state_hours_count_what_their_slots_keep`). A count of 0 and one too high take no memory (`a_wrong_number_of_frames_takes_no_memory`).
- [x] A count that is one too low. 4,097 places, and a file named at 100 places. A link, a named pipe, and a folder. A short read of a header (`audio_file/decode/tests.rs`: `a_count_one_too_low_is_refused`; `audio_file/limits/tests.rs`: `a_limit_is_past_with_one_more`; `opening/tests.rs`: `more_files_than_places_are_not_looked_at`; `audio_file/tests.rs`: `a_named_file_stays_in_its_folder`; `audio_file/look/tests.rs`: `a_short_read_goes_on`).
- [x] One count: for each row, the look, the load, and adding give the same amounts. One file with 35 scales, two with other slice points, a stereo file in a mono slot, a file of 25 minutes in a slot of 10 seconds, a slot with a frame length, a part that is not in use, and an unknown module (`kudelma-app`, `audio_data/tests/one_count.rs`: `there_is_one_count`).
- [x] A file of noise at 24 bits, mono and stereo, of 1, 4,095, 4,097, and a million frames, is no larger than the number the count takes for audio without bytes (`audio_file/count/tests.rs`: `the_estimate_is_never_too_small`).
- [x] What is saved at each limit opens again, also audio that has no encoded bytes. A file that comes out larger when it is encoded again fails the save, and nothing is left (`a_patch_saved_at_its_limit_opens_whole`, `a_full_patch_comes_back_whole`; `audio_folder/tests.rs`: `a_lost_file_that_comes_out_too_large_fails_the_save`, `a_save_past_the_limit_changes_nothing`, `a_recovery_copy_does_without_what_goes_past_the_limit`, `a_recovery_copy_counts_what_it_copies_unread`, `a_save_counts_files_that_it_does_not_own`; `saving/tests.rs`: `a_save_of_too_much_audio_says_what_helps`).
- [x] A patch whose audio does not fit at the engine's rate opens with exactly those files silent, and says which. Nothing is asked (`opening/tests.rs`: `audio_without_room_is_silent`, `a_mix_opens_with_what_has_room`; `refusing.rs`: `the_rate_of_the_next_output_counts`).
- [x] One sound that needs 2.3 GB at 192 kHz counts for its original only. A file in 100 places that do not fit counts as one. Adding that does not fit at that rate is refused, and so is adding to an earlier module when a held part that just fits would lose its room. A short sound that still has room is added (`audio_file/count/tests.rs`: `room_goes_in_the_order_of_the_places`, `what_plays_keeps_its_room`; `audio_data/tests/rate.rs`: `a_held_part_keeps_its_room`).
- [x] The rate that counts: 48 kHz with no device at start, the last one when the device was lost, and a new rate between the look and the opening. A device that starts at another rate opens the patch with the rest silent (`whole_audio/tests/refusing.rs`: `no_device_at_start_counts_48_khz`, `a_lost_device_keeps_its_rate`, `the_rate_of_the_next_output_counts`, `a_device_that_starts_at_another_rate_opens_the_rest`).
- [x] A file that is swapped between the look and the load is not decoded, also when it states less. A file that was missing at the look and comes back is not decoded (`audio_file/look/tests.rs`: `only_what_was_seen_is_decoded`; `opening/tests.rs`: `what_was_read_is_what_opens`).
- [x] The value that opens a patch opens no other patch, and the texts of linked items that change after the look are not read (`opening/tests.rs`: `what_was_read_is_what_opens`).
- [x] Opening the same file with unsaved changes and Save opens what was saved, also when a linked item was saved. `Saving "Song.ron", then opening "Choir.ron"` names the file (`whole_audio/tests/asked_last.rs`: `save_writes_and_reads_again`, `a_write_under_the_question_reads_again`; `whole_audio/tests.rs`: `a_save_during_the_check_reads_again`; `saving/tests.rs`: `a_file_picked_during_a_save_asks`, `save_goes_on_after_the_wait`).
- [x] Unsaved changes are asked about after the file is chosen, and the question names both patches. Cancel in each question says that the patch was not opened. An open that fails asks nothing (`whole_audio/tests/asked_last.rs`: `each_way_in_asks_last`, `an_example_from_help_asks_last`, `a_patch_that_cannot_open_asks_nothing`).
- [x] 100 opens in a row leave one that waits, one question, one look in the folder, and bounded memory. The look ends after 30 seconds (fake clock), and with New, a newer open, Quit, and Escape, within one file. A late result is not used (`whole_audio/tests.rs`: `a_hundred_opens_leave_one_that_waits`, `what_is_newer_takes_its_place`, `a_check_that_does_not_end_is_not_waited_for`; `whole_audio/tests/looking.rs`: `a_late_look_is_not_used`; `whole_audio/tests/escape.rs`: `escape_cancels_an_open`).
- [x] Four tries on one folder that hangs, slow or quick after each other, and then a patch that reads no file there opens. Two files opened quickly, and one file twice, open. After a look that ran out of time, an open that reads a file in the folder where it hangs fails at once, until it ends. With looks that hang in four folders, a fifth fails, and four whole-file checks that hang stop no look (`whole_audio/tests/looking.rs`: `a_newer_open_waits_for_a_dropped_look`, `a_look_that_does_not_end_is_not_waited_for`, `a_dropped_look_that_hangs_closes_its_folder`, `a_fifth_look_does_not_start`, `checks_that_hang_stop_no_look`; `whole_audio/looks/tests.rs`).
- [x] A linked item hangs on one drive: a song in the same folder that links nothing opens, and four songs that link it, one after the other, use one look (`whole_audio/tests/looking.rs`: `a_hung_library_closes_only_itself`).
- [x] Three slow items from one library folder all go in. An open goes before the third (`whole_audio/tests/looking.rs`: `three_slow_items_go_in`, `slow_items_all_go_in`).
- [x] A patch that names too many files is refused before any is opened. Items past their number, text, or files keep their stored copies, hide no later item, and are said once. No file larger than 64 MB is read. A pipe is refused at once (`opening/tests.rs`: `more_files_than_places_are_not_looked_at`, `items_past_the_room_keep_their_stored_copies`; `patch_file/tests.rs`: `only_a_regular_file_is_read`; `warning/tests.rs`: `items_that_were_not_read_are_counted`).
- [x] After the check of linked items, the patch counts the items that are taken (`opening/tests.rs`: `a_check_counts_again`).
- [x] A mix of one item that is taken and one stored copy can need more converted audio than the counts of both. It opens with what has room (`a_mix_opens_with_what_has_room`). A nested sub-patch that two stored copies use never counts too little (`a_nested_copy_that_two_use_counts_never_too_little`).
- [x] A linked item that grew past a limit keeps the stored copy, with the message. Two items of which one fits: the first in the patch's order is taken (`opening/tests.rs`: `an_item_that_grew_keeps_the_stored_copy`).
- [x] Each way that audio comes in is refused past a limit, and the patch is unchanged: a loaded file, with the room in its words, a paste, a duplicate, a library item, a library part, and Add member. A part that the slot held before is never refused. The 4,097th place is refused (`audio_data/tests.rs`: `a_full_patch_refuses_more_audio`, `a_member_that_does_not_fit_is_not_added`, and `a_file_larger_on_disk_than_the_limit_counts_as_its_flac` for a file counted as FLAC, also in `audio_file/tests.rs`: `a_chosen_file_counts_as_its_flac`; `clipboard.rs`: `a_copy_past_the_limits_is_refused`; `whole_audio/tests/adding.rs`: `a_library_item_past_a_limit_is_not_added`, `a_library_part_past_a_limit_is_not_put_in`; `audio_file/limits/tests.rs`: `a_limit_is_past_with_one_more`).
- [x] Opening a patch while a recovery copy of the old one is written: the old patch's audio is let go when the copy is done (a weak handle), and the memory of a patch that opens stays within what was counted (counting allocator) (`autosave_tests/audio.rs`: `a_copy_that_is_written_lets_its_audio_go`; `kudelma-host-desktop`, `tests/memory.rs`: `opening_takes_what_was_counted`).
- [ ] `Checking "Choir.ron". Press Escape to cancel.` and the result are heard. By hand, with VoiceOver and NVDA, also for Escape during the wait (Manual QA).
- [x] New, Open, and Quit stop decoding, converting, and encoding within one block (`audio_file/decode/tests.rs`: `reading_is_bounded_and_can_stop`; `kudelma-core`, `data/buffer/tests.rs`: `a_conversion_stops_when_asked`; `audio_folder/encoded/tests.rs`: `encoding_stops_between_chunks`; `audio_folder/tests/waits.rs`: `work_stops_wherever_it_asks`; `audio_data/tests.rs`: `a_new_patch_drops_a_load`).

Curves, patterns, chords, notes, and the clipboard:

- [x] Curves, patterns, and notes round-trip through the patch file, and slots at their default are not written (`kudelma-patch`, `data/inline/tests.rs`: `curves_and_patterns_survive_the_file`, `notes_survive_the_file`, `defaults_are_not_written`, `numbers_are_exact`).
- [x] A pattern with more steps than its slot holds, and a clip with more than 1,024 notes, are cut on load with a message (`data_is_cut_to_its_slot_with_a_message`, `notes_are_cut_with_a_message`), also in a sub-patch and in a part that a slot holds (`held_parts_and_sub_patches_are_cut_too`). One message names three at most (`many_issues_are_one_message`). A paste, a library item, and a library part are cut and told too (`audio_data/tests/clipboard.rs`: `every_cut_is_said`), and a linked item once (`refresh_cuts_an_item_once`, `refresh_says_once_that_data_became_the_default`).
- [x] A curve cut to its slot keeps its markers on their points and a jump in the centre, an odd curve is not changed, and a curve of fewer than 2 points becomes the slot's default (`kudelma-core`, `data/curve/tests.rs`: `markers_move_with_their_points`, `a_jump_in_the_centre_stays`, `an_odd_curve_is_not_changed`; `data/tests.rs`: `a_short_curve_becomes_the_default`).
- [x] A chord lane keeps a Rest apart from an empty step, through the file and through edits (`kudelma-patch`, `data/inline/tests.rs`: `a_rest_survives_the_file`; `kudelma-core`, `data/pattern/tests.rs`: `a_rest_is_kept_apart_from_an_empty_step`).
- [x] Data that a slot cannot show, and chords this build does not know, are told when the patch opens (`data_that_cannot_be_shown_is_told`).
- [x] The values of a patch take no more memory than their room (`values_take_no_more_than_their_room`, `a_patch_past_the_room_for_values_opens_whole`).
- [x] A later shape of a kind, an unknown chord, and data in an unknown module are written back as they were (`unknown_shapes_are_kept_as_text`, `unknown_chords_stay`, `an_unknown_module_keeps_its_text`).
- [x] Curves, patterns, and notes are never dropped because there are too many, and a patch that could not be opened again is not saved (`known_data_has_no_limit_of_its_own`, `a_patch_full_of_clips_opens_whole`; `kudelma-app`, `patch_file/tests.rs`: `what_could_not_be_opened_again_is_not_saved`; `autosave_tests/audio.rs`: `a_patch_that_is_too_large_is_not_saved`).
- [x] A module reads its curves, patterns, chords, and notes, with the same result at block sizes 1, 77, and 512, and a change is heard at the next block (`kudelma-modules`, `tests/module_data.rs`).
- [x] The events of a clip follow [the rules](#notes): the order on one frame, the hold across the loop, a note as long as the loop, and an end after a later start of its pitch. A step back, a jump, a full list, and a new clip leave no note on (`kudelma-core`, `data/notes/player/tests.rs`; `tests/module_data.rs`).
- [x] A clip played backward has the same notes in the same places as played forward, a note sounds on where the direction turns, and a jump into a note plays what is left of it (`data/notes/player/tests.rs`: `backward_is_the_mirror_of_forward`, `a_note_sounds_on_where_the_direction_turns`, `a_jump_starts_a_note_in_its_middle`, `a_note_from_a_loop_that_never_played_is_silent`, `a_start_inside_a_note_plays_the_rest_of_it`, `a_pitch_held_on_both_sides_sounds_on`; `tests/module_data.rs`: `a_module_plays_notes_backward`).
- [x] A slot of notes can start with notes in it, and a clip that was emptied stays empty, also in a saved patch (`data/tests.rs`: `a_clip_can_start_with_notes`; `kudelma-patch`, `data/inline/tests.rs`: `an_emptied_clip_stays_empty`).
- [x] No allocation on the audio thread when curves, patterns, or notes are swapped in and read (`no_alloc.rs` in `kudelma-modules`: `curves_and_patterns_never_allocate`, `notes_never_allocate`).
- [x] A change of drawn data is one undo step, named for its slot, and so is a whole gesture (`audio_data/tests/drawn.rs`).
- [x] Pasting a module copies its curves, patterns, chords, and notes; pasting a buffer module in the same app copies its audio, also after a rate change and in a held part that is never saved (`audio_data/tests/clipboard.rs`, `audio_data/tests/rate.rs`).
- [x] Stack copies share one curve, pattern, and clip, and a slot swap and swap back restores the first part's pattern (`kudelma-patch`, `hierarchy/tests/data.rs`).
- [x] One step-grid gesture is one undo step: a paint, a drag, an Alt-draw, and a double-click, also while the engine is busy (`kudelma-app`, `grid_edits/tests.rs`: `the_window_s_double_click_is_one_step` through the `Ui` harness, `a_drag_sends_once_per_frame`, `a_click_waits_for_room`).

Recording:

- [ ] A module that records into a buffer during playback saves what it recorded; recording is not an undo step (test). This waits for the first module that records, and is part of [#311](https://github.com/brylie/LoomDSP/issues/311)'s done-when.

## Out of scope

- A single-file bundle (zip) for patches with audio. Leaning: an "export as zip" command later, if players ask.
- Converting data between kinds or between parts.
- Editing audio (cut, fade, normalise). The waveform widget only sets markers.
- The modules that read notes, and their editor: [Note Cycle](note-cycle.md), [Phrase Sequencer](phrase-sequencer.md), and the [note editor](note-editor.md). The Chord Sequencer and its picker are in [P2 modules](p2-modules.md#chord-sequencer-mt-seq-07).
