//! Tests for the taps face in the app: its picture, readouts, words, and
//! band, on the Delay Line.

use super::*;
use crate::faces::tests::{TEMPO, one};
use crate::faces::{BandAxis, BandSources};
use loom_modules::fx::delay::DELAY;

/// The axis's end labels are fixed strings with no trailing zeros
/// (module-faces.md, End labels).
#[test]
fn the_end_labels_are_fixed_strings() {
    let labels: Vec<String> = [0.0001, 0.001, 0.2, 2.0, 8.0].into_iter().map(end_label).collect();
    assert_eq!(labels, ["0.1 ms", "1 ms", "200 ms", "2 s", "8 s"]);
}

/// A module's words become a face's sentences, each with its full stop.
#[test]
fn a_modules_words_become_sentences() {
    assert_eq!(sentences("Delay Line. 200 ms."), ["Delay Line.", "200 ms."]);
    assert_eq!(
        sentences("All-Pass. 10.0 ms, feedback 50%, a plain delay."),
        ["All-Pass.", "10.0 ms, feedback 50%, a plain delay."]
    );
    assert_eq!(sentences(""), [""]);
}

/// The Delay Line's face: one stem at its time on 0.1 ms to 2 s, its
/// decades inside, the Time handle at the knob, the "Time 200 ms" readout,
/// and "Delay Line. 200 ms." (module-faces.md, The taps face, by module).
#[test]
fn the_delay_lines_face_shows_its_time() {
    let (controller, id) = one("loom.fx.delay-line");
    let node = controller.graph().node(id).unwrap();
    let d = node.descriptor;
    let (_, face) = d.face().expect("the Delay Line has a face");
    let value = crate::faces::value(d, face, node, 48_000.0, TEMPO, &|_| false);
    let loom_canvas::FacePicture::Taps(picture) = &value.picture else {
        panic!("a taps picture")
    };
    assert_eq!(picture.ends, ["0.1 ms", "2 s"]);
    let decades: Vec<&str> = picture.decades.iter().map(|d| d.label.as_str()).collect();
    assert_eq!(decades, ["1 ms", "10 ms", "100 ms", "1 s"]);
    let at = log_position(0.2, [0.0001, 2.0]);
    assert_eq!(picture.stems.len(), 1);
    assert!((picture.stems[0].at - at).abs() < 1e-6);
    assert_eq!(picture.stems[0].level, 1.0);
    assert!(!picture.stems[0].faded);
    assert!(picture.stems[0].holds_handle, "the Time handle sits on it");
    assert_eq!(picture.first_echo, 0, "no stem at 0");
    assert_eq!(value.handles.len(), 1);
    assert!((value.handles[0].x - at).abs() < 1e-6 && value.handles[0].y == 1.0);
    assert_eq!(value.readouts, [("Time".to_string(), "200 ms".to_string())]);
    assert_eq!(value.line, "Delay Line. 200 ms.");
    let view = crate::faces::view(d, face, 9, 5, &node.params);
    assert_eq!(view.archetype, loom_canvas::Archetype::Taps(false));
    assert_eq!(view.name, "Delay Line taps");
    assert_eq!(view.readout_rows, 1);
}

/// The All-Pass's face: a signed picture on 0.1 ms to 200 ms, `-gain` at
/// the axis start, then its echoes, the first holding the Time handle at
/// its height `1 - gain²`; a readout for Time alone, since Gain has no
/// handle; and its words (module-faces.md, The taps face, by module).
#[test]
fn the_all_pass_face_shows_its_impulse_response() {
    let (controller, id) = one("loom.filter.all-pass");
    let node = controller.graph().node(id).unwrap();
    let d = node.descriptor;
    let (_, face) = d.face().expect("the All-Pass has a face");
    let value = crate::faces::value(d, face, node, 48_000.0, TEMPO, &|_| false);
    let loom_canvas::FacePicture::Taps(picture) = &value.picture else {
        panic!("a taps picture")
    };
    assert_eq!(picture.ends, ["0.1 ms", "200 ms"]);
    let decades: Vec<&str> = picture.decades.iter().map(|d| d.label.as_str()).collect();
    assert_eq!(decades, ["1 ms", "10 ms", "100 ms"]);
    assert_eq!(picture.stems.len(), 11, "the stem at 0 and 10 echoes");
    assert_eq!((picture.stems[0].at, picture.stems[0].level), (0.0, -0.5));
    let holding: Vec<bool> = picture.stems.iter().map(|stem| stem.holds_handle).collect();
    assert_eq!(holding.iter().filter(|h| **h).count(), 1);
    assert!(holding[1], "the first echo holds the Time handle");
    assert_eq!(picture.first_echo, 1, "the first stem after the one at 0");
    assert!((value.handles[0].x - picture.stems[1].at).abs() < 1e-6);
    assert_eq!(value.handles[0].y, 0.75);
    assert_eq!(value.readouts, [("Time".to_string(), "10.0 ms".to_string())]);
    assert_eq!(
        value.line,
        "All-Pass. 10.0 ms, feedback 50%, 10 echoes above minus 60 dB."
    );
    let view = crate::faces::view(d, face, 9, 5, &node.params);
    assert_eq!(view.archetype, loom_canvas::Archetype::Taps(true));
    assert_eq!(view.name, "All-Pass taps");
}

/// The Delay Line's band runs from T, its time, to `time_now`, on its time
/// axis, only while a cable moves the time; its sentence says the times in
/// the one format with the unit once (module-faces.md, The band shows
/// modulation).
#[test]
fn the_delay_lines_band_runs_from_its_time_to_time_now() {
    let (controller, line) = one("loom.fx.delay-line");
    let node = controller.graph().node(line).unwrap();
    let face = node.descriptor.face().unwrap().1;
    let (anchor, axis, spec) = crate::faces::band_terms(face, node, 0, 48_000.0, TEMPO).unwrap();
    assert_eq!(anchor, 0.2);
    assert_eq!(axis, BandAxis::Seconds { ends: [0.0001, 2.0] });
    let still = BandSources {
        input: false,
        assignments: 0,
    };
    assert_eq!(crate::faces::band(still, anchor, Some([0.34; 2]), axis), None);
    let cable = BandSources {
        input: true,
        assignments: 0,
    };
    let band = crate::faces::band(cable, anchor, Some([0.34; 2]), axis).unwrap();
    assert!((band[0] - log_position(0.2, [0.0001, 2.0])).abs() < 1e-6);
    assert!((band[1] - log_position(0.34, [0.0001, 2.0])).abs() < 1e-6);
    assert_eq!(
        crate::faces::band_sentence(cable, &spec, anchor, Some([0.34; 2]), axis).as_deref(),
        Some("Time input moves the time 200 to 340 ms.")
    );
    // A cable down to the 1-sample floor ends the band at the axis start,
    // while the words say the real time.
    let floor = 1.0 / 48_000.0;
    let band = crate::faces::band(cable, anchor, Some([floor; 2]), axis).unwrap();
    assert_eq!(band[1], 0.0, "with one reading the band runs from T to it");
    assert_eq!(
        crate::faces::band_sentence(cable, &spec, anchor, Some([floor; 2]), axis).as_deref(),
        Some("Time input moves the time 0.02 to 200 ms.")
    );
}

/// The Delay Line's spoken line, and its band in the running app: none
/// with the time still, and with a cable that adds 140 ms, "Delay Line.
/// 200 ms. Time input moves the time 200 to 340 ms." and a band from 200
/// to 340 ms, read from its `time_now` (module-faces.md, The taps face, by
/// module).
#[test]
fn the_delay_lines_line_and_band_follow_a_cable_on_time() {
    use crate::Message;
    use loom_canvas::CanvasEvent;
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let line = c.add_module("loom.fx.delay-line").unwrap();
    let up = c.add_module("loom.math.constant").unwrap();
    c.set_param_named(up, "value", 0.14).unwrap();
    app.commit();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![line.0])));
    app.process(4_800);
    let _ = app.send(Message::Lights(app.watched_lights().expect("the face's read").read()));
    assert_eq!(app.face_line(line.0, 0).as_deref(), Some("Delay Line. 200 ms."));
    assert_eq!(app.session.values.band(line.0, 0, "time"), None, "nothing moves it");

    app.session.controller.connect_named(up, "out", line, "time").unwrap();
    app.commit();
    app.process(4_800);
    let _ = app.send(Message::Lights(app.watched_lights().expect("the face's read").read()));
    assert_eq!(
        app.face_line(line.0, 0).as_deref(),
        Some("Delay Line. 200 ms. Time input moves the time 200 to 340 ms.")
    );
    let [from, to] = app
        .session
        .values
        .band(line.0, 0, "time")
        .expect("a band from the cable");
    let axis = [0.0001, 2.0];
    assert!((from - log_position(0.2, axis)).abs() < 1e-3, "{from}");
    assert!((to - log_position(0.34, axis)).abs() < 1e-3, "{to}");
}

