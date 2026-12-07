# Architecture Review: the workspace, for maintainability

- **Kind:** Research snapshot. Non-normative.
- **Date:** 2026-12-07, on `main` at 003f13d64 (after #1090).
- **Follows:** [Workspace maintainability review](2026-11-workspace-maintainability-architecture-review.md) (2026-11-29, at 98e06753).
- **Used by:** filed 2026-12-07 as #1096 (finding 1), #1097 (2), #1098 (3), #1099 (4), #1100 (5, 7, 8, 13, 14), #1101 (10, 16), #1103 (11, 12), #1104 (15), and #1105 (17, and the script's crate table). Finding 6 was posted on #494, finding 9 and the new file sizes on #626, and the "looks done" note on #889.

The maintainer asked for a structural audit of the whole workspace: files over about 500 lines, mixed concerns, duplicated code, god objects, mega-functions, and refactors that would make the code cheaper to change. The two November workspace reviews looked at behaviour across crate boundaries. This one looks at shape: where one change has to be made in several places by hand, and where those places have already drifted apart. Non-test code is now 243,112 lines, and the files with the most churn in the last 90 days are in `loom-app`, `loom-canvas`, and `loom-ui`.

## Method

- Ran `python3 .claude/skills/review-architecture/scripts/measure.py` at 003f13d64, with rust-code-analysis for the function tables. 511,561 Rust lines including tests. 647 non-test source files hold 243,112 lines, and 155 of those files are 500 lines or longer: 62 in `loom-app`, 18 in `loom-ui`, 17 in `loom-canvas`, 16 in `loom-modules`, 15 in `loom-patch`, and 13 in `loom-core`.
- Read AGENTS.md, `docs/dev/architecture.md`, the three earlier architecture snapshots, the lenses reference, and the 169 open issues. Searched closed issues for each candidate.
- Five read-only reviewers read the crates in parallel: `loom-app`; `loom-canvas`; `loom-ui`, `loom-ui-core`, and `loom-style`; `loom-core`, `loom-rt`, and `loom-dsp`; `loom-patch`, `loom-modules`, `loom-host-desktop`, `loom-cli`, and `loom-test`. Each returned candidates with a `path:line` and a consequence.
- I re-read at HEAD the lines each consequence rests on for findings 1, 2, 3, 4, 7 (the dependency), 9 (the pointer check), 10 (the merge), and 11 (the two routes). Findings 5, 6, 8, 12, and 13 to 17 rest on the reviewers' reads, with `path:line` evidence. Where a line or claim did not hold, it is in "Stale or wrong".

## Summary

The engine side is in good shape. A reviewer's search of `loom-core` found nothing on the audio path that the allocation test would miss. `loom-dsp` and `loom-modules` share their formulas, and the registry-wide tests (`param_glide.rs`, `normals.rs`) stop a module from missing a hook. The cost sits in the three UI crates and in the app's `lib.rs`. There, a new widget, gesture, overlay, or message has to be added to four to eight hand-kept lists, often a match with a wildcard or an ordered chain that still compiles when one entry is missing. Several of those lists have already drifted.

Do these first:

1. Fix the two drifts a user can meet. A slider or scroll-thumb drag survives a rising overlay (finding 1). Two app messages that repeat while audio is lost mark the document as changed (finding 2).
2. Give each "list kept by hand" one owner that fails to compile when a case is missing: a `MessageClass`, a `Hold` enum, one key-routing dispatch, and a gesture type with its own begin, move, release, and draw.
3. Finish #626 with its rows brought up to date, because every file it names has grown, and `engine.rs` has two new concerns.

## What to preserve

- **Typed parts behind a flat API (ADR-0034).** `Controller`, `InputSession`, `PatchSession`, and `custom/` in `loom-ui` show the pattern that most findings below ask for. Copy it, do not invent another.
- **Exhaustive matches as checklists.** `draw_key` destructures `CanvasModel` (`loom-canvas/src/input.rs:596`), `pane_event` matches every `CanvasEvent`, `allowed_during_question` has no wildcard, and `impl PartialEq for WidgetKind` lists every variant. Each makes the compiler find the next missing case. Extend this habit rather than replace it.
- **One model, two views where it already exists.** The typed-value draft (`TypedDraft`) serves both the inspector and the canvas, so #628's goal holds.
- **Engine real-time discipline.** Telemetry and the clock output drop and count when full (`loom-core/src/clock_output.rs:166`). `collect_midi` stays within reserved capacity. The `unsafe` at `engine.rs:1402` has its `// SAFETY:` comment at 1395. The script's six-line window was too short to see it.
- **Shared DSP.** dB conversion goes through `loom-dsp/src/decibels.rs`. Smoothing goes through `loom_rt::Smoothed`. `safety.rs` reuses `loom-dsp`'s `DcBlocker` and `Limiter`.
- **The single integration test program in `loom-modules`** (#904). It already does what #889 asks.

## Table of findings

| # | Crate | Lens | Finding | Priority | Size |
|---|---|---|---|---|---|
| 1 | loom-ui | Correctness in plumbing | Five pointer holds are ended at five sites with different lists, so a slider or thumb drag outlives a rising layer | High | M |
| 2 | loom-app | Correctness in plumbing | `Message` is classified in five tables, and two tables already miss variants, so autosave probably stays awake while audio is lost | Medium | S |
| 3 | loom-app | Duplication | Output-loss recovery is two near copies that have drifted | Medium | S |
| 4 | loom-test | Duplication | The harness builds `ProcessContext` twice, and only one build passes the MIDI configuration | Medium | XS |
| 5 | loom-canvas | Shape | `handle` is 981 lines, and each drag gesture is spread over four match sites in three files | Medium | M |
| 6 | loom-canvas, loom-ui, loom-app | Shape | Key routing is an ordered chain kept by hand in four places | Medium | M |
| 7 | loom-canvas, loom-ui | Duplication | The canvas select list and typed field copy loom-ui's, and the copies behave differently | Medium | S-M |
| 8 | loom-ui | Shape | `runtime.rs` holds eight concerns, and one widget kind touches five places | Medium | M |
| 9 | loom-core | Shape, real-time | `Engine` gained a transport driver and a MIDI-map runner, and `Schedule`'s debug pointer check covers only some pointers | Medium | M |
| 10 | loom-patch | Shape | `flatten_level` has nine ordered phases in one function, and the child merge copies 8 of `Inner`'s 14 fields by hand | Medium | M |
| 11 | loom-app | Shape | Display probes are collected six ways by two routes, and `build_with_clock` builds every tile kind inline | Medium | M |
| 12 | loom-app | Shape | Message dispatch is split across `apply_message` and `handle`, and help still lives in `lib.rs` | Medium | S |
| 13 | loom-canvas | Shape | `CanvasInput` (45 fields) mixes seven concerns, with seven request handshakes and six double-click trackers | Low | S-M |
| 14 | loom-app | Shape | Overlay focus is worked out by comparing four `was_*` flags | Low | S-M |
| 15 | loom-core | Shape | Parameter rules live in three places; `check_panel` is 315 lines with string errors | Low | M |
| 16 | loom-patch | Stringly-typed | Fourteen `Hierarchy` edits return `String` errors beside typed refusals | Low | S-M |
| 17 | several | Duplication | Small copies: `warped`, `percent`, `gate_output`, choice decoding, the MIDI feedback sequence | Low | XS-S |

## Findings

### 1. Pointer holds end at five sites, and a slider drag survives a rising layer

- **Where:** `crates/loom-ui/src/pointer.rs:340` (`offer`), `:359` and `:379`; `crates/loom-ui/src/runtime.rs:2421` (`settle_customs`), `:2783` (`end_pointer_holds`), and `:2526` (`LeftWindow`).
- **Problem:** The pointer can hold five things: a press, a scroll thumb, a slider drag, a drag source, and a custom capture. Five sites end them, each with its own list. When the input layer rises, `settle_customs` cancels the capture and the drag source, and `Pointer::below` (`pointer.rs:109`, called at `runtime.rs:2336`) forgets the press and the hover, but nothing ends the thumb or the slider drag. `end_pointer_holds` ends both, but only on a lost pointer, lost keys, or a hidden window (`runtime.rs:2508`, `:2728`, `:2743`). `offer` handles the thumb and the slider before its `keep` layer filter at `:356`, so later moves still reach them. No test in `loom-ui` raises a layer during a slider drag.
- **Consequence:** If anything raises the input layer during a slider drag (a question or an overlay opened by an update), moving the pointer keeps changing the slider under it, and the release lands there too. Read, not run. The case is rare but visible, and it is the exact case the spec rules out for captures (`docs/design/ui-layer.md`, "so the gesture never finishes under a layer that now has the input"). Rule 16 lists blur, hide, and lost for the slider, but not a rising layer, so the spec has the same gap. Any new kind of hold has to be added to each site by hand.
- **Evidence:** Read (`pointer.rs:340-392`, `runtime.rs:2418-2425`, `:2783-2795`). Not run.
- **Direction:** One `Hold` enum (Press, Thumb, Slide, DragSource, Capture) with one `end(reason)` that every site calls. Settle the spec line for slider and thumb first, then add a headless test that raises a layer during each kind of hold. Size M (the fix alone is S).

### 2. `Message` classifiers have drifted

- **Where:** `crates/loom-app/src/lib.rs:774` (`keeps_patch`), `:934` (`is_background`), `:957` (`allowed_during_question`), the `FrameCause` match near `:2332`, and `crates/loom-app/src/timers.rs:88` (`Timer::of`).
- **Problem:** A new variant of the 113-variant `Message` must be placed in up to five tables. Four of them use `matches!` or a wildcard, so a missing entry compiles. `keeps_patch` lacks `AudioPoll` (every 250 ms while no device plays, `timers.rs:66`) and `MidiGhosts`. `FocusMoved` was patched by hand at `:2520`.
- **Consequence:** Every message not in `keeps_patch` calls `document.may_have_changed()` (`lib.rs:2368`), which sets `settled = false` (`document.rs:339`). The autosave timer runs while `autosave_due` is true, which is `recovery.is_some() && !document.settled` (`document.rs:123`, read by `timers.rs:237`). So while audio is lost, `AudioPoll` unsettles the document four times a second, the autosave timer never stops, and each tick builds and compares the patch again. This undoes the purpose of #90 in exactly the state where the machine may be on battery with no device. Traced, not run. The next timer or watcher message repeats the mistake.
- **Direction:** One exhaustive `fn class(&self) -> MessageClass` with no wildcard, as `allowed_during_question` already is, from which the other tables read. Add a test that runs the app idle with no device and checks that autosave settles. Size S.

### 3. Output-loss recovery is two copies that differ

- **Where:** `crates/loom-app/src/settings/rig/recovery.rs:256-352`; `rig/output.rs:61` (`OutputSession`).
- **Problem:** The system-default branch and the named-device branch are near copies. The default branch opens with `AudioOptions { sample_rate: None, buffer_size: None, .. }` (`recovery.rs:264-269`). The named branch uses `open_choice(saved)`. They also retry under different rules and give different fallback reasons. Both repeat the literals `10` and `1s`.
- **Consequence:** A change to the retry rules is made twice, and the copies already disagree. Recovering the default device probably drops the saved buffer size. Check this against `docs/design/device-changes.md` before calling it a bug. #625 asked for `OutputSession` to mirror `InputSession`, but the retry state machine still sits in `impl App`, and `lost_audio` is a `pub` field.
- **Direction:** Move the retry state into `OutputSession`, as `InputSession` holds `RETRY_EVERY` (`input_session.rs:21`). One branch, with the device choice as data. Size S.

### 4. The test harness builds `ProcessContext` twice

- **Where:** `crates/loom-test/src/lib.rs:864-870` (bundled) and `:885-890` (plain).
- **Problem:** Only the bundled branch calls `.with_midi_config(&midi_config)`.
- **Consequence:** Today only `NoteIn` reads the MIDI configuration, and it has voice ports, so it always takes the bundled branch. The next mono module that reads `ctx.midi_config` sees the default configuration in every harness test, while the engine gives it the real one. Its reference WAV would record the wrong behaviour, and the test would pass.
- **Direction:** Build the context once and add the bundle parts after. Size XS. The 1,100-line `impl Harness` could later split into `harness/{build, run, checks}.rs`.

### 5. Canvas gestures are spread over four match sites

- **Where:** `crates/loom-canvas/src/input/handle.rs:70` (`handle`, 981 lines, cognitive 267); `Interaction` at `input.rs:1375` (14 variants), matched in `press` (`handle.rs:1052`), `Pointer::Moved` (`:589-797`), `Pointer::Released` (`:798-971`), `overlay.rs:460`, and `grid_scroll.rs:356`.
- **Problem:** `handle` is a routing preamble, then a `match` over `loom_ui::Event` whose arms have grown their own matches over `Interaction`. The `Redraw` arm (`:190-388`) applies five app requests inline.
- **Consequence:** A new drag gesture, or a change to one, touches three functions in two files, plus the overlay, and nothing makes begin, move, release, and draw agree. This is the function with the highest cognitive complexity in the workspace.
- **Direction:** Copy what `Interaction::Grid` already does: its move arm is one line (`self.drag_grid(...)`, `handle.rs:699`), and the body lives in `grid_input.rs`. Give Wiring, Range, Pad, Depth, Resizing, and Expose their own `drag_*` and `release_*` in their own files, and move the `Redraw` arm into `apply_requests`. No behaviour change. Size M.

### 6. Key routing is an ordered chain kept by hand in four places

- **Where:**
  - `loom-canvas`: `handle.rs:147-157` (select popup, typed field, map), then `focus_keys` (`input/panel_input.rs:535`, 408 lines, cognitive 118), which tries seven handlers in turn (`:604-637`) before the arrows. `FocusMode` (`focus.rs:48`) is an enum, yet each handler checks its own mode again.
  - `loom-ui`: `turn` (`runtime.rs:2065`) tries about ten key handlers in a ladder (`:2112-2210`), merging a `(taken, changed)` pair by hand after each. A separate `or_else` chain for screen-reader actions (`:2224-2255`) has its own order.
  - `loom-ui`: `FieldState::key` (`field.rs:1331`, cyclomatic 147) maps keys, modifiers, and platform to edits in about 35 guarded arms, where arm order decides the platform bindings.
  - `loom-app`: shortcuts are checked in `apply_message` (`lib.rs:2398`), in `handle` (`:3180-3224`), and in `editing.rs`. The `HELP` text (`lib.rs:3288`) is hand-written and misses New, Open, Save, Save As, Preferences, Your patches, and Panic.
- **Consequence:** `docs/dev/architecture.md` says a widget with its own keyboard adds a `FocusMode` variant. Fitting that variant into the right place in two chains is left to the author, and missing it compiles. A handler put one step too early takes keys without any error. #494 (one keymap) has to reorder all of these. The VST3 driver (#910) needs `taken` from `turn`, which is today a local that is dropped.
- **Direction:** In the canvas, one exhaustive `match state.focus.mode()`, like the app's single `input_owner()`. In `loom-ui`, `route_key` returning the existing `Heard` type (`pointer.rs:123`) in place of `(bool, bool)`, an ordered list of handlers tested once, and `taken` on `Next`. For the field, a pure `binding(key, mods, platform, lines) -> Option<EditCommand>` with a table test per platform. In the app, one shortcut table that both the key handling and the help page read, extending `EDITOR_SHORTCUTS`. Do this as part of #494. Size M.

### 7. The canvas copies loom-ui's select list and text field, and the copies differ

- **Where:** `crates/loom-canvas/src/input/select_popup.rs:162-230`, `:327`, and `:342` against `crates/loom-ui/src/select.rs:168` and `:298-321`. `crates/loom-canvas/src/input/typed_field.rs:351-440` against `crates/loom-ui/src/field.rs`.
- **Problem:** Canvas type-ahead matches one character, while `loom-ui` builds a string from characters typed within 500 ms. `loom-ui` wants no modifiers on Up, Down, Home, End, and Escape, while the canvas accepts any. The page size of 10 is two separate constants. The specs disagree too: `docs/design/panel-widgets.md:234` says one character, and `docs/design/ui-layer.md:520` says a typed string. The canvas typed field has Backspace, Delete, Left, Right, Home, and End, but no selection, word moves, clipboard, undo, or IME.
- **Consequence:** The user meets two behaviours for the same select-only combobox, one in the inspector and one on panels. A fix lands in one copy. `loom-canvas` already depends on `loom-ui` as a normal dependency, with the `gpu` feature (`crates/loom-canvas/Cargo.toml`), so the copy is not the price of a boundary (compare ADR-0010's `WidgetViewKind`, which is).
- **Direction:** Decide the type-ahead rule (the APG listbox pattern uses a typed string), then make `open_key`, `moved`, and `Typed` public in `loom-ui` and drive the canvas popup with them. After finding 6's `EditCommand`, let the canvas field use the same edits. Relates to #838. Size S-M for the select list, M for the field.

### 8. `runtime.rs` holds eight concerns

- **Where:** `crates/loom-ui/src/runtime.rs` (3,113 lines, 52 commits in 90 days). Per-widget key and action handlers at `:1331-1965`; `Record` at `layout.rs:188-270`; `Element` at `element.rs:477`; `panel_nodes` at `window/order.rs:416` (285 lines, 7 arguments).
- **Problem:** The file holds the accessors, the accessibility tree, focus and overlays, field and clipboard glue, per-widget key and action handlers, the turn loop, queue answers, and update and rebuild. A new runtime widget needs a key handler and an action handler here, an `Option` on `Record`, a branch in `draw.rs`, and a branch in `panel_nodes`. `Record` flattens the widget kinds into about ten `Option`s that should be exclusive. `Element` carries root-only options (`placement`, `closes_outside`, `panel_access`), which a child ignores without any warning.
- **Consequence:** The face archetypes (#951), the curve editor (#952), and the web and plugin drivers (#911, #910) all widen these lists. A forgotten field copy or probe compiles. Wrapping a panel's root in a container silently loses its placement.
- **Direction:** Copy the crate's own `custom/` split: `runtime/{focus, keys, actions, fields, tree, turn}.rs`, with the select and slider handlers beside `select.rs` and `slider.rs`, and the five clipboard fields in a `ClipboardAnswers` part. Make `Record.widget: Option<WidgetPart>` an enum matched once in `draw.rs`. Give `View::panel*` a `PanelOptions` struct, and make `FocusStop { Tab, SkipTab, WhileOff }` one enum. Split `panel_nodes` into `element_node`, `field_run_nodes`, and `select_node`. No behaviour change. Size M.

### 9. `Engine` gained two concerns, and the pointer check covers only some pointers

- **Where:** `crates/loom-core/src/engine.rs:298` (41 fields); transport in `process` (`:543-565`), `apply_transport_request` (`:627`), `apply_local_transport` (`:653`), and `select_midi_clock` (`:669`); MIDI maps at `:905-922` and `:1189-1265`; `SwapSchedule` arm (`:812-896`). `compile/schedule.rs:319` (`Schedule`) and `:442` (`fade_pointers_inside`).
- **Problem:** `engine.rs` grew from 1,149 to 1,670 lines since #626 was written. `process` sets the block length from five inline sources: `max_block`, the panic fade, the transport grid, mapped controls, and MIDI clock events. `run_gate` and `restore_run_gate` are set in three functions and must agree with `midi_clock.input`. `Schedule` now has more than 20 raw-pointer fields readable across the crate, and the debug check `fade_pointers_inside` covers only cable fades and `reads`, not probes, pairs, taps, outputs, transport buffers, `active_scale`, or port pointers.
- **Consequence:** The next sample-exact event source is added into the block-splitting loop by hand, and block-size invariance depends on getting it right. A compiler change that points a probe or pair outside its `max_block` buffer is undefined behaviour on the audio thread, and no debug test fails.
- **Direction:** First, extend `fade_pointers_inside` to every pointer family (S). Then use ADR-0034 typed parts: a `TransportDriver` with `before_block(...) -> limit`, a `MidiMapRunner` in `midi_map.rs`, `InputNotes` to `midi.rs`, and `fn swap_schedule`. Then move `run_block` onto `Schedule`, as #626 asks. Update #626's engine row. Size M overall.

### 10. `flatten_level` has nine ordered phases in one function

- **Where:** `crates/loom-patch/src/flatten.rs:785-1131` (343 lines, cognitive 129); the child merge at `:1081-1094`; `Inner` at `:399`.
- **Problem:** Comments mark nine phases that pass six locals from one to the next. The order matters: ids are handed out in id order, exposed comes before links, and inner assignments come before own ones because the engine sums assignments in that order. The child merge appends 8 of `Inner`'s 14 fields by hand. The other fields are deliberately level-local, but the code does not say which is which.
- **Consequence:** Every new sub-patch rule goes into this function. A rule in the wrong phase gives different ids or float sums, and the reference renders move with no error. A new field on `Inner` that is not added to the merge is dropped for every nested instance.
- **Direction:** A `Level` struct holding the locals, with one method per phase called in a fixed order. `Inner::absorb(child)` beside the struct, with each field either merged or marked as level-local. `Lookup`, `flatten_stack`, and `mix_members` already show the shape. No behaviour change. Size M.

### 11. Display probes are collected six ways, and `build_with_clock` builds every tile inline

- **Where:** `crates/loom-app/src/scene.rs:1565-1765` (six `*_outputs` functions), `scene.rs:1792-2280` (`build_with_clock`, 486 lines), and `lib.rs:1680-2095` (`sync_live`, `publish_watch`).
- **Problem:** Meter and Scope go through `surface::tile_displays`, which follows exposure onto a sub-patch surface. History, XY, Spectrum, and Line use `visible_owners()` and skip surfaces. The probe sync calls `visible_owners()` about 20 times. `build_with_clock` builds the Instance, Port, and Slot tiles inline (the Slot arm is 86 lines) with about eight closures sharing locals.
- **Consequence:** Today only light, readout, meter, and scope can be exposed, so nothing is wrong yet. Exposing another display, or adding a probe display (#1003), means edits in about six places, and the second route shows nothing on a surface, with no error. No tile builder can be tested on its own.
- **Direction:** One `ShownDisplays` list per sync, built from `tile_displays`, with a probe-kind enum. Move the probe sync into a `probes.rs` beside `live.rs`. Split `build_with_clock` into a `LevelCx` and one function per tile kind, as `surface::surface_panel` is. Size M.

### 12. Message dispatch is split, and help lives in `lib.rs`

- **Where:** `crates/loom-app/src/lib.rs:2322` (`apply_message`, about 45 variants) and `:2825` (`handle`, which lists 35 of them again in a no-op arm at `:2828-2862`). Help at `:2865`, `:2958`, and `:2969`. `browser_message` and `patches_message` at `:2681` and `:2698`.
- **Problem:** #438 split dispatch by workflow, but two routers remain, and help, browser, and patches handlers did not move next to their views as `docs/dev/architecture.md` says they should.
- **Consequence:** Moving a variant takes two edits. A message that a guarded arm in `apply_message` skips falls through to `handle`. `lib.rs` is the file with the most churn in the workspace (98 commits in 90 days), so its size makes parallel worktrees conflict.
- **Direction:** A nested `help::Message` handled in `help.rs`, as `learn::Message` is. Move the browser and patches handlers into their files. Together with findings 2 and 11, this moves most of what `lib.rs` holds beyond `App` and `Message`. Size S.

### 13. `CanvasInput` mixes seven concerns

- **Where:** `crates/loom-canvas/src/input.rs:1588` (45 fields). Request keys at `:1591-1665`. The focus request split over four model fields at `:166-175`. Double-click trackers at `:1630-1661`, with the helper at `:2150`.
- **Problem:** It holds the camera, seven "seen" request keys, pointer state, six click trackers, a step-grid session, what it last reported, and parts already pulled out. Each app request repeats a key-and-payload handshake. The six double-click trackers follow three rules: the helper checks time and slop `< 4.0`, `grid_input.rs:245` uses `<=`, and three sites check time only.
- **Consequence:** A new transient field does not join the hand-written reset at `handle.rs:104-117`, and a stuck state follows. If the app sets `focus_cell` without bumping the key, nothing happens. Following the system's double-click time needs six edits.
- **Direction:** Continue the extraction with typed parts: `GridSession`, `Clicks` (one `ClickTracker<T>`), `Reported`, and `Requests` (one `Request<T> { key, payload }`), each with its own `reset`. Size S-M.

### 14. Overlay focus is worked out by comparing flags

- **Where:** `crates/loom-app/src/lib.rs:2372-2376` (four `was_*` flags) and `:2599-2656` (the `else if` chain). `Overlays` fields are `pub` and written in 11 places across 7 files.
- **Consequence:** A new overlay needs a new flag and a new branch, and only one open or close per message gets its focus handled. `loom-ui` already saves and restores focus when the input layer changes (`runtime.rs:748`). Inside the app's overlay layer, the same thing is done by hand.
- **Direction:** `Overlays` keeps a stack of (overlay, saved focus) behind open and close methods. Size S-M.

### 15. Parameter rules live in three places

- **Where:** `crates/loom-core/src/registry.rs:111-162` (`register`, 276 lines); `descriptor/panel.rs:1161` (`check_panel`, 315 lines, cognitive 203, 49 exits); `descriptor/param.rs:740` (`check_ranges`) and `:791` (`check_choices`).
- **Problem:** About half of `check_panel` checks parameters, not the panel. The decibels "no control ranges" rule is checked in both `register` and `check_ranges`, so the message a module author sees depends on call order. Errors are `String`, and tests match fragments such as `"different"`. I found no assertion for the button's mode and hold branches, the toggle, the radio, or readout width.
- **Consequence:** A new `ParamOptions` field has no clear home. A reordered check or a reworded message can let a test pass on a different branch. This matters more once outside module authors arrive (M4).
- **Direction:** `ParamSpec::check` in `param.rs`, port checks in `port.rs`, and `check_panel` split into named steps (`check_widget_binding`, `check_widget_kind`, `check_layout`), with one fixture test per exit. Size M.

### 16. `Hierarchy` edits mix string and typed refusals

- **Where:** `crates/loom-patch/src/hierarchy.rs:454` (`rename -> Result<(), String>`) beside `hierarchy/rename.rs:95` (`RenameRefusal`). Also `collapse.rs:11`, `:382`, `exposed.rs:281`, `modes.rs:504`, `slots/edit.rs:16`, `:59`, `library.rs:22`, `:264`, and others: fourteen in all.
- **Consequence:** No production code branches on the text yet. The first caller that has to act on the kind of refusal must parse prose (lens 6). Each new edit picks a convention.
- **Direction:** An enum per edit family with prose formatted once in `Display`, following `RenameRefusal`. Size S-M.

### 17. Small copies

Each is XS to S, and together they make a good first issue:

- `crates/loom-dsp/src/filter/eq.rs:172` computes `prewarp(at_hz.min(..)) / prewarp(hz)` instead of calling `filter::warped` (`filter.rs:42`), which also clamps the low end. A 0 Hz query would trip `prewarp`'s `debug_assert` in debug builds. Today's face axis does not ask for 0 Hz.
- `percent` is identical in `loom-modules/src/fx/reverb.rs:151` and `fx/delay.rs:111`. `gate_output` is identical in `gate.rs:26` and `logic/step_select.rs:15`. Share them `pub(crate)`, like `voices_param` and `stereo_port`.
- Choice parameters are decoded in three idioms with hand-copied counts (`voice.rs:566`, `:977`, `route.rs:157`, `midi.rs:381`, and others). A new choice name falls into a `_ =>` arm silently. One decoder beside `ParamSpec::choice_name` (`descriptor/param.rs:774`), with a `[Self; N]` table checked against the name count.
- Every MIDI feedback writer must bump `feedback_sequence` by hand (`loom-core/src/engine.rs:920`, `:1237`, `:1242`). A small writer that owns the counter.
- `pub mod testing` (360 lines) sits inside `loom-core/src/module.rs:812`. Move it to `module/testing.rs`.

## Deliberate

| Looks like | Is |
|---|---|
| `impl App` in 89 files, `App` with 56 fields | After #624 the lifetimes are split into `App` and `PatchSession`, and `file_commands/tests.rs` names every field. `docs/dev/architecture.md` calls `PatchSession` a holder. |
| `CanvasModel` with `impl` blocks in 21 files | Read-only props with `&mut CanvasInput`. The model is the design; finding 13 is about `CanvasInput`. |
| `apply_canvas_event` (489 lines) and `run_command` (381 lines) | Flat dispatchers with short arms. `FocusChanged` (47 lines) and `Connect` (40 lines) could become named methods (XS). |
| `ControlGeometry::build` (675 lines) | One honest `match` over `WidgetViewKind`. The cost is that each widget's code sits about 1,000 lines below its arm; see #626 below. |
| `Role` with 31 variants | A mirror of the ARIA roles. |
| `echo::nearest_prime` and `reverb::PrimeTable::nearest` | Twins on purpose, cross-referenced in their docs. |
| `hierarchy/collapse.rs:592` comparing id strings | Only for an unknown placeholder, which has no descriptor or role (#623 closed). |
| `loom-rt::Smoothed` and `loom-dsp::Slew` | Different algorithms: exponential and constant rate. |
| `WidgetKind` mirrored as `WidgetViewKind` | ADR-0010, as before. |

## Already filed

- **#626, split the six largest files.** Five rows are still open, and each file has grown: `loom-host-desktop/src/lib.rs` 1,441 to 1,489 lines, with MIDI ingress added at `:1258-1489`, and the render reclaim written three times (`:646-682`) plus in `Clock::start` (`:964`); `loom-canvas/src/controls.rs` 1,439 to 2,578; `loom-core/src/engine.rs` 1,149 to 1,670 (see finding 9); `loom-canvas/src/scene.rs` 1,050 to 1,782; `loom-cli/src/main.rs` 842 to 979, still with no `lib.rs`, and `Stressor` (`:754-979`) untested. For `controls.rs`, split per widget (`controls/widget/{knob, fader, range, meter, xy}.rs` beside `values.rs` and the dispatch) rather than by layer, because `WidgetViewKind::Knob` appears in 8 places in the file. Update the row sizes.
- **#444, per-module editor layout state.** New evidence: `positions`, `sizes`, and `unknown_positions` (`loom-app/src/session.rs:71-75`) are changed in 31 places across 11 files, and 19 signatures take the positions map. `apply_rest` (`undo.rs:918`) has 8 arguments mainly because of them.
- **#494, one keymap.** Finding 6 lists the four chains it has to reorder.
- **#196, a moving live dot rebuilds every panel control.** `BuildKey` uses `values.generation()` (`controls.rs:1266`).
- **#838, typed fields.** Relates to finding 7.
- **#618, `loom-analysis` depends on all of `loom-core`.** Still open; not re-read.

## Stale or wrong

- The script flagged `loom-core/src/engine.rs:1402` as `unsafe` with no `// SAFETY:` comment. The comment starts at `:1395`, seven lines above.
- The script's Crates table lists `loom-ui` as a dev-only dependency of `loom-canvas`. It is also a normal dependency, with features (`crates/loom-canvas/Cargo.toml`). The script probably misreads a dependency line that carries `features`. Fix the script, because the table is the first place a reviewer looks for coupling.
- A reviewer listed `loom-test/src/lib.rs:862-868` for the bundled context; the build is at `:864-870`.

## Limits

- Read only. Nothing was built, run, or benchmarked. Findings 1, 2, and 3 are traced from the code; none was reproduced. Each needs a failing test first.
- The real-time-safety result for `loom-core` is a reviewer's search for locks, prints, `format!`, `Instant`, and `HashMap` on the `process` path, not a full trace.
- Not read beyond an outline: `loom-host-desktop/src/audio_folder.rs`, `loom-patch/src/library.rs`, `data.rs`, `hierarchy/slots.rs`, `loom-ui-core`, `loom-style`, `loom-codecs`, `loom-theory`, `loom-midi`, and stereo handling across modules.
- The pairs inspector and canvas, scene and snapshot, and `a11y` and `canvas/access` were checked by their module docs, not line by line.
- Complexity numbers come from rust-code-analysis through the script.

## What to do next

Proposed filing shape:

1. **P1, current milestone:** finding 1 (pointer holds, with the spec line), and finding 2 (message classes, with the idle test). Each is one issue.
2. **One issue for app recovery and the harness:** findings 3 and 4 are small, independent fixes of drift that already happened. File them separately.
3. **#494 gets finding 6 as a comment** with the four chains, rather than a new issue.
4. **One umbrella, "UI crates: one owner per list"**, with a checklist: canvas gestures (5), `CanvasInput` parts (13), the `loom-ui` runtime split, `WidgetPart`, and `PanelOptions` (8), the select list (7), and overlay focus (14). Each item is one pull request with no behaviour change, except the select list, which needs the spec line settled first.
5. **Update #626** with the new sizes, the per-widget split for `controls.rs`, the engine's transport and MIDI-map parts, and the pointer-check step from finding 9.
6. **One `loom-patch` issue:** findings 10 and 16.
7. **One `loom-app` issue:** findings 11 and 12, which together empty most of `lib.rs`.
8. **One `loom-core` issue:** finding 15. Later, before M4 author onboarding.
9. **One good first issue:** the small copies in finding 17.

Looks done, still open: **#889** (one integration test program for `loom-modules`). Commit aafc358cc (#904) set `autotests = false` and made `tests/main.rs` the single program, with `no_alloc` and `polyphony` kept apart as the issue allows (`crates/loom-modules/Cargo.toml:15`, `:39-51`). Check its "Done when" list (build times in the pull request) and close it.
