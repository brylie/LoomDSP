//! A body face's words and picture (module-faces.md, The body form).

use super::*;
use crate::faces::tests::one;
use kudelma_core::{ModuleDescriptor, ParamKey, param};
use kudelma_modules::acoustic::{BARS, BELLS, BOWED_STRING, PLUCKED_STRING, SHAKER, STRING_SECTION};

/// What the face of Bars says and draws for instrument `index`.
fn shown(index: f32, now: BodyNow, voices: u32) -> FaceValue {
    shown_on(&BARS, param!(BARS, "instrument"), index, now, voices)
}

/// What the face of Bells says and draws for instrument `index`.
fn shown_bell(index: f32) -> FaceValue {
    shown_on(&BELLS, param!(BELLS, "instrument"), index, BodyNow::default(), 1)
}

/// The same on the face of `module`, whose instruments are `list`, with its live words.
fn shown_on(module: &'static ModuleDescriptor, list: ParamKey, index: f32, now: BodyNow, voices: u32) -> FaceValue {
    let (mut controller, id) = one(module);
    controller.set(id, list, index).unwrap();
    let face = module.face().expect("a face").1;
    let node = controller.graph().node(id).unwrap();
    let mut value = value(module, face, node);
    let words = live_words(&corner(face, node, now), voices);
    value.line = value.parts.iter().cloned().chain(words).collect::<Vec<_>>().join(" ");
    value
}

/// The spoken line: its stable name first, then the place, the ring time,
/// and which voice it is.
#[test]
fn the_line_reads_in_order() {
    let rest = shown(0.0, BodyNow::default(), 1);
    assert_eq!(rest.line, "Bars body, Marimba instrument. Position 84%.");
    let now = BodyNow {
        swing: 0.4,
        rings: 0.72,
        ..BodyNow::default()
    };
    let rings = shown(0.0, now, 4);
    assert!(
        rings
            .line
            .starts_with("Bars body, Marimba instrument. Position 84%. Rings 720 ms."),
        "{}",
        rings.line
    );
    assert!(rings.line.ends_with(super::super::VOICE_ONE), "{}", rings.line);
}

/// An instrument struck in one place has no handle and does not name one.
#[test]
fn a_kalimba_has_no_place() {
    let value = shown(5.0, BodyNow::default(), 1);
    assert!(!value.handles[0].shown);
    assert!(!value.line.contains("Position"), "{}", value.line);
}

/// A bell's line names it, then its Beats with the rate one hears where the
/// two differ, and the tube says its note stands where no tone is
/// (module-faces.md, The bells form, The words).
#[test]
fn a_bell_says_how_fast_it_beats() {
    let tube = shown_bell(0.0);
    assert_eq!(
        tube.line,
        "Bells body, Tubular bells instrument. Beats 1.00 Hz. The slowest pair beats 1.4 times a second. \
         The note stands where no tone is.",
    );
    assert_eq!(
        tube.readouts,
        [(
            "Beats".to_string(),
            "1.00 Hz. The slowest pair beats 1.4 times a second".to_string()
        )]
    );
    let bowl = shown_bell(1.0);
    assert_eq!(bowl.line, "Bells body, Singing bowl instrument. Beats 1.00 Hz.");
    assert!(!value_of_bars().line.contains("Beats"));
}

/// The Bars face, which has no tones.
fn value_of_bars() -> FaceValue {
    shown(0.0, BodyNow::default(), 1)
}

