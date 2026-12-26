//! Tests for the note picture in the app: its axes, its handles by mode,
//! its live line, and its words.

use super::*;
use crate::faces::tests::one;
use kudelma_modules::note::{ARPEGGIATOR, HOLD, REPEAT, STRUM, VARIATION};

/// A node of `module` with its defaults, and then `params` set.
fn node(module: &'static ModuleDescriptor, params: &[(&str, f32)]) -> Node {
    let (controller, id) = one(module);
    let mut node = controller.graph().node(id).unwrap().clone();
    for &(name, value) in params {
        node.params[module.param_index(name).unwrap()] = value;
    }
    node
}

/// The note picture of `module`.
fn face(module: &'static ModuleDescriptor) -> &'static FaceSpec {
    module.panel.widgets.iter().find_map(|w| w.face_spec()).unwrap()
}

/// What that face draws from.
fn draw(module: &'static ModuleDescriptor) -> NotesDraw {
    let FaceDraw::Notes(draw) = face(module).draws else {
        panic!("{} has no note picture", module.id);
    };
    draw
}

/// A patch with no Scale module, at 120 beats a minute and 48 kHz.
fn around() -> Around {
    let tempo = Tempo {
        bpm: 120.0,
        quarters_per_bar: 4.0,
    };
    Around::plain(tempo, 48_000.0)
}

/// The value of `module`'s face with `params` set, and its picture.
fn shown(module: &'static ModuleDescriptor, params: &[(&str, f32)]) -> (FaceValue, NotesPicture) {
    let value = value(module, face(module), &node(module, params), &around(), None);
    let FacePicture::Notes(picture) = value.picture.clone() else {
        panic!("a note picture");
    };
    (value, picture)
}

/// The axis runs from C to C round the notes, and a lone C stands in the
/// middle of two octaves.
#[test]
fn the_pitch_axis_is_whole_octaves() {
    let close = |got: [f32; 2], want: [f32; 2]| {
        assert!(
            got.iter().zip(want).all(|(a, b)| (a - b).abs() < 1e-5),
            "{got:?} is not {want:?}"
        );
    };
    close(octaves([0.0].into_iter()), [-0.1, 0.1]);
    close(octaves([0.0, 0.1].into_iter()), [0.0, 0.1]);
    close(octaves([0.02, 0.05].into_iter()), [0.0, 0.1]);
    close(octaves([-0.02, 0.05].into_iter()), [-0.1, 0.1]);
    close(octaves([0.0, 0.100_01].into_iter()), [0.0, 0.2]);
    close(octaves(std::iter::empty()), [-0.1, 0.1]);
}

/// Strum's handle stands at the start of its second note, one Time along the
/// axis, on that note.
#[test]
fn strums_handle_starts_the_second_note() {
    let (value, picture) = shown(&STRUM, &[("time", 0.05)]);
    let second = picture.notes_out[1];
    let handle = value.handles[0];
    assert!(handle.shown);
    assert_eq!((handle.x, handle.y), (second.from, second.y));
    assert!((handle.x * picture.seconds - 0.05).abs() < 1e-4);
}

/// Note Hold shows the handle of its Length mode, at the end of its note. In
/// From input and with Latch on there is nothing to drag.
#[test]
fn holds_handle_follows_its_mode() {
    let handles = |params: &[(&str, f32)]| -> Vec<bool> {
        shown(&HOLD, params).0.handles.iter().map(|place| place.shown).collect()
    };
    assert_eq!(handles(&[]), [false; 3]);
    for (mode, handle) in [(1.0, 0), (2.0, 1), (3.0, 2)] {
        let (value, picture) = shown(&HOLD, &[("length_mode", mode)]);
        for (index, place) in value.handles.iter().enumerate() {
            assert_eq!(place.shown, index == handle, "mode {mode}, handle {index}");
        }
        assert_eq!(Some(value.handles[handle].x), picture.notes_out[0].to);
        assert_eq!(handles(&[("length_mode", mode), ("latch", 1.0)]), [false; 3]);
    }
}

/// Note's choices stand where each length would put the handle, so the one
/// chosen stands on the handle.
#[test]
fn a_choice_stands_where_its_handle_would() {
    for (module, mode) in [(&HOLD, ("length_mode", 2.0)), (&REPEAT, ("time_mode", 1.0))] {
        let note = node(module, &[]).params[module.param_index("note").unwrap()] as usize;
        let (value, _) = shown(module, &[mode]);
        assert!(value.choices[0].is_empty(), "{}: a time has no choices", module.id);
        let place = value.choices[1][note];
        assert!((place - value.handles[1].x).abs() < 1e-3, "{}", module.id);
    }
}

/// Note Variation's played pitch is in the middle of the room over its
/// columns, whatever Scale steps is, and its bars leave velocity to them.
#[test]
fn a_run_stands_over_its_columns() {
    let middle = f32::midpoint(LEVELS, 1.0);
    for steps in [0.0, 3.0, 7.0] {
        let (value, picture) = shown(
            &VARIATION,
            &[("scale_steps", steps), ("velocity", 1.0), ("chance", 0.5)],
        );
        assert_eq!(picture.levels.len(), picture.notes_in.len());
        assert!(picture.levels.contains(&None), "Chance drops one of them");
        assert!(picture.notes_in.iter().all(|note| (note.y - middle).abs() < 1e-5));
        assert!((value.handles[0].y - middle).abs() < 1e-5);
        for note in &picture.notes_out {
            assert!(
                (LEVELS - 1e-5..=1.0 + 1e-5).contains(&note.y),
                "{steps} steps: {}",
                note.y
            );
            assert_eq!(note.velocity, 1.0);
        }
    }
}

/// While a drag holds the axis, Note Variation's eight keys keep their
/// places, and only the notes that come out move.
#[test]
fn a_held_run_keeps_its_places() {
    let keys = |delay: f32| {
        let node = node(&VARIATION, &[("delay", delay)]);
        match value(&VARIATION, face(&VARIATION), &node, &around(), Some(0.5)).picture {
            FacePicture::Notes(picture) => (picture.notes_in, picture.notes_out),
            _ => panic!("a note picture"),
        }
    };
    let (still, early) = keys(0.03);
    let (held, late) = keys(0.2);
    assert_eq!(still, held);
    assert!(late[0].from > early[0].from);
}

/// A drag holds the time axis: the same bars on the held span, so the handle
/// moves with the pointer.
#[test]
fn a_held_axis_keeps_its_span() {
    let node = node(&STRUM, &[("time", 0.2)]);
    let held = value(&STRUM, face(&STRUM), &node, &around(), Some(0.25));
    assert!((held.handles[0].x - 0.8).abs() < 1e-3);
    let FacePicture::Notes(picture) = &held.picture else {
        panic!("a note picture");
    };
    assert_eq!(picture.span, "250 ms");
    assert!((seconds(&draw(&STRUM), &node, &around()) - 1.0).abs() < 1e-6);
}

/// While a drag holds a long axis and Time gets short, the keys of Strum and
/// Roll stay down to the axis's end, and Roll's copies go on to it, in a
/// number that is quick to draw. On a short axis no note ends before it
/// starts.
#[test]
fn a_held_axis_is_full_when_time_gets_short() {
    let bars = |module: &'static ModuleDescriptor, params: &[(&str, f32)], held: f32| {
        let held = value(module, face(module), &node(module, params), &around(), Some(held));
        let FacePicture::Notes(picture) = held.picture else {
            panic!("a note picture");
        };
        (picture.notes_in, picture.notes_out)
    };
    let (keys, notes) = bars(&STRUM, &[("time", 0.02)], 1.0);
    assert!(keys.iter().chain(&notes).all(|note| note.to == Some(1.0)), "{notes:?}");
    for time in [0.05, 0.01] {
        let (keys, notes) = bars(&REPEAT, &[("pattern", 1.0), ("time", time)], 10.0);
        assert_eq!(keys[0].to, Some(1.0));
        assert!(notes.last().unwrap().from > 0.98, "Roll at {time} s goes on to the end");
        assert!(notes.len() <= 130, "Roll at {time} s draws {} bars", notes.len());
        assert!(
            (notes[1].from - time / 10.0).abs() < 1e-5,
            "the first copy is the handle's"
        );
    }
    let (_, notes) = bars(&STRUM, &[("time", 0.2)], 0.25);
    assert!(notes.iter().all(|note| note.to.unwrap() > note.from), "{notes:?}");
}

