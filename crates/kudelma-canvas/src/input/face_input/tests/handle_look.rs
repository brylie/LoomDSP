//! Tests for how a handle looks and is taken: its glow, and its lifted form
//! (module-faces.md, The look of a handle).

use super::*;

/// A handle glows while the pointer is over it, and through a drag that
/// leaves it; the keys alone give no glow (module-faces.md, The look of a
/// handle).
#[test]
fn a_handle_glows_under_the_pointer_and_while_dragged() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None)])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let glow = kudelma_ui::paint::packed(DARK.handle_glow());
    let glows = |state: &CanvasInput| {
        let shapes = canvas.overlay(state, &LinesCache::default()).shapes;
        shapes.iter().filter(|s| s.border() == glow).count()
    };
    let mut state = CanvasInput {
        focus: FocusState::at(1, 0, true, FocusMode::Browse),
        ..CanvasInput::default()
    };
    assert_eq!(glows(&state), 0, "focused, with no pointer on it");
    let (_, layout, _) = canvas.face_parts(1, 0).expect("the face");
    let centre = state.camera.to_screen(layout.handle_centre(MIDDLE));
    let now = Instant::now();
    let send = |state: &mut CanvasInput, event, at| {
        drive(&canvas, state, &Event::Pointer(event), at, now);
    };
    send(&mut state, PointerEvent::Moved, centre);
    assert_eq!(glows(&state), 1, "under the pointer");
    send(&mut state, PointerEvent::Pressed(PointerButton::Left), centre);
    let away = Point::new(centre.x + 60.0, centre.y);
    send(&mut state, PointerEvent::Moved, away);
    assert!(!matches!(state.hover, Some(Hit::Handle { .. })), "the pointer left it");
    assert_eq!(glows(&state), 1, "while it is dragged");
    send(&mut state, PointerEvent::Released(PointerButton::Left), away);
    assert_eq!(glows(&state), 0, "let go");
}

