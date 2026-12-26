//! Tests for a curve's pointer input (panel-widgets.md, Curve, Pointer).

use super::*;
use crate::DataViews;
use crate::camera::Camera;
use crate::curve_view::CurveView;
use crate::scene::{HoverText, ModuleView, PanelView, WidgetView};
use kudelma_ui_core::Code;

/// The tile's ID.
pub(in crate::input) const TILE: u32 = 1;
/// The curve's widget index: a knob comes first.
pub(in crate::input) const CURVE: usize = 1;

/// A tile with a knob, then a curve 12 by 8 units.
pub(in crate::input) fn scene() -> Scene {
    scene_played(None)
}

/// The same tile, with its curve played as `signal`.
pub(in crate::input) fn scene_played(signal: Option<kudelma_style::SignalRole>) -> Scene {
    let widget = |kind, y| WidgetView {
        kind,
        x: 0,
        y,
        label: String::new(),
        hover: HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
        takes_modulation: false,
        level: false,
        joined: None,
    };
    let curve = CurveView {
        size: (12, 8),
        x_word: "time".into(),
        y_word: "level".into(),
        snap: [4, 4],
        signal,
        expands: true,
        quarters: false,
    };
    let tile = ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id: TILE,
        title: "Shape".into(),
        hover: HoverText::default(),
        choice_icon: None,
        icon: None,
        position: Point::ORIGIN,
        inputs: vec![],
        outputs: vec![],
        panel: PanelView {
            width: 12,
            height: 12,
            widgets: vec![
                widget(WidgetViewKind::Knob { steps: 0 }, 0),
                widget(WidgetViewKind::Curve(Box::new(curve)), 3),
            ],
            ..PanelView::default()
        },
    };
    Scene::new(vec![tile], Vec::new())
}

/// The curve: three points, a rise to the middle and a fall, the rise
/// bent by 0.5.
pub(in crate::input) fn views() -> DataViews {
    let mut views = DataViews::default();
    views.set_curve(
        TILE,
        CURVE,
        CurveData {
            points: vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]],
            bends: vec![0.5, 0.0, 0.0],
            line: vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]],
            ..CurveData::default()
        },
    );
    views
}

/// A state at zoom 1, so a screen point is the world point.
pub(in crate::input) fn state() -> CanvasInput {
    CanvasInput {
        camera: Camera {
            origin: Point::ORIGIN,
            zoom: 1.0,
        },
        ..CanvasInput::default()
    }
}

/// The screen point of curve place `at`.
pub(in crate::input) fn place(canvas: &CanvasModel<'_>, at: [f32; 2]) -> Point {
    let (_, layout, _) = canvas.curve_parts(TILE, CURVE).unwrap();
    layout.to_world(at)
}

/// Sends one pointer event at `at`, and what the canvas reported.
pub(in crate::input) fn pointer(
    canvas: &CanvasModel<'_>,
    state: &mut CanvasInput,
    event: PointerEvent,
    at: Point,
    now: Instant,
) -> Vec<CanvasEvent> {
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    canvas.handle(state, Some(&Event::Pointer(event)), Some(at), bounds, now, &mut out);
    out.events
}

/// A press at `at`: the pointer moves there first.
pub(in crate::input) fn press(
    canvas: &CanvasModel<'_>,
    state: &mut CanvasInput,
    at: Point,
    now: Instant,
) -> Vec<CanvasEvent> {
    pointer(canvas, state, PointerEvent::Moved, at, now);
    pointer(canvas, state, PointerEvent::Pressed(PointerButton::Left), at, now)
}

/// A move to `at` with the button held.
pub(in crate::input) fn drag(
    canvas: &CanvasModel<'_>,
    state: &mut CanvasInput,
    at: Point,
    now: Instant,
) -> Vec<CanvasEvent> {
    pointer(canvas, state, PointerEvent::Moved, at, now)
}