/// The Delay's face: its repeats on 1 ms to 8 s, the Time and Feedback
/// readouts in Seconds and the Note one in Notes, with the time it gives;
/// the Note handle hidden in Seconds and Time hidden in Notes; its name
/// with its mode; and its spoken line, from T, the same reading as the
/// stems (delay-effect.md, When the face is built).
#[test]
fn the_delays_face_shows_its_repeats_and_readouts() {
    let (mut controller, id) = one("loom.fx.delay");
    let face_value = |controller: &loom_core::Controller| {
        let node = controller.graph().node(id).unwrap();
        let (_, face) = node.descriptor.face().expect("the Delay has a face");
        crate::faces::value(node.descriptor, face, node, 48_000.0, TEMPO, &|_| false)
    };
    let value = face_value(&controller);
    let loom_canvas::FacePicture::Taps(picture) = &value.picture else {
        panic!("a taps picture")
    };
    assert_eq!(picture.ends, ["1 ms", "8 s"]);
    let decades: Vec<&str> = picture.decades.iter().map(|d| d.label.as_str()).collect();
    assert_eq!(decades, ["10 ms", "100 ms", "1 s"]);
    assert!(picture.stems[0].holds_handle, "Time sits on the first stem");
    assert_eq!(picture.hollow, None);
    let shown: Vec<bool> = value.handles.iter().map(|h| h.shown).collect();
    assert_eq!(shown, [true, false, true], "Time and Feedback in Seconds");
    assert_eq!(
        value.readouts,
        [
            ("Time".to_string(), "375 ms".to_string()),
            ("Feedback".to_string(), "40%".to_string())
        ]
    );
    assert_eq!(
        value.line,
        "Delay, Clean. 375 ms, a dotted eighth. Feedback 40%, 8 echoes above minus 60 dB."
    );
    // A face too small for its readouts drops them, and its line still
    // holds their words.
    for (_, words) in &value.readouts {
        assert!(value.line.contains(words.as_str()), "{words} in the line");
    }
    controller.set_param_named(id, "time_mode", 1.0).unwrap();
    let value = face_value(&controller);
    let shown: Vec<bool> = value.handles.iter().map(|h| h.shown).collect();
    assert_eq!(shown, [false, true, true], "Note length and Feedback in Notes");
    assert_eq!(
        value.readouts[0],
        ("Note length".to_string(), "1/8 dotted, 375 ms".to_string())
    );
    controller.set_param_named(id, "mode", 4.0).unwrap();
    let value = face_value(&controller);
    let loom_canvas::FacePicture::Taps(picture) = &value.picture else {
        panic!("a taps picture")
    };
    assert_eq!(picture.hollow, Some(2), "Reverse's Feedback is the hollow mark");
    assert!(value.line.ends_with("Repeats follow the mode."), "{}", value.line);
    let node = controller.graph().node(id).unwrap();
    let (_, face) = node.descriptor.face().unwrap();
    let view = crate::faces::view(node.descriptor, face, 24, 6, &node.params);
    assert_eq!(view.archetype, loom_canvas::Archetype::Taps(false));
    assert_eq!(view.name, "Delay taps, Reverse mode");
}

/// A held time: Notes at 1 bar and 20 BPM holds at 8 s, so the Note
/// readout and the line say "held at 8.0 s", and the Note handle, at 12 s,
/// is past the axis end (module-faces.md, Marks outside the axis).
#[test]
fn a_held_note_says_held_and_points_past_the_end() {
    let (mut controller, id) = one("loom.fx.delay");
    controller.set_param_named(id, "time_mode", 1.0).unwrap();
    let bar = DELAY
        .params
        .iter()
        .find(|p| p.name == "note")
        .and_then(|p| p.options.choices.iter().position(|&c| c == "1 bar"))
        .unwrap();
    controller.set_param_named(id, "note", bar as f32).unwrap();
    let slow = Tempo {
        bpm: 20.0,
        quarters_per_bar: 4.0,
    };
    let node = controller.graph().node(id).unwrap();
    let (_, face) = node.descriptor.face().unwrap();
    let value = crate::faces::value(node.descriptor, face, node, 48_000.0, slow, &|_| false);
    assert_eq!(
        value.readouts[0],
        ("Note length".to_string(), "1 bar, held at 8.0 s".to_string())
    );
    assert!(value.line.contains("Held at 8.0 s, 1 bar."), "{}", value.line);
    let loom_canvas::FacePicture::Taps(picture) = &value.picture else {
        panic!("a taps picture")
    };
    assert_eq!(picture.past[1], Some(loom_canvas::End::High));
    assert_eq!(value.handles[1].x, 1.0);
}

/// The tape echo patch at 100%, the Full step, where a face's handle takes
/// a press, with its Delay (module 7) at `feedback`, a share.
fn delay_at_full(feedback: f32) -> crate::ui_test::Ui {
    use loom_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    let index = DELAY.param_index("feedback").expect("feedback");
    ui.app_mut().set_param(7, index, feedback);
    let face = delay_face(&mut ui);
    let bounds = face.bounds.expect("the face's bounds");
    let centre = crate::faces::tests::on_screen(
        &mut ui,
        loom_ui_core::Point::new(bounds.x + bounds.width / 2.0, bounds.y + bounds.height / 2.0),
    );
    ui.move_to(centre);
    ui.step(&[crate::ui_test::key_press(
        Key::Character('0'),
        Modifiers::platform_shortcut(),
        Some("0"),
        false,
    )]);
    ui.hold(Modifiers::NONE);
    assert_eq!(ui.canvas().camera.zoom, 1.0, "at 100%");
    ui
}

/// The Delay's face in the UI snapshot.
fn delay_face(ui: &mut crate::ui_test::Ui) -> crate::snapshot::Widget {
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot.tiles.iter().find(|t| t.id == 7).expect("the Delay");
    tile.widgets
        .iter()
        .find(|w| !w.handles.is_empty())
        .expect("the face")
        .clone()
}

/// The Delay's feedback now, as a share.
fn feedback_now(ui: &crate::ui_test::Ui) -> f32 {
    let node = ui
        .app()
        .session
        .controller
        .graph()
        .node(loom_core::ModuleId(7))
        .unwrap();
    node.params[DELAY.param_index("feedback").unwrap()]
}

/// The Feedback handle's centre on screen: the face's third handle.
fn feedback_handle(ui: &mut crate::ui_test::Ui) -> loom_ui_core::Point {
    let target = delay_face(ui).handles[2];
    let centre = loom_ui_core::Point::new(target.x + target.width / 2.0, target.y + target.height / 2.0);
    crate::faces::tests::on_screen(ui, centre)
}

/// The Delay's Feedback handle moves up and down: a drag up by 100 px, half
/// its twin's 200 px throw, raises the feedback by 50 points, and a drag
/// sideways changes nothing (module-faces.md, The taps face, The handles;
/// headless `Ui` test).
#[test]
fn the_delays_feedback_handle_moves_up_and_down_only() {
    let mut ui = delay_at_full(0.2);
    let handle = feedback_handle(&mut ui);
    ui.drag(handle, loom_ui_core::Point::new(handle.x, handle.y - 100.0), 8);
    assert!((feedback_now(&ui) - 0.7).abs() < 1e-4, "{}", feedback_now(&ui));
    // Past the double-click time, so the second press is no reset.
    let _ = ui.wake_after(std::time::Duration::from_secs(1));
    let handle = feedback_handle(&mut ui);
    ui.drag(handle, loom_ui_core::Point::new(handle.x + 60.0, handle.y), 8);
    assert!(
        (feedback_now(&ui) - 0.7).abs() < 1e-4,
        "sideways: {}",
        feedback_now(&ui)
    );
}