/// On both bells, the value a drag's track gives at any place across the beat
/// line puts the dot back at that place, so it stays under the pointer; a place
/// whose rate is past the knob's range holds the knob at its end
/// (module-faces.md, The bells form, The handle).
#[test]
fn the_beats_dot_stays_under_the_pointer() {
    let beats = param!(BELLS, "beats");
    let spec = &BELLS.params[BELLS.param_index("beats").unwrap()];
    for instrument in [0.0, 1.0] {
        let track = shown_bell(instrument).tracks.remove(0);
        let mut followed = 0;
        for (step, &position) in track.iter().enumerate() {
            let x = step as f32 / (track.len() - 1) as f32;
            if !position.is_finite() {
                assert!(x > 0.99 || x < 0.38, "{instrument}: no value at {x}");
                continue;
            }
            let value = spec.denormalize(position);
            if value <= spec.min + 1e-4 || value >= spec.max - 1e-4 {
                continue;
            }
            let (mut controller, id) = one(&BELLS);
            controller.set(id, param!(BELLS, "instrument"), instrument).unwrap();
            controller.set(id, beats, value).unwrap();
            let face = BELLS.face().unwrap().1;
            let place = super::value(&BELLS, face, controller.graph().node(id).unwrap()).handles[0];
            assert!((place.x - x).abs() < 1e-3, "{instrument}: {x} came back at {}", place.x);
            followed += 1;
        }
        assert!(followed > 120, "{instrument}: only {followed} places follow");
    }
}

/// On every drum, the value a drag's track gives at a place across the skin
/// puts the dot back at that place, so it stays under the pointer; past the
/// middle it holds the knob at its end (module-faces.md, The body form, The
/// place it is struck).
#[test]
fn a_drums_dot_stays_under_the_pointer() {
    use kudelma_modules::acoustic::DRUM;
    let (instrument, position) = (param!(DRUM, "instrument"), param!(DRUM, "position"));
    let spec = &DRUM.params[kudelma_core::param_index!(DRUM, "position")];
    let face = DRUM.face().unwrap().1;
    for kind in 0..spec_choices(&DRUM, "instrument") {
        let (mut controller, id) = one(&DRUM);
        controller.set(id, instrument, kind as f32).unwrap();
        let track = value(&DRUM, face, controller.graph().node(id).unwrap())
            .tracks
            .remove(0);
        let mut followed = 0;
        for (step, &at) in track.iter().enumerate() {
            let x = step as f32 / (track.len() - 1) as f32;
            if x >= 0.5 {
                assert_eq!(at, 1.0, "{kind}: past the middle at {x}");
                continue;
            }
            controller.set(id, position, spec.denormalize(at)).unwrap();
            let place = value(&DRUM, face, controller.graph().node(id).unwrap()).handles[0];
            assert!((place.x - x).abs() < 1e-3, "{kind}: {x} came back at {}", place.x);
            followed += 1;
        }
        assert!(followed > 120, "{kind}: only {followed} places follow");
    }
}

/// How many choices parameter `name` of `module` has.
fn spec_choices(module: &ModuleDescriptor, name: &str) -> usize {
    let spec = module
        .params
        .iter()
        .find(|spec| spec.name == name)
        .expect("the parameter");
    spec.options.choices.len()
}

/// Each instrument draws what it is.
#[test]
fn each_instrument_has_its_shape() {
    use kudelma_canvas::BodyShape::{Bar, Bowl, Tine, Tube};
    for (index, shape) in [Bar, Bar, Bar, Bar, Bar, Tine].into_iter().enumerate() {
        let FacePicture::Body(picture) = shown(index as f32, BodyNow::default(), 1).picture else {
            panic!("not a body");
        };
        assert_eq!(picture.shape, shape, "bars {index}");
    }
    for (index, shape) in [Tube, Bowl].into_iter().enumerate() {
        let FacePicture::Body(picture) = shown_bell(index as f32).picture else {
            panic!("not a body");
        };
        assert_eq!(picture.shape, shape, "bells {index}");
    }
}

/// The tile the tests show, and its face's widget.
const SHOWN: (u32, usize) = (crate::module_view::MODULE, 0);

/// `patch` in the app, with motion, and only the module's tile on screen.
fn opened(patch: kudelma_patch::Patch) -> crate::App {
    opened_with(patch, crate::preferences::ReducedMotion::Off)
}

/// `patch` in the app with motion as `motion` says, and only the module's
/// tile on screen.
fn opened_with(patch: kudelma_patch::Patch, motion: crate::preferences::ReducedMotion) -> crate::App {
    let mut app = crate::module_sheet::open(patch, motion).unwrap();
    app.clock = crate::clock::Clock::stepped(std::time::Instant::now());
    let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
        vec![SHOWN.0],
    )));
    app
}

