//! Tests for a curve's keys (panel-widgets.md, Curve, Keyboard): going
//! inside, moving along the curve, a grab's steps, adding, removing, and
//! leaving.

use super::*;
use crate::input::curve_input::tests::{CURVE, TILE, curve_events, press, release, scene, state, views};
use kudelma_ui_core::{Code, Event, KeyEvent};

/// Sends one key with `modifiers` held to the canvas, and the curve's
/// events and arrow steps it reported.
fn key_with(canvas: &CanvasModel<'_>, state: &mut CanvasInput, key: Key, modifiers: Modifiers) -> Vec<CanvasEvent> {
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    let event = Event::Key(KeyEvent::Pressed {
        key,
        code: Code::Other,
        modifiers,
        repeat: false,
        text: None,
    });
    canvas.handle(state, Some(&event), None, bounds, Instant::now(), &mut out);
    out.events
        .into_iter()
        .filter(|event| matches!(event, CanvasEvent::CurveEdit { .. } | CanvasEvent::ArrowStep { .. }))
        .collect()
}

/// Sends one key with no modifier.
fn key(canvas: &CanvasModel<'_>, state: &mut CanvasInput, key: Key) -> Vec<CanvasEvent> {
    key_with(canvas, state, key, Modifiers::default())
}

/// The selected part, inside the curve.
fn selected(state: &CanvasInput) -> Option<(CurvePart, bool)> {
    state.focus.curve_part().map(|focus| (focus.part, focus.grab))
}

/// The edit among `events`, if there is one.
fn edit_of(events: &[CanvasEvent]) -> Option<CurveEdit> {
    events.iter().find_map(|event| match event {
        CanvasEvent::CurveEdit {
            edit, moving: false, ..
        } => Some(edit.clone()),
        _ => None,
    })
}

/// A state with the curve focused from the keyboard, outside it.
fn focused() -> CanvasInput {
    let mut state = state();
    state.focus.set(TILE, CURVE, true);
    state
}

/// Left and Right walk point, segment, point along a curve and stop at
/// its ends; the walk never goes to empty space.
#[test]
fn the_parts_go_point_then_segment() {
    use CurvePart::{Point as P, Segment as S};
    assert_eq!(next_part(P(0), 3, true), Some(S(0)));
    assert_eq!(next_part(S(0), 3, true), Some(P(1)));
    assert_eq!(next_part(P(2), 3, true), None, "the last point");
    assert_eq!(next_part(P(0), 3, false), None, "the first point");
    assert_eq!(next_part(S(1), 3, false), Some(P(1)));
    assert_eq!(next_part(CurvePart::Space, 3, true), None);
}

/// Enter goes inside on the first point, the arrows walk along the curve,
/// Home and End and Cmd/Ctrl with Left and Right go to the ends, Escape
/// leaves, and an arrow outside is taken and edits nothing.
#[test]
fn enter_goes_inside_and_the_arrows_walk() {
    let (scene, views) = (scene(), views());
    let selection = BTreeSet::from([TILE]);
    let canvas = CanvasModel::new(&scene, &selection).data(&views);
    let mut state = focused();
    assert!(key(&canvas, &mut state, Key::Right).is_empty());
    assert_eq!(selected(&state), None, "an arrow outside does nothing");
    key(&canvas, &mut state, Key::Enter);
    assert_eq!(selected(&state), Some((CurvePart::Point(0), false)));
    key(&canvas, &mut state, Key::Right);
    assert_eq!(selected(&state), Some((CurvePart::Segment(0), false)));
    key(&canvas, &mut state, Key::End);
    assert_eq!(selected(&state), Some((CurvePart::Point(2), false)));
    key(&canvas, &mut state, Key::Right);
    assert_eq!(selected(&state), Some((CurvePart::Point(2), false)), "stops at the end");
    let command = if cfg!(target_os = "macos") {
        Modifiers {
            meta: true,
            ..Modifiers::default()
        }
    } else {
        Modifiers {
            control: true,
            ..Modifiers::default()
        }
    };
    key_with(&canvas, &mut state, Key::Left, command);
    assert_eq!(selected(&state), Some((CurvePart::Point(0), false)), "Home");
    key(&canvas, &mut state, Key::Escape);
    assert_eq!(selected(&state), None);
    assert_eq!(state.focus.control(), Some((TILE, CURVE)), "the curve keeps the focus");
}