/// The live line stands where the handle would, in seconds, and only while
/// that is not where it is set. The spoken line says the value then.
#[test]
fn the_live_line_is_where_the_handle_would_be() {
    let node = node(&STRUM, &[("time", 0.03)]);
    let mut live = node.params.clone();
    assert!(live_points(&draw(&STRUM), &node, &live, &around()).is_empty());
    assert_eq!(live_words(face(&STRUM), &node, &live), None);
    live[STRUM.param_index("time").unwrap()] = 0.12;
    let points = live_points(&draw(&STRUM), &node, &live, &around());
    assert_eq!(points.len(), 1);
    assert!((points[0][0] - 0.12).abs() < 1e-4);
    let words = live_words(face(&STRUM), &node, &live).unwrap();
    assert!(
        words.starts_with("Time is 120") && words.ends_with(" ms now."),
        "{words}"
    );
}

/// A hidden handle hands its focus to the one its mode shows, on a module
/// with three of them too.
#[test]
fn a_hidden_handle_gives_way_to_the_shown_one() {
    let pairs = |mode: f32| alternates(&HOLD, face(&HOLD), &node(&HOLD, &[("length_mode", mode)]).params);
    assert_eq!(pairs(0.0), []);
    assert_eq!(pairs(2.0), [(0, 1), (2, 1)]);
    assert_eq!(pairs(3.0), [(0, 2), (1, 2)]);
}

