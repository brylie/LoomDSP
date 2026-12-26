use crate::files::fake::{self, Asked};
use crate::input_owner::{InputOwner, tests::open_overlay};
use crate::matrix::Tab;
use crate::session::{EngineLink, PatchSession};
use crate::tests::{app, app_args};
use crate::ui_test::Ui;
use crate::{App, Source, alerts, control, controls, help, live, settings};
use kudelma_core::{OutputRef, OutputSafety, ProbeId};
use kudelma_modules::osc;
use kudelma_test::TempDir;
use kudelma_ui_core::{Key, Modifiers};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Sets every field that goes with the patch to something a new patch
/// would not have, for `replacing_the_patch_keeps_or_resets_every_field`.
fn fill_what_goes_with_the_patch(app: &mut App, added: kudelma_core::ModuleId) {
    app.session.retry_commit = Some(crate::session::CommitRetry { before: 0, edit: true });
    app.session.grid.unsent = Some(crate::grid_edits::Unsent {
        refused: Some((0, Instant::now())),
        ..crate::grid_edits::Unsent::edit(added, 0, Arc::new(kudelma_core::Pattern::empty()))
    });
    app.session.positions.insert(added.0, (1.0, 2.0));
    app.session.unknown_positions.insert(99, (None, (0.0, 0.0)));
    app.session.sizes.insert(added.0, (4, 4));
    app.session.mode_key.push((99, 0, 1));
    app.session.gestures.set_chooser(crate::gestures::Chooser {
        tile: added.0,
        param: 0,
        source: 0,
    });
    app.session.value_draft = Some(controls::ValueDraft {
        of: controls::Drafted::Value {
            module: added.0,
            index: 0,
        },
        draft: kudelma_canvas::TypedDraft::new("1".to_string(), |_| Ok(())),
    });
    app.focus = Some(crate::patch_info::tags_part());
    app.session.lights.insert((added.0, 0, 0), 1.0);
    app.session.run_driven = true;
    app.session.meter_levels.insert(ProbeId(99), live::Level::default());
    app.session.wave_captures.insert((added.0, 0), vec![[0.0, 0.5]]);
    app.session.clip_holds.reset((added.0, 0));
    app.session.traces.set(added.0, 0, kudelma_canvas::Trace::default());
    app.session.carrying.insert(OutputRef { module: added, port: 0 });
    app.session.seen.canvas.full_traces = false;
    app.session.seen.canvas.displays.push(added.0);
    app.session.selection.insert(added.0);
    app.session.engine.holding = true;
    app.session.patch_info.tag_draft = "draft".to_string();
    app.drops.push("dropped.ron".into());
    let now = Instant::now();
    for frame in 0..20 {
        app.meter.record(now + Duration::from_millis(frame * 10));
    }
    app.session.engine.control_seen = Some((Arc::default(), 1));
    app.session.learn.start();
    app.session.edits.set_arrow_group(crate::edits::ArrowGroup::Released {
        due: Instant::now() + Duration::from_secs(60),
    });
    app.session.matrix.selected = Some(kudelma_core::AssignmentId(1));
    app.session.step_name = Some("step".to_string());
    app.session.linked_before = Some(std::collections::BTreeMap::new());
    // Overlays close, all but the Preferences window.
    app.overlays.help = Some(help::Help::shortcuts());
}