/// One frame of 33 ms: the engine plays, the light thread's `tracker` reads the face's
/// values as it does, and what changed reaches the app. Gives how the body moves.
fn frame(app: &mut crate::App, tracker: &mut crate::lights::Tracker) -> kudelma_canvas::BodyLive {
    app.process(1584);
    let watch = app.watched_lights().expect("the face's reads");
    let readings: Vec<f32> = watch.read().iter().map(|&(_, reading)| reading).collect();
    if let Some(change) = tracker.read(&watch.lights, &readings, app.clock.now()) {
        tracker.sent(&change);
        let _ = app.send(crate::Message::Lights(change.snapshot));
    }
    app.clock.advance(std::time::Duration::from_millis(33));
    app.session
        .values
        .body_live(SHOWN.0, SHOWN.1)
        .cloned()
        .unwrap_or_default()
}

/// A note struck in the app reaches the face: the body swings, and the ring time is
/// told. Neither builds the canvas's controls again, also while each note has another
/// pitch, and so another ring time.
#[test]
fn a_note_moves_the_body() {
    let (module, widget) = SHOWN;
    for descriptor in [&BARS, &BELLS, &PLUCKED_STRING] {
        let mut app = opened(crate::module_view::driven(descriptor));
        let mut tracker = crate::lights::Tracker::default();
        for _ in 0..4 {
            frame(&mut app, &mut tracker);
        }
        let before = app.session.values.generation();
        let mut told = std::collections::BTreeSet::new();
        let mut highest = 0.0f32;
        for _ in 0..60 {
            let live = frame(&mut app, &mut tracker);
            assert!((0.0..=1.0).contains(&live.swing), "{}", live.swing);
            highest = highest.max(live.swing);
            let text = app.session.values.face_text(module, widget).expect("a description");
            assert!(text.contains(&format!("{}.", live.corner)), "{text}");
            assert!(app.face_line(module, widget).unwrap().contains(&live.corner));
            told.insert(live.corner);
        }
        assert!(highest > 0.1, "{}: {highest}", descriptor.id);
        assert!(told.len() > 1, "{}: one ring time, {told:?}", descriptor.id);
        assert!(told.iter().all(|words| words.starts_with("Rings ")), "{told:?}");
        assert_eq!(app.session.values.generation(), before, "{}", descriptor.id);
    }
}

/// Beads that have settled are at rest on the face, though the last swing that the
/// light thread sends is a little above 0.
#[test]
fn settled_beads_are_at_rest() {
    let mut patch = crate::module_view::hollow(&SHAKER);
    crate::module_view::sources::hold(&mut patch, "gate", 1.0);
    let mut app = opened(patch);
    let mut tracker = crate::lights::Tracker::default();
    let swings: Vec<f32> = (0..90).map(|_| frame(&mut app, &mut tracker).swing).collect();
    assert!(swings.iter().any(|&swing| swing > 0.1), "the beads never flew");
    let sent = app.session.lights[&(SHOWN.0, SHOWN.1, 0)];
    assert!(sent > 0.0, "the last swing sent is 0, so this tests nothing");
    assert_eq!(swings.last(), Some(&0.0));
}

/// A body has a row for its readout only while it shows a handle: a shaker has
/// one, for Size, and a kalimba, which is plucked in one place, has none, nor a
/// bell.
#[test]
fn only_a_handle_has_a_readout_row() {
    let rows = |module: &'static ModuleDescriptor, instrument: f32| {
        let (_, face) = module.face().expect("a face");
        let mut values: Vec<f32> = module.params.iter().map(|spec| spec.default).collect();
        values[module.param_index("instrument").expect("a list")] = instrument;
        crate::faces::view(module, face, 12, 6, &values).readout_rows
    };
    assert_eq!(rows(&SHAKER, 0.0), 1, "a shaker's Size");
    assert_eq!(rows(&kudelma_modules::acoustic::CYMBAL, 0.0), 1, "a hi-hat's Pedal");
    assert_eq!(rows(&BARS, 0.0), 1, "a marimba");
    assert_eq!(rows(&BARS, 5.0), 0, "a kalimba");
    assert_eq!(rows(&BELLS, 0.0), 0, "tubular bells");
    assert_eq!(rows(&BELLS, 1.0), 0, "a singing bowl");
}

