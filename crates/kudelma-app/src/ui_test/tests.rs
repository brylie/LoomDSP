use super::*;
use kudelma_canvas::CanvasEvent;
use kudelma_core::{InputRef, OutputRef, ParamKey, input, output, param, param_index};
use kudelma_modules::{display, env, filter, fx, level, lfo, math, test_modules, transport, ui};
use kudelma_test::TempDir;

/// Selects one module and finds a parameter label in its inspector.
fn inspector_row(ui: &mut Ui, module: u32, label: &str) -> Point {
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::SelectModule(module)));
    ui.redraw();
    ui.text(label).expect("inspector parameter row").center()
}

/// A drag into the inspector uses the normal assignment defaults and
/// records one undo step; the same output cannot add a duplicate.
#[test]
fn an_output_dropped_on_an_inspector_row_assigns_once() {
    let mut ui = Ui::open("subtractive.ron");
    let row = inspector_row(&mut ui, 4, "Cutoff");
    let from = ui.output(7, "out");
    let before = ui.app().session.controller.graph().assignments().count();
    ui.drag(from, row, 12);
    let assignments: Vec<_> = ui
        .app()
        .session
        .controller
        .graph()
        .assignments()
        .map(|(_, a)| *a)
        .collect();
    assert_eq!(assignments.len(), before + 1);
    let added = assignments.last().expect("new assignment");
    assert_eq!(added.depth, 0.25);
    assert_eq!(added.polarity, None);
    assert_eq!(
        added.source,
        OutputRef {
            module: ModuleId(7),
            port: 0
        }
    );
    assert!(added.enabled);
    ui.drag(from, row, 12);
    assert_eq!(ui.app().session.controller.graph().assignments().count(), before + 1);
    assert!(ui.app().alerts.status().contains("already modulates"));
    let _ = ui.app_mut().send(Message::Undo);
    assert_eq!(ui.app().session.controller.graph().assignments().count(), before);
}

/// Moving between parameter rows changes the one highlighted target.
#[test]
fn only_the_inspector_row_under_an_output_drag_is_highlighted() {
    let mut ui = Ui::open("subtractive.ron");
    let cutoff = inspector_row(&mut ui, 4, "Cutoff");
    let resonance = ui.text("Resonance").expect("Resonance row").center();
    let from = ui.output(7, "out");
    ui.move_to(from);
    ui.press();
    ui.move_to(cutoff);
    assert_eq!(
        ui.app().session.gestures.assign_drag().expect("window drag").zoom,
        ui.canvas().camera.zoom
    );
    assert_eq!(ui.app().session.gestures.drop_row(), Some((4, 0)));
    ui.move_to(resonance);
    assert_eq!(ui.app().session.gestures.drop_row(), Some((4, 1)));
    ui.release();
}

/// A whole-number toggle starts at one step of depth, as on its tile.
#[test]
fn an_output_dropped_on_a_toggle_row_uses_one_step() {
    let mut ui = Ui::open("subtractive.ron");
    let row = inspector_row(&mut ui, 10, "Run");
    let from = ui.output(7, "out");
    ui.drag(from, row, 12);
    let (_, assignment) = ui
        .app()
        .session
        .controller
        .graph()
        .assignments()
        .last()
        .expect("assignment");
    assert_eq!(assignment.target, ModuleId(10));
    assert_eq!(assignment.depth, 1.0);
}

/// The Button's latch is button-only on the tile, so its inspector row
/// does not highlight or take an output drop.
#[test]
fn a_button_only_parameter_row_rejects_a_drop() {
    let mut ui = Ui::open("subtractive.ron");
    let button = select_new(&mut ui, &ui::BUTTON);
    let row = inspector_row(&mut ui, button.0, "On");
    let from = ui.output(7, "out");
    let before = ui.app().session.controller.graph().assignments().count();
    ui.move_to(from);
    ui.press();
    ui.move_to(row);
    assert_eq!(ui.app().session.gestures.drop_row(), None);
    ui.release();
    assert_eq!(ui.app().session.controller.graph().assignments().count(), before);
}

/// A normal parameter with no tile widget still accepts a row drop.
#[test]
fn an_inspector_only_parameter_accepts_a_drop() {
    let mut ui = Ui::open("subtractive.ron");
    let button = select_new(&mut ui, &ui::BUTTON);
    let row = inspector_row(&mut ui, button.0, "Mode");
    let from = ui.output(7, "out");
    let before = ui.app().session.controller.graph().assignments().count();
    ui.drag(from, row, 12);
    assert_eq!(ui.app().session.controller.graph().assignments().count(), before + 1);
    let (_, assignment) = ui
        .app()
        .session
        .controller
        .graph()
        .assignments()
        .last()
        .expect("assignment");
    assert_eq!(assignment.target, button);
}

/// Escape and focus loss clear the drag before any release can assign.
#[test]
fn escape_and_focus_loss_cancel_an_inspector_drop() {
    for focus_loss in [false, true] {
        let mut ui = Ui::open("subtractive.ron");
        let row = inspector_row(&mut ui, 4, "Cutoff");
        let from = ui.output(7, "out");
        let before = ui.app().session.controller.graph().assignments().count();
        ui.move_to(from);
        ui.press();
        ui.move_to(row);
        if focus_loss {
            ui.step(&[crate::ui_test::Input::unfocused()]);
        } else {
            ui.tap(Key::Escape, Modifiers::NONE);
        }
        ui.release();
        assert_eq!(ui.app().session.controller.graph().assignments().count(), before);
        assert!(ui.app().session.gestures.assign_drag().is_none());
    }
}

/// Empty canvas, an outside-window release, and MIDI learn all discard
/// the output without making an assignment.
#[test]
fn empty_outside_and_learn_mode_make_no_inspector_assignment() {
    let mut ui = Ui::open("subtractive.ron");
    let row = inspector_row(&mut ui, 4, "Cutoff");
    let from = ui.output(7, "out");
    let before = ui.app().session.controller.graph().assignments().count();
    let canvas = ui.canvas();
    ui.drag(from, Point::new(canvas.bounds.x + 4.0, canvas.bounds.y + 4.0), 8);
    assert_eq!(ui.app().session.controller.graph().assignments().count(), before);
    ui.move_to(from);
    ui.press();
    ui.move_to(row);
    ui.set_cursor(Option::<Point>::None);
    ui.step(&[crate::ui_test::Input::pointer(
        kudelma_ui_core::PointerEvent::LeftWindow,
    )]);
    ui.move_to(Point::new(WINDOW.width + 20.0, WINDOW.height + 20.0));
    assert!(
        ui.app()
            .session
            .gestures
            .assign_drag()
            .is_some_and(|drag| drag.at.is_none())
    );
    ui.release();
    assert_eq!(ui.app().session.controller.graph().assignments().count(), before);
    let _ = ui.app_mut().send(Message::Learn(crate::learn::Message::Toggle));
    ui.drag(from, row, 8);
    assert_eq!(ui.app().session.controller.graph().assignments().count(), before);
    assert_eq!(ui.app().session.gestures.drop_row(), None);
}

fn connected(ui: &Ui, from: (u32, usize), to: (u32, usize)) -> bool {
    let output = OutputRef {
        module: ModuleId(from.0),
        port: from.1,
    };
    let input = InputRef {
        module: ModuleId(to.0),
        port: to.1,
    };
    ui.app()
        .session
        .controller
        .graph()
        .cables()
        .any(|cable| cable == (output, input))
}

/// A press on an output port, moves onto an input port, and a release
/// there make a cable, through the canvas's own event handling.
#[test]
fn dragging_from_an_output_to_an_input_makes_a_cable() {
    let mut ui = Ui::open("subtractive.ron");
    let from = ui.output(8, "out");
    let to = ui.input(3, "phase");
    assert!(!connected(&ui, (8, 0), (3, 1)));
    let cables = ui.app().session.controller.graph().cables().count();

    ui.drag(from, to, 12);

    assert!(
        connected(&ui, (8, 0), (3, 1)),
        "the drag made a cable from the Amplifier's out to the Saw's phase input"
    );
    assert_eq!(ui.app().session.controller.graph().cables().count(), cables + 1);
}

/// The window-wide drag line snaps to an input under the pointer, then
/// follows the pointer again when it leaves that input.
#[test]
fn an_output_drag_line_snaps_to_a_hovered_input() {
    let mut ui = Ui::open("subtractive.ron");
    let from = ui.output(8, "out");
    let input = ui.input(3, "phase");
    ui.move_to(from);
    ui.press();
    ui.move_to(Point::new(input.x + 3.0, input.y + 2.0));
    assert_eq!(
        ui.app().session.gestures.assign_drag().expect("output drag").at,
        Some(input)
    );
    let empty = Point::new(1000.0, 800.0);
    ui.move_to(empty);
    assert_eq!(
        ui.app().session.gestures.assign_drag().expect("output drag").at,
        Some(empty)
    );
    ui.release();
}

/// panels.md, acceptance: a transport-following input shows the clock
/// mark with no cable, loses it when a cable is connected, and has it
/// back when the cable is removed. Cables are made and pulled out by
/// pointer, through the canvas.
#[test]
fn a_clock_mark_shows_only_while_the_input_follows_the_transport() {
    let mut ui = Ui::open("modulation.ron");
    // The LFO's phase input defaults to the bar phase; its other ports,
    // and the filter's inputs, follow nothing.
    let mark = |ui: &Ui| {
        let snapshot = ui.app().ui_snapshot();
        let lfo = snapshot.tiles.iter().find(|t| t.id == 5).expect("the LFO");
        lfo.inputs[0].follows_transport
    };
    let canvas_mark = |ui: &Ui| ui.app().session.scene.module(5).and_then(|m| m.clock_mark_centre(0));
    assert_eq!(mark(&ui), Some("bar_phase"));
    assert!(canvas_mark(&ui).is_some());
    let filter = ui.app().ui_snapshot();
    let filter = filter.tiles.iter().find(|t| t.id == 4).expect("the filter");
    assert!(filter.inputs.iter().all(|p| p.follows_transport.is_none()));

    let from = ui.output(3, "out");
    let to = ui.input(5, "phase");
    ui.drag(from, to, 12);
    assert!(connected(&ui, (3, 0), (5, 0)), "the drag made a cable");
    assert_eq!(mark(&ui), None);
    assert_eq!(canvas_mark(&ui), None);

    // Pull the cable out of the input and drop it on empty canvas.
    let away = Point::new(to.x - 60.0, to.y - 80.0);
    ui.drag(to, away, 12);
    assert!(!connected(&ui, (3, 0), (5, 0)), "the cable is gone");
    assert_eq!(mark(&ui), Some("bar_phase"));
    assert!(canvas_mark(&ui).is_some());
}

/// Turning a knob on a tile builds the panel controls again, but never
/// the tiles, ports, and cables (ADR-0010). The counters are this
/// thread's, so other tests running at the same time do not count.
#[test]
fn turning_a_knob_builds_only_the_controls() {
    use kudelma_canvas::stats::RenderCounts;
    let mut ui = Ui::open("subtractive.ron");
    let cutoff = |ui: &Ui| {
        ui.app()
            .session
            .controller
            .graph()
            .node(ModuleId(4))
            .expect("filter")
            .params[0]
    };
    let before_value = cutoff(&ui);
    let before = RenderCounts::this_thread();

    let knob = ui.control(4, "cutoff");
    ui.drag(knob, Point::new(knob.x, knob.y - 40.0), 8);

    let after = RenderCounts::this_thread();
    assert_ne!(cutoff(&ui), before_value, "the drag turned the knob");
    assert!(after.control_builds > before.control_builds, "{before:?} -> {after:?}");
    assert_eq!(after.scene_builds, before.scene_builds, "{before:?} -> {after:?}");
}

/// The Mode list opens and draws over the tile in the real view. Arrow
/// keys change its highlight, and Enter commits the chosen mode.
#[test]
fn envelope_mode_popup_draws_and_accepts_keyboard_choice() {
    let mut ui = Ui::open("subtractive.ron");
    let mode = ui.control(5, "mode");
    ui.move_to(mode);
    ui.press();
    ui.release();
    ui.tap(Key::Down, Modifiers::NONE);
    let current = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(5))
        .expect("filter envelope");
    let index = param!(env::ENVELOPE, "mode").index();
    assert_eq!(current.params[index], 0.0, "arrows highlight without committing");
    ui.tap(Key::Enter, Modifiers::NONE);

    let node = ui
        .app()
        .session
        .controller
        .graph()
        .node(ModuleId(5))
        .expect("filter envelope");
    assert_eq!(node.params[index], 1.0);
}

/// Ctrl+Z (Cmd+Z on macOS) reaches the app through the canvas and
/// undoes the cable the drag made.
#[test]
fn undo_key_removes_a_dragged_cable() {
    let mut ui = Ui::open("subtractive.ron");
    let from = ui.output(8, "out");
    let to = ui.input(3, "phase");
    ui.drag(from, to, 12);
    assert!(connected(&ui, (8, 0), (3, 1)));

    ui.tap(Key::Character('z'), Modifiers::platform_shortcut());

    assert!(!connected(&ui, (8, 0), (3, 1)), "undo removed the cable");
}

/// A over empty canvas opens the browser. Its focus task gives the
/// search field focus, so typed text goes there, and Enter adds the
/// first match.
#[test]
fn the_browser_search_field_takes_typing() {
    let mut ui = Ui::open("subtractive.ron");
    let modules = ui.app().session.controller.graph().nodes().count();
    let canvas = ui.canvas();
    ui.move_to(Point::new(canvas.bounds.x + 8.0, canvas.bounds.y + 8.0));
    ui.tap(Key::Character('a'), Modifiers::NONE);
    assert!(ui.app().overlays.browser().is_some(), "A opens the browser");

    ui.typewrite("svf");
    ui.tap(Key::Enter, Modifiers::NONE);

    assert!(
        ui.app().overlays.browser().is_none(),
        "Enter adds the match and closes the browser"
    );
    assert_eq!(ui.app().session.controller.graph().nodes().count(), modules + 1);
}

/// Copy writes the selected module to the clipboard through a task, and
/// paste reads it back through another.
#[test]
fn copy_and_paste_go_through_the_clipboard() {
    let mut ui = Ui::open("subtractive.ron");
    let modules = ui.app().session.controller.graph().nodes().count();
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::Select(vec![4])));
    let canvas = ui.canvas();
    ui.move_to(Point::new(canvas.bounds.x + 8.0, canvas.bounds.y + 8.0));

    ui.tap(Key::Character('c'), Modifiers::platform_shortcut());
    assert!(ui.clipboard().is_some(), "copy wrote the clipboard");
    ui.tap(Key::Character('v'), Modifiers::platform_shortcut());

    assert_eq!(ui.app().session.controller.graph().nodes().count(), modules + 1);
}

/// The same drag released on empty canvas makes no cable.
#[test]
fn dragging_onto_empty_canvas_makes_no_cable() {
    let mut ui = Ui::open("subtractive.ron");
    let from = ui.output(8, "out");
    let cables = ui.app().session.controller.graph().cables().count();
    let canvas = ui.canvas();
    let empty = Point::new(canvas.bounds.x + 4.0, canvas.bounds.y + 4.0);

    ui.drag(from, empty, 12);

    assert_eq!(ui.app().session.controller.graph().cables().count(), cables);
}

#[test]
fn finds_controls_and_text_by_name() {
    let mut ui = Ui::open("subtractive.ron");
    let canvas = ui.canvas();
    assert!(canvas.bounds.width > 0.0 && canvas.bounds.height > 0.0);
    let knob = ui.control(4, "cutoff");
    assert!(canvas.bounds.contains(knob), "{knob:?} is on the canvas {canvas:?}");
    assert!(ui.text("no widget shows this").is_none());

    // A click on the filter's title selects it, and the inspector then
    // shows its parameter rows.
    let title = {
        let module = ui.app().session.scene.module(4).expect("filter in the scene");
        let b = module.bounds();
        Point::new(b.x + b.width * 0.5, b.y + 6.0)
    };
    let title = ui.canvas().to_window(title);
    ui.move_to(title);
    ui.press();
    ui.release();
    assert_eq!(ui.app().session.selection, [4].into());
    let row = ui.text("Cutoff").expect("the inspector shows the Cutoff row");
    assert!(!canvas.bounds.intersects(row), "the row {row:?} is beside the canvas");
}

