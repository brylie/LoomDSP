use super::*;
use crate::preferences::ReducedMotion;
use kudelma_core::param;
use kudelma_modules::transport;
use std::time::Duration;

/// A new app's Transport, and the index of its face widget.
fn transport_face(app: &crate::App) -> (ModuleId, usize) {
    let id = app
        .session
        .controller
        .transport_module()
        .expect("a new patch has a Transport");
    let index = transport::TRANSPORT
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .expect("the Transport has a face");
    (id, index)
}

/// Readings in which the face read `place` and `running` as given.
fn readings(id: ModuleId, widget: usize, place: f32, running: f32, reduced: bool) -> FaceReadings {
    let mut readings = FaceReadings {
        reduced,
        ..FaceReadings::default()
    };
    readings.reads.insert((id.0, widget, 0), place);
    readings.reads.insert((id.0, widget, 1), running);
    readings
}

/// The place 11.6 in 4/4 is bar 12, the third beat, 0.4 of the way
/// through; the words say so, running or stopped (module-faces.md, The bar
/// form).
#[test]
fn the_place_is_the_bar_the_beat_and_the_fill() {
    let app = crate::tests::app();
    let (id, widget) = transport_face(&app);
    let node = app.session.controller.graph().node(id).unwrap();
    let face = node.descriptor.panel.widgets[widget].face_spec().unwrap();
    let live = live(id, widget, face, node, &readings(id, widget, 11.6, 1.0, false));
    assert_eq!((live.bar, live.beat), (12, 2));
    assert!((live.fill - 0.4).abs() < 1e-3, "{}", live.fill);
    assert!(live.running && !live.whole);
    assert_eq!(live_words(face, &live, 4), "Bar 12, beat 3 of 4.");
    let stopped = BarLive { running: false, ..live };
    assert_eq!(live_words(face, &stopped, 4), "Stopped at bar 12, beat 3 of 4.");
    // Before any reading it stands at bar 1, beat 1, with nothing filled.
    let none = live_at_start(&app);
    assert_eq!((none.bar, none.beat, none.fill, none.running), (1, 0, 0.0, false));
}

/// The live part of a Transport that has read nothing yet.
fn live_at_start(app: &crate::App) -> BarLive {
    let (id, widget) = transport_face(app);
    let node = app.session.controller.graph().node(id).unwrap();
    let face = node.descriptor.panel.widgets[widget].face_spec().unwrap();
    live(id, widget, face, node, &FaceReadings::default())
}

/// A signature cut short mid-bar, from 7 beats to 3, while the place still
/// says the sixth beat, gives the last cell, and the words agree with it.
/// With motion reduced the beat is filled whole.
#[test]
fn a_shorter_signature_clamps_the_beat() {
    let mut app = crate::tests::app();
    let (id, widget) = transport_face(&app);
    let c = &mut app.session.controller;
    c.set(id, param!(transport::TRANSPORT, "beats"), 3.0).unwrap();
    let node = app.session.controller.graph().node(id).unwrap();
    let face = node.descriptor.panel.widgets[widget].face_spec().unwrap();
    let live = live(id, widget, face, node, &readings(id, widget, 0.8, 1.0, true));
    assert_eq!(live.beat, 2);
    assert!(live.whole);
    assert_eq!(live_words(face, &live, 3), "Bar 1, beat 3 of 3.");
}

/// The picture has a cell for each beat, grouped as the transport counts
/// them: 7/8 is two, two, and three.
#[test]
fn the_picture_groups_the_beats() {
    let mut app = crate::tests::app();
    let (id, widget) = transport_face(&app);
    let c = &mut app.session.controller;
    c.set(id, param!(transport::TRANSPORT, "beats"), 7.0).unwrap();
    c.set(id, param!(transport::TRANSPORT, "beat_unit"), 3.0).unwrap();
    let node = app.session.controller.graph().node(id).unwrap();
    let face = node.descriptor.panel.widgets[widget].face_spec().unwrap();
    let value = value(node.descriptor, face, node);
    match value.picture {
        FacePicture::Bar(picture) => {
            assert_eq!(picture.starts, [true, false, true, false, true, false, false]);
        }
        other => panic!("a bar picture, not {other:?}"),
    }
}