/// Only a picture whose time is a note length follows the tempo.
#[test]
fn only_a_note_length_follows_the_tempo() {
    let follows =
        |module: &'static ModuleDescriptor, params: &[(&str, f32)]| follows_tempo(face(module), &node(module, params));
    assert!(!follows(&STRUM, &[]));
    assert!(!follows(&HOLD, &[("length_mode", 1.0)]));
    assert!(follows(&HOLD, &[("length_mode", 2.0)]));
    assert!(!follows(&REPEAT, &[]));
    assert!(follows(&REPEAT, &[("time_mode", 1.0)]));
}

/// Steps follow the patch's active scale, or the module's own.
#[test]
fn steps_follow_the_scale_in_force() {
    let node = |scale: f32| node(&REPEAT, &[("scale_steps", 1.0), ("scale", scale)]);
    let second = |node: &Node, around: &Around| match value(&REPEAT, face(&REPEAT), node, around, None).picture {
        FacePicture::Notes(picture) => picture.notes_out[1].y,
        _ => panic!("a note picture"),
    };
    let fifths = Around {
        scale: Scale::new(0, 0b1000_0001),
        ..around()
    };
    assert!(second(&node(0.0), &fifths) > second(&node(0.0), &around()));
    assert_eq!(second(&node(1.0), &fifths), second(&node(1.0), &around()));
}

/// The key changes with what is drawn and with nothing else.
#[test]
fn the_key_is_the_picture() {
    let key = |params: &[(&str, f32)]| shown(&VARIATION, params).0.key;
    assert_eq!(key(&[]), key(&[]));
    assert_ne!(key(&[]), key(&[("delay", 0.1)]));
    assert_ne!(key(&[]), key(&[("chance", 0.5)]), "Chance is in the words");
}

