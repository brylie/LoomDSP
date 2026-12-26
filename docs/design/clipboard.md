# Copy, Paste, and Duplicate Specification

How a user copies modules with their cables and modulation, pastes them into the same patch or another one, and duplicates them in place.

- **Kind:** living specification.
- **Status:** Implemented, with sub-patch tiles since slice 4 of [#51](https://github.com/brylie/LoomDSP/issues/51) (2026-11-08). Of the transport rule (rule 6), only leaving the Transport out is built.
- **Decision behind it:** none of its own. Builds on [ADR-0008](../adr/0008-patch-format-ron.md) (the clipboard holds patch text) and [ADR-0001](../adr/0001-lock-free-control-audio-boundary.md) (all edits go through `Controller`).
- **Use case and requirements:** FR-CANVAS-05. Related: FR-FILE-05 (unknown modules, [#18](https://github.com/brylie/LoomDSP/issues/18)), NFR-UX-01 (keyboard, [#101](https://github.com/brylie/LoomDSP/issues/101)).
- **Background:** none.
- **Prior art:** every editor has copy, paste, and duplicate. The only conventions we use are the common shortcuts, and "paste lands at the pointer".
- **Issues:** [#13](https://github.com/brylie/LoomDSP/issues/13), [#840](https://github.com/brylie/LoomDSP/issues/840) (a write that fails).
- **Code:** `crates/kudelma-app/src/clipboard.rs` (`Group`; tests in `clipboard/tests.rs` and, with sub-patch tiles, `library_tests.rs`), which reads and writes modules with `kudelma-patch`'s `resolve.rs` (`ResolvedModule`, as a patch loads) and inserts sub-patch tiles through `Hierarchy::insert`, the commands in `editing.rs`, the wait for the clipboard's answer in `clipboard_write.rs` (tests in `clipboard_write/tests.rs`), and `CanvasEvent::Paste` in `kudelma-canvas`. `clipboard/audio.rs` keeps the audio of the last copy.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

> I built a filter and envelope pair I like. I select both, press Cmd+D, and get a second pair next to the first, played by the same keyboard. I copy the pair, open my other patch, and paste it where the pointer is. I can also paste it into a text file, change a value, and paste it back.

## Terms

| Term | Meaning |
|---|---|
| **Selection** | The selected tiles on the canvas: modules, sub-patch tiles, and slots. |
| **Group** | The tiles being copied or duplicated, with what goes with them: the cables and assignments the rules below keep, and the definitions of its sub-patch tiles. |
| **Inside** | A cable or assignment whose two ends are both on selected modules. |
| **Incoming** | A cable or assignment that starts outside the selection and ends on a selected module. |
| **Outgoing** | A cable or assignment that starts on a selected module and ends outside the selection. |

## Behaviour

### Commands

| Action | Result |
|---|---|
| **Ctrl+C** (**Cmd+C** on macOS) | Copy the selection to the system clipboard as patch text. The patch does not change. |
| **Ctrl+X** (**Cmd+X**) | Cut: copy, then, once the clipboard took the text, delete what was copied. One undo step. |
| **Ctrl+V** (**Cmd+V**) | Paste the clipboard into the patch. One undo step. |
| **Ctrl+D** (**Cmd+D**) | Duplicate the selection in place. One undo step. The clipboard does not change. |

- With nothing selected, copy, cut, and duplicate do nothing. The clipboard keeps what it had.
- The status bar says what happened: **Copied 3 modules**, **Pasted Filter**, **Duplicated 2 modules**, or why nothing happened. Copy and cut say so once the clipboard took the text ([When the clipboard does not take the text](#when-the-clipboard-does-not-take-the-text)).
- Copy is not an edit. It adds no undo step and does not mark the patch as changed.
- While a drag or a held arrow key is in progress, cut, paste, and duplicate do nothing, as undo does. *Why:* the edit would join the gesture's step and get its name.

### What goes with the modules

| | Copy, cut, and paste | Duplicate |
|---|---|---|
| Modules, with their parameter values | Kept | Kept |
| Sub-patch tiles, with their definitions, nested ones included, their panels, their exposed values, and their link to a library file ([sub-patches](sub-patches.md#copies-and-editing)) | Kept | Kept |
| Port tiles inside a sub-patch | Dropped | Dropped |
| Inside cables | Kept | Kept |
| Incoming cables | Dropped | Kept: the copy is fed by the same output |
| Outgoing cables | Dropped | Dropped |
| Inside modulation assignments | Kept | Kept |
| Incoming assignments (outside source, selected parameter) | Dropped | Kept: the source also moves the copy's parameter |
| Outgoing assignments (selected source, outside parameter) | Dropped | Dropped |
| MIDI mappings | Dropped | Dropped |

*Why duplicate keeps incoming cables:* an output can feed any number of inputs, so the copy can share the original's source without changing the original. A duplicated voice is still played by the same keyboard. *Why it drops outgoing cables:* an input takes one cable. Keeping an outgoing cable would replace the original's cable into that input, and the original would go silent.

*Why paste drops incoming cables:* the clipboard can go to another patch, where the outside module does not exist, or exists with another id. One rule for every paste is easier to predict than one that depends on where the paste lands.

*Why assignments follow the same rules as cables:* a source can drive any number of parameters, as an output can feed any number of inputs. An outgoing assignment is dropped because it would add a second, equal modulation to the outside parameter, and its sound would change.

*Why MIDI mappings are dropped:* a hardware control maps to one parameter only ([MIDI learn](midi-learn.md)). A copied mapping would take the control away from the original. A mapping inside a sub-patch tile is part of its definition, and goes with the tile.

*Why port tiles are dropped:* a port belongs to its definition. Pasting one elsewhere would give that sub-patch a port nobody asked for.

### Where a paste lands

| Where the pointer is | The group goes |
|---|---|
| Over the canvas | With the top-left corner of the group at the pointer, snapped to the grid |
| Anywhere else in the window | With the top-left corner of the group at the centre of the visible canvas, snapped to the grid |

That is the wished place. When another tile is in the way, the group goes whole to the nearest free place ([free places](free-places.md)). The modules keep their places relative to each other. *Why the centre:* the same as the toolbar Add button ([module browser](module-browser.md)). The pasted modules land in view, or as near to it as they fit.

**Duplicate** wishes for the place 2 grid units right of and below the original, at any zoom. The original is in the way there, so the copy goes on to the nearest free place, beside it. *Why:* the copy is visibly separate but stays next to the original. Duplicate again, and the next copy starts from the last one, because the new copy is selected.

A pasted module with no position (text written by hand) goes in a row starting at the paste point, below the modules that have one. *Why not the patch auto-layout:* it places new modules below the whole patch, far from the pointer.

### After a paste or duplicate

- The new modules are selected, and nothing else is. *Why:* the user can drag them away at once, and the inspector follows.
- Pan and zoom do not change.
- The new modules start from their reset state, like a module added from the browser. Only parameter values are copied, not delay lines or envelope stages. A seeded module whose seed another module of its kind in the patch already uses gets the lowest free seed instead, so a copy differs from its source ([P2 modules](p2-modules.md), rule 1).

### The clipboard text

Copy writes a whole patch in the [patch format](../../crates/kudelma-patch/src/lib.rs), with `version` and an empty `name`. It holds the selected modules with their positions and non-default parameters, the inside cables, and the inside assignments in their order. It holds no MIDI mappings. A selected sub-patch tile is written as its instance module, with its exposed values, and its definition goes in the `subpatches` table with every definition nested in it, so the text is a patch that loads on its own ([sub-patches](sub-patches.md#patch-file)). An assignment onto a parameter inside the tile is written onto its exposed name, and a cable into the tile onto its port. An assignment with both ends inside the tile is the definition's, and is not written again outside, so a paste adds it once. A slot is written with its current part and the definitions of its current and held sub-patch parts. Cables and assignments on the slot use the role's names. A placeholder for a patch-wide module this build does not have is left out as the module itself would be.

```ron
Patch(
    version: 1,
    metadata: Metadata(name: ""),
    modules: [
        (id: 4, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128, "cutoff": 800.0}, position: (240.0, 96.0)),
        (id: 7, kind: "core.mod.envelope@1", position: (240.0, 0.0)),
    ],
    cables: [],
    modulation: [
        (source: (7, "out"), target: (4, "cutoff"), depth: 0.5),
    ],
)
```

*Why a whole patch, not a fragment:* paste reads it with the same parser and version check as Open, so there is one format to keep correct. A saved patch file can be opened in a text editor, copied, and pasted into another patch.

Paste reads any text that is a valid patch, including text edited by hand and a whole patch file. MIDI mappings in it are ignored. The ids in it only link modules, cables, and assignments inside the text; they are never kept (rule 2). A sub-patch tile in it is inserted as the file would be, with a definition of its own: a copy of a linked tile follows the same library file. A slot and its current part get fresh ids, and every held definition gets its own key.

For a placeholder, copied text also has a trailing RON comment with its named ports and parameter names. This keeps ports whose cables were not copied, without adding those ports to a saved patch. The text is still a valid patch. Hand-written patch text without the comment infers ports from its links, as on Open.

A [saved group](sub-patches.md#saved-groups) is this text in a library file, with `group: true`, the file's stem as its name, and no RON comments, and inserting it from the module browser is a paste of it.

Duplicate does not use the system clipboard. It takes the group straight from the graph, so it also has the incoming cables and assignments, which the clipboard text cannot hold.

### Audio

The clipboard's text holds no audio. The app keeps the [audio](module-data.md#copies) of the last copy or cut in its own memory, and a paste in the same app gets it back, also into another patch. Duplicate takes it straight from the graph. Copies share the audio, so they use no more memory. The same holds for the modules inside a sub-patch tile, and for the parts a slot holds.

- **The copied text ends in a RON comment with a token**, which no other copy has. The audio goes back only when the text has the token of the last copy that the clipboard took, and only into a module with the same ID and type. *Why:* the clipboard can hold another copy, one from another app, or text that was edited.
- **A copy keeps at most 256 MB of audio in memory,** with the encoded bytes that no file has. A copy with more keeps none. Duplicate has no such limit. *Why:* that memory stays taken until the next copy.
- **Audio that is left out is said**, each time, as a warning, so a screen reader hears it: **Copied Wavetable without its audio**, and the same after **Cut**, **Pasted**, and **Duplicated**. It names the one module that lost its audio, by its label when it has one, and otherwise counts only the modules that did, each once: **Copied 2 modules without their audio**. When other tiles kept theirs or had none, the tiles come first: **Copied 6 modules: Kick without its audio**, **Copied 6 modules: 2 modules without their audio**. *Why:* the count of all tiles reads as if every module lost its audio. A paste whose copy left audio out cannot know whose, so it says **Pasted 9 modules: the copy left some audio out**. It names or counts only the audio it leaves out itself. A [saved group](sub-patches.md#saved-groups) says it in the same words. The module gets empty slots. A copy past 256 MB says why: **Copied 2 modules without their audio: it is more than 256 MB**. Audio is left out of a paste in another app or after a later copy, and of a copy past 256 MB. So is audio that is not in memory, such as that of a missing file. The copied text ends in a RON comment that says so, so a paste can say it too.
- **A paste or a duplicate that would take the patch past a [limit](module-data.md#limits) of audio is refused**, with a message, and changes nothing: **Cannot paste: the patch would hold more than 10 MB of audio**. Each amount counts [once for each place](module-data.md#one-count), as for a load.
- **A paste never takes the name of an audio file.** Text that holds one, such as a whole patch file, loses it. *Why:* the file is beside another patch, or belongs to another module.
- Other data goes with the module, in the text. What a data slot has no room for is cut, and the status bar says what: **Pasted Step sequencer. "pattern": 3 steps were left out**.
- A paste or a duplicate that would take the patch past the limit of [4 MB](module-data.md#in-the-patch-file) for data that this version does not know is refused, with a message, and changes nothing.

### When a paste cannot be done

Nothing is added, no undo step is made, and the status bar says why, in these cases:

| Case | Status bar |
|---|---|
| The clipboard holds no text, or text that is not a patch | **The clipboard holds no Kudelma modules** |
| The patch format version is newer than this build | The same message as Open gives |
| A parameter, port, module id, or sub-patch definition that the text refers to does not exist | **Cannot paste:** and the reason |
| Only patch-wide modules were copied | **Cannot paste: the copy held only the Transport. A patch has one, at the top level.** With both: **Cannot paste: the copy held only the Transport and the Scale and Tuning module. A patch has one of each, at the top level.** |
| Not enough free module slots | **Cannot paste: the patch has room for N more modules** |
| The text is larger than the largest patch file (64 MB, `MAX_PATCH_BYTES`) | **Cannot paste: the text is larger than 64 MB.** The text is not parsed. *Why:* parsing that much would hold up the window, and no patch is that large |

*Why the whole paste or nothing:* half a group, with some cables missing, is worse than none, and it would make a step that undo cannot describe. This is the same rule as undo ([undo](undo.md#rules), rule 10).

### When the clipboard does not take the text

A write to the system clipboard can fail: another app may hold it, or there may be none to reach ([UI layer](ui-layer.md), section 8, rule 2). The clipboard answers each write on a later turn, `Accepted` or `Refused`, and copy and cut wait for that answer:

| Answer | Copy | Cut |
|---|---|---|
| Accepted | The status bar says **Copied 3 modules** | The modules it copied go, as one undo step, and the status bar says **Cut 3 modules** |
| Refused | The status bar says **Couldn't copy to the clipboard** | Nothing goes, no undo step is made, the selection stays, and the status bar says **Couldn't copy to the clipboard, so nothing was cut** |

- **A cut deletes what it copied,** never the selection at the time of the answer. If the patch changed, the shown level moved, or a drag is in progress when the answer comes, nothing goes, and the status bar says **Copied, not cut: the patch changed before the clipboard answered**. The clipboard holds the modules either way. *Why:* the user cut those modules, and the answer can come after they did more. Deleting into a changed patch could remove something they did not cut, or join their drag's undo step.
- **Only the latest copy or cut acts.** A copy or cut while another waits replaces it, so an older answer does nothing but say a refusal.
- **A refusal is always said,** even for a copy or cut another one replaced, or one asked for in a patch that is no longer open, so it never passes silently.
- **An answer never reaches another patch.** The copy or cut that waits belongs to the open patch. New and Open replace it, so an answer that comes after them deletes nothing. A copy's text still pastes into the next patch: what the clipboard holds is patch text.

*Why wait for the answer:* a cut that deleted first lost the modules whenever the write failed, and its message said it had worked (#840). Undo could bring them back only while that patch was open.

## Rules

1. **Cut, paste, and duplicate are one undo step each.** They run inside one edit, so undo removes the whole group and redo brings it back with the same ids. Copy is not a step. Step names: **cut Filter** or **cut 3 modules**, **paste Filter** or **paste 3 modules**, **duplicate Filter** or **duplicate 3 modules**. *Why:* the user sees one action. The undo step is the difference before and after the edit, so no extra undo code is needed ([undo](undo.md#how-it-works)).
2. **New modules get new ids.** Each pasted or duplicated module gets the next free id from the controller, in the order of the old ids. Cables and assignments are remapped from old to new ids. *Why:* ids are never given out twice in a session ([undo](undo.md#rules), rule 5), and the old ids may be in use.
3. **Assignment order is kept.** Assignments are added in the order the clipboard text lists them, or, for duplicate, the order of the originals. *Why:* assignments on one parameter are summed in id order, which decides the last bits of the output. A duplicate must sound the same as the original (determinism).
4. **One commit.** All the new modules, cables, and assignments are added, then committed once. *Why:* the engine swaps one schedule, and the user hears the whole group start at once ([undo](undo.md#rules), rule 8).
5. **Check before adding.** Before anything is added, the app checks that there are enough free module slots and that every name on a known module exists. An unregistered kind pastes as a placeholder. *Why:* see [When a paste cannot be done](#when-a-paste-cannot-be-done).
6. **A patch keeps exactly one transport.** The Transport module ([clock](clock.md)), and the Scale and Tuning module when it exists, is never added by a paste or duplicate. Copy and duplicate leave a selected one out and treat it as outside the selection; if only it is selected, nothing happens and the status bar says why. Paste of text that holds one, such as a whole patch file, leaves it out with its cables and says so: `The Transport was left out: a patch has one, at the top level.` Inside a sub-patch the same note applies ([sub-patches](sub-patches.md), rule 8). *Why:* a patch has exactly one transport. Connecting the copied clock cables to the patch's own transport, so a group copied with Select All keeps them in the other patch, is not built; revisit if players ask.
7. **The keys do not reach the canvas while a text field is being edited.** In the module browser's search field and in other text fields, Ctrl/Cmd+C, X, V, and D act on the text. *Why:* the same rule as undo ([undo](undo.md#commands)). The text field has its own clipboard.
8. **The keys do not clash with panel focus.** Panel focus uses Tab, the arrows, Space, Enter, and Escape without modifiers ([panels](panels.md#interaction-68)). Copy, cut, paste, and duplicate use Ctrl or Cmd, so they work the same with or without a focused control. *Why:* [#101](https://github.com/brylie/LoomDSP/issues/101) orders the keys; these keys need no place in that order.
9. **A module's label goes where the module goes.** Copy, cut, paste, and duplicate keep each module's label exactly as written, and so do open, save, and undo. An empty label is no label. The app does not show labels on known modules yet ([#526](https://github.com/brylie/LoomDSP/issues/526)), but it never drops one. *Why:* a label is the user's work, and sub-patches name their ports by the label of a Sub-patch Input or Output ([sub-patches](sub-patches.md#patch-file)).

## Acceptance criteria

- [x] Copy writes patch text with `version`, the selected modules, their positions and parameters, the inside cables, and the inside assignments, and no MIDI mappings.
- [x] Copy with nothing selected leaves the clipboard unchanged.
- [x] Paste of copied text adds the modules with new ids, their parameter values, the inside cables, and the inside assignments in the same order.
- [x] Paste with the pointer over the canvas puts the group's top-left corner at the pointer, snapped to the grid, or at the nearest free place. With the pointer elsewhere, at the centre of the visible canvas.
- [x] Duplicate puts the copy at the free place nearest to 2 grid units right and down, keeps incoming cables and incoming assignments, and drops outgoing ones.
- [x] Duplicate leaves the original's cables, assignments, and MIDI mappings unchanged.
- [x] An offline render of a patch after duplicating a module with inside assignments matches a render of the same patch built by hand, bit for bit, at block sizes 1, 77, and 512.
- [x] After a paste or duplicate, the new modules are selected and nothing else is.
- [x] Undo removes the whole paste, redo brings it back with the same ids. The same for duplicate and cut.
- [x] Cut copies, then deletes, as one undo step.
- [x] A cut the clipboard refused keeps the modules and the selection, adds no undo step, and says why; a cut it took deletes exactly the group it copied, as one step; copy says it copied only after the clipboard took the text (`crates/kudelma-app/src/clipboard_write/tests.rs`).
- [x] An answer that comes after the selection changed deletes the group that was cut, not the new selection; one that comes after the patch changed, or after New, deletes nothing; a copy still pastes into another patch (`clipboard_write/tests.rs`).
- [x] A module with audio is copied, cut, pasted, and duplicated with it in the same app, and shares it, also inside a sub-patch and in a slot's parts. A paste in another app has none, and says so. A paste past the limits is refused. A paste takes no audio file's name (`crates/kudelma-app/src/audio_data/tests/clipboard.rs`).
- [x] Paste of a whole patch file adds its modules and cables and ignores its MIDI mappings.
- [x] Paste of hand-edited text with a changed parameter value uses the new value.
- [x] Paste of text that is not a patch, of an unknown parameter on a known module, or of too many modules adds nothing, adds no undo step, and says why in the status bar.
- [x] Copy and Paste name the one module that lost its audio, by its label, or count only those that did, each once, after the tiles when others kept theirs, and a paste whose copy left audio out says so without saying whose (`clipboard/tests.rs`: `audio_words_name_or_count_only_what_lost_audio`; `audio_data/tests/clipboard.rs`, `a_module_that_lost_audio_twice_is_said_once`).
- [x] Paste of text larger than any patch file is refused before it is parsed (`audio_data/tests/clipboard.rs`: `a_paste_of_too_much_text_is_refused`).
- [ ] Ctrl/Cmd+C, X, V, and D act on the text, not the patch, while the module browser's search field is open. (manual)
- [ ] Copy, paste, and duplicate work while a panel control has focus. (manual)
- [x] Paste and duplicate do not allocate or lock on the audio thread (`tests/no_alloc.rs` still passes).
- [x] A known module's label, including one that is only spaces, survives copy and paste, duplicate, save and open, and undo of a delete (rule 9; clipboard, patch, and undo tests).
- [x] Copy of a sub-patch tile writes its definition, its exposed values, and its link into the text; paste gives the tile a definition of its own, with its inside, and editing inside the copy leaves the original (tests: `crates/kudelma-app/src/clipboard/tests.rs`, `a_sub_patch_tile_copies_with_its_definition_and_pastes_back_whole`; `crates/kudelma-app/src/library_tests.rs`, `pasting_a_sub_patch_tile_and_editing_inside_the_copy_leaves_the_original`).
- [x] Duplicate of a sub-patch tile keeps the cable into it, cut takes it out whole, and a pasted text with a Transport leaves it out with a note (test: `crates/kudelma-app/src/library_tests.rs`, `duplicate_and_cut_carry_a_sub_patch_tile_and_paste_leaves_the_transport_out`).

## Out of scope

- **Paste from the context menu or an Edit menu.** The app has neither yet. They call the same commands when they exist.
- **Paste with incoming cables** ("paste with connections"). Only duplicate keeps them. Revisit if users ask.
- **Copying parameter values alone**, from one module to another of the same type.
- **Other clipboard formats**, such as an image of the selection.
- **Showing and editing labels on known modules.** The app keeps them (rule 9) but does not show them yet ([#526](https://github.com/brylie/LoomDSP/issues/526)).

## Open points

1. **Duplicate offset.** 2 grid units is a guess, and only says on which side the copy goes when places are as near. *Leaning:* keep it a constant and revisit with real use.
