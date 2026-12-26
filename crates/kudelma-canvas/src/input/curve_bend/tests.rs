//! Tests for a curve's bend handle (panel-widgets.md, Curve, The bend
//! handle).

use super::*;
use crate::DataViews;
use crate::input::curve_input::tests::{
    CURVE, TILE, drag, place, pointer, press, release, scene, scene_played, state, views,
};
use crate::input::focus::CurveFocus;
use crate::stats::RenderCounts;
use kudelma_style::{DARK, SignalRole};

/// A curve of `points` with `bends`, its line straight between the points.
fn curve(points: &[[f32; 2]], bends: &[f32]) -> DataViews {
    let mut views = DataViews::default();
    let data = CurveData {
        points: points.to_vec(),
        bends: bends.to_vec(),
        line: points.to_vec(),
        ..CurveData::default()
    };
    views.set_curve(TILE, CURVE, data);
    views
}

/// The part and the section the pointer finds at `at`.
fn found(canvas: &CanvasModel<'_>, state: &CanvasInput, at: Point) -> (CurvePart, Option<usize>) {
    match canvas.hit(state, at) {
        Hit::Curve { part, section, .. } => (part, section),
        other => panic!("{other:?}"),
    }
}

/// The centres of the bend handles the overlay draws.
fn bars(canvas: &CanvasModel<'_>, state: &CanvasInput) -> Vec<Point> {
    let mut overlay = Overlay::default();
    canvas.bend_marks(state, &mut overlay);
    let [wide, high] = DARK.faces.handle.bar;
    let bars = overlay.shapes.iter().filter(|shape| shape.rect()[2..] == [wide, high]);
    bars.map(|shape| Point::new(shape.rect()[0] + wide * 0.5, shape.rect()[1] + high * 0.5))
        .collect()
}

/// `colour` as a drawn shape holds it.
fn drawn(colour: kudelma_ui_core::Color) -> [f32; 4] {
    Shape::new(Rect::default(), 0.0, colour, colour, 0.0).fill()
}

/// The bend an edit among `events` gives a segment.
fn bend_of(events: &[CanvasEvent]) -> Option<f32> {
    events.iter().find_map(|event| match event {
        CanvasEvent::CurveEdit {
            edit: CurveEdit::Bend { bend, .. },
            ..
        } => Some(*bend),
        _ => None,
    })
}

/// In the box, the section whose column holds the pointer lights and has
/// its handle. A press on the handle takes the section. On a point the
/// press takes the point, and no section lights.
#[test]
fn the_section_under_the_pointer_shows_its_handle() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    assert!(bars(&canvas, &state).is_empty(), "none at rest");
    let space = place(&canvas, [0.95, 0.9]);
    assert_eq!(found(&canvas, &state, space), (CurvePart::Space, Some(1)));
    pointer(&canvas, &mut state, PointerEvent::Moved, space, now);
    let straight = place(&canvas, [0.75, 0.5]);
    assert_eq!(bars(&canvas, &state), [straight]);
    // Off the line, and within the handle's target.
    let beside = straight + Vector::new(DARK.faces.handle.target * 0.5 - 1.0, 0.0);
    assert_eq!(found(&canvas, &state, beside), (CurvePart::Segment(1), Some(1)));
    let point = place(&canvas, [0.5, 1.0]);
    assert_eq!(found(&canvas, &state, point), (CurvePart::Point(1), None));
    pointer(&canvas, &mut state, PointerEvent::Moved, point, now);
    assert!(bars(&canvas, &state).is_empty());
}

/// Moving from one column to the next asks for a frame, though the pointer
/// is over empty space in both.
#[test]
fn the_next_section_asks_for_a_frame() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let state = state();
    let left = canvas.hit(&state, place(&canvas, [0.05, 0.9]));
    let right = canvas.hit(&state, place(&canvas, [0.95, 0.9]));
    assert_ne!(left, right);
}

/// A drag on the handle keeps it under the pointer, rising and falling, at
/// two zooms, and stops where the bend is 1 or -1. Shift is 10 times finer.
#[test]
fn a_dragged_handle_stays_under_the_pointer() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let now = Instant::now();
    for (points, zoom) in [([0.0, 0.9], 1.0), ([0.9, 0.1], 1.0), ([0.0, 0.9], 1.5)] {
        let points = [[0.0, points[0]], [1.0, points[1]]];
        let views = curve(&points, &[0.25, 0.0]);
        let canvas = CanvasModel::new(&scene, &selected).data(&views);
        let (_, layout, data) = canvas.curve_parts(TILE, CURVE).unwrap();
        let mut state = state();
        state.camera.zoom = zoom;
        let from = state.camera.to_screen(canvas.bend_handle_at(&layout, data, 0).unwrap());
        for by in [-12.0, 17.0] {
            press(&canvas, &mut state, from, now);
            let to = from + Vector::new(0.0, by);
            let bend = bend_of(&drag(&canvas, &mut state, to, now)).unwrap();
            let moved = curve(&points, &[bend, 0.0]);
            let after = CanvasModel::new(&scene, &selected).data(&moved);
            let data = after.curve_parts(TILE, CURVE).unwrap().2;
            let handle = state.camera.to_screen(after.bend_handle_at(&layout, data, 0).unwrap());
            assert!(handle.distance(to) < 0.1, "{handle:?} for {to:?}");
            for (far, end) in [(-900.0, 1.0), (900.0, -1.0)] {
                let events = drag(&canvas, &mut state, from + Vector::new(0.0, far), now);
                assert_eq!(bend_of(&events), Some(end));
            }
            release(&canvas, &mut state, from, now);
            state.last_curve_click = None;
        }
        let whole = canvas.bend_per_pixel(&layout, data, 0, zoom) * 20.0;
        press(&canvas, &mut state, from, now);
        state.modifiers.shift = true;
        let events = drag(&canvas, &mut state, from + Vector::new(0.0, -20.0), now);
        assert!((bend_of(&events).unwrap() - 0.25 - whole * 0.1).abs() < 1e-5);
    }
}