/// Handles that meet on the Delay: in Seconds with 4 taps at 25% feedback,
/// Time sits at (T, 1/4) and Feedback at (T + T/4, 0.25), their targets
/// overlapping. A press nearer Time's centre takes Time, and a press half
/// way takes Feedback, the later in the handle order (module-faces.md,
/// Handles that meet; headless `Ui` test).
#[test]
fn the_delays_handles_that_meet_take_the_nearest_and_the_later_on_a_tie() {
    let mut ui = delay_at_full(0.25);
    let set = |ui: &mut crate::ui_test::Ui, name: &str, value: f32| {
        let index = DELAY.param_index(name).expect(name);
        ui.app_mut().set_param(7, index, value);
    };
    set(&mut ui, "time_mode", 0.0);
    set(&mut ui, "taps", 4.0);
    let _ = ui.redraw();
    let face = delay_face(&mut ui);
    let centre = |r: crate::snapshot::Rect| loom_ui_core::Point::new(r.x + r.width / 2.0, r.y + r.height / 2.0);
    let (time, feedback) = (centre(face.handles[0]), centre(face.handles[2]));
    assert!(
        time.distance(feedback) < 24.0,
        "the targets overlap: {time:?} {feedback:?}"
    );
    let time_now = |ui: &crate::ui_test::Ui| {
        let node = ui
            .app()
            .session
            .controller
            .graph()
            .node(loom_core::ModuleId(7))
            .unwrap();
        node.params[DELAY.param_index("time").unwrap()]
    };
    // Half way: a tie, which Feedback takes. Up moves the feedback only.
    let (before, half) = (
        time_now(&ui),
        loom_ui_core::Point::new((time.x + feedback.x) / 2.0, (time.y + feedback.y) / 2.0),
    );
    let from = crate::faces::tests::on_screen(&mut ui, half);
    ui.drag(from, loom_ui_core::Point::new(from.x, from.y - 20.0), 4);
    assert!(feedback_now(&ui) > 0.25, "Feedback took the tie: {}", feedback_now(&ui));
    assert_eq!(time_now(&ui), before, "Time stayed");
    // Nearer Time's centre, on its far side from Feedback: Time.
    let _ = ui.wake_after(std::time::Duration::from_secs(1));
    let away = loom_ui_core::Point::new(2.0 * time.x - half.x, 2.0 * time.y - half.y);
    let from = crate::faces::tests::on_screen(&mut ui, away);
    let held = feedback_now(&ui);
    ui.drag(from, loom_ui_core::Point::new(from.x + 30.0, from.y), 4);
    assert!(time_now(&ui) > before, "Time took the nearer press");
    assert_eq!(feedback_now(&ui), held, "Feedback stayed");
}

/// The Delay's Note now, as its choice index.
fn note_now(ui: &crate::ui_test::Ui) -> f32 {
    let node = ui
        .app()
        .session
        .controller
        .graph()
        .node(loom_core::ModuleId(7))
        .unwrap();
    node.params[DELAY.param_index("note").unwrap()]
}

/// Note's choice index named `name`.
fn note_index(name: &str) -> f32 {
    let spec = &DELAY.params[DELAY.param_index("note").unwrap()];
    spec.options.choices.iter().position(|c| *c == name).expect(name) as f32
}

/// The Note handle is a slider over the choice index: 0 to the last, step
/// 1, its description the note's name; Increment steps the select's order,
/// and SetValue takes an index (module-faces.md, A choice as a handle's
/// twin; `ui.a11y_set_value` test).
#[test]
fn the_note_handle_is_a_slider_over_the_choice_index() {
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    ui.app_mut()
        .set_param(7, DELAY.param_index("note").unwrap(), note_index("1 bar"));
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let slider = tree.node("Note length handle");
    let last = DELAY.params[DELAY.param_index("note").unwrap()].options.choices.len() - 1;
    assert_eq!(slider.range(), Some((0.0, last as f64)));
    assert_eq!(slider.numeric_step(), Some(1.0));
    assert_eq!(slider.number(), Some(f64::from(note_index("1 bar"))));
    assert!(
        slider.description().is_some_and(|d| d.starts_with("1 bar")),
        "{:?}",
        slider.description()
    );
    ui.a11y_action("Note length handle", accesskit::Action::Increment);
    assert_eq!(note_now(&ui), note_index("1 bar dotted"), "in 4/4, the select's next");
    ui.a11y_set_value("Note length handle", 3.0);
    assert_eq!(note_now(&ui), 3.0, "SetValue takes an index");
}

/// A held handle's slider says where its time is held, as its readout and
/// hover text do: Diffuse with 4 taps at 10 ms, and Note at 1 bar at
/// 20 BPM (module-faces.md, The taps face, The handles; WCAG 1.3.1).
#[test]
fn a_held_handle_says_where_it_is_held() {
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    let set = |ui: &mut crate::ui_test::Ui, name: &str, value: f32| {
        ui.app_mut().set_param(7, DELAY.param_index(name).unwrap(), value);
    };
    set(&mut ui, "time_mode", 0.0);
    set(&mut ui, "mode", mode_index("Diffuse"));
    set(&mut ui, "taps", 4.0);
    set(&mut ui, "time", 0.010);
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let time = tree.node("Time handle").description();
    assert!(time.is_some_and(|d| d.starts_with("10.0 ms, held at ")), "{time:?}");
    set(&mut ui, "mode", mode_index("Clean"));
    notes_at(&mut ui, 20.0, 4.0, "1 bar");
    let tree = ui.a11y_tree();
    assert_eq!(
        tree.node("Note length handle").description(),
        Some("1 bar, held at 8.0 s")
    );
}

/// The Feedback handle's description is its value, then what its height
/// means: the second repeat's height in Clean, and in Reverse, where it is
/// the hollow mark, the level the next pass comes back at. The Time
/// handle's value says it all (module-faces.md, The taps face, The
/// handles; delay-effect.md, The Taps face; `ui.a11y_tree()` test).
#[test]
fn the_feedback_handle_says_what_its_height_means() {
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    let set = |ui: &mut crate::ui_test::Ui, name: &str, value: f32| {
        ui.app_mut().set_param(7, DELAY.param_index(name).unwrap(), value);
    };
    set(&mut ui, "time_mode", 0.0);
    set(&mut ui, "feedback", 0.4);
    for (mode, meaning) in [
        ("Clean", "the height of the second repeat"),
        ("Reverse", "the level the next pass comes back at"),
    ] {
        set(&mut ui, "mode", mode_index(mode));
        let _ = ui.redraw();
        let tree = ui.a11y_tree();
        let words = format!("40%, {meaning}");
        assert_eq!(
            tree.node("Feedback handle").description(),
            Some(words.as_str()),
            "{mode}"
        );
        let time = tree.node("Time handle").description();
        assert!(time.is_some_and(|d| !d.contains(", the ")), "{mode}: {time:?}");
    }
}

/// The index of the Delay's mode `name`.
fn mode_index(name: &str) -> f32 {
    let spec = &DELAY.params[DELAY.param_index("mode").unwrap()];
    spec.options
        .choices
        .iter()
        .position(|&choice| choice == name)
        .expect("a mode") as f32
}

/// Sets the Transport's (module 1) tempo and time signature, `numerator`
/// over a quarter note (the denominator's choice index 2), and the Delay's
/// Notes mode on note `note`, then draws.
fn notes_at(ui: &mut crate::ui_test::Ui, bpm: f32, numerator: f32, note: &str) {
    let transport = ui
        .app()
        .session
        .controller
        .graph()
        .node(loom_core::ModuleId(1))
        .unwrap()
        .descriptor;
    for (name, value) in [("tempo", bpm), ("beats", numerator), ("beat_unit", 2.0)] {
        let index = transport.param_index(name).expect(name);
        ui.app_mut().set_param(1, index, value);
    }
    ui.app_mut().set_param(7, DELAY.param_index("time_mode").unwrap(), 1.0);
    ui.app_mut()
        .set_param(7, DELAY.param_index("note").unwrap(), note_index(note));
    let _ = ui.redraw();
}

/// The screen point on the Delay's axis at `seconds`, not clamped to the
/// axis, at the Note handle's height.
fn axis_point(ui: &mut crate::ui_test::Ui, seconds: f32) -> loom_ui_core::Point {
    let tile = ui.app().session.scene.module(7).expect("the Delay");
    let widget = (0..tile.panel.widgets.len())
        .find(|&w| tile.panel.widgets[w].face().is_some())
        .expect("the face");
    let layout = loom_canvas::FaceLayout::new(
        tile.widget_bounds(widget).unwrap(),
        tile.panel.widgets[widget].face().unwrap(),
    );
    let [low, high] = [0.001_f32, 8.0];
    let place = (seconds / low).ln() / (high / low).ln();
    let target = delay_face(ui).handles[1];
    let world = loom_ui_core::Point::new(
        layout.plot.x + place * layout.plot.width,
        target.y + target.height / 2.0,
    );
    crate::faces::tests::on_screen(ui, world)
}

/// The Note handle snaps to the note whose true place is nearest: in 3/4,
/// "1 bar" and "1/2 dotted" share a place, and a drag there picks "1 bar",
/// the lower index; at 20 BPM, where several notes lie past the axis end, a
/// drag past it picks by their true places (module-faces.md, A choice as a
/// handle's twin; headless `Ui` test).
#[test]
fn the_note_handle_snaps_to_the_nearest_true_place() {
    let mut ui = delay_at_full(0.4);
    // 3/4 at 96 BPM: "1 bar" is 1.875 s, as is "1/2 dotted".
    notes_at(&mut ui, 96.0, 3.0, "1/4");
    let from = axis_point(&mut ui, 0.625);
    let to = axis_point(&mut ui, 1.875);
    ui.drag(from, to, 8);
    assert_eq!(
        note_now(&ui),
        note_index("1 bar"),
        "the lower index of two at one place"
    );
    // 4/4 at 20 BPM: "1/2" 6 s; past 8 s, "1 bar triplet" 8 s, "1/2 dotted"
    // 9 s, "1 bar" 12 s, and "1 bar dotted" 18 s.
    let _ = ui.wake_after(std::time::Duration::from_secs(1));
    notes_at(&mut ui, 20.0, 4.0, "1/2");
    for (seconds, note) in [(9.1, "1/2 dotted"), (12.5, "1 bar"), (17.0, "1 bar dotted")] {
        let from = axis_point(&mut ui, 6.0);
        let to = axis_point(&mut ui, seconds);
        ui.drag(from, to, 8);
        assert_eq!(note_now(&ui), note_index(note), "{seconds} s");
        let _ = ui.wake_after(std::time::Duration::from_secs(1));
        ui.app_mut()
            .set_param(7, DELAY.param_index("note").unwrap(), note_index("1/2"));
        let _ = ui.redraw();
    }
}

