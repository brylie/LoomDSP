//! Tests for the live curve (module-faces.md, The live curve).

use super::super::tests::{TEMPO, one};
use super::*;
use crate::Message;
use kudelma_canvas::CanvasEvent;
use kudelma_core::{ModuleId, input, output, param, param_index};
use kudelma_modules::{eq, filter, lfo, math};

/// An app with `target` moved by nothing yet, a constant, and an LFO.
fn app_with(target: &'static ModuleDescriptor) -> (crate::App, [ModuleId; 3]) {
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let c = &mut app.session.controller;
    let target = c.add_module(target).unwrap();
    let constant = c.add_module(&math::CONSTANT).unwrap();
    let lfo = c.add_module(&lfo::LFO).unwrap();
    app.commit();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![target.0])));
    (app, [target, constant, lfo])
}

/// Plays a little and takes the display values the app watches.
fn play_and_read(app: &mut crate::App) {
    app.process(9_600);
    let lights = app.watched_lights().expect("the face's reads").read();
    let _ = app.send(Message::Lights(lights));
}

/// The highest point of a line, as a frequency.
fn top_hz(points: &[[f32; 2]]) -> f32 {
    place_hz(
        points
            .iter()
            .copied()
            .reduce(|a, b| if b[1] > a[1] { b } else { a })
            .unwrap()[0],
    )
}

/// With full motion a cable into Multimode Filter's cutoff draws the curve at the cutoff
/// in use, dashed, in place of the band, and the sentence stays; with the
/// cable gone the live curve goes at once.
#[test]
fn a_cable_draws_the_curve_in_use_and_no_band() {
    let (mut app, [svf, constant, _]) = app_with(&filter::SVF);
    let c = &mut app.session.controller;
    c.set(svf, param!(filter::SVF, "resonance"), 0.8).unwrap();
    c.set(constant, param!(math::CONSTANT, "value"), 0.1).unwrap();
    app.commit();
    play_and_read(&mut app);
    assert!(app.session.values.live_curves(svf.0, 0).is_empty(), "nothing moves it");
    let cable = app
        .session
        .controller
        .connect_ports(
            constant,
            output!(math::CONSTANT, "out"),
            svf,
            input!(filter::SVF, "cutoff"),
        )
        .unwrap();
    let _ = cable;
    app.commit();
    play_and_read(&mut app);
    let curves = app.session.values.live_curves(svf.0, 0);
    assert_eq!(curves.len(), 1, "one line for the one curve drawn");
    let hz = top_hz(&curves[0]);
    assert!((hz / 2_000.0 - 1.0).abs() < 0.05, "it peaks at 2 kHz, not {hz} Hz");
    assert_eq!(app.session.values.band(svf.0, 0, "cutoff"), None, "no band");
    let words = app.session.values.face_text(svf.0, 0).unwrap();
    assert!(words.contains("Cutoff input moves the cutoff"), "{words}");

    app.session.controller.remove_module(constant).unwrap();
    app.commit();
    play_and_read(&mut app);
    app.refresh_values();
    assert!(
        app.session.values.live_curves(svf.0, 0).is_empty(),
        "no cable, no curve"
    );
}

/// A cable into Comb Filter's Feedback moves its live curve: from 90% to
/// -90% the first peak goes an octave down.
#[test]
fn a_cable_into_the_combs_feedback_moves_its_live_curve() {
    let (mut app, [comb, constant, _]) = app_with(&filter::comb::COMB);
    let c = &mut app.session.controller;
    c.set(comb, param!(filter::comb::COMB, "frequency"), 1_000.0).unwrap();
    c.set(constant, param!(math::CONSTANT, "value"), -1.0).unwrap();
    c.connect_ports(
        constant,
        output!(math::CONSTANT, "out"),
        comb,
        input!(filter::comb::COMB, "feedback"),
    )
    .unwrap();
    app.commit();
    play_and_read(&mut app);
    let curves = app.session.values.live_curves(comb.0, 0);
    assert_eq!(curves.len(), 1);
    let solid = &app.session.values.get(comb.0, 0).unwrap().face.as_ref().unwrap().curves[0];
    let at = axis_position(500.0);
    // At 90% there is a floor at 500 Hz; at -10% there is a low peak.
    assert!(height_at(&curves[0], at) > height_at(&solid.points, at) + 0.05);
}

