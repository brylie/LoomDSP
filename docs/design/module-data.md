# Module Data Specification

How modules keep data beyond parameters (curves, patterns, and audio), how it is saved with a patch, how it reaches the audio thread, and how undo treats it.

- **Kind:** living specification.
- **Status:** Agreed. Audio that is loaded from a file is built: its slots, its files, undo, and recovery. No built-in module uses it yet: the first is the Buffer module ([#836](https://github.com/brylie/LoomDSP/issues/836)) or the wavetable reader (FR-LIB-02). How audio files are written, and their sizes, hold for the test module only. Curve and pattern data, the [notes and chords](#room-for-notes-and-chords) kinds, recording, and audio on the clipboard are not built. The choices marked "Settled" were made with the maintainer on 2026-11-01 and 2026-12-03.
- **Decision behind it:** [ADR-0032](../adr/0032-module-data-in-typed-slots.md) (typed slots, sidecar audio, swap and return). [ADR-0060](../adr/0060-loaded-audio-keeps-its-original.md) (what a loaded buffer keeps and reserves, and the resampler). [ADR-0024](../adr/0024-widgets-follow-the-kind-of-value.md) for the three data kinds and their editors.
- **Use case and requirements:** FR-LIB-19, FR-LIB-02 (wavetable reader), FR-ENCAP-08. Settles OQ-17.
- **Builds on:** [Panel widgets: data kinds](panel-widgets.md#data-kinds) (what each kind holds and its limits), [Undo](undo.md), [Open, Save, and Save As](files.md), [Autosave](autosave.md), [Copy, paste, and duplicate](clipboard.md), [Stereo cables](stereo.md), [Pure DSP algorithms](dsp-algorithms.md) (the resampler).
- **Background:** [Audio in a patch](../learn/audio-in-patches.md).
- **Prior art:** DAWs keep audio in a project folder next to the project file. Named only to explain the convention.
- **Issues:** [#50](https://github.com/brylie/LoomDSP/issues/50). Users of the data: [#281](https://github.com/brylie/LoomDSP/issues/281) (curve), [#287](https://github.com/brylie/LoomDSP/issues/287) (pattern), [#288](https://github.com/brylie/LoomDSP/issues/288) (buffer and waveform). The [polyphony](polyphony.md) specification ([#665](https://github.com/brylie/LoomDSP/issues/665)) asked for [room for notes and chords](#room-for-notes-and-chords).
- **Code:** in `loom-core`, `descriptor/data.rs` (slots), `data.rs` and `data/buffer.rs` (what a slot holds), `controller/data.rs`, and the swap in `engine.rs`; `resample.rs` in `loom-dsp`; `data.rs` and `data/name.rs` in `loom-patch` (the patch file, and the names); `audio_file.rs` and `audio_folder.rs` in `loom-host-desktop` (reading and writing files); `audio_data.rs` and `undo/audio.rs` in `loom-app`. The module `test.data` reads buffer slots for the tests.

## Goal

> I draw an LFO shape, program a 16-step pattern, and load a wavetable. I save, close, and reopen: all three are back. I undo my last step edit and only that step changes. I record a loop into a buffer during a set, save, and the loop is there next time.

## Data slots

A module declares data slots in its descriptor, next to its parameters.

| Field | Meaning |
|---|---|
| `name` | Stable ID within the module, like a parameter name. |
| `label`, `description` | Text, as for ports and parameters (ADR-0016). |
| `kind` | Curve, pattern, or buffer, with the options of [Panel widgets: data kinds](panel-widgets.md#data-kinds): wrap and symmetry for a curve; lane count, step count, and gate or value lanes for a pattern; channels, maximum length in seconds, and frame length for a buffer. |
| `saved` | Whether the slot is written with the patch. **Settled:** each slot decides. A loaded or drawn slot is normally saved; a scratch buffer can be declared never saved. |
| `default` | What the slot holds in a new module. |

- A module declares at most 8 slots.
- The registry refuses two slots with one name, a name that is not a plain ID (lowercase ASCII letters, digits, and `_`), and limits that make no sense: a buffer with no length or more than 2 channels. Port and parameter names are not checked by this rule.
- A widget bound to a slot of another kind is refused too (ADR-0024). Each widget brings that check: the curve editor ([#281](https://github.com/brylie/LoomDSP/issues/281)), the step grid ([#287](https://github.com/brylie/LoomDSP/issues/287)), and the waveform ([#288](https://github.com/brylie/LoomDSP/issues/288)).
- A new module starts with each slot's default: a straight curve from (0, 0) to (1, 1), an empty pattern, or a silent buffer.
- The Buffer module (MT-SAMPLE-01) gets a **Keep with patch** setting, on by default, that sets its slot's `saved` ([#836](https://github.com/brylie/LoomDSP/issues/836)).
- The module gets its own data from the engine with `PortIo::buffer`, beside its ports. It is lent for one call, and never changes during it. Nothing in the descriptor names another module, so storage belongs to one module. *Why:* sharing between modules needs rules for who owns and who writes; #836 settles them.

## In the patch file

Curve and pattern data are written inline, under the module. The module IDs below are examples:

```ron
PatchModule(id: 4, kind: "loom.seq.lanes@1", data: {
    "pattern": Pattern(lanes: [
        Gates(steps: 16, on: [0, 4, 8, 12], chance: {6: 0.5}, repeat: {12: 2}, accent: [0, 8]),
        Values(steps: 16, values: [0.0, 0.25, 0.5, 0.25, /* ... */]),
    ]),
}),
PatchModule(id: 5, kind: "loom.mod.curve@1", data: {
    "shape": Curve(points: [(0.0, 0.0, 0.0), (0.5, 1.0, -0.3), (1.0, 0.0, 0.0)], markers: {}),
}),
PatchModule(id: 6, kind: "loom.osc.wavetable@1", data: {
    "table": Buffer(file: "Song.audio/a-6-table.1.wav", frame_length: Some(2048)),
}),
```

- Step attributes are written only where they differ from their defaults (chance 1, repeat 1, no accent).
- A slot that still has its default is not written. *Why:* patches stay short, and the example patches do not change when a module gains a slot.
- What a slot with `saved: false` holds is never written, and neither is audio that has no file yet.
- `frame_length` and `slices` are left out at their defaults. `slices` are frame numbers in the file.
- A part that a slot holds and does not play has the same `data` map ([sub-patches](sub-patches.md#slots)).
- **Data this build does not know** (a later kind, an unknown slot, or an unknown module) is kept as the patch's own text and written back exactly as it was, comments too, up to 256 KB per slot. The data of all slots in one patch file, known or not, has room for 4 MB of text. The shortest entries go first, so audio, which is only a file name there, stays. What is past that is dropped unread, and a message says that saving the patch loses it. The patch still opens. *Why:* opening a patch in an older build and saving it must not lose work. *Why a limit:* reading an entry goes over its text several times, and every save and every autosave writes all of it. The limit of 64 MB for a whole patch file is [another one](files.md#when-something-fails).
- **Adding past 4 MB is refused.** A paste, a duplicate, a library item, a library part in a slot, or a new member that would take the patch past it changes nothing, and the status bar says why: `Cannot paste: the patch would hold more than 4 MB of data that this version does not know`. A save and an autosave never refuse. *Why:* the app must not save what it drops at the next open.
  - **Two exceptions** can pass it: unlinking a tile that other tiles share, and a library item that grew. The next open then drops the longest entries, which are data from a newer version, with the message above.
  - A patch within a few hundred bytes of 4 MB can be saved slightly past it: audio with no file name yet counts for less than its name takes, and a longer name on Save As adds bytes.
- **A new file name** in such text changes only the name. Text where the name is not exactly once, or that would be longer than 256 KB, keeps the old name when this build does not know it. A buffer this build does know gets its new name all the same, and loses its comments.
- **Audio for a slot that this build never saves** is kept in the same way. The slot starts empty, the patch keeps the name of the file, and the file stays. Audio that a module puts in the slot plays, but does not replace the name, so it is gone after an undo or a change inside its sub-patch. *Why:* that audio is lost with the session anyway, and the file is not.
- **Data nested too deep** refuses the whole file, as anything else that deep in a patch does. *Why:* the reader of the patch format goes 128 levels deep, counted from the start of the file.
- A value that does not fit the slot (too many points, a step past the end) is cut to fit when loading, and the status bar says so. *Why:* a patch must always open.
- Each kind is one variant of one tagged enum (`Curve`, `Pattern`, `Buffer`), and each pattern lane is one variant of another (`Gates`, `Values`). *Why:* a new kind or a new lane kind is then a new variant, which old patches never contain, so adding one is not a format change. [Room for notes and chords](#room-for-notes-and-chords) relies on this.

### Room for notes and chords

**Settled** with the maintainer on 2026-11-06, from the [polyphony](polyphony.md) specification. Two things are reserved for M3, so that adding them later is a new variant and not a format change. Neither is built or agreed in detail here: the fields below show the shape, and their exact rules come with the modules that use them.

- **A Notes kind.** A clip of notes, as the Note cycle (MT-ARR-01) and the piano roll (MT-SEQ-03) store it. Each note has a pitch (0.1 per octave, as on a cable), a start and a length in beats, a velocity from 0 to 1, and a chance from 0 to 1 that it plays (default 1). Expression that changes over a note's length (pressure, slide) is an open point for M3. The kind has a fixed capacity, as the others do, so a clip is built on the control thread and swapped in whole.
- **A Chords lane** in a pattern, beside `Gates` and `Values`. Each step holds a chord written as a root and a shape, where the root is a note name or a step of the patch scale ([scale and tuning](scale-and-tuning.md)), and a voicing: an inversion and an octave spread. The lane stores the symbol. The Chord module (MT-NOTE-02) turns it into pitches when the patch plays, so a step written as a scale step follows a scale change ([polyphony: chords](polyphony.md#chords)).

```ron
PatchModule(id: 8, kind: "loom.arr.notecycle@1", data: {
    "clip": Notes(length_bars: 4, notes: [
        Note(pitch: 0.0, start: 0.0, length: 1.0, velocity: 0.8),
        Note(pitch: 0.4, start: 0.5, length: 2.0, velocity: 0.6, chance: 0.5),
    ]),
}),
PatchModule(id: 9, kind: "loom.seq.lanes@1", data: {
    "pattern": Pattern(lanes: [
        Chords(steps: 8, chords: {0: Chord(root: Name("C"), shape: "major"), 7: Chord(root: Degree(5), shape: "7", inversion: 1)}),
    ]),
}),
```

*Why reserve now:* the polyphony specification follows a chord sequencer and a note cycle end to end, and both store notes. Settling that they fit the `data` map, and how, before slice 1 ships means slice 1's format does not move when M3 adds them. *Why not build now:* their editors and readers are M3 modules, and a kind nobody reads cannot be tested.

## Buffer data

**Settled:** audio is saved in a sidecar folder next to the patch.

### Names

- The folder has the patch file's name without `.ron`, and `.audio`: `Song.ron` has `Song.audio`. A patch with no saved audio has no folder. In a name that some system does not accept, each unusable character is written as `_`, and a long name is cut. Such a name ends in `~` and a hash of 16 hexadecimal digits of the whole file name (FNV-1a, 64 bits), and so does that of a patch file that does not end in `.ron`, or whose name ends like that itself. *Why the hash:* two patches never share a folder, so a save never deletes another patch's audio.
- A file is named `a-<where>-<slot>.<n>.wav`. `<where>` is the module's ID. Inside a sub-patch it is the [definition's key](sub-patches.md#patch-file), `.`, and the ID. For a part that a slot holds, it is the slot's ID with `.held.` and the part's module kind after it. Examples: `a-6-table.1.wav`, `a-voice.3-table.2.wav`, `a-9.held.test%2Edata%401-table.4.wav`.
- Everything but ASCII letters and digits is written as `%` and two hexadecimal digits. When `<where>-<slot>` is longer than 120 bytes, its first 60 bytes are kept, then `~` and a hash of 16 hexadecimal digits of the whole (FNV-1a, 64 bits).
- `<n>` is a whole number from 1 to 1,000,000: one more than the highest in the folder, or else the first whose name is free. A higher number in a name counts for nothing. *Why a number:* changed audio never replaces a file that the saved patch still names. *Why a highest:* a file that a stranger put in a shared folder cannot stop a save.
- A folder that the disk finds by another letter case, or another Unicode spelling, is the same folder. It keeps its name on disk, and the patch names it that way. *Why:* another system may tell the two apart.
- Names in the patch are relative to the patch file, so the patch and its folder can move together. A name is one folder that ends in `.audio`, and one file in it that ends in `.wav`. A folder may have any plain name, in any language, with none of `/ \ : * ? " < > |`, and no control or invisible character. It is checked when the patch is read, and again before every read, write, copy, and delete. A name that is not allowed is dropped with a message and never written back. *Why:* a patch can come from anyone, and must not reach other files.

*Why `<where>`:* module IDs are unique only inside one definition, and every tile has its own definition, so two copies of a sub-patch must not write the same file. *Why `a-` and the encoding:* the name is never one that a system reserves, and a player's own file is not taken for ours.

### Saving

- Files are 32-bit float WAV, mono or stereo as the slot holds, **at the audio's own sample rate**: the rate of the file it was loaded from. *Why:* a save loses nothing, whatever rate the engine runs at, and every audio editor reads the files.
- **Save** writes every buffer that is not yet in the patch's own folder, and leaves the rest. So the first save of a renamed or copied patch gives it a folder of its own.
- The order is: new audio, the patch, then the files the patch no longer uses are deleted. Every file is written under a temporary name, then renamed. A save waits until the new audio is on the disk before it writes the patch, and until the patch is before it deletes anything, so a power cut never leaves a patch without its audio. A disk that has no such wait, as some network ones, gives no such promise. A save that fails deletes the audio it wrote, and the earlier patch still has its audio.
- **Clean-up** deletes a file only when all of these hold: it is a regular file directly in the patch's own folder; its name follows the pattern; this session wrote it, or the patch used it when it was opened; and its size and time are as they were then. The folder goes when it is empty. *Why:* a player's own files in that folder are never deleted. A save that left a file behind deletes nothing: the file that nothing names now may hold the only copy.
- A file that the undo history needs stays until the history lets it go ([undo](undo.md#memory)).
- **Save As** writes a new folder for the new name. The old folder is left as it was.
- **A link or another file in the folder's place** refuses the save before anything is written.
- **A missing file** keeps its name in the patch. *Why:* a file that was only moved can be put back.
- **A file that is there but cannot be read** stays where it is when the patch is saved in its place. When the patch goes to another folder, the file is copied byte for byte under a new name, up to 512 MB for one file and 1 GB for one save. Each save counts from zero. When it cannot be copied, the patch keeps the name, and the status bar says which and why: `saved /home/ana/Copy.ron. Song.audio/a.wav was not copied: it is larger than 512 MB`. The other reasons are `this save would copy more than 1 GB`, `this version cannot rename it` (it is in text this build does not know), and why the file could not be read or the copy could not be written. This holds for unknown modules, unknown slots, and held parts too.
- **A crash during a save** may leave audio files that no patch names, and a hidden file whose name is `.`, 16 hexadecimal digits, and `.tmp`. The patch's own temporary file, such as `.Song.ron.<number>.tmp`, may remain too. They are never deleted. *Why:* the next session did not write them and cannot tell them from the player's.
- **A copy of a patch file, made in the file manager,** shares the first one's folder until its first save.
- **A recovery copy** has the same folder beside it ([autosave](autosave.md#audio-in-the-recovery-copy)).

### Limits

| Limit | Value | What happens past it |
|---|---|---|
| Length of one slot | The module's own ([panel widgets](panel-widgets.md#data-kinds)), and 256 frames for a slot with a frame length | The start is kept, and the status bar says so: `kept the first 10.0 s of 42.3 s`, `kept the first 256 frames of 300` |
| Memory for one file as it is read | 512 MB | The start is kept, as above |
| Audio in one patch | 30 minutes | `Could not load kick.wav: the patch would hold more than 30 minutes of audio` |
| Memory for the audio of one patch | 1 GB, for the originals and what the engine plays | `Could not load kick.wav: the patch would hold more than 1 GB of audio` |

- **Minutes** count each place that a file would be written for: every module at every level, and every held part. A stack's copies are one place, as they share their definition. Stereo counts once. The length is that of the original, so it does not change with the engine's rate. *Why:* what one machine can save, every machine opens whole.
- **Memory** counts each audio once, however many places share it.
- Loading, opening, and inserting a library item use the same limits. **Undo and redo** are refused when they would leave more than a limit, and more than there is now: `Cannot undo delete Wavetable: the patch would hold more than 30 minutes of audio`. Nothing changes, and the step stays. *Why:* an undo mostly goes back to a patch that was within the limits. But it may not, when other audio was dropped for [memory](undo.md#memory) or a file took the room meanwhile. When a patch that is opened goes past one, the audio that does not fit is not loaded, with a message, and keeps its name: `Audio not loaded for "Wavetable": Song.audio/a-6-table.1.wav (the patch would hold more than 30 minutes of audio)`.
- Audio that had no room is tried again once other audio leaves the patch. A second failure of the same audio is not said again.

### Other samples

- A sample that is not a number or is infinite becomes 0, on load and after resampling. `3 bad samples were silenced` says so. *Why:* one such sample can silence a filter for good.
- Other samples are limited to ±1000, and `2 too loud samples were limited` says so. *Why:* that is 60 dB above full scale, so nothing a player meant is lost, and no sum in a filter overflows.
- Samples below 1e-30 become 0, with no message. *Why:* numbers that small cannot be heard and make some processors slow.

## Loading audio into a slot

- The inspector shows each buffer slot that is saved as a row: the label, the length, the channels, and a **Load audio file** button. A slot with a frame length says its frames: `64 frames, mono`. An empty slot says `No audio`.
- A slot whose file the patch names says what became of it: `Loading` while it is read, `Missing: a-6-table.1.wav` when it is not there, `Could not read: a-6-table.1.wav` when it is and cannot be read, and `Not loaded: a-6-table.1.wav` when there is no room for it. *Why:* a slot whose file was only moved must not look empty, or the player loads something else over it. Its button can be pressed in all four cases.
- The button opens a file dialog for WAV files, in the folder the last audio came from since the app started. Before the first, that is the [last folder](files.md#recent-files-the-last-folder-and-dropping-a-file) of the patch dialogs, or the library folder. A script cannot answer a dialog, so it gets a message and no dialog.
- **What is read:** WAV with 1 or 2 channels, from 8 to 384 kHz, as PCM with 8, 16, 24, or 32 bits, or as 32-bit float. A file the player picks may be reached through a link. A file that a patch names may not.
- Loading replaces the slot's contents. It is one undo step, **load audio file into Wavetable**, for every stack copy of the module together.
- Reading and converting run off the UI thread, one file at a time. Audio keeps playing, and every other edit goes on. While a file the player picked loads, the slot's row says `Loading kick.wav`. Its button keeps the focus, and a press opens no dialog and says `Loading kick.wav` again.
- A file that its slot refuses, or that a bug in the reader stops, is tried once. The rest of the patch's audio still loads.
- Audio that arrives during a drag waits until the drag ends. When the engine's queue is full, it waits for room.
- Audio that arrives after its module was deleted is dropped: `kick.wav was not loaded: its module was deleted`. New, Open, and Quit stop the load.
- The status bar says what happened: `Loading kick.wav`, then `Loaded kick.wav into Wavetable: 1.20 s, stereo`. When the audio was changed on the way in, it says how. A load that fails changes nothing, and says why: `Could not load kick.wav: it has 6 channels; use mono or stereo`.
- **A screen reader hears these messages** without moving there (WCAG 2.2, SC 4.1.3, Status Messages). Progress and plain success are [spoken info](visual-system.md#status-messages). A load that changed the audio, and one that failed, is a warning. When several files were picked, the result of one stays in front of the next, so a failure is not missed.
- **Stereo into a mono slot** is averaged as it is read, so a load never takes more memory than was counted for it, and the status bar says `mixed to mono`. **Mono into a stereo slot** stays one channel, and plays on both sides.
- **Slice points** past the end of the audio, or past the 64 a buffer holds, are left out, and the status bar says so: `2 slice points were left out`.
- **Opening a patch** loads its audio in the same way after the patch plays. That is no edit: no undo step, and no unsaved mark. A save meanwhile keeps the names of what is not loaded yet. After the opening message the status bar says `Loading audio`, and `Audio loaded` takes its place when all of it is in, unless another message came meanwhile. Otherwise it names what is missing: `Missing audio for "Wavetable": Song.audio/a-6-table.1.wav`. It names three at most, and how many more there are: `; and 9 more`. What the status bar said of the patch before, such as data that a save would lose, stays in front. A tool with no window, such as `loom render`, loads everything before it starts.
- The waveform widget that draws a buffer is [#288](https://github.com/brylie/LoomDSP/issues/288).
- The inspector has no button that clears a buffer. Clearing one while the patch plays is the writer's, in [#311](https://github.com/brylie/LoomDSP/issues/311).

## Another sample rate

- A buffer keeps its **original**, at the rate of its file, and what the engine plays, at the engine's rate. When the rates are the same, they are one block of memory. *Why keep the original:* going to another rate and back gives the same samples, and a save loses nothing.
- **Audio that is not empty stays at least one sample long.** *Why:* a click of one sample at 96 kHz is less than half a sample at 44.1 kHz, and must still play.
- The work for one sample is fixed: 128 steps of the filter, at the higher of the two rates. *Why it matters:* the limits on a patch's audio then also limit the time.
- **A slot with a frame length is never resampled.** Its frames are shapes with no rate of their own, so its samples are the same at every engine rate.
- **After the engine's rate changes,** sound starts first. Then the status bar says `Converting audio for 44.1 kHz`, each buffer is converted from its original, and `Converted audio for 44.1 kHz` takes their place, unless another message came meanwhile. A buffer is silent until it is converted. A warning, such as that the output device was lost, stays in front of these words.
- A conversion is no edit. Undo steps hold the same audio and use the converted one. Audio that comes back by undo or redo during or after the change is converted too.
- Audio that goes past 1 GB at the new rate stays silent. The status bar says `Could not convert the audio of Wavetable for 96 kHz: the patch would hold more than 1 GB of audio`, and the slot's row says `1.20 s, stereo, silent at 96 kHz`.

## Library items

- A library item has its own `<name>.audio` folder in the library. Saving an item writes it, as a patch does.
- Inserting an item loads its audio from there. The next save of the patch writes it to the patch's own folder.
- A linked item is compared with its file when a patch opens ([sub-patches](sub-patches.md#linked-library-items)). Names of audio files are left out of the comparison, since every patch has its own. A copy with audio always takes the item's audio, and says nothing when nothing else changed.
- When the item's audio is missing, or is no whole audio file this build reads, the patch keeps its stored copy, with a message. *Why:* the stored copy has its audio, and the next save would lose it.
- Loading audio inside a linked item unlinks it, as any other edit inside it does.

## Reaching the audio thread

Rules for implementers, from ADR-0001 and ADR-0032.

1. **Curve and pattern:** a new value is built on the control thread in a fixed-capacity box, sent to the engine through the command queue, and swapped in at a buffer boundary. The old box goes back on the return queue to be freed on the control thread.
2. **Buffer that is loaded:** the control thread builds the audio at its own length, and swaps it in as in rule 1. A slot reserves no memory for audio it does not hold (ADR-0060). The control side keeps a handle on the same memory, and lets go of it only after the engine did, so the audio thread never frees it.
3. **Buffer that is recorded into:** its storage is allocated on the control thread at the slot's maximum. The module writes into it on the audio thread, and publishes how much it has written. The control thread reads that for saving and drawing, without locks and without stopping the audio thread.
4. A data change applies at a buffer boundary. *Why:* the same rule as schedule swaps. Block-size invariance (AGENTS.md rule 2) holds because a data change is an edit, like a parameter change from the screen.
5. Same patch, same data, same output (AGENTS.md rule 3).
6. A change of several slots is one batch: all of them change, or none when the queue has no room for all.

## Undo

**Settled:** undo covers what the player does, not what the engine records.

- Drawing on a curve, editing steps, loading a file, and clearing a buffer are undo steps. One gesture is one step ([undo](undo.md)).
- Audio a module records live is not an undo step. *Why:* recording is a performance action, like playing a note, and keeping every take would grow memory without limit. A module that wants overdub undo offers it as its own control.
- Curve and pattern steps keep the slot before and after.
- Buffer steps keep their audio in memory, shared with the patch. The history may hold up to **256 MB** of audio that the patch does not hold. [Undo: Memory](undo.md#memory) says what is dropped past that, and what the player reads.

## Copies

- **Copy and paste** of a module copies its data. Curve and pattern data are in the clipboard text. Buffer audio is not: pasting in the same app copies the audio from memory, and pasting into another app gives a silent buffer with a status message. The copy from memory is not built: a copy, cut, paste, or duplicate leaves audio out and says so ([clipboard](clipboard.md#audio)). *Why:* the clipboard is text ([clipboard](clipboard.md)), and megabytes of audio do not belong there.
- **Stereo copies** of a module share its data (ADR-0020). A stereo buffer is one buffer with two channels.
- **Stack copies and select members** in a sub-patch share the data of their one definition ([sub-patches](sub-patches.md#modes)).
- **Slot swaps** (OQ-21): each part's data stays in the patch, keyed by the part, and comes back when the player swaps back. Data is never converted between parts ([sub-patches](sub-patches.md#slots)).

## Rules

1. **The audio thread never allocates or frees data.** *Why:* AGENTS.md rule 1.
2. **A patch always opens.** Two exceptions: [text nested too deep](#in-the-patch-file), and a patch file over [64 MB](files.md#when-something-fails). Data that does not fit is cut, and missing audio is silent, with a message. *Why:* a moved file must not lose a set.
3. **Save never deletes what it did not write.** *Why:* the sidecar folder is in the player's files.
4. **Undo is bounded.** *Why:* a long session must not run out of memory.

## Acceptance criteria

Audio from files:

- [x] A module with a buffer slot, loaded from a WAV file, saves to the sidecar folder and reloads with the same samples (`audio_folder/tests.rs`: `audio_comes_back_bit_for_bit`).
- [x] Two copies of a sub-patch, each holding a buffer in a module with the same ID, save to two files and reload with their own samples (`each_place_has_its_own_file`).
- [x] Loading a 48 kHz file into a 44.1 kHz engine resamples it off the audio thread (`audio_file/tests.rs`: `a_file_at_another_rate_is_resampled`).
- [x] A missing sidecar file opens the patch with a silent buffer and a status message; saving writes its name back (`missing_audio_keeps_its_name`, and in the app `a_missing_file_is_said_and_its_name_is_kept`).
- [x] Save removes an unused file it wrote, and leaves a file of another name (`save_deletes_only_what_it_wrote`).
- [x] A save that fails leaves the earlier patch with its audio (`a_failed_save_changes_nothing`).
- [x] A renamed patch and Save As get a folder of their own (`a_renamed_patch_gets_its_own_folder`).
- [x] A name that could reach another folder is dropped with a message, and data this build does not know is written back unchanged, up to its limits (`loom-patch`, `data/tests.rs`).
- [x] A file is read only from its folder, never through a link, and never from something that is no file (`a_named_file_stays_in_its_folder`).
- [x] Samples that are not a number or are infinite become 0, on load and after resampling (`no_sample_is_unsafe`, and `data/buffer/tests.rs` in `loom-core`).
- [x] A patch holds 30 minutes and 1 GB, and what it saves opens whole (`a_full_patch_refuses_audio`, `a_full_patch_refuses_more_audio`, `thirty_minutes_come_back_whole`, `a_patch_saved_at_its_limit_opens_whole`), also after undo and redo (`a_step_never_fills_the_patch_past_its_limit`).
- [x] Loading a file is one undo step; undo restores the earlier audio (`audio_data/tests.rs`: `a_load_is_one_step`).
- [x] Another engine rate converts from the original, and back to the first rate gives the same samples (`audio_data/tests/rate.rs`).
- [x] Undo memory for audio stays under 256 MB, and dropped steps say so (`audio_data/tests/undo.rs`).
- [x] Stack copies share one allocation, and a slot swap and swap back keeps the audio (`loom-patch`, `hierarchy/tests/data.rs`).
- [x] A screen reader hears a load, opening a patch, and a copy without its audio, and a failed load stays in front of the next (`audio_data/tests/messages.rs`: `a_screen_reader_hears_a_load`, `opening_says_when_the_audio_is_in`, `a_copy_without_audio_is_a_warning`, `a_failed_load_is_said_beside_the_next`).
- [x] Audio that had no room is tried again once there is more room (`audio_data/tests.rs`: `a_patch_saved_at_its_limit_opens_whole`; `audio_data/tests/rate.rs`: `audio_without_room_says_so_and_is_tried_again`).
- [x] A recovery copy records whether it has all of the audio and whether it has the only copy of some; only a whole copy may clean up the song's folder, and a save that left audio behind deletes nothing (`autosave_tests/audio.rs`: `a_whole_copy_may_clean_up`, `a_copy_without_audio_never_costs_the_song_its_own`, `a_save_that_leaves_audio_behind_deletes_nothing`, `a_save_of_another_patch_keeps_the_only_copy`, `restored_audio_is_copied_once`).
- [x] Data past 4 MB is not read, and a paste, a duplicate, and a library item that would go past it are refused (`loom-patch`, `data/tests.rs`: `data_past_the_limit_is_not_read`; `audio_data/tests/clipboard.rs`: `data_past_the_limit_is_refused`).
- [x] No module a player can add has an audio slot (`loom-modules`, `tests/module_data.rs`: `no_shipped_module_has_an_audio_slot`).
- [x] No allocation on the audio thread when a buffer is swapped in (`no_alloc.rs` in `loom-modules`).

Curve and pattern, recording, and the clipboard:

- [ ] Curve and pattern data round-trip through the patch file; default slots are not written (test).
- [ ] A pattern with more steps than its slot holds is cut on load with a message (test).
- [ ] One step-grid gesture is one undo step (`Ui` harness, with #287).
- [ ] A module that records into a buffer during playback saves what it recorded; recording is not an undo step (test).
- [ ] Pasting a module with a curve copies the curve; pasting a buffer module in the same app copies its audio (test).
- [ ] A slot swap and swap back restores the first part's pattern (test, with sub-patches).

## Out of scope

- A single-file bundle (zip) for patches with audio. Leaning: an "export as zip" command later, if players ask.
- Converting data between kinds or between parts.
- Editing audio (cut, fade, normalise). The waveform widget only sets markers.
- Compressed audio formats (FLAC) in the sidecar folder.
- The Notes kind and the Chords lane themselves: their editors, their readers, and their exact fields. They are [reserved](#room-for-notes-and-chords) here and built in M3 with the Note cycle, the piano roll, and the chord sequencer.

## Open points

- **A `Tuning` kind** for an imported scale. The format has room for it as a new variant ([#309](https://github.com/brylie/LoomDSP/issues/309)).