/// On a low section the whole range takes a handle's target, and there is
/// no step in the feel where the pointer starts to hold the line.
#[test]
fn a_low_section_takes_a_handles_target() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let views = curve(&[[0.0, 0.5], [1.0, 0.55]], &[0.0, 0.0]);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let (_, layout, data) = canvas.curve_parts(TILE, CURVE).unwrap();
    let target = DARK.faces.handle.target;
    assert_eq!(canvas.bend_per_pixel(&layout, data, 0, 1.0), 2.0 / target);
    let edge = target / (2.0 * BEND_REACH * 0.05 * layout.area().height);
    let [under, over] = [0.999, 1.001].map(|by| canvas.bend_per_pixel(&layout, data, 0, edge * by));
    assert!((under - over).abs() < under * 0.01, "{under} and {over}");
}

/// A jump and a flat section have no handle, and a drag
/// on them edits nothing and starts no gesture.
#[test]
fn a_flat_section_and_a_jump_do_not_bend() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let views = curve(&[[0.0, 0.2], [0.6, 0.2], [0.6, 0.9], [1.0, 0.9]], &[0.5; 4]);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    for (at, segment) in [([0.3, 0.2], 0), ([0.6, 0.55], 1), ([0.8, 0.9], 2)] {
        let mut state = state();
        let at = place(&canvas, at);
        let (part, section) = found(&canvas, &state, at);
        assert!(matches!(part, CurvePart::Segment(_)), "{part:?}");
        assert_eq!(section, None, "segment {segment}");
        press(&canvas, &mut state, at, now);
        assert!(bars(&canvas, &state).is_empty(), "segment {segment}");
        let mut events = drag(&canvas, &mut state, at + Vector::new(0.0, -40.0), now);
        events.extend(release(&canvas, &mut state, at, now));
        let gesture = |event: &CanvasEvent| {
            matches!(
                event,
                CanvasEvent::CurvePress { .. } | CanvasEvent::CurveEdit { .. } | CanvasEvent::CurveRelease { .. }
            )
        };
        assert!(!events.iter().any(gesture), "{events:?}");
    }
}

/// A section with no room between its points shows no handle, and its line
/// still takes the press.
#[test]
fn a_section_with_no_room_has_no_handle() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let views = curve(&[[0.0, 0.5], [0.05, 0.6], [1.0, 0.0]], &[0.0; 3]);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let state = state();
    let above = place(&canvas, [0.02, 0.99]);
    assert_eq!(found(&canvas, &state, above), (CurvePart::Space, Some(0)));
    let (_, layout, data) = canvas.curve_parts(TILE, CURVE).unwrap();
    assert_eq!(canvas.bend_handle_at(&layout, data, 0), None);
    assert!(canvas.bend_handle_at(&layout, data, 1).is_some());
}

/// A section the keys select shows its handle with no pointer, and loses it
/// with the selection.
#[test]
fn a_selected_section_shows_its_handle() {
    let (scene, views) = (scene(), views());
    let selected = BTreeSet::from([TILE]);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    state.focus.set(TILE, CURVE, true);
    let focus = |part| Some(CurveFocus { part, grab: false });
    state.focus.set_curve_part(focus(CurvePart::Segment(1)));
    assert_eq!(bars(&canvas, &state), [place(&canvas, [0.75, 0.5])]);
    state.focus.set_curve_part(focus(CurvePart::Point(1)));
    assert!(bars(&canvas, &state).is_empty());
}

/// A curve never shows two handles: the pointer's section has it before the
/// selected one, and a grabbed one keeps it.
#[test]
fn a_curve_shows_one_handle_at_a_time() {
    let scene = scene();
    let views = curve(&[[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]], &[0.0; 3]);
    let selected = BTreeSet::from([TILE]);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let [first, second] = [0.25, 0.75].map(|x| place(&canvas, [x, 0.5]));
    state.focus.set(TILE, CURVE, true);
    for (grab, over) in [(false, second), (true, first)] {
        let part = CurvePart::Segment(0);
        state.focus.set_curve_part(Some(CurveFocus { part, grab }));
        pointer(
            &canvas,
            &mut state,
            PointerEvent::Moved,
            place(&canvas, [0.75, 0.05]),
            Instant::now(),
        );
        assert_eq!(bars(&canvas, &state), [over], "grabbed: {grab}");
    }
}