/// New and Open keep what outlives a patch and start the rest again. The
/// pattern names every field with no `..`, so a new field does not compile
/// until someone decides which it is.
#[test]
fn replacing_the_patch_keeps_or_resets_every_field() {
    let mut args = app_args();
    args.bench.measure = true;
    args.bench.bench_seconds = Some(30.0);
    let mut app = App::new(args);
    let report = format!("{:?}", app.reporter);
    let added = app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
    app.commit();

    // What goes with the patch.
    fill_what_goes_with_the_patch(&mut app, added);

    // What outlives it.
    app.animating = true;
    app.right_tab = Tab::Matrix;
    app.browser_key = 7;
    app.patches_open = 5;
    app.frame_key = 9;
    app.control = vec![control::Listener::Script("script.jsonl".into())];
    let serial = app.pointer.push(Vec::new());
    app.preferences(settings::Message::Open);
    app.alerts.warn_kept(alerts::Cause::Autosave, "kept".to_string());
    // No input is wanted, so a kept problem with it is over.
    app.alerts.warn_kept(alerts::Cause::AudioInput, "input".to_string());
    app.alerts.warn("said".to_string());

    assert!(app.replace(Source::Empty));

    let App {
        session,
        // `document/tests.rs` and `autosave_tests.rs` cover what it does.
        run_files: _,
        // The clipboard's, so a copy pastes into the next patch.
        copied: _,
        // `whole_audio/tests.rs` covers what goes with the patch.
        checks: _,
        // It names its patch.
        start_notes: _,
        // `saving/tests.rs` covers which saves go with the patch.
        saves: _,
        right_tab,
        // The window may still focus a field the new patch's views keep, so
        // it stays until the window says otherwise; the app asks it again.
        focus: _,
        // The canvas syncs after each update and lets go of what it held
        // when the window lost the keys, whatever the patch: the window's,
        // so they stay (`canvas.rs`).
        updates: _,
        unfocused: _,
        pressed_outside: _,
        // The window's: the Panel pane stays open (`pane/tests.rs`).
        pane_open: _,
        // The window's: the sidebar stays as the player left it
        // (`sidebar/tests.rs`).
        sidebar_open: _,
        // How the last input moved focus: the window's, not the patch's.
        focus_by_key: _,
        focus_left_by_key: _,
        canvas_keys: _,
        // The `Ui` harness's.
        message_log: _,
        no_watcher_threads: _,
        test_panels: _,
        generation,
        test_modules,
        // The update that sets it ends by exiting the app, so a replace never
        // starts with it set.
        quit: _,
        // What belongs to the machine. `Rig`'s own tests cover it.
        rig: _,
        alerts,
        modules,
        // The library folder's items, for the slots' Swap lists: machine
        // state, read for the run, so it belongs beside `modules`.
        library: _,
        overlays,
        drops,
        patches_open,
        browser_key,
        frame_key,
        meter,
        reporter,
        control,
        // `control::end_samples` decides what stays. Empty here.
        control_pending,
        pointer,
        measuring,
        animating,
        dev_tools,
        // Set only on the screenshot path, which never replaces the patch.
        still: _,
        // The run's, not the patch's: a measured run opens there once.
        opening: _,
        // The window's: the setting outlives every patch.
        motion_seen: _,
        // Set and taken within one `update`.
        pending_shortcut: _,
        // The window's, so it stays, but the tiles' node IDs are dropped.
        // `a11y/tests.rs` covers both.
        a11y: _,
        // Filled and taken within one `update` (`App::effect`).
        effects: _,
        // Filled and taken within one `update` (`App::post`).
        posted: _,
        // The window's, so it stays: a test's stepped clock keeps its
        // time across New and Open (`clock.rs`).
        clock: _,
        // Filled and taken within one turn, by the bridge.
        window_now: _,
        // The control channel's: a command that sent `new` is still
        // answered in the new patch.
        control_replies: _,
        // The window's: watchers start once, when it opens.
        watching: _,
        // Outlive a patch: the control channel, the MIDI ports, the bench
        // report (`watching.rs`).
        watchers: _,
        // The window's: each update starts and stops the timers by the new
        // patch's state (`timers.rs`).
        timers: _,
        // The window's, as the commands waiting for a draw are.
        control_frame_asked: _,
        // The window's: a new patch's scopes are drawn at the same scale.
        window_scale: _,
        // The window's: its fonts are the same for every patch.
        toolbar_width: _,
        // The window's: a dialog's answer may itself replace the patch, and
        // what waited is taken before it does (`dialogs.rs`).
        waiting: _,
        // Taken by the first turn, before anything can replace the patch.
        recovery_offer: _,
    } = &app;
    let PatchSession {
        // A new number for the new patch (`dialogs/tests.rs`).
        id: _,
        controller,
        hierarchy,
        level,
        cameras,
        level_key,
        retry_commit,
        grid,
        // Goes with the old patch, so a late answer acts on nothing.
        clipboard_write,
        clipboard_writes: _,
        positions,
        unknown_positions,
        sizes,
        selection,
        document,
        patch_info,
        edits,
        step_name,
        linked_before,
        growth,
        gestures,
        value_draft,
        learn,
        matrix,
        run_driven,
        one_module,
        scene,
        // Worked out again from the new patch's scene, when it is wanted.
        icons: _,
        patch_map,
        outline,
        mode_key,
        // Rebuilt while the pane is open (`pane/tests.rs`).
        pane,
        // Goes with the old patch's tile (`larger/tests.rs`).
        larger,
        holds,
        // Rebuilt from the new patch, as the scene is.
        values: _,
        // Rebuilt from the new patch, as the values are, with every grid
        // scrolled to its first step (`a11y/tests/grid_scroll.rs`).
        data_widgets: _,
        // Every grid starts with no current cell in the new patch.
        grid_cells: _,
        // Worked out again from the new patch's grids.
        chord_lists: _,
        lights,
        face_ranges,
        voice_cells,
        part_cells,
        band_rings,
        held_curves,
        // Positions of one engine, forgotten with it.
        held_positions: _,
        wave_captures,
        meter_levels,
        clip_holds,
        count_resets,
        line_lasts,
        // Step boundaries, as for the live dots and the time traces' words.
        line_step: _,
        trace_words: _,
        path_words: _,
        // The taps faces' tempo, set again from the new patch's Transport on its first refresh.
        face_tempo: _,
        // The rings' held steps, rebuilt from the readings.
        ring_steps: _,
        // The same for the Arpeggiator's steps.
        note_steps: _,
        // What the slice and the stems faces hold between steps, read again
        // from the new patch's modules.
        slice_steps: _,
        stems_steps: _,
        // The runners' starts, noted again from the new patch's lamps.
        runner_fires: _,
        traces,
        face_traces,
        carrying,
        seen,
        shown_triggers,
        audio,
        engine,
    } = session;
    let EngineLink {
        stream,
        // Rebuilt around the new engine's telemetry.
        monitor: _,
        live,
        midi,
        holding,
        control_seen,
        // Read the old engine, so they go with it (`watching.rs`).
        watchers,
    } = engine;

    // A new patch: only its Transport, at the top level.
    assert_eq!(controller.graph().nodes().count(), 1);
    assert!(hierarchy.is_flat());
    assert!(level.is_root());
    assert!(cameras.is_empty());
    assert_eq!(*level_key, 0);
    assert_eq!(scene.modules().len(), 1);
    assert_eq!(patch_map.structure.tiles.len(), 1);
    assert!(!outline.active && !outline.has_jump());
    assert!(pane.scene.modules().is_empty(), "the pane is closed");
    assert!(larger.shown.is_none(), "the larger view is closed");
    assert!(holds.is_empty());
    assert!(retry_commit.is_none());
    assert!(grid.unsent.is_none() && !grid.waiting());
    assert!(clipboard_write.is_none());
    assert!(!positions.contains_key(&added.0));
    assert!(unknown_positions.is_empty());
    assert!(sizes.is_empty());
    assert!(!mode_key.contains(&(99, 0, 1)));
    assert_eq!(gestures.chooser(), None);
    assert!(linked_before.is_none());
    assert_eq!(growth.shown, (0, None));
    assert!(value_draft.is_none());
    assert!(lights.is_empty());
    assert!(face_ranges.is_empty() && band_rings.is_empty());
    assert!(voice_cells.is_empty(), "the old patch's voices are gone");
    assert!(part_cells.is_empty(), "the old patch's parts are gone");
    assert!(held_curves.is_empty(), "no live curve is held over");
    assert!(!run_driven && !one_module, "neither driven nor one module");
    assert!(meter_levels.is_empty());
    assert!(wave_captures.is_empty());
    assert_eq!(clip_holds.resets((added.0, 0)), 0);
    assert!(count_resets.is_empty() && line_lasts.is_empty());
    assert!(traces.get(added.0, 0).is_none());
    assert!(face_traces.get(added.0, 0).is_none());
    assert!(carrying.is_empty());
    assert_eq!(*seen, crate::seen::SeenBy::default());
    assert!(shown_triggers.is_empty());
    assert!(audio.is_idle() && !audio.stopped());
    assert!(selection.is_empty());
    assert_eq!(document.file(), None);
    assert_eq!(*generation, 2, "one engine more");
    assert!(stream.playback().is_off(), "this run still plays nothing");
    assert_eq!(live.probes().count(), 0);
    assert!(midi.is_none());
    assert!(!holding);
    assert!(patch_info.tag_draft.is_empty());
    assert!(drops.is_empty());
    assert_eq!(meter.stats().fps, 0.0, "the frame meter starts again");
    assert!(control_seen.is_none());
    assert!(
        watchers.none_running(),
        "the new engine's watchers start on the next update"
    );
    assert!(!learn.is_on());
    assert!(edits.history.undo_step().is_none());
    assert_eq!(
        edits.arrow_group(),
        crate::edits::ArrowGroup::Closed,
        "an old arrow group cannot reach the new patch"
    );
    assert!(matrix.selected.is_none());
    assert!(step_name.is_none());
    assert!(control_pending.is_empty());

    // Every overlay closes, but the Preferences window stays.
    assert_eq!(overlays.owner(), InputOwner::Preferences);
    assert!(overlays.help.is_none());

    // What outlives the patch.
    assert!(!test_modules);
    assert!(!modules.is_empty());
    assert_eq!(*right_tab, Tab::Matrix);
    assert_eq!(*patches_open, 5);
    assert_eq!(*browser_key, 7);
    assert_eq!(*frame_key, 10, "a new patch is framed");
    assert_eq!(format!("{reporter:?}"), report, "--bench-seconds still counts");
    assert_eq!(control.len(), 1);
    assert_eq!(pointer.push(Vec::new()), serial + 1);
    assert!(*measuring);
    assert!(*animating);
    assert!(*dev_tools);
    let kept: Vec<_> = alerts.kept().iter().map(|kept| kept.text.as_str()).collect();
    assert_eq!(kept, ["kept"]);
    assert_ne!(alerts.status(), "said");
}