/// A lifted handle is taken at its dot, where the player sees it, not at its
/// point; the press changes nothing, and a drag moves the value from where
/// it is, by the pointer's own travel, with no jump by the lift
/// (module-faces.md, The look of a handle).
#[test]
fn a_lifted_handle_is_taken_at_its_dot_with_no_jump() {
    let scene = Scene::new(vec![face_module(vec![handle(1, Some(2))])], Vec::new());
    let selected = BTreeSet::from([1]);
    let place = HandlePlace {
        lifted: Some(crate::face::Lift::Swing),
        ..MIDDLE
    };
    let values = values(&[place]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = CanvasInput::default();
    let (_, layout, _) = canvas.face_parts(1, 0).expect("the face");
    let taken = Hit::Handle {
        module: 1,
        widget: 0,
        handle: 0,
    };
    assert_eq!(canvas.hit(&state, layout.handle_centre(place)), taken);
    let past = Point::new(layout.handle_point(place).x, layout.handle_point(place).y + 4.0);
    assert_ne!(canvas.hit(&state, past), taken, "its target is round the dot");
    let (at, now) = (state.camera.to_screen(layout.handle_centre(place)), Instant::now());
    let mut send = |event, at| drive(&canvas, &mut state, &Event::Pointer(event), at, now);
    send(PointerEvent::Moved, at);
    let pressed = send(PointerEvent::Pressed(PointerButton::Left), at);
    assert!(set(&pressed).is_empty(), "{pressed:?}");
    let events = send(PointerEvent::Moved, Point::new(at.x, at.y - 1.0));
    let [(_, up)] = set(&events)[..] else {
        panic!("one value: {events:?}");
    };
    assert!((up - ValueDrag::KNOB.moved(0.5, 1.0, false)).abs() < 1e-6, "{up}");
}

/// Where a phase ring holds its marks, as between ticks or with motion
/// reduced, the glow is round the dot as it is drawn, not round the
/// handle's newest place.
#[test]
fn a_rings_glow_stays_round_the_dot_it_draws() {
    use crate::face::phase_ring::{RingLive, RingPicture, shift_place};
    let mut module = face_module(vec![handle(1, None)]);
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.archetype = crate::face::Archetype::PhaseRing(crate::RingRoom::One);
        face.readout_rows = 0;
    }
    let scene = Scene::new(vec![module], Vec::new());
    let selected = BTreeSet::from([1]);
    let mut values = values(&[]);
    let picture = crate::face::FacePicture::PhaseRing(RingPicture {
        two: true,
        ..RingPicture::default()
    });
    let face = FaceValue {
        handles: vec![shift_place(0.6)],
        picture,
        ..FaceValue::default()
    };
    let value = WidgetValue {
        face: Some(face),
        ..WidgetValue::default()
    };
    values.set(1, 0, value);
    let live = RingLive {
        shift: Some([0.1, 0.25]),
        ..RingLive::default()
    };
    values.set_ring_live(1, 0, live, vec![shift_place(0.6)]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let state = CanvasInput {
        hover: Some(Hit::Handle {
            module: 1,
            widget: 0,
            handle: 0,
        }),
        cursor: canvas
            .face_parts(1, 0)
            .map(|(_, layout, _)| layout.handle_centre(shift_place(0.25))),
        ..CanvasInput::default()
    };
    let shapes = canvas.overlay(&state, &LinesCache::default()).shapes;
    let glow = kudelma_ui::paint::packed(DARK.handle_glow());
    let glow = shapes.iter().find(|s| s.border() == glow).expect("a glow").rect();
    let (_, layout, _) = canvas.face_parts(1, 0).expect("the face");
    let dot = layout.handle_centre(shift_place(0.25));
    assert!((glow[0] + glow[2] * 0.5 - dot.x).abs() < 0.01);
    assert!((glow[1] + glow[3] * 0.5 - dot.y).abs() < 0.01);
}

/// Three dots hung from one point: a press between two takes the nearer one
/// as drawn, and inside the face the arrows walk them in the face's order,
/// not by where they hang (module-faces.md, The look of a handle, Handles
/// that would touch; A face as a focus stop).
#[test]
fn stacked_dots_take_the_nearer_press_and_keep_their_order() {
    use crate::face::Lift;
    let handles = vec![handle(1, None), handle(2, None), handle(3, None)];
    let scene = Scene::new(vec![face_module(handles)], Vec::new());
    let selected = BTreeSet::from([1]);
    let hung = |lifted| HandlePlace { lifted, ..MIDDLE };
    let places = [None, Some(Lift::Below), Some(Lift::BelowTwice)].map(hung);
    let values = values(&places);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let (_, layout, _) = canvas.face_parts(1, 0).expect("the face");
    let centres = places.map(|place| layout.handle_centre(place));
    for upper in 0..2 {
        let (a, b) = (centres[upper], centres[upper + 1]);
        assert!(a.y < b.y, "each hangs under the one before");
        let taken = |part: f32| {
            let at = Point::new(a.x, a.y + (b.y - a.y) * part);
            canvas.handle_at(1, at).map(|(_, handle)| handle)
        };
        assert_eq!(taken(0.45), Some(upper), "nearer the upper");
        assert_eq!(taken(0.55), Some(upper + 1), "nearer the lower");
    }
    // At the default zoom, a drag from each dot moves that dot's knob alone.
    for (index, centre) in centres.into_iter().enumerate() {
        let mut state = CanvasInput::default();
        state.camera.zoom = 0.82;
        let (at, now) = (state.camera.to_screen(centre), Instant::now());
        let mut send = |event, at| drive(&canvas, &mut state, &Event::Pointer(event), at, now);
        send(PointerEvent::Moved, at);
        send(PointerEvent::Pressed(PointerButton::Left), at);
        let moved = send(PointerEvent::Moved, Point::new(at.x + 20.0, at.y));
        let knobs: Vec<usize> = set(&moved).iter().map(|(knob, _)| *knob).collect();
        assert_eq!(knobs, [index + 1], "a drag from dot {index}");
    }
    let mut state = CanvasInput {
        focus: FocusState::at(1, 0, true, FocusMode::Browse),
        ..CanvasInput::default()
    };
    let now = Instant::now();
    let mut walk = |k| {
        let press = key(k, Modifiers::NONE, None, false);
        drive(&canvas, &mut state, &press, Point::ORIGIN, now);
        state.focus.face_handle().map(|face| face.handle)
    };
    let walked = [Key::Enter, Key::Down, Key::Down, Key::Up].map(&mut walk);
    assert_eq!(walked, [Some(0), Some(1), Some(2), Some(1)]);
}

/// A state space's handles are in the overlay, which is drawn over the live
/// path, while the pointer is on one; the reduced zoom has none
/// (module-faces.md, The shape form, Drawing).
#[test]
fn a_state_spaces_handle_is_drawn_over_its_path() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None)])], Vec::new());
    let selected = BTreeSet::new();
    let picture = crate::face::FacePicture::StateSpace(crate::StatePicture {
        signal: kudelma_style::SignalRole::Modulation,
        runs: Vec::new(),
        bars: vec![true],
        live: Vec::new(),
        tether: None,
        moving: false,
        image: false,
    });
    let value = WidgetValue {
        face: Some(FaceValue {
            handles: vec![MIDDLE],
            picture,
            ..FaceValue::default()
        }),
        ..WidgetValue::default()
    };
    let mut values = PanelValues::new();
    values.set(1, 0, value);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let bar = |zoom| {
        let mut state = CanvasInput {
            hover: Some(Hit::Handle {
                module: 1,
                widget: 0,
                handle: 0,
            }),
            ..CanvasInput::default()
        };
        state.camera.zoom = zoom;
        let shapes = canvas.overlay(&state, &LinesCache::default()).shapes;
        let size = DARK.faces.handle.bar;
        shapes.iter().filter(|shape| shape.rect()[2..] == size).count()
    };
    assert_eq!(bar(1.0), 1, "over the path");
    assert_eq!(bar(0.54), 0, "none at the reduced step");
}