/// A tempo change during a Note drag moves the notes' places, and the next
/// move snaps against the places as they are then: at 120 BPM the pointer
/// holds "1/8" at 250 ms; at 240 BPM, 250 ms is "1/4" (module-faces.md, A
/// choice as a handle's twin; headless `Ui` test).
#[test]
fn a_note_drag_snaps_to_the_places_after_a_tempo_change() {
    let mut ui = delay_at_full(0.4);
    notes_at(&mut ui, 120.0, 4.0, "1/8");
    let at = axis_point(&mut ui, 0.25);
    ui.move_to(at);
    ui.press();
    ui.move_to(loom_ui_core::Point::new(at.x + 4.0, at.y));
    ui.move_to(at);
    assert_eq!(note_now(&ui), note_index("1/8"), "held at 250 ms");
    let tempo = ui
        .app()
        .session
        .controller
        .graph()
        .node(loom_core::ModuleId(1))
        .unwrap()
        .descriptor
        .param_index("tempo")
        .unwrap();
    ui.app_mut().set_param(1, tempo, 240.0);
    let _ = ui.redraw();
    ui.move_to(loom_ui_core::Point::new(at.x, at.y + 3.0));
    ui.release();
    assert_eq!(note_now(&ui), note_index("1/4"), "250 ms is a quarter note at 240 BPM");
}

/// A change of Note made elsewhere during a held drag, as from its select
/// or a control command, is put back to the pointer's choice on the next
/// move, even with the pointer still over the same note: the drag compares
/// with the select's value now, not the press's (module-faces.md, A choice
/// as a handle's twin).
#[test]
fn a_note_drag_puts_back_a_change_made_during_it() {
    let mut ui = delay_at_full(0.4);
    notes_at(&mut ui, 120.0, 4.0, "1/8");
    let at = axis_point(&mut ui, 0.25);
    ui.move_to(at);
    ui.press();
    ui.move_to(loom_ui_core::Point::new(at.x + 4.0, at.y));
    ui.move_to(at);
    assert_eq!(note_now(&ui), note_index("1/8"));
    ui.app_mut()
        .set_param(7, DELAY.param_index("note").unwrap(), note_index("1/4"));
    let _ = ui.redraw();
    ui.move_to(loom_ui_core::Point::new(at.x, at.y + 3.0));
    ui.release();
    assert_eq!(note_now(&ui), note_index("1/8"), "the pointer is still over 1/8");
}

/// A change of Time mode to Seconds during a held Note drag hides the Note
/// handle, and the drag then writes nothing: the hidden Note keeps its
/// value, so Notes mode comes back as it was left (module-faces.md, Modes).
#[test]
fn a_note_drag_writes_nothing_once_its_handle_is_hidden() {
    let mut ui = delay_at_full(0.4);
    notes_at(&mut ui, 120.0, 4.0, "1/8");
    let at = axis_point(&mut ui, 0.25);
    let quarter = axis_point(&mut ui, 0.5);
    ui.move_to(at);
    ui.press();
    ui.move_to(loom_ui_core::Point::new(at.x + 4.0, at.y));
    ui.move_to(at);
    ui.app_mut().set_param(7, DELAY.param_index("time_mode").unwrap(), 0.0);
    let _ = ui.redraw();
    ui.move_to(quarter);
    ui.release();
    assert_eq!(note_now(&ui), note_index("1/8"), "the hidden Note did not move");
}

/// A change of Time mode to Notes during a held Time drag hides the Time
/// handle's twin, and the drag then writes nothing: the hidden Time keeps
/// its value, so Seconds mode comes back as it was left (module-faces.md,
/// Modes; headless `Ui` test).
#[test]
fn a_time_drag_writes_nothing_once_its_handle_is_hidden() {
    let mut ui = delay_at_full(0.4);
    ui.app_mut().set_param(7, DELAY.param_index("time_mode").unwrap(), 0.0);
    let _ = ui.redraw();
    let target = delay_face(&mut ui).handles[0];
    let centre = loom_ui_core::Point::new(target.x + target.width / 2.0, target.y + target.height / 2.0);
    let at = crate::faces::tests::on_screen(&mut ui, centre);
    ui.move_to(at);
    ui.press();
    ui.move_to(loom_ui_core::Point::new(at.x + 20.0, at.y));
    let held = delay_param(&ui, "time");
    ui.app_mut().set_param(7, DELAY.param_index("time_mode").unwrap(), 1.0);
    let _ = ui.redraw();
    ui.move_to(loom_ui_core::Point::new(at.x + 60.0, at.y));
    ui.release();
    assert_eq!(delay_param(&ui, "time"), held, "the hidden Time did not move");
}

/// At 20 BPM the Right key, pressed on the grabbed Note handle, steps the
/// long notes at the axis end in the select's order, and each sits at the
/// end with its arrow (module-faces.md, A choice as a handle's twin). The
/// keys go through the canvas as a player's do, not through a screen
/// reader's Increment, which the slider test covers.
#[test]
fn the_arrows_step_the_notes_at_the_axis_end_each_with_its_arrow() {
    use loom_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    notes_at(&mut ui, 20.0, 4.0, "1 bar");
    let face = DELAY.face().expect("the face").1;
    let handle: &[&str] = &["Delay, Filters and effects", "Note length handle"];
    ui.a11y_action(handle, accesskit::Action::Focus);
    assert_eq!(ui.a11y_tree().focused().name(), Some("Note length handle"));
    // Inside a face of several handles the arrows move between them, so
    // the handle takes Space, its grab, first (module-faces.md, With
    // several).
    ui.tap_key(Key::Space, Modifiers::NONE);
    // "1 bar triplet" is 8.0 s, on the end itself, so it has no arrow.
    for (note, past) in [
        ("1 bar", Some(End::High)),
        ("1 bar dotted", Some(End::High)),
        ("1 bar triplet", None),
    ] {
        assert_eq!(note_now(&ui), note_index(note));
        let node = ui
            .app()
            .session
            .controller
            .graph()
            .node(loom_core::ModuleId(7))
            .unwrap();
        let tempo = crate::scene::tempo_now(&ui.app().session.controller);
        let shown = value(&DELAY, face, node, 48_000.0, tempo, 0);
        let FacePicture::Taps(picture) = &shown.picture else {
            panic!("a taps picture");
        };
        assert_eq!(picture.past[1], past, "{note}");
        assert_eq!(shown.handles[1].x, 1.0, "{note} at the end");
        ui.tap_key(Key::Right, Modifiers::NONE);
    }
}

/// With the Time handle focused, a change of Time mode to Notes moves the
/// focus to the Note handle, which takes its place, and back
/// (module-faces.md, The taps face, The handles; headless `Ui` test).
#[test]
fn the_focus_moves_between_time_and_note_with_the_time_mode() {
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    let mode = DELAY.param_index("time_mode").unwrap();
    ui.app_mut().set_param(7, mode, 0.0);
    let _ = ui.redraw();
    ui.a11y_action("Time handle", accesskit::Action::Focus);
    assert_eq!(ui.a11y_tree().focused().name(), Some("Time handle"));
    ui.app_mut().set_param(7, mode, 1.0);
    let _ = ui.redraw();
    assert_eq!(
        ui.a11y_tree().focused().name(),
        Some("Note length handle"),
        "into Notes"
    );
    ui.app_mut().set_param(7, mode, 0.0);
    let _ = ui.redraw();
    assert_eq!(ui.a11y_tree().focused().name(), Some("Time handle"), "and back");
}

