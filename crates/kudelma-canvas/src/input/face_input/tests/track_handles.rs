//! A handle with a track: a drag sets the value of the place it is dragged
//! to, so it stays under the pointer, and a press alone sets nothing
//! (module-faces.md, The bells form, The handle).

use super::*;

/// A track of 101 places: a knob position that falls from 0.9 to 0.1 across
/// the plot's first 90%, and infinity past it, where a drag leaves the value.
fn track() -> Vec<f32> {
    (0..=100)
        .map(|step| {
            let x = step as f32 / 100.0;
            if x < 0.9 { 0.9 - 0.8 * x / 0.9 } else { f32::INFINITY }
        })
        .collect()
}

/// The face's values with one handle at `place` and its `track`.
fn tracked(place: HandlePlace) -> PanelValues {
    let mut values = values(&[place]);
    values.set(
        1,
        0,
        WidgetValue {
            face: Some(FaceValue {
                handles: vec![place],
                tracks: vec![track()],
                ..FaceValue::default()
            }),
            ..WidgetValue::default()
        },
    );
    values
}

/// A press on the handle sets nothing; a drag sets the track's value at the
/// handle's place plus how far the pointer has moved, in both directions; past
/// the track's end the value stays.
#[test]
fn a_tracked_handle_stays_under_the_pointer() {
    let place = HandlePlace {
        x: 0.4,
        y: 0.5,
        shown: true,
        lifted: None,
    };
    let scene = Scene::new(vec![face_module(vec![handle(1, None)])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = tracked(place);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let module = scene.module(1).unwrap();
    let layout = crate::face::FaceLayout::curve(module.widget_bounds(0).unwrap(), 1);
    let mut state = CanvasInput::default();
    let now = Instant::now();
    let at = state.camera.to_screen(layout.handle_centre(place));
    drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), at, now);
    let pressed = drive(
        &canvas,
        &mut state,
        &Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        at,
        now,
    );
    assert!(set(&pressed).is_empty(), "a press alone sets nothing: {pressed:?}");
    // On screen a world pixel is the camera's zoom.
    let zoom = state.camera.to_screen(Point::new(1.0, 0.0)).x - state.camera.to_screen(Point::ORIGIN).x;
    let mut last = None;
    for share in [0.1f32, -0.25, 0.3] {
        let to = Point::new(at.x + share * layout.plot.width * zoom, at.y + 7.0);
        let events = drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), to, now);
        let changes = set(&events);
        let want = along_track(&track(), place.x + share).unwrap();
        assert_eq!(changes.len(), 1, "{share}: {events:?}");
        assert_eq!(changes[0].0, 1);
        assert!(
            (changes[0].1 - want).abs() < 1e-4,
            "{share}: {} for {want}",
            changes[0].1
        );
        last = Some(changes[0].1);
    }
    assert!(last.is_some());
    // Past the end, at 0.95 of the plot, nothing is set.
    let past = Point::new(at.x + 0.55 * layout.plot.width * zoom, at.y);
    let events = drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), past, now);
    assert!(set(&events).is_empty(), "{events:?}");
}

/// A drag right and back to the press's exact place sets the press's value
/// again, bit for bit, though the track reads a little off it there: the
/// knob is at 0.5 and the track at about 0.544 (module-faces.md, The bells
/// form, The handle).
#[test]
fn a_drag_back_to_the_press_sets_its_value_again() {
    let place = HandlePlace {
        x: 0.4,
        y: 0.5,
        shown: true,
        lifted: None,
    };
    let scene = Scene::new(vec![face_module(vec![handle(1, None)])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = tracked(place);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let module = scene.module(1).unwrap();
    let layout = crate::face::FaceLayout::curve(module.widget_bounds(0).unwrap(), 1);
    let mut state = CanvasInput::default();
    let now = Instant::now();
    let at = state.camera.to_screen(layout.handle_centre(place));
    drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), at, now);
    let press = Event::Pointer(PointerEvent::Pressed(PointerButton::Left));
    drive(&canvas, &mut state, &press, at, now);
    let zoom = state.camera.to_screen(Point::new(1.0, 0.0)).x - state.camera.to_screen(Point::ORIGIN).x;
    let right = Point::new(at.x + 0.2 * layout.plot.width * zoom, at.y);
    let away = set(&drive(
        &canvas,
        &mut state,
        &Event::Pointer(PointerEvent::Moved),
        right,
        now,
    ));
    assert_eq!(away.len(), 1, "{away:?}");
    let back = Point::new(at.x, at.y + 5.0);
    let back = set(&drive(
        &canvas,
        &mut state,
        &Event::Pointer(PointerEvent::Moved),
        back,
        now,
    ));
    assert_eq!(back.len(), 1, "{back:?}");
    assert_eq!(back[0].1.to_bits(), 0.5f32.to_bits(), "{}", back[0].1);
    assert!((along_track(&track(), place.x).unwrap() - 0.5).abs() > 0.01);
}