/// A grabbed point moves 1% a press, 0.1% with Shift, and 10% with the
/// Page keys, each press in the arrow group; Enter lets go.
#[test]
fn a_grabbed_point_moves_by_steps() {
    let (scene, views) = (scene(), views());
    let selection = BTreeSet::from([TILE]);
    let canvas = CanvasModel::new(&scene, &selection).data(&views);
    let mut state = focused();
    key(&canvas, &mut state, Key::Enter);
    key(&canvas, &mut state, Key::Right);
    key(&canvas, &mut state, Key::Right);
    key(&canvas, &mut state, Key::Space);
    assert_eq!(selected(&state), Some((CurvePart::Point(1), true)));
    let left = key(&canvas, &mut state, Key::Left);
    assert!(matches!(left[0], CanvasEvent::ArrowStep { .. }), "{left:?}");
    let Some(CurveEdit::Move { point: 1, to }) = edit_of(&left) else {
        panic!("a move: {left:?}");
    };
    assert!((to[0] - 0.49).abs() < 1e-5 && to[1] == 1.0, "{to:?}");
    let shift = Modifiers {
        shift: true,
        ..Modifiers::default()
    };
    let Some(CurveEdit::Move { to, .. }) = edit_of(&key_with(&canvas, &mut state, Key::Down, shift)) else {
        panic!("a move");
    };
    assert!((to[1] - 0.999).abs() < 1e-5, "{to:?}");
    let Some(CurveEdit::Move { to, .. }) = edit_of(&key(&canvas, &mut state, Key::PageDown)) else {
        panic!("a move");
    };
    assert!((to[1] - 0.9).abs() < 1e-5, "{to:?}");
    key(&canvas, &mut state, Key::Enter);
    assert_eq!(selected(&state), Some((CurvePart::Point(1), false)), "let go");
}

/// A grabbed segment bends by 0.05 a press with Up and Down; Left and
/// Right do nothing to it.
#[test]
fn a_grabbed_segment_bends() {
    let (scene, views) = (scene(), views());
    let selection = BTreeSet::from([TILE]);
    let canvas = CanvasModel::new(&scene, &selection).data(&views);
    let mut state = focused();
    key(&canvas, &mut state, Key::Enter);
    key(&canvas, &mut state, Key::Right);
    key(&canvas, &mut state, Key::Enter);
    assert_eq!(selected(&state), Some((CurvePart::Segment(0), true)));
    let Some(CurveEdit::Bend { segment: 0, bend }) = edit_of(&key(&canvas, &mut state, Key::Up)) else {
        panic!("a bend");
    };
    assert!((bend - 0.55).abs() < 1e-5, "{bend}");
    assert!(edit_of(&key(&canvas, &mut state, Key::Left)).is_none());
    key(&canvas, &mut state, Key::Escape);
    assert_eq!(selected(&state), Some((CurvePart::Segment(0), false)), "Escape lets go");
}

/// The arrows do nothing to a grabbed flat segment, and the status line says
/// why.
#[test]
fn a_grabbed_flat_segment_does_not_bend() {
    let (scene, mut views) = (scene(), views());
    let points = vec![[0.0, 0.5], [1.0, 0.5]];
    let data = crate::CurveData {
        line: points.clone(),
        points,
        bends: vec![0.0; 2],
        ..crate::CurveData::default()
    };
    views.set_curve(TILE, CURVE, data);
    let selection = BTreeSet::from([TILE]);
    let canvas = CanvasModel::new(&scene, &selection).data(&views);
    let mut state = focused();
    for press in [Key::Enter, Key::Right, Key::Enter] {
        key(&canvas, &mut state, press);
    }
    assert_eq!(selected(&state), Some((CurvePart::Segment(0), true)));
    assert!(edit_of(&key(&canvas, &mut state, Key::Up)).is_none());
    assert_eq!(canvas.focused_curve_hint(&state), Some(SEGMENT_FLAT_HINT));
}

/// The plus key adds a point in the middle of the selected segment, and
/// Delete removes the selected point; neither acts on the other kind.
#[test]
fn plus_adds_and_delete_removes() {
    let (scene, views) = (scene(), views());
    let selection = BTreeSet::from([TILE]);
    let canvas = CanvasModel::new(&scene, &selection).data(&views);
    let mut state = focused();
    key(&canvas, &mut state, Key::Enter);
    assert_eq!(
        edit_of(&key(&canvas, &mut state, Key::Character('='))),
        None,
        "on a point"
    );
    key(&canvas, &mut state, Key::Right);
    assert_eq!(
        edit_of(&key(&canvas, &mut state, Key::Character('+'))),
        Some(CurveEdit::Add { x: 0.25 })
    );
    assert_eq!(edit_of(&key(&canvas, &mut state, Key::Delete)), None, "on a segment");
    key(&canvas, &mut state, Key::Right);
    assert_eq!(
        edit_of(&key(&canvas, &mut state, Key::Backspace)),
        Some(CurveEdit::Remove { point: 1 })
    );
}

/// A click on a point selects it, so the keys act on it next; Tab leaves.
#[test]
fn a_click_selects_for_the_keys() {
    let (scene, views) = (scene(), views());
    let selection = BTreeSet::from([TILE]);
    let canvas = CanvasModel::new(&scene, &selection).data(&views);
    let mut state = state();
    let now = Instant::now();
    let at = crate::input::curve_input::tests::place(&canvas, [0.5, 1.0]);
    assert!(curve_events(press(&canvas, &mut state, at, now)).is_empty());
    release(&canvas, &mut state, at, now);
    assert_eq!(selected(&state), Some((CurvePart::Point(1), false)));
    assert_eq!(
        edit_of(&key(&canvas, &mut state, Key::Delete)),
        Some(CurveEdit::Remove { point: 1 })
    );
    key(&canvas, &mut state, Key::Tab);
    assert_eq!(selected(&state), None);
}