/// The Delay's beat ticks: the powers of two of the beat from 1/16 to a
/// whole note, and 1 bar, each at its own place on the axis, a 4/4 bar on
/// the whole note once; the Delay Line and the All-Pass have none
/// (module-faces.md, The taps face, Beat ticks).
#[test]
fn the_delays_beat_ticks_fall_on_the_beat_and_a_bar() {
    let beats_at = |module: &str, tempo: loom_core::Tempo| {
        let (controller, id) = one(module);
        let node = controller.graph().node(id).unwrap();
        let (_, face) = node.descriptor.face().unwrap();
        let value = crate::faces::value(node.descriptor, face, node, 48_000.0, tempo, &|_| false);
        let loom_canvas::FacePicture::Taps(picture) = value.picture else {
            panic!("a taps picture")
        };
        picture.beats
    };
    let places = |seconds: &[f32]| -> Vec<f32> { seconds.iter().map(|&s| log_position(s, [0.001, 8.0])).collect() };
    // 120 BPM: 1/16 is 125 ms, a whole note and a 4/4 bar 2 s.
    assert_eq!(beats_at("loom.fx.delay", TEMPO), places(&[0.125, 0.25, 0.5, 1.0, 2.0]));
    let three = loom_core::Tempo {
        bpm: 120.0,
        quarters_per_bar: 3.0,
    };
    assert_eq!(
        beats_at("loom.fx.delay", three),
        places(&[0.125, 0.25, 0.5, 1.0, 1.5, 2.0]),
        "a 3/4 bar has its own tick"
    );
    // At 20 BPM a whole note is 12 s, past the axis, so it has no tick.
    let slow = loom_core::Tempo {
        bpm: 20.0,
        quarters_per_bar: 4.0,
    };
    assert_eq!(beats_at("loom.fx.delay", slow), places(&[0.75, 1.5, 3.0, 6.0]));
    for module in ["loom.fx.delay-line", "loom.filter.all-pass"] {
        assert!(beats_at(module, TEMPO).is_empty(), "{module} has no tempo");
    }
}

/// The Delay's cache key holds the tempo and the quarter notes in a bar;
/// the Delay Line's does not, since it has no tempo (module-faces.md, The
/// taps face, Drawing).
#[test]
fn the_delays_key_holds_the_tempo_and_the_bar() {
    let key = |module: &str, tempo: loom_core::Tempo| {
        let (controller, id) = one(module);
        let node = controller.graph().node(id).unwrap();
        let (_, face) = node.descriptor.face().unwrap();
        crate::faces::face_key(node.descriptor, face, node, 48_000.0, tempo, &|_| false)
    };
    let faster = loom_core::Tempo { bpm: 121.0, ..TEMPO };
    let three = loom_core::Tempo {
        quarters_per_bar: 3.0,
        ..TEMPO
    };
    let delay = key("loom.fx.delay", TEMPO);
    assert_ne!(delay, key("loom.fx.delay", faster));
    assert_ne!(delay, key("loom.fx.delay", three));
    assert_eq!(key("loom.fx.delay-line", TEMPO), key("loom.fx.delay-line", faster));
}

/// The Delay's face under a tempo ramp, an LFO at 8 Hz on the Transport's
/// tempo, in Notes mode: each time its picture moves, in ms from the start,
/// over two seconds of frames 33 ms apart, with lights on every frame.
fn ramp_moves(reduced: bool) -> Vec<u64> {
    use crate::Message;
    use std::time::{Duration, Instant};
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let c = &mut app.session.controller;
    let transport = c.transport_module().expect("a new patch has its Transport");
    let delay = c.add_module("loom.fx.delay").unwrap();
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    c.set_param_named(lfo, "rate", 8.0).unwrap();
    c.set_param_named(delay, "time_mode", 1.0).unwrap();
    c.add_assignment_named(lfo, "out", transport, "tempo", 0.3).unwrap();
    app.commit();
    if reduced {
        let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
            crate::preferences::ReducedMotion::On,
        )));
    }
    let index = DELAY
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .unwrap();
    let picture = |app: &crate::App| {
        let face = app.session.values.get(delay.0, index).and_then(|v| v.face.clone());
        let face = face.expect("the Delay's face value");
        let loom_canvas::FacePicture::Taps(picture) = face.picture else {
            panic!("a taps picture")
        };
        picture
    };
    let mut moves = Vec::new();
    let mut last = None;
    for n in 0..60_u64 {
        app.process(1_584);
        let _ = app.send(Message::Lights(Vec::new().into()));
        let now = picture(&app);
        if last.as_ref().is_some_and(|last| *last != now) {
            moves.push(n * 33);
        }
        last = Some(now);
        app.clock.advance(Duration::from_millis(33));
    }
    moves
}

/// A tempo ramp at full motion moves the Delay's picture, its stem and its
/// beat ticks, at most every 100 ms; with reduced motion on, at most every
/// 250 ms (module-faces.md, The taps face, Drawing; Reduced motion). The
/// cap counts from the last move, and the frames come 33 ms apart, so two
/// moves are at least 132 ms apart, four frames, and 264 ms, eight frames,
/// with motion reduced: a cap any shorter fails.
#[test]
fn a_tempo_ramp_moves_the_delays_picture_at_most_every_100_ms() {
    let full = ramp_moves(false);
    assert!(full.len() >= 4, "the ramp moves the picture: {full:?}");
    assert!(
        full.windows(2).all(|pair| pair[1] - pair[0] >= 132),
        "at most every 100 ms: {full:?}"
    );
    let reduced = ramp_moves(true);
    assert!(reduced.len() >= 4, "the ramp still moves it: {reduced:?}");
    assert!(reduced.len() <= 9, "at most four times a second: {reduced:?}");
    assert!(
        reduced.windows(2).all(|pair| pair[1] - pair[0] >= 264),
        "at most every 250 ms: {reduced:?}"
    );
}

/// An edit of the tempo moves the Delay's picture at once, with no wait
/// for a boundary (module-faces.md, The taps face, Drawing).
#[test]
fn the_face_tempo_takes_an_edit_at_once_and_a_ramp_at_a_boundary() {
    use std::time::{Duration, Instant};
    let mut tempo = crate::faces::FaceTempo::default();
    let start = Instant::now();
    let every = crate::faces::FaceTempo::EVERY;
    let at = |bpm: f64| loom_core::Tempo { bpm, ..TEMPO };
    assert_eq!(tempo.step((at(120.0), at(120.0)), start, every), at(120.0));
    // A live change 10 ms on waits for the next boundary.
    let soon = start + Duration::from_millis(10);
    assert_eq!(tempo.step((at(120.0), at(125.0)), soon, every), at(120.0));
    let later = start + every;
    assert_eq!(tempo.step((at(120.0), at(125.0)), later, every), at(125.0));
    // An edit 10 ms after that applies at once: the face draws the tempo
    // played, 95 with an assignment on it, not the 90 the settings say.
    let edit = later + Duration::from_millis(10);
    assert_eq!(tempo.step((at(90.0), at(95.0)), edit, every), at(95.0));
    // A live change 10 ms after the edit waits a period from it.
    let soon_after = edit + Duration::from_millis(10);
    assert_eq!(tempo.step((at(90.0), at(96.0)), soon_after, every), at(95.0));
    assert_eq!(tempo.step((at(90.0), at(96.0)), edit + every, every), at(96.0));
}

/// With an assignment on the tempo, the reading played comes from the
/// engine and carries an edit only after its next block. The first live
/// change after the edit is the edit itself, so it shows at once, not as a
/// ramp; the change after it waits a period (module-faces.md, The taps
/// face, Drawing).
#[test]
fn an_edit_shows_at_once_when_its_reading_comes_a_block_later() {
    use std::time::{Duration, Instant};
    let mut tempo = crate::faces::FaceTempo::default();
    let start = Instant::now();
    let every = crate::faces::FaceTempo::EVERY;
    let at = |bpm: f64| loom_core::Tempo { bpm, ..TEMPO };
    let ms = |n: u64| start + Duration::from_millis(n);
    // 120 in the settings, the assignment plays 125.
    assert_eq!(tempo.step((at(120.0), at(125.0)), ms(0), every), at(125.0));
    // The edit to 130 at 500 ms: the engine still plays 125.
    assert_eq!(tempo.step((at(130.0), at(125.0)), ms(500), every), at(125.0));
    // 5 ms on, its block carries the edit: 135 shows at once, not as a ramp.
    assert_eq!(tempo.step((at(130.0), at(135.0)), ms(505), every), at(135.0));
    assert_eq!(tempo.ramped_from(), None, "the edit is no ramp");
    // The assignment's next move waits a period from that.
    assert_eq!(tempo.step((at(130.0), at(136.0)), ms(515), every), at(135.0));
    assert_eq!(tempo.step((at(130.0), at(136.0)), ms(605), every), at(136.0));
    assert_eq!(tempo.ramped_from(), Some(at(135.0)));
}

