use super::*;
use crate::Message;
use loom_canvas::CanvasEvent;
use loom_core::ProbeId;

/// An app with a stepped clock and a Spectrum on screen, its face's widget,
/// and what shows it: the probe a trace comes from.
fn spectrum() -> (App, Face, Vec<(Face, Option<ProbeId>)>) {
    let mut app = crate::tests::app();
    app.clock = crate::clock::Clock::stepped(Instant::now());
    let spectrum = app.session.controller.add_module("loom.display.spectrum").unwrap();
    app.commit();
    let _ = app.send(Message::Canvas(CanvasEvent::VisibleDisplays(vec![spectrum.0])));
    let face = (spectrum.0, 0);
    assert!(app.is_moving_face(face), "Spectrum's face moves");
    (app, face, vec![(face, Some(ProbeId(1)))])
}

/// A spectrum whose peak is at `x`, across the face.
fn trace(x: f32) -> Trace {
    Trace {
        points: vec![[0.0, -1.0], [x, 0.5], [1.0, -1.0]],
        ..Trace::default()
    }
}

/// The trace the canvas shows for `face`.
fn shown(app: &App, face: Face) -> Option<Vec<[f32; 2]>> {
    app.session.traces.get(face.0, face.1).map(|trace| trace.points.clone())
}

/// A moving face's new picture waits for the shared tick, at most 30 a
/// second: the first draws at once, the next a tick later, through the
/// tick's deadline, and the newest held one is what draws.
#[test]
fn a_faces_new_picture_waits_for_the_shared_tick() {
    let (mut app, face, shows) = spectrum();
    app.give_traces(vec![(ProbeId(1), trace(0.2))], &shows);
    assert_eq!(shown(&app, face), Some(trace(0.2).points), "the first at once");
    app.clock.advance(Duration::from_millis(10));
    app.give_traces(vec![(ProbeId(1), trace(0.3))], &shows);
    app.give_traces(vec![(ProbeId(1), trace(0.4))], &shows);
    assert_eq!(shown(&app, face), Some(trace(0.2).points), "held until the tick");
    let due = app.next_deadline().expect("the tick's deadline");
    assert!(matches!(due.message, Message::FaceTick));
    app.clock.advance_to(due.at);
    let _ = app.send(Message::FaceTick);
    assert_eq!(shown(&app, face), Some(trace(0.4).points), "the newest");
    assert!(app.session.face_budget.deadline().is_none(), "nothing waits");
}

/// A face whose picture costs more than the slice steps down and shows the
/// mark, and the status line says so once; with room again it steps back
/// up, the mark goes, and so does the note (module-faces.md, rule 5).
#[test]
fn a_face_over_the_slice_is_simplified_then_steps_back_up() {
    let (mut app, face, shows) = spectrum();
    let tick = |app: &mut App, x: f32| {
        app.clock.advance(loom_canvas::TICK);
        app.give_traces(vec![(ProbeId(1), trace(x))], &shows);
    };
    // A frame where a unit costs 10 ms: three units are over the 4 ms slice.
    app.session
        .face_budget
        .frame
        .set(Some((Duration::from_millis(100), 10)));
    for n in 0..3 {
        tick(&mut app, 0.1 + n as f32 * 0.1);
    }
    assert!(app.session.values.is_simplified(face.0, face.1), "stepped down");
    assert_eq!(app.alerts.status(), SIMPLIFIED_NOTE);
    // Now each frame's units cost nothing to speak of: the running mean
    // falls, and four seconds of room step it back up.
    for n in 0..120 {
        app.session
            .face_budget
            .frame
            .set(Some((Duration::from_nanos(1), 1_000)));
        tick(&mut app, 0.2 + (n % 5) as f32 * 0.1);
    }
    assert!(!app.session.values.is_simplified(face.0, face.1), "back at full pace");
    assert_eq!(app.alerts.status(), "", "the note is gone");
}

/// While motion is reduced, a moving face shows still snapshots instead,
/// so its picture is never held.
#[test]
fn with_reduced_motion_nothing_waits_for_the_tick() {
    let (mut app, face, shows) = spectrum();
    let _ = app.send(Message::Preferences(crate::settings::Message::ReducedMotion(
        crate::preferences::ReducedMotion::On,
    )));
    app.give_traces(vec![(ProbeId(1), trace(0.2))], &shows);
    app.give_traces(vec![(ProbeId(1), trace(0.4))], &shows);
    assert_eq!(shown(&app, face), Some(trace(0.4).points));
    assert!(app.session.face_budget.deadline().is_none());
}
