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
        sentences("All-Pass. 10.0 ms, gain 0.50, a plain delay."),
        ["All-Pass.", "10.0 ms, gain 0.50, a plain delay."]
    );
    assert_eq!(sentences(""), [""]);
}

/// The Delay Line's face: one stem at its time on 0.1 ms to 2 s, its
/// decades inside, the Time handle at the knob, the "Time 200 ms" readout,
/// and "Delay Line. 200 ms." (module-faces.md, The taps face, by module).
#[test]
fn the_delay_lines_face_shows_its_time() {
    let (controller, id) = one("loom.time.delay");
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
    let (controller, id) = one("loom.time.allpass");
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
    assert!((value.handles[0].x - picture.stems[1].at).abs() < 1e-6);
    assert_eq!(value.handles[0].y, 0.75);
    assert_eq!(value.readouts, [("Time".to_string(), "10.0 ms".to_string())]);
    assert_eq!(value.line, "All-Pass. 10.0 ms, gain 0.50, 10 echoes above minus 60 dB.");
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
    let (controller, line) = one("loom.time.delay");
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
    let line = c.add_module("loom.time.delay").unwrap();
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
    controller.set_param_named(id, "time_mode", 1.0).unwrap();
    let value = face_value(&controller);
    let shown: Vec<bool> = value.handles.iter().map(|h| h.shown).collect();
    assert_eq!(shown, [false, true, true], "Note and Feedback in Notes");
    assert_eq!(
        value.readouts[0],
        ("Note".to_string(), "1/8 dotted, 375 ms".to_string())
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
        .find(|p| p.name == "time_note")
        .and_then(|p| p.options.choices.iter().position(|&c| c == "1 bar"))
        .unwrap();
    controller.set_param_named(id, "time_note", bar as f32).unwrap();
    let slow = Tempo {
        bpm: 20.0,
        quarters_per_bar: 4.0,
    };
    let node = controller.graph().node(id).unwrap();
    let (_, face) = node.descriptor.face().unwrap();
    let value = crate::faces::value(node.descriptor, face, node, 48_000.0, slow, &|_| false);
    assert_eq!(
        value.readouts[0],
        ("Note".to_string(), "1 bar, held at 8.0 s".to_string())
    );
    assert!(value.line.contains("Held at 8.0 s, 1 bar."), "{}", value.line);
    let loom_canvas::FacePicture::Taps(picture) = &value.picture else {
        panic!("a taps picture")
    };
    assert_eq!(picture.past[1], Some(loom_canvas::End::High));
    assert_eq!(value.handles[1].x, 1.0);
}

/// The tape echo patch at 100%, the Full step, where a face's handle takes
/// a press, with its Delay (module 7) at `feedback` percent.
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

/// The Delay's feedback now, in percent.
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
    let mut ui = delay_at_full(20.0);
    let handle = feedback_handle(&mut ui);
    ui.drag(handle, loom_ui_core::Point::new(handle.x, handle.y - 100.0), 8);
    assert!((feedback_now(&ui) - 70.0).abs() < 0.01, "{}", feedback_now(&ui));
    // Past the double-click time, so the second press is no reset.
    let _ = ui.wake_after(std::time::Duration::from_secs(1));
    let handle = feedback_handle(&mut ui);
    ui.drag(handle, loom_ui_core::Point::new(handle.x + 60.0, handle.y), 8);
    assert!(
        (feedback_now(&ui) - 70.0).abs() < 0.01,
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
    let mut ui = delay_at_full(25.0);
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
    assert!(feedback_now(&ui) > 25.0, "Feedback took the tie: {}", feedback_now(&ui));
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
    node.params[DELAY.param_index("time_note").unwrap()]
}

/// Note's choice index named `name`.
fn note_index(name: &str) -> f32 {
    let spec = &DELAY.params[DELAY.param_index("time_note").unwrap()];
    spec.options.choices.iter().position(|c| *c == name).expect(name) as f32
}

/// The Note handle is a slider over the choice index: 0 to the last, step
/// 1, its value text the note's name; Increment steps the select's order,
/// and SetValue takes an index (module-faces.md, A choice as a handle's
/// twin; `ui.a11y_set_value` test).
#[test]
fn the_note_handle_is_a_slider_over_the_choice_index() {
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    ui.app_mut()
        .set_param(7, DELAY.param_index("time_note").unwrap(), note_index("1 bar"));
    let _ = ui.redraw();
    let tree = ui.a11y_tree();
    let slider = tree.node("Note handle");
    let last = DELAY.params[DELAY.param_index("time_note").unwrap()]
        .options
        .choices
        .len()
        - 1;
    assert_eq!(slider.range(), Some((0.0, last as f64)));
    assert_eq!(slider.numeric_step(), Some(1.0));
    assert_eq!(slider.number(), Some(f64::from(note_index("1 bar"))));
    assert!(
        slider.description().is_some_and(|d| d.starts_with("1 bar")),
        "{:?}",
        slider.description()
    );
    ui.a11y_action("Note handle", accesskit::Action::Increment);
    assert_eq!(note_now(&ui), note_index("1 bar dotted"), "in 4/4, the select's next");
    ui.a11y_set_value("Note handle", 3.0);
    assert_eq!(note_now(&ui), 3.0, "SetValue takes an index");
}

/// Sets the Transport's (module 1) tempo and time signature, and the
/// Delay's Notes mode on note `note`, then draws.
fn notes_at(ui: &mut crate::ui_test::Ui, bpm: f32, numerator: f32, note: &str) {
    let transport = ui
        .app()
        .session
        .controller
        .graph()
        .node(loom_core::ModuleId(1))
        .unwrap()
        .descriptor;
    for (name, value) in [("tempo", bpm), ("numerator", numerator), ("denominator", 4.0)] {
        let index = transport.param_index(name).expect(name);
        ui.app_mut().set_param(1, index, value);
    }
    ui.app_mut().set_param(7, DELAY.param_index("time_mode").unwrap(), 1.0);
    ui.app_mut()
        .set_param(7, DELAY.param_index("time_note").unwrap(), note_index(note));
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
    let mut ui = delay_at_full(40.0);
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
            .set_param(7, DELAY.param_index("time_note").unwrap(), note_index("1/2"));
        let _ = ui.redraw();
    }
}