/// The paired MIDI range fields retain text across Tab and clear it on
/// Escape, leaving the row, or undoing an options change.
#[test]
fn a_midi_range_draft_lives_only_in_the_pair_of_fields() {
    use crate::learn::Message as Learn;
    let mut ui = Ui::open("subtractive.ron");
    let module = 4;
    let index = 0;
    let ctl = &mut ui.app_mut().session.controller;
    ctl.map_midi(
        kudelma_core::MidiControl {
            channel: 0,
            controller: 21,
        },
        kudelma_core::ModuleId(module),
        index,
    )
    .unwrap();
    ui.app_mut().commit();
    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(module)));
    ui.send(Message::Learn(Learn::MidiOptionsRows { module, index }));
    let [low, high] = ui.app().midi_range_fields().unwrap();
    let none = Modifiers::NONE;
    let draft = || {
        Message::Learn(Learn::MidiRangeText {
            module,
            index,
            low: "0.2".into(),
            high: "0.8".into(),
        })
    };
    let at = ui.field(&low);
    ui.move_to(at);
    ui.press();
    ui.release();
    assert_eq!(ui.app().focus.as_ref(), Some(&low));
    ui.send(draft());
    ui.tap(Key::Tab, none);
    assert_eq!(ui.focused_field(), Some(high.clone()));
    assert!(ui.app().session.learn.has_range_draft());
    ui.tap(Key::Tab, Modifiers::SHIFT);
    assert_eq!(ui.focused_field(), Some(low.clone()));
    assert!(ui.app().session.learn.has_range_draft());
    ui.tap(Key::Escape, none);
    assert!(!ui.app().session.learn.has_range_draft());

    // Tab past either end leaves the pair, and leaving commits both
    // (Brylie's decision, 2026-11-25): the focus moves on in the column,
    // not to the canvas.
    let range = |ui: &Ui| {
        ui.app()
            .session
            .controller
            .graph()
            .midi_mapping_of(kudelma_core::ModuleId(module), index)
            .map(|(_, mapping)| (mapping.options.low, mapping.options.high))
            .unwrap()
    };
    for (field, modifiers) in [(&high, none), (&low, Modifiers::SHIFT)] {
        ui.send(Message::Inspector(crate::inspector::Message::SelectModule(module)));
        ui.send(Message::Learn(Learn::MidiOptions {
            module,
            index,
            options: kudelma_core::MidiMappingOptions::DEFAULT,
        }));
        ui.focus(field);
        ui.send(draft());
        let messages = ui.tap(Key::Tab, modifiers);
        assert!(
            ui.focused_field()
                .is_none_or(|focused| focused != low && focused != high)
        );
        assert!(!ui.app().session.learn.has_range_draft());
        assert_eq!(range(&ui), (0.2, 0.8), "leaving committed both");
        assert!(!messages.iter().any(|message| matches!(message, Message::Canvas(_))));
    }

    // A selection change leaves the pair too, and commits it.
    ui.send(Message::Learn(Learn::MidiOptions {
        module,
        index,
        options: kudelma_core::MidiMappingOptions::DEFAULT,
    }));
    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(module)));
    ui.focus(&low);
    ui.send(draft());
    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(3)));
    ui.redraw();
    assert!(!ui.app().session.learn.has_range_draft());
    assert_eq!(range(&ui), (0.2, 0.8), "a selection change committed it");

    // A range that is not one, left: the last good range stays, and the
    // status line says why.
    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(module)));
    ui.focus(&high);
    ui.send(Message::Learn(Learn::MidiRangeText {
        module,
        index,
        low: "0.9".into(),
        high: "0.1".into(),
    }));
    ui.tap(Key::Tab, none);
    assert!(!ui.app().session.learn.has_range_draft());
    assert_eq!(range(&ui), (0.2, 0.8), "the last good range stays");
    assert_eq!(
        ui.app().alerts.status(),
        "Low must be below High. The range stays 0.2 to 0.8."
    );

    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(module)));
    ui.focus(&high);
    ui.send(draft());
    let before = range(&ui).0;
    let options = kudelma_core::MidiMappingOptions {
        low: 0.4,
        ..kudelma_core::MidiMappingOptions::DEFAULT
    };
    ui.send(Message::Learn(Learn::MidiOptions { module, index, options }));
    assert!(!ui.app().session.learn.has_range_draft());
    ui.send(draft());
    ui.app_mut().undo();
    assert!(!ui.app().session.learn.has_range_draft());
    let graph = ui.app().session.controller.graph();
    assert_eq!(
        graph
            .midi_mapping_of(kudelma_core::ModuleId(module), index)
            .unwrap()
            .1
            .options
            .low,
        before,
        "undo took the options back: {:?}",
        range(&ui)
    );
}

/// A mapping's options rows are closed until asked, show what its mode
/// has, and the range fields keep bad text with its reason (midi-learn.md,
/// Mapping modes).
#[test]
fn mapping_options_rows_open_and_edit() {
    let mut ui = Ui::open("subtractive.ron");
    let id = kudelma_core::ModuleId(4);
    ui.app_mut()
        .session
        .controller
        .map_midi(
            kudelma_core::MidiControl {
                channel: 0,
                controller: 21,
            },
            id,
            0,
        )
        .unwrap();
    ui.app_mut().commit();
    ui.send(Message::Inspector(crate::inspector::Message::SelectModule(4)));
    ui.redraw();
    assert!(ui.text("Options").is_some(), "the small button beside the mapping's x");
    assert!(ui.text("Invert").is_none(), "closed until asked");

    ui.send(Message::Learn(crate::learn::Message::MidiOptionsRows {
        module: 4,
        index: 0,
    }));
    ui.redraw();
    assert!(ui.text("Range").is_some());
    assert!(ui.text("Invert").is_some());
    assert!(ui.text("Encoding").is_none());

    // Bad text stays, with the reason, and changes nothing.
    ui.send(Message::Learn(crate::learn::Message::MidiRangeText {
        module: 4,
        index: 0,
        low: "0.8".to_string(),
        high: "0.2".to_string(),
    }));
    ui.send(Message::Learn(crate::learn::Message::MidiRangeSubmit {
        module: 4,
        index: 0,
    }));
    ui.redraw();
    assert!(ui.text("Warning: Low must be below High.").is_some());
    let options = |ui: &Ui| {
        ui.app()
            .session
            .controller
            .graph()
            .midi_mapping_of(id, 0)
            .unwrap()
            .1
            .options
    };
    assert_eq!(options(&ui), kudelma_core::MidiMappingOptions::DEFAULT);
    ui.send(Message::Learn(crate::learn::Message::MidiRangeText {
        module: 4,
        index: 0,
        low: "x".to_string(),
        high: "0.2".to_string(),
    }));
    ui.send(Message::Learn(crate::learn::Message::MidiRangeSubmit {
        module: 4,
        index: 0,
    }));
    ui.redraw();
    assert!(ui.text("Warning: Not a number").is_some());

    // Good text applies on Enter, as one undo step.
    ui.send(Message::Learn(crate::learn::Message::MidiRangeText {
        module: 4,
        index: 0,
        low: "0,2".to_string(),
        high: "0.8".to_string(),
    }));
    ui.send(Message::Learn(crate::learn::Message::MidiRangeSubmit {
        module: 4,
        index: 0,
    }));
    assert_eq!((options(&ui).low, options(&ui).high), (0.2, 0.8));
    assert_eq!(ui.app().ui_snapshot().undo.as_deref(), Some("change MIDI mapping"));

    // A more exact end, from a script or a patch file, shows in full, so
    // editing the other field leaves it exactly as it was.
    ui.send(Message::Learn(crate::learn::Message::MidiOptions {
        module: 4,
        index: 0,
        options: kudelma_core::MidiMappingOptions {
            low: 0.333_33,
            ..options(&ui)
        },
    }));
    let crate::inspector::Inspector::Module(rows) = ui.app().ui_snapshot().inspector else {
        panic!("the filter's inspector");
    };
    let shown_low = rows.params[0].mapping_options.as_ref().unwrap().low.clone();
    ui.send(Message::Learn(crate::learn::Message::MidiRangeText {
        module: 4,
        index: 0,
        low: shown_low,
        high: "0.7".to_string(),
    }));
    ui.send(Message::Learn(crate::learn::Message::MidiRangeSubmit {
        module: 4,
        index: 0,
    }));
    assert_eq!((options(&ui).low, options(&ui).high), (0.333_33, 0.7));

    // Relative shows its encoding, and has no range or invert.
    let relative = options(&ui).with_mode(kudelma_core::MidiMode::Relative(kudelma_core::MidiEncoding::SignBit));
    ui.send(Message::Learn(crate::learn::Message::MidiOptions {
        module: 4,
        index: 0,
        options: relative,
    }));
    ui.redraw();
    assert!(ui.text("Encoding").is_some());
    assert!(ui.text("Invert").is_none());
    assert_eq!((options(&ui).low, options(&ui).high), (0.0, 1.0));

    ui.send(Message::Learn(crate::learn::Message::MidiOptionsRows {
        module: 4,
        index: 0,
    }));
    ui.redraw();
    assert!(ui.text("Encoding").is_none());
}

/// A range of a mapping that does not pass goes as its pair is left, and the
/// line says why and what stays (midi-learn.md).
#[test]
fn leaving_a_refused_midi_range_says_what_stays() {
    use crate::learn::Message as Learn;
    for (low, high, why) in [
        ("0.8", "0.2", "Low must be below High."),
        ("0.5", "2", "Low and High must be from 0 to 1."),
        ("nan", "0.2", "Low and High must be from 0 to 1."),
        ("x", "0.2", "Not a number."),
    ] {
        let mut ui = Ui::open("subtractive.ron");
        let id = kudelma_core::ModuleId(4);
        let control = kudelma_core::MidiControl {
            channel: 0,
            controller: 21,
        };
        ui.app_mut().session.controller.map_midi(control, id, 0).unwrap();
        ui.app_mut().commit();
        ui.send(Message::Inspector(crate::inspector::Message::SelectModule(4)));
        let options = kudelma_core::MidiMappingOptions {
            low: 0.2,
            high: 0.8,
            ..kudelma_core::MidiMappingOptions::DEFAULT
        };
        ui.send(Message::Learn(Learn::MidiOptions {
            module: 4,
            index: 0,
            options,
        }));
        ui.send(Message::Learn(Learn::MidiOptionsRows { module: 4, index: 0 }));
        ui.send(Message::Learn(Learn::MidiRangeText {
            module: 4,
            index: 0,
            low: low.to_string(),
            high: high.to_string(),
        }));
        ui.send(Message::Learn(Learn::MidiOptionsRows { module: 4, index: 0 }));
        assert_eq!(
            ui.app().ui_snapshot().status,
            format!("{why} The range stays 0.2 to 0.8.")
        );
        let graph = ui.app().session.controller.graph();
        let (_, mapping) = graph.midi_mapping_of(id, 0).expect("a mapping");
        assert_eq!((mapping.options.low, mapping.options.high), (0.2, 0.8));
    }
}

/// Adds a module of `kind`, selects it, and draws the inspector.
fn select_new(ui: &mut Ui, kind: &'static kudelma_core::ModuleDescriptor) -> ModuleId {
    let id = ui
        .app_mut()
        .session
        .controller
        .add_module(kind)
        .expect("a built-in module");
    ui.app_mut().commit();
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::SelectModule(id.0)));
    ui.centre_on(id.0);
    id
}

/// Dragging the grip previews without rebuilding and commits one undo step.
#[test]
fn resizing_scope_with_pointer_and_keyboard() {
    let mut ui = Ui::open("modulation.ron");
    let scope = select_new(&mut ui, &display::SCOPE);
    let target = ui.app_mut().session.controller.add_module(&math::MUL).unwrap();
    ui.app_mut()
        .session
        .controller
        .connect_ports(scope, output!(display::SCOPE, "out"), target, input!(math::MUL, "a"))
        .unwrap();
    ui.app_mut().commit();
    ui.app_mut().session.positions.insert(scope.0, (300.0, 100.0));
    ui.app_mut().refresh();
    ui.app_mut().session.edits.history.clear();
    ui.centre_on(scope.0);
    let tile = ui.app().session.scene.module(scope.0).unwrap();
    let bounds = tile.bounds();
    let original = (tile.width(), tile.height());
    let output_before = tile.output_position(0);
    let generation = ui.app().session.scene.generation();
    let canvas = ui.canvas();
    let from = canvas.to_window(Point::new(
        bounds.x + bounds.width - 3.0,
        bounds.y + bounds.height - 3.0,
    ));
    let to = canvas.to_window(Point::new(
        bounds.x + bounds.width + 2.0 * kudelma_canvas::GRID - 3.0,
        bounds.y + bounds.height + 3.0 * kudelma_canvas::GRID - 3.0,
    ));
    ui.move_to(from);
    ui.press();
    ui.move_to(to);
    assert_eq!(
        ui.app().session.scene.generation(),
        generation,
        "preview does not rebuild the scene"
    );
    ui.release();
    let resized = ui.app().session.scene.module(scope.0).unwrap();
    assert_eq!(
        (resized.width(), resized.height()),
        (
            original.0 + 2.0 * kudelma_canvas::GRID,
            original.1 + 3.0 * kudelma_canvas::GRID
        )
    );
    assert_ne!(ui.app().session.scene.generation(), generation);
    // The output moves with the right edge and keeps its row: the extra
    // height goes to the display.
    let output_after = resized.output_position(0);
    assert!(output_after.x > output_before.x && output_after.y == output_before.y);
    assert!(
        matches!(ui.app().session.scene.hit(output_after, 4.0), kudelma_canvas::Hit::Port(port) if port.module == scope.0 && port.output)
    );
    assert_eq!(
        ui.app().session.scene.port_position(kudelma_canvas::PortRef {
            module: scope.0,
            index: 0,
            output: true
        }),
        Some(output_after)
    );
    let saved = ui.app().current_patch().to_ron().unwrap();
    let loaded = kudelma_patch::Patch::from_ron(&saved).unwrap();
    assert_eq!(
        loaded.modules.iter().find(|module| module.id == scope.0).unwrap().size,
        ui.app().session.sizes.get(&scope.0).copied()
    );
    ui.app_mut().undo();
    let undone = ui.app().session.scene.module(scope.0).unwrap();
    assert_eq!((undone.width(), undone.height()), original);
    assert!(ui.app().session.edits.history.undo_step().is_none());
    ui.app_mut().redo();
    assert_eq!(
        ui.app().session.scene.module(scope.0).unwrap().width(),
        original.0 + 2.0 * kudelma_canvas::GRID
    );
    ui.tap(Key::Right, Modifiers::ALT);
    assert_eq!(
        ui.app().session.scene.module(scope.0).unwrap().width(),
        original.0 + 3.0 * kudelma_canvas::GRID
    );
    ui.app_mut().undo();
    assert_eq!(
        ui.app().session.scene.module(scope.0).unwrap().width(),
        original.0 + 2.0 * kudelma_canvas::GRID
    );
}

/// The inspector applies a placeholder label as one reversible patch edit.
#[test]
fn placeholder_label_is_editable_and_undoable() {
    let mut ui = Ui::open("subtractive.ron");
    let missing = ui
        .app_mut()
        .session
        .controller
        .add_unknown(kudelma_core::UnknownModule {
            kind: "future.effect@1".into(),
            params: Default::default(),
            ranges: Default::default(),
            data: Default::default(),
            inputs: vec![],
            outputs: vec![],
            parameters: vec![],
        })
        .unwrap();
    ui.app_mut().commit();
    ui.app_mut().session.edits.history.clear();
    let label = inspector_row(&mut ui, missing.0, "Label");
    ui.move_to(Point::new(label.x + 25.0, label.y + 28.0));
    ui.press();
    ui.release();
    ui.typewrite("My effect");
    assert_eq!(
        ui.app()
            .current_patch()
            .modules
            .iter()
            .find(|m| m.id == missing.0)
            .unwrap()
            .label,
        None
    );
    assert!(ui.app().session.edits.history.undo_step().is_none());
    ui.tap(Key::Enter, Modifiers::NONE);
    assert_eq!(
        ui.app()
            .current_patch()
            .modules
            .iter()
            .find(|m| m.id == missing.0)
            .unwrap()
            .label
            .as_deref(),
        Some("My effect")
    );
    let copied = ui.app_mut().copy().unwrap();
    assert!(copied.contains("My effect"));
    ui.app_mut().undo();
    assert_eq!(
        ui.app()
            .current_patch()
            .modules
            .iter()
            .find(|m| m.id == missing.0)
            .unwrap()
            .label,
        None
    );
    assert!(ui.app().session.edits.history.undo_step().is_none());
    ui.app_mut().redo();
    assert_eq!(
        ui.app()
            .current_patch()
            .modules
            .iter()
            .find(|m| m.id == missing.0)
            .unwrap()
            .label
            .as_deref(),
        Some("My effect")
    );
    ui.redraw();
    let label = ui.text("Label").unwrap().center();
    ui.move_to(Point::new(label.x + 25.0, label.y + 28.0));
    ui.press();
    ui.release();
    ui.tap(Key::End, Modifiers::NONE);
    for _ in 0..9 {
        ui.tap(Key::Backspace, Modifiers::NONE);
    }
    ui.tap(Key::Enter, Modifiers::NONE);
    assert_eq!(
        ui.app()
            .current_patch()
            .modules
            .iter()
            .find(|m| m.id == missing.0)
            .unwrap()
            .label,
        None
    );
    ui.app_mut().undo();
    assert_eq!(
        ui.app()
            .current_patch()
            .modules
            .iter()
            .find(|m| m.id == missing.0)
            .unwrap()
            .label
            .as_deref(),
        Some("My effect")
    );
}

/// Opening and saving placeholders preserves absent and fractional positions.
#[test]
fn unknown_positions_round_trip_until_moved() {
    let dir = kudelma_test::TempDir::new("unknown-positions");
    let path = dir.join("patch.ron");
    std::fs::write(
        &path,
        r#"Patch(version: 1, metadata: Metadata(name: "Missing"), modules: [
        (id: 1, kind: "future.one@1"),
        (id: 2, kind: "future.two@1", position: Some((17.25, 45.5))),
        (id: 3, kind: "core.clock.transport@1")
    ])"#,
    )
    .unwrap();
    let mut ui = Ui::open(path.to_str().unwrap());
    let patch = ui.app().current_patch();
    assert_eq!(patch.modules.iter().find(|m| m.id == 1).unwrap().position, None);
    assert_eq!(
        patch.modules.iter().find(|m| m.id == 2).unwrap().position,
        Some((17.25, 45.5))
    );
    ui.app_mut().canvas_event(kudelma_canvas::CanvasEvent::Move {
        ids: vec![1],
        delta: kudelma_ui_core::Vector::new(12.0, 0.0),
    });
    assert!(
        ui.app()
            .current_patch()
            .modules
            .iter()
            .find(|m| m.id == 1)
            .unwrap()
            .position
            .is_some()
    );
    ui.app_mut().undo();
    assert_eq!(
        ui.app()
            .current_patch()
            .modules
            .iter()
            .find(|m| m.id == 1)
            .unwrap()
            .position,
        None
    );
}

