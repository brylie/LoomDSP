use super::*;
use kudelma_core::param;
use kudelma_modules::rand::CHANCE;

/// A new app with Chance added, its id, and the index of its face widget.
fn with_chance() -> (crate::App, ModuleId, usize) {
    let mut app = crate::tests::app();
    let id = app.session.controller.add_module(&CHANCE).unwrap();
    let widget = CHANCE
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .expect("a fork");
    (app, id, widget)
}

/// Readings in which the face read A's light, B's light, and the choice.
fn readings(id: ModuleId, widget: usize, [a, b, choice]: [f32; 3]) -> FaceReadings {
    let mut readings = FaceReadings::default();
    for (read, value) in [a, b, choice].into_iter().enumerate() {
        readings.reads.insert((id.0, widget, read), value);
    }
    readings
}

/// The fork's live part and its words for these reads.
fn live_and_words(app: &crate::App, id: ModuleId, widget: usize, reads: [f32; 3]) -> (LampsLive, String) {
    let node = app.session.controller.graph().node(id).unwrap();
    let face = node.descriptor.panel.widgets[widget].face_spec().unwrap();
    let live = live(id, widget, face, &readings(id, widget, reads));
    let words = live_words(node.descriptor, face, &live);
    (live, words)
}

/// The still words name the face, its mode, and the odds as the knob says
/// them on hover (module-faces.md, The fork form, Screen reader).
#[test]
fn the_still_words_name_the_mode_and_the_odds() {
    let (mut app, id, widget) = with_chance();
    let face = CHANCE.panel.widgets[widget].face_spec().unwrap();
    let node = app.session.controller.graph().node(id).unwrap();
    assert_eq!(value(&CHANCE, face, node).line, "Chance fork, Follow mode. 50% A.");
    let c = &mut app.session.controller;
    c.set(id, param!(CHANCE, "chance"), 0.7).unwrap();
    c.set(id, param!(CHANCE, "mode"), 1.0).unwrap();
    let node = app.session.controller.graph().node(id).unwrap();
    assert_eq!(value(&CHANCE, face, node).line, "Chance fork, Latch mode. 70% A.");
}

/// Its path leaves Trigger's row, runs on to A in the same row, and curves
/// to B's.
#[test]
fn the_path_joins_trigger_to_a_and_b() {
    let (app, id, widget) = with_chance();
    let face = CHANCE.panel.widgets[widget].face_spec().unwrap();
    let node = app.session.controller.graph().node(id).unwrap();
    assert_eq!(
        value(&CHANCE, face, node).picture,
        FacePicture::Fork(ForkPicture {
            rows: 2,
            straight: 0,
            turn: 1,
        })
    );
}

/// Each way takes its own light, fading in part, and the words name the
/// last choice, or say there is none yet.
#[test]
fn each_way_takes_its_light_and_the_words_name_the_last_choice() {
    let (app, id, widget) = with_chance();
    let (live, words) = live_and_words(&app, id, widget, [0.0, 0.0, 0.0]);
    assert_eq!((live.fills[..2].to_vec(), live.now), (vec![0.0, 0.0], None));
    assert_eq!(words, "No choice yet.");
    let (live, words) = live_and_words(&app, id, widget, [1.0, 0.0, 1.0]);
    assert_eq!((live.fills[..2].to_vec(), live.now), (vec![1.0, 0.0], Some(0)));
    assert_eq!(words, "Last choice: A.");
    // B fading after its gate fell: lit in part, and still the last choice.
    let (live, words) = live_and_words(&app, id, widget, [0.0, 0.4, 2.0]);
    assert_eq!(live.fills[..2].to_vec(), vec![0.0, 0.4]);
    assert_eq!(words, "Last choice: B.");
}

/// A reading that is no choice says none, and a light past its range is
/// held to it.
#[test]
fn a_bad_reading_shows_nothing_past_its_range() {
    let (app, id, widget) = with_chance();
    let (live, words) = live_and_words(&app, id, widget, [3.0, f32::NAN, 7.0]);
    assert_eq!(live.fills[..2].to_vec(), vec![1.0, 0.0]);
    assert_eq!(words, "No choice yet.");
}

/// On screen, the face watches A's and B's gates as fading lights and the
/// last choice as a readout compared exactly, so the choice steps from 2
/// to 0 and never passes through 1, "A" (module-faces.md, The fork form).
#[test]
fn the_ways_fade_and_the_choice_steps() {
    let (mut app, id, widget) = with_chance();
    app.commit();
    let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
        vec![id.0],
    )));
    let watch = app.watched_lights().expect("the face reads its displays");
    let of = |read: usize| {
        watch
            .lights
            .iter()
            .find(|entry| entry.light == (id.0, widget, read))
            .unwrap_or_else(|| panic!("read {read} watched"))
    };
    for way in [0, 1] {
        assert!(of(way).readout.is_none(), "way {way} fades as a gate lamp");
    }
    assert!(of(2).readout.is_some(), "the choice is compared exactly");
    assert!(of(2).playing, "under reduced motion the choice steps");
}