/// New and Open end MIDI learn. When no patch comes in, because Open was
/// cancelled or failed, learn mode stays on with the same parameter armed
/// (midi-learn.md, Making a mapping).
#[test]
fn midi_learn_ends_with_the_patch_and_not_before() {
    let tmp = TempDir::new("learn-and-open");
    let param = (4, 0);
    let mut ui = Ui::open("subtractive.ron");
    let example = ui.app().session.document.file().unwrap().to_path_buf();
    let start = |ui: &mut Ui| {
        let app = ui.app_mut();
        app.session.learn.start();
        app.session.learn.arm(param, None);
    };
    let learning = |ui: &Ui| {
        let app = ui.app();
        (app.ui_snapshot().learning, app.session.learn.is_armed(param))
    };

    start(&mut ui);
    fake::answer_open(None);
    ui.send(crate::Message::File(crate::FileAction::Open));
    assert_eq!(learning(&ui), (true, true), "a cancelled Open changes nothing");

    fake::answer_open(Some(tmp.0.join("missing.ron")));
    ui.send(crate::Message::File(crate::FileAction::Open));
    assert_eq!(learning(&ui), (true, true), "a failed Open changes nothing");
    ui.tap(Key::Escape, Modifiers::NONE);

    start(&mut ui);
    fake::answer_open(Some(example));
    ui.send(crate::Message::File(crate::FileAction::Open));
    assert_eq!(learning(&ui), (false, false), "Open ends learn mode");

    start(&mut ui);
    ui.send(crate::Message::File(crate::FileAction::New));
    assert_eq!(learning(&ui), (false, false), "New ends learn mode");

    // An unsaved change makes New ask first.
    ui.app_mut().edit(|app| {
        app.session.controller.add_module(&osc::OSCILLATOR).unwrap();
        app.commit();
    });
    start(&mut ui);
    ui.send(crate::Message::File(crate::FileAction::New));
    assert!(ui.app().ui_snapshot().question.is_some(), "New asks about the change");
    ui.tap(Key::Escape, Modifiers::NONE);
    assert_eq!(learning(&ui), (true, true), "a cancelled New changes nothing");
}

