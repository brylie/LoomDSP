//! Tests for the taps face in the app: its picture, readouts, words, and
//! band, on the Delay Line.

use super::*;
use crate::faces::tests::{TEMPO, one};
use crate::faces::{BandAxis, BandSources};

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