/// A release at `at`.
pub(in crate::input) fn release(
    canvas: &CanvasModel<'_>,
    state: &mut CanvasInput,
    at: Point,
    now: Instant,
) -> Vec<CanvasEvent> {
    pointer(canvas, state, PointerEvent::Released(PointerButton::Left), at, now)
}

/// Only the curve's own events, and a tile's move, in order.
pub(in crate::input) fn curve_events(events: Vec<CanvasEvent>) -> Vec<CanvasEvent> {
    events
        .into_iter()
        .filter(|event| {
            matches!(
                event,
                CanvasEvent::CurvePress { .. }
                    | CanvasEvent::CurveEdit { .. }
                    | CanvasEvent::CurveRelease { .. }
                    | CanvasEvent::CurveCancel { .. }
                    | CanvasEvent::Move { .. }
            )
        })
        .collect()
}

/// The curve's press.
const PRESSED: CanvasEvent = CanvasEvent::CurvePress {
    module: TILE,
    widget: CURVE,
};
/// The curve's release.
const RELEASED: CanvasEvent = CanvasEvent::CurveRelease {
    module: TILE,
    widget: CURVE,
};

/// The curve's edit `edit`.
fn edit(edit: CurveEdit, moving: bool) -> CanvasEvent {
    CanvasEvent::CurveEdit {
        module: TILE,
        widget: CURVE,
        edit,
        moving,
    }
}

/// The edit in `events`, which must hold one.
pub(in crate::input) fn the_edit(events: &[CanvasEvent]) -> CurveEdit {
    events
        .iter()
        .find_map(|event| match event {
            CanvasEvent::CurveEdit { edit, .. } => Some(edit.clone()),
            _ => None,
        })
        .expect("an edit")
}

/// The hit test finds a point within its target, the segment along its
/// line, and the empty space elsewhere.
#[test]
fn a_press_finds_a_point_a_segment_or_space() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let middle = place(&canvas, [0.5, 1.0]);
    assert_eq!(
        canvas.curve_at(TILE, middle + Vector::new(8.0, 8.0)),
        Some((CURVE, CurvePart::Point(1)))
    );
    let on_fall = place(&canvas, [0.75, 0.5]);
    assert_eq!(canvas.curve_at(TILE, on_fall), Some((CURVE, CurvePart::Segment(1))));
    let below = place(&canvas, [0.75, 0.0]);
    assert_eq!(
        canvas.curve_at(TILE, below + Vector::new(0.0, -2.0)),
        Some((CURVE, CurvePart::Space))
    );
}

/// A click on a point selects it and edits nothing; a drag moves it by the
/// pointer's movement, Shift ten times finer, as one gesture.
#[test]
fn a_point_drag_is_relative_and_a_click_edits_nothing() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let at = place(&canvas, [0.5, 1.0]);
    assert!(curve_events(press(&canvas, &mut state, at, now)).is_empty());
    assert!(
        curve_events(release(&canvas, &mut state, at, now)).is_empty(),
        "a click edits nothing"
    );
    assert_eq!(
        state.focus.curve_part(),
        Some(focus::CurveFocus {
            part: CurvePart::Point(1),
            grab: false
        })
    );

    let mut state = self::state();
    press(&canvas, &mut state, at, now);
    let (_, layout, _) = canvas.curve_parts(TILE, CURVE).unwrap();
    let quarter = layout.area().width * 0.25;
    let moved = curve_events(drag(&canvas, &mut state, at + Vector::new(-quarter, 0.0), now));
    assert_eq!(moved[0], PRESSED, "the first edit starts the gesture");
    let CurveEdit::Move { point: 1, to } = the_edit(&moved) else {
        panic!("a move of point 1");
    };
    assert!((to[0] - 0.25).abs() < 1e-4 && (to[1] - 1.0).abs() < 1e-4, "{to:?}");
    state.modifiers.shift = true;
    let fine = curve_events(drag(&canvas, &mut state, at, now));
    let CurveEdit::Move { to, .. } = the_edit(&fine) else {
        panic!("a move");
    };
    assert!((to[0] - 0.275).abs() < 1e-4, "a tenth of the way back: {to:?}");
    assert_eq!(curve_events(release(&canvas, &mut state, at, now)), [RELEASED]);
}