/// The cap counts from the last move, not from fixed boundaries: a live
/// change served late, at 190 ms, holds the next one until 290 ms, so two
/// moves are never closer than 100 ms however the frames fall (module-faces.md,
/// The taps face, Drawing).
#[test]
fn the_face_tempo_waits_its_cap_from_the_last_move() {
    use std::time::{Duration, Instant};
    let mut tempo = crate::faces::FaceTempo::default();
    let start = Instant::now();
    let every = crate::faces::FaceTempo::EVERY;
    let at = |bpm: f64| loom_core::Tempo { bpm, ..TEMPO };
    let ms = |n: u64| start + Duration::from_millis(n);
    let edited = at(120.0);
    assert_eq!(tempo.step((edited, at(120.0)), ms(0), every), at(120.0));
    assert_eq!(
        tempo.step((edited, at(121.0)), ms(190), every),
        at(121.0),
        "late, so at once"
    );
    assert_eq!(
        tempo.step((edited, at(122.0)), ms(200), every),
        at(121.0),
        "10 ms on: waits"
    );
    assert_eq!(
        tempo.step((edited, at(122.0)), ms(289), every),
        at(121.0),
        "99 ms on: waits"
    );
    assert_eq!(tempo.step((edited, at(122.0)), ms(290), every), at(122.0), "100 ms on");
}

/// Diffuse with 4 taps and the knob at 10 ms: the Time handle stays on the
/// knob, at 10 ms, while the time is held at the mode's floor times the
/// taps, so the first repeat's last stem sits at about 65 ms; the readout
/// and the line say "held at" and that time, and there is no hollow mark,
/// so no guide (module-faces.md, The taps face, The handles).
#[test]
fn diffuse_with_four_taps_holds_the_time_and_says_where() {
    let (mut controller, id) = one("loom.fx.delay");
    controller.set_param_named(id, "mode", 2.0).unwrap();
    controller.set_param_named(id, "taps", 4.0).unwrap();
    controller.set_param_named(id, "time", 0.01).unwrap();
    let node = controller.graph().node(id).unwrap();
    let (_, face) = node.descriptor.face().unwrap();
    let value = crate::faces::value(node.descriptor, face, node, 48_000.0, TEMPO, &|_| false);
    let loom_canvas::FacePicture::Taps(picture) = &value.picture else {
        panic!("a taps picture")
    };
    let axis = [0.001, 8.0];
    assert!(
        (value.handles[0].x - log_position(0.01, axis)).abs() < 1e-6,
        "Time on its knob"
    );
    let first_repeat = picture.stems.iter().rfind(|stem| !stem.faded).expect("stems");
    let (low, high) = (log_position(0.06, axis), log_position(0.07, axis));
    assert!(
        (low..high).contains(&first_repeat.at),
        "the last stem of the first repeat near 65 ms: {}",
        first_repeat.at
    );
    assert_eq!(picture.hollow, None, "no hollow mark, so no guide");
    let (label, words) = &value.readouts[0];
    assert_eq!(label, "Time");
    assert!(words.starts_with("10.0 ms, held at 65"), "{words}");
    assert!(value.line.contains("Held at 65"), "{}", value.line);
}

/// The Delay's Time handle sits at its knob's place on the fixed axis, at
/// every mode, tap count, and feedback, at height `1 / N` (module-faces.md,
/// The taps face, The handles).
#[test]
fn the_delays_time_handle_sits_on_its_knob_at_every_setting() {
    let (mut controller, id) = one("loom.fx.delay");
    controller.set_param_named(id, "time", 0.3).unwrap();
    for mode in 0..6 {
        for taps in 1..=4 {
            for feedback in [0.0, 0.5, 1.0] {
                for (name, value) in [("mode", mode as f32), ("taps", taps as f32), ("feedback", feedback)] {
                    controller.set_param_named(id, name, value).unwrap();
                }
                let node = controller.graph().node(id).unwrap();
                let (_, face) = node.descriptor.face().unwrap();
                let value = crate::faces::value(node.descriptor, face, node, 48_000.0, TEMPO, &|_| false);
                let time = value.handles[0];
                let at = (mode, taps, feedback);
                assert!((time.x - log_position(0.3, [0.001, 8.0])).abs() < 1e-6, "{at:?}");
                // Taps counts only in the tapped modes; Reverse and Shimmer
                // have one tap.
                let tapped = taps_shown(&controller, id);
                let n = if tapped { taps as f32 } else { 1.0 };
                assert!((time.y - 1.0 / n).abs() < 1e-6, "{at:?}: {}", time.y);
            }
        }
    }
}

/// True when the Delay's Taps knob shows in its mode now.
fn taps_shown(controller: &loom_core::Controller, id: loom_core::ModuleId) -> bool {
    let node = controller.graph().node(id).unwrap();
    let taps = node.descriptor.param_index("taps").unwrap();
    node.descriptor.is_shown(taps, &node.params)
}

/// Marks past the axis end sit at it with an arrow: Clean, 1 tap, 6 s puts
/// the Feedback handle, at 12 s, at the right end; Shimmer at 6 s puts its
/// hollow mark, at 2T, there too (module-faces.md, Marks outside the axis
/// sit at its end).
#[test]
fn a_feedback_mark_past_8_s_sits_at_the_end_with_an_arrow() {
    for mode in [0.0, 5.0] {
        let (mut controller, id) = one("loom.fx.delay");
        for (name, value) in [("mode", mode), ("taps", 1.0), ("time", 6.0)] {
            controller.set_param_named(id, name, value).unwrap();
        }
        let node = controller.graph().node(id).unwrap();
        let (_, face) = node.descriptor.face().unwrap();
        let value = crate::faces::value(node.descriptor, face, node, 48_000.0, TEMPO, &|_| false);
        let loom_canvas::FacePicture::Taps(picture) = &value.picture else {
            panic!("a taps picture")
        };
        assert_eq!(picture.past[2], Some(loom_canvas::End::High), "mode {mode}");
        assert_eq!(value.handles[2].x, 1.0, "mode {mode}: at the end");
        assert!(value.handles[2].shown, "mode {mode}");
    }
}

/// The Delay's face widget index on its panel.
fn delay_face_index() -> usize {
    DELAY
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .expect("the Delay has a face")
}

/// An app with a Delay whose Time an LFO at `rate` Hz moves, shown on the
/// canvas, with its clock stepped by hand; with no LFO when `rate` is 0.
fn delay_under_lfo(rate: f32, reduced: bool) -> (crate::App, loom_core::ModuleId) {
    delay_with_lfo_on("time", rate, reduced)
}

/// As [`delay_under_lfo`], with the LFO's assignment on parameter `param`;
/// on `time_note` the Delay is in Notes mode.
fn delay_with_lfo_on(param: &str, rate: f32, reduced: bool) -> (crate::App, loom_core::ModuleId) {
    use crate::Message;
    use loom_canvas::CanvasEvent;
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(std::time::Instant::now());
    let c = &mut app.session.controller;
    let delay = c.add_module("loom.fx.delay").unwrap();
    if param == "note" {
        c.set_param_named(delay, "time_mode", 1.0).unwrap();
    }
    if rate > 0.0 {
        let lfo = c.add_module("loom.mod.lfo").unwrap();
        c.set_param_named(lfo, "rate", rate).unwrap();
        c.add_assignment_named(lfo, "out", delay, param, 0.3).unwrap();
    }
    app.commit();
    if reduced {
        let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
            crate::preferences::ReducedMotion::On,
        )));
    }
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![delay.0])));
    (app, delay)
}

/// One frame of 33 ms: the engine runs, the light thread's `tracker` reads
/// the lights as it does, stepping them with motion reduced, what changed
/// reaches the app, and the clock moves on.
fn delay_frame(app: &mut crate::App, tracker: &mut crate::lights::Tracker) {
    app.process(1_584);
    let watch = app.watched_lights().expect("the face's read");
    let readings: Vec<f32> = watch.read().iter().map(|&(_, r)| r).collect();
    if let Some(change) = tracker.read(&watch.lights, &readings, app.clock.now()) {
        tracker.sent(&change);
        let _ = app.send(crate::Message::Lights(change.snapshot));
    }
    app.clock.advance(std::time::Duration::from_millis(33));
}

/// The Delay's band under an assignment on its Time runs from T, the knob,
/// to `time_now`, the time it moves to; with the time unmodulated there is
/// none (module-faces.md, The band shows modulation).
#[test]
fn an_assignment_on_the_delays_time_shows_a_band_from_t_to_time_now() {
    let index = delay_face_index();
    let (mut still, id) = delay_under_lfo(0.0, false);
    let mut tracker = crate::lights::Tracker::default();
    for _ in 0..4 {
        delay_frame(&mut still, &mut tracker);
    }
    assert_eq!(still.session.values.band(id.0, index, "time"), None, "nothing moves it");
    let (mut app, id) = delay_under_lfo(2.0, false);
    let mut tracker = crate::lights::Tracker::default();
    for _ in 0..8 {
        delay_frame(&mut app, &mut tracker);
    }
    let [from, to] = app
        .session
        .values
        .band(id.0, index, "time")
        .expect("a band from the assignment");
    let axis = [0.001, 8.0];
    assert!((from - log_position(0.375, axis)).abs() < 1e-3, "from T: {from}");
    // `time_now` as the face last read it: the light's reading, which the
    // readout hold keeps up to 100 ms.
    let time_now = *app.session.lights.get(&(id.0, index, 0)).expect("time_now's reading");
    assert!(
        (to - log_position(time_now, axis)).abs() < 1e-3,
        "to {to}, time now {time_now}"
    );
    assert!(
        app.face_line(id.0, index)
            .is_some_and(|line| line.contains("moves the time"))
    );
}