/// The track reads between its places, and infinity reads as no value.
#[test]
fn a_track_reads_between_its_places() {
    let track = [0.0, 1.0, f32::INFINITY];
    assert_eq!(along_track(&track, 0.25), Some(0.5));
    assert_eq!(along_track(&track, -1.0), Some(0.0));
    assert_eq!(along_track(&track, 0.75), None);
    assert_eq!(along_track(&track, 1.0), None);
    assert_eq!(along_track(&track, 0.5), Some(1.0));
    assert_eq!(along_track(&[], 0.5), None);
}

/// An upright handle's track is read up the plot: a drag up or down sets the
/// track's value at the handle's height plus how far the pointer has moved up,
/// and a move sideways sets nothing, as a hi-hat's top plate follows the
/// pointer (module-faces.md, The body form, Two plates).
#[test]
fn an_upright_tracked_handle_stays_under_the_pointer() {
    let place = HandlePlace {
        x: 0.5,
        y: 0.4,
        shown: true,
        lifted: None,
    };
    let upright = HandleView {
        upright: true,
        ..handle(1, None)
    };
    let scene = Scene::new(vec![face_module(vec![upright])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = tracked(place);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let layout = crate::face::FaceLayout::curve(scene.module(1).unwrap().widget_bounds(0).unwrap(), 1);
    let mut state = CanvasInput::default();
    let now = Instant::now();
    let at = state.camera.to_screen(layout.handle_centre(place));
    drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), at, now);
    let press = Event::Pointer(PointerEvent::Pressed(PointerButton::Left));
    assert!(set(&drive(&canvas, &mut state, &press, at, now)).is_empty());
    let zoom = state.camera.to_screen(Point::new(0.0, 1.0)).y - state.camera.to_screen(Point::ORIGIN).y;
    let sideways = Point::new(at.x + 30.0, at.y);
    assert!(
        set(&drive(
            &canvas,
            &mut state,
            &Event::Pointer(PointerEvent::Moved),
            sideways,
            now
        ))
        .is_empty()
    );
    for share in [0.2f32, -0.3, 0.1] {
        // Up the plot is up the screen.
        let to = Point::new(at.x, at.y - share * layout.plot.height * zoom);
        let changes = set(&drive(
            &canvas,
            &mut state,
            &Event::Pointer(PointerEvent::Moved),
            to,
            now,
        ));
        let want = along_track(&track(), place.y + share).unwrap();
        assert_eq!(changes.len(), 1, "{share}: {changes:?}");
        assert!(
            (changes[0].1 - want).abs() < 1e-4,
            "{share}: {} for {want}",
            changes[0].1
        );
    }
}

/// A drag is no click: a second press soon after it on the same handle starts
/// a drag and resets nothing, whether the handle has a track or moves by its
/// knob's throw. Two presses with only a small shake between them still reset.
#[test]
fn a_press_soon_after_a_drag_resets_nothing() {
    let place = HandlePlace { x: 0.4, ..MIDDLE };
    let scene = Scene::new(vec![face_module(vec![handle(1, None)])], Vec::new());
    let selected = BTreeSet::from([1]);
    for values in [tracked(place), values(&[place])] {
        let canvas = CanvasModel::new(&scene, &selected).values(&values);
        let (_, layout, _) = canvas.face_parts(1, 0).expect("the face");
        for (across, resets) in [(40.0, false), (2.0, true)] {
            let mut state = CanvasInput::default();
            let (at, now) = (state.camera.to_screen(layout.handle_centre(place)), Instant::now());
            let to = Point::new(at.x + across, at.y);
            let mut send = |event, at| drive(&canvas, &mut state, &Event::Pointer(event), at, now);
            send(PointerEvent::Moved, at);
            send(PointerEvent::Pressed(PointerButton::Left), at);
            send(PointerEvent::Moved, to);
            send(PointerEvent::Released(PointerButton::Left), to);
            send(PointerEvent::Moved, at);
            let events = send(PointerEvent::Pressed(PointerButton::Left), at);
            let reset = events
                .iter()
                .any(|event| matches!(event, CanvasEvent::ResetControl { .. }));
            assert_eq!(reset, resets, "{across} px: {events:?}");
        }
    }
}