/// `--output-safety` is not saved, and it holds for the whole run: a patch
/// opened later plays with it too.
#[test]
fn the_output_safety_flag_holds_for_a_new_patch() {
    let mut args = app_args();
    args.output_safety = Some(OutputSafety::Clean);
    let mut app = App::new(args);

    assert!(app.replace(Source::Empty));

    assert_eq!(app.session.engine.stream.output_safety(), OutputSafety::Clean);
}

/// Opening a patch closes help, even the help that offered it as an example.
#[test]
fn a_new_patch_closes_help() {
    let mut ui = Ui::open("subtractive.ron");
    open_overlay(&mut ui, InputOwner::Help);

    assert!(ui.app_mut().replace(Source::Empty));

    assert_eq!(ui.app().input_owner(), InputOwner::Canvas);
}

/// The canvas menus hold the Your patches shortcut and Tab.
#[test]
fn a_canvas_menu_keeps_the_browser_shortcut_from_opening_your_patches() {
    let tmp = TempDir::new("patches-over-menu");
    for owner in [InputOwner::TileMenu, InputOwner::ProbeMenu] {
        let mut ui = Ui::open("subtractive.ron");
        let mut preferences = ui.app().rig.store.saved().clone();
        preferences.library = Some(tmp.0.clone());
        let _ = ui.app_mut().rig.store.save(preferences);
        open_overlay(&mut ui, owner);

        ui.tap(Key::Character('o'), Modifiers::platform_shortcut() | Modifiers::SHIFT);
        assert_eq!(ui.app().input_owner(), owner);
        ui.tap(Key::Tab, Modifiers::NONE);
        assert_eq!(ui.app().input_owner(), owner);
        assert_eq!(ui.focused_field(), None);
    }
}