/// Real cable drags onto and from a placeholder are refused without an undo step.
#[test]
fn dragging_cables_to_unknown_ports_is_refused() {
    let dir = kudelma_test::TempDir::new("unknown-drag");
    let path = dir.join("patch.ron");
    std::fs::write(
        &path,
        r#"Patch(version: 1, metadata: Metadata(name: "Missing"), modules: [
        (id: 1, kind: "future.effect@1", position: Some((480.0, 100.0))),
        (id: 2, kind: "core.phase.generator@1", position: Some((100.0, 100.0))),
        (id: 3, kind: "core.clock.transport@1", position: Some((100.0, 300.0)))
    ], cables: [(from: (2, "phase"), to: (1, "in"))],
    modulation: [(source: (1, "out"), target: (2, "tune"), depth: 0.5)])"#,
    )
    .unwrap();
    let mut ui = Ui::open(path.to_str().unwrap());
    ui.app_mut()
        .session
        .controller
        .disconnect(kudelma_core::InputRef {
            module: ModuleId(1),
            port: 0,
        })
        .unwrap();
    ui.app_mut().commit();
    ui.app_mut().session.edits.history.clear();
    ui.redraw();
    let from = ui.output(2, "phase");
    let to = ui.input(1, "in");
    ui.drag(from, to, 8);
    assert_eq!(ui.app().alerts.status(), "Cannot connect to an unknown module");
    assert_eq!(ui.app().session.controller.graph().cables().count(), 0);
    let from = ui.output(1, "out");
    let to = ui.input(2, "pitch");
    ui.drag(from, to, 8);
    assert_eq!(ui.app().alerts.status(), "Cannot connect to an unknown module");
    assert_eq!(ui.app().session.controller.graph().cables().count(), 0);
    assert!(ui.app().session.edits.history.undo_step().is_none());
}

/// panels.md, Choice names: the inspector shows Button's mode by name, and
/// a click on the list and then on "Momentary" picks it. The row's value
/// text follows.
#[test]
fn a_click_on_a_choice_name_in_the_inspector_picks_it() {
    use crate::inspector::ids::{Kind, part, row};
    let mut ui = Ui::open("subtractive.ron");
    let button = select_new(&mut ui, &ui::BUTTON);
    let mode = |ui: &Ui| {
        let node = ui.app().session.controller.graph().node(button).unwrap();
        node.params[param!(ui::BUTTON, "mode").index()]
    };
    assert!(ui.text("Toggle").is_some(), "the value is the name");
    let select = part(&row(button.0, Kind::Param, "mode"), "value");
    ui.lay_out_panels();
    let at = ui.runtime().bounds(&select).expect("the Mode list").center();
    ui.move_to(at);
    ui.press();
    ui.release();
    let _ = ui.redraw();
    let option = ui.text("Momentary").expect("the open list's second choice").center();
    ui.move_to(option);
    ui.press();
    ui.release();
    assert_eq!(mode(&ui), 1.0, "the choice is Momentary");
    let _ = ui.redraw();
    assert!(ui.text("Momentary").is_some(), "the row's value follows");
}

/// Named choices get a pick list, and a parameter with ranges a
/// Range selector. Both draw, and the rows keep their labels and values.
#[test]
fn the_inspector_draws_pick_lists_and_range_selectors() {
    let mut ui = Ui::open("subtractive.ron");
    select_new(&mut ui, &lfo::LFO);
    assert!(ui.text("Shape").is_some());
    assert!(ui.text("Sine").is_some(), "the shape's value is its name");
    let scale = select_new(&mut ui, &level::SCALE);
    assert!(ui.text("Factor").is_some());
    let _ = ui.app_mut().send(Message::Inspector(crate::inspector::Message::Range {
        module: scale.0,
        index: 0,
        range: 1,
    }));
    ui.redraw();
    let crate::inspector::Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("a module row");
    };
    assert_eq!(rows.params[0].value, "+0.100", "clamped into -0.1 to 0.1");
    assert_eq!(
        rows.params[0].field.as_ref().map(|field| field.text.as_str()),
        Some("+0.100"),
        "the field shows the value"
    );
}

/// A typed value outside the selected control range selects the smallest
/// range that holds it, and one commit is still one undo step
/// (panel-widgets.md, Typing a value).
#[test]
fn a_typed_value_above_the_control_range_selects_a_wider_one() {
    let mut ui = Ui::open("subtractive.ron");
    let scale = select_new(&mut ui, &level::SCALE);
    let _ = ui.app_mut().send(Message::Inspector(crate::inspector::Message::Range {
        module: scale.0,
        index: 0,
        range: 1,
    }));
    let module = scale.0;
    let selected = |ui: &Ui| {
        ui.app()
            .session
            .controller
            .graph()
            .node(scale)
            .unwrap()
            .spec(0)
            .unwrap()
    };
    assert_eq!(selected(&ui).max, 0.1);
    let steps = ui.app().session.edits.history.len();
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::ValueText {
            module,
            index: 0,
            text: "0.5".to_string(),
        }));
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::ValueSubmit {
            module,
            index: 0,
        }));
    assert_eq!(ui.app().session.controller.graph().node(scale).unwrap().params[0], 0.5);
    assert!(selected(&ui).max >= 0.5, "the range widened");
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
}

/// Subtractive with the filter envelope (module 5) modulating the
/// filter cutoff (module 4) at the default depth. Returns that depth.
fn modulated_cutoff() -> (Ui, f32) {
    let mut ui = Ui::open("subtractive.ron");
    let cutoff = param!(filter::SVF, "cutoff").index();
    let _ = ui
        .app_mut()
        .send(Message::Modulation(crate::modulation::Message::Assign {
            source: OutputRef {
                module: ModuleId(5),
                port: 0,
            },
            module: 4,
            index: cutoff,
        }));
    ui.redraw();
    let depth = env_depth(&ui);
    (ui, depth)
}

/// The depth of the one assignment from the filter envelope.
fn env_depth(ui: &Ui) -> f32 {
    let source = OutputRef {
        module: ModuleId(5),
        port: 0,
    };
    ui.app()
        .session
        .controller
        .graph()
        .assignments()
        .find(|(_, a)| a.source == source)
        .expect("the envelope modulates the cutoff")
        .1
        .depth
}

/// A press on the ring of a modulated knob, at its side and at its top,
/// drags depth: up raises it. A press on
/// the knob's body turns the knob and leaves the depth (#217).
#[test]
fn the_range_ring_takes_a_depth_drag_at_its_side_and_top() {
    let (mut ui, start) = modulated_cutoff();
    let cutoff_value = |ui: &Ui| {
        ui.app()
            .session
            .controller
            .graph()
            .node(ModuleId(4))
            .expect("filter")
            .params[0]
    };
    let (centre, radius) = ui.range_ring(4, "cutoff");
    // 20 pixels up is a tenth of the range, as on the knob.
    let side = Point::new(centre.x + radius, centre.y);
    ui.drag(side, Point::new(side.x, side.y - 20.0), 4);
    let after_side = env_depth(&ui);
    assert!((after_side - (start + 0.1)).abs() < 1e-4, "{start} -> {after_side}");

    let top = Point::new(centre.x, centre.y - radius);
    ui.drag(top, Point::new(top.x, top.y - 20.0), 4);
    let after_top = env_depth(&ui);
    assert!(
        (after_top - (after_side + 0.1)).abs() < 1e-4,
        "{after_side} -> {after_top}"
    );

    let before = cutoff_value(&ui);
    ui.drag(centre, Point::new(centre.x, centre.y - 20.0), 4);
    assert_ne!(cutoff_value(&ui), before, "the body press turned the knob");
    assert_eq!(env_depth(&ui), after_top, "the body press left the depth");
}

/// With Shift held, the same drag changes the depth by the knob's fine
/// ratio of a plain drag: a tenth (#217).
#[test]
fn shift_gives_fine_depth_steps() {
    let (mut ui, start) = modulated_cutoff();
    let (centre, radius) = ui.range_ring(4, "cutoff");
    let side = Point::new(centre.x + radius, centre.y);
    let up = Point::new(side.x, side.y - 20.0);

    ui.drag(side, up, 4);
    let plain = env_depth(&ui) - start;
    ui.hold(Modifiers::SHIFT);
    ui.drag(side, up, 4);
    ui.hold(Modifiers::NONE);
    let fine = env_depth(&ui) - start - plain;

    assert!((plain - 0.1).abs() < 1e-4, "{plain}");
    assert!((fine - plain * 0.1).abs() < 1e-5, "plain {plain}, fine {fine}");
}

/// A long drag stops at depth 1 going up and at -1 going down (#217).
#[test]
fn a_long_depth_drag_clamps_at_one() {
    let (mut ui, _) = modulated_cutoff();
    let (centre, radius) = ui.range_ring(4, "cutoff");
    let side = Point::new(centre.x + radius, centre.y);

    // 200 pixels is the whole range of the knob, so 600 crosses it.
    ui.drag(side, Point::new(side.x, side.y - 600.0), 30);
    assert_eq!(env_depth(&ui), 1.0);
    ui.drag(side, Point::new(side.x, side.y + 600.0), 30);
    assert_eq!(env_depth(&ui), -1.0);
}

/// One arc drag is one undo step: Ctrl or Cmd+Z brings back the depth
/// from before it (#217).
#[test]
fn one_depth_drag_is_one_undo_step() {
    let (mut ui, start) = modulated_cutoff();
    let steps = ui.app().session.edits.history.len();
    let (centre, radius) = ui.range_ring(4, "cutoff");
    let side = Point::new(centre.x + radius, centre.y);

    ui.drag(side, Point::new(side.x, side.y - 40.0), 8);
    assert!((env_depth(&ui) - (start + 0.2)).abs() < 1e-4, "{}", env_depth(&ui));
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "the drag is one step");

    ui.tap(Key::Character('z'), Modifiers::platform_shortcut());
    assert_eq!(env_depth(&ui), start);
}

/// Opening the module browser and closing it keeps the canvas's camera:
/// the runtime keeps a custom element's state by its UI ID, so a layer
/// added over the canvas never resets it (#226, ADR-0021).
#[test]
fn the_camera_survives_opening_the_browser() {
    let mut ui = Ui::open("subtractive.ron");
    let canvas = ui.canvas();
    let empty = Point::new(canvas.bounds.x + 8.0, canvas.bounds.y + 8.0);
    ui.move_to(empty);
    // A trackpad pans, and a mouse wheel zooms.
    ui.step(
        &[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Scrolled(
            kudelma_ui_core::ScrollDelta::Pixels { x: 37.0, y: -23.0 },
        ))],
    );
    ui.step(
        &[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Scrolled(
            kudelma_ui_core::ScrollDelta::Lines { x: 0.0, y: 1.0 },
        ))],
    );
    let moved = ui.canvas().camera;
    assert_ne!(moved, canvas.camera, "the scroll moved the camera");

    ui.tap(Key::Character('a'), Modifiers::NONE);
    assert!(ui.app().overlays.browser().is_some(), "A opens the browser");
    assert_eq!(ui.canvas().camera, moved, "with the browser open");
    ui.tap(Key::Escape, Modifiers::NONE);
    assert!(ui.app().overlays.browser().is_none(), "Escape closes the browser");

    assert_eq!(ui.canvas().camera, moved, "after the browser closed");
}

/// Opening keeps port labels readable. F fits all tiles in the canvas
/// beside the open inspector, including the rightmost output.
#[test]
fn examples_open_readably_and_frame_inside_the_canvas() {
    for patch in ["subtractive.ron", "modulation.ron"] {
        let mut ui = Ui::open(patch);
        let view = ui.canvas();
        // Between the zoom where port labels are 7.5 px and the default
        // zoom (visual-system.md, Default zoom).
        assert!(view.camera.zoom >= kudelma_canvas::READABLE_ZOOM - 1e-4);
        assert!(view.camera.zoom <= kudelma_canvas::DEFAULT_ZOOM + 1e-4);
        assert!(view.bounds.width < WINDOW.width, "the inspector takes space");
        ui.move_to(view.bounds.center());
        ui.tap(Key::Character('f'), Modifiers::NONE);
        let _ = ui.wake_after(kudelma_canvas::ICONS_MOVE * 2);
        let framed = ui.canvas();
        if let Some(map) = ui
            .app()
            .session
            .icons
            .map
            .clone()
            .filter(|_| ui.app().session.icons.shown)
        {
            // Too large for tiles at the edge, F shows icons view, with
            // every icon in sight (zoom-to-icons.md, F).
            for icon in &map.icons {
                let at = framed.icon_to_window(icon.square).expect("icons view's camera");
                assert!(framed.bounds.contains(at.position()), "{}", icon.title);
                let corner = kudelma_ui_core::Point::new(at.x + at.width, at.y + at.height);
                assert!(framed.bounds.contains(corner), "{}", icon.title);
            }
            continue;
        }
        let visible = framed.camera.visible(framed.bounds.size());
        for tile in ui.app().session.scene.modules() {
            let rect = tile.bounds();
            assert!(visible.x <= rect.x && visible.y <= rect.y);
            assert!(rect.x + rect.width <= visible.x + visible.width, "{}", tile.title);
            assert!(rect.y + rect.height <= visible.y + visible.height, "{}", tile.title);
        }
    }
}

/// Tab walks the tiles by visual row: Transport, under the tall MIDI Note,
/// starts the third row, which Envelope 7, Amplifier, and Audio Out end.
/// Walking back visits the same rows.
/// Past either end, the walk leaves the canvas: Tab for the right column's
/// tab list, Shift+Tab for the top run's last stop (ui-layer.md, section
/// 6, rule 1).
#[test]
fn tab_visits_subtractive_by_visual_row_in_both_directions() {
    let mut ui = Ui::open("subtractive.ron");
    let centre = ui.canvas().bounds.center();
    ui.move_to(centre);
    let key = Key::Tab;
    let expected = [1, 3, 4, 11, 10, 5, 6, 8, 9, 7];
    for &id in &expected {
        ui.tap(key, Modifiers::NONE);
        assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), [id]);
        let tile = ui.app().session.scene.module(id).unwrap();
        let has_control = tile.panel.widgets.iter().any(|w| w.is_control() && !w.hidden);
        assert_eq!(ui.app().ui_snapshot().status == "Enter for its controls", has_control);
    }
    ui.tap(key, Modifiers::NONE);
    assert_eq!(ui.runtime().focused(), Some(&crate::tabs::tab_id(ui.app().right_tab)));
    // Shift+Tab from the tab list comes back on the last tile.
    for id in expected.iter().rev() {
        ui.tap(key, Modifiers::SHIFT);
        assert_eq!(ui.app().session.selection.iter().copied().collect::<Vec<_>>(), [*id]);
    }
    ui.tap(key, Modifiers::SHIFT);
    assert_eq!(ui.runtime().focused(), ui.app().top_stops().last());
}

/// Picking AD in Envelope's open Mode list with the pointer hides Sustain
/// and Release on the tile at once (panel-widgets.md, Select list;
/// ADR-0030).
#[test]
fn a_picked_mode_hides_the_controls_it_does_not_use() {
    let mut ui = Ui::open("sine.ron");
    let env = select_new(&mut ui, &env::ENVELOPE);
    let at = ui.control(env.0, "mode");
    ui.move_to(at);
    ui.press();
    ui.release();
    let list = crate::a11y::tree::list_id(&crate::a11y::tree::tile_id(env.0).with("param").with("mode"));
    let tree = ui.a11y_tree();
    let scale = f64::from(ui.runtime().window().scale);
    let row = tree.node_by_id(&list).node("AD").bounds().expect("the option's place");
    ui.move_to(Point::new(
        ((row.x0 + row.x1) / 2.0 / scale) as f32,
        ((row.y0 + row.y1) / 2.0 / scale) as f32,
    ));
    ui.press();
    ui.release();
    let node = ui.app().session.controller.graph().node(env).unwrap();
    let mode = node.params[param!(env::ENVELOPE, "mode").index()];
    assert_eq!(mode, 1.0, "AD picked");
    let hidden: Vec<_> = ui
        .app()
        .session
        .scene
        .module(env.0)
        .unwrap()
        .panel
        .widgets
        .iter()
        .filter(|w| w.hidden)
        .map(|w| w.hover_title().to_owned())
        .collect();
    assert_eq!(hidden, ["Sustain", "Release"]);
}

/// An open select list, through the real view: a click opens it, Down and
/// Enter pick the next choice once, and Escape closes it with no edit. The
/// keys never reach the canvas or the tile behind it (panel-widgets.md,
/// Select list).
#[test]
fn a_select_list_takes_its_keys_through_the_real_view() {
    let mut ui = Ui::open("sine.ron");
    let lfo = select_new(&mut ui, &lfo::LFO);
    let shape = |ui: &Ui| {
        let node = ui.app().session.controller.graph().node(lfo).unwrap();
        node.params[param!(lfo::LFO, "shape").index()]
    };
    let before = shape(&ui);
    let position = ui.app().session.scene.module(lfo.0).unwrap().position;
    let at = ui.control(lfo.0, "shape");
    let none = Modifiers::NONE;

    ui.move_to(at);
    ui.press();
    ui.release();
    ui.tap(Key::Escape, none);
    assert_eq!(shape(&ui), before, "Escape edits nothing");

    ui.press();
    ui.release();
    ui.tap(Key::Down, none);
    assert_eq!(shape(&ui), before, "Down moves only the highlight");
    ui.tap(Key::Enter, none);
    assert_eq!(shape(&ui), before + 1.0, "Enter commits one choice");
    assert_eq!(ui.app().session.scene.module(lfo.0).unwrap().position, position);
}