/// At 20 BPM the arrows step the long notes at the axis end in the
/// select's order, and each sits at the end with its arrow
/// (module-faces.md, A choice as a handle's twin).
#[test]
fn the_arrows_step_the_notes_at_the_axis_end_each_with_its_arrow() {
    let mut ui = crate::ui_test::Ui::open("tape-echo.ron");
    notes_at(&mut ui, 20.0, 4.0, "1 bar");
    let face = DELAY.face().expect("the face").1;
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
        ui.a11y_action("Note handle", accesskit::Action::Increment);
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
    assert_eq!(ui.a11y_tree().focused().name(), Some("Note handle"), "into Notes");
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
    for module in ["loom.time.delay", "loom.time.allpass"] {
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
    assert_eq!(key("loom.time.delay", TEMPO), key("loom.time.delay", faster));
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
/// beat ticks, at most every 100 ms; with reduced motion on, only at 250 ms
/// boundaries (module-faces.md, The taps face, Drawing; Reduced motion).
#[test]
fn a_tempo_ramp_moves_the_delays_picture_at_most_every_100_ms() {
    let full = ramp_moves(false);
    assert!(full.len() >= 4, "the ramp moves the picture: {full:?}");
    assert!(
        full.windows(2).all(|pair| pair[1] - pair[0] >= 99),
        "at most every 100 ms: {full:?}"
    );
    // With reduced motion the picture moves on the first frame past each
    // 250 ms boundary, so two moves are a quarter second apart, less at
    // most one frame of 33 ms.
    let reduced = ramp_moves(true);
    assert!(reduced.len() >= 4, "the ramp still moves it: {reduced:?}");
    assert!(reduced.len() <= 9, "at most four times a second: {reduced:?}");
    assert!(
        reduced.windows(2).all(|pair| pair[1] - pair[0] >= 250 - 33),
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
    // An edit 10 ms after that applies at once.
    let edit = later + Duration::from_millis(10);
    assert_eq!(tempo.step((at(90.0), at(90.0)), edit, every), at(90.0));
}