/// In Notes mode an assignment on Note moves the time too, so the band
/// runs from T to `time_now` and the sentence says it in times, not note
/// names (module-faces.md, The band shows modulation).
#[test]
fn an_assignment_on_note_in_notes_mode_shows_a_band_and_says_it() {
    let index = delay_face_index();
    let (mut app, id) = delay_with_lfo_on("note", 2.0, false);
    let mut tracker = crate::lights::Tracker::default();
    for _ in 0..12 {
        delay_frame(&mut app, &mut tracker);
    }
    let time_now = *app.session.lights.get(&(id.0, index, 0)).expect("time_now's reading");
    assert!((time_now - 0.375).abs() > 1e-3, "the LFO moved the note: {time_now}");
    let [from, to] = app
        .session
        .values
        .band(id.0, index, "time")
        .expect("a band from the assignment on Note");
    let axis = [0.001, 8.0];
    assert!((from - log_position(0.375, axis)).abs() < 1e-3, "from T: {from}");
    assert!(
        (to - log_position(time_now, axis)).abs() < 1e-3,
        "to {to}, time now {time_now}"
    );
    let sentence = "1 assignment moves the time 375 to 500 ms.";
    let line = app.face_line(id.0, index).expect("its line");
    assert!(line.contains(sentence), "{sentence:?} in {line:?}");
    let text = app.session.values.face_text(id.0, index).expect("its description");
    assert!(text.contains(sentence), "{sentence:?} in {text:?}");
}

