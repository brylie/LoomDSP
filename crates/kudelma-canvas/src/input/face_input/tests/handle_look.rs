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

/// A state space's handles are in the overlay too, which is drawn over the
/// live path, with no pointer or focus on them; the reduced zoom has none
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
        let mut state = CanvasInput::default();
        state.camera.zoom = zoom;
        let shapes = canvas.overlay(&state, &LinesCache::default()).shapes;
        let size = DARK.faces.handle.bar;
        shapes.iter().filter(|shape| shape.rect()[2..] == size).count()
    };
    assert_eq!(bar(1.0), 1, "over the path");
    assert_eq!(bar(0.54), 0, "none at the reduced step");
}