/// The selected part shows a mark: a ring round a point, twice as wide
/// during a grab, and the segment's line drawn over.
#[test]
fn the_selected_part_has_a_mark() {
    let (scene, views) = (scene(), views());
    let selection = BTreeSet::from([TILE]);
    let canvas = CanvasModel::new(&scene, &selection).data(&views);
    let point = |grab| CurveFocus {
        part: CurvePart::Point(1),
        grab,
    };
    let still = canvas.curve_part_mark(TILE, CURVE, point(false), 1.0);
    let held = canvas.curve_part_mark(TILE, CURVE, point(true), 1.0);
    assert_eq!((still.len(), held.len()), (1, 1));
    assert!(held[0].rect()[2] > still[0].rect()[2], "a grab is wider");
    let segment = CurveFocus {
        part: CurvePart::Segment(0),
        grab: false,
    };
    assert_eq!(
        canvas.curve_part_mark(TILE, CURVE, segment, 1.0).len(),
        4,
        "a band, then the line over it, then the points at its ends"
    );
}

/// A larger view whose dialog's Close has the keys draws no focus ring, and
/// keeps the mark on the selected point: it says what Delete and a drag act
/// on, not where the keys are.
#[test]
fn the_selected_part_keeps_its_mark_while_the_keys_are_beside_it() {
    let (scene, views) = (scene(), views());
    let selection = BTreeSet::from([TILE]);
    let canvas = CanvasModel::new(&scene, &selection).data(&views);
    let mut state = focused();
    key(&canvas, &mut state, Key::Enter);
    assert_eq!(selected(&state).map(|(part, _)| part), Some(CurvePart::Point(0)));
    let drawn = |beside: bool| {
        let model = CanvasModel::new(&scene, &selection)
            .data(&views)
            .in_larger_view()
            .focus_policy(crate::CanvasFocusPolicy {
                text_field_keys: beside,
                ..crate::CanvasFocusPolicy::default()
            });
        let overlay = model.overlay(&state, &crate::input::LinesCache::default());
        let count = |colour| {
            let like = kudelma_ui::paint::Shape::new(Rect::default(), 0.0, colour, colour, 0.0).border();
            (overlay.shapes.iter()).filter(|shape| shape.border() == like).count()
        };
        (
            count(canvas.style.roles.focus),
            count(canvas.style.canvas.part_focus_ring),
        )
    };
    assert_eq!(drawn(false), (1, 1));
    assert_eq!(drawn(true), (0, 1));
}

/// C turns the selected point smooth, and a smooth one into a corner. On a
/// segment it does nothing, and with Ctrl it is left for Copy.
#[test]
fn c_turns_the_selected_point() {
    let (scene, mut views) = (scene(), views());
    let selection = BTreeSet::from([TILE]);
    for (kind, smooth) in [(crate::PointKind::Corner, true), (crate::PointKind::Smooth, false)] {
        let data = crate::CurveData {
            points: vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]],
            bends: vec![0.0; 3],
            line: vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]],
            kinds: vec![crate::PointKind::End, kind, crate::PointKind::End],
            ..crate::CurveData::default()
        };
        views.set_curve(TILE, CURVE, data);
        let canvas = CanvasModel::new(&scene, &selection).data(&views);
        let mut state = focused();
        key(&canvas, &mut state, Key::Enter);
        key(&canvas, &mut state, Key::Right);
        assert!(
            edit_of(&key(&canvas, &mut state, Key::Character('c'))).is_none(),
            "a segment"
        );
        key(&canvas, &mut state, Key::Right);
        let sent = edit_of(&key(&canvas, &mut state, Key::Character('c')));
        assert_eq!(sent, Some(CurveEdit::Smooth { point: 1, smooth }));
    }
}

/// On a pinned end, Enter grabs nothing: it sends the move that the app
/// answers with why, and the arrows go on along the curve.
#[test]
fn enter_on_a_pinned_end_grabs_nothing() {
    let (scene, mut views) = (scene(), views());
    let selection = BTreeSet::from([TILE]);
    let data = crate::CurveData {
        points: vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]],
        bends: vec![0.0; 3],
        line: vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]],
        pinned: true,
        ..crate::CurveData::default()
    };
    views.set_curve(TILE, CURVE, data);
    let canvas = CanvasModel::new(&scene, &selection).data(&views);
    let mut state = focused();
    key(&canvas, &mut state, Key::Enter);
    assert_eq!(canvas.focused_curve_hint(&state), Some(POINT_PINNED_HINT));
    let sent = edit_of(&key(&canvas, &mut state, Key::Enter));
    assert_eq!(
        sent,
        Some(CurveEdit::Move {
            point: 0,
            to: [0.0, 0.0]
        })
    );
    assert!(state.focus.curve_part().is_some_and(|focus| !focus.grab));
    assert!(edit_of(&key(&canvas, &mut state, Key::Right)).is_none());
    let part = state.focus.curve_part().map(|focus| focus.part);
    assert_eq!(part, Some(CurvePart::Segment(0)));
}