/// Plays the app's Transport at 120 BPM in 4/4 for 3 s, as the window
/// does: a frame every 33 ms, with its lights. Gives, for each frame where
/// the face changed, the time in ms and what it showed, with the words the
/// screen reader gets for it then.
fn play(reduced: ReducedMotion) -> Vec<(u64, BarLive, String)> {
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(std::time::Instant::now());
    let (id, widget) = transport_face(&app);
    let c = &mut app.session.controller;
    c.set(id, param!(transport::TRANSPORT, "run"), 1.0).unwrap();
    app.commit();
    let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
        vec![id.0],
    )));
    let _ = app.send(crate::Message::Preferences(crate::settings::Message::ReducedMotion(
        reduced,
    )));
    // The light thread: one watch and one tracker for the whole run, with
    // the time passed in, so reduced motion holds each read for 250 ms.
    let watch = app.watched_lights().expect("the face reads its displays");
    let mut tracker = crate::lights::Tracker::default();
    let start = std::time::Instant::now();
    let mut seen = Vec::new();
    let mut last = None;
    for n in 0..90_u64 {
        app.process(1_584);
        let readings: Vec<f32> = watch.read().iter().map(|&(_, r)| r).collect();
        let now = start + Duration::from_millis(n * 33);
        if let Some(change) = tracker.read(&watch.lights, &readings, now) {
            let _ = app.send(crate::Message::Lights(change.snapshot));
        }
        let _ = app.send(crate::Message::LiveFrame);
        let now = app.session.values.bar_live(id.0, widget).copied();
        if now != last {
            let words = app
                .session
                .values
                .face_text(id.0, widget)
                .unwrap_or_default()
                .to_string();
            seen.extend(now.map(|live| (n * 33, live, words)));
            last = now;
        }
        app.clock.advance(Duration::from_millis(33));
    }
    seen
}

/// With full motion the fill moves on nearly every frame. With motion
/// reduced the row moves once per beat, 500 ms apart at 120 BPM, each time
/// at a 250 ms step, with the beat filled whole; and at every step the
/// words say the beat the cells show (module-faces.md, The bar form,
/// Reduced motion).
#[test]
fn with_reduced_motion_the_bar_steps_once_per_beat() {
    let full = play(ReducedMotion::Off);
    assert!(full.len() >= 40, "the fill moves: {full:?}");
    assert!(full.iter().any(|(_, live, _)| live.fill > 0.0 && live.fill < 1.0));

    let reduced = play(ReducedMotion::On);
    let beats: Vec<u64> = reduced.iter().map(|(ms, ..)| *ms).collect();
    assert!(beats.len() >= 5, "it still moves: {beats:?}");
    for (ms, live, words) in &reduced {
        assert!(live.whole, "at {ms} ms the beat is whole");
        assert!(ms % 250 < 33, "it moves only at a step, at {ms} ms: {beats:?}");
        let said = format!("Bar {}, beat {} of 4.", live.bar, live.beat + 1);
        assert!(words.contains(&said), "at {ms} ms the words say {said}: {words}");
    }
    for pair in beats.windows(2).skip(1) {
        let gap = pair[1] - pair[0];
        assert!((460..=540).contains(&gap), "a beat apart: {beats:?}");
    }
}

/// A new Counter, and the index of its face widget.
fn counter_face() -> (crate::App, ModuleId, usize) {
    let mut app = crate::tests::app();
    let d = &kudelma_modules::logic::COUNTER;
    let id = app.session.controller.add_module(d).unwrap();
    let widget = d.panel.widgets.iter().position(|w| w.face_spec().is_some()).unwrap();
    (app, id, widget)
}

/// The Counter's face reads its `step`, counted from 1, as a cell from 0,
/// filled whole with its white edge, and says "Step 3."; a step past the
/// set count, as when modulation raises Steps, shows on the last cell
/// while the words say the exact step (module-faces.md, Counting steps).
#[test]
fn the_counter_shows_its_step() {
    let (mut app, id, widget) = counter_face();
    let read = |app: &crate::App, step: f32| {
        let node = app.session.controller.graph().node(id).unwrap();
        let face = node.descriptor.panel.widgets[widget].face_spec().unwrap();
        let mut readings = FaceReadings::default();
        readings.reads.insert((id.0, widget, 0), step);
        let live = live(id, widget, face, node, &readings);
        (live, live_words(face, &live, beats(face, node)))
    };
    let (live, words) = read(&app, 3.0);
    assert_eq!(live.beat, 2);
    assert!(live.whole && live.running && live.fill == 1.0);
    assert_eq!(words, "Step 3.");
    let c = &mut app.session.controller;
    c.set(id, param!(kudelma_modules::logic::COUNTER, "steps"), 2.0)
        .unwrap();
    let (live, words) = read(&app, 4.0);
    assert_eq!(live.beat, 1);
    assert_eq!(live.step, 4);
    assert_eq!(words, "Step 4.");
}

/// The Counter's picture has a cell for each step, in rows of 16 from 17
/// steps, and its still words name the count.
#[test]
fn the_counters_picture_follows_its_steps() {
    let (mut app, id, _) = counter_face();
    let d = &kudelma_modules::logic::COUNTER;
    let face = d.face().unwrap().1;
    for steps in [4.0, 16.0, 64.0] {
        let c = &mut app.session.controller;
        c.set(id, param!(kudelma_modules::logic::COUNTER, "steps"), steps)
            .unwrap();
        let node = app.session.controller.graph().node(id).unwrap();
        let value = value(d, face, node);
        let FacePicture::Bar(picture) = value.picture else {
            panic!("a bar picture");
        };
        assert_eq!(picture.beats(), steps as usize);
        assert!(picture.steps);
        assert_eq!(value.line, format!("Counter bar. {steps} steps."));
    }
    let c = &mut app.session.controller;
    c.set(id, param!(kudelma_modules::logic::COUNTER, "steps"), 1.0)
        .unwrap();
    let node = app.session.controller.graph().node(id).unwrap();
    assert_eq!(value(d, face, node).line, "Counter bar. 1 step.");
}