/// A shaker tells how long its beads take to settle.
#[test]
fn the_word_before_the_time_suits_the_instrument() {
    let list = param!(SHAKER, "instrument");
    let line = |index: f32, rings: f32| {
        let now = BodyNow {
            rings,
            ..BodyNow::default()
        };
        shown_on(&SHAKER, list, index, now, 1).line
    };
    let shaken = line(0.0, 0.14);
    assert!(shaken.contains("Settles 140 ms."), "{shaken}");
}

/// A bowed string tells how long its bow lasts, and one word when that matters
/// more; a section tells how many play.
#[test]
fn a_bowed_string_says_what_matters() {
    let now = BodyNow {
        rings: 3.2,
        ..BodyNow::default()
    };
    let one = shown_on(&BOWED_STRING, param!(BOWED_STRING, "instrument"), 1.0, now, 1);
    assert_eq!(
        one.line,
        "Bowed String body, Viola instrument. Position 10%. Bow 3.2 s."
    );
    let hard = shown_on(&BOWED_STRING, param!(BOWED_STRING, "weight"), 1.2, now, 1);
    assert!(hard.line.ends_with("Growls."), "{}", hard.line);
    let many = shown_on(&STRING_SECTION, param!(STRING_SECTION, "players"), 5.0, now, 1);
    assert!(many.line.ends_with("12 players."), "{}", many.line);
}

/// With motion reduced, a bell's stems step: the swing they grow by changes at
/// most once in each 250 ms, and still changes while it rings (module-faces.md, The
/// bells form, Reduced motion).
#[test]
fn a_bells_stems_step_with_reduced_motion() {
    let mut app = opened_with(
        crate::module_view::driven(&BELLS),
        crate::preferences::ReducedMotion::On,
    );
    let mut tracker = crate::lights::Tracker::default();
    let mut changes = Vec::new();
    let mut last = None;
    for n in 0..90_u64 {
        let swing = frame(&mut app, &mut tracker).swing;
        if last != Some(swing) {
            changes.push(n * 33);
            last = Some(swing);
        }
    }
    assert!(changes.len() > 2, "{changes:?}");
    // The steps fall on a grid of 250 ms, so each slot of the grid has one
    // change at most, at the first frame in it.
    let slots: Vec<u64> = changes.iter().map(|ms| ms / 250).collect();
    assert!(slots.windows(2).all(|pair| pair[0] < pair[1]), "{changes:?}");
}

/// With motion reduced, a plucked string's bend holds one middle depth while
/// it sounds and goes straight when it ends: nothing between, so it does
/// not move with the sound (module-faces.md, The body form, Reduced motion).
#[test]
fn a_plucked_bend_holds_still_with_reduced_motion() {
    let mut app = opened_with(
        crate::module_view::driven(&PLUCKED_STRING),
        crate::preferences::ReducedMotion::On,
    );
    let mut tracker = crate::lights::Tracker::default();
    let swings: Vec<f32> = (0..90).map(|_| frame(&mut app, &mut tracker).swing).collect();
    assert!(swings.iter().all(|&swing| swing == 0.0 || swing == 0.5), "{swings:?}");
    assert!(swings.contains(&0.5), "it sounds: {swings:?}");
    let mut moving = opened(crate::module_view::driven(&PLUCKED_STRING));
    let mut tracker = crate::lights::Tracker::default();
    let mut heard: Vec<f32> = (0..90).map(|_| frame(&mut moving, &mut tracker).swing).collect();
    heard.dedup();
    assert!(heard.len() > 3, "with motion it follows the sound: {heard:?}");
}