/// A response is moved only where the values in use changed it: Crossover's
/// low split moves Low and Mid, and leaves High.
#[test]
fn only_the_outputs_a_value_reaches_are_moved() {
    let (controller, crossover) = one(&filter::CROSSOVER);
    let node = controller.graph().node(crossover).unwrap();
    let d = node.descriptor;
    let face = d.face().unwrap().1;
    let solid = value(d, face, node, 48_000.0, TEMPO, &|_| false).curves;
    let mut params = node.params.clone();
    let still = live_curves(d, face, &solid, &params, 48_000.0, &|_| false);
    assert!(still.iter().all(|curve| !curve.moved), "the knobs' values move nothing");
    params[param_index!(filter::CROSSOVER, "low_split")] *= 0.5;
    let moved: Vec<bool> = live_curves(d, face, &solid, &params, 48_000.0, &|_| false)
        .iter()
        .map(|curve| curve.moved)
        .collect();
    assert_eq!(moved, [true, true, false]);
}

/// With two outputs in use, Multimode Filter marks the cutoff in use with one line and
/// draws no live curve; back to one output, it draws the curve again.
#[test]
fn several_outputs_share_one_live_mark() {
    let (mut app, [svf, constant, _]) = app_with(&filter::SVF);
    let c = &mut app.session.controller;
    c.set(constant, param!(math::CONSTANT, "value"), 0.1).unwrap();
    c.connect_ports(
        constant,
        output!(math::CONSTANT, "out"),
        svf,
        input!(filter::SVF, "cutoff"),
    )
    .unwrap();
    let mut outs = Vec::new();
    for port in [output!(filter::SVF, "low_pass"), output!(filter::SVF, "band_pass")] {
        let out = c.add_module(&kudelma_modules::io::AUDIO_OUT).unwrap();
        c.connect_ports(svf, port, out, input!(kudelma_modules::io::AUDIO_OUT, "in"))
            .unwrap();
        outs.push(out);
    }
    app.commit();
    play_and_read(&mut app);
    let marks = app.session.values.live_marks(svf.0, 0);
    assert_eq!(marks.len(), 1, "one mark for both outputs");
    let hz = place_hz(marks[0]);
    assert!((hz / 2_000.0 - 1.0).abs() < 0.01, "at 2 kHz, not {hz} Hz");
    assert!(app.session.values.live_curves(svf.0, 0).is_empty(), "and no curve");

    app.session.controller.remove_module(outs[1]).unwrap();
    app.commit();
    play_and_read(&mut app);
    assert!(app.session.values.live_marks(svf.0, 0).is_empty());
    assert_eq!(app.session.values.live_curves(svf.0, 0).len(), 1);
}

/// Crossover marks each split on its own, from 2 px away, and a knob over
/// the module's ceiling is no move.
#[test]
fn a_mark_shows_from_two_px_away() {
    let d = &filter::CROSSOVER;
    let face = d.face().unwrap().1;
    let knobs: Vec<f32> = d.params.iter().map(|param| param.default).collect();
    let [low, high] = [
        param_index!(filter::CROSSOVER, "low_split"),
        param_index!(filter::CROSSOVER, "high_split"),
    ];
    let moved = |knobs: &[f32], params: &[f32]| {
        let marks = live_marks(d, face, (knobs, params), 48_000.0, 200.0);
        marks.iter().map(|mark| (mark.param, mark.moved)).collect::<Vec<_>>()
    };
    assert_eq!(moved(&knobs, &knobs), [(low, false), (high, false)]);
    let mut params = knobs.clone();
    params[low] = place_hz(axis_position(knobs[low]) + 1.5 / 200.0);
    assert!(!moved(&knobs, &params)[0].1, "1.5 px is too near");
    params[low] = place_hz(axis_position(knobs[low]) + 2.5 / 200.0);
    assert_eq!(moved(&knobs, &params), [(low, true), (high, false)]);
}

/// An assignment moves EQ's live curve on each live frame, with no light
/// reading and no full refresh, and draws no band.
#[test]
fn an_assignment_moves_the_live_curve_on_each_live_frame() {
    let (mut app, [eq, _, lfo]) = app_with(&eq::EQ);
    let c = &mut app.session.controller;
    c.set(eq, param!(eq::EQ, "mid_gain"), 12.0).unwrap();
    c.set(lfo, param!(lfo::LFO, "rate"), 2.0).unwrap();
    c.assign(lfo, output!(lfo::LFO, "out"), eq, param!(eq::EQ, "mid_freq"), 0.5)
        .unwrap();
    app.commit();
    let mut tops = Vec::new();
    for _ in 0..8 {
        app.process(2_400);
        let _ = app.send(Message::LiveFrame);
        if let Some(curve) = app.session.values.live_curves(eq.0, 0).first() {
            tops.push(top_hz(curve));
        }
    }
    assert!(tops.len() >= 6, "a curve on nearly every frame: {tops:?}");
    assert!(tops.windows(2).any(|pair| pair[0] != pair[1]), "it follows the LFO");
    assert_eq!(app.session.values.band(eq.0, 0, "mid_freq"), None);
}