/// With the shortcut key held, a dragged point lands on the curve's grid.
#[test]
fn the_shortcut_key_snaps_a_point_to_the_grid() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let at = place(&canvas, [0.5, 1.0]);
    press(&canvas, &mut state, at, now);
    if cfg!(target_os = "macos") {
        state.modifiers.meta = true;
    } else {
        state.modifiers.control = true;
    }
    let to = place(&canvas, [0.3, 0.6]);
    let lines = crate::input::LinesCache::default();
    let held = canvas.overlay(&state, &lines).shapes.len();
    let CurveEdit::Move { to, .. } = the_edit(&drag(&canvas, &mut state, to, now)) else {
        panic!("a move");
    };
    assert_eq!(to, [0.25, 0.5], "the grid has 4 steps each way");
    // The grid's 6 faint lines show only while the key is held.
    state.modifiers = Modifiers::default();
    assert_eq!(held - canvas.overlay(&state, &lines).shapes.len(), 6);
}

/// A drag up on a segment raises its bend from the bend it had, as far as
/// keeps its middle under the pointer; a double-click straightens it.
#[test]
fn a_segment_drag_bends_and_a_double_click_straightens() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let on_rise = place(&canvas, [0.25, 0.5]);
    assert_eq!(canvas.curve_at(TILE, on_rise), Some((CURVE, CurvePart::Segment(0))));
    press(&canvas, &mut state, on_rise, now);
    let up = curve_events(drag(&canvas, &mut state, on_rise + Vector::new(0.0, -10.0), now));
    let height = canvas.curve_parts(TILE, CURVE).unwrap().1.area().height;
    let CurveEdit::Bend { segment: 0, bend } = the_edit(&up) else {
        panic!("{up:?}");
    };
    let expected = 0.5 + 10.0 / (height * crate::curve_view::BEND_REACH);
    assert!((bend - expected).abs() < 1e-5, "{bend} for {expected}");
    release(&canvas, &mut state, on_rise, now);

    let mut state = self::state();
    press(&canvas, &mut state, on_rise, now);
    release(&canvas, &mut state, on_rise, now);
    let again = curve_events(press(&canvas, &mut state, on_rise, now + Duration::from_millis(100)));
    assert_eq!(again, [PRESSED, edit(CurveEdit::Bend { segment: 0, bend: 0.0 }, false)]);
    assert_eq!(curve_events(release(&canvas, &mut state, on_rise, now)), [RELEASED]);
}

/// A double-click on a point removes it, as one gesture.
#[test]
fn a_double_click_on_a_point_removes_it() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let at = place(&canvas, [0.5, 1.0]);
    press(&canvas, &mut state, at, now);
    release(&canvas, &mut state, at, now);
    let again = curve_events(press(&canvas, &mut state, at, now + Duration::from_millis(100)));
    assert_eq!(again, [PRESSED, edit(CurveEdit::Remove { point: 1 }, false)]);
}