/// The patch form reuses field IDs across New. Its reported focus must
/// still agree with the widget before another key reaches the canvas.
#[test]
fn replacing_a_patch_rechecks_the_reused_field_focus() {
    let mut ui = Ui::open("subtractive.ron");
    let field = crate::patch_info::tags_part();
    let at = ui.field(&field);
    ui.move_to(at);
    ui.press();
    ui.release();
    assert_eq!(ui.app().focus.as_ref(), Some(&field));
    let generation = ui.app().generation;
    ui.send(crate::Message::File(crate::FileAction::New));
    ui.redraw();
    assert!(ui.app().generation > generation);
    let actual = ui.focused_field();
    assert_eq!(ui.app().focus, actual);
}

/// A patch that does not load shows the reason in the window, and the status
/// line says the same. The running patch stays.
#[test]
fn a_failed_open_shows_the_reason_in_the_window() {
    let tmp = TempDir::new("open-fails");
    let mut app = app();
    let _ = fake::asked();
    let generation = app.generation;

    assert!(!app.replace(Source::File(&tmp.0.join("missing.ron"))));

    let status = app.alerts.status().to_string();
    assert!(status.starts_with("Could not open the patch"), "{status}");
    assert!(status.ends_with("The current patch is unchanged."), "{status}");
    assert_eq!(app.ui_snapshot().question.unwrap().text, status);
    assert_eq!(app.generation, generation, "the engine was not rebuilt");
}