/// A module, its settings by name, and the spoken line and the readout they
/// give.
type Said = (
    &'static ModuleDescriptor,
    &'static [(&'static str, f32)],
    &'static str,
    &'static str,
);

/// Each module's words, as the spec gives them.
#[test]
fn each_module_says_what_it_does() {
    let line = |module, params: &[(&str, f32)]| {
        let (value, picture) = shown(module, params);
        (value.line, picture.readout)
    };
    let cases: [Said; 11] = [
        (
            &STRUM,
            &[("time", 0.12)],
            "Strum, Up. 120 ms between notes.",
            "Example: 4 notes",
        ),
        (
            &STRUM,
            &[("time", 0.12), ("direction", 3.0)],
            "Strum, Random. 120 ms between notes. Random, seeded.",
            "Example: 4 notes",
        ),
        (
            &HOLD,
            &[],
            "Note Hold, From input. Each note lasts as long as its key.",
            "As played",
        ),
        (
            &HOLD,
            &[("length_mode", 3.0), ("factor", 3.0)],
            "Note Hold, Scaled. Each note lasts 3 times its key.",
            "Example: 100 ms in, 300 ms out",
        ),
        (
            &HOLD,
            &[("latch", 1.0)],
            "Note Hold, From input. Latched: each note lasts until the next key.",
            "Latched",
        ),
        (
            &REPEAT,
            &[],
            "Note Repeat, Echo. 4 repeats, 250 ms apart, each at 70% of the one before.",
            "Example: velocity 100% down to 24%",
        ),
        (
            &REPEAT,
            &[("pattern", 1.0), ("scale_steps", -1.0)],
            "Note Repeat, Roll. Repeats every 250 ms while the key is held. Each moves 1 scale step down.",
            "Example: while the key is held",
        ),
        (
            &VARIATION,
            &[("chance", 0.8), ("delay", 0.1), ("velocity", 0.0), ("scale_steps", 2.0)],
            "Note Variation. Plays 80% of notes, up to 100 ms late, up to 2 scale steps away. \
             7 of 8 example notes play.",
            "Example: 7 of 8 notes play",
        ),
        (
            &VARIATION,
            &[("velocity", 0.5)],
            "Note Variation. Plays every note, up to 50% softer.",
            "Example: 8 of 8 notes play",
        ),
        (
            &VARIATION,
            &[],
            "Note Variation. Plays every note, up to 25% softer.",
            "Example: 8 of 8 notes play",
        ),
        (
            &VARIATION,
            &[("velocity", 0.0)],
            "Note Variation. Plays every note.",
            "Example: 8 of 8 notes play",
        ),
    ];
    for (module, params, spoken, readout) in cases {
        assert_eq!(line(module, params), (spoken.to_string(), readout.to_string()));
    }
}