/// With reduced motion on, the Delay's band under an LFO at 8 Hz moves only
/// on the first frame past each 250 ms boundary; with nothing moving it and
/// a still tempo, the face's picture is the same with motion reduced and
/// not (module-faces.md, Reduced motion).
#[test]
fn with_reduced_motion_the_delays_band_steps_and_a_still_face_is_the_same() {
    let index = delay_face_index();
    let (mut app, id) = delay_under_lfo(8.0, true);
    let mut tracker = crate::lights::Tracker::default();
    let mut moves = Vec::new();
    let mut last = None;
    for n in 0..60_u64 {
        delay_frame(&mut app, &mut tracker);
        let band = app.session.values.band(id.0, index, "time");
        if last.is_some() && last != Some(band) {
            moves.push(n * 33);
        }
        last = Some(band);
    }
    assert!(moves.len() >= 3, "the band still moves: {moves:?}");
    assert!(moves.len() <= 9, "at most four times a second: {moves:?}");
    assert!(
        moves.windows(2).all(|pair| pair[1] - pair[0] >= 250 - 33),
        "at most every 250 ms: {moves:?}"
    );
    let face_of = |reduced: bool| {
        let (mut app, id) = delay_under_lfo(0.0, reduced);
        let mut tracker = crate::lights::Tracker::default();
        (0..20)
            .map(|_| {
                delay_frame(&mut app, &mut tracker);
                app.session.values.get(id.0, index).and_then(|v| v.face.clone())
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(face_of(true), face_of(false), "a still face draws the same frames");
}

/// The band's sentence on the Delay in Notes mode says the shared unit
/// once, from T, the note's time, to the time used: "1 assignment moves
/// the time 375 to 500 ms." (module-faces.md, The band shows modulation).
#[test]
fn the_delays_band_sentence_in_notes_says_the_unit_once() {
    let (mut controller, id) = one("loom.fx.delay");
    controller.set_param_named(id, "time_mode", 1.0).unwrap();
    let node = controller.graph().node(id).unwrap();
    let face = node.descriptor.face().unwrap().1;
    let time = DELAY.param_index("time").unwrap();
    let (anchor, axis, spec) = crate::faces::band_terms(face, node, time, 48_000.0, TEMPO).unwrap();
    assert_eq!(anchor, 0.375, "a dotted eighth at 120 BPM");
    let one_assignment = BandSources {
        input: false,
        assignments: 1,
    };
    assert_eq!(
        crate::faces::band_sentence(one_assignment, &spec, anchor, Some([0.5; 2]), axis).as_deref(),
        Some("1 assignment moves the time 375 to 500 ms.")
    );
}

/// The Delay's parameter `name` now.
fn delay_param(ui: &crate::ui_test::Ui, name: &str) -> f32 {
    let node = ui
        .app()
        .session
        .controller
        .graph()
        .node(loom_core::ModuleId(7))
        .unwrap();
    node.params[DELAY.param_index(name).unwrap()]
}

/// Focuses the node at the path `focus`, presses `key` with `modifiers`,
/// and gives the Delay's `name` after it, from `start`.
fn after_key(
    ui: &mut crate::ui_test::Ui,
    (name, start): (&str, f32),
    focus: &[&str],
    key: loom_ui_core::Key,
    modifiers: loom_ui_core::Modifiers,
) -> f32 {
    ui.app_mut().set_param(7, DELAY.param_index(name).unwrap(), start);
    let _ = ui.redraw();
    ui.a11y_action(focus, accesskit::Action::Focus);
    assert_eq!(ui.a11y_tree().focused().name(), focus.last().copied());
    // Inside a face of several handles the arrows move between them, so a
    // handle takes Space, its grab, first (module-faces.md, With several).
    if focus.last().is_some_and(|name| name.ends_with(" handle")) {
        ui.tap_key(loom_ui_core::Key::Space, loom_ui_core::Modifiers::NONE);
    }
    ui.tap_key(key, modifiers);
    delay_param(ui, name)
}

/// Each of the Delay's handles, grabbed, moves as an arrow on its twin
/// does, Shift finer as on its twin; Home on a handle is not the handle's,
/// so it sets nothing (module-faces.md, The taps face, Acceptance criteria; headless
/// `Ui` test).
#[test]
fn each_delay_handle_moves_as_an_arrow_on_its_twin() {
    use loom_ui_core::{Key, Modifiers};
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    ui.app_mut().set_param(7, DELAY.param_index("time_mode").unwrap(), 0.0);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    let tile = "Delay, Filters and effects";
    for (name, start, handle, twin, key) in [
        ("time", 0.3, "Time handle", "Time", Key::Right),
        ("feedback", 0.4, "Feedback handle", "Feedback", Key::Up),
    ] {
        let handle_path: &[&str] = &[tile, handle];
        let twin_path: &[&str] = &["Patch canvas", tile, twin];
        for modifiers in [Modifiers::NONE, shift] {
            let by_handle = after_key(&mut ui, (name, start), handle_path, key, modifiers);
            let by_twin = after_key(&mut ui, (name, start), twin_path, key, modifiers);
            assert_ne!(by_handle, start, "{handle} moves");
            assert_eq!(by_handle, by_twin, "{handle} with {modifiers:?} as {twin}");
        }
        let home = after_key(&mut ui, (name, start), handle_path, Key::Home, Modifiers::NONE);
        assert_eq!(home, start, "Home goes on to the canvas from {handle}");
    }
    // The Feedback handle takes every arrow, as a vertical slider does:
    // Up and Right raise it, Down and Left lower it, each one step of its
    // twin (module-faces.md, The taps face, The handles).
    let feedback: &[&str] = &[tile, "Feedback handle"];
    let up = after_key(&mut ui, ("feedback", 0.4), feedback, Key::Up, Modifiers::NONE);
    let right = after_key(&mut ui, ("feedback", 0.4), feedback, Key::Right, Modifiers::NONE);
    let down = after_key(&mut ui, ("feedback", 0.4), feedback, Key::Down, Modifiers::NONE);
    let left = after_key(&mut ui, ("feedback", 0.4), feedback, Key::Left, Modifiers::NONE);
    assert!(up > 0.4 && down < 0.4, "up {up}, down {down}");
    assert_eq!((right, left), (up, down), "Right as Up, Left as Down");
}

/// The Delay in Seconds mode under a tempo ramp, an LFO at 2 Hz on the
/// Transport's tempo, with the lights as the light thread sends them and a
/// live frame after each: each time its beat ticks move, in ms from the
/// start, over two seconds of frames 33 ms apart.
fn seconds_ramp_moves(reduced: bool) -> Vec<u64> {
    use crate::Message;
    let (mut app, delay) = delay_under_lfo(0.0, reduced);
    let c = &mut app.session.controller;
    let transport = c.transport_module().expect("the Transport");
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    c.set_param_named(lfo, "rate", 2.0).unwrap();
    c.add_assignment_named(lfo, "out", transport, "tempo", 0.3).unwrap();
    app.commit();
    let index = delay_face_index();
    let beats = |app: &crate::App| {
        let face = app.session.values.get(delay.0, index).and_then(|v| v.face.clone());
        let loom_canvas::FacePicture::Taps(picture) = face.expect("the face").picture else {
            panic!("a taps picture")
        };
        picture.beats
    };
    let mut tracker = crate::lights::Tracker::default();
    let mut moves = Vec::new();
    let mut last = None;
    for n in 0..60_u64 {
        let _ = app.send(Message::LiveFrame);
        let now = beats(&app);
        if last.as_ref().is_some_and(|last| *last != now) {
            moves.push(n * 33);
        }
        last = Some(now);
        delay_frame(&mut app, &mut tracker);
    }
    moves
}

/// A tempo ramp in Seconds mode: the Delay's time is still, so no light
/// changes, and its beat ticks still follow the tempo on the live frames,
/// at most every 100 ms, and with reduced motion on at most every 250 ms,
/// counted from the last move: at least 132 ms and 264 ms apart with
/// frames 33 ms apart (module-faces.md, The taps face, Drawing; Reduced
/// motion).
#[test]
fn a_tempo_ramp_in_seconds_moves_the_beat_ticks_on_the_live_frames() {
    let full = seconds_ramp_moves(false);
    assert!(full.len() >= 3, "the beat ticks follow the ramp: {full:?}");
    assert!(
        full.windows(2).all(|pair| pair[1] - pair[0] >= 132),
        "at most every 100 ms: {full:?}"
    );
    let reduced = seconds_ramp_moves(true);
    assert!(reduced.len() >= 3, "the ramp still moves them: {reduced:?}");
    assert!(
        reduced.windows(2).all(|pair| pair[1] - pair[0] >= 264),
        "at most every 250 ms: {reduced:?}"
    );
}

/// A live frame is wanted while an assignment ramps the tempo and a Delay
/// is on screen, with the Transport's own tile off it, and not with the
/// Delay off screen too (module-faces.md, The taps face, Drawing).
#[test]
fn a_tempo_ramp_wants_live_frames_with_the_transport_off_screen() {
    let (mut app, delay) = delay_under_lfo(0.0, false);
    let c = &mut app.session.controller;
    let transport = c.transport_module().expect("the Transport");
    let lfo = c.add_module("loom.mod.lfo").unwrap();
    let wants = |app: &crate::App, shown: &[u32]| {
        let shown: std::collections::BTreeSet<u32> = shown.iter().copied().collect();
        crate::scene::tempo_ramps_a_face(
            &app.session.controller,
            &app.session.hierarchy,
            crate::scene::LiveScope::of(Some(&shown)),
        )
    };
    assert!(!wants(&app, &[delay.0]), "no ramp");
    app.session
        .controller
        .add_assignment_named(lfo, "out", transport, "tempo", 0.3)
        .unwrap();
    app.commit();
    assert!(wants(&app, &[delay.0]), "the Delay on screen, the Transport off");
    assert!(!wants(&app, &[transport.0]), "the Delay off screen");
}

/// A tempo the faces' cap held back, as the MIDI clock's last change can
/// be, still wants a live frame, which draws it once the cap is past: the
/// faces' tempo behind the tempo playing, with a Delay on screen, and not
/// once it is caught up or with the Delay off screen (module-faces.md, The
/// taps face, Drawing).
#[test]
fn a_tempo_held_back_by_the_cap_wants_a_live_frame() {
    let (mut app, delay) = delay_under_lfo(0.0, false);
    let transport = app.session.controller.transport_module().expect("the Transport");
    let behind = |app: &crate::App, shown: &[u32]| {
        let shown: std::collections::BTreeSet<u32> = shown.iter().copied().collect();
        crate::scene::face_tempo_behind(
            &app.session.controller,
            &app.session.hierarchy,
            crate::scene::LiveScope::of(Some(&shown)),
            app.session.face_tempo.now(),
        )
    };
    let start = std::time::Instant::now();
    let every = crate::faces::FaceTempo::EVERY;
    let tempos = |app: &crate::App| {
        (
            crate::scene::edited_tempo(&app.session.controller),
            crate::scene::tempo_now(&app.session.controller),
        )
    };
    let now = tempos(&app);
    app.session.face_tempo.step(now, start, every);
    assert!(!behind(&app, &[delay.0]), "caught up");
    // The tempo moves with no step after it, as a clock change inside the
    // cap leaves it.
    app.session
        .controller
        .set_param_named(transport, "tempo", 130.0)
        .unwrap();
    assert!(behind(&app, &[delay.0]), "behind, the Delay on screen");
    assert!(!behind(&app, &[transport.0]), "the Delay off screen");
    let now = tempos(&app);
    app.session.face_tempo.step(now, start + every, every);
    assert!(!behind(&app, &[delay.0]), "caught up again");
}

/// A picture the tempo alone moved is a live value, so a screen reader
/// gets it at most every 250 ms; a change of the Delay's own parameters
/// during the ramp is steady, as any edit is. Every Delay is filled, off
/// screen too (module-faces.md, The taps face, Drawing).
#[test]
fn a_ramp_alone_is_a_live_picture_and_an_edit_during_it_steady() {
    let (mut app, delay) = delay_under_lfo(0.0, false);
    let index = delay_face_index();
    let start = crate::scene::tempo_now(&app.session.controller);
    let at = |bpm: f64| loom_core::Tempo { bpm, ..start };
    let none = |_: u32, _: usize| None;
    let fill = |app: &mut crate::App, tempo, from| {
        let session = &mut app.session;
        crate::scene::update_tempo_faces(
            &mut session.values,
            &session.controller,
            &session.hierarchy,
            (&none, tempo, from),
            None,
        );
    };
    fill(&mut app, at(120.0), None);
    let picture = |app: &crate::App| app.session.values.get(delay.0, index).and_then(|v| v.face.clone());
    let before = picture(&app);
    let (steady, live) = (
        app.session.values.steady_generation(),
        app.session.values.live_generation(),
    );
    fill(&mut app, at(125.0), Some(at(120.0)));
    assert_ne!(picture(&app), before, "the ramp moved the picture");
    assert_eq!(app.session.values.steady_generation(), steady, "a ramp alone is live");
    assert_ne!(app.session.values.live_generation(), live);
    let time = DELAY.param_index("time").unwrap();
    app.session.controller.set_param(delay, time, 0.5).unwrap();
    fill(&mut app, at(130.0), Some(at(125.0)));
    assert_ne!(
        app.session.values.steady_generation(),
        steady,
        "an edit during the ramp is steady"
    );
}

/// The face reads the Transport's denominator as its choice's index, as the
/// engine does: the default is 4/4, four quarter notes in a bar, and 6 over
/// index 3 is 6/8, three, so "1 bar" means the bar the Delay plays.
#[test]
fn the_face_reads_the_transports_signature_as_the_engine_does() {
    let (mut app, _) = delay_under_lfo(0.0, false);
    let quarters = |app: &crate::App| crate::scene::edited_tempo(&app.session.controller).quarters_per_bar;
    assert_eq!(quarters(&app), 4.0, "4/4 by default");
    let c = &mut app.session.controller;
    let transport = c.transport_module().expect("the Transport");
    c.set_param_named(transport, "beats", 6.0).unwrap();
    c.set_param_named(transport, "beat_unit", 3.0).unwrap();
    assert_eq!(quarters(&app), 3.0, "6/8");
}

/// With a Constant on the Transport's tempo, in Notes mode, the face's
/// time is the time the engine plays: the Note readout says the same time
/// as the Delay's `time_now` (module-faces.md, The taps face: one time,
/// from the module's own function).
#[test]
fn a_modulated_tempo_gives_the_face_the_time_the_engine_plays() {
    let (mut app, delay) = delay_under_lfo(0.0, false);
    let c = &mut app.session.controller;
    let transport = c.transport_module().expect("the Transport");
    let constant = c.add_module("loom.math.constant").unwrap();
    c.set_param_named(constant, "value", 0.5).unwrap();
    c.set_param_named(delay, "time_mode", 1.0).unwrap();
    c.add_assignment_named(constant, "out", transport, "tempo", 0.4)
        .unwrap();
    app.commit();
    let mut tracker = crate::lights::Tracker::default();
    for _ in 0..12 {
        delay_frame(&mut app, &mut tracker);
    }
    let index = delay_face_index();
    let time_now = *app.session.lights.get(&(delay.0, index, 0)).expect("time_now");
    let edited = crate::scene::edited_tempo(&app.session.controller);
    let playing = crate::scene::tempo_now(&app.session.controller);
    assert!(
        (playing.bpm - edited.bpm).abs() > 1.0,
        "the tempo plays away from its knob: {playing:?}"
    );
    let face = app
        .session
        .values
        .get(delay.0, index)
        .and_then(|v| v.face.clone())
        .unwrap();
    let (label, words) = &face.readouts[0];
    assert_eq!(label, "Note length");
    let said = loom_core::seconds_text(f64::from(time_now), None);
    assert!(words.ends_with(&said), "{words} against the engine's {said}");
}