/// Clock Divide's face lights the pulse its Offset lets through, an Offset
/// past the last on the last, as the module counts it; it waits before the
/// first clock, and says each pulse after (module-faces.md, Counting
/// pulses).
#[test]
fn clock_divide_shows_the_pulse_that_goes_through() {
    let mut app = crate::tests::app();
    let d = &kudelma_modules::logic::DIVIDE;
    let id = app.session.controller.add_module(d).unwrap();
    let (widget, face) = d.face().unwrap();
    let set = |app: &mut crate::App, division: f32, offset: f32| {
        let c = &mut app.session.controller;
        c.set(id, param!(kudelma_modules::logic::DIVIDE, "division"), division)
            .unwrap();
        c.set(id, param!(kudelma_modules::logic::DIVIDE, "offset"), offset)
            .unwrap();
        let value = value(d, face, c.graph().node(id).unwrap());
        let FacePicture::Bar(picture) = value.picture.clone() else {
            panic!("a bar picture");
        };
        (value, picture.fires)
    };
    let (still, fires) = set(&mut app, 4.0, 1.0);
    assert_eq!(fires, Some(1));
    assert_eq!(still.line, "Clock Divide bar. 4 pulses, and pulse 2 goes through.");
    assert_eq!(set(&mut app, 4.0, 9.0).1, Some(3), "past the last is the last");
    assert_eq!(
        set(&mut app, 1.0, 0.0).0.line,
        "Clock Divide bar. Every pulse goes through."
    );
    let (still, _) = set(&mut app, 4.0, 1.0);
    let node = app.session.controller.graph().node(id).unwrap();
    let said = |pulse: f32| {
        let mut readings = FaceReadings::default();
        readings.reads.insert((id.0, widget, 0), pulse);
        let live = live(id, widget, face, node, &readings);
        (live.step, live_words(face, &live, 4))
    };
    assert_eq!(said(0.0), (0, "Waiting for a clock.".to_string()));
    assert_eq!(said(3.0), (3, "Pulse 3 of 4.".to_string()));
    // The count's handle has no stops; Offset's has one on each cell, at
    // the position its number has there.
    assert!(still.handles.iter().all(|place| place.shown));
    assert!(still.stops[0].is_empty());
    let spec = node
        .control_spec(param!(kudelma_modules::logic::DIVIDE, "offset").index())
        .unwrap();
    let values: Vec<f32> = still.stops[1]
        .iter()
        .map(|stop| spec.denormalize(stop.position).round())
        .collect();
    assert_eq!(values, [0.0, 1.0, 2.0, 3.0]);
    assert_eq!(still.stops[1][1].place, still.handles[1]);
    // Two rows have cells too low for a handle.
    let (many, _) = set(&mut app, 24.0, 1.0);
    assert!(many.handles[0].shown && !many.handles[1].shown);
}

/// The pulse the face lights is the pulse the module lets through, with
/// Offset below the last pulse, on it, and past it (module-faces.md,
/// Counting pulses).
#[test]
fn clock_divide_fires_on_the_pulse_its_face_lights() {
    use kudelma_core::{input, output};
    use kudelma_modules::logic::DIVIDE;
    /// Frames from one clock to the next.
    const GAP: usize = 10;
    let (division, offset) = (param!(DIVIDE, "division"), param!(DIVIDE, "offset"));
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(&DIVIDE).unwrap();
    let (_, face) = DIVIDE.face().unwrap();
    for (n, later) in [(4, 1), (4, 3), (4, 4), (4, 9), (1, 5)] {
        let c = &mut app.session.controller;
        c.set(id, division, n as f32).unwrap();
        c.set(id, offset, later as f32).unwrap();
        let FacePicture::Bar(picture) = value(&DIVIDE, face, c.graph().node(id).unwrap()).picture else {
            panic!("a bar picture");
        };
        let clock = kudelma_test::Signal::from_fn(|frame| if frame % GAP == 0 { 1.0 } else { 0.0 });
        let render = kudelma_test::Harness::new(&DIVIDE)
            .frames(3 * n * GAP)
            .param(division, n as f32)
            .param(offset, later as f32)
            .input(input!(DIVIDE, "clock"), clock)
            .check_block_sizes();
        let out = render.output(output!(DIVIDE, "trigger"));
        let pulses: Vec<usize> = (0..out.len()).filter(|&i| out[i] > 0.5).map(|i| i / GAP % n).collect();
        assert_eq!(pulses.len(), 3, "Division {n}, Offset {later}");
        assert!(
            pulses.iter().all(|&pulse| Some(pulse) == picture.fires),
            "Division {n}, Offset {later}: fires on {pulses:?}, lights {:?}",
            picture.fires
        );
    }
}