/// Bells, with an LFO at `rate` Hz on its Beats, or none at 0, and motion
/// reduced or not: the app, the module, and its face's widget.
fn bells_under_lfo(rate: f32, reduced: bool) -> (crate::App, kudelma_core::ModuleId, usize) {
    bells_lfo_on("beats", rate, reduced)
}

/// As [`bells_under_lfo`], with the LFO on parameter `param`.
fn bells_lfo_on(param: &str, rate: f32, reduced: bool) -> (crate::App, kudelma_core::ModuleId, usize) {
    use crate::Message;
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(std::time::Instant::now());
    let c = &mut app.session.controller;
    let bells = c.add_module(&BELLS).unwrap();
    if rate > 0.0 {
        let lfo = c.add_module(&kudelma_modules::lfo::LFO).unwrap();
        c.set(lfo, param!(kudelma_modules::lfo::LFO, "rate"), rate).unwrap();
        c.add_assignment_named(lfo, "out", bells, param, 0.3).unwrap();
    }
    app.commit();
    if reduced {
        let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
            crate::preferences::ReducedMotion::On,
        )));
    }
    let _ = app.send(Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(vec![
        bells.0,
    ])));
    let widget = BELLS
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .unwrap();
    (app, bells, widget)
}

/// The played rate the face's overlay draws, on each of `frames` frames of 33
/// ms, with a live frame each, as the window runs them.
fn played_over(app: &mut crate::App, (id, widget): (kudelma_core::ModuleId, usize), frames: u64) -> Vec<Option<f32>> {
    let mut tracker = crate::lights::Tracker::default();
    (0..frames)
        .map(|_| {
            app.process(1_584);
            if let Some(watch) = app.watched_lights() {
                let readings: Vec<f32> = watch.read().iter().map(|&(_, r)| r).collect();
                if let Some(change) = tracker.read(&watch.lights, &readings, app.clock.now()) {
                    tracker.sent(&change);
                    let _ = app.send(crate::Message::Lights(change.snapshot));
                }
            }
            let _ = app.send(crate::Message::LiveFrame);
            app.clock.advance(std::time::Duration::from_millis(33));
            app.session.values.body_live(id.0, widget).and_then(|live| live.played)
        })
        .collect()
}

/// While an LFO moves a bell's Beats, the overlay has the played rate to draw
/// dashed, and it moves; with nothing on Beats there is none; and the face's
/// picture stays as it was, so its tile is not built again (module-faces.md, The bells form, The beat).
#[test]
fn a_modulated_beats_draws_its_played_line() {
    let (mut still, id, widget) = bells_under_lfo(0.0, false);
    assert!(played_over(&mut still, (id, widget), 20).iter().all(Option::is_none));
    let (mut app, id, widget) = bells_under_lfo(2.0, false);
    let _ = played_over(&mut app, (id, widget), 4);
    let face = |app: &crate::App| app.session.values.get(id.0, widget).and_then(|v| v.face.clone());
    let before = face(&app);
    let played = played_over(&mut app, (id, widget), 40);
    assert!(played.iter().any(Option::is_some), "{played:?}");
    let mut moves: Vec<f32> = played.iter().flatten().copied().collect();
    moves.dedup();
    assert!(moves.len() > 10, "it moves with the LFO: {moves:?}");
    assert!(
        moves
            .iter()
            .all(|&hz| (0.0..).contains(&hz) && hz < 4.0 * 2f32.sqrt() + 1e-3),
        "{moves:?}"
    );
    // The face's picture stays as it was, so its tile is not built again:
    // the played line is a live value, which the overlay draws.
    assert!(before.is_some());
    assert_eq!(face(&app), before, "the picture stays");
}