/// A fader on a float parameter keeps every value in its range: a drag to
/// mid-range does not snap through a whole number, and a parameter bound
/// only to a fader takes a modulation assignment, in the inspector and the
/// matrix (panel-widgets.md, Fader).
#[test]
fn a_fader_sets_a_float_value_and_takes_an_assignment() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let param = |ui: &Ui, key: ParamKey| {
        let node = ui.app().session.controller.graph().node(id).unwrap();
        node.params[key.index()]
    };
    let at = ui.control(id.0, "wide");
    let zoom = ui.canvas().camera.zoom;
    let before = param(&ui, param!(test_modules::PANEL, "wide"));
    let to = Point::new(at.x + 20.0, at.y);
    ui.drag(at, to, 4);
    let moved = param(&ui, param!(test_modules::PANEL, "wide")) - before;
    let throw = (kudelma_canvas::GRID * 6.0 - 8.0) * zoom;
    assert!(
        (moved - 20.0 / throw.max(200.0)).abs() < 1e-3,
        "{moved}: a small drag makes a small change, with no snap"
    );

    let target = ui
        .app()
        .control_target(
            id.0,
            crate::surface::WidgetIndex(widget_of(&ui, id, "tall")),
            kudelma_canvas::ControlPart::Main,
        )
        .unwrap();
    let (kind, spec) = (target.kind, target.spec);
    assert_eq!(
        kind,
        kudelma_core::WidgetKind::Fader {
            vertical: true,
            meters: None
        }
    );
    let position = crate::scene::control_position(kind, &spec, 1_000.0);
    assert!(position > 0.0 && position < 1.0, "through the logarithmic mapping");
    let value = crate::scene::control_value(kind, &spec, position, &[]);
    assert!((value - 1_000.0).abs() < 0.5, "{value}");
    assert!(kind.takes_modulation());
    assert!(kind.has_range());
    assert!(kind.is_one_number());
}

/// A parameter whose only widget is a select list takes a modulation
/// assignment everywhere: its inspector row accepts a drop, the matrix
/// offers it, a cable dragged onto the box on the canvas assigns it, and
/// the box shows a dot, or a hollow ring when the assignment is off
/// (panel-widgets.md, rule 3; #567).
#[test]
fn a_select_only_parameter_is_a_modulation_target() {
    use crate::snapshot::Mark;
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let node = ui.app().session.controller.graph().node(id).unwrap();
    let long = param!(test_modules::PANEL, "long").index();
    assert!(
        node.descriptor
            .panel
            .widgets
            .iter()
            .filter(|w| w.binds("long"))
            .all(|w| matches!(w.kind, kudelma_core::WidgetKind::Select)),
        "the test needs a parameter shown only as a select list"
    );

    let crate::inspector::Inspector::Module(rows) = ui.app().inspector_model() else {
        panic!("the inspector shows the selected module");
    };
    assert!(rows.params[long].accepts_drop, "its row accepts a drop");
    assert!(
        crate::matrix::targets(
            ui.app().session.controller.graph(),
            &ui.app().session.hierarchy,
            &ui.app().session.level
        )
        .iter()
        .any(|t| t.module == id && t.param == long),
        "the matrix offers it as a target"
    );

    let widget = widget_of(&ui, id, "long");
    let mark = |ui: &Ui| {
        let snapshot = ui.app().ui_snapshot();
        let tile = snapshot.tiles.iter().find(|t| t.id == id.0).expect("the tile");
        assert_eq!(tile.widgets[widget].kind, "select");
        tile.widgets[widget].modulation
    };
    assert_eq!(mark(&ui), Mark::None);

    let from = ui.output(id.0, "uni");
    let to = ui.control(id.0, "long");
    ui.drag(from, to, 12);
    let assignments: Vec<_> = ui
        .app()
        .session
        .controller
        .graph()
        .assignments()
        .filter(|(_, a)| a.target == id && a.param == long)
        .map(|(assignment, _)| assignment)
        .collect();
    assert_eq!(assignments.len(), 1, "the drop on the box made an assignment");
    ui.redraw();
    assert_eq!(mark(&ui), Mark::Dot);

    let _ = ui
        .app_mut()
        .send(Message::Modulation(crate::modulation::Message::Enabled {
            id: assignments[0],
            enabled: false,
        }));
    ui.redraw();
    assert_eq!(mark(&ui), Mark::Ring, "a hollow ring while the assignment is off");
}

/// The square of the XY pad on a new `test.panel`, in world units.
fn pad_area(ui: &mut Ui, id: ModuleId) -> Rect {
    kudelma_canvas::xy_area(ui.control_bounds(id.0, "pad_x"), crate::canvas::canvas_style())
}

/// A parameter's position on its control.
fn position_of(ui: &Ui, module: ModuleId, key: ParamKey) -> f32 {
    let node = ui.app().session.controller.graph().node(module).unwrap();
    assert!(key.is_of(node.descriptor), "{key} is not on {}", node.descriptor.id);
    let spec = node.spec(key.index()).unwrap();
    spec.normalize(param_value(ui, module, key))
}

/// A press on an XY pad moves nothing, and a drag moves the point by the
/// pointer's movement, on both axes at once, as one undo step. Shift is
/// 10 times finer (panel-widgets.md, XY pad, and rule 2).
#[test]
fn an_xy_pad_drags_relatively_on_both_axes() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let before = (
        position_of(&ui, id, param!(test_modules::PANEL, "pad_x")),
        position_of(&ui, id, param!(test_modules::PANEL, "pad_y")),
    );
    let at = ui.control(id.0, "pad_x");
    ui.move_to(at);
    ui.press();
    assert_eq!(
        position_of(&ui, id, param!(test_modules::PANEL, "pad_x")),
        before.0,
        "a plain press moves nothing"
    );
    assert_eq!(
        position_of(&ui, id, param!(test_modules::PANEL, "pad_y")),
        before.1,
        "a plain press moves nothing"
    );
    let steps = ui.app().session.edits.history.len();
    ui.move_to(Point::new(at.x + 20.0, at.y - 20.0));
    ui.release();
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
    let moved = position_of(&ui, id, param!(test_modules::PANEL, "pad_x")) - before.0;
    assert!((moved - 0.1).abs() < 1e-3, "{moved}");
    let moved = position_of(&ui, id, param!(test_modules::PANEL, "pad_y")) - before.1;
    assert!((moved - 0.1).abs() < 1e-3, "up raises y: {moved}");

    // Long enough after the last click not to be a double-click.
    ui.wait(std::time::Duration::from_millis(450));
    let coarse = position_of(&ui, id, param!(test_modules::PANEL, "pad_x"));
    ui.hold(Modifiers::SHIFT);
    ui.drag(at, Point::new(at.x + 20.0, at.y), 4);
    ui.hold(Modifiers::NONE);
    let moved = position_of(&ui, id, param!(test_modules::PANEL, "pad_x")) - coarse;
    assert!((moved - 0.01).abs() < 1e-3, "Shift is finer: {moved}");
}

/// With Alt held, a press jumps the point to the pointer. A double-click
/// resets both parameters as one undo step (panel-widgets.md, XY pad).
#[test]
fn an_xy_pad_jumps_with_alt_and_resets_both() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let area = pad_area(&mut ui, id);
    let world = Point::new(area.x + area.width * 0.25, area.y + area.height * 0.25);
    let at = ui.canvas().to_window(world);
    ui.hold(Modifiers::ALT);
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.hold(Modifiers::NONE);
    let (x, y) = (
        position_of(&ui, id, param!(test_modules::PANEL, "pad_x")),
        position_of(&ui, id, param!(test_modules::PANEL, "pad_y")),
    );
    assert!((x - 0.25).abs() < 1e-3, "x follows the pointer: {x}");
    assert!((y - 0.75).abs() < 1e-3, "y follows the pointer: {y}");

    ui.wait(std::time::Duration::from_millis(450));
    let steps = ui.app().session.edits.history.len();
    ui.move_to(at);
    ui.press();
    ui.release();
    ui.press();
    ui.release();
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "pad_x")),
        0.5,
        "reset to the default"
    );
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "pad_y")),
        1_000.0,
        "reset to the default"
    );
    assert_eq!(
        ui.app().session.edits.history.len(),
        steps + 1,
        "one undo step for both"
    );
}

/// Left and Right change `x`, and Up and Down change `y`, by 1%, or 0.1%
/// with Shift. Enter does nothing, and digits open no field: a pad takes
/// no typed value (panel-widgets.md, XY pad).
#[test]
fn an_xy_pad_takes_its_keys_by_axis() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    focus_control(&mut ui, id, "pad_x");
    let none = Modifiers::NONE;
    let start = (
        position_of(&ui, id, param!(test_modules::PANEL, "pad_x")),
        position_of(&ui, id, param!(test_modules::PANEL, "pad_y")),
    );

    ui.tap(Key::Right, none);
    assert!((position_of(&ui, id, param!(test_modules::PANEL, "pad_x")) - start.0 - 0.01).abs() < 1e-4);
    assert!(
        (position_of(&ui, id, param!(test_modules::PANEL, "pad_y")) - start.1).abs() < 1e-4,
        "y stays"
    );
    ui.tap(Key::Left, Modifiers::SHIFT);
    assert!(
        (position_of(&ui, id, param!(test_modules::PANEL, "pad_x")) - start.0 - 0.009).abs() < 1e-4,
        "Shift is finer"
    );
    ui.tap(Key::Up, none);
    assert!((position_of(&ui, id, param!(test_modules::PANEL, "pad_y")) - start.1 - 0.01).abs() < 1e-4);
    ui.tap(Key::Down, none);
    assert!((position_of(&ui, id, param!(test_modules::PANEL, "pad_y")) - start.1).abs() < 1e-4);

    let before = (
        param_value(&ui, id, param!(test_modules::PANEL, "pad_x")),
        param_value(&ui, id, param!(test_modules::PANEL, "pad_y")),
    );
    ui.tap(Key::Enter, none);
    ui.typewrite("7");
    ui.tap(Key::Enter, none);
    assert_eq!(
        (
            param_value(&ui, id, param!(test_modules::PANEL, "pad_x")),
            param_value(&ui, id, param!(test_modules::PANEL, "pad_y"))
        ),
        before
    );
}

/// In learn mode a click, Space, or Enter on a pad arms nothing, and the
/// status line says to use the inspector. The tile shows no mapping label
/// (midi-learn.md, Making a mapping).
#[test]
fn learn_mode_arms_nothing_on_an_xy_pad() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let _ = ui.app_mut().send(Message::Learn(crate::learn::Message::Toggle));
    ui.redraw();
    focus_control(&mut ui, id, "pad_x");
    assert!(ui.app().session.learn.armed().is_none(), "a click arms nothing");
    assert!(ui.app().ui_snapshot().status.contains("inspector"));
    for key in [Key::Space, Key::Enter] {
        ui.app_mut().alerts.say(String::new());
        ui.tap(key, Modifiers::NONE);
        assert!(ui.app().session.learn.armed().is_none(), "{key:?} arms nothing");
        assert!(ui.app().ui_snapshot().status.contains("inspector"), "{key:?} says why");
    }
    let widget = widget_of(&ui, id, "pad_x");
    let view = crate::learn::view(
        &ui.app().session.controller,
        &ui.app().session.hierarchy,
        &ui.app().session.level,
        ui.app().session.learn.armed(),
    );
    assert!(!view.labels.contains_key(&(id.0, widget)));
}

/// A cable dropped on a pad goes to the nearest edge, and each parameter
/// shows its own mark: a bar for one, and a ring for one whose assignment
/// is off. A press on the bar drags depth, not the value
/// (panel-widgets.md, XY pad, and rule 3).
#[test]
fn an_xy_pad_takes_a_drop_at_its_nearest_edge_and_marks_each_axis() {
    use crate::snapshot::Mark;
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let area = pad_area(&mut ui, id);
    let (x, y) = (
        param!(test_modules::PANEL, "pad_x").index(),
        param!(test_modules::PANEL, "pad_y").index(),
    );
    let target = |ui: &Ui, param: usize| {
        let graph = ui.app().session.controller.graph();
        let found = graph.assignments().find(|(_, a)| a.target == id && a.param == param);
        found.map(|(assignment, _)| assignment)
    };
    let from = ui.output(id.0, "uni");
    let bottom = ui
        .canvas()
        .to_window(Point::new(area.center_x(), area.y + area.height - 2.0));
    ui.drag(from, bottom, 12);
    assert!(target(&ui, x).is_some(), "the bottom edge is x");
    assert!(target(&ui, y).is_none());
    let from = ui.output(id.0, "bi");
    let left = ui.canvas().to_window(Point::new(area.x + 2.0, area.center_y()));
    ui.drag(from, left, 12);
    let off = target(&ui, y).expect("the left edge is y");

    let _ = ui
        .app_mut()
        .send(Message::Modulation(crate::modulation::Message::Enabled {
            id: off,
            enabled: false,
        }));
    ui.redraw();
    let widget = widget_of(&ui, id, "pad_x");
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == id.0).unwrap();
    let shown = &tile.widgets[widget];
    assert_eq!(shown.kind, "xy_pad");
    assert!(matches!(shown.modulation, Mark::Range { .. }), "x shows a bar");
    let second = shown.second.as_ref().expect("the pad reports y");
    assert_eq!(second.modulation, Mark::Ring, "y shows a ring");
    assert!(shown.text.contains(", "), "the text says both values: {}", shown.text);

    let depth = |ui: &Ui| {
        ui.app()
            .session
            .controller
            .graph()
            .assignment(target(ui, x).unwrap())
            .unwrap()
            .depth
    };
    let before = (depth(&ui), param_value(&ui, id, param!(test_modules::PANEL, "pad_x")));
    let at = ui.canvas().to_window(kudelma_canvas::xy_edge_point(
        area,
        kudelma_canvas::ControlPart::Main,
        0.5,
        &kudelma_style::DARK,
    ));
    ui.drag(at, Point::new(at.x + 20.0, at.y), 4);
    assert!(depth(&ui) > before.0, "the bar changes the depth");
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "pad_x")),
        before.1,
        "and not the value"
    );
}

/// Each edge of a pad has its parameter's own label and description
/// (panel-widgets.md, XY pad).
#[test]
fn each_axis_of_an_xy_pad_has_its_own_text() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let widget = widget_of(&ui, id, "pad_x");
    let tile = ui.app().session.scene.module(id.0).unwrap();
    let view = &tile.panel.widgets[widget];
    let parts = view.kind.parts().expect("a pad has two parts");
    assert_eq!(view.label, "Position", "the caption names the pair");
    assert_eq!(parts[0].label, "pad_x");
    assert_eq!(parts[1].label, "pad_y");
}

/// A handle of the range on a new `test.panel`, in window coordinates.
fn handle(ui: &mut Ui, id: ModuleId, name: &str) -> Point {
    let part = crate::targets::find(
        ui.app().session.controller.graph(),
        &ui.app().session.hierarchy,
        id.0,
        name,
    )
    .unwrap();
    let world = crate::targets::world_bounds(&ui.app().session.scene, &ui.app().session.values, part).unwrap();
    ui.canvas().to_window(world.center())
}

/// The point at a position on the range's track, in window coordinates.
fn on_span(ui: &mut Ui, id: ModuleId, t: f32) -> Point {
    let rect = ui.control_bounds(id.0, "span_low");
    let track = (rect.x + 4.0, rect.width - 8.0);
    let y = handle(ui, id, "span_low").y;
    let window = ui.canvas().to_window(Point::new(track.0 + track.1 * t, 0.0));
    Point::new(window.x, y)
}

/// Dragging a handle moves that parameter only, and it stops at the other
/// handle. A press on the track outside the band moves the tile, not a
/// handle (panel-widgets.md, Range).
#[test]
fn a_range_handle_drags_and_cannot_cross() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    // Below high, by a drag on the low handle.
    let (low, high) = (
        param_value(&ui, id, param!(test_modules::PANEL, "span_low")),
        param_value(&ui, id, param!(test_modules::PANEL, "span_high")),
    );
    assert_eq!((low, high), (0.0, 1.0));
    let at = handle(&mut ui, id, "span_low");
    ui.drag(at, Point::new(at.x + 20.0, at.y), 4);
    let moved = param_value(&ui, id, param!(test_modules::PANEL, "span_low"));
    assert!(moved > 0.0, "low moved up: {moved}");
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "span_high")),
        1.0,
        "high stayed"
    );

    ui.wait(std::time::Duration::from_millis(450));
    let at = handle(&mut ui, id, "span_low");
    ui.drag(at, Point::new(at.x + 1_000.0, at.y), 8);
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "span_low")),
        1.0,
        "low stops at high"
    );
    assert_eq!(param_value(&ui, id, param!(test_modules::PANEL, "span_high")), 1.0);

    // Apart again, and a press on the track outside the band.
    ui.wait(std::time::Duration::from_millis(450));
    let widget = widget_of(&ui, id, "span_low");
    let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::SetControl {
        module: id.0,
        widget,
        part: kudelma_canvas::ControlPart::Main,
        position: 0.75,
    }));
    ui.redraw();
    let before = ui.app().session.scene.module(id.0).unwrap().bounds();
    let values = (
        param_value(&ui, id, param!(test_modules::PANEL, "span_low")),
        param_value(&ui, id, param!(test_modules::PANEL, "span_high")),
    );
    let outside = on_span(&mut ui, id, 0.2);
    ui.drag(outside, Point::new(outside.x + 48.0, outside.y), 4);
    assert_ne!(
        ui.app().session.scene.module(id.0).unwrap().bounds(),
        before,
        "the tile moved"
    );
    assert_eq!(
        (
            param_value(&ui, id, param!(test_modules::PANEL, "span_low")),
            param_value(&ui, id, param!(test_modules::PANEL, "span_high"))
        ),
        values
    );
}

/// One large pointer move goes all the way: a handle does not lag behind a
/// fast pointer (panel-widgets.md, Range).
#[test]
fn a_fast_move_takes_a_range_handle_all_the_way() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let widget = widget_of(&ui, id, "tall_low");
    for (part, position) in [
        (kudelma_canvas::ControlPart::Main, 0.0),
        (kudelma_canvas::ControlPart::Second, 1.0),
    ] {
        let _ = ui.app_mut().send(Message::Canvas(CanvasEvent::SetControl {
            module: id.0,
            widget,
            part,
            position,
        }));
    }
    ui.redraw();
    let at = handle(&mut ui, id, "tall_high");
    ui.drag(at, Point::new(at.x, at.y + 180.0), 1);
    let high = param_value(&ui, id, param!(test_modules::PANEL, "tall_high"));
    assert!((high - 0.1).abs() < 0.01, "{high}");
}