/// A click on empty space adds a point at its place across, as one step;
/// the second press of a double-click adds nothing more; a drag there
/// moves the tile and adds nothing.
#[test]
fn a_click_on_space_adds_a_point_and_a_drag_moves_the_tile() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let space = place(&canvas, [0.75, 0.0]) + Vector::new(0.0, -2.0);
    press(&canvas, &mut state, space, now);
    let added = curve_events(release(&canvas, &mut state, space, now));
    assert_eq!(added.len(), 3);
    assert_eq!(added[0], PRESSED);
    let CurveEdit::Add { x } = the_edit(&added) else {
        panic!("an added point");
    };
    assert!((x - 0.75).abs() < 1e-4, "{x}");
    assert_eq!(added[2], RELEASED);
    let second = press(&canvas, &mut state, space, now + Duration::from_millis(100));
    let second = [second, release(&canvas, &mut state, space, now)].concat();
    assert!(curve_events(second).is_empty(), "the double-click adds one point");

    let mut state = self::state();
    press(&canvas, &mut state, space, now);
    let moved = [
        drag(&canvas, &mut state, space + Vector::new(30.0, 0.0), now),
        release(&canvas, &mut state, space + Vector::new(30.0, 0.0), now),
    ]
    .concat();
    let moved = curve_events(moved);
    assert!(
        moved.iter().any(|event| matches!(event, CanvasEvent::Move { .. })),
        "{moved:?}"
    );
    assert!(!moved.iter().any(|event| matches!(event, CanvasEvent::CurveEdit { .. })));
}

/// Escape during a drag that edited cancels it; one before any edit sends
/// nothing.
#[test]
fn escape_cancels_a_drag() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let at = place(&canvas, [0.5, 1.0]);
    press(&canvas, &mut state, at, now);
    drag(&canvas, &mut state, at + Vector::new(-20.0, 0.0), now);
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let escape = |state: &mut CanvasInput| {
        let mut out = Reaction::default();
        let key = Event::Key(KeyEvent::Pressed {
            key: Key::Escape,
            code: Code::Other,
            modifiers: Modifiers::default(),
            repeat: false,
            text: None,
        });
        canvas.handle(state, Some(&key), Some(at), bounds, now, &mut out);
        curve_events(out.events)
    };
    assert_eq!(
        escape(&mut state),
        [CanvasEvent::CurveCancel {
            module: TILE,
            widget: CURVE
        }]
    );
    assert!(curve_events(release(&canvas, &mut state, at, now)).is_empty());

    let mut state = self::state();
    press(&canvas, &mut state, at, now);
    assert!(escape(&mut state).is_empty());
}

/// A tile far enough out to draw only its header and jacks draws no
/// curve, so a press there is the tile's and edits nothing.
#[test]
fn a_curve_that_is_not_drawn_takes_no_press() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let at = place(&canvas, [0.5, 1.0]);
    let mut far = state();
    far.camera.zoom = 0.05;
    assert_eq!(canvas.steps(&far).of(TILE), crate::Detail::HeaderAndJacks);
    assert!(!matches!(canvas.hit(&far, at), Hit::Curve { .. }));
    assert!(matches!(canvas.hit(&state(), at), Hit::Curve { .. }));
}

/// Over a curve the hover text is the curve's own, the cursor says what a
/// drag does there, and the context menu is for the curve.
#[test]
fn a_curve_has_its_hover_text_cursor_and_menu() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let point = place(&canvas, [0.5, 1.0]);
    pointer(&canvas, &mut state, PointerEvent::Moved, point, now);
    assert_eq!(
        canvas.hover_target(&state),
        Some(crate::hover::HoverTarget::Control(TILE, CURVE))
    );
    assert_eq!(state.cursor(&canvas, true), Cursor::Crosshair);
    let segment = place(&canvas, [0.75, 0.5]);
    pointer(&canvas, &mut state, PointerEvent::Moved, segment, now);
    assert_eq!(state.cursor(&canvas, true), Cursor::ResizeVertical);
    let space = place(&canvas, [0.75, 0.0]) + Vector::new(0.0, -2.0);
    pointer(&canvas, &mut state, PointerEvent::Moved, space, now);
    assert_eq!(state.cursor(&canvas, true), Cursor::Grab);
    pointer(&canvas, &mut state, PointerEvent::Moved, point, now);
    let mut menu = pointer(
        &canvas,
        &mut state,
        PointerEvent::Pressed(PointerButton::Right),
        point,
        now,
    );
    menu.extend(pointer(
        &canvas,
        &mut state,
        PointerEvent::Released(PointerButton::Right),
        point,
        now,
    ));
    assert!(
        menu.iter().any(|event| matches!(
            event,
            CanvasEvent::TileMenu {
                module: TILE,
                widget: Some(CURVE),
                ..
            }
        )),
        "{menu:?}"
    );
}