/// With motion reduced, the played line steps: it changes at most once in
/// each 250 ms (module-faces.md, The bells form, Reduced motion).
#[test]
fn a_played_line_steps_with_reduced_motion() {
    let (mut app, id, widget) = bells_under_lfo(2.0, true);
    let played = played_over(&mut app, (id, widget), 90);
    let mut changes = Vec::new();
    let mut last = None;
    for (n, now) in played.iter().enumerate() {
        if now.is_some() && *now != last {
            changes.push(n as u64 * 33);
        }
        last = *now;
    }
    assert!(changes.len() > 2, "{changes:?}");
    let slots: Vec<u64> = changes.iter().map(|ms| ms / 250).collect();
    assert!(slots.windows(2).all(|pair| pair[0] < pair[1]), "{changes:?}");
}

/// The played line goes when its assignment is turned off, and an LFO on
/// another control than Beats draws none (module-faces.md, The bells form,
/// The beat).
#[test]
fn a_played_line_goes_with_its_assignment() {
    let (mut app, id, widget) = bells_under_lfo(2.0, false);
    assert!(played_over(&mut app, (id, widget), 20).iter().any(Option::is_some));
    let (assignment, _) = app
        .session
        .controller
        .graph()
        .assignments()
        .next()
        .expect("the LFO's assignment");
    app.session
        .controller
        .set_assignment_enabled(assignment, false)
        .unwrap();
    app.commit();
    let after = played_over(&mut app, (id, widget), 20);
    assert!(after.iter().skip(2).all(Option::is_none), "{after:?}");
    let (mut ring, id, widget) = bells_lfo_on("ring", 2.0, false);
    assert!(played_over(&mut ring, (id, widget), 20).iter().all(Option::is_none));
}

/// A bell's whole spoken line, in the body form's order: the name, the
/// handle's words, then the live ones (module-faces.md, The bells form).
#[test]
fn a_bells_line_says_its_beat_then_how_long_it_rings() {
    let (mut app, id, widget) = bells_under_lfo(0.0, false);
    let _ = played_over(&mut app, (id, widget), 8);
    let line = app.face_line(id.0, widget).expect("the face's line");
    let beats = line.find("Beats 1.00 Hz.").expect("Beats");
    let tick = line.find("The note stands where no tone is.").expect("the tick");
    let rings = line.find("Rings").expect("Rings");
    assert!(line.starts_with("Bells body, Tubular bells instrument."), "{line}");
    assert!(beats < tick && tick < rings, "{line}");
}

/// A modulated Size gives the shell the size it plays, while the set size
/// stays the handle's; with the played Size at the knob's, or on a drum,
/// there is none (module-faces.md, The body form, A shaken shell).
#[test]
fn a_shell_plays_at_its_modulated_size() {
    use kudelma_modules::acoustic::DRUM;
    let (controller, id) = one(&SHAKER);
    let node = controller.graph().node(id).unwrap();
    let face = SHAKER.face().unwrap().1;
    let size = kudelma_core::param_index!(SHAKER, "size");
    let mut live = node.params.clone();
    assert_eq!(played_size(face, node, &live), None, "at the knob's Size");
    live[size] = 1.6;
    assert_eq!(played_size(face, node, &live), Some(100));
    live[size] = 0.6;
    assert_eq!(played_size(face, node, &live), Some(55));
    let (controller, id) = one(&DRUM);
    let node = controller.graph().node(id).unwrap();
    assert_eq!(played_size(DRUM.face().unwrap().1, node, &node.params), None);
}

