# Open, Save, and Save As Specification

How a user opens, saves, and closes patch files in the desktop app, and how the app tells them about unsaved work.

- **Kind:** living specification.
- **Status:** Implemented
- **Decision behind it:** none of its own yet. Builds on [ADR-0008](../adr/0008-patch-format-ron.md) (the patch format) and [ADR-0001](../adr/0001-lock-free-control-audio-boundary.md) (the engine and controller are created together).
- **Use case and requirements:** FR-FILE-01, FR-APP-01.
- **Background:** none.
- **Prior art:** every desktop editor has these commands. We use only the common conventions: shortcuts, a dot or star for unsaved work, and a three-button question.
- **Issues:** [#14](https://github.com/brylie/LoomDSP/issues/14), [#182](https://github.com/brylie/LoomDSP/issues/182) (examples open as copies: Implemented), [#183](https://github.com/brylie/LoomDSP/issues/183) (questions inside the window: Implemented). Follow-ups this spec absorbs: the lights watcher and telemetry monitor must follow a new engine; `*.saved.ron` files next to examples; Open clears the undo history ([undo](undo.md#commands)).
- **Code:** `crates/kudelma-app/src/files.rs` (dialogs, title, extension, `bundled_examples`, `is_example`), `Loaded::read` in `boot.rs`, `PatchSession::start` in `session.rs`, `App::replace`, `App::save_then`, and `App::after_discard` in `file_commands.rs`, the in-app questions in `question.rs`, the recent list in `recent.rs`, the Documents folder in `documents.rs`, and `RunFiles::copy_if_example` in `document.rs`; tests in `example_tests.rs`. `History::mark_saved` and `is_saved` in `undo.rs`. `patch_file::save` in `kudelma-app` writes through a temporary file. The lights, telemetry, and MIDI watchers take an engine generation in their subscription identity.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

> I open a patch from my Documents folder, change the cutoff and move two modules, and press Save. The title bar shows the file name and no unsaved mark. Later I press Open by mistake with changes pending, and the app asks me before it throws them away.

## Terms

| Term | Meaning |
|---|---|
| **Current file** | The path the patch was last opened from or saved to. A new patch has none. |
| **Unsaved changes** | The patch differs from what is on disk at the current file. See [What counts](#what-counts-as-an-unsaved-change). |
| **Replace** | Open builds a new engine and controller, and the old ones are dropped. |

## Behaviour

### Commands

| Command | Shortcut | Result |
|---|---|---|
| **New** | Cmd/Ctrl+N | An empty patch with no current file. |
| **Open...** | Cmd/Ctrl+O | A file dialog. The chosen patch replaces the current one. |
| **Save** | Cmd/Ctrl+S | Writes to the current file. With no current file, it acts as Save As. |
| **Save As...** | Cmd/Ctrl+Shift+S | A file dialog. Writes the patch there, and the new path becomes the current file. |

The commands are items of the toolbar's File menu, with their keys beside them, and shortcuts anywhere in the window ([Toolbar](visual-system.md#toolbar)). A command-line patch path opens like Open, with the file as the current file. If it fails to load, the status bar shows the reason (no modal, because there is no patch to protect yet) and the app starts empty.

### What counts as an unsaved change

An edit that goes into the [undo history](undo.md) counts: add, delete, connect, disconnect, parameter, assignment, MIDI mapping, and **module moves**. *Why moves count:* positions are saved in the patch, so a save after a move changes the file.

A draft being typed in a field also counts, though it is not in the history ([Text still being typed](#asking-before-losing-work)).

A patch whose panel was put right when it opened also counts ([saved format](panels.md#saved-format)). *Why:* saving it would change the file.

A change to the Automation dock's Snap, a lane's height, or a group's collapse also counts, though it is not in the history. Follow does not: it is not saved ([automation lanes](automation-lanes.md#lane-heights); not built yet, M3.5). *Why:* they are saved in the patch, as positions are. The dock's own height and open state follow the editor host ([panel widgets](panel-widgets.md)).

Not counted: selection, pan, zoom, transport start or stop, playing notes, and Hold note. They are not in the patch file. Audio that loads after a patch was opened is not counted either: the patch is the one on disk.

The mark is set when a step is recorded. It is cleared by a successful save, an open that puts nothing right, or New. Undoing back to the saved state clears it again: the app remembers the history position at save (closes [undo](undo.md#open-points) open point 1). If the history was trimmed past the saved position, the patch stays marked unsaved.

### Window title

`<file name> - Kudelma` when saved, `* <file name> - Kudelma` when there are unsaved changes. A patch with no current file shows `Untitled`. The file name is the name with its extension, not the full path (the full path is the hover text of the toolbar file name, if the toolbar shows it).

### Asking before losing work

New, Open, closing the window, and quitting from the OS menu all ask when there are unsaved changes, or a [save that waits](module-data.md#a-save-that-waits):

> **Save changes to "<file name>"?**
> Your changes will be lost if you do not save them.
> **[Don't Save]** &nbsp;&nbsp;&nbsp;&nbsp; **[Cancel]  [Save]**

The buttons follow the window's [dialog look](visual-system.md#dialogs): Don't Save stands apart at the left as Danger, and Cancel sits just left of Save, the one Primary. The highlight starts on Save.

**Open asks last.** The player chooses the file first. The app reads it, [looks at its audio](module-data.md#before-a-patch-opens), and refuses it past a limit. Only then, just before the patch is replaced, it asks **Save changes to "Song.ron" before opening "Choir.ron"?** A file that cannot open, and one the player does not open after all, never costs a save. This holds for Open, Recent, Your patches, an example, and a dropped file. New, closing the window, and quitting ask at once. *Why both names:* the player has just chosen a file, and a question about another one alone would surprise.

- **Save:** saves (with Save As for an untitled patch), then continues. If the save fails or its dialog is cancelled, the app stays and nothing is lost.
- **Don't Save:** continues without saving.
- **Cancel:** stops the command.

**Text still being typed.** *Agreed 2026-11-25, Implemented ([#897](https://github.com/brylie/LoomDSP/issues/897); `drafts.rs`).* A field may hold a draft: text typed but not yet committed. They are: a value in an inspector value field, a tag in patch info's Tags field, the Name, Work, and Link of a [credit](patch-metadata.md#credit-to) in patch info, a MIDI mapping's Low and High pair, and a field of a [panel that is edited](panels.md#edit): the text of a label, the title of a frame, and the name, the caption, and the Low and High pair of a widget. While the question is open, a draft stays as it is, and nothing changes the patch: the question taking the focus is not leaving the field, and neither is a press on a Save or Save As button, whatever a field's own rule for focus moving away says. Each answer says what happens to it:

- **Save** first commits each draft, as Enter would (a value, a range, or a panel's text is one undo step; a tag and a credit are metadata, which undo does not cover, as [patch metadata](patch-metadata.md) says), then saves, so the file holds what the user typed. A draft that cannot commit (text that is not a value, a range that does not pass, an empty label, a name that is empty, taken, too long, or a role's, a range that the engine's queue has no room for, a tag the [tag rules](patch-metadata.md#rules) refuse, a credit with no name or with a link that is not `http` or `https`) stops the save. Nothing is written, the command does not go on, and the question closes. The focus goes to that field, which keeps its text and shows its reason, in its warning outline and in its node's description (ui-layer.md, section 7, rule 23), and the status line says "Patch not saved: fix <field> first", so the reason is said in one place, beside the field. When the window does not show the field, the status line says "Patch not saved: <field>. <reason>". A reason that starts with the field's name is said alone: "Patch not saved: Low: type a number". The control channel's `save` answers with the same words. The user fixes the text, or presses Escape to drop it, and asks again.
- **Don't Save:** the drafts go with the other changes.
- **Cancel:** the field gets the focus back with its draft as it was (ui-layer.md, section 6, rule 4).

**Save** and **Save As** on their own do the same. Each draft commits first, and one that cannot commit stops the save, as above. A field that keeps the focus after its draft commits shows the committed text: a value field selects it, as after Enter, the Tags field is empty, the range pair shows the new range, and a panel's field its text. The control channel's `save` follows the same rule, and its reply gives the reason. Tab onto a Save or Save As button is leaving the field, as on any other leave: a draft that can commit commits, one that cannot is dropped with a notice, and a press on the button then saves. Only a press keeps the field's focus, so only a press reaches the save with the draft still there.

An open draft counts as unsaved: it sets the [title's mark](#window-title), and New, Open, closing the window, and quitting ask, even when the patch has no other change. When Escape drops the draft and nothing else is unsaved, the mark clears again. The draft is still not in the undo history until it commits. *Why the mark:* the title and the question always agree, so a user who sees no mark is never asked, and one who is asked can see why.

Autosave writes the patch as it is: a draft is not in the recovery copy ([autosave](autosave.md)).

*Why:* desktop platforms commit the field being edited before a document saves, and stop with the field's error when it cannot commit (Cocoa's `NSEditor` `commitEditing`, which `NSDocument` asks of its editors before it saves or closes; a web form's submit, which stops at a field that fails its constraints). A notice in the status line would not help on Quit, because the window closes with it, so dropping the text would lose it unseen. Only Save can be stopped, so Don't Save and Cancel are always one press away, and Escape drops a draft. Autosave does not commit, because that would change the patch under the user's typing.

The question is drawn inside the window, so it needs no other program. **Tab** and the arrow keys move a highlight, **Enter** activates it, and **Escape** is Cancel. The highlight starts on the safe answer: **Save** here, **Cancel** in the Replace question, **OK** in an error. *Why:* a stray Enter must never lose work.

While a question is open, nothing behind it reacts: not typing, not the shortcuts, not a second close request. Audio keeps playing, and MIDI controllers keep working. The Panic key and MIDI trigger still work. The Panic button is behind the question's scrim, as with other overlays. *Why:* a native dialog stopped the app while it was open. An in-app one does not, so the app has to block input on purpose, and it must not block the music.

Quit from the OS menu is the same as closing the window. The app handles the window's close request. A quit that does not reach the app as a close request (for example Cmd+Q on macOS, if the window system skips it) cannot ask: check this by hand. A crash or a forced kill cannot ask; [autosave and crash recovery](autosave.md) cover that case.

### A patch with too much audio

Open looks at the audio of the new patch before it lets go of the open one. A patch past a [limit](module-data.md#limits) is refused, and the open patch stays. The app never makes such a patch, so it came from somewhere else. The words and every way in are in [module data](module-data.md#before-a-patch-opens). There is no question and no override.

### Open replaces the patch

Open replaces the current patch in the same window. *Why:* one window has one engine and one audio output. A second window would need a second engine and audio stream, which is a larger design (see [Out of scope](#out-of-scope)).

On Open and New the app:

1. creates a new engine and controller and swaps them in (audio is rebuilt or the new engine is handed to the running stream);
2. clears the undo history and drops `pending`, `gesture`, and `slider_gesture`;
3. restarts the lights watcher and the telemetry monitor on the new engine (the watcher subscription identity must include the display reader or an engine generation);
4. resets selection, pan, and zoom, and sets the positions from the file;
5. clears MIDI learn state.

If loading fails, the old patch stays running and untouched. The new engine is built only after the file parses.

If the replacement device opens but refuses to start after the old stream has faded out, Open keeps the previous document, selection and undo history. The app restarts that patch on its previous device with fresh DSP state, as for a failed device change. If that device also refuses, the patch stays editable with audio off and the error appears in the window. An edit that exceeded the engine's slot limit also stays in the idle editor so the player can correct it.

### Defaults for the dialogs

- **Extension:** `.ron`. Save As adds it if the user omits it. The filter shows `.ron` files.
- **Starting folder:** see [the last folder](#recent-files-the-last-folder-and-dropping-a-file). The Documents folder is the real one the system reports, which may have moved or have a translated name. It is where the default library folder lives.
- Save As to an existing file uses the dialog's own overwrite confirmation. If Save As adds the extension and that makes the name of another existing file, the app asks in the window: **Replace "<file name>"?** with **[Replace] [Cancel]**. Cancel stops the command that asked, and nothing is written.
- Save writes the patch where it was opened, except for examples (next).
- **Library patches open as copies** ([#182](https://github.com/brylie/LoomDSP/issues/182)). A file inside the app's **bundled patches folder**, the [library patches](patch-library.md), opens as an untitled patch with that content, named "<name> (example)" in the title. The app uses `patch-library/patches` beside the release executable (or beside `Kudelma.app` on macOS) when that folder contains patches. Otherwise it uses the checkout's `patch-library/patches`. The Linux release package puts a `.kudelma-bundled-library` marker in its patch folder, which identifies library patches opened from the download folder. The macOS disk image holds no patches ([releases](releases.md#downloads)). A file anywhere else is the player's own, even in a folder called `examples`, and Save writes it as usual. The app finds the folder once at start, and tests give it a temporary one. The copy is clean until edited. Save asks for a place, as Save As does, starting in the last folder used in a dialog, or otherwise the library folder. This applies to File > Open, a path given on the command line, and the control channel's `open`. *Why:* library patches are templates. Saving over one rewrites the file as canonical RON, which drops its comments (`Patch::to_ron` does not keep them) and leaves a diff in the repository. Matching the bundled folder, and not any folder name, keeps a player's own `~/Music/examples/set.ron` working with plain Save. Keeping comments would need a comment-preserving RON editor, which is out of scope. To change a library patch on purpose, use Save As and choose the same path. The `<name>.saved.ron` behaviour went away earlier.

### When something fails

Failures show in a message inside the window with the reason and one **OK** button, and the status bar repeats it.

| Failure | Message |
|---|---|
| Open: cannot read (no permission, missing) | Could not open "<name>": <system reason>. |
| Open: does not parse or does not load | Could not open "<name>": <the patch error, with line when known>. The current patch is unchanged. |
| Open: larger than 64 MB | Could not open the patch: <path>: the file is larger than 64 MB. The current patch is unchanged. *Why a limit:* audio is in files of its own, so a patch is text only. |
| Open: opens, but would be larger than 64 MB when saved | The patch opens, and a warning says: the patch is too large to save, because its file would be larger than 64 MB. Make it smaller to save your changes. *Why it can happen:* a file can be written shorter than the app writes it. |
| Open: audio past a hard limit, or a look at it that takes more than 30 seconds | Could not open "<name>": <the reason>. The current patch is unchanged. The reasons are in [module data](module-data.md#limits). |
| Save: audio files past their [limit](module-data.md#limits) | Could not save "<name>": its audio files would be larger than 10 MB. Your changes are not saved. Remove some audio, then save again. [Module data](module-data.md#limits) says when. |
| Save: larger than 64 MB | Could not save "<name>": its file would be larger than 64 MB. Your changes are not saved. The size is checked before any audio is written. Autosave has [its own message](autosave.md#when-a-write-fails). *Why:* what is saved must open again. |
| Save: cannot write | Could not save "<name>": <system reason>. Your changes are not saved. |

**Audio.** A patch with audio saves it in a folder beside it, before the patch itself ([module data](module-data.md#saving)). When that fails, the save fails: `Could not save "<name>": could not save audio to Song.audio: <reason>.` Nothing of the save is left, and the earlier patch keeps its audio. A save that has to write audio goes on while the player plays and edits. [Module data](module-data.md#a-save-that-waits) says what it does, and what New, Open, and Quit do meanwhile. A file that could not be read and could not be copied along does not fail the save. The status bar says so: `saved /home/ana/Song.ron. "Old.audio/a-6-table.1.flac" was not copied: <reason>`.

A failed save keeps the unsaved mark. A save writes to a temporary file in the same folder and renames it, so a full disk cannot leave a half-written patch. *Why:* a user's only copy must survive a failed save.

### Dialog crate

[`rfd`](https://crates.io/crates/rfd) (MIT or Apache-2.0). It supports macOS, Windows, and Linux (portal or GTK). To check before building: `cargo deny check` on all three platforms, and that the Linux backend does not pull in a GPL or LGPL crate (GTK3 is a system library, loaded at run time, not linked source; confirm with deny). The file pickers are the blocking `rfd` calls, run on the UI thread as the operating systems expect. Audio runs on its own thread and keeps playing while one is open. Two message boxes stay native: the credit question ([patch metadata](patch-metadata.md)), which is skipped when it cannot be shown, and the crash recovery question ([autosave](autosave.md)), which runs before the window exists. On Linux those two need `zenity` or `kdialog`.

## Rules

1. **Never lose a patch silently.** Every path that would drop unsaved changes asks first. *Why:* work is the user's most expensive thing.
2. **A failed open changes nothing.** *Why:* a typo in a file must not kill the patch the user is playing.
3. **A failed save keeps the mark and the old file.** This holds also for a save that [waits](module-data.md#a-save-that-waits) for its audio. *Why:* see above.
4. **The engine parts follow the controller.** Anything that holds the engine's `Telemetry`, display reader, or probes is rebuilt on Open. *Why:* a stale subscription reads the old engine without any error.

## Acceptance criteria

- [ ] Given a patch with a moved module, when saved and reopened, then positions are restored (test with a temporary file).
- [ ] Given a clean patch, when a knob turns, then the title shows the mark; when saved, it clears.
- [ ] Given a saved patch, when an edit is made and undone, then the mark clears.
- [ ] Given unsaved changes, when New, Open, or window close is chosen, then the question appears; Cancel keeps everything.
- [x] Given unsaved changes, when a patch is opened, then the question comes after the file is chosen and names both patches. When the file does not open, no question comes (`whole_audio/tests/asked_last.rs`: `each_way_in_asks_last`, `a_patch_that_cannot_open_asks_nothing`).
- [ ] Given a file that does not parse, when opened, then the message appears and the current patch is unchanged.
- [ ] Given a read-only target, when saved, then the message appears and the mark stays.
- [ ] After Open, undo is disabled, and the lights and meters show the new patch (manual check).
- [x] Saving does not leave a `*.saved.ron` file next to examples. (`example_tests.rs`)
- [x] Opening a file inside the bundled examples folder gives an untitled patch with its content, and Save asks for a place. The example file is unchanged (test with a temporary examples folder). Closing the window after opening one asks nothing. (`example_tests.rs`; the control channel's `open` in `control/run.rs`)
- [x] Opening a file in some other folder that happens to be named `examples` is not a copy, and Save writes it in place (test). (`example_tests.rs`)
- [ ] `cargo deny check` passes with the dialog crate on macOS, Windows, and Linux (CI).
- [x] Given a tag, a value, or a MIDI range typed but not committed, when the question's Save is chosen, then the file holds it, and one undo takes back a committed value. (`drafts/tests.rs`, `question/tests.rs`)
- [x] Given a draft that cannot commit, when the question's Save is chosen, then the file on disk is unchanged, the app has not quit, and the focus is on the field, which keeps its text and whose node's description gives the reason. Don't Save quits; Cancel keeps the draft and its focus. (`drafts/tests.rs`)
- [x] Given a draft in a focused field, when Save or Save As is chosen, by its shortcut or a press on its button, then the draft is saved and the field keeps the focus; a draft that cannot commit stops the save the same way. The control channel's `save` too. (`drafts/tests.rs`, `control/tests.rs`)
- [x] Given a clean patch with only a draft, when the window is closed, then the question appears, and Don't Save quits without writing. New asks too. (`drafts/tests.rs`)
- [x] Given a clean patch, when a draft is typed, then the title shows the mark, and the undo history has no new step; when Escape drops it, the mark clears. (`drafts/tests.rs`)
- [x] A draft alone writes no recovery copy, and a copy written while a draft is open leaves the draft out. (`autosave_tests.rs`)

## Recent files, the last folder, and dropping a file

**Status:** Implemented ([#184](https://github.com/brylie/LoomDSP/issues/184)), except that nobody has dropped a file on a real window yet.

- **Open recent ▸** is an item of the File menu, after Open…, turned off when the list is empty. It opens a submenu at its side, and File stays open ([submenus](visual-system.md#submenus)). The submenu lists the last 10 patches opened or saved, newest first, each by its name, the file name without `.ron`, with its folder on a second line, then a line and **Clear recent**. The folder starts with "~" for the home folder, and a folder too long for the row loses letters from its middle, shown as "…", so its end stays seen. The full path is the row's hover text and its description for a screen reader. Choosing a patch opens it, asking first about unsaved changes, as Open does. A missing file is shown dimmed and says so in words: its second line reads "Not found · " and its folder, and a screen reader hears ", not found" after its name; choosing it removes it from the list, with a status message, before any question. Whether a file is missing is checked when the submenu opens and again when one is chosen.
- **Clear recent** empties the list of patches at once, with no question, and closes the menus. It keeps the last folder. Open recent is then turned off until a patch is opened or saved. *Why no question:* the list is a shortcut; clearing it deletes no patch, and every patch stays where it was. *Why the last folder stays:* it is where Open and Save start, not a list of patches.
- **What is listed:** patches opened with Open, Your patches, a drop, or this list, patches saved, and a path on the command line in a normal windowed run, made absolute. Not examples opened as copies, not a failed open, and nothing done by a control channel script or a run with `--screenshot`, `--dump-ui`, or `--measure`. *Why:* the list is the player's own history, and a script must not change it.
- **The last folder.** Open and Save dialogs start in the current file's folder; otherwise in the last folder used in a dialog; otherwise in the library folder ([your patches browser](patch-metadata.md#your-patches-browser)). This holds for Save As on a patch with no file and on a copy of an example, with a free name from the patch name in that folder. A recovered copy still starts next to its file. *Why:* a player who keeps a project in one folder saves the next patch there. A patch saved outside the library does not show in Your patches.
- **Where they live:** `recent.ron` beside `preferences.ron` ([preferences](preferences.md)), written through a temporary file and a rename. It holds the list and the last folder. A file that does not read gives an empty list and a status line, and a failed write never stops an open or a save. *Why not the preferences file:* that file is written only when the player changes a preference, and the recent list changes with every open.
- **Dropping files on the window.** One `.ron` file opens, with the unsaved-changes question. Several files open the first `.ron` among them, whatever comes before it, and say `Opened "<name>". Drop one patch at a time.`, keeping any notes about what loaded differently. When no file is `.ron`, the app says `Only Kudelma patches (.ron) can be opened here.` A drop while a question is open is ignored, with a status line. Other overlays close only after a successful open, so Cancel changes nothing. *Why open and not insert:* inserting is the module browser's job ([sub-patches](sub-patches.md#library)). On Wayland, the window system library does not report dropped files yet ([#572](https://github.com/brylie/LoomDSP/issues/572)), so use Open or Recent there.
- **Acceptance:** the list holds 10, newest first, and survives a restart; a missing file is dimmed, says "Not found", and is removed when chosen; the dialog starts in the remembered folder; dropping one file opens it after the question, several open the first, others show the message (tests, and a manual check of dropping on each platform).

- If New or Open replaces the patch while a drop is still being collected, discard the pending drop and say “The dropped file was not opened: the patch changed first.”
- A successful drop closes Preferences through its usual close action, saving the name and cancelling panic learn. Cancel and failed opens leave Preferences as it was. New and Open keep the default licence chooser open over Preferences. The patch's own licence chooser closes with its patch.

## Out of scope

- Several patches in several windows (later; needs one engine per window).
- Autosave and crash recovery have their own spec: [autosave.md](autosave.md).
- Embedded assets (FR-FILE-06) and migrations (FR-FILE-02: in full from 1.0.0, where cheap in the 0.x releases, ADR-0097).
- Dropping a file on the window on Wayland, until the window system library reports it ([#572](https://github.com/brylie/LoomDSP/issues/572)).

## Settled

1. **Mark on moves.** Moves count, as above.
2. **Open in the same window or a new one.** The same window.
3. **Linux dialog backend.** *Leaning:* `rfd` with the XDG portal backend, to avoid linking GTK. Confirm with `cargo deny` and a test on a Linux desktop.
4. **Reuse the engine on Open.** Rebuilding the engine is simple; reusing it with a cleared graph keeps the audio stream running. *Leaning:* rebuild and hand the new engine to the stream, if the audio host allows swapping an engine; otherwise reopen the stream.
5. **Drafts at a save** ([#897](https://github.com/brylie/LoomDSP/issues/897); Brylie, 2026-11-25). A draft that cannot commit at the question's Save: "Block and show error". Plain Save and Save As: "Yes, same rule". An open draft by itself makes Close, New, and Open ask: "Yes, a draft counts". It also sets the title's mark: "Yes, mark it". See [Asking before losing work](#asking-before-losing-work), Text still being typed.