/// Dragging the band moves both as one undo step, and keeps the width. A
/// double-click on a handle resets it, and on the band resets both as one
/// undo step. Two quick clicks on different handles reset nothing
/// (panel-widgets.md, Range).
#[test]
fn a_range_band_moves_both_and_a_double_click_resets() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let middle = on_span(&mut ui, id, 0.75);
    let steps = ui.app().session.edits.history.len();
    ui.drag(middle, Point::new(middle.x - 10.0, middle.y), 4);
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
    let (low, high) = (
        param_value(&ui, id, param!(test_modules::PANEL, "span_low")),
        param_value(&ui, id, param!(test_modules::PANEL, "span_high")),
    );
    assert!(low < 0.0 && high < 1.0, "both moved: {low}, {high}");
    assert!((high - low - 1.0).abs() < 1e-3, "the width stays: {}", high - low);

    ui.wait(std::time::Duration::from_millis(450));
    let (a, b) = (handle(&mut ui, id, "span_low"), handle(&mut ui, id, "span_high"));
    ui.move_to(a);
    ui.press();
    ui.release();
    ui.move_to(b);
    ui.press();
    ui.release();
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "span_low")),
        low,
        "low then high is no double-click"
    );
    assert_eq!(param_value(&ui, id, param!(test_modules::PANEL, "span_high")), high);

    ui.wait(std::time::Duration::from_millis(450));
    ui.move_to(b);
    ui.press();
    ui.release();
    ui.press();
    ui.release();
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "span_high")),
        1.0,
        "high resets"
    );
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "span_low")),
        low,
        "low stays"
    );

    ui.wait(std::time::Duration::from_millis(450));
    let middle = on_span(&mut ui, id, 0.7);
    let steps = ui.app().session.edits.history.len();
    ui.move_to(middle);
    ui.press();
    ui.release();
    ui.press();
    ui.release();
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "span_low")),
        0.0,
        "low resets"
    );
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
}

/// Selecting a control range on either parameter selects it for both, as
/// one undo step. A typed value picks the smallest range that holds both
/// (control-ranges.md, Ranges on a range widget).
#[test]
fn a_range_widgets_parameters_share_a_control_range() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let node = ui.app().session.controller.graph().node(id).unwrap();
    let low = param!(test_modules::PANEL, "span_low").index();
    let high = param!(test_modules::PANEL, "span_high").index();
    let wide = node.descriptor.params[low].options.ranges.len() - 1;
    let selected = |ui: &Ui| {
        let node = ui.app().session.controller.graph().node(id).unwrap();
        (node.range(low), node.range(high))
    };
    let (a, b) = selected(&ui);
    assert_eq!(a, b);

    let steps = ui.app().session.edits.history.len();
    ui.app_mut().set_range(id.0, high, wide);
    let (a, b) = selected(&ui);
    assert_eq!(a, b, "selecting one selects both");
    assert_eq!(ui.app().session.edits.history.len(), steps + 1, "one undo step");
    let _ = ui.app_mut().send(Message::Undo);
    assert_eq!(selected(&ui).0, selected(&ui).1, "undo keeps them together");

    let spec = ui.app().session.controller.graph().node(id).unwrap().descriptor.params[high];
    ui.app_mut().apply_typed_value(id.0, high, &spec, "5").unwrap();
    let (a, b) = selected(&ui);
    assert_eq!(a, b);
    assert!(
        a.unwrap().contains(5.0)
            && a.unwrap()
                .contains(param_value(&ui, id, param!(test_modules::PANEL, "span_low")))
    );
}

/// The keyboard goes inside a range and never traps: Enter goes in, arrows
/// pick a part and stop at the ends, Space or Enter grabs, the arrows then
/// move it, a handle stops at the other, Enter or Escape lets go and keeps
/// the change, Escape leaves, and Tab leaves from any state
/// (panel-widgets.md, rule 4, and Range).
#[test]
fn the_keyboard_goes_inside_a_range() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    focus_control(&mut ui, id, "span_high");
    let none = Modifiers::NONE;
    let (low, high) = (
        position_of(&ui, id, param!(test_modules::PANEL, "span_low")),
        position_of(&ui, id, param!(test_modules::PANEL, "span_high")),
    );

    ui.tap(Key::Right, none);
    assert_eq!(
        position_of(&ui, id, param!(test_modules::PANEL, "span_high")),
        high,
        "outside, arrows change nothing"
    );

    ui.tap(Key::Enter, none);
    ui.tap(Key::Left, none);
    ui.tap(Key::Space, none);
    ui.tap(Key::Right, none);
    assert!(
        (position_of(&ui, id, param!(test_modules::PANEL, "span_low")) - low - 0.01).abs() < 1e-4,
        "inside starts on low"
    );
    assert_eq!(
        position_of(&ui, id, param!(test_modules::PANEL, "span_high")),
        high,
        "high stays"
    );
    ui.tap(Key::Right, Modifiers::SHIFT);
    assert!(
        (position_of(&ui, id, param!(test_modules::PANEL, "span_low")) - low - 0.011).abs() < 1e-4,
        "Shift is finer"
    );
    let kept = position_of(&ui, id, param!(test_modules::PANEL, "span_low"));
    ui.tap(Key::Escape, none);
    assert_eq!(
        position_of(&ui, id, param!(test_modules::PANEL, "span_low")),
        kept,
        "Escape lets go and keeps it"
    );

    // Not grabbed, the arrows pick: the band, then high, and stop there.
    ui.tap(Key::Right, none);
    ui.tap(Key::Right, none);
    ui.tap(Key::Right, none);
    assert_eq!(
        position_of(&ui, id, param!(test_modules::PANEL, "span_low")),
        kept,
        "picking changes nothing"
    );
    ui.tap(Key::Enter, none);
    ui.tap(Key::Left, none);
    assert!(
        (position_of(&ui, id, param!(test_modules::PANEL, "span_high")) - high + 0.01).abs() < 1e-4,
        "high is grabbed"
    );
    // A long way down: it stops at low.
    for _ in 0..80 {
        ui.tap(Key::Left, none);
    }
    assert_eq!(
        position_of(&ui, id, param!(test_modules::PANEL, "span_high")),
        position_of(&ui, id, param!(test_modules::PANEL, "span_low"))
    );
    ui.tap(Key::Enter, none);

    // The band moves both.
    ui.tap(Key::Left, none);
    ui.tap(Key::Space, none);
    let before = position_of(&ui, id, param!(test_modules::PANEL, "span_low"));
    ui.tap(Key::Left, none);
    assert!((position_of(&ui, id, param!(test_modules::PANEL, "span_low")) - before + 0.01).abs() < 1e-4);
    assert!((position_of(&ui, id, param!(test_modules::PANEL, "span_high")) - before + 0.01).abs() < 1e-4);

    // Tab leaves from a grab, and arrows then belong to the next control.
    ui.tap(Key::Tab, none);
    let after = position_of(&ui, id, param!(test_modules::PANEL, "span_low"));
    ui.tap(Key::Left, none);
    assert_eq!(
        position_of(&ui, id, param!(test_modules::PANEL, "span_low")),
        after,
        "the grab ended"
    );
}

/// Nothing redraws while nothing a pad or a range shows changes: refreshing
/// the same values keeps the panel generation (panel-widgets.md, rule 7).
#[test]
fn two_value_widgets_do_not_redraw_when_nothing_changes() {
    let mut ui = Ui::open("sine.ron");
    select_new(&mut ui, &test_modules::PANEL);
    let generation = ui.app().session.values.generation();
    ui.app_mut().refresh_values();
    let session = &mut ui.app_mut().session;
    crate::scene::update_live_values(
        &mut session.values,
        &session.controller,
        &session.hierarchy,
        crate::scene::LiveScope::All,
        &mut crate::scene::LiveSource::Now,
    );
    assert_eq!(ui.app().session.values.generation(), generation);
}

/// Transport's Tempo is a number that an arrow moves by 1 BPM, or 0.1 BPM
/// with Shift. A number with no declared step keeps 1% of its range
/// (panel-widgets.md, Number).
#[test]
fn the_tempo_number_steps_by_whole_beats_per_minute() {
    let mut ui = Ui::open("sine.ron");
    let transport = ui.app().session.controller.transport_module().expect("a transport");
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::SelectModule(transport.0)));
    ui.redraw();
    focus_control(&mut ui, transport, "tempo");
    let tempo = |ui: &Ui| param_value(ui, transport, param!(transport::TRANSPORT, "tempo"));
    let start = tempo(&ui);
    let up = Key::Up;
    ui.tap(up, Modifiers::NONE);
    assert!((tempo(&ui) - start - 1.0).abs() < 1e-2, "{}", tempo(&ui));
    ui.tap(up, Modifiers::SHIFT);
    assert!((tempo(&ui) - start - 1.1).abs() < 1e-2, "{}", tempo(&ui));

    // Steps land exactly, however many there are, and walk back to the start.
    let down = Key::Down;
    ui.tap(down, Modifiers::SHIFT);
    assert_eq!(tempo(&ui), 121.0);
    for _ in 0..100 {
        ui.tap(up, Modifiers::NONE);
    }
    assert_eq!(tempo(&ui), 221.0);
    for _ in 0..101 {
        ui.tap(down, Modifiers::NONE);
    }
    assert_eq!(tempo(&ui), 120.0);

    let id = select_new(&mut ui, &test_modules::PANEL);
    focus_control(&mut ui, id, "tempo");
    let before = position_of(&ui, id, param!(test_modules::PANEL, "tempo"));
    ui.tap(up, Modifiers::NONE);
    assert!((position_of(&ui, id, param!(test_modules::PANEL, "tempo")) - before - 0.01).abs() < 1e-4);
}

/// A press ends a grab: back on the same range, the arrows change nothing
/// until the keyboard goes inside again (panel-widgets.md, rule 4).
#[test]
fn a_press_ends_the_inside_of_a_range() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    focus_control(&mut ui, id, "span_low");
    let none = Modifiers::NONE;
    ui.tap(Key::Enter, none);
    ui.tap(Key::Space, none);
    ui.wait(std::time::Duration::from_millis(450));
    focus_control(&mut ui, id, "span_low");
    let before = position_of(&ui, id, param!(test_modules::PANEL, "span_low"));
    ui.tap(Key::Right, none);
    assert_eq!(position_of(&ui, id, param!(test_modules::PANEL, "span_low")), before);
}

/// Escape lets a grab go before it hides pinned lines, and hides them
/// before it leaves the range (modulation.md, Lines). Losing focus ends
/// the inside.
#[test]
fn escape_lets_a_grab_go_before_it_hides_pinned_lines() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let index = param!(test_modules::PANEL, "level").index();
    let _ = ui
        .app_mut()
        .send(Message::Modulation(crate::modulation::Message::Assign {
            source: OutputRef { module: id, port: 0 },
            module: id.0,
            index,
        }));
    ui.redraw();
    let badge = ui.canvas().to_window(
        ui.app()
            .session
            .scene
            .badge_bounds(id.0, 0)
            .expect("the output shows a badge")
            .center(),
    );
    ui.move_to(badge);
    ui.press();
    ui.release();

    focus_control(&mut ui, id, "span_low");
    let none = Modifiers::NONE;
    ui.tap(Key::Enter, none);
    ui.tap(Key::Space, none);
    // The first Escape lets go, and the second hides the pinned lines, so
    // the keyboard is still inside: Space grabs again and the arrows move.
    ui.tap(Key::Escape, none);
    ui.tap(Key::Escape, none);
    ui.tap(Key::Space, none);
    let before = position_of(&ui, id, param!(test_modules::PANEL, "span_low"));
    ui.tap(Key::Right, none);
    assert!(
        position_of(&ui, id, param!(test_modules::PANEL, "span_low")) > before,
        "still inside"
    );

    // With no pinned lines left, the same two Escapes leave the range.
    ui.tap(Key::Escape, none);
    ui.tap(Key::Escape, none);
    let before = position_of(&ui, id, param!(test_modules::PANEL, "span_low"));
    ui.tap(Key::Right, none);
    assert_eq!(
        position_of(&ui, id, param!(test_modules::PANEL, "span_low")),
        before,
        "left the range"
    );
}

/// Learn mode arms nothing on a range. Space outside its inside does what
/// it does on a knob: it reaches Run. Its snapshot says both values, and
/// `MODULE:high` names the high handle (panel-widgets.md, Range;
/// control-channel.md, rule 10).
#[test]
fn a_range_reports_both_values_and_names_each_handle() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let widget = widget_of(&ui, id, "span_low");
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == id.0).unwrap();
    assert_eq!(tile.widgets[widget].kind, "range");
    assert_eq!(tile.widgets[widget].label, "Span");
    assert!(
        tile.widgets[widget].text.contains(" to "),
        "{}",
        tile.widgets[widget].text
    );

    let graph = ui.app().session.controller.graph();
    let hierarchy = &ui.app().session.hierarchy;
    let low = crate::targets::find(graph, hierarchy, id.0, "span_low").unwrap();
    let high = crate::targets::find(graph, hierarchy, id.0, "span_high").unwrap();
    assert_ne!(low, high);
    assert_eq!(
        crate::targets::name(graph, hierarchy, high),
        Some(format!("{}:span_high", id.0)),
        "the name finds it again"
    );
    let (a, b) = (handle(&mut ui, id, "span_low"), handle(&mut ui, id, "span_high"));
    assert!(b.x > a.x, "each name aims at its own handle");

    focus_control(&mut ui, id, "span_low");
    let running = |ui: &Ui| ui.app().ui_snapshot().tiles.len();
    let before = running(&ui);
    let messages = ui.tap(Key::Space, Modifiers::NONE);
    assert!(
        messages
            .iter()
            .all(|m| !matches!(m, Message::Canvas(CanvasEvent::ToggleRun))),
        "a focused range keeps Space away from Run"
    );
    assert_eq!(running(&ui), before);

    let _ = ui.app_mut().send(Message::Learn(crate::learn::Message::Toggle));
    ui.redraw();
    ui.tap(Key::Enter, Modifiers::NONE);
    assert!(ui.app().session.learn.armed().is_none(), "learn mode arms nothing");
    assert!(ui.app().ui_snapshot().status.contains("inspector"));
}

/// The widget index of the control bound to a parameter.
fn widget_of(ui: &Ui, module: ModuleId, param: &str) -> usize {
    let node = ui.app().session.controller.graph().node(module).unwrap();
    node.descriptor
        .panel
        .widgets
        .iter()
        .position(|w| w.binds(param))
        .unwrap()
}

/// A number shows the base value as text and steps a whole number by one
/// per drag step, even over 1000 values. While modulated, its mark is the
/// reach bar, and its text stays the base value (panel-widgets.md, Number).
#[test]
fn a_number_steps_by_one_and_shows_the_base_value() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let count = |ui: &Ui| {
        let node = ui.app().session.controller.graph().node(id).unwrap();
        node.params[param!(test_modules::PANEL, "count").index()]
    };
    assert_eq!(count(&ui), 7.0);
    let at = ui.control(id.0, "count");
    let up = Point::new(at.x, at.y - 40.0);
    ui.drag(at, up, 8);
    assert_eq!(count(&ui), 17.0, "40 pixels at 4 pixels per value");

    let widget = widget_of(&ui, id, "tempo");
    let target = ui
        .app()
        .control_target(
            id.0,
            crate::surface::WidgetIndex(widget),
            kudelma_canvas::ControlPart::Main,
        )
        .unwrap();
    let (kind, spec) = (target.kind, target.spec);
    assert_eq!(kind, kudelma_core::WidgetKind::Number { symbol: None });
    let value = ui.app().session.values.get(id.0, widget).unwrap();
    assert_eq!(value.text, crate::param::format(&spec, 120.0), "the base value");
    let reach = crate::modulation::Reach {
        depth: 0.25,
        enabled: true,
        polarity: kudelma_core::Polarity::Unipolar,
    };
    assert!(
        matches!(
            crate::modulation::mark(kind, &spec, 120.0, &[reach]),
            kudelma_canvas::ModulationMark::Range { low, high } if low < high
        ),
        "a reach bar, not a dot"
    );
}

/// The value of a parameter by name.
fn param_value(ui: &Ui, module: ModuleId, key: ParamKey) -> f32 {
    let node = ui.app().session.controller.graph().node(module).unwrap();
    assert!(key.is_of(node.descriptor), "{key} is not on {}", node.descriptor.id);
    node.params[key.index()]
}

/// Focuses a canvas control by clicking it.
fn focus_control(ui: &mut Ui, module: ModuleId, name: &str) {
    let at = ui.control(module.0, name);
    ui.move_to(at);
    ui.press();
    ui.release();
}

/// #579: the snapshot shows the canvas's typed field: which control it is
/// on, its text, and the reason bad text gives. It opens with real keys, and
/// goes when Escape closes it.
#[test]
fn the_snapshot_shows_the_typed_field() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().pointer = crate::pointer::Pointer::new(true);
    let id = select_new(&mut ui, &filter::SVF);
    focus_control(&mut ui, id, "cutoff");
    ui.redraw();
    assert_eq!(ui.app().ui_snapshot().typed_field, None, "a click opens no field");

    ui.typewrite("4");
    ui.redraw();
    let typed = ui.app().ui_snapshot().typed_field.expect("the digit opened the field");
    assert_eq!(typed.target, format!("{}:cutoff", id.0));
    assert_eq!(typed.text, "4");
    assert_eq!(typed.reason, None);

    ui.typewrite("x");
    ui.redraw();
    let typed = ui.app().ui_snapshot().typed_field.expect("the field is still open");
    assert_eq!(typed.text, "4x");
    assert!(typed.reason.is_some(), "bad text gives its reason");

    ui.tap(Key::Escape, Modifiers::NONE);
    ui.redraw();
    assert_eq!(ui.app().ui_snapshot().typed_field, None, "Escape closed it");
}