/// A scale that a cable switches while no tile is on screen reaches the note
/// pictures: the watched `active` readout moves, so the watcher sends it, and
/// the lights' sync draws them again.
#[test]
fn a_scale_switched_off_screen_reaches_the_picture() {
    use kudelma_core::{Pattern, SlotData, Step, data, input, output, param};
    use kudelma_modules::{math, pitch};
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let repeat = c.add_module(&REPEAT).unwrap();
    let scale = c.add_module(&pitch::SCALE).unwrap();
    let select = c.add_module(&math::CONSTANT).unwrap();
    c.set(repeat, param!(REPEAT, "scale_steps"), 1.0).unwrap();
    c.set(scale, param!(pitch::SCALE, "scales"), 2.0).unwrap();
    c.set(scale, param!(pitch::SCALE, "mode"), 1.0).unwrap();
    let on = Step {
        on: true,
        ..Step::DEFAULT
    };
    let scales = (Pattern::empty().with_steps(0, &[0, 7].map(|class| (class, on))))
        .and_then(|pattern| pattern.with_steps(1, &[0, 2, 4, 5, 7, 9, 11].map(|class| (class, on))))
        .unwrap();
    let slot = data!(pitch::SCALE, "scales").index();
    c.set_data_all(vec![(scale, slot, SlotData::Pattern(std::sync::Arc::new(scales)))])
        .unwrap();
    c.connect_ports(
        select,
        output!(math::CONSTANT, "out"),
        scale,
        input!(pitch::SCALE, "select"),
    )
    .unwrap();
    app.commit();
    assert!(app.visible_owners().is_empty(), "no tile on screen");
    let watch = app.watched_lights().expect("the active scale is watched");
    let mut tracker = crate::lights::Tracker::default();
    let mut second = |app: &mut crate::App, seconds: u64| {
        app.process(480);
        let readings: Vec<f32> = watch.read().iter().map(|&(_, reading)| reading).collect();
        let now = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
        let change = tracker.read(&watch.lights, &readings, now).expect("the scale moved");
        tracker.sent(&change);
        let _ = app.send(crate::Message::Lights(change.snapshot));
        let (index, _) = REPEAT.face().unwrap();
        let value = app.session.values.get(repeat.0, index).unwrap();
        match value.face.as_ref().map(|face| &face.picture) {
            Some(FacePicture::Notes(picture)) => picture.notes_out[1].y - picture.notes_out[0].y,
            _ => panic!("a note picture"),
        }
    };
    let fifth = second(&mut app, 0);
    app.session
        .controller
        .set(select, param!(math::CONSTANT, "value"), 0.75)
        .unwrap();
    let tone = second(&mut app, 2);
    assert!(tone > 0.0 && fifth > tone, "a fifth, {fifth}, then a tone, {tone}");
}

/// Strum's tile in the example patch.
const STRUM_TILE: u32 = 7;

/// The example patch with Strum at 100%, under the pointer.
fn strum_at_full() -> crate::ui_test::Ui {
    use kudelma_ui_core::{Key, Modifiers, Point};
    let mut ui = crate::ui_test::Ui::open("harp-lute-and-guitar.ron");
    let at = strum_handle(&ui);
    let at = crate::faces::tests::on_screen(&mut ui, at);
    ui.move_to(at);
    let shortcut = Modifiers::platform_shortcut();
    ui.step(&[crate::ui_test::key_press(
        Key::Character('0'),
        shortcut,
        Some("0"),
        false,
    )]);
    // The shortcut key comes up, as on a keyboard: a drag with it held
    // would expose the parameter (panels.md, Expose by drag).
    ui.hold(Modifiers::NONE);
    ui.move_to(Point::new(at.x, at.y));
    assert_eq!(ui.canvas().camera.zoom, 1.0, "at 100%");
    ui
}

/// The centre of Strum's handle, in the patch's own units.
fn strum_handle(ui: &crate::ui_test::Ui) -> kudelma_ui_core::Point {
    let snapshot = ui.app().ui_snapshot();
    let tile = snapshot
        .tiles
        .iter()
        .find(|t| t.id == STRUM_TILE)
        .expect("Strum's tile");
    let face = tile.widgets.iter().find(|w| !w.handles.is_empty()).expect("its face");
    let handle = face.handles[0];
    kudelma_ui_core::Point::new(handle.x + handle.width / 2.0, handle.y + handle.height / 2.0)
}

/// Strum's Time.
fn strum_time(ui: &crate::ui_test::Ui) -> f32 {
    let graph = ui.app().session.controller.graph();
    graph.node(ModuleId(STRUM_TILE)).unwrap().params[STRUM.param_index("time").unwrap()]
}

/// Strum's picture on its tile.
fn strum_picture(ui: &crate::ui_test::Ui) -> NotesPicture {
    let (index, _) = STRUM.face().unwrap();
    let value = ui.app().session.values.get(STRUM_TILE, index).unwrap();
    match value.face.as_ref().map(|face| &face.picture) {
        Some(FacePicture::Notes(picture)) => picture.clone(),
        _ => panic!("a note picture"),
    }
}

