//! Tests for how the taps face follows the tempo in Seconds mode: a
//! ramp moves its beat ticks on live frames, and a modulated tempo gives
//! the face the time the engine plays.

use super::*;

/// The Delay in Seconds mode under a tempo ramp, an LFO at 2 Hz on the
/// Transport's tempo, with the lights as the light thread sends them and a
/// live frame after each: each time its beat ticks move, in ms from the
/// start, over two seconds of frames 33 ms apart.
fn seconds_ramp_moves(reduced: bool) -> Vec<u64> {
    use crate::Message;
    let (mut app, delay) = delay_under_lfo(0.0, reduced);
    let c = &mut app.session.controller;
    let transport = c.transport_module().expect("the Transport");
    let lfo = c.add_module(&lfo::LFO).unwrap();
    c.set(lfo, param!(lfo::LFO, "rate"), 2.0).unwrap();
    c.assign(
        lfo,
        output!(lfo::LFO, "out"),
        transport,
        param!(transport::TRANSPORT, "tempo"),
        0.3,
    )
    .unwrap();
    app.commit();
    let index = delay_face_index();
    let beats = |app: &crate::App| {
        let face = app.session.values.get(delay.0, index).and_then(|v| v.face.clone());
        let kudelma_canvas::FacePicture::Taps(picture) = face.expect("the face").picture else {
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
    let lfo = c.add_module(&lfo::LFO).unwrap();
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
        .assign(
            lfo,
            output!(lfo::LFO, "out"),
            transport,
            param!(transport::TRANSPORT, "tempo"),
            0.3,
        )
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
        .set(transport, param!(transport::TRANSPORT, "tempo"), 130.0)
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
    let at = |bpm: f64| kudelma_core::Tempo { bpm, ..start };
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
    let time = param_index!(DELAY, "time");
    app.session.controller.set_param(delay, time, 0.5).unwrap();
    fill(&mut app, at(130.0), Some(at(125.0)));
    assert_ne!(
        app.session.values.steady_generation(),
        steady,
        "an edit during the ramp is steady"
    );
}

/// The face reads the Transport's `beat_unit` as its choice's index, as the
/// engine does: the default is 4/4, four quarter notes in a bar, and 6 over
/// index 3 is 6/8, three, so "1 bar" means the bar the Delay plays.
#[test]
fn the_face_reads_the_transports_signature_as_the_engine_does() {
    let (mut app, _) = delay_under_lfo(0.0, false);
    let quarters = |app: &crate::App| crate::scene::edited_tempo(&app.session.controller).quarters_per_bar;
    assert_eq!(quarters(&app), 4.0, "4/4 by default");
    let c = &mut app.session.controller;
    let transport = c.transport_module().expect("the Transport");
    c.set(transport, param!(transport::TRANSPORT, "beats"), 6.0).unwrap();
    c.set(transport, param!(transport::TRANSPORT, "beat_unit"), 3.0)
        .unwrap();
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
    let constant = c.add_module(&math::CONSTANT).unwrap();
    c.set(constant, param!(math::CONSTANT, "value"), 0.5).unwrap();
    c.set(delay, param!(fx::delay::DELAY, "time_mode"), 1.0).unwrap();
    c.assign(
        constant,
        output!(math::CONSTANT, "out"),
        transport,
        param!(transport::TRANSPORT, "tempo"),
        0.4,
    )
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
    let said = kudelma_core::seconds_text(f64::from(time_now), None);
    assert!(words.ends_with(&said), "{words} against the engine's {said}");
}