/// A point dragged past where it can go stops there, so a drag back moves
/// it at once: across it stays between its neighbours, and up inside the
/// curve.
#[test]
fn a_point_dragged_past_its_limits_comes_back_at_once() {
    let (scene, views, selected) = (scene(), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let at = place(&canvas, [0.5, 1.0]);
    press(&canvas, &mut state, at, now);
    let (_, layout, _) = canvas.curve_parts(TILE, CURVE).unwrap();
    let area = layout.area();
    let far = at + Vector::new(-area.width * 2.0, -area.height * 2.0);
    let CurveEdit::Move { to, .. } = the_edit(&curve_events(drag(&canvas, &mut state, far, now))) else {
        panic!("a move");
    };
    assert_eq!(to, [0.0, 1.0], "held at the left neighbour and the top");
    let back = far + Vector::new(area.width * 0.1, area.height * 0.1);
    let CurveEdit::Move { to, .. } = the_edit(&curve_events(drag(&canvas, &mut state, back, now))) else {
        panic!("a move");
    };
    assert!((to[0] - 0.1).abs() < 1e-4 && (to[1] - 0.9).abs() < 1e-4, "{to:?}");
}

/// `views()` with a hold flag on the middle point, marker 0.
fn flagged_views() -> DataViews {
    let mut views = views();
    let mut data = views.curve(TILE, CURVE).unwrap().clone();
    data.flags = vec![crate::CurveFlag {
        marker: 0,
        label: "Hold".into(),
        point: 1,
        shape: crate::FlagShape::Point,
    }];
    views.set_curve(TILE, CURVE, data);
    views
}

/// A press on a marker's flag finds the flag, not the point under it, and
/// leaves the keys' part alone; a drag across moves the marker to the
/// point nearest the pointer, once for each point it passes, and a drag
/// that stays nearest its point edits nothing.
#[test]
fn a_flag_drag_moves_its_marker_to_the_nearest_point() {
    let (scene, views, selected) = (scene(), flagged_views(), [TILE].into_iter().collect());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let (_, layout, data) = canvas.curve_parts(TILE, CURVE).unwrap();
    let flag = crate::flag_places(data, &layout, &DARK)[0].flag.center();
    assert_eq!(canvas.curve_at(TILE, flag), Some((CURVE, CurvePart::Flag(0))));
    let mut state = state();
    let now = Instant::now();
    press(&canvas, &mut state, flag, now);
    assert_eq!(state.focus.curve_part().map(|focus| focus.part), None);
    let width = layout.area().width;
    // A little way right: still nearest the middle point.
    let near = drag(&canvas, &mut state, flag + Vector::new(width * 0.1, 0.0), now);
    assert!(curve_events(near).is_empty());
    // Past three quarters: nearest the last point.
    let moved = curve_events(drag(&canvas, &mut state, flag + Vector::new(width * 0.4, 0.0), now));
    assert_eq!(
        moved,
        vec![PRESSED, edit(CurveEdit::Mark { marker: 0, point: 2 }, true)]
    );
    let back = curve_events(drag(&canvas, &mut state, flag - Vector::new(width * 0.4, 0.0), now));
    assert_eq!(back, vec![edit(CurveEdit::Mark { marker: 0, point: 0 }, true)]);
    let end = curve_events(release(&canvas, &mut state, flag, now));
    assert_eq!(end, vec![RELEASED]);
}

/// A right-click on a curve's point opens the tile's menu for that point,
/// and one on a segment for the curve alone (panel-widgets.md, Curve,
/// Context menu).
#[test]
fn a_right_click_on_a_point_opens_its_menu() {
    let (scene, views, selected) = (scene(), views(), [TILE].into_iter().collect());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let now = Instant::now();
    let mut menu_point = |at: Point| {
        pointer(&canvas, &mut state, PointerEvent::Moved, at, now);
        let mut events = pointer(
            &canvas,
            &mut state,
            PointerEvent::Pressed(PointerButton::Right),
            at,
            now,
        );
        events.extend(pointer(
            &canvas,
            &mut state,
            PointerEvent::Released(PointerButton::Right),
            at,
            now,
        ));
        events.into_iter().find_map(|event| match event {
            CanvasEvent::TileMenu { widget, point, .. } => Some((widget, point)),
            _ => None,
        })
    };
    let middle = place(&canvas, [0.5, 1.0]);
    assert_eq!(menu_point(middle), Some((Some(CURVE), Some(1))));
    let on_fall = place(&canvas, [0.75, 0.5]);
    assert_eq!(menu_point(on_fall), Some((Some(CURVE), None)));
}

/// The hover text over a marker's flag says which marker it is, since its
/// word may not show; off the flag it says the curve's own words.
#[test]
fn the_hover_text_over_a_flag_names_its_marker() {
    let (scene, views, selected) = (scene(), flagged_views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let (_, layout, data) = canvas.curve_parts(TILE, CURVE).unwrap();
    let flag = crate::flag_places(data, &layout, &DARK)[0].flag.center();
    let mut state = state();
    pointer(&canvas, &mut state, PointerEvent::Moved, flag, Instant::now());
    let expected = "Hold marker. Drag sideways to another point.";
    assert_eq!(canvas.marker_words(&state, TILE, CURVE).as_deref(), Some(expected));
    let off = layout.to_world([0.9, 0.95]);
    pointer(&canvas, &mut state, PointerEvent::Moved, off, Instant::now());
    assert_eq!(canvas.marker_words(&state, TILE, CURVE), None);
}

/// The curve with both its ends pinned.
fn pinned_views() -> DataViews {
    let mut views = DataViews::default();
    let data = CurveData {
        points: vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]],
        bends: vec![0.0; 3],
        line: vec![[0.0, 0.0], [0.5, 1.0], [1.0, 0.0]],
        pinned: true,
        ..CurveData::default()
    };
    views.set_curve(TILE, CURVE, data);
    views
}