/// Without the control channel's pointer state, the field is not reported,
/// as with `pointer` (control-channel.md).
#[test]
fn the_typed_field_is_null_without_the_control_channel() {
    let mut ui = Ui::open("subtractive.ron");
    let id = select_new(&mut ui, &filter::SVF);
    focus_control(&mut ui, id, "cutoff");
    ui.typewrite("4");
    ui.redraw();
    assert_eq!(ui.app().ui_snapshot().typed_field, None);
}

/// Typing 128 on a focused Tempo knob sets exactly 128 BPM, as one undo
/// step. A drag or an arrow key rarely lands on it (panel-widgets.md,
/// Typing a value).
#[test]
fn typing_on_a_focused_knob_sets_the_exact_value() {
    let mut ui = Ui::open("sine.ron");
    let transport = ui.app().session.controller.transport_module().expect("a transport");
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::SelectModule(transport.0)));
    ui.redraw();
    focus_control(&mut ui, transport, "tempo");
    let steps = ui.app().session.edits.history.len();
    ui.typewrite("128");
    ui.tap(Key::Enter, Modifiers::NONE);
    assert_eq!(
        param_value(&ui, transport, param!(transport::TRANSPORT, "tempo")),
        128.0
    );
    assert_eq!(
        ui.app().session.edits.history.len(),
        steps + 1,
        "one commit is one undo step"
    );
}

/// "2k" commits 2000, and "abc" leaves the value and blocks Enter. Then
/// Backspace corrects it, and the module is still there: Backspace in the
/// field never reaches the canvas.
#[test]
fn typed_text_commits_units_and_bad_text_is_corrected_in_place() {
    let none = Modifiers::NONE;
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    focus_control(&mut ui, id, "cutoff");
    ui.typewrite("2k");
    ui.tap(Key::Enter, none);
    assert_eq!(param_value(&ui, id, param!(test_modules::PANEL, "cutoff")), 2000.0);

    focus_control(&mut ui, id, "tempo");
    ui.typewrite("1");
    ui.typewrite("abc");
    let before = param_value(&ui, id, param!(test_modules::PANEL, "tempo"));
    ui.tap(Key::Enter, none);
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "tempo")),
        before,
        "bad text commits nothing"
    );
    for _ in 0..3 {
        ui.tap(Key::Backspace, none);
    }
    ui.typewrite("50");
    ui.tap(Key::Enter, none);
    assert_eq!(param_value(&ui, id, param!(test_modules::PANEL, "tempo")), 150.0);
    assert!(
        ui.app().session.controller.graph().node(id).is_some(),
        "the module stays"
    );
}

/// A time takes milliseconds, as its knob shows them: "400 ms" and
/// "400ms" commit 0.4 s, and "0,5 ms" is 0.0005 s, clamped to the Delay's
/// shortest time (panel-widgets.md, Typing a value; module-faces.md, The
/// taps face).
#[test]
fn a_time_takes_typed_milliseconds() {
    let none = Modifiers::NONE;
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &fx::delay::DELAY);
    for (text, value) in [("400 ms", 0.4), ("400ms", 0.4), ("0,5 ms", 0.001)] {
        focus_control(&mut ui, id, "time");
        ui.typewrite(text);
        ui.tap(Key::Enter, none);
        let time = param_value(&ui, id, param!(fx::delay::DELAY, "time"));
        assert!((time - value).abs() < 1e-6, "{text} gave {time}");
    }
}

/// Enter then Enter on a value the text rounds keeps the exact value, with
/// no undo step (panel-widgets.md, Typing a value, Unchanged text).
#[test]
fn enter_then_enter_keeps_a_value_the_text_rounds() {
    let none = Modifiers::NONE;
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let index = param!(test_modules::PANEL, "tempo").index();
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::ParamValue {
            module: id.0,
            index,
            value: 127.96,
        }));
    let _ = ui.app_mut().send(Message::SliderReleased);
    ui.redraw();
    focus_control(&mut ui, id, "tempo");
    let steps = ui.app().session.edits.history.len();
    ui.tap(Key::Enter, none);
    ui.tap(Key::Enter, none);
    assert_eq!(param_value(&ui, id, param!(test_modules::PANEL, "tempo")), 127.96);
    assert_eq!(ui.app().session.edits.history.len(), steps, "no undo step");
}

/// The inspector's field: typing is a draft, Enter commits it as one undo
/// step, and bad text shows its reason and commits nothing. Escape drops a
/// draft, and in MIDI learn mode the row has no field.
#[test]
fn the_inspector_takes_typed_values() {
    let mut ui = Ui::open("sine.ron");
    let id = select_new(&mut ui, &test_modules::PANEL);
    let index = param!(test_modules::PANEL, "cutoff").index();
    let module = id.0;
    let text = |text: &str| {
        Message::Inspector(crate::inspector::Message::ValueText {
            module,
            index,
            text: text.to_string(),
        })
    };
    let field = |ui: &Ui| {
        let crate::inspector::Inspector::Module(rows) = ui.app().inspector_model() else {
            panic!("a module row");
        };
        rows.params.into_iter().find(|p| p.index == index).unwrap().field
    };
    assert_eq!(field(&ui).unwrap().error, None);

    let steps = ui.app().session.edits.history.len();
    let _ = ui.app_mut().send(text("440 hz"));
    assert_eq!(field(&ui).unwrap().text, "440 hz");
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::ValueSubmit {
            module,
            index,
        }));
    assert_eq!(param_value(&ui, id, param!(test_modules::PANEL, "cutoff")), 440.0);
    assert_eq!(ui.app().session.edits.history.len(), steps + 1);
    assert!(ui.app().session.value_draft.is_none());

    let _ = ui.app_mut().send(text("abc"));
    assert_eq!(field(&ui).unwrap().error.as_deref(), Some("Type a number"));
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::ValueSubmit {
            module,
            index,
        }));
    assert_eq!(
        param_value(&ui, id, param!(test_modules::PANEL, "cutoff")),
        440.0,
        "bad text commits nothing"
    );
    assert!(ui.app().session.value_draft.is_some(), "and stays to be corrected");

    // Escape in its field drops it: the inspector takes Escape first and
    // leaves, dropping the draft before the focus goes, which would commit
    // it. A draft lives only while its field has focus.
    let part = ui.app().value_field_part(module, index).expect("the cutoff field");
    ui.focus(&part);
    let messages = ui.tap(Key::Escape, Modifiers::NONE);
    assert!(
        messages
            .iter()
            .any(|m| matches!(m, Message::PatchInfo(crate::patch_info::Message::Leave)))
    );
    assert!(ui.app().session.value_draft.is_none());

    // A press with no field focused drops a draft too.
    let _ = ui.app_mut().send(text("5"));
    ui.step::<crate::ui_test::Input>(&[]);
    let at = ui.control(module, "level");
    ui.move_to(at);
    ui.press();
    ui.release();
    assert!(ui.app().session.value_draft.is_none(), "focus moved away");

    // In learn mode the row is plain text, so a click arms it.
    let _ = ui.app_mut().send(Message::Learn(crate::learn::Message::Toggle));
    assert!(field(&ui).is_none());
}

/// Selects a `test.panel` module, and clicks its cutoff value field with a
/// real press. Returns the module and the parameter index.
fn focus_cutoff_field(ui: &mut Ui) -> (ModuleId, usize) {
    let id = select_new(ui, &test_modules::PANEL);
    let index = param!(test_modules::PANEL, "cutoff").index();
    ui.open_value_field(id.0, index);
    assert!(ui.app().focus.is_some(), "the app knows the field has focus");
    (id, index)
}

/// The module's position, to see that a key did not move it.
fn tile_position(ui: &Ui, id: ModuleId) -> (f32, f32) {
    ui.app().session.positions[&id.0]
}

/// Enter in an inspector field commits only that parameter. It never
/// focuses a control on the tile, so the next number edits nothing else.
#[test]
fn enter_in_an_inspector_field_leaves_the_canvas_alone() {
    let mut ui = Ui::open("sine.ron");
    let (id, index) = focus_cutoff_field(&mut ui);
    let params = |ui: &Ui| ui.app().session.controller.graph().node(id).unwrap().params.clone();
    let steps = ui.app().session.edits.history.len();

    let enter = Key::Enter;
    ui.typewrite("440");
    ui.tap(enter, Modifiers::NONE);
    assert_eq!(param_value(&ui, id, param!(test_modules::PANEL, "cutoff")), 440.0);
    let others = params(&ui);

    // The commit selected the new text, so this number replaces it.
    ui.typewrite("880");
    ui.tap(enter, Modifiers::NONE);
    assert_eq!(param_value(&ui, id, param!(test_modules::PANEL, "cutoff")), 880.0);
    let now = params(&ui);
    for (i, (before, after)) in others.iter().zip(&now).enumerate() {
        if i != index {
            assert_eq!(before, after, "parameter {i} did not change");
        }
    }
    assert_eq!(
        ui.app().session.edits.history.len(),
        steps + 2,
        "one undo step per commit"
    );
}

/// Keys that edit a text field never act on the canvas behind it: not an
/// arrow, Space, Backspace, or a letter with the pointer over the canvas.
#[test]
fn keys_in_an_inspector_field_do_not_reach_the_canvas() {
    let mut ui = Ui::open("sine.ron");
    let (id, _) = focus_cutoff_field(&mut ui);
    let place = tile_position(&ui, id);
    let running = ui.app().session.controller.transport().running;
    let steps = ui.app().session.edits.history.len();

    let none = Modifiers::NONE;
    ui.tap(Key::Left, none);
    ui.tap(Key::Right, none);
    assert_eq!(tile_position(&ui, id), place, "an arrow moves the caret, not the tile");
    ui.tap(Key::Space, none);
    assert_eq!(
        ui.app().session.controller.transport().running,
        running,
        "Space is not Run"
    );

    // Over the canvas, with the module selected, Backspace would delete it
    // and `a` would open the browser. The field has the keys all the same.
    let tile = ui.control(id.0, "level");
    ui.set_cursor(Some(tile));
    ui.tap(Key::Backspace, none);
    assert!(
        ui.app().session.controller.graph().node(id).is_some(),
        "Backspace edits the text"
    );
    ui.typewrite("a");
    assert!(ui.app().overlays.browser().is_none());
    assert_eq!(ui.app().session.edits.history.len(), steps);

    // Escape ends the field's focus and keeps the selection. The next one
    // reaches the canvas again.
    ui.tap(Key::Escape, none);
    assert!(
        ui.app().session.selection.contains(&id.0),
        "Escape in a field keeps the selection"
    );
    assert!(ui.app().part_focus().is_none(), "the field gave up focus");
    ui.tap(Key::Escape, none);
    assert!(ui.app().session.selection.is_empty());
}

/// Tab from a value field commits its draft, as Enter does, and moves on
/// to the next stop in the column, the row's Expose button, not the canvas; Shift+Tab
/// commits and moves back. Text that is not a value keeps the last good one,
/// and the status line says why (Brylie's decision, 2026-11-25;
/// panel-widgets.md, Keys in a text field).
#[test]
fn tab_from_a_value_field_commits_and_moves_on() {
    let tab = Key::Tab;
    let mut ui = Ui::open("sine.ron");
    let (id, index) = focus_cutoff_field(&mut ui);
    let row = crate::inspector::ids::row(id.0, crate::inspector::ids::Kind::Param, "cutoff");
    ui.typewrite("440");
    let messages = ui.tap(tab, Modifiers::NONE);
    assert!(
        !messages.iter().any(|m| matches!(m, Message::Canvas(_))),
        "the canvas did not take Tab: {messages:?}"
    );
    assert!(
        (param_value(&ui, id, param!(test_modules::PANEL, "cutoff")) - 440.0).abs() < 0.5,
        "committed: {} {messages:?} draft {:?}",
        param_value(&ui, id, param!(test_modules::PANEL, "cutoff")),
        ui.app().session.value_draft.as_ref().map(|d| d.draft.text.clone())
    );
    assert!(ui.app().session.value_draft.is_none());
    assert_eq!(
        ui.runtime().focused(),
        Some(&crate::inspector::ids::expose(&row, false)),
        "on to the row's Expose button"
    );

    // Back the other way, from the field again.
    ui.open_value_field(id.0, index);
    ui.typewrite("500");
    ui.tap(tab, Modifiers::SHIFT);
    assert!(
        (param_value(&ui, id, param!(test_modules::PANEL, "cutoff")) - 500.0).abs() < 0.5,
        "Shift+Tab commits too"
    );
    assert_ne!(ui.app().focus, ui.app().value_field_part(id.0, index), "and moves back");

    // Text that is not a value: the last good one stays.
    ui.open_value_field(id.0, index);
    ui.typewrite("abc");
    ui.tap(tab, Modifiers::NONE);
    assert!(
        (param_value(&ui, id, param!(test_modules::PANEL, "cutoff")) - 500.0).abs() < 0.5,
        "unchanged"
    );
    assert!(ui.app().session.value_draft.is_none(), "the draft went");
    assert!(
        ui.app().alerts.status().contains("not changed"),
        "{}",
        ui.app().alerts.status()
    );
}

/// A draft ends when focus moves to another value field, and a new patch
/// starts with no draft and no field holding the keys.
#[test]
fn a_draft_ends_when_focus_moves_or_the_patch_changes() {
    let mut ui = Ui::open("sine.ron");
    let (id, _) = focus_cutoff_field(&mut ui);
    ui.typewrite("abc");
    assert_eq!(
        ui.app().session.value_draft.as_ref().unwrap().draft.text,
        "abc",
        "bad text keeps its focus"
    );
    assert!(ui.app().focus.is_some());

    let other = param!(test_modules::PANEL, "level").index();
    ui.open_value_field(id.0, other);
    // The other box opens holding its own value, all selected.
    let draft = ui.app().session.value_draft.as_ref().expect("the other row's draft");
    assert_eq!(
        (
            draft.value().map(|(_, index)| index),
            draft.draft.text.as_str() != "abc"
        ),
        (Some(other), true),
        "the bad text went with the focus"
    );
    assert!(ui.app().focus.is_some(), "the other field has focus now");

    ui.typewrite("5");
    assert!(ui.app().session.value_draft.is_some());
    assert!(ui.app_mut().replace(crate::Source::Empty));
    ui.step::<crate::ui_test::Input>(&[]);
    assert!(ui.app().session.value_draft.is_none());
    assert!(!ui.app().focus.is_some());
}

/// A readout shows its value as text in the snapshot, at its own place,
/// and a press on it selects the module and moves nothing. The meter on a
/// value around zero starts from zero (panel-widgets.md, Readout, Meter on a
/// display value).
#[test]
fn a_readout_shows_text_and_a_press_selects_its_module() {
    let mut ui = Ui::open("sine.ron");
    let id = ui
        .app_mut()
        .session
        .controller
        .add_module(&test_modules::READOUT)
        .unwrap();
    ui.app_mut().refresh();
    ui.step::<crate::ui_test::Input>(&[]);
    ui.app_mut().run_engine(4800);
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|tile| tile.id == id.0).expect("the tile");
    let shown = |label: &str| {
        let widget = tile.widgets.iter().find(|w| w.label == label).unwrap();
        (widget.kind, widget.text.clone())
    };
    assert_eq!(shown("Count"), ("readout", "7".to_string()));
    assert_eq!(shown("Pitch"), ("readout", "B4 \u{2212}20¢".to_string()));
    assert_eq!(shown("Input"), ("readout", "Second".to_string()));
    assert_eq!(shown("Cents").1, "12.5 cents");
    let view = ui.app().session.scene.module(id.0).unwrap();
    assert!(
        view.panel
            .widgets
            .iter()
            .any(|w| matches!(w.kind, kudelma_canvas::WidgetViewKind::Meter { zero, .. } if zero == 0.5)),
        "the meter's bar starts from zero, in the middle"
    );

    let rect = view.widget_bounds(0).unwrap();
    let at = ui.canvas().to_window(rect.center());
    ui.move_to(at);
    ui.press();
    ui.release();
    assert_eq!(ui.app().session.selection, [id.0].into());
    let node = ui.app().session.controller.graph().node(id).unwrap();
    assert_eq!(node.params[0], 7.0, "a press edits nothing");
}

/// A structural number edit changes width in one undo step, including the hover text.
#[test]
fn a_voice_count_edit_recompiles_and_undo_redo_follow() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = Ui::open("sine.ron");
    let source = select_new(&mut ui, &test_modules::VOICES);
    let control = ui.control(source.0, "voices");
    ui.move_to(control);
    ui.press();
    ui.release();
    ui.tap(Key::Up, Modifiers::NONE);
    let width = |ui: &Ui| {
        let c = &ui.app().session.controller;
        c.last_report()
            .width(c.output(source, output!(test_modules::VOICES, "out")).unwrap())
            .voices
    };
    assert_eq!(width(&ui), 2);
    assert!(
        ui.app().session.scene.module(source.0).unwrap().outputs[0]
            .hover
            .description
            .contains("2 voices")
    );
    ui.send(Message::Undo);
    assert_eq!(width(&ui), 1);
    ui.send(Message::Redo);
    assert_eq!(width(&ui), 2);
    ui.send(Message::Learn(crate::learn::Message::Toggle));
    let index = test_modules_voice_index();
    ui.send(Message::Learn(crate::learn::Message::Arm((source.0, index))));
    assert!(!ui.app().session.learn.is_armed((source.0, index)));
    assert!(
        !crate::matrix::targets(
            ui.app().session.controller.graph(),
            &ui.app().session.hierarchy,
            &ui.app().session.level
        )
        .iter()
        .any(|target| target.module == source && target.param == index)
    );
    assert!(!ui.app().session.scene.is_live_control(source.0, 0));
}