/// At rest a picture shows no handle and no line that belongs to one. With the
/// pointer anywhere in the picture all of them show, small and plain. The one
/// under the pointer is large and in the value colour, and through a drag that
/// leaves the picture they stay. They go when the pointer leaves the tile or
/// the window (module-faces.md, The look of a handle).
#[test]
fn handles_show_only_while_a_player_is_in_the_picture() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None), handle(2, None)])], Vec::new());
    let selected = BTreeSet::new();
    let values = values(&[HandlePlace { x: 0.2, ..MIDDLE }, HandlePlace { x: 0.8, ..MIDDLE }]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let sides = |state: &CanvasInput| {
        let shapes = canvas.overlay(state, &LinesCache::default()).shapes;
        let handle = &DARK.faces.handle;
        let orange = kudelma_ui::paint::packed(DARK.roles.value);
        [(handle.size * handle.quiet, false), (handle.size, true)].map(|(side, lit)| {
            let sized = shapes.iter().filter(|s| (s.rect()[2] - side).abs() < 1e-3);
            sized
                .filter(|s| s.rect()[2] == s.rect()[3] && (s.fill() == orange) == lit)
                .count()
        })
    };
    let (_, layout, value) = canvas.face_parts(1, 0).expect("the face");
    let mut state = CanvasInput::default();
    let now = Instant::now();
    let shapes = canvas.overlay(&state, &LinesCache::default()).shapes;
    assert!(shapes.is_empty(), "none at rest, and no dashed line");
    let screen = |state: &CanvasInput, at| state.camera.to_screen(at);
    let send = |state: &mut CanvasInput, event, at| drive(&canvas, state, &Event::Pointer(event), at, now);
    let clear = screen(&state, Point::new(layout.plot.center_x(), layout.plot.y + 2.0));
    let first = screen(&state, layout.handle_centre(value.handles[0]));
    let outside = Point::new(-50.0, -50.0);
    send(&mut state, PointerEvent::Moved, clear);
    assert_eq!(sides(&state), [2, 0], "in the picture, on no handle");
    send(&mut state, PointerEvent::Moved, first);
    assert_eq!(sides(&state), [1, 1], "on the first");
    send(&mut state, PointerEvent::Pressed(PointerButton::Left), first);
    send(&mut state, PointerEvent::Moved, outside);
    assert_eq!(sides(&state), [1, 1], "a drag that left the picture");
    send(&mut state, PointerEvent::Released(PointerButton::Left), outside);
    assert_eq!(sides(&state), [0, 0], "let go outside");
    send(&mut state, PointerEvent::Moved, clear);
    assert_eq!(sides(&state), [2, 0]);
    send(&mut state, PointerEvent::LeftWindow, clear);
    assert_eq!(sides(&state), [0, 0], "out of the window");
}

