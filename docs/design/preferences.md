# App Preferences Specification

A per-machine preferences file and window for the desktop app, so a player sets things like output safety once and the app remembers them.

- **Kind:** living specification.
- **Status:** Implemented. Built with [Audio and MIDI devices](#audio-and-midi-devices) in #26 (#275, #276), and agreed after it: the [open points](#settled-points) are settled as built. The manual checks are still to do. [Reduced motion](#reduced-motion) is **Implemented** with [#946](https://github.com/brylie/LoomDSP/issues/946) (Agreed at the M2.5 plan sign-off, 2026-11-29).
- **Decision behind it:** None. Builds on [ADR-0019](../adr/0019-output-safety-stage.md), which says the output safety mode belongs to the machine, not the patch.
- **Use case and requirements:** UC3 (perform live), FR-APP-01 (desktop app, with audio and MIDI device selection), FR-MIDI-01, FR-PERF-08, NFR-SND-02, NFR-UX-09 (reduced motion).
- **Background:** [Output safety explainer](../learn/output-safety.md), for the first setting. For reduced motion, the explainer [Reduced motion](../learn/reduced-motion.md).
- **Prior art:** most desktop apps keep settings in a file in the operating system's per-user settings folder, and open a settings window with Cmd+, on macOS. We use only those conventions.
- **Issues:** follows [#131](https://github.com/brylie/LoomDSP/issues/131); [#201](https://github.com/brylie/LoomDSP/issues/201) (output safety), [#26](https://github.com/brylie/LoomDSP/issues/26) (devices), [#946](https://github.com/brylie/LoomDSP/issues/946) (reduced motion).
- **Code:** the file in `crates/kudelma-app/src/preferences.rs`; window messages in `crates/kudelma-app/src/settings.rs`, the view and its data in `settings/{view,model}.rs`, and state that survives an engine restart in `settings/rig.rs` and `settings/rig/`; devices in `crates/kudelma-app/src/devices.rs`. Tests: the `tests` modules of those three files.

<!-- Spec first: agree on this before building. Keep it true as the code is
     built. See README.md in this folder. -->

## Goal

"My audio interface sends control voltages to my modular, so I run with output safety off. I don't want to type a flag every time I start Kudelma. And when I play through the PA at a gig, I want to turn safety back on from inside the app, without restarting."

The app needs one place for settings that belong to this computer and its hardware, not to a patch. Output safety is the first. Audio and MIDI devices are the second ([their own section](#audio-and-midi-devices)). Others can follow later (see Out of scope).

## Terms

- **Preference:** a setting that belongs to the machine (the operating-system user account on this computer). It is never stored in a patch.
- **Preferences file:** the file that holds the preferences.
- **Saved value:** the value in the preferences file.
- **Effective value:** the value the app uses now. It is the saved value, unless a command-line flag sets it for this run.

## Behaviour

### Where the file lives

One file, `preferences.ron`, in the operating system's per-user settings folder:

| OS | Path |
|---|---|
| macOS | `~/Library/Application Support/Kudelma/preferences.ron` |
| Windows | `%LOCALAPPDATA%\Kudelma\preferences.ron` |
| Linux and other Unix | `$XDG_CONFIG_HOME/kudelma/preferences.ron`, or `~/.config/kudelma/preferences.ron` when `XDG_CONFIG_HOME` is unset or empty |

The app creates the folder when it first writes the file.

A command-line flag `--preferences <file>` uses another file instead. *Why:* tests must not read or change the real file, and a player may keep one file per rig (for example "studio" and "stage").

### Format

RON, like patches (ADR-0008):

```ron
(
    version: 1,
    output_safety: "low-latency",
    show_activity: true,
)
```

| Field | Values | Default |
|---|---|---|
| `version` | `1` | `1` |
| `output_safety` | `"low-latency"`, `"clean"`, `"off"` | `"low-latency"` |
| `show_activity` | `true`, `false` | `true` |
| `author` | Your name, as text, for example `"Ada Lovelace"` | `""` (not set) |
| `default_license` | `Some("<SPDX expression>")`, or `None` | `None` (no default) |
| `library` | `Some("<folder>")`, or `None` | `None`: `Kudelma/Library` in your Documents folder |
| `reduced_motion` | `FollowSystem`, `On`, `Off` | `FollowSystem` |

`author`, `default_license`, and `library` are described in [patch metadata](patch-metadata.md#defaults-preferences). A `default_license` that is not a valid SPDX expression falls back to no default, with the usual note, so the app never starts a patch with a licence the player did not choose.

Values use the same spelling as the `--output-safety` flag. *Why:* one name for each mode in the docs, the flag, and the file, so a player who edits the file by hand does not have to learn a second spelling.

A missing field takes its default. *Why:* a file written by this version stays valid when a later version adds fields, and a hand-written file can hold only the field the player cares about.

The **Show signal activity on ports** switch saves `show_activity`. Changing it updates the running engine's probes without rebuilding the engine. Future engines use the saved choice. See [Signal activity on ports](panels.md#signal-activity-on-ports).

The **Reduced motion** list saves `reduced_motion` ([Reduced motion](#reduced-motion)). A value the app does not know falls back to `FollowSystem`, as [Reading the file](#reading-the-file) says for any field, with the same note, as `patch_map` gives today: `Preferences: unknown reduced_motion <value>. Using FollowSystem.` *Why:* Follow system is the default, and it gives a player who set reduced motion for their whole computer what they asked for.

### Reading the file

The app reads the file once, at start, before it builds the first engine.

| Situation | What the app does | What the player sees |
|---|---|---|
| No file | Uses the defaults. Does not create the file. | Nothing. |
| File reads and parses | Uses its values. | Nothing. |
| Cannot read (no permission, a folder in its place) | Uses the defaults. | Status bar: `Could not read preferences "<path>": <system reason>. Using defaults.` |
| Does not parse | Uses the defaults for every field. | Status bar: `Could not read preferences "<path>": <the parse error, with line when known>. Using defaults.` |
| Parses, but one field has a value the app does not know (for example `output_safety: "loud"`) | Uses the default for that field and the file's values for the others. | Status bar: `Preferences: unknown output_safety "loud". Using "low-latency".` |
| Field the app does not know | Ignores it. | Status bar: `Preferences: ignored unknown setting "<name>".` |

A problem with the file never stops the app from starting, and never shows a modal. *Why:* on stage, the player must get to a playing app. A broken settings file is not worth blocking that, and the status bar is enough to notice it later.

When a field falls back to its default, it falls back to the safe choice. For output safety that is Low latency, so a broken file turns protection on, never off. *Why:* the stage exists for the case nobody planned for (ADR-0019, rule 1).

### Writing the file

- The app writes the file only when the player changes a preference. It never writes at start or at exit. *Why:* a player who never opens the window never gets a file, and a read-only home folder causes no errors.
- It writes the whole file, with every field, including defaults. *Why:* a player who opens the file sees every setting there is.
- It writes to a temporary file in the same folder and renames it, as Save does for patches ([files.md](files.md)). *Why:* a crash or a full disk cannot leave half a file.
- If the file could not be parsed at start, the first write first renames the old file to `<name>.broken.ron` in the same folder, where `<name>` is the file's name without `.ron`. So `preferences.ron` becomes `preferences.broken.ron`, and `--preferences stage.ron` gives `stage.broken.ron`. This replaces an older backup of the same file only. *Why:* the player may have edited it by hand. Their edits should not vanish just because they changed a setting, and one rig's backup must not overwrite another's.
- If the write fails, the new value still applies for this run. Status bar: `Could not save preferences "<path>": <system reason>. The change applies until you quit.`

### The command-line flag

`--output-safety low-latency|clean|off` stays. It sets the effective value for this run only and does not change the saved value. The flag has no default value. When it is left out, the saved value applies. When it is given, even as `low-latency`, it wins. *Why:* today the flag defaults to `low-latency`, so the app could not tell "not given" from "given as low-latency", and the saved value would never apply.

| Flag | Saved value | Effective value | File after the run |
|---|---|---|---|
| none | `clean` | Clean | `clean` |
| `--output-safety off` | `clean` | Off | `clean` |
| none | no file | Low latency | no file |

*Why the flag wins:* a flag is a deliberate choice for this one run, typed now. It is also how a player rescues a run without editing files, and how scripts and tests get a known mode whatever the machine has saved.

If the player changes the setting in the Preferences window during a run started with the flag, the new choice applies, is saved, and wins for the rest of the run. *Why:* the window is also a deliberate choice, and it is the newer one.

### The Preferences window

| How to open it | |
|---|---|
| Toolbar | **Preferences…**, the last item of the File menu, with its shortcut beside it. |
| Shortcut | Cmd+, on macOS, Ctrl+, on Windows and Linux. Works anywhere in the window. |

It opens as a modal panel over the canvas, like the app's other dialogs. Esc or a **Close** button closes it. Audio keeps playing while it is open.

The panel has two sections: Output safety, described here, and [Audio and MIDI devices](#audio-and-midi-devices). A **New patches** section at the end holds **Your name** (saved on Enter or when the window closes) and the **Licence** default, with a **Choose** button that opens the [licence chooser](patch-metadata.md#licence-chooser).

**Output safety.** A select under the section's heading, the width of the lists below, with three choices. Each has a line that says what it does: the open list shows it under each choice, as a menu item's second line, and the chosen choice's line shows under the closed select in the quiet colour, so the reason a choice is safe is never hidden. *Why a select:* named choices are a compact select list, not radio rows (Brylie's rule for named choices; the navigator's and the designer's ruling for this window, 2026-12-19).

| Choice | Its line |
|---|---|
| Low latency (default) | Catches accidents. No added latency. May distort briefly when it acts. |
| Clean | Transparent limiting. Adds 2 ms of latency. |
| Off | No protection. The raw patch output, clipped to -1 to 1. |

When the effective value comes from the command-line flag, a line under the section says: `Set by --output-safety for this run.` The selected choice shows the effective value.

**Patch map** chooses when the canvas shows its overview. Auto, the default, shows it when the level extends beyond the view. Always keeps it visible. Hidden hides it. The View menu's three map items set the same saved choice, and M cycles it. See [Canvas accessibility](canvas-accessibility.md#8-the-map).

**Reduced motion** is a list under Patch map: Follow system (the default), On, and Off ([Reduced motion](#reduced-motion)).

**With a screen reader:** the window is a dialog named "Preferences", with its parts in screen order. Output safety is a combo box whose chosen mode's line is its description, and whose options carry their lines as descriptions too; the seven lists (device, sample rate, buffer size, audio input, patch map, reduced motion, and clock source) are combo boxes that say their chosen option and step one option at a time with Increment and Decrement; each MIDI input is a switch named by its port, and so is each **Send clock**, named "Send clock to" and the output. **Your name** is a text field; a screen reader's new text is kept as typed text is, and saved on Enter or when the window closes, as a browser's text field does, where a screen reader's new value is input and the change comes on leaving. The lists offer Expand and Collapse too, and open as by keyboard. After a list's step fails, the next step goes on from the option that failed, so a device that cannot be used never blocks the ones after it ([UI layer](ui-layer.md), section 7, rules 15 and 27).

A choice applies as soon as it is clicked. There is no Apply or OK button. *Why:* the player hears the change at once and can compare modes while a patch plays. One setting does not need a two-step form.

### Keys and focus

**Status:** Implemented (`settings/panel.rs`). The criteria below are tests in `settings/panel/tests.rs`.

The window is a modal dialog, by the WAI-ARIA dialog pattern ([APG Dialog (Modal)](https://www.w3.org/WAI/ARIA/apg/patterns/dialog-modal/)). Its parts are the runtime's elements: a select for output safety, a switch for each setting that is on or off ([visual system, Switches](visual-system.md#switches)), a select for each list ([UI layer](ui-layer.md), section 5, rules 16 to 18), a field for **Your name**, buttons, and one scroll container for everything under the title row.

- **Focus on open** goes to **Close**, the first stop, which is the APG's default, with `Effects::focus_as_input`: a ring when the window was opened from the keyboard (Cmd+,), none when from the pointer, as in [help](help-pages.md#keys-links-and-focus). The body scrolls from **Close** (`Element::scrolls_from`, [UI layer](ui-layer.md), section 5, rule 12), so Up, Down, Page Up, Page Down, Home, and End read on from there before the first Tab. *Why not the dialog itself:* focus must be on a stop, and with nothing focused the scroll keys reached nothing, which help found (#880).
- **Tab** and Shift+Tab move through the stops in reading order and stay inside the dialog, wrapping at the ends: **Close**; **Output safety**; **Show signal activity on ports**; **Patch map**; **Reduced motion**; **Device** and **Refresh**; **Sample rate**; **Buffer size**; the audio input list when it shows; **Clock source**; each MIDI input's switch; each **Send clock** switch; **Learn** (or **Cancel**) and **Clear**; **Your name**; **Choose**. A turned-off control is no stop: **Clear** with no trigger set, or a list with no options ([UI layer](ui-layer.md), section 6, rule 2).
- **Output safety** is a select like the lists below (the select-only combobox pattern, UI layer, section 6, rule 12): Down, Up, Space, or Enter opens it on the chosen mode, the arrows move the highlight and stop at the ends, and Enter chooses. A choice applies at once, with the 10 ms dip of [Changing the mode at run time](#changing-the-mode-at-run-time); the engine still clips the output to -1 to 1 in Off. *Why a choice waits for Enter:* moving through the open list changes nothing, so a player reading the lines never turns protection off by passing over Off.
- **The lists** follow the select-only combobox pattern (UI layer, section 6, rule 12). A choice applies when it is made, as a click does: Enter, Space, or Tab on a highlighted device starts the new stream at once, and moving the highlight changes nothing. After a list's choice fails (a device that cannot be opened), its list opens with the failed option highlighted, and a screen reader's Increment and Decrement step from it, so a device that fails never blocks the ones after it. The app gives that list the failed option as its step's start (`Select::steps_from`, UI layer, section 5, rule 18), from the model's `Picks::failed`, and the reason stays a line under the lists (`preferences/body/note/audio-error`), so a reader in the window hears the failure that the status line, hidden under it, also shows (UI layer, section 7, rule 27).
- **Switches** toggle with Space ([APG Switch](https://www.w3.org/WAI/ARIA/apg/patterns/switch/)).
- **Your name** is a single-line field. Enter saves it, as closing the window does. Its own keys are the field's (UI layer, section 6, rule 6). Cmd+, still closes the window from it, saving the name, since it is one of the window's own shortcuts.
- **Escape** closes an open list first, then the window, saving the name, as **Close** does. Focus returns to what had it before the window opened, if it is still a stop; otherwise to the first stop of its panel, or to the canvas (UI layer, section 6, rule 4).
- **A press on the backdrop does nothing.** It does not close the window, as today. A press there, or on the box between parts, leaves the focus where it was, so Tab goes on from the user's place ([UI layer](ui-layer.md), section 6, rule 3: over an overlay, a press on no stop keeps the focus). *Why:* the window holds choices that restart the audio, and a stray click beside it should not throw away a half-typed name or close it while the player reaches for a control.
- **Clear** turns itself off when it clears the trigger, so the focus moves to **Learn**, the stop before it, rather than falling back to **Close** at the top (UI layer, section 6, rule 2).
- **Learn** while a trigger is being learned says **Cancel**. Closing the window cancels the learn, as today.
- **The licence chooser** is an Overlays panel that opens over the window from **Choose**, with the focus inside it. When it closes, the focus returns to **Choose** with the ring it had (UI layer, section 6, rule 4).
- **Scrolling:** moving the focus to a part out of view scrolls it into view (UI layer, section 5, rule 12). The wheel over a closed list scrolls the window, never the list's choice.
- **UI IDs:** the parts under the title row move under the scroll container, `preferences/body`, as help's and the licence chooser's do: `preferences/body/device`, `preferences/body/midi/<port>`, and a note by its own key, `preferences/body/playing`. A note has no `note` key above it: two siblings cannot share a key, and the notes sit in several sections of one body. **Close** stays `preferences/close`. This is a break for anything that names a part by its old ID, such as a control channel script; the move's pull request lists it.
- **On the web and in a plugin**, Tab stays inside the dialog and Escape is the way out (WCAG 2.2, SC 2.1.2), as for help and the question.

### Changing the mode at run time

When the player picks a new mode:

1. The app saves it (see Writing the file).
2. The app calls `Controller::set_output_safety` with the new mode, if an engine is running. The engine dips the output to silence over 10 ms, changes mode, and fades back over 10 ms ([output-safety.md](output-safety.md), rule 9). It never clicks.
3. Every engine the app builds afterwards (New, Open, a device change) uses the new mode.

Picking the mode that is already in effect does nothing: no write, no command, no dip.

If the command queue is full, the app tries again on its next update until the command is sent. *Why:* the queue drains every audio block, so it frees within milliseconds. Dropping the command would leave the window showing one mode while the engine runs another.

With `--no-audio`, there is no engine to tell. The choice is saved and used by the next engine.

### Reduced motion

**Status:** Implemented with [#946](https://github.com/brylie/LoomDSP/issues/946) (Agreed at the M2.5 plan sign-off, 2026-11-30).

"Bright, moving pictures make me feel sick, so I turned motion off on my computer. Kudelma should know that without my asking."

Reduced motion stops what moves on its own on the canvas: with it on, no face sweeps, scrolls, or flashes, and moving marks step instead, the marks that follow modulation and lights drawn at their brightness among them; a trigger light holds for 250 ms instead of flashing, at any tempo and with the transport stopped; and the scope, the Level Meter's level history, the XY Scope, and the Spectrum widget and face each show a still snapshot, refreshed once a second and labelled with its age. Level meters keep their ballistics, and a port's activity ring needs no other form ([module faces](module-faces.md#reduced-motion)). It changes motion only. The sound is the same, and every value still shows, as a still picture or as text (NFR-UX-09).

| Choice | Line under it |
|---|---|
| Follow system (default) | Uses your computer's setting. The line then says which: "Your system asks for reduced motion. Choose Off to override.", "Your system shows full motion.", or "Your system gives no setting, so full motion is shown. Choose On to reduce it." On Linux, for up to half a second after start: "Reading your system's setting." |
| On | Nothing on the canvas sweeps, scrolls, or flashes. Scopes, histories, and spectra show still snapshots. |
| Off | Faces, modulated marks, lights, scopes, histories, and spectra move as the patch plays. |

- **Follow system** reads Reduce motion on macOS, the animation effects setting on Windows, and on Linux the desktop portal's reduced-motion setting (`org.freedesktop.appearance`, `reduced-motion`) on a desktop that gives one. For up to half a second after the app starts on Linux, while that first read is on its way, motion is reduced and the line says "Reading your system's setting." (below). When the system has no such setting, or the app cannot read it, Follow system means Off, and the line says "Your system gives no setting, so full motion is shown. Choose On to reduce it." *Why:* a player who set it once for their computer should not set it again for Kudelma; a system that gives no setting asks for nothing, and the line says what that means, so the player knows to choose On.
- **When the system's setting changes while the app runs,** Follow system follows it the next time the app's window gains focus. The app reads the system's setting when it starts and each time its window gains focus, and at no other time. *Why:* a player changes the setting in the system's own settings window, then comes back to the app, so the change shows as they return.
- **On and Off** win over the system's setting, for a player who wants Kudelma to differ from their other apps.
- **A choice applies at once,** as the window's other choices do. It never touches the engine or the sound.
- **The keys** are the list's, as for Patch map ([Keys and focus](#keys-and-focus)).
- **Decided:** what it covers (Brylie, 2026-11-29, widened on 2026-11-30): everything that moves on its own on the canvas, which is the faces built, trigger lights, the scope, the Level Meter's level history, the XY Scope, and the Spectrum widget, and the marks that follow modulation and lights drawn at their brightness (stepping every 250 ms), while level meters keep their ballistics. A light holds 250 ms at any tempo and with the transport stopped (Brylie, 2026-11-30). How often a snapshot refreshes (navigator, 2026-11-29) and the lines under the list (plan review, 2026-11-30), as written above. On Linux, while the first read is on its way, Follow system reports Reading for at most 500 ms and treats it as motion reduced, the safe side (navigator, 2026-11-30). The details are in [module faces](module-faces.md#reduced-motion).
- **How the app knows the system's setting**. The window shell reads it at start and each time the window gains focus, and the runtime hands it to the app as a window event ([UI layer](ui-layer.md), section 2, rule 12): Reduce, Allow, or Unknown. The app resolves the choice: On and Off are themselves; Follow system is On for Reduce and Off for Allow and Unknown. On Linux the read is a D-Bus call to the desktop portal, so it runs off the UI thread; on macOS and Windows it answers at once (UI layer, section 2, rule 12). **While the system is being read, Follow system is On** (navigator, 2026-11-30). Only the Linux shell reports `Reading`, and only until its first read answers or 500 ms pass, so a player who asked their system for reduced motion never sees a face sweep in the first half second. With no answer by then the shell reports `Unknown`, and full motion shows; an answer that comes later is applied when it comes, so a slow desktop portal still gets its say. A read when the window gains focus that fails or does not answer keeps the last value. The line under the list says "Reading your system's setting." while it lasts. Every other driver reports Reduce, Allow, or Unknown from the start, so the three lines above are the only ones it ever shows. *Why:* a wrong start costs that player more than a still face costs anyone else for half a second. The line under the list reads the same value, so it says "Your system asks for reduced motion. Choose Off to override.", "Your system shows full motion.", or "Your system gives no setting, so full motion is shown. Choose On to reduce it." The resolved value goes to the canvas with its model, and nothing reaches the engine. Tests give the system's value through the test driver, never from the machine.

## Rules

1. **Preferences belong to the machine, never the patch.** Opening, saving, or creating a patch never writes preferences, and a patch cannot hold one. Opening a patch never reads them. Only the [patch metadata](patch-metadata.md#defaults-preferences) preferences are read for a patch: a new patch copies `author` and `default_license` into its own fields once, Save reads `author` to offer credit, and Save As starts in `library`. The patch keeps the copied values, not a link to the preferences. *Why:* ADR-0019, rule 2. A patch from someone else must not change the player's protection.
2. **The preferences store lives in `kudelma-app`.** No engine crate reads or writes the file. *Why:* hard rule 6. The engine crates stay portable and file-free. The app reads the file and passes plain values into `EngineConfig` and the `Controller`.
3. **A problem with the file never blocks start and never turns protection off.** A file that cannot be read or parsed gives the defaults for every field. A field with a value the app does not know falls back to its default alone, and the other fields keep their values. Defaults are the safe choice. *Why:* see Reading the file.
4. **The app writes only on a change, atomically.** *Why:* see Writing the file.
5. **A command-line flag sets the effective value for one run and is never saved.** *Why:* see The command-line flag.
6. **A change at run time reaches the running engine through `Controller::set_output_safety`, and the app never rebuilds the engine for it.** *Why:* rebuilding would restart every module's state and cut the sound. The command was built so the change is click-free.
7. **The format is versioned from the start.** *Why:* the patch format learned this (ADR-0008). Preferences are simpler, but a version field costs nothing now and is hard to add later.

## Acceptance criteria

Tests point `--preferences` (or the loading function behind it) at a temporary folder. They never touch the real file.

- [x] Given no preferences file, when the app starts, then the mode is Low latency and no file is created.
- [x] Given a file with `output_safety: "clean"`, when the app starts, then the first `EngineConfig` has `OutputSafety::Clean`.
- [x] Given a file that does not parse, when the app starts, then the mode is Low latency, the status bar shows the error, and the file is unchanged.
- [x] Given that broken file, when the player picks Clean, then the old file is now `preferences.broken.ron` and `preferences.ron` holds `clean`.
- [x] Given broken files `studio.ron` and `stage.ron` in one folder, when the app runs once with each through `--preferences` and the player changes a setting each time, then the folder holds `studio.broken.ron` and `stage.broken.ron`, each with its own old contents.
- [x] Given `output_safety: "loud"` and a valid later field, when the app starts, then the mode is Low latency, the later field is used, and the status bar names the bad value.
- [x] Given a saved `clean` and `--output-safety low-latency`, when the app starts, then the engine runs Low latency. Given a saved `clean` and no flag, then it runs Clean.
- [x] Given a saved `clean` and `--output-safety off`, when the app starts, then the engine runs Off, the window shows Off with the flag note, and after quitting the file still holds `clean`.
- [x] Given a running engine, when the player picks Off, then the app sends one `SetOutputSafety(Off)` command, writes the file, and the next patch it opens builds its engine with Off.
- [x] Given the mode already in effect, when the player picks it again, then no command is sent and the file's modification time does not change.
- [x] Given a folder that cannot be written, when the player picks Clean, then the engine runs Clean and the status bar says the change applies until quit.
- [x] Given the default paths, then on each OS the path matches the table in Where the file lives. (Unit test of the path function, with the environment variables set by the test.)
- [x] Opening the window focuses Close, with a ring only when opened by keyboard; Down and Page Down from Close scroll the body; Tab and Shift+Tab cycle the stops in the order of [Keys and focus](#keys-and-focus) and stay inside (test).
- [x] The output safety select opens with Down and chooses with Enter; the choice is saved and the engine runs it, and the list stops at Off, the last (`the_safety_select_chooses_off_included`). Its node is a combo box with the chosen mode's line as its description (`preferences_is_a_dialog_of_named_parts`).
- [x] A list opened by keyboard and closed with Enter chooses its highlighted option; Escape closes it with no choice, and a second Escape closes the window (test).
- [x] After a device fails to open, its list opens on the failed device, Increment steps from it, and the reason shows under the lists (test, through the `devices::Host` fake, never a real device's name).
- [x] Escape and Cmd+, from **Your name** save the typed name and close the window; focus returns to what had it (test).
- [x] A press on the backdrop leaves the window open; **Clear** moves the focus to **Learn** (test).
- [x] Closing the licence chooser opened from **Choose** puts the focus back on **Choose**, whatever had the focus when it opened (test).
- [x] Given no `reduced_motion` in the file, or a value the app does not know, the choice is Follow system, and an unknown value is named in the status bar; given `On`, faces step as their reduced-motion forms say, trigger lights hold for 250 ms, and the scope, the level history, the XY Scope, and the Spectrum widget and face each show a still snapshot refreshed once a second and labelled with its age, whatever the system reports; a choice is saved and applies at once (test, with the system's setting given by the test, never read from the machine). M2.5. Tests: `reduced_motion_reads_and_falls_back_to_follow_system`, `reduced_motion_follows_the_system_unless_chosen`, `a_motion_choice_reaches_the_watchers_whatever_the_system_reports`, and the `with_reduced_motion_*` tests in `faces`, `lights`, and `monitor`.
- [x] Under Follow system, while the system's motion setting is `Reading`, motion is reduced and the line says "Reading your system's setting."; an `Unknown` after it shows full motion, and a `Reduce` or `Allow` that follows the `Unknown` applies at once; a driver that never reports `Reading` starts from its first value (test, with the values given by the test). On Linux the portal read runs off the UI thread, one at a time; the first read reports `Reading` until it answers or 500 ms pass, then `Unknown` if it has not answered or has failed; an answer is applied whenever it arrives, the first read's late answer included; a read on window focus that fails or never answers keeps the last value; and a read that never returns holds its slot, so no second read starts (test in `kudelma-ui` over the read's answer handling, with a fake bus). M2.5. Tests: `reduced_motion_resolves_with_the_system`, and `kudelma-ui`'s `shell/motion/tests.rs` over the read's answers.
- [x] Under Follow system, the line under the list says what the system reports, and "Your system gives no setting, so full motion is shown. Choose On to reduce it." when it reports nothing; a change the system reports takes effect when the window gains focus (test, through the test driver). M2.5. Tests: `reduced_motion_resolves_with_the_system`, `reduced_motion_follows_the_system_unless_chosen`.
- [ ] **Manual check.** On macOS, Windows, and Linux: Cmd+, or Ctrl+, opens the window. With Noise at gain 4 playing, switching between all three modes dips and returns without a click, and the level changes as expected (under the ceiling in Low latency and Clean, clipped in Off). After restarting the app, the last choice is still selected.

## Audio and MIDI devices

The second section of the Preferences window: which audio output plays the patch, at which sample rate and buffer size, and which MIDI inputs play it. The app remembers the choice between runs.

- **Status:** Implemented in #26 (#275, #276), except the manual check. It builds on the file, flag, and window rules above, which were built with it.
- **Use case and requirements:** UC3 (perform live), FR-APP-01, FR-MIDI-01.
- **Issues:** [#26](https://github.com/brylie/LoomDSP/issues/26). Related, not built here: [#27](https://github.com/brylie/LoomDSP/issues/27) (MIDI hot-plugging, FR-MIDI-08), [#28](https://github.com/brylie/LoomDSP/issues/28) (audio device loss, FR-APP-04), [#29](https://github.com/brylie/LoomDSP/issues/29) (audio input), [#163](https://github.com/brylie/LoomDSP/issues/163) (`kudelma play` opens every MIDI input).
- **Code:** `crates/kudelma-app/src/devices.rs` (the `Host` trait, what is offered, the choice at start, and a fake host for tests), `crates/kudelma-app/src/settings/rig/output.rs` (restarting audio), `settings/rig/recovery.rs` (lost outputs), and `settings/rig/midi.rs` (MIDI inputs and clock routing), and `crates/kudelma-host-desktop` (`outputs`, `RunningAudio::stop`, `MidiConnection::close`). `kudelma play` keeps its own `--device`, `--sample-rate`, `--buffer`, `--midi`, and `--no-midi`.

### Goal

"At home I play through my laptop speakers. In the studio I use my USB interface at 96 kHz with a small buffer, so the keys feel tight. I want to pick the interface once and have Kudelma use it next time. I have two keyboards plugged in, and one of them is a drum pad I use with another program, so I want to turn that one off."

### What is saved

Two new fields in `preferences.ron`. They hold the player's choice, not what the app found at start (see Rule D2).

```ron
(
    version: 1,
    output_safety: "low-latency",
    audio: (
        device: Named("MOTU M4"),
        sample_rate: Hz(96000),
        buffer: Frames(128),
    ),
    midi: (
        off: ["Pad Controller MIDI 1"],
        clock_source: Some("Drum machine"),
        send_clock: ["Synth"],
    ),
)
```

| Field | Values | Default |
|---|---|---|
| `audio.device` | `SystemDefault`, or `Named("<full device name>")` | `SystemDefault` |
| `audio.sample_rate` | `DeviceDefault`, or `Hz(<rate>)` | `DeviceDefault` |
| `audio.buffer` | `DeviceDefault`, or `Frames(<size>)` | `DeviceDefault` |
| `midi.off` | A list of full MIDI input names | `[]` (every input on) |
| `midi.clock_source` | `None` or one full input name | `None` (Internal) |
| `midi.send_clock` | A list of full MIDI output names | `[]` (every output off) |
| `panic` | `None`, `Some(Cc(<channel>, <controller>))`, or `Some(Note(<channel>, <note>))`, channels from 0 ([panic](panic.md#midi-trigger)) | `None` |

- `SystemDefault` follows the operating system's choice, and changes when the player changes it there. `Named` sticks to one device. *Why:* a laptop player wants "whatever macOS is set to". A studio player wants "the interface, never the speakers". They are different choices, and both need a way to say so.
- A device is matched by its full name, exactly. *Why:* `kudelma play --device` matches part of a name, which is quick to type but can pick the wrong one of two similar interfaces. A saved choice is made by clicking, so the full name is known.
- MIDI saves the inputs that are **off**, not the ones that are on. *Why:* a controller the app has never seen plays at once, with no trip to the Preferences window. This is what the app does today, what #163 proposes for `kudelma play`, and what #27 needs when a controller is plugged in on stage.
- A bad value in one of these fields falls back to that field's default, like any other field (Reading the file).

### The window section

Below Output safety:

**Audio output**

| Control | Choices |
|---|---|
| Device | **System default (`<name of the current system default>`)**, then every output device by name. |
| Sample rate | **Device default (`<rate>` Hz)**, then the rates this device offers (see Rule D4). |
| Buffer size | **Device default**, then the sizes this device offers. Each size shows its time at the chosen rate, for example `128 frames · 1.3 ms`. |

A line under the section shows what is playing now: `Playing on "MOTU M4" at 96000 Hz, 128 frames (1.3 ms).` With `--no-audio` it says `Audio is off for this run (--no-audio).` With `--fake-audio`, `No device for this run (--fake-audio).` In both cases the controls still change the saved value.

The device list is read when the window opens, and again from a **Refresh** button next to it. *Why:* asking the system for devices can take a moment on some systems, so it is not done every frame. Live device changes are #27 and #28.

**MIDI inputs**

One row per MIDI input, with a switch: on is on. Under them: `New MIDI inputs are on until you turn them off.` An input that is in `midi.off` but not plugged in now is not listed. It stays in the file.

With no MIDI inputs: `No MIDI inputs found.`

**Clock source** offers Internal and the open MIDI inputs. Under the MIDI inputs, each MIDI output has a **Send clock** switch. The rig remembers these choices even when a device is absent. See [MIDI clock](clock.md#midi-clock) for transport and reconnection rules.

There is no channel filter here. *Why:* the MIDI Note module already has a Channel parameter, and a MIDI learn mapping matches one channel ([midi-learn.md](midi-learn.md), rule 5). A second filter on the input would be a second place to look when a note does not play.

### What a change does

Each choice applies as soon as it is made, and is saved, like Output safety.

| Change | What happens |
|---|---|
| Turn a MIDI input on or off | That input is opened or closed. Notes held on an input that is turned off are released. Audio does not stop. |
| Device, sample rate, or buffer size | The app restarts audio on the new settings (below). |
| A higher sample rate, with much audio in the patch | Audio that no longer fits in memory is silent until the rate is lower ([module data](module-data.md#another-sample-rate)). |
| A value that is already in effect | Nothing: no write, no restart. |

**Restarting audio.** The engine runs inside the audio stream and is built for one sample rate, so a new device, rate, or buffer size needs a new stream and a new engine. The app:

1. Opens the new device first. If that fails, the old audio keeps playing, nothing is saved, and the status bar says why: `Could not use "MOTU M4" at 192000 Hz: <reason>. Still playing on "MacBook Pro Speakers".` The window says it too, on a line under its audio lists, until a choice works or Refresh reads the lists again. *Why:* the status bar is under the window, so a screen reader in the window does not reach it.
2. Fades the old engine out over 10 ms, then stops it ([output-safety.md](output-safety.md), rule 14). *Why:* stopping a stream mid-signal is a click, and a thump when the output holds a DC offset.
3. Builds a new engine from the current patch, as it is now, with every unsaved edit, at the new rate. The new engine fades in over 10 ms, as every new engine does.
   Some devices open and then refuse to start their stream. Then the app builds the engine again at the old rate and plays it on the old device, as it was. Nothing is saved, and the status bar says why: `Could not use "MOTU M4": <reason>. Still playing on "MacBook Pro Speakers".` *Why:* Rule D5, a failed change must leave sound playing. Only if the old device cannot start again either is audio off, and the status bar says so.
4. Keeps everything that is not the engine: the patch file, unsaved changes, undo history, selection, view, MIDI learn mappings, and open MIDI inputs.

The player hears a short gap, from about 20 ms to a few hundred, depending on the device. **This gap is accepted.** *Why:* a device change is setup, not performance. Keeping sound playing across two devices would need the engine to run on both at once, which is a large piece of work for a rare case.

**State that does not survive a restart.** Every module starts again from its initial state, as when a patch is opened: oscillator phases, envelopes, filter memory, delay lines and their tails, sequencer positions, and held notes. Parameter values, cables, and modulation are kept, because they are in the patch. So is audio: at another sample rate it is converted from its original, after the sound has started ([module data](module-data.md#another-sample-rate)). The transport keeps its tempo and time signature and whether it is running, and its position starts at beat 0. *Why:* module state is often measured in samples (a delay line of 48000 samples is 1 second at 48 kHz and 0.5 seconds at 96 kHz), so carrying it across a rate change would need each module to convert it. A clean start is what opening a patch already does, so it holds no surprise. A buffer-size change alone could in principle keep the engine, but one path for all three changes is simpler to test.

### At start

The app opens audio with the effective values: the saved values, unless a flag sets them for this run (below).

| Situation | What the app does | Status bar |
|---|---|---|
| Saved device is plugged in | Plays on it. | Nothing. |
| Saved `Named` device is not plugged in | Plays on the system default device. The saved choice is unchanged. | `Audio: "MOTU M4" is not connected. Playing on "MacBook Pro Speakers". Choose a device in Preferences.` |
| Saved rate or buffer size is not offered by the device that opened | Uses the device default for that value. The saved choice is unchanged. | `Audio: "MacBook Pro Speakers" does not offer 96000 Hz. Using 48000 Hz.` For a buffer size: `Audio: "<device>" does not offer 128 frames. Using the device default.` |
| No output device at all | Starts with no audio, as today. | As today. |
| An input in `midi.off` | Not opened. | Nothing. |
| Any other input | Opened, as today. A port that fails to open is reported, and the others still play. | As today. |

The app always gets to a running patch, and it plays on the system default device rather than starting silent. *Why:* the same reason as Reading the file. A missing interface must not stop the player from starting, and the message says what happened and where to fix it. Silence would look like a broken app, and output safety still protects the speakers.

### Command-line flags

The app takes the same flags as `kudelma play`, with the same rule as `--output-safety`: a flag sets the effective value for this run and is never saved.

| Flag | Effect for this run |
|---|---|
| `--device <part of name>` | Plays on the first output device whose name contains it, case-insensitive. If none matches, the app starts with no audio and says so. |
| `--preferences <file>` | Reads and writes this file instead of the per-user one (see Where the file lives). |
| `--sample-rate <Hz>` | Uses that rate. |
| `--buffer <frames>` | Uses that buffer size. |
| `--midi <part of name>` | Opens only the matching inputs, whatever `midi.off` says. |
| `--no-midi` | Opens no MIDI input. |

When a flag sets a value, a line under that control says `Set by --device for this run.`, as Output safety does. Changing it in the window applies, is saved, and wins for the rest of the run.

A device change checks the capabilities of the same output it opens. After a successful switch, incompatible rate and buffer flags give way to the saved choice if it is supported, or the new device's default. Compatible flags continue to apply.

*Why the flags:* scripts and agents use the control channel with `--fake-audio` and need a known setup, and a player can rescue a run on a strange machine without editing files. Matching `kudelma play` keeps one set of names.

### Rules

- **D1. Devices belong to the machine, never the patch.** A patch cannot name a device, rate, buffer size, or MIDI input. *Why:* the same patch must play on any machine. The issue asks for it.
- **D2. A fallback is never saved.** When the saved device, rate, or buffer size cannot be used at start, the app plays with something else and leaves the file alone. *Why:* the interface left at the studio is plugged in again tomorrow, and the player should not have to choose it again.
- **D3. The app always starts and always plays if any output exists.** A missing saved device is a status bar message, not a modal and not silence. *Why:* the same as Rule 3. A named device lost while the app runs is different: the app waits for it ([device changes](device-changes.md)).
- **D4. Only what the device reports is offered.** Sample rates are the common rates (44100, 48000, 88200, 96000, 176400, 192000 Hz) that fall in one of the device's reported 32-bit float ranges. Buffer sizes are the powers of two from 16 to 4096 in the configurations that support the selected sample rate. Each configuration supplies its own buffer bounds. When a device does not report a buffer range, the app offers 64 to 2048 and at startup retries with the same device and rate at its default buffer if opening or starting the stream fails with the requested size. *Why:* a choice that fails when picked teaches the player to distrust the menu. Some systems report a huge rate range, so the list of common rates keeps the menu short. The engine gives the same output at any block size (hard rule 2), so the buffer size only changes latency and load, never the sound.
- **D5. A device, rate, or buffer change opens the new device before stopping the old one, and fades out before it stops.** *Why:* a failed change must leave sound playing, and a stop mid-signal clicks. Open, New, and quit fade out the same way ([output-safety.md](output-safety.md), rule 14).
- **D6. A restart keeps the patch and the session, and resets module state.** *Why:* see State that does not survive a restart.
- **D7. MIDI inputs are on unless turned off.** *Why:* see What is saved.
- **D8. The window shows the buffer time, not the full output latency.** *Why:* the device and its driver add more delay, which some systems report and others do not, or report wrongly. A number that is right on one system and wrong on another is worse than a number that is clearly only the buffer. The full latency can be added when the host reports it reliably.

### Acceptance criteria

The host is behind a small trait in tests, with a fake list of devices, rates, and buffer ranges, so these run without hardware.

- [x] Given no `audio` or `midi` field, when the app starts, then it plays on the system default device at its default rate and buffer size, and opens every MIDI input.
- [x] Given `device: Named("Fake B")` and devices `Fake A` (default) and `Fake B`, when the app starts, then it plays on `Fake B`.
- [x] Given `device: Named("Fake B")` and only `Fake A`, when the app starts, then it plays on `Fake A`, the status bar names both, and the file is unchanged.
- [x] Given `sample_rate: Hz(96000)` and a device that offers 44100 to 48000, when the app starts, then it plays at the device default rate, and the file is unchanged.
- [x] Given a device that reports 32-bit float from 8000 to 384000 Hz, then the Sample rate menu lists Device default and the six common rates, and nothing else.
- [x] Given a playing patch with unsaved edits and three undo steps, when the player picks another rate, then the new engine runs at that rate, the edits and the three undo steps are still there, the file is saved, and the transport position is 0.
- [x] Given a playing patch, when the player picks a device that fails to open, then the old engine is still playing, the file is unchanged, and the status bar says why.
- [x] Given a playing patch, when the player changes the device, opens a patch, makes a new one, or quits, then the old engine is asked to fade out, and its stream is stopped only after it reports silence and two more buffers have gone to the device, or at the stop limit (100 ms, or 10 ms plus four buffers if that is longer; [output-safety.md](output-safety.md), rule 14). (App test with the fake host. The fade itself is tested in [output-safety.md](output-safety.md#acceptance-criteria).)
- [x] Given two MIDI inputs, when the player turns one off while a note is held on it, then that note is released, the input is closed, its name is in `midi.off`, and the other input still plays.
- [x] Given `midi: (off: ["Pad"])`, when an input named `Pad` and one named `Keys` exist at start, then only `Keys` is opened.
- [x] Given a saved `Named("Fake B")` and `--device "Fake A"`, when the app starts, then it plays on `Fake A`, the window shows the flag note, and the file still holds `Fake B`.
- [x] Given `--midi Keys`, then only inputs whose names contain `keys` are opened, even if they are in `midi.off`.
- [ ] **Manual check.** On macOS, Windows, and Linux, with a USB audio interface and two MIDI controllers: pick the interface, 96 kHz, and the smallest offered buffer while a patch plays. The sound moves to the interface after a short gap with no click. With output safety Off and a Constant of 0.5 into Audio Out, opening another patch gives no thump. Quit and start again: it plays on the interface. Unplug the interface and start again: it plays on the built-in output, with the message, and the window still shows the interface as the saved choice. Turn one controller off: it stops playing the patch, and after a restart it is still off.

### Out of scope

- Audio input device: [audio input](audio-input.md) (#29) adds its row and saved field. The panic trigger has its own section in [panic](panic.md#midi-trigger).
- Reacting to devices plugged in or out while the app runs: [device changes](device-changes.md) (#27, #28). This section reads the lists at start, when the window opens, and on Refresh.
- Output channel choice (for example outputs 3 and 4 of an 8-channel interface). Today the engine plays on the first two channels. This needs its own section.
- A MIDI channel filter on an input. See The window section.
- Choosing the host audio API (for example ASIO or JACK instead of WASAPI or ALSA). The app uses the system's default API.
- Per-device MIDI mappings (FR-MIDI-06, M3).
- Device choice in `kudelma play`. It keeps its flags; #163 changes its MIDI default.

### Open points

None. Settled in review:

- **Missing interface at start:** fall back to the system default device, not silence (see At start).
- **Fade-out:** a new engine command, used for Open, New, quit, and device changes ([output-safety.md](output-safety.md), rule 14).
- **Transport across a restart:** it keeps running, from beat 0 (see State that does not survive a restart).
- **Format of the default choices:** RON enum names (`SystemDefault`, `Named("...")`). They say what they mean when the file is edited by hand, and a device name can never be mistaken for the default (ALSA has a real device called `default`).
- **Latency shown:** the buffer time only (Rule D8).

## Out of scope

- Other preferences: theme, the last folder used by Open and Save ([files.md](files.md)). Each needs its own section here when it comes. The store and window are built so they can grow.
- The user's author name and default licence for new patches. Their behaviour is in the [patch metadata spec](patch-metadata.md); they get a section here when it is agreed.
- A native menu bar entry (Kudelma > Settings on macOS). The app has no menu bar yet.
- Preferences for `kudelma play` and `kudelma render`. The CLI keeps its flags.
- Syncing preferences between machines.
- Several Preferences windows, or a window separate from the main one.
- Migrating a file with a version above 1. Version 1 is the only version until the first release.

## Settled points

Each is settled as it was built. All follow the leaning the draft gave, except the folders: the draft leaned toward the `etcetera` crate, and the code finds them by hand.

- **Windows: `%LOCALAPPDATA%`, not `%APPDATA%`.** `%APPDATA%` roams with the user's account to other computers on a managed network. These settings describe this computer's hardware: a setting like Off is right for one rig and wrong for another.
- **The folders are found by hand, from environment variables.** `preferences::path_for` builds each path in the table from `HOME`, `LOCALAPPDATA`, or `XDG_CONFIG_HOME`. *Why:* it is a plain function of the operating system and its variables, so one unit test checks the path on every system, and it needs no crate. Not `dirs`: it depends on `option-ext`, which is MPL-2.0 and not allowed by `deny.toml`. [Autosave](autosave.md#finding-the-folders) uses `etcetera`, which gives the same base folders on macOS and Windows.
- **macOS: Application Support, not `~/Library/Preferences`.** `~/Library/Preferences` is meant for files the system manages (property lists). We write our own RON file.
- **Unknown fields are dropped on write during the early alpha.** A newer app's settings are lost if an older app writes the file. Once there is a release, unknown fields are kept. *Why:* until then nobody runs two versions, and keeping fields needs code we do not need yet.
- **No confirmation before choosing Off.** The line under Off says what it does, and the change is easy to undo. A confirmation would get in the way of the CV-hardware player, who is the reason Off exists.
- **Two app instances: the last one to write wins.** Each reads the file at start. Settings change rarely, and the file is never half-written.
- **In the File menu, not on the bar.** Preferences is opened rarely, so it waits in the File menu with its key, where desktop apps keep it ([Toolbar](visual-system.md#toolbar)).
- **Panic (#25) and device recovery (FR-APP-04) need nothing here.** They build engines with the effective value, like any other rebuild.
