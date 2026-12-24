//! Tests of how a level handle moves: up and down only, turned over when
//! the face says it falls, and which handle a press takes where two meet
//! (module-faces.md, The level form, Handles that overlap).

use super::*;

/// A level handle on knob 1, its axis labelled as the Delay's Feedback.
fn level_handle() -> HandleView {
    let mut level = HandleView {
        upright: true,
        ..handle(1, None)
    };
    level.axes[0].label = "Feedback".into();
    level
}

/// Presses at `at`, moves to `to`, and returns the knob positions the move
/// set; then releases.
fn drag_from(canvas: &CanvasModel<'_>, state: &mut CanvasInput, at: Point, to: Point) -> Vec<(usize, f32)> {
    let now = Instant::now();
    drive(canvas, state, &Event::Pointer(PointerEvent::Moved), at, now);
    let press = Event::Pointer(PointerEvent::Pressed(PointerButton::Left));
    drive(canvas, state, &press, at, now);
    let events = drive(canvas, state, &Event::Pointer(PointerEvent::Moved), to, now);
    let release = Event::Pointer(PointerEvent::Released(PointerButton::Left));
    drive(canvas, state, &release, to, now);
    set(&events)
}

/// A level handle moves up and down only: a drag up by 100 px, half its
/// twin's 200 px throw, raises the value by half its range, and a drag
/// sideways changes nothing (module-faces.md, The taps face, The handles:
/// the Feedback handle moves up and down).
#[test]
fn a_level_handle_moves_up_and_down_only() {
    let scene = Scene::new(vec![face_module(vec![level_handle()])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let layout = crate::face::FaceLayout::curve(scene.module(1).unwrap().widget_bounds(0).unwrap(), 1);
    let mut state = CanvasInput::default();
    let at = state.camera.to_screen(layout.handle_centre(MIDDLE));
    let up = drag_from(&canvas, &mut state, at, Point::new(at.x, at.y - 100.0));
    assert_eq!(up.len(), 1, "{up:?}");
    assert_eq!(up[0].0, 1);
    assert!((up[0].1 - 1.0).abs() < 1e-6, "half the throw is half the range: {up:?}");
    let mut state = CanvasInput::default();
    let sideways = drag_from(&canvas, &mut state, at, Point::new(at.x + 60.0, at.y));
    assert!(sideways.is_empty(), "{sideways:?}");
}

/// A handle the face says falls now turns the drag over: a drag down by
/// 100 px raises the value by half its range, as the Dynamics' Ratio handle
/// does with Manual make-up (module-faces.md, The level form).
#[test]
fn a_falling_handle_rises_as_the_pointer_moves_down() {
    let scene = Scene::new(vec![face_module(vec![level_handle()])], Vec::new());
    let selected = BTreeSet::from([1]);
    let mut values = values(&[MIDDLE]);
    let mut face = values.get(1, 0).unwrap().clone();
    face.face.as_mut().unwrap().falls = vec![true];
    values.set(1, 0, face);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let layout = crate::face::FaceLayout::curve(scene.module(1).unwrap().widget_bounds(0).unwrap(), 1);
    let mut state = CanvasInput::default();
    let at = state.camera.to_screen(layout.handle_centre(MIDDLE));
    let down = drag_from(&canvas, &mut state, at, Point::new(at.x, at.y + 100.0));
    assert_eq!(down.len(), 1, "{down:?}");
    assert!((down[0].1 - 1.0).abs() < 1e-6, "down raises the value: {down:?}");
}

/// Where two handles' targets overlap, a press takes the handle whose
/// centre is nearest, and a tie goes to the later one in the face's order
/// (module-faces.md, Handles that overlap).
#[test]
fn handles_that_meet_take_the_nearest_centre_and_the_later_on_a_tie() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None), level_handle()])], Vec::new());
    let selected = BTreeSet::from([1]);
    let module = scene.module(1).unwrap();
    let layout = crate::face::FaceLayout::curve(module.widget_bounds(0).unwrap(), 1);
    let first = MIDDLE;
    let second = HandlePlace {
        x: 0.5 + 8.0 / layout.plot.width,
        ..MIDDLE
    };
    let values = values(&[first, second]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let state = CanvasInput::default();
    let (a, b) = (layout.handle_centre(first), layout.handle_centre(second));
    assert!(a.distance(b) < 24.0, "the targets overlap");
    let hit = |at: Point| match canvas.hit(&state, at) {
        Hit::Handle { handle, .. } => Some(handle),
        _ => None,
    };
    assert_eq!(hit(Point::new(a.x - 2.0, a.y)), Some(0), "nearer the first");
    assert_eq!(hit(Point::new(b.x + 2.0, b.y)), Some(1), "nearer the second");
    assert_eq!(
        hit(Point::new((a.x + b.x) * 0.5, a.y)),
        Some(1),
        "a tie goes to the later"
    );
    // Inside the first's target only, on the far side from the second.
    assert_eq!(hit(Point::new(a.x - 10.0, a.y)), Some(0));
}