/// The canvas asks for a redraw as the pointer enters a picture with handles,
/// leaves it for the rest of the tile, or leaves the window, so they come and go
/// at once, and not as it moves inside, where nothing changes.
#[test]
fn a_pointer_that_crosses_a_pictures_edge_redraws() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None)])], Vec::new());
    let selected = BTreeSet::new();
    let values = values(&[HandlePlace { x: 0.2, ..MIDDLE }]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let (_, layout, _) = canvas.face_parts(1, 0).expect("the face");
    let mut state = CanvasInput::default();
    let mut redraws = |event, at| {
        let mut out = Reaction::default();
        let (screen, bounds) = (
            state.camera.to_screen(at),
            Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
        );
        let event = Event::Pointer(event);
        canvas.handle(&mut state, Some(&event), Some(screen), bounds, Instant::now(), &mut out);
        out.redraw
    };
    let y = layout.plot.y + 2.0;
    let inside = Point::new(layout.plot.center_x(), y);
    let beside = Point::new(layout.area.x + layout.area.width + 2.0, y);
    redraws(PointerEvent::Moved, beside);
    assert!(redraws(PointerEvent::Moved, inside), "in");
    assert!(
        !redraws(PointerEvent::Moved, Point::new(inside.x + 3.0, y)),
        "along inside it"
    );
    assert!(redraws(PointerEvent::Moved, beside), "out to the tile");
    redraws(PointerEvent::Moved, inside);
    assert!(redraws(PointerEvent::LeftWindow, inside), "out of the window");
}

/// A handle's pointer shape gives the ways it moves, over it and through a
/// drag: sideways, up and down, or both (module-faces.md, The look of a
/// handle).
#[test]
fn the_pointer_says_which_way_a_handle_goes() {
    let mut level = handle(1, None);
    level.upright = true;
    let handles = [
        (handle(1, None), Cursor::ResizeHorizontal),
        (level, Cursor::ResizeVertical),
        (handle(1, Some(2)), Cursor::Crosshair),
    ];
    for (handle, shape) in handles {
        let scene = Scene::new(vec![face_module(vec![handle])], Vec::new());
        let selected = BTreeSet::new();
        let values = values(&[MIDDLE]);
        let canvas = CanvasModel::new(&scene, &selected).values(&values);
        let (_, layout, _) = canvas.face_parts(1, 0).expect("the face");
        let mut state = CanvasInput::default();
        let (at, now) = (state.camera.to_screen(layout.handle_centre(MIDDLE)), Instant::now());
        drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), at, now);
        assert_eq!(state.cursor(&canvas, true), shape, "over it");
        let press = Event::Pointer(PointerEvent::Pressed(PointerButton::Left));
        drive(&canvas, &mut state, &press, at, now);
        assert!(matches!(state.interaction, Interaction::Handle { .. }));
        assert_eq!(state.cursor(&canvas, true), shape, "dragged");
    }
}