/// Descriptor lookup keeps the test independent of parameter ordering.
fn test_modules_voice_index() -> usize {
    param_index!(test_modules::VOICES, "voices")
}

/// Button-only rows retain existing assignments and removal without offering new modulation.
#[test]
fn a_button_only_row_keeps_existing_modulation_removable() {
    use crate::inspector::ids;
    let mut ui = Ui::open("subtractive.ron");
    let button = select_new(&mut ui, &ui::BUTTON);
    let assignment = ui
        .app_mut()
        .session
        .controller
        .assign(
            ModuleId(7),
            output!(env::ENVELOPE, "out"),
            button,
            param!(ui::BUTTON, "on"),
            0.25,
        )
        .unwrap();
    ui.app_mut().commit();
    inspector_row(&mut ui, button.0, "On");
    let row = ids::row(button.0, ids::Kind::Param, "on");
    let remove = ids::part(&ids::assignment(&row, assignment.0), "remove");
    let add = ids::part(&row, "modulation/add");
    // The module's rows are the runtime's (plan 3.2, row 4d.2).
    ui.lay_out_panels();
    let at = ui
        .runtime()
        .bounds(&remove)
        .expect("existing assignment's remove action stays visible");
    assert!(ui.runtime().bounds(&add).is_none(), "the row offers no add action");
    let accessible = crate::inspector::access::items(&ui.app().inspector_model());
    assert!(crate::panel_actions::find(&accessible, &remove).is_some());
    assert!(crate::panel_actions::find(&accessible, &add).is_none());
    ui.move_to(at.center());
    ui.press();
    ui.release();
    assert!(ui.app().session.controller.graph().assignment(assignment).is_none());
}

/// Cmd+Z straight after a click into a text field, with nothing between,
/// undoes the field's typing and never the patch: the click's focus is
/// known by the time the key arrives (undo.md, Gestures). Written before the
/// focus round trip went (plan step 2.1, item 2, part b), and kept after.
#[test]
fn undo_right_after_a_click_into_a_field_leaves_the_patch() {
    let mut ui = Ui::open("sine.ron");
    let mut added = None;
    ui.app_mut().edit(|app| {
        added = Some(
            app.session
                .controller
                .add_module(&test_modules::PANEL)
                .expect("a built-in module"),
        );
        app.commit();
    });
    let id = added.expect("added");
    let _ = ui
        .app_mut()
        .send(Message::Inspector(crate::inspector::Message::SelectModule(id.0)));
    ui.redraw();
    let index = param!(test_modules::PANEL, "cutoff").index();
    let steps = ui.app().session.edits.history.len();
    assert!(steps > 0, "the patch has a step to undo");

    ui.open_value_field(id.0, index);
    ui.tap(Key::Character('z'), Modifiers::platform_shortcut());

    assert!(
        ui.app().session.controller.graph().node(id).is_some(),
        "the module stays"
    );
    assert_eq!(ui.app().session.edits.history.len(), steps, "no step was undone");
    assert!(ui.text_field_focused(), "the field still has focus");
}

/// A message a watcher thread sends through the runtime's waker reaches the
/// app: the harness hears the wake-up, as the bridge's subscription does,
/// and runs the turn that takes it.
#[test]
fn a_message_from_another_thread_reaches_the_app() {
    let mut ui = Ui::open("subtractive.ron");
    assert!(ui.app().overlays.help.is_none());
    let waker = ui.waker();
    std::thread::spawn(move || waker.send(Message::ShowHelp))
        .join()
        .unwrap();
    let log = ui.redraw();
    assert!(
        log.iter().any(|message| matches!(message, Message::ShowHelp)),
        "{log:?}"
    );
    assert!(ui.app().overlays.help.is_some(), "the turn took it");
}

/// The clipboard effects use the driver's clipboard, the one a test sets
/// and reads: a paste on the canvas reads the text the test put there.
/// With no field focused, the canvas takes Cmd+V.
#[test]
fn a_paste_reads_the_clipboard_the_test_set() {
    let mut ui = Ui::open("subtractive.ron");
    ui.set_clipboard(Some("drums".to_string()));
    let canvas = ui.canvas();
    ui.move_to(Point::new(canvas.bounds.x + 8.0, canvas.bounds.y + 8.0));
    let log = ui.tap(Key::Character('v'), Modifiers::platform_shortcut());
    assert!(
        log.iter()
            .any(|message| matches!(message, Message::Pasted { text: kudelma_ui::ClipboardText::Text(text), .. } if text == "drums")),
        "{log:?}"
    );
}

/// A capture in the harness draws the view offscreen: on wgpu an image of
/// the window's size at scale 1; with no GPU adapter, the answer that there
/// is no GPU (ui-layer.md, effects table).
/// With `KUDELMA_REQUIRE_GPU=1`, as on CI's macOS, Windows, and coverage jobs
/// (Mesa's software Vulkan), the image is required.
#[test]
fn a_capture_draws_the_view_offscreen() {
    use std::sync::{Arc, Mutex};
    let mut ui = Ui::open("subtractive.ron");
    if std::env::var("KUDELMA_REQUIRE_GPU").is_ok_and(|value| value == "1") {
        assert!(
            ui.draws_the_canvas(),
            "KUDELMA_REQUIRE_GPU=1, but no GPU adapter was found"
        );
    }
    let seen = Arc::new(Mutex::new(None));
    let got = seen.clone();
    // Asked as `update` would ask it, and returned by the next one.
    ui.app_mut().effect(kudelma_ui::Effects::capture(move |image| {
        *got.lock().unwrap() = Some(image.map(|image| (image.width(), image.height(), image.scale())));
        Message::Tick
    }));
    let _ = ui.deliver(Message::Tick);
    let answer = seen.lock().unwrap().take().expect("the capture was answered");
    if ui.draws_the_canvas() {
        assert_eq!(answer, Ok((WINDOW.width as u32, WINDOW.height as u32, 1.0)));
    } else {
        assert_eq!(answer, Err(kudelma_ui::effect::NoGpu));
    }
}

/// A posted message is a next-turn effect, which the runtime queues itself
/// and no waker announces: the bridge sees that messages wait and runs the
/// next turn, where it applies.
#[test]
fn a_posted_message_runs_on_the_next_turn() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().post(Message::ShowHelp);
    let log = ui.deliver(Message::Tick);
    let at = |wanted: fn(&Message) -> bool| log.iter().position(wanted);
    let tick = at(|message| matches!(message, Message::Tick));
    let help = at(|message| matches!(message, Message::ShowHelp));
    assert!(
        matches!((tick, help), (Some(tick), Some(help)) if tick < help),
        "{log:?}"
    );
    assert!(ui.app().overlays.help.is_some());
}

/// True when `KUDELMA_REQUIRE_GPU=1`: a missing GPU adapter is then an error.
fn gpu_required() -> bool {
    std::env::var("KUDELMA_REQUIRE_GPU").is_ok_and(|value| value == "1")
}

/// A capture draws the toolbar's buttons in their role's looks
/// (visual-system.md, Role tokens): an enabled button in its normal fill,
/// and a turned-off one, Undo with nothing to undo, in its off fill (#460,
/// #776: a button once drew as disabled in a capture).
#[test]
fn a_capture_draws_enabled_buttons_as_enabled() {
    use std::sync::{Arc, Mutex};
    let mut ui = Ui::open("subtractive.ron");
    if !ui.draws_the_canvas() {
        assert!(!gpu_required(), "KUDELMA_REQUIRE_GPU=1, but no GPU adapter was found");
        return;
    }
    ui.lay_out_panels();
    let open = ui
        .runtime()
        .bounds(&"toolbar/file".parse().unwrap())
        .expect("the toolbar shows File");
    let undo = ui
        .runtime()
        .bounds(&"toolbar/undo".parse().unwrap())
        .expect("the toolbar shows Undo");
    let seen = Arc::new(Mutex::new(None));
    let got = seen.clone();
    ui.app_mut().effect(kudelma_ui::Effects::capture(move |image| {
        *got.lock().unwrap() = Some(image);
        Message::Tick
    }));
    let _ = ui.deliver(Message::Tick);
    let image = seen
        .lock()
        .unwrap()
        .take()
        .expect("the capture was answered")
        .expect("a GPU draws it");

    // A pixel inside each button's padding, left of its label.
    let pixel = |rect: kudelma_ui_core::Rect| {
        let (x, y) = ((rect.x + 3.0) as u32, (rect.y + rect.height / 2.0) as u32);
        let at = ((y * image.width() + x) * 4) as usize;
        [image.rgba()[at], image.rgba()[at + 1], image.rgba()[at + 2]]
    };
    let rgb = |colour: Option<kudelma_ui_core::Color>| {
        let colour = colour.expect("a filled role");
        [colour.r, colour.g, colour.b].map(|c| (c * 255.0).round() as u8)
    };
    let near = |got: [u8; 3], want: [u8; 3]| got.iter().zip(want).all(|(got, want)| got.abs_diff(want) <= 2);
    let normal = rgb(crate::style::SECONDARY.normal.fill);
    let off = rgb(crate::style::SECONDARY.off.fill);
    assert!(
        near(pixel(open), normal),
        "File: {:?} is the normal fill {normal:?}",
        pixel(open)
    );
    assert!(
        near(pixel(undo), off),
        "Undo: {:?} is the off fill {off:?}",
        pixel(undo)
    );
}

/// Captures the window through the capture effect, as the control channel's
/// `screenshot` does; `None` with no GPU adapter, unless one is required.
fn capture_window(ui: &mut Ui) -> Option<kudelma_ui::effect::Image> {
    use std::sync::{Arc, Mutex};
    if !ui.draws_the_canvas() {
        assert!(!gpu_required(), "KUDELMA_REQUIRE_GPU=1, but no GPU adapter was found");
        return None;
    }
    let seen = Arc::new(Mutex::new(None));
    let got = seen.clone();
    ui.app_mut().effect(kudelma_ui::Effects::capture(move |image| {
        *got.lock().unwrap() = Some(image);
        Message::Tick
    }));
    let _ = ui.deliver(Message::Tick);
    let image = seen.lock().unwrap().take().expect("the capture was answered");
    Some(image.expect("a GPU draws it"))
}

/// The RGB of the pixel at `(x, y)`.
fn pixel_at(image: &kudelma_ui::effect::Image, x: f32, y: f32) -> [u8; 3] {
    let at = ((y as u32 * image.width() + x as u32) * 4) as usize;
    let rgba = &image.rgba()[at..at + 3];
    [rgba[0], rgba[1], rgba[2]]
}

/// How many pixels inside `area` are exactly `colour`, and how many
/// pixels the area has.
fn count_colour(image: &kudelma_ui::effect::Image, area: Rect, colour: [u8; 3]) -> (usize, usize) {
    let (mut found, mut all) = (0, 0);
    for y in area.y as u32..(area.y + area.height) as u32 {
        for x in area.x as u32..(area.x + area.width) as u32 {
            all += 1;
            if pixel_at(image, x as f32, y as f32) == colour {
                found += 1;
            }
        }
    }
    (found, all)
}

/// A colour as 8-bit RGBA, each channel scaled by 255 and rounded, as the
/// GPU writes it.
fn rgba8(c: kudelma_ui_core::Color) -> [u8; 4] {
    [c.r, c.g, c.b, c.a].map(|v| (v * 255.0).round() as u8)
}

/// The canvas background as RGB.
fn canvas_background() -> [u8; 3] {
    let c = rgba8(kudelma_style::DARK.surfaces.canvas);
    [c[0], c[1], c[2]]
}

/// The canvas is drawn in the app's own pass, under the panels: a capture
/// shows the canvas background over the canvas's bounds, not the window's,
/// and the module browser open over the canvas in its own fill, above it.
#[test]
fn the_canvas_draws_under_the_overlays_over_it() {
    let mut ui = Ui::open("subtractive.ron");
    let canvas = ui.canvas().bounds;
    ui.move_to(Point::new(canvas.x + 8.0, canvas.y + 8.0));
    ui.tap(Key::Character('a'), Modifiers::NONE);
    // The browser is the runtime's (row 5): its box is in the runtime's
    // layout, drawn in the Overlays layer over the canvas.
    ui.lay_out_panels();
    let browser = ui
        .runtime()
        .bounds(&crate::browser::browser_id())
        .expect("the browser is open");
    assert!(
        canvas.contains(Point::new(browser.x, browser.y)),
        "the browser opens over the canvas"
    );
    let Some(image) = capture_window(&mut ui) else { return };

    let (bare, all) = count_colour(&image, canvas, canvas_background());
    assert!(
        bare * 4 > all,
        "{bare} of {all} canvas pixels show the canvas background"
    );
    // Inside the browser's top padding, clear of its border and its rows.
    // The browser is a menu's raised surface (module-browser.md), so its
    // fill takes the relief's light: a few levels above the menu fill, and
    // far from the canvas's.
    let fill = rgba8(crate::style::MENU_FILL);
    let got = pixel_at(&image, browser.x + 20.0, browser.y + 3.0);
    assert!(
        got.iter().zip(&fill[..3]).all(|(got, want)| got.abs_diff(*want) <= 6),
        "the browser's fill is drawn over the canvas: {got:?}, the menu fill {fill:?}"
    );
}

/// A capture after New shows the new patch's canvas, not the old one's:
/// the slot the canvas leaves its frame in holds nothing between frames.
/// A new patch holds one Transport tile, so every canvas pixel outside it
/// is the background or a grid dot, a faint white over it, while the
/// subtractive patch drew tiles across the canvas.
#[test]
fn a_capture_after_new_shows_the_new_canvas() {
    let mut ui = Ui::open("subtractive.ron");
    let background = canvas_background();
    let empty = |rgb: [u8; 3]| rgb.iter().zip(background).all(|(got, bg)| (bg..=bg + 24).contains(got));
    // The pixels wholly inside the canvas, whose bounds can end between
    // pixels.
    let inside = |canvas: Rect| {
        (canvas.y.ceil() as u32..(canvas.y + canvas.height).floor() as u32)
            .flat_map(move |y| (canvas.x.ceil() as u32..(canvas.x + canvas.width).floor() as u32).map(move |x| (x, y)))
    };
    let Some(before) = capture_window(&mut ui) else { return };
    let canvas = ui.canvas();
    let drawn = inside(canvas.bounds)
        .filter(|&(x, y)| !empty(pixel_at(&before, x as f32, y as f32)))
        .count();
    assert!(drawn > 10_000, "the subtractive patch shows its tiles ({drawn} pixels)");

    assert!(ui.app_mut().replace(crate::Source::Empty));
    ui.step::<crate::ui_test::Input>(&[]);
    let after = capture_window(&mut ui).expect("drawn before");
    let (id, _) = ui
        .app()
        .session
        .controller
        .graph()
        .nodes()
        .next()
        .expect("the Transport tile");
    let found = crate::control::Found {
        canvas: Some(ui.canvas()),
        ..crate::control::Found::default()
    };
    let tile = crate::control::locate(ui.app(), &id.0.to_string(), &found).expect("the tile is shown");
    // Its ports stand a little outside it, and its shadow falls below it.
    let shadow = kudelma_style::DARK.canvas.tile.shadow;
    let below = shadow.offset_y + shadow.blur;
    let tile = Rect::new(
        Point::new(tile.x - below, tile.y - below),
        kudelma_ui_core::Size::new(tile.width + 2.0 * below, tile.height + 2.0 * below),
    );
    // Inside the open sidebar's shadow the canvas may be darker, never
    // lighter: something drawn there still counts.
    let strip = shadow_strip(&mut ui);
    let background = canvas_background();
    for (x, y) in inside(ui.canvas().bounds) {
        let rgb = pixel_at(&after, x as f32, y as f32);
        let at = Point::new(x as f32, y as f32);
        let quiet = if strip.is_some_and(|strip| strip.contains(at)) {
            shaded(rgb, background)
        } else {
            empty(rgb)
        };
        assert!(
            quiet || tile.contains(at),
            "{rgb:?} at ({x}, {y}) is outside the new patch's one tile"
        );
    }
}

/// The strip at the canvas's right edge that the open sidebar's shadow
/// darkens, exactly as wide as the shadow reaches (`SIDEBAR_SHADOW_REACH`,
/// from its token); `None` while the sidebar is closed.
fn shadow_strip(ui: &mut Ui) -> Option<Rect> {
    if !ui.app().sidebar_open {
        return None;
    }
    let canvas = ui.canvas().bounds;
    let reach = crate::style::SIDEBAR_SHADOW_REACH;
    Some(Rect::new(
        Point::new(canvas.x + canvas.width - reach, canvas.y),
        kudelma_ui_core::Size::new(reach, canvas.height),
    ))
}

/// True for an empty canvas pixel under a shadow: no channel lighter than
/// the background and its dots, `background` plus 24. The shadow only
/// darkens, so anything drawn there is lighter and fails.
fn shaded(rgb: [u8; 3], background: [u8; 3]) -> bool {
    rgb.iter()
        .zip(background)
        .all(|(got, bg)| *got <= bg.saturating_add(24))
}

