//! One handle axis that two knobs share (module-faces.md, A handle whose
//! second axis changes with the mode).

use super::*;

/// A handle whose second axis is one of two knobs in one place, as the Comb
/// Filter's Feedback and Depth, moves the one that shows, by an arrow and by
/// a drag (module-faces.md, A handle whose second axis changes with the
/// mode).
#[test]
fn a_shared_axis_moves_the_knob_that_shows() {
    for (hidden, moved) in [(3, 2), (2, 3)] {
        let mut shared = handle(1, Some(2));
        shared.axes.extend(handle(3, None).axes);
        let mut module = face_module(vec![shared]);
        module.panel.widgets[hidden].hidden = true;
        let scene = Scene::new(vec![module], Vec::new());
        let selected = BTreeSet::from([1]);
        let values = values(&[MIDDLE]);
        let canvas = CanvasModel::new(&scene, &selected).values(&values);
        let now = Instant::now();
        let mut state = CanvasInput {
            focus: FocusState::at(1, 0, true, FocusMode::Browse),
            ..CanvasInput::default()
        };
        let up = key(Key::Up, Modifiers::NONE, None, false);
        let events = drive(&canvas, &mut state, &up, Point::new(400.0, 300.0), now);
        let knobs: Vec<usize> = set(&events).into_iter().map(|(knob, _)| knob).collect();
        assert_eq!(knobs, [moved], "the arrow");

        let bounds = scene.module(1).unwrap().widget_bounds(0).unwrap();
        let centre = crate::face::FaceLayout::curve(bounds, 1).handle_centre(MIDDLE);
        let mut state = CanvasInput::default();
        let at = state.camera.to_screen(centre);
        let to = Point::new(at.x + 20.0, at.y - 10.0);
        let press = Event::Pointer(PointerEvent::Pressed(PointerButton::Left));
        drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), at, now);
        drive(&canvas, &mut state, &press, at, now);
        let events = drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), to, now);
        let knobs: Vec<usize> = set(&events).into_iter().map(|(knob, _)| knob).collect();
        assert_eq!(knobs, [1, moved], "the drag");
    }
}