/// A hi-hat's readout names Pedal's ends, its handle falls, and a cable in
/// Pedal hides the handle and empties the readout, while the row stays
/// (module-faces.md, The body form, Two plates).
#[test]
fn a_hi_hats_pedal_says_its_ends_and_hides_under_a_cable() {
    use kudelma_modules::acoustic::CYMBAL;
    let face = CYMBAL.face().unwrap().1;
    let pedal = param!(CYMBAL, "pedal");
    let (mut controller, id) = one(&CYMBAL);
    // Just inside an end, where the number reads as the end, the end is named.
    for (at, said) in [
        (1.0, "100%  Closed"),
        (0.999, "100%  Closed"),
        (0.7, "70%"),
        (0.001, "0%  Open"),
        (0.0, "0%  Open"),
    ] {
        controller.set(id, pedal, at).unwrap();
        let shown = value(&CYMBAL, face, controller.graph().node(id).unwrap());
        assert_eq!(shown.readouts, vec![("Pedal".to_string(), said.to_string())]);
        assert_eq!(shown.falls, vec![true]);
        assert!(shown.handles[0].shown);
    }
    let node = controller.graph().node(id).unwrap();
    let cabled = value_fed(&CYMBAL, face, node, &|input| input == "pedal");
    assert!(!cabled.handles[0].shown, "a handle under a cable");
    assert_eq!(cabled.readouts, vec![(String::new(), String::new())]);
    assert!(!cabled.line.contains("Pedal"), "{}", cabled.line);
    let values: Vec<f32> = CYMBAL.params.iter().map(|spec| spec.default).collect();
    assert_eq!(
        crate::faces::view(&CYMBAL, face, 15, 6, &values).readout_rows,
        1,
        "the row stays"
    );
}

/// In the app, a cable into a hi-hat's Pedal hides its handle, empties its
/// readout and drops Pedal from the spoken line; taken out, the handle is back
/// (module-faces.md, The body form, Two plates).
#[test]
fn a_cable_in_pedal_hides_the_hi_hats_handle() {
    use kudelma_modules::acoustic::CYMBAL;
    let mut app = crate::tests::app();
    let c = &mut app.session.controller;
    let cymbal = c.add_module(&CYMBAL).unwrap();
    let lfo = c.add_module(&kudelma_modules::lfo::LFO).unwrap();
    app.commit();
    let widget = CYMBAL
        .panel
        .widgets
        .iter()
        .position(|w| w.face_spec().is_some())
        .unwrap();
    let face = |app: &mut crate::App| {
        let _ = app.send(crate::Message::Canvas(kudelma_canvas::CanvasEvent::VisibleDisplays(
            vec![cymbal.0],
        )));
        app.process(64);
        app.session
            .values
            .get(cymbal.0, widget)
            .and_then(|v| v.face.clone())
            .expect("a face")
    };
    let free = face(&mut app);
    assert!(free.handles[0].shown);
    assert_eq!(free.readouts[0].0, "Pedal");
    assert!(!free.tracks[0].is_empty(), "the plate follows the pointer");
    app.session
        .controller
        .connect_named(lfo, "out", cymbal, "pedal")
        .unwrap();
    app.commit();
    let cabled = face(&mut app);
    assert!(!cabled.handles[0].shown, "a handle under a cable");
    assert_eq!(
        cabled.readouts,
        vec![(String::new(), String::new())],
        "the row stays, empty"
    );
    assert!(!cabled.line.contains("Pedal"), "{}", cabled.line);
    let pedal = kudelma_core::InputRef {
        module: cymbal,
        port: kudelma_core::input_index!(CYMBAL, "pedal"),
    };
    app.session.controller.disconnect(pedal).unwrap();
    app.commit();
    assert!(face(&mut app).handles[0].shown, "out again, the handle is back");
}

/// A hi-hat's track reads up the plot: the top plate's height at a Pedal gives
/// that Pedal back, so the plate stays under the pointer.
#[test]
fn a_hi_hats_plate_stays_under_the_pointer() {
    use kudelma_modules::acoustic::CYMBAL;
    let face = CYMBAL.face().unwrap().1;
    let (controller, id) = one(&CYMBAL);
    let shown = value(&CYMBAL, face, controller.graph().node(id).unwrap());
    let track = &shown.tracks[0];
    for pedal in [0.1f32, 0.3, 0.7, 0.9] {
        let height = kudelma_canvas::body_handle_place(kudelma_canvas::BodyShape::Plates { gap: 0 }, pedal, true).y;
        // The track's knob position nearest that height, as a drag reads it.
        let got = track[(height * (track.len() - 1) as f32).round() as usize];
        assert!((got - pedal).abs() < 0.01, "Pedal {pedal}: {got}");
    }
}