/// A save that cannot be written shows the reason in the window after Save As,
/// and the patch stays untitled.
#[test]
fn a_failed_save_shows_the_reason_in_the_window() {
    let tmp = TempDir::new("save-fails");
    // A file where the folder should be: the save cannot be written.
    std::fs::write(tmp.0.join("blocked"), "").unwrap();
    fake::answer_save(Some(tmp.0.join("blocked").join("patch.ron")));
    let mut ui = Ui::with_app(app());
    let _ = fake::asked();

    ui.tap(Key::Character('s'), Modifiers::platform_shortcut());

    let status = ui.app().alerts.status().to_string();
    assert!(status.starts_with("Could not save \"patch.ron\""), "{status}");
    assert!(status.ends_with("Your changes are not saved."), "{status}");
    let asked = fake::asked();
    assert!(matches!(asked.as_slice(), [Asked::Save(_)]), "{asked:?}");
    assert_eq!(ui.app().ui_snapshot().question.unwrap().text, status);
    assert_eq!(ui.app().session.document.file(), None);
}

/// A patch whose saved panel names an item that is gone and leaves one out.
const BAD_PANEL: &str = r#"Patch(
    version: 1,
    metadata: Metadata(name: "Repair"),
    subpatches: {"voice": SubPatch(
        metadata: Metadata(name: "Voice"),
        modules: [PatchModule(id: 1, kind: "core.filter.multimode@2", params: {"resonance": 0.0479128})],
        exposed: [Exposed(name: "Cutoff", module: 1, param: "cutoff")],
        panel: Some(Panel(size: (3, 3), widgets: [Widget(kind: Knob, bind: "Gone")])),
    )},
    modules: [
        PatchModule(id: 1, kind: "core.struct.subpatch@1", subpatch: Some("voice")),
        PatchModule(id: 2, kind: "core.clock.transport@1"),
    ],
)"#;

/// The repair note is a warning in the status line, so it is a Status node,
/// which a screen reader announces: the player hears that Save will change the
/// file.
#[test]
fn a_repaired_panel_is_announced() {
    let tmp = TempDir::new("panel-announced");
    let path = tmp.0.join("voice.ron");
    std::fs::write(&path, BAD_PANEL).unwrap();
    let mut app = app();
    assert!(app.replace(Source::File(&path)));
    let mut ui = Ui::with_app(app);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let status = tree.node_by_id(&crate::stats_bar::status_node(ui.app().alerts.spoken()));
    assert_eq!(status.role(), accesskit::Role::Status, "a screen reader speaks it");
    assert_eq!(status.live(), Some(accesskit::Live::Polite));
    let words = status.name().unwrap_or_default();
    assert!(words.contains("its panel was put right"), "{words}");
    assert!(ui.app().unsaved());

    // Opened while a screen reader listens, it is announced, once.
    let mut ui = Ui::open("subtractive.ron");
    let mut listener = crate::ui_test::announced::Listener::starts(&mut ui);
    assert!(ui.app_mut().replace(Source::File(&path)));
    let heard = listener.hears(&mut ui);
    assert_eq!(heard.len(), 1, "{heard:?}");
    assert!(heard[0].contains("its panel was put right"), "{heard:?}");
}

/// A patch whose saved panel had to be put right opens with a note that
/// lists what changed, and counts as changed until it is saved. The file is
/// written only then, and opens clean after.
#[test]
fn a_repaired_panel_is_noted_and_saved_only_by_the_player() {
    let tmp = TempDir::new("panel-repair");
    let path = tmp.0.join("voice.ron");
    let text = BAD_PANEL;
    std::fs::write(&path, text).unwrap();
    let mut app = app();
    assert!(app.replace(Source::File(&path)));
    let status = app.alerts.status().to_string();
    assert!(
        status.contains(
            "Voice: its panel was put right: \"Gone\" is not exposed, so its widget was removed; \"Cutoff\" was added."
        ),
        "{status}"
    );
    assert!(app.unsaved(), "the patch is not what the file holds");
    assert_eq!(std::fs::read_to_string(&path).unwrap(), text, "the file is as it was");

    assert!(app.write_to(path.clone()));
    assert!(!app.unsaved());
    assert!(app.replace(Source::File(&path)));
    assert!(!app.unsaved());
    assert!(!app.alerts.status().contains("put right"));
}