/// A tile whose edge lies under the open sidebar's shadow still shows
/// there: the strip a capture test lets go dark is not a blind spot, so a
/// tile drawn in it is still found (`a_capture_after_new_shows_the_new_canvas`).
#[test]
fn a_tile_under_the_sidebars_shadow_is_still_found() {
    let mut ui = Ui::open("subtractive.ron");
    ui.app_mut().sidebar_open = true;
    let _ = ui.redraw();
    let Some(_) = capture_window(&mut ui) else { return };
    let strip = shadow_strip(&mut ui).expect("the sidebar is open");
    // The first tile at 100%, its light edge down the middle of the strip:
    // its body is within the threshold of the canvas, its edge is not.
    let id = ui.app().session.controller.graph().nodes().next().expect("a tile").0;
    let world = ui.app().session.scene.module(id.0).expect("on the canvas").bounds();
    let canvas = ui.canvas().bounds;
    let left = strip.x + strip.width / 2.0 - canvas.x - world.width;
    let app = ui.app_mut();
    let level = app.session.level.clone();
    let origin = Point::new(world.x - left, world.y - 40.0);
    app.session
        .cameras
        .insert(level, kudelma_canvas::Camera { origin, zoom: 1.0 });
    app.session.level_key += 1;
    let _ = ui.redraw();
    let image = capture_window(&mut ui).expect("drawn before");
    let background = canvas_background();
    let rows = (canvas.y + 30.0) as u32..(canvas.y + 50.0 + world.height.min(200.0)) as u32;
    let columns = strip.x.ceil() as u32..(strip.x + strip.width).floor() as u32;
    let lit = rows
        .flat_map(|y| columns.clone().map(move |x| (x, y)))
        .filter(|&(x, y)| !shaded(pixel_at(&image, x as f32, y as f32), background))
        .count();
    assert!(lit > 100, "the tile's edge shows under the shadow: {lit} pixels");
}

/// `locate` follows a pan while the button is still down. It reads the
/// canvas's live camera from the canvas widget (`control::Find`), which
/// the widget still reports now that it draws nothing (step 2.2c); the
/// app's own copy of the camera is written only when the pan ends, so an
/// answer taken from it would stay where the pan began.
#[test]
fn locate_follows_a_pan_before_release() {
    let mut ui = Ui::open("subtractive.ron");
    let locate = |ui: &mut Ui| {
        let found = crate::control::Found {
            canvas: Some(ui.canvas()),
            ..crate::control::Found::default()
        };
        crate::control::locate(ui.app(), "4", &found).expect("module 4 is shown")
    };
    let stored = |ui: &Ui| ui.app().session.cameras.get(&ui.app().session.level).copied();
    let start = locate(&mut ui);
    let camera = stored(&ui);
    assert!(camera.is_some(), "the app keeps a camera for the level");
    let bounds = ui.canvas().bounds;
    let from = Point::new(bounds.x + 12.0, bounds.y + 12.0);
    ui.move_to(from);
    ui.step(&[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Pressed(
        kudelma_ui_core::PointerButton::Middle,
    ))]);
    ui.move_to(Point::new(from.x + 40.0, from.y + 25.0));

    let during = locate(&mut ui);
    assert_eq!(stored(&ui), camera, "the app's camera has not moved yet");
    let moved = (during.x - start.x, during.y - start.y);
    assert!(
        (moved.0 - 40.0).abs() < 0.01 && (moved.1 - 25.0).abs() < 0.01,
        "the tile moved with the pan: {moved:?}"
    );

    ui.step(
        &[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Released(
            kudelma_ui_core::PointerButton::Middle,
        ))],
    );
    let after = locate(&mut ui);
    assert!((after.x - during.x).abs() < 0.01 && (after.y - during.y).abs() < 0.01);
}

/// A capture after the window shrinks draws the window at its new size:
/// the shell can run a capture right after a resize, before the next frame,
/// and a capture draws the window afresh, so nothing of the old size's
/// drawing, such as the canvas's text scissors, can run past the target.
#[test]
fn a_capture_after_a_shrink_draws_at_the_new_size() {
    let mut ui = Ui::open("subtractive.ron");
    if !ui.draws_the_canvas() {
        assert!(!gpu_required(), "KUDELMA_REQUIRE_GPU=1, but no GPU adapter was found");
        return;
    }
    assert!(capture_window(&mut ui).is_some(), "the full window draws");
    // Half the size: the old size's scissors would run past it.
    ui.resize(WINDOW.width / 2.0, WINDOW.height / 2.0);
    let image = capture_window(&mut ui).expect("the frame is read back");
    assert_eq!(
        (image.width(), image.height()),
        ((WINDOW.width / 2.0) as u32, (WINDOW.height / 2.0) as u32)
    );
}

/// A test that saves writes its own copy of the example, never the
/// example in the repository: after an edit, Cmd+S (Ctrl+S elsewhere) in
/// the harness saves the copy `Ui::open` opened, so the copy's bytes
/// change and the real file's stay.
#[test]
fn a_save_in_the_harness_writes_the_copy() {
    use kudelma_ui_core::{Key, Modifiers};
    let real = example_path("subtractive.ron");
    let before = std::fs::read(&real).unwrap();
    let mut ui = Ui::open("subtractive.ron");
    let copy = ui.app().session.document.file().expect("a file is open").to_path_buf();
    assert_ne!(
        std::fs::canonicalize(&copy).unwrap(),
        std::fs::canonicalize(&real).unwrap(),
        "the harness opened a copy"
    );
    let unsaved = std::fs::read(&copy).unwrap();
    // Turn the filter's cutoff, so the save has something new to write.
    let _ = ui.app_mut().send(Message::Inspector(crate::inspector::Message::Param {
        module: 4,
        index: 0,
        position: 0.123,
    }));
    let _ = ui.app_mut().send(Message::SliderReleased);
    ui.tap(Key::Character('s'), Modifiers::platform_shortcut());
    ui.redraw();
    assert_ne!(std::fs::read(&copy).unwrap(), unsaved, "the save wrote the copy");
    assert_eq!(std::fs::read(&real).unwrap(), before, "the example is unchanged");
}

/// A `Ui` removes the copy folder it made when it drops, even after the
/// open file changed, as New, Open, or Save As change it.
#[test]
fn a_ui_removes_its_own_copy_folder_when_the_file_changed() {
    let mut ui = Ui::open("subtractive.ron");
    let file = ui.app().session.document.file().expect("a file is open");
    let folder = file.parent().expect("the copy has a folder").to_path_buf();
    assert!(folder.is_dir());
    ui.app_mut()
        .session
        .document
        .saved(PathBuf::from("elsewhere.ron"), kudelma_patch::Patch::new("Elsewhere"));
    drop(ui);
    assert!(!folder.exists(), "the copy folder is gone");
}

/// A `Ui` owns only a copy folder it made: a second `Ui` opened on the
/// first one's copy, by its absolute path, leaves that folder in place
/// when it drops (CodeRabbit, #850).
#[test]
fn a_ui_on_another_ui_s_copy_leaves_that_folder() {
    let first = Ui::open("subtractive.ron");
    let file = first
        .app()
        .session
        .document
        .file()
        .expect("a file is open")
        .to_path_buf();
    let folder = file.parent().expect("the copy has a folder").to_path_buf();
    let second = Ui::open(file.to_str().expect("a path in UTF-8"));
    drop(second);
    assert!(folder.is_dir(), "the first Ui's folder stays");
    drop(first);
    assert!(!folder.exists(), "and goes with its own Ui");
}

/// Every copy folder sits in the harness's own folder, never directly in
/// the shared temporary folder, so the sweep reads only that folder. A
/// folder directly in the temporary folder is never a copy folder, even
/// one named as copies once were, so the sweep can never remove it.
#[test]
fn copies_live_in_a_folder_of_their_own() {
    let ui = Ui::open("subtractive.ron");
    let copy = ui.app().session.document.file().expect("a file is open").to_path_buf();
    let folder = copy.parent().expect("the copy has a folder");
    assert!(is_copy_folder(folder), "a copy folder: {folder:?}");
    assert_eq!(
        std::fs::canonicalize(folder.parent().expect("the folder has a parent")).unwrap(),
        std::fs::canonicalize(copies_root()).unwrap(),
        "inside the harness's own folder",
    );
    // A copy-shaped name straight in the shared temporary folder, removed
    // when the guard drops, even if the assertion fails.
    let stray = TempDir::new(&format!("app-ui-{}", std::process::id()));
    assert!(
        !is_copy_folder(stray.path()),
        "a folder in the shared temporary folder is not a copy"
    );
}

/// A relative name that climbs out and back in (`../patches/...`) still
/// opens a copy inside the folder made for it, and a save writes that
/// copy, never the example (CodeRabbit, #850).
#[test]
fn a_relative_example_name_copies_inside_its_folder() {
    use kudelma_ui_core::{Key, Modifiers};
    let real = example_path("subtractive.ron");
    let before = std::fs::read(&real).unwrap();
    let mut ui = Ui::open("../patches/subtractive.ron");
    let copy = ui.app().session.document.file().expect("a file is open").to_path_buf();
    let unsaved = std::fs::read(&copy).unwrap();
    let folder = copy.parent().expect("the copy has a folder").to_path_buf();
    assert!(is_copy_folder(&folder), "inside a copy folder: {copy:?}");
    assert_eq!(copy.file_name(), real.file_name());
    let _ = ui.app_mut().send(Message::Inspector(crate::inspector::Message::Param {
        module: 4,
        index: 0,
        position: 0.321,
    }));
    let _ = ui.app_mut().send(Message::SliderReleased);
    ui.tap(Key::Character('s'), Modifiers::platform_shortcut());
    ui.redraw();
    assert_ne!(std::fs::read(&copy).unwrap(), unsaved, "the save wrote the copy");
    assert_eq!(std::fs::read(&real).unwrap(), before, "the example is unchanged");
    drop(ui);
    assert!(!folder.exists(), "and the folder goes with its Ui");
}

/// Opens the probe menu with a right-click on the first cable's output,
/// while the inspector's cutoff field on module 4 has the keys: a right
/// press leaves a text field focused.
fn menu_over_a_focused_value_field(ui: &mut Ui) {
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.redraw();
    ui.open_value_field(4, 0);
    ui.redraw();
    assert!(ui.text_field_focused(), "the field has the keys");
    let (from, _) = ui.app().session.controller.graph().cables().next().expect("a cable");
    let name = ui
        .app()
        .session
        .controller
        .graph()
        .node(from.module)
        .expect("its module")
        .descriptor
        .outputs[from.port]
        .name;
    let out = ui.output(from.module.0, name);
    ui.move_to(out);
    ui.step(&[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Pressed(
        kudelma_ui_core::PointerButton::Right,
    ))]);
    ui.step(
        &[crate::ui_test::Input::pointer(kudelma_ui_core::PointerEvent::Released(
            kudelma_ui_core::PointerButton::Right,
        ))],
    );
    ui.redraw();
    assert!(ui.app().overlays.probe_menu().is_some(), "the menu is open");
}

/// Typing and Enter in an inspector field the probe menu covers change
/// nothing: before the guard, "777" and Enter set the filter's cutoff from
/// 300 to 777 under the open menu (found 2026-11-20). A field's messages
/// are heard only while its view owns the input (`Message::field_view`).
#[test]
fn a_field_under_the_probe_menu_changes_nothing() {
    use kudelma_ui_core::{Key, Modifiers};
    let mut ui = Ui::open("subtractive.ron");
    let cutoff = |ui: &Ui| {
        ui.app()
            .session
            .controller
            .graph()
            .node(kudelma_core::ModuleId(4))
            .expect("the filter")
            .params[0]
    };
    let before = cutoff(&ui);
    let unsaved = ui.app().unsaved();
    menu_over_a_focused_value_field(&mut ui);
    ui.typewrite("777");
    ui.tap(Key::Enter, Modifiers::NONE);
    ui.redraw();
    assert_eq!(cutoff(&ui), before, "the patch is unchanged");
    assert!(ui.app().session.value_draft.is_none(), "no draft under the menu");
    assert_eq!(ui.app().unsaved(), unsaved, "nothing to save");
}

/// Typing in patch info's Authors field under the licence chooser, which a
/// screen reader's Click on Choose opened with the field still focused,
/// changes nothing (found 2026-11-20).
#[test]
fn a_field_under_the_licence_chooser_changes_nothing() {
    let mut ui = Ui::open("subtractive.ron");
    ui.focus(&crate::patch_info::authors_part());
    ui.redraw();
    let authors = |ui: &Ui| ui.app().session.document.info().authors.clone();
    let before = authors(&ui);
    let choose = crate::inspector::ids::part(&crate::inspector::ids::patch(), "choose_licence");
    ui.a11y_action(&choose, accesskit::Action::Click);
    ui.redraw();
    assert!(ui.app().overlays.chooser.is_some(), "the chooser is open");
    ui.typewrite("Zq");
    ui.redraw();
    assert_eq!(authors(&ui), before, "the authors are unchanged");
}

/// A field's messages still work in the view that owns the input: the
/// same field, with nothing over the canvas, takes a value.
#[test]
fn a_field_in_the_view_that_owns_the_input_still_works() {
    let mut ui = Ui::open("subtractive.ron");
    ui.send(Message::Canvas(CanvasEvent::Select(vec![4])));
    ui.redraw();
    ui.type_a_value(4, 0, "777");
    let cutoff = ui
        .app()
        .session
        .controller
        .graph()
        .node(kudelma_core::ModuleId(4))
        .expect("the filter")
        .params[0];
    assert_eq!(cutoff, 777.0);
}

/// A value draft left with nothing focused is dropped by Escape, as the old
/// listener row did: an Escape nothing takes reaches the app's unclaimed
/// keys, which end a draft (`runtime_app.rs`). A draft outlives its field's
/// focus only while an overlay has the focus, since a focus move anywhere
/// else commits it (`controls.rs`, `focus_moved`).
#[test]
fn escape_drops_a_value_draft_with_nothing_focused() {
    let mut ui = Ui::open("subtractive.ron");
    let _ = ui.redraw();
    let value = |ui: &Ui| ui.app().session.controller.graph().node(ModuleId(4)).unwrap().params[0];
    let before = value(&ui);
    let steps = ui.app().session.edits.history.len();
    // A draft that is a value, and not the one the parameter has.
    let draft = if (before - 12.0).abs() < 0.5 { "13" } else { "12" };
    ui.app_mut().type_value_draft(4, 0, draft.to_string());
    let typed = ui.app().session.value_draft.as_ref().expect("a draft");
    assert_eq!(typed.draft.error(), None, "the draft is a value");
    assert_eq!(ui.runtime().focused(), None, "nothing has the focus");
    ui.tap(Key::Escape, Modifiers::NONE);
    assert!(ui.app().session.value_draft.is_none(), "Escape dropped the draft");
    assert_eq!(value(&ui), before, "and committed nothing");
    assert_eq!(ui.app().session.edits.history.len(), steps, "no undo step");
}

/// The pointer leaving the window takes the harness's pointer away, as the
/// shell forgets it before it says so, so a later press has no point.
#[test]
fn leaving_the_window_forgets_the_pointer() {
    let mut ui = Ui::open("subtractive.ron");
    ui.move_to(Point::new(400.0, 300.0));
    assert!(ui.cursor.is_some());
    ui.step(&[Input::pointer(kudelma_ui_core::PointerEvent::LeftWindow)]);
    assert_eq!(ui.cursor, None);
}

/// Cmd+=, Cmd+-, and Cmd+0 zoom the canvas while a toolbar button holds
/// the focus, about the view's centre, and the button keeps the focus;
/// Home stays the toolbar's (visual-system.md, Zoom from the keyboard).
#[test]
fn the_zoom_keys_work_from_a_focused_toolbar_button() {
    let mut ui = Ui::open("subtractive.ron");
    // Tab onto the first tile, then Shift+Tab out of the canvas to the top
    // run's last stop.
    ui.tap(Key::Tab, Modifiers::NONE);
    ui.tap(Key::Tab, Modifiers::SHIFT);
    let button = ui.app().top_stops().last().cloned().expect("a toolbar stop");
    assert_eq!(ui.runtime().focused(), Some(&button), "the button has the focus");
    let shortcut = Modifiers::platform_shortcut();
    let before = ui.canvas().camera.zoom;
    ui.tap(Key::Character('='), shortcut);
    let zoom = ui.canvas().camera.zoom;
    assert!(
        (zoom - before * kudelma_canvas::ZOOM_STEP).abs() < 1e-4,
        "{before} to {zoom}"
    );
    assert_eq!(ui.runtime().focused(), Some(&button), "the button keeps the focus");
    ui.tap(Key::Character('-'), shortcut);
    assert!((ui.canvas().camera.zoom - before).abs() < 1e-4);
    ui.tap(Key::Character('0'), shortcut);
    assert_eq!(ui.canvas().camera.zoom, 1.0);
    ui.tap(Key::Home, Modifiers::NONE);
    assert_eq!(ui.canvas().camera.zoom, 1.0, "Home is the toolbar's there");
}

/// A text drawn with spans is measured with them: a bold span is wider
/// than the plain text, and the ink box is as wide as the window draws
/// it, so a check that the text stays inside what holds it sees all of it.
#[test]
fn the_ink_of_a_text_with_spans_is_measured_with_its_spans() {
    use kudelma_ui::paint::testing::Recorder;
    use kudelma_ui::paint::{Align, Painter, TextRun, Vertical};
    use kudelma_ui_core::{Rect, Size, Span, TextMeasure, TextStyle, Weight};
    let style = crate::canvas::canvas_style();
    let text = "Heavy words for a wide line";
    let spans = [Span {
        len: text.len(),
        weight: Weight::Bold,
        ..Span::default()
    }];
    let run = TextRun {
        text,
        anchor: Point::ORIGIN,
        bounds: Size::ZERO,
        align: Align::Left,
        vertical: Vertical::Top,
        style: TextStyle {
            size: style.canvas.text.label,
            line_height: style.type_scale.line_height,
            weight: Weight::Regular,
        },
        wrap: false,
        colour: style.surfaces.text,
        clip: Rect::new(Point::ORIGIN, Size::ZERO),
    };
    let mut recorder = Recorder::default();
    recorder.text_spans(&run, &spans);
    let painted = recorder.painted.pop().expect("the text");
    let mut typesetter = Typesetter::new();
    let plain = typesetter.measure(text, run.style, None).width;
    let bold = typesetter.measure_spans(text, &spans, run.style, None).width;
    assert!(bold > plain, "a bold span is wider: {bold} and {plain}");
    let (_, ink) = ink_of(&mut typesetter, painted, true).expect("a text");
    assert_eq!(ink.width, bold);
}