/// Zoomed out, where a tile draws no handles, no section shows one, and the
/// handle's place is empty space.
#[test]
fn no_handle_at_the_reduced_step() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let beside = place(&canvas, [0.75, 0.5]) + Vector::new(DARK.faces.handle.target * 0.5 - 1.0, 0.0);
    while canvas.steps(&state).of(TILE) == Detail::Full {
        state.camera.zoom *= 0.9;
    }
    assert_eq!(canvas.steps(&state).of(TILE), Detail::Reduced);
    assert_eq!(found(&canvas, &state, beside), (CurvePart::Space, None));
}

/// The pointer's section shows its handle and no other mark, a moving
/// pointer builds nothing, and the selection mark draws the line in the
/// curve's own colour.
#[test]
fn the_handle_is_the_only_mark_and_builds_nothing() {
    let scene = scene_played(Some(SignalRole::Modulation));
    let (views, selected) = (views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let before = RenderCounts::this_thread();
    for x in [0.05, 0.95] {
        let at = place(&canvas, [x, 0.9]);
        pointer(&canvas, &mut state, PointerEvent::Moved, at, Instant::now());
        let mut overlay = Overlay::default();
        canvas.bend_marks(&state, &mut overlay);
        assert_eq!(overlay.shapes.len(), 2, "the handle alone: its gap and its bar");
    }
    assert_eq!(RenderCounts::this_thread(), before, "nothing is built");
    let segment = CurveFocus {
        part: CurvePart::Segment(1),
        grab: false,
    };
    let mark = canvas.curve_part_mark(TILE, CURVE, segment, 1.0);
    let line: Vec<_> = mark
        .iter()
        .filter(|shape| shape.rect()[3] == DARK.canvas.controls.curve_line)
        .collect();
    assert_eq!(line.len(), 1);
    assert_eq!(line[0].fill(), drawn(DARK.signal(SignalRole::Modulation)));
}

/// Over a section's line the hover text says its bend and what a drag does.
#[test]
fn the_hover_text_says_the_bend() {
    let (scene, selected) = (scene(), BTreeSet::new());
    let views = curve(&[[0.0, 0.0], [1.0, 1.0]], &[-0.001, 0.0]);
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    pointer(
        &canvas,
        &mut state,
        PointerEvent::Moved,
        place(&canvas, [0.5, 0.5]),
        Instant::now(),
    );
    let said = canvas.bend_words(&state, TILE, CURVE);
    let expected = "Bend 0.00. Drag up or down. Double-click for a straight line.";
    assert_eq!(said.as_deref(), Some(expected));
}

/// The live position's ring is drawn after the handle, so the bar
/// line never crosses it.
#[test]
fn the_live_position_stays_over_the_handle() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let mut values = crate::PanelValues::new();
    values.set_curve_position(TILE, CURVE, Some(0.8));
    let canvas = CanvasModel::new(&scene, &selected).data(&views).values(&values);
    let mut state = state();
    pointer(
        &canvas,
        &mut state,
        PointerEvent::Moved,
        place(&canvas, [0.95, 0.9]),
        Instant::now(),
    );
    let shapes = canvas.overlay(&state, &LinesCache::default()).shapes;
    let [wide, high] = DARK.faces.handle.bar;
    let handle = shapes.iter().rposition(|shape| shape.rect()[2..] == [wide, high]);
    let side = DARK.canvas.controls.curve_now_dot;
    let ring = shapes.iter().position(|shape| shape.rect()[2..] == [side, side]);
    assert!(handle.is_some() && ring > handle, "{ring:?} after {handle:?}");
}

/// The bend handle is orange where a press would take it and while a drag
/// holds it, and in the line's colour while the pointer is only in its
/// section (module-faces.md, The look of a handle).
#[test]
fn the_handle_is_orange_where_a_press_takes_it() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let orange = |state: &CanvasInput| {
        let mut overlay = Overlay::default();
        canvas.bend_marks(state, &mut overlay);
        let bar = overlay
            .shapes
            .iter()
            .find(|shape| shape.rect()[2..] == DARK.faces.handle.bar);
        bar.expect("a bend handle").fill() == drawn(DARK.roles.value)
    };
    pointer(
        &canvas,
        &mut state,
        PointerEvent::Moved,
        place(&canvas, [0.95, 0.9]),
        now,
    );
    let bar = bars(&canvas, &state)[0];
    assert!(!orange(&state), "in the section, off the handle");
    pointer(&canvas, &mut state, PointerEvent::Moved, bar, now);
    assert!(orange(&state), "on the handle");
    press(&canvas, &mut state, bar, now);
    drag(&canvas, &mut state, bar + Vector::new(0.0, -6.0), now);
    assert!(matches!(state.interaction, Interaction::Curve { .. }));
    assert!(orange(&state), "while it is dragged");
}