/// With reduced motion a response curve draws no live curve, and its band
/// is there as before.
#[test]
fn with_reduced_motion_there_is_a_band_and_no_live_curve() {
    let (mut app, [svf, constant, _]) = app_with(&filter::SVF);
    let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
        crate::preferences::ReducedMotion::On,
    )));
    let c = &mut app.session.controller;
    c.set(constant, param!(math::CONSTANT, "value"), 0.1).unwrap();
    c.connect_ports(
        constant,
        output!(math::CONSTANT, "out"),
        svf,
        input!(filter::SVF, "cutoff"),
    )
    .unwrap();
    app.commit();
    play_and_read(&mut app);
    assert!(app.session.values.band(svf.0, 0, "cutoff").is_some());
    assert!(app.session.values.live_curves(svf.0, 0).is_empty());
}

/// A live curve that came back to the solid one stays 250 ms, asks for a
/// frame until then, and goes; one that never moved is not drawn.
#[test]
fn a_settled_curve_stays_a_quarter_second() {
    let start = Instant::now();
    let mut held = HeldCurves::default();
    assert!(!held.keeps((1, 0), Held::Curve(0), false, start), "it never moved");
    assert!(held.keeps((1, 0), Held::Curve(0), true, start));
    assert!(!held.waiting(), "a moving curve waits for nothing");
    assert!(held.keeps((1, 0), Held::Curve(0), false, start + HOLD / 2));
    assert!(held.waiting());
    held.begin();
    assert!(!held.keeps((1, 0), Held::Curve(0), false, start + HOLD));
    assert!(!held.waiting());
}

/// The cost of 16 live curves, for the limit of 1 ms a tick
/// (module-faces.md, The live curve): 16 of each face at its defaults, and a
/// mixed screen that holds a damped Comb Filter at 20 Hz, the most teeth
/// there are. Run it in a release build:
/// `cargo test --release -p kudelma-app --lib sixteen_live -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, for a release build on a quiet machine"]
fn sixteen_live_curves_fit_a_millisecond() {
    /// One face to time: its module, its parameters, and its solid curves.
    type Timed = (&'static ModuleDescriptor, Vec<f32>, Vec<FaceCurve>);
    let timed = |d: &'static ModuleDescriptor, set: &[(&str, f32)]| -> Timed {
        let (controller, id) = one(d);
        let node = controller.graph().node(id).unwrap();
        let solid = value(d, d.face().unwrap().1, node, 48_000.0, TEMPO, &|_| true).curves;
        let mut params = node.params.clone();
        for &(name, to) in set {
            params[d.param_index(name).unwrap()] = to;
        }
        (d, params, solid)
    };
    let crowded = timed(&filter::comb::COMB, &[("frequency", 20.0), ("damping", 0.5)]);
    let faces = [
        timed(&filter::SVF, &[]),
        timed(&filter::ONEPOLE, &[]),
        timed(&filter::LADDER, &[]),
        timed(&filter::slope::SLOPE, &[]),
        timed(&filter::comb::COMB, &[]),
        timed(&filter::formant::FORMANT, &[]),
        timed(&filter::bank::BANK, &[("bands", 16.0)]),
        timed(&eq::EQ, &[]),
        timed(&filter::CROSSOVER, &[]),
    ];
    let median = |screen: &[&Timed]| {
        let mut times: Vec<f64> = (0..200)
            .map(|_| {
                let from = Instant::now();
                for (d, params, solid) in screen {
                    let face = d.face().unwrap().1;
                    std::hint::black_box(live_curves(d, face, solid, params, 48_000.0, &|_| true));
                }
                from.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        times[100]
    };
    let mut slow = Vec::new();
    let mut check = |name: &str, screen: &[&Timed], limited: bool| {
        let ms = median(screen);
        println!("{name}: median {ms:.3} ms for {}", screen.len());
        if limited && ms > 1.0 {
            slow.push(name.to_string());
        }
    };
    for face in &faces {
        check(face.0.name, &[face; 16], true);
    }
    check("Comb Filter, 20 Hz, damped, alone", &[&crowded], true);
    check("Comb Filter, 20 Hz, damped", &[&crowded; 16], false);
    let mut mixed: Vec<&Timed> = faces.iter().chain(&faces).collect();
    // The Comb Filter's place in the list.
    mixed[4] = &crowded;
    check("Mixed", &mixed, true);
    assert!(slow.is_empty(), "over 1 ms for 16: {slow:?}");
}