/// An arrow on the face moves Time as the same arrow on its knob does, and
/// Shift finer (ADR-0055). The keys alone reach it.
#[test]
fn an_arrow_on_the_face_moves_time_as_on_its_knob() {
    use kudelma_ui_core::{Key, Modifiers};
    let (face, _) = STRUM.face().unwrap();
    let time = STRUM.param_index("time").unwrap();
    let knob = (0..STRUM.panel.widgets.len())
        .find(|&index| STRUM.panel.widgets[index].binds("time"))
        .unwrap();
    let moved = |widget: usize, key: Key, modifiers: Modifiers| {
        let mut ui = crate::ui_test::Ui::open("harp-lute-and-guitar.ron");
        ui.app_mut().session.selection = [STRUM_TILE].into_iter().collect();
        ui.app_mut().a11y.request_control(Some((STRUM_TILE, widget)));
        let _ = ui.redraw();
        let before = strum_time(&ui);
        ui.tap(key, modifiers);
        assert_ne!(strum_time(&ui), before, "widget {widget}, parameter {time}");
        strum_time(&ui)
    };
    for (key, modifiers) in [
        (Key::Right, Modifiers::NONE),
        (Key::Left, Modifiers::NONE),
        (Key::Right, Modifiers::SHIFT),
    ] {
        assert_eq!(moved(face, key, modifiers), moved(knob, key, modifiers));
    }
}

/// While a drag holds the handle the time axis keeps its length, even where
/// the notes run past it, and it follows them again once the drag ends.
#[test]
fn a_drag_keeps_the_axis_until_it_ends() {
    let mut ui = strum_at_full();
    let at = strum_handle(&ui);
    let at = crate::faces::tests::on_screen(&mut ui, at);
    let place = ui.app().session.positions[&STRUM_TILE];
    let (span, before) = (strum_picture(&ui).seconds, strum_time(&ui));
    ui.move_to(at);
    ui.press();
    for step in 1..=8_u8 {
        ui.move_to(kudelma_ui_core::Point::new(at.x + 12.0 * f32::from(step), at.y));
        assert_eq!(strum_picture(&ui).seconds, span, "step {step}");
    }
    assert!(strum_time(&ui) > before, "right makes Time longer");
    ui.release();
    let _ = ui.redraw();
    assert!(strum_picture(&ui).seconds > span, "a longer axis after the drag");
    assert_eq!(ui.app().session.positions[&STRUM_TILE], place, "the tile stays");
}

/// The Arpeggiator says its pattern, how many steps it takes before it
/// starts again, and its gate length. Its handle ends the first step.
#[test]
fn the_arpeggiator_says_its_pattern() {
    let line = |params: &[(&str, f32)]| shown(&ARPEGGIATOR, params).0.line;
    assert_eq!(
        line(&[("octaves", 2.0)]),
        "Arpeggiator, Up. 2 octaves, 6 steps. Gate length 50%."
    );
    assert_eq!(
        line(&[("pattern", 2.0)]),
        "Arpeggiator, Up and down. 1 octave, 4 steps. Gate length 50%."
    );
    assert_eq!(
        line(&[("pattern", 4.0), ("gate_length", 1.0)]),
        "Arpeggiator, Random. 1 octave, 3 steps. Gate length 100%. Random, seeded."
    );
    let (value, picture) = shown(&ARPEGGIATOR, &[("gate_length", 0.25)]);
    assert_eq!(picture.readout, "Example: 8 steps shown");
    assert_eq!(picture.span, "", "its axis is not time");
    let steps = picture.steps.expect("it counts steps");
    assert_eq!(steps.now, None);
    let keys_end = picture.notes_in[0].to.unwrap();
    assert!(keys_end < steps.divide && steps.divide < picture.notes_out[0].from);
    let handle = value.handles[0];
    assert!(handle.shown);
    assert_eq!(
        (Some(handle.x), handle.y),
        (picture.notes_out[0].to, picture.notes_out[0].y)
    );
}