/// A press on a pinned end selects it, and a drag from there edits nothing.
/// The hover text says how to unpin it. The point between still moves.
#[test]
fn a_drag_on_a_pinned_end_moves_nothing() {
    let (scene, views, selected) = (scene(), pinned_views(), BTreeSet::from([TILE]));
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let now = Instant::now();
    let dragged = |from: [f32; 2]| {
        let mut state = state();
        let at = place(&canvas, from);
        press(&canvas, &mut state, at, now);
        let part = state.focus.curve_part().map(|focus| focus.part);
        let mut events = drag(&canvas, &mut state, at + Vector::new(0.0, 30.0), now);
        events.extend(release(&canvas, &mut state, at, now));
        (part, curve_events(events).is_empty())
    };
    assert_eq!(dragged([0.0, 0.0]), (Some(CurvePart::Point(0)), true));
    assert_eq!(dragged([1.0, 0.0]), (Some(CurvePart::Point(2)), true));
    assert_eq!(dragged([0.5, 1.0]), (Some(CurvePart::Point(1)), false));

    let mut state = state();
    let end = place(&canvas, [0.0, 0.0]);
    pointer(&canvas, &mut state, PointerEvent::Moved, end, now);
    let expected = "Pinned at 0. Unpin from the menu.";
    assert_eq!(canvas.pinned_words(&state, TILE, CURVE).as_deref(), Some(expected));
    let middle = place(&canvas, [0.5, 1.0]);
    pointer(&canvas, &mut state, PointerEvent::Moved, middle, now);
    assert_eq!(canvas.pinned_words(&state, TILE, CURVE), None);
}
