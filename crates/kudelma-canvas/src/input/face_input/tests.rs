//! Tests for a face's keys and handles (module-faces.md, A face as a focus
//! stop, The response curve's handle).

use super::super::focus::{FocusMode, FocusState};
use super::super::panel_input::{KeyPress, focusable};
use super::*;
use crate::WidgetValue;
use crate::face::{AxisView, FaceValue, FaceView, HandlePlace, HandleView};
use crate::scene::{ModuleView, PanelView, WidgetView};

/// A widget of `kind` at column `x`, row `y`.
fn widget(kind: WidgetViewKind, x: u8, y: u8) -> WidgetView {
    WidgetView {
        takes_modulation: crate::scene::tests::takes_modulation(&kind),
        level: false,
        joined: None,
        kind,
        x,
        y,
        label: "Cutoff".into(),
        hover: crate::scene::HoverText::default(),
        hidden: false,
        exposed: false,
        inert: false,
        unused: None,
        given_size: None,
    }
}

/// A handle on the knobs at `along` and, if given, `across`.
fn handle(along: usize, across: Option<usize>) -> HandleView {
    let axis = |twin| AxisView {
        label: "Cutoff".into(),
        param: format!("p{twin}"),
        twin,
        second: false,
        widest: "20000 Hz".into(),
    };
    HandleView {
        axes: std::iter::once(axis(along)).chain(across.map(axis)).collect(),
        ..HandleView::default()
    }
}

/// A filter-like tile: a face with `handles` over knobs 1, 2, and 3.
fn face_module(handles: Vec<HandleView>) -> ModuleView {
    let face = FaceView {
        archetype: crate::face::Archetype::ResponseCurve,
        width: 9,
        height: 6,
        handles,
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: "SVF response curve".into(),
    };
    ModuleView {
        size: None,
        unknown: false,
        voices: 1,
        id: 1,
        title: "SVF".into(),
        hover: crate::scene::HoverText::default(),
        icon: None,
        position: Point::ORIGIN,
        inputs: Vec::new(),
        outputs: Vec::new(),
        panel: PanelView {
            width: 9,
            height: 9,
            widgets: vec![
                widget(WidgetViewKind::Face(Box::new(face)), 0, 0),
                widget(WidgetViewKind::Knob { steps: 0 }, 0, 6),
                widget(WidgetViewKind::Knob { steps: 0 }, 3, 6),
                widget(WidgetViewKind::Knob { steps: 0 }, 6, 6),
            ],
            ..PanelView::default()
        },
    }
}

/// Values: each knob at 0.5, and the face's handles at `places`.
fn values(places: &[HandlePlace]) -> PanelValues {
    let mut values = PanelValues::new();
    for knob in 1..=3 {
        values.set(
            1,
            knob,
            WidgetValue {
                position: 0.5,
                ..WidgetValue::default()
            },
        );
    }
    values.set(
        1,
        0,
        WidgetValue {
            face: Some(FaceValue {
                handles: places.to_vec(),
                ..FaceValue::default()
            }),
            ..WidgetValue::default()
        },
    );
    values
}

/// A key press, with `text` for a typing key and the repeat flag.
fn key(key: Key, modifiers: Modifiers, text: Option<&str>, repeat: bool) -> Event {
    Event::Key(KeyEvent::Pressed {
        key,
        modifiers,
        text: text.map(Into::into),
        repeat,
        code: kudelma_ui_core::Code::Other,
    })
}

/// Sends `event` with the pointer at `at`, and returns what the canvas
/// reported.
fn drive(
    canvas: &CanvasModel<'_>,
    state: &mut CanvasInput,
    event: &Event,
    at: Point,
    now: Instant,
) -> Vec<CanvasEvent> {
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let mut out = Reaction::default();
    canvas.handle(state, Some(event), Some(at), bounds, now, &mut out);
    out.events
}

/// The knob and position each SetControl in `events` sets.
fn set(events: &[CanvasEvent]) -> Vec<(usize, f32)> {
    events
        .iter()
        .filter_map(|event| match event {
            CanvasEvent::SetControl { widget, position, .. } => Some((*widget, *position)),
            _ => None,
        })
        .collect()
}

const MIDDLE: HandlePlace = HandlePlace {
    x: 0.5,
    y: 0.5,
    shown: true,
};

/// The face is one focus stop, before the controls, in Tab order
/// (module-faces.md, A face as a focus stop).
#[test]
fn the_face_is_one_stop_before_the_controls() {
    let module = face_module(vec![handle(1, Some(2))]);
    assert_eq!(focusable(&module.panel), [0, 1, 2, 3]);
    assert!(!module.panel.widgets[0].is_control());
    assert!(module.panel.widgets[0].is_focus_stop());
}

/// Left and Right move the cutoff, and Up and Down the resonance, each press
/// exactly as an arrow on that knob, Shift finer; Home, End, and the Page
/// keys are not the handle's (module-faces.md, The response curve's
/// handle).
#[test]
fn a_handles_arrows_are_its_twins_arrows() {
    let scene = Scene::new(vec![face_module(vec![handle(1, Some(2))])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let knob = WidgetViewKind::Knob { steps: 0 };
    let step = |up, fine| arrow_step(&knob, ControlPart::Main, 0.5, 0.0, up, fine).unwrap().0;
    let now = Instant::now();
    let at = Point::new(400.0, 300.0);
    for (pressed, modifiers, expected) in [
        (Key::Right, Modifiers::NONE, (1, step(true, false))),
        (Key::Left, Modifiers::NONE, (1, step(false, false))),
        (Key::Up, Modifiers::NONE, (2, step(true, false))),
        (Key::Down, Modifiers::NONE, (2, step(false, false))),
        (
            Key::Right,
            Modifiers {
                shift: true,
                ..Modifiers::NONE
            },
            (1, step(true, true)),
        ),
    ] {
        let mut state = CanvasInput {
            focus: FocusState::at(1, 0, true, FocusMode::Browse),
            ..CanvasInput::default()
        };
        let events = drive(&canvas, &mut state, &key(pressed, modifiers, None, false), at, now);
        assert_eq!(set(&events), [expected], "{pressed:?} {modifiers:?}");
        assert_eq!(state.focus.control(), Some((1, 0)), "the face keeps its focus");
    }
    for pressed in [Key::Home, Key::End, Key::PageUp, Key::PageDown] {
        let mut state = CanvasInput {
            focus: FocusState::at(1, 0, true, FocusMode::Browse),
            ..CanvasInput::default()
        };
        let mut out = Reaction::default();
        let press = KeyPress {
            key: &pressed,
            modifiers: Modifiers::NONE,
            text: None,
            repeat: false,
        };
        let used = canvas.face_keys(&mut state, press, now, &mut out);
        assert!(!used, "{pressed:?} goes on to the canvas");
    }
}

/// A one-axis handle, as One-Pole's, moves its one parameter with Up and
/// Down too, as on its knob.
#[test]
fn a_one_axis_handle_moves_along_with_every_arrow() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None)])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = CanvasInput {
        focus: FocusState::at(1, 0, true, FocusMode::Browse),
        ..CanvasInput::default()
    };
    let events = drive(
        &canvas,
        &mut state,
        &key(Key::Up, Modifiers::NONE, None, false),
        Point::ORIGIN,
        Instant::now(),
    );
    assert_eq!(set(&events).len(), 1);
    assert_eq!(set(&events)[0].0, 1);
}

/// S on a focused face asks for its whole line once per press: a held S
/// posts nothing more, and a second press posts again
/// (module-faces.md, Reading a face's whole state).
#[test]
fn s_reads_the_face_once_per_press() {
    let scene = Scene::new(vec![face_module(vec![handle(1, Some(2))])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = CanvasInput {
        focus: FocusState::at(1, 0, true, FocusMode::Browse),
        ..CanvasInput::default()
    };
    let reads = |events: &[CanvasEvent]| {
        events
            .iter()
            .filter(|e| matches!(e, CanvasEvent::ReadFace { module: 1, widget: 0 }))
            .count()
    };
    let now = Instant::now();
    let s = |repeat| key(Key::Character('s'), Modifiers::NONE, Some("s"), repeat);
    assert_eq!(reads(&drive(&canvas, &mut state, &s(false), Point::ORIGIN, now)), 1);
    assert_eq!(reads(&drive(&canvas, &mut state, &s(true), Point::ORIGIN, now)), 0);
    assert_eq!(reads(&drive(&canvas, &mut state, &s(false), Point::ORIGIN, now)), 1);
    // S on a knob posts nothing.
    let mut knob = CanvasInput {
        focus: FocusState::at(1, 1, true, FocusMode::Browse),
        ..CanvasInput::default()
    };
    assert_eq!(reads(&drive(&canvas, &mut knob, &s(false), Point::ORIGIN, now)), 0);
}

/// A face with several handles has an inside: Enter goes in, the arrows
/// move between handles and stop at the ends, Space grabs and the arrows
/// then move the handle, Escape lets go, and Escape again leaves
/// (panel-widgets.md, rule 4).
#[test]
fn a_face_with_several_handles_has_an_inside() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None), handle(2, Some(3))])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE, MIDDLE]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = CanvasInput {
        focus: FocusState::at(1, 0, true, FocusMode::Browse),
        ..CanvasInput::default()
    };
    let now = Instant::now();
    let press = |state: &mut CanvasInput, k| {
        drive(
            &canvas,
            state,
            &key(k, Modifiers::NONE, None, false),
            Point::ORIGIN,
            now,
        )
    };
    assert!(set(&press(&mut state, Key::Right)).is_empty(), "outside, nothing moves");
    press(&mut state, Key::Enter);
    assert_eq!(state.focus.face_handle().map(|f| f.handle), Some(0));
    press(&mut state, Key::Right);
    press(&mut state, Key::Right);
    assert_eq!(
        state.focus.face_handle().map(|f| f.handle),
        Some(1),
        "it stops at the end"
    );
    press(&mut state, Key::Space);
    assert_eq!(
        set(&press(&mut state, Key::Up)),
        [(
            3,
            arrow_step(
                &WidgetViewKind::Knob { steps: 0 },
                ControlPart::Main,
                0.5,
                0.0,
                true,
                false
            )
            .unwrap()
            .0
        )]
    );
    press(&mut state, Key::Escape);
    assert_eq!(state.focus.face_handle().map(|f| f.grab), Some(false));
    press(&mut state, Key::Escape);
    assert_eq!(state.focus.face_handle(), None);
    assert_eq!(state.focus.control(), Some((1, 0)));
}

/// A still picture can have the keys on one handle of a face.
#[test]
fn a_still_has_the_keys_on_a_handle() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None), handle(2, Some(3))])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE, MIDDLE]);
    let still = |handle| super::super::Still {
        focus: Some((1, 0)),
        handle,
        ..super::super::Still::default()
    };
    let canvas = CanvasModel::new(&scene, &selected)
        .values(&values)
        .still(still(Some(1)));
    let state = CanvasInput::still(&canvas, still(Some(1)), Instant::now());
    assert_eq!(state.focus.face_handle().map(|f| (f.handle, f.grab)), Some((1, false)));
    let face = CanvasInput::still(&canvas, still(None), Instant::now());
    assert_eq!(face.focus.face_handle(), None, "the face itself");
    assert_eq!(face.focus.control(), Some((1, 0)));
}

/// A press on a handle takes it, ahead of the tile, and a drag moves its
/// parameters through their knobs' throw without moving the tile; a press
/// on the face away from the handle is the tile's (module-faces.md, A face
/// as a focus stop).
#[test]
fn a_drag_on_a_handle_moves_its_twins_and_not_the_tile() {
    let scene = Scene::new(vec![face_module(vec![handle(1, Some(2))])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let module = scene.module(1).unwrap();
    let layout = crate::face::FaceLayout::curve(module.widget_bounds(0).unwrap(), 1);
    let centre = layout.handle_centre(MIDDLE);
    let mut state = CanvasInput::default();
    let now = Instant::now();
    let to_screen = |state: &CanvasInput, world: Point| state.camera.to_screen(world);
    let at = to_screen(&state, centre);
    assert_eq!(
        canvas.hit(&state, centre),
        Hit::Handle {
            module: 1,
            widget: 0,
            handle: 0
        }
    );
    drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), at, now);
    drive(
        &canvas,
        &mut state,
        &Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        at,
        now,
    );
    assert!(
        matches!(state.interaction, Interaction::Handle { .. }),
        "{:?}",
        state.interaction
    );
    let moved = Point::new(at.x + 20.0, at.y - 10.0);
    let events = drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), moved, now);
    let changes = set(&events);
    assert_eq!(changes.len(), 2, "{events:?}");
    assert_eq!(changes[0].0, 1);
    assert!((changes[0].1 - ValueDrag::KNOB.moved(0.5, 20.0, false)).abs() < 1e-6);
    assert_eq!(changes[1].0, 2);
    assert!((changes[1].1 - ValueDrag::KNOB.moved(0.5, 10.0, false)).abs() < 1e-6);
    assert!(
        !events.iter().any(|e| matches!(e, CanvasEvent::Move { .. })),
        "the tile stays"
    );
    drive(
        &canvas,
        &mut state,
        &Event::Pointer(PointerEvent::Released(PointerButton::Left)),
        moved,
        now,
    );
    // Away from the handle, the face belongs to the tile.
    let away = layout.at(0.05, 0.95);
    assert_eq!(canvas.hit(&state, away), Hit::Module(1));
}

/// A focused face's ring, and a focused handle's at either end of its axis,
/// on a response curve and on a taps face, unsigned and signed, are the
/// focus ring's width on screen within 0.1 px and lie inside the
/// face's area: with the outer edge at least 2 px in at 100% and at the
/// default zoom, and never past its edge at `MIN_ZOOM`, where the focused
/// tile still draws at Full (module-faces.md, Its rings never cross a
/// neighbour; visual-system.md, Selection and focus, On screen at every
/// zoom).
#[test]
fn every_face_ring_lies_inside_the_face() {
    use crate::face::Archetype;
    for archetype in [
        Archetype::ResponseCurve,
        Archetype::Taps { signed: false, band: 0 },
        Archetype::Taps { signed: true, band: 0 },
    ] {
        rings_inside(archetype);
    }
}

/// [`every_face_ring_lies_inside_the_face`] for one archetype: a taps face
/// has one axis per handle, its handles kept one radius inside the plot.
fn rings_inside(archetype: crate::face::Archetype) {
    let across = matches!(archetype, crate::face::Archetype::ResponseCurve).then_some(2);
    let mut module = face_module(vec![handle(1, across)]);
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.archetype = archetype;
    }
    let scene = Scene::new(vec![module], Vec::new());
    let selected = BTreeSet::from([1]);
    let area = scene.module(1).unwrap().widget_bounds(0).unwrap();
    for zoom in [1.0, DARK.default_zoom(), crate::MIN_ZOOM] {
        for (place, picked) in [
            (MIDDLE, false),
            (
                HandlePlace {
                    x: 0.0,
                    y: 0.0,
                    shown: true,
                },
                true,
            ),
            (
                HandlePlace {
                    x: 1.0,
                    y: 1.0,
                    shown: true,
                },
                true,
            ),
        ] {
            let values = values(&[place]);
            let canvas = CanvasModel::new(&scene, &selected).values(&values);
            let mut state = CanvasInput {
                focus: FocusState::at(1, 0, true, FocusMode::Browse),
                ..CanvasInput::default()
            };
            state.camera.zoom = zoom;
            if picked {
                state
                    .focus
                    .set_face_handle(Some(super::super::focus::FaceFocus { handle: 0, grab: false }));
            }
            let overlay = canvas.overlay(&state, &LinesCache::default());
            let focus = kudelma_ui::paint::packed(DARK.roles.focus);
            let rings: Vec<[f32; 4]> = overlay
                .shapes
                .iter()
                .filter(|s| s.border() == focus)
                .map(|s| s.rect())
                .collect();
            assert_eq!(rings.len(), 1, "{archetype:?}: one ring at {zoom}: {rings:?}");
            let width = overlay
                .shapes
                .iter()
                .find(|s| s.border() == focus)
                .map(|s| s.border_width() * zoom)
                .unwrap();
            assert!(
                (width - DARK.chrome.focus.width).abs() <= 0.1,
                "the ring is {width} px on screen at {zoom}"
            );
            let [x, y, w, h] = rings[0];
            // 2 px in where the face has room; at `MIN_ZOOM` the face is a
            // few pixels across, and the ring stays inside it, never past
            // its edge.
            let inset = if zoom < DARK.default_zoom() {
                -1e-4
            } else {
                2.0 / zoom - 1e-4
            };
            assert!(
                x >= area.x + inset
                    && y >= area.y + inset
                    && x + w <= area.x + area.width - inset
                    && y + h <= area.y + area.height - inset,
                "{archetype:?}: {:?} inside {area:?} at {zoom}",
                rings[0]
            );
        }
    }
}

/// A press on a one-handle face's handle, then an arrow, moves the handle:
/// a face with one handle has no inside to move between.
#[test]
fn a_click_then_an_arrow_moves_a_lone_handle() {
    let scene = Scene::new(vec![face_module(vec![handle(1, Some(2))])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let module = scene.module(1).unwrap();
    let layout = crate::face::FaceLayout::curve(module.widget_bounds(0).unwrap(), 1);
    let mut state = CanvasInput::default();
    let at = state.camera.to_screen(layout.handle_centre(MIDDLE));
    let now = Instant::now();
    drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), at, now);
    drive(
        &canvas,
        &mut state,
        &Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        at,
        now,
    );
    drive(
        &canvas,
        &mut state,
        &Event::Pointer(PointerEvent::Released(PointerButton::Left)),
        at,
        now,
    );
    assert!(state.focus.face_handle().is_some(), "the press picked the handle");
    let events = drive(
        &canvas,
        &mut state,
        &key(Key::Right, Modifiers::NONE, None, false),
        at,
        now,
    );
    assert_eq!(set(&events).len(), 1, "{events:?}");
    assert_eq!(set(&events)[0].0, 1, "the cutoff's knob moves");
}

/// Two presses on two handles of one face soon after each other are two
/// presses, not a double-click; two on one handle reset it.
#[test]
fn a_double_click_is_two_presses_on_one_handle() {
    let places = [
        HandlePlace {
            x: 0.2,
            y: 0.5,
            shown: true,
        },
        HandlePlace {
            x: 0.8,
            y: 0.5,
            shown: true,
        },
    ];
    let scene = Scene::new(vec![face_module(vec![handle(1, None), handle(2, Some(3))])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&places);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let module = scene.module(1).unwrap();
    let layout = crate::face::FaceLayout::curve(module.widget_bounds(0).unwrap(), 1);
    let mut state = CanvasInput::default();
    let now = Instant::now();
    let press = |state: &mut CanvasInput, place: HandlePlace| {
        let at = state.camera.to_screen(layout.handle_centre(place));
        drive(&canvas, state, &Event::Pointer(PointerEvent::Moved), at, now);
        let mut events = drive(
            &canvas,
            state,
            &Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
            at,
            now,
        );
        events.extend(drive(
            &canvas,
            state,
            &Event::Pointer(PointerEvent::Released(PointerButton::Left)),
            at,
            now,
        ));
        events
    };
    let resets = |events: &[CanvasEvent]| {
        events
            .iter()
            .filter(|e| matches!(e, CanvasEvent::ResetControl { .. }))
            .count()
    };
    press(&mut state, places[0]);
    assert_eq!(
        resets(&press(&mut state, places[1])),
        0,
        "another handle is no double-click"
    );
    assert_eq!(
        resets(&press(&mut state, places[1])),
        2,
        "the same handle resets both its axes"
    );
}

/// A handle is drawn only at Full, so at the Reduced step a press there is
/// the tile's (panel-widgets.md, rule 9).
#[test]
fn a_handle_at_reduced_takes_no_press() {
    let scene = Scene::new(vec![face_module(vec![handle(1, Some(2))])], Vec::new());
    let none = BTreeSet::new();
    let values = values(&[MIDDLE]);
    let canvas = CanvasModel::new(&scene, &none).values(&values);
    let layout = crate::face::FaceLayout::curve(scene.module(1).unwrap().widget_bounds(0).unwrap(), 1);
    let centre = layout.handle_centre(MIDDLE);
    let mut state = CanvasInput::default();
    assert!(matches!(canvas.hit(&state, centre), Hit::Handle { .. }), "at Full");
    let zooms = DARK.detail_zooms();
    state.camera.zoom = (zooms.full + zooms.reduced) * 0.5;
    assert_eq!(canvas.steps(&state).of(1), Detail::Reduced);
    assert_eq!(canvas.hit(&state, centre), Hit::Module(1), "at Reduced");
}

/// The legend names each drawn response after its line sample, in its own
/// slot under the graph, in the text colour and with no backing, and leaves
/// the slot of a response that is not drawn empty (module-faces.md, H3).
#[test]
fn the_legend_names_each_drawn_response_in_its_slot() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let mut module = face_module(vec![handle(1, Some(2))]);
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.width = 11;
        face.height = 8;
        face.legend = ["Lowpass", "Bandpass", "Highpass"]
            .iter()
            .enumerate()
            .map(|(output, name)| crate::face::LegendSlot {
                output,
                name: (*name).into(),
            })
            .collect();
    }
    let scene = Scene::new(vec![module], Vec::new());
    let module = scene.module(1).unwrap();
    let face = module.panel.widgets[0].face().unwrap();
    let layout = crate::face::FaceLayout::new(module.widget_bounds(0).unwrap(), face);
    let selected = BTreeSet::from([1]);
    let mut values = values(&[MIDDLE]);
    let curve = |output: usize| crate::face::FaceCurve {
        name: String::new(),
        output,
        points: crate::face::FaceCurve::even(&[0.5; 9]),
        columns: Vec::new(),
    };
    values.set(
        1,
        0,
        WidgetValue {
            face: Some(FaceValue {
                curves: vec![curve(0), curve(2)],
                handles: vec![MIDDLE],
                ..FaceValue::default()
            }),
            ..WidgetValue::default()
        },
    );
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let state = CanvasInput::default();
    let mut recorder = Recorder::default();
    canvas.paint_tile_text_for_tests(
        &state,
        &values,
        Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
        &mut recorder,
    );
    let named = |name: &str| {
        recorder.painted.iter().find_map(|p| match p {
            Painted::Text { text, run } if text == name => Some((run.anchor, run.colour)),
            _ => None,
        })
    };
    for (slot, name) in [(0, "Lowpass"), (2, "Highpass")] {
        let (position, colour) = named(name).expect(name);
        let slot = layout.legend_slot(slot).unwrap();
        assert!(slot.contains(position), "{name} at {position:?} in {slot:?}");
        assert!(position.x >= slot.x + DARK.faces.legend.sample + DARK.faces.legend.gap);
        assert_eq!(colour, DARK.surfaces.text);
    }
    assert_eq!(named("Bandpass"), None, "its slot is empty");
    let well = DARK.surfaces.face_well;
    assert!(
        recorder
            .painted
            .iter()
            .all(|p| !matches!(p, Painted::Quad(quad) if quad.fill == well)),
        "no backing hides a curve"
    );
}

/// While a response is drawn thicker, the handle is drawn again over it, so
/// the handle is on top of every curve (module-faces.md, H3).
#[test]
fn the_handle_stays_over_a_thicker_curve() {
    let scene = Scene::new(vec![face_module(vec![handle(1, Some(2))])], Vec::new());
    let mut values = values(&[MIDDLE]);
    values.set(
        1,
        0,
        WidgetValue {
            face: Some(FaceValue {
                curves: vec![crate::face::FaceCurve {
                    name: String::new(),
                    output: 0,
                    points: crate::face::FaceCurve::even(&[0.5; 9]),
                    columns: Vec::new(),
                }],
                handles: vec![MIDDLE],
                ..FaceValue::default()
            }),
            ..WidgetValue::default()
        },
    );
    let selected = BTreeSet::from([1]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = CanvasInput::default();
    let overlay = |state: &CanvasInput| canvas.overlay(state, &LinesCache::default()).shapes;
    let value = kudelma_ui::paint::packed(DARK.roles.value);
    assert!(overlay(&state).iter().all(|s| s.fill() != value), "nothing at rest");
    state.focus = FocusState::at(1, 0, true, FocusMode::Browse);
    let shapes = overlay(&state);
    let audio = kudelma_ui::paint::packed(DARK.signal(kudelma_style::SignalRole::Audio));
    let curve = shapes
        .iter()
        .rposition(|s| s.fill() == audio)
        .expect("the thicker curve");
    let handle = shapes.iter().rposition(|s| s.fill() == value).expect("the handle");
    assert!(curve < handle, "the handle over the curve");
}

/// A press on a handle gives the face the focus with no ring, as a press on
/// its knob twin does: the canvas rings keyboard focus only
/// (module-faces.md, A face as a focus stop).
#[test]
fn a_press_on_a_handle_shows_no_ring() {
    let scene = Scene::new(vec![face_module(vec![handle(1, Some(2))])], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let layout = crate::face::FaceLayout::curve(scene.module(1).unwrap().widget_bounds(0).unwrap(), 1);
    let mut state = CanvasInput::default();
    let at = state.camera.to_screen(layout.handle_centre(MIDDLE));
    let now = Instant::now();
    drive(&canvas, &mut state, &Event::Pointer(PointerEvent::Moved), at, now);
    drive(
        &canvas,
        &mut state,
        &Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
        at,
        now,
    );
    drive(
        &canvas,
        &mut state,
        &Event::Pointer(PointerEvent::Released(PointerButton::Left)),
        at,
        now,
    );
    assert_eq!(state.focus.control(), Some((1, 0)), "the face has the focus");
    let focus = kudelma_ui::paint::packed(DARK.roles.focus);
    let overlay = canvas.overlay(&state, &LinesCache::default());
    assert!(overlay.shapes.iter().all(|s| s.border() != focus), "no ring");
}

/// A readout's number, every digit one width, starts one space after its
/// label, in a box as wide as its widest value, so a value that changes from
/// 800 Hz to 1200 Hz keeps its start, and the readout after it does not move
/// (module-faces.md, rule 8).
#[test]
fn a_readouts_number_keeps_its_place() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    // A face wide enough for both readouts on one row.
    let mut module = face_module(vec![handle(1, Some(2))]);
    module.panel.width = 15;
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.width = 15;
    }
    let scene = Scene::new(vec![module], Vec::new());
    let none = BTreeSet::new();
    let place = HandlePlace {
        x: 0.5,
        y: 0.5,
        shown: true,
    };
    let painted = |cutoff: &str| {
        let mut values = values(&[place]);
        let mut value = values.get(1, 0).cloned().unwrap();
        value.face.as_mut().unwrap().readouts =
            vec![("Cutoff".into(), cutoff.into()), ("Resonance".into(), "0.40".into())];
        values.set(1, 0, value);
        let model = CanvasModel::new(&scene, &none).values(&values);
        let input = CanvasInput::still(&model, Still::default(), Instant::now());
        let mut recorder = Recorder::default();
        input.paint(&model, Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)), &mut recorder);
        recorder
            .painted
            .into_iter()
            .filter_map(|piece| match piece {
                Painted::Text { text, run } => Some((text, run)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let find = |runs: &[(String, kudelma_ui::paint::TextRun<'static>)], text: &str| {
        runs.iter()
            .find(|(t, _)| t == text)
            .map(|(_, run)| *run)
            .unwrap_or_else(|| panic!("{text} in {runs:?}"))
    };
    let low = painted("800 Hz");
    let high = painted("1200 Hz");
    let (a, b) = (find(&low, "800 Hz"), find(&high, "1200 Hz"));
    assert_eq!(a.align, kudelma_ui::paint::Align::Left);
    assert_eq!(a.anchor, b.anchor, "the number's start stays");
    assert_eq!(
        find(&low, "Resonance").anchor,
        find(&high, "Resonance").anchor,
        "the next readout stays"
    );
}

/// A focused face keeps its focus through a key it does not use, and a
/// handle that a mode change hides hands its focus to the face itself
/// (module-faces.md, A face as a focus stop).
#[test]
fn a_handle_a_mode_hides_hands_its_focus_to_the_face() {
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE, MIDDLE]);
    let now = Instant::now();
    let both = Scene::new(vec![face_module(vec![handle(1, None), handle(2, Some(3))])], Vec::new());
    let canvas = CanvasModel::new(&both, &selected).values(&values);
    let mut state = CanvasInput {
        focus: FocusState::at(1, 0, true, FocusMode::Browse),
        ..CanvasInput::default()
    };
    let press = |canvas: &CanvasModel<'_>, state: &mut CanvasInput, k| {
        drive(canvas, state, &key(k, Modifiers::NONE, None, false), Point::ORIGIN, now)
    };
    press(&canvas, &mut state, Key::Character('q'));
    assert_eq!(
        state.focus.control(),
        Some((1, 0)),
        "a key it does not use keeps the focus"
    );
    press(&canvas, &mut state, Key::Enter);
    press(&canvas, &mut state, Key::Right);
    assert_eq!(state.focus.face_handle().map(|f| f.handle), Some(1));

    // A mode change hides the second handle's twins.
    let mut module = face_module(vec![handle(1, None), handle(2, Some(3))]);
    module.panel.widgets[2].hidden = true;
    module.panel.widgets[3].hidden = true;
    let one = Scene::new(vec![module], Vec::new());
    let canvas = CanvasModel::new(&one, &selected).values(&values);
    press(&canvas, &mut state, Key::Character('q'));
    assert_eq!(state.focus.control(), Some((1, 0)), "the face keeps the focus");
    assert_eq!(
        state.focus.face_handle(),
        None,
        "on the face itself, not a hidden handle"
    );
}

/// A moving face's new picture waits for the shared tick: the first draws
/// at once, a newer one on the next tick, through the canvas's deadline;
/// after a frame where its picture costs more than the slice it steps
/// down and the canvas reports it; and with reduced motion each picture
/// draws as it comes (module-faces.md, rule 5).
#[test]
fn a_moving_faces_picture_waits_for_the_shared_tick() {
    use crate::{Moment, ScopeTraces, Trace};
    let mut module = face_module(Vec::new());
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.measured = true;
    }
    let scene = Scene::new(vec![module], Vec::new());
    let none = BTreeSet::new();
    let values = values(&[]);
    let picture = |y: f32| Trace {
        points: vec![[0.0, 0.0], [0.5, y], [1.0, 0.0]],
        ..Trace::default()
    };
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let start = Instant::now();
    let moment = |ms: u64| Moment {
        pointer: None,
        bounds,
        now: start + Duration::from_millis(ms),
    };
    let showing = |y: f32| {
        let mut traces = ScopeTraces::new();
        traces.set(1, 0, picture(y));
        traces
    };
    let mut state = CanvasInput::default();
    let first = showing(0.1);
    let model = CanvasModel::new(&scene, &none).values(&values).newest(&first);
    state.handle(&model, &Event::Redraw, moment(0));
    assert_eq!(state.faces.picture((1, 0)), Some(&picture(0.1)), "the first at once");

    let second = showing(0.2);
    let model = CanvasModel::new(&scene, &none).values(&values).newest(&second);
    state.handle(&model, &Event::Redraw, moment(10));
    assert_eq!(state.faces.picture((1, 0)), Some(&picture(0.1)), "held until the tick");
    let due = state.next_deadline(&model).expect("the tick's deadline");
    assert_eq!(due, start + crate::TICK);
    state.handle(&model, &Event::Redraw, moment(34));
    assert_eq!(state.faces.picture((1, 0)), Some(&picture(0.2)));
    assert_eq!(state.next_deadline(&model), None, "nothing waits");

    // Frames where a unit costs 10 ms: three units miss the 4 ms slice.
    let mut reported = Vec::new();
    for n in 0..3_u64 {
        let next = showing(0.3 + n as f32 / 10.0);
        let model = CanvasModel::new(&scene, &none).values(&values).newest(&next);
        state.frame_measured(Duration::from_millis(30), 3);
        reported.extend(state.handle(&model, &Event::Redraw, moment(68 + n * 34)).events);
    }
    assert!(state.is_simplified(1, 0), "stepped down");
    assert!(reported.contains(&CanvasEvent::FacesSimplified(true)), "{reported:?}");

    // With reduced motion, each picture draws as it comes.
    let last = showing(0.9);
    let model = CanvasModel::new(&scene, &none)
        .values(&values)
        .newest(&last)
        .reduced_motion(true);
    state.handle(&model, &Event::Redraw, moment(200));
    assert_eq!(state.faces.picture((1, 0)), None, "the app's picture, as it comes");
    assert!(!state.is_simplified(1, 0));
}

/// A picture the frame budget holds back costs nothing: handed over between
/// ticks, it moves no key, so the next frames keep the same traces and
/// build none, until the tick takes it (module-faces.md, rule 5).
#[test]
fn a_held_picture_rebuilds_no_traces() {
    use crate::stats::RenderCounts;
    use crate::{FrameCache, Moment, ScopeTraces, Trace};
    let mut module = face_module(Vec::new());
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.measured = true;
    }
    let scene = Scene::new(vec![module], Vec::new());
    let none = BTreeSet::new();
    let values = values(&[]);
    let traces = ScopeTraces::new();
    let showing = |y: f32| {
        let mut newest = ScopeTraces::new();
        newest.set(
            1,
            0,
            Trace {
                points: vec![[0.0, 0.0], [0.5, y], [1.0, 0.0]],
                ..Trace::default()
            },
        );
        newest
    };
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let start = Instant::now();
    let moment = |ms: u64| Moment {
        pointer: None,
        bounds,
        now: start + Duration::from_millis(ms),
    };
    let size = bounds.size();
    let cache = FrameCache::default();
    let mut state = CanvasInput::default();
    let first = showing(0.1);
    let model = CanvasModel::new(&scene, &none)
        .values(&values)
        .traces(&traces)
        .newest(&first);
    state.handle(&model, &Event::Redraw, moment(0));
    let drawn = state.frame(&model, size, &cache).traces.expect("traces");

    // A newer picture between ticks.
    let second = showing(0.2);
    let model = CanvasModel::new(&scene, &none)
        .values(&values)
        .traces(&traces)
        .newest(&second);
    state.handle(&model, &Event::Redraw, moment(10));
    let before = RenderCounts::this_thread().trace_builds;
    for _ in 0..2 {
        let frame = state.frame(&model, size, &cache);
        assert!(
            std::sync::Arc::ptr_eq(&drawn, frame.traces.as_ref().expect("traces")),
            "the same traces"
        );
    }
    assert_eq!(RenderCounts::this_thread().trace_builds, before, "no trace built");
    let overlay_only = cache.built();
    // The tick takes it, and only then are the traces built again.
    state.handle(&model, &Event::Redraw, moment(34));
    let frame = state.frame(&model, size, &cache);
    assert!(!std::sync::Arc::ptr_eq(&drawn, frame.traces.as_ref().expect("traces")));
    assert!(cache.built() > overlay_only, "the tick's frame builds the traces");
}

/// A moving face zoomed out to the Reduced step takes its pictures as they
/// come, at most once a tick: a new picture moves the traces' key on the
/// next tick, so the face never freezes on an old one (ui-layer.md,
/// section 3, rule 9). Zoom 0.5 is the header-and-jacks step, which draws
/// no trace, so the test zooms to the Reduced step's middle.
#[test]
fn a_reduced_faces_new_picture_rebuilds_the_traces_on_the_next_tick() {
    use crate::{FrameCache, Moment, ScopeTraces, Trace};
    let mut module = face_module(Vec::new());
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.measured = true;
    }
    let scene = Scene::new(vec![module], Vec::new());
    let none = BTreeSet::new();
    let values = values(&[]);
    let traces = ScopeTraces::new();
    let showing = |level: f32| {
        let mut newest = ScopeTraces::new();
        newest.set(
            1,
            0,
            Trace {
                points: vec![[0.0, 0.0], [0.5, level], [1.0, 0.0]],
                level,
                ..Trace::default()
            },
        );
        newest
    };
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let start = Instant::now();
    let moment = |ms: u64| Moment {
        pointer: None,
        bounds,
        now: start + Duration::from_millis(ms),
    };
    let size = bounds.size();
    let cache = FrameCache::default();
    let mut state = CanvasInput::default();
    let zooms = kudelma_style::DARK.detail_zooms();
    let first = showing(0.2);
    let model = CanvasModel::new(&scene, &none)
        .values(&values)
        .traces(&traces)
        .newest(&first);
    state.handle(&model, &Event::Redraw, moment(0));
    state.camera.zoom = (zooms.full + zooms.reduced) * 0.5;
    assert_eq!(model.steps(&state).of(1), Detail::Reduced);
    state.handle(&model, &Event::Redraw, moment(1));
    let drawn = state.frame(&model, size, &cache).traces.expect("traces");
    assert_eq!(state.faces.picture((1, 0)), None, "the budget holds nothing past Full");

    // A new picture: the next tick takes it, and the traces build with it.
    let second = showing(0.9);
    let model = CanvasModel::new(&scene, &none)
        .values(&values)
        .traces(&traces)
        .newest(&second);
    state.handle(&model, &Event::Redraw, moment(10));
    let due = state.next_deadline(&model).expect("the tick's deadline");
    assert_eq!(due, start + crate::TICK, "the shared tick, at most 30 a second");
    state.handle(&model, &Event::Redraw, moment(40));
    let frame = state.frame(&model, size, &cache);
    let rebuilt = frame.traces.as_ref().expect("traces");
    assert!(!std::sync::Arc::ptr_eq(&drawn, rebuilt), "the traces build again");
    assert_ne!(drawn.segments, rebuilt.segments, "with the new picture's level");
    assert_eq!(state.next_deadline(&model), None, "nothing waits");
}

/// A frame with nothing new reuses the controls it built, at every level
/// of detail, with faces on the patch or none: each cache keeps what it
/// built under the key it looks it up by.
#[test]
fn an_unchanged_frame_rebuilds_no_controls_at_any_step() {
    use crate::FrameCache;
    use crate::stats::RenderCounts;
    let plain = Scene::new(
        vec![ModuleView {
            panel: PanelView {
                width: 9,
                height: 3,
                widgets: vec![widget(WidgetViewKind::Knob { steps: 0 }, 0, 0)],
                ..PanelView::default()
            },
            ..face_module(Vec::new())
        }],
        Vec::new(),
    );
    let faced = Scene::new(vec![face_module(Vec::new())], Vec::new());
    let none = BTreeSet::new();
    let values = values(&[]);
    for scene in [&plain, &faced] {
        for zoom in [1.0, 0.75, 0.3] {
            let model = CanvasModel::new(scene, &none).values(&values);
            let mut state = CanvasInput::default();
            state.camera.zoom = zoom;
            let cache = FrameCache::default();
            let size = Size::new(800.0, 600.0);
            let _ = state.frame(&model, size, &cache);
            let before = RenderCounts::this_thread().control_builds;
            let _ = state.frame(&model, size, &cache);
            assert_eq!(RenderCounts::this_thread().control_builds, before, "zoom {zoom}");
        }
    }
}

/// With more than one voice on its tile, a number line's one dot says
/// "voice 1" beside it, so it is never read as the whole chord; with one
/// voice it says nothing (module-faces.md, One voice; #947 fixes, item 5).
#[test]
fn a_number_line_with_more_than_one_voice_says_voice_1() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let painted_voice = |voices: u32| {
        let mut module = face_module(Vec::new());
        module.voices = voices;
        if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
            face.archetype = crate::face::Archetype::NumberLine;
            face.readout_rows = 0;
        }
        let scene = Scene::new(vec![module], Vec::new());
        let selected = BTreeSet::from([1]);
        let mut values = values(&[]);
        values.set(
            1,
            0,
            WidgetValue {
                face: Some(FaceValue {
                    picture: crate::face::FacePicture::NumberLine(crate::face::number_line::LinePicture {
                        rulers: vec![crate::face::number_line::RulerView::default()],
                        ..crate::face::number_line::LinePicture::default()
                    }),
                    ..FaceValue::default()
                }),
                ..WidgetValue::default()
            },
        );
        // The output's dot, which the label sits beside.
        values.set_line_live(
            1,
            0,
            crate::face::number_line::LineLive {
                marks: vec![crate::LineMark {
                    ruler: 0,
                    kind: crate::MarkKind::Dot,
                    at: 0.3,
                    past: None,
                    role: kudelma_style::SignalRole::Modulation,
                    second: false,
                    main: true,
                }],
                notes: Vec::new(),
                words: Vec::new(),
            },
        );
        let canvas = CanvasModel::new(&scene, &selected).values(&values);
        let mut recorder = Recorder::default();
        canvas.paint_tile_text_for_tests(
            &CanvasInput::default(),
            &values,
            Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
            &mut recorder,
        );
        recorder
            .painted
            .iter()
            .any(|p| matches!(p, Painted::Text { text, .. } if text == crate::face::number_line::VOICE_ONE))
    };
    assert!(painted_voice(3), "three voices: voice 1");
    assert!(!painted_voice(1), "one voice: no label");
}

/// A number line too small to draw shows its spoken line as text, its
/// live words after its name, as a drawn face's words are (module-faces.md,
/// A face on a tile; #947 fixes, item 16).
#[test]
fn a_small_number_line_shows_its_live_words_as_text() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let mut module = face_module(Vec::new());
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.archetype = crate::face::Archetype::NumberLine;
        face.readout_rows = 0;
        // Narrower than a number line's 120 px.
        face.width = 4;
    }
    let scene = Scene::new(vec![module], Vec::new());
    let selected = BTreeSet::from([1]);
    let mut values = values(&[]);
    values.set(
        1,
        0,
        WidgetValue {
            face: Some(FaceValue {
                parts: vec!["Clamp.".to_string()],
                picture: crate::face::FacePicture::NumberLine(crate::face::number_line::LinePicture::default()),
                ..FaceValue::default()
            }),
            ..WidgetValue::default()
        },
    );
    values.set_line_live(
        1,
        0,
        crate::face::number_line::LineLive {
            words: vec!["In 1.20.".to_string()],
            ..crate::face::number_line::LineLive::default()
        },
    );
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut recorder = Recorder::default();
    canvas.paint_tile_text_for_tests(
        &CanvasInput::default(),
        &values,
        Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
        &mut recorder,
    );
    let texts: Vec<&str> = recorder
        .painted
        .iter()
        .filter_map(|p| match p {
            Painted::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    // Wrapped to the face's width: the lines read as one in order.
    assert!(texts.join(" ").contains("Clamp. In 1.20."), "{texts:?}");
}

/// At the Full step a ring's new reading waits for the shared tick: it
/// moves no draw key, the canvas's deadline is the tick, the overlay draws
/// the held ring and not the newest, and the tick draws it. With motion
/// reduced the draw key moves at once, as the app steps it (module-faces.md,
/// rule 5; #947 Checkpoint B review, item 5).
#[test]
fn a_held_ring_reading_waits_for_the_tick_and_moves_no_draw_key() {
    use crate::Moment;
    use crate::input::LinesCache;
    let mut module = face_module(Vec::new());
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.archetype = crate::face::Archetype::PhaseRing(false);
        face.readout_rows = 0;
    }
    let scene = Scene::new(vec![module], Vec::new());
    let selected = BTreeSet::from([1]);
    let mut values = values(&[]);
    values.set(
        1,
        0,
        WidgetValue {
            face: Some(FaceValue {
                picture: crate::face::FacePicture::PhaseRing(crate::face::phase_ring::RingPicture::default()),
                ..FaceValue::default()
            }),
            ..WidgetValue::default()
        },
    );
    let read = |values: &mut PanelValues, outer: f32| {
        values.set_ring_live(
            1,
            0,
            crate::face::phase_ring::RingLive {
                outer: Some(outer),
                ..crate::face::phase_ring::RingLive::default()
            },
            Vec::new(),
        );
    };
    read(&mut values, 0.1);
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let start = Instant::now();
    let moment = |ms: u64| Moment {
        pointer: None,
        bounds,
        now: start + Duration::from_millis(ms),
    };
    /// Each overlay shape's place and fill, to compare two overlays.
    fn drawn(overlay: &crate::input::Overlay) -> Vec<([f32; 4], [f32; 4])> {
        overlay.shapes.iter().map(|s| (s.rect(), s.fill())).collect()
    }
    let mut state = CanvasInput::default();
    let (held, key, reduced_key) = {
        let model = CanvasModel::new(&scene, &selected).values(&values);
        state.handle(&model, &Event::Redraw, moment(0));
        (
            drawn(&model.overlay(&state, &LinesCache::default())),
            model.draw_key(),
            CanvasModel::new(&scene, &selected)
                .values(&values)
                .reduced_motion(true)
                .draw_key(),
        )
    };

    read(&mut values, 0.4);
    let model = CanvasModel::new(&scene, &selected).values(&values);
    assert_eq!(model.draw_key(), key, "a held reading moves no draw key");
    state.handle(&model, &Event::Redraw, moment(10));
    assert_eq!(
        drawn(&model.overlay(&state, &LinesCache::default())),
        held,
        "the overlay draws the held ring"
    );
    assert_eq!(
        state.next_deadline(&model),
        Some(start + crate::TICK),
        "the tick draws it"
    );
    let at_tick = Moment {
        now: start + crate::TICK,
        ..moment(0)
    };
    let tick = state.handle(&model, &Event::Redraw, at_tick);
    assert!(tick.redraw, "the tick asks for the frame");
    assert_ne!(
        drawn(&model.overlay(&state, &LinesCache::default())),
        held,
        "the newest, now"
    );
    let reduced = CanvasModel::new(&scene, &selected).values(&values).reduced_motion(true);
    assert_ne!(
        reduced.draw_key(),
        reduced_key,
        "with motion reduced each step draws as it comes"
    );
}

/// With more than one voice on its tile, a phase ring says "voice 1"
/// beside its output's hand; with one voice it says nothing
/// (module-faces.md, One voice; #947 Checkpoint B review, item 7).
#[test]
fn a_ring_with_more_than_one_voice_says_voice_1() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let painted_voice = |voices: u32| {
        let mut module = face_module(Vec::new());
        module.voices = voices;
        if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
            face.archetype = crate::face::Archetype::PhaseRing(false);
            face.readout_rows = 0;
            // A ring face's width: 11 grid units.
            face.width = 11;
        }
        module.panel.width = 11;
        let scene = Scene::new(vec![module], Vec::new());
        let selected = BTreeSet::from([1]);
        let mut values = values(&[]);
        values.set(
            1,
            0,
            WidgetValue {
                face: Some(FaceValue {
                    picture: crate::face::FacePicture::PhaseRing(crate::face::phase_ring::RingPicture::default()),
                    ..FaceValue::default()
                }),
                ..WidgetValue::default()
            },
        );
        values.set_ring_live(
            1,
            0,
            crate::face::phase_ring::RingLive {
                outer: Some(0.3),
                ..crate::face::phase_ring::RingLive::default()
            },
            Vec::new(),
        );
        let canvas = CanvasModel::new(&scene, &selected).values(&values);
        let mut recorder = Recorder::default();
        canvas.paint_tile_text_for_tests(
            &CanvasInput::default(),
            &values,
            Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
            &mut recorder,
        );
        recorder
            .painted
            .iter()
            .any(|p| matches!(p, Painted::Text { text, .. } if text == crate::face::number_line::VOICE_ONE))
    };
    assert!(painted_voice(3), "three voices: voice 1");
    assert!(!painted_voice(1), "one voice: no label");
}

/// Spectrum's face says "No signal" only while it has no line to draw,
/// whichever store its line comes from: the newest pictures, the one the
/// frame budget holds, or, with motion reduced, the app's snapshot
/// (module-faces.md, Spectrum's face).
#[test]
fn no_signal_never_shows_over_a_line() {
    use crate::{Moment, ScopeTraces, Trace};
    use kudelma_ui::paint::testing::Recorder;
    let mut module = face_module(Vec::new());
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.measured = true;
    }
    let scene = Scene::new(vec![module], Vec::new());
    let none = BTreeSet::new();
    let values = values(&[]);
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    let (empty, mut line) = (ScopeTraces::new(), ScopeTraces::new());
    line.set(
        1,
        0,
        Trace {
            points: vec![[0.0, 0.0], [0.5, 0.2], [1.0, 0.0]],
            ..Trace::default()
        },
    );
    // Whether the words show and whether a line is drawn.
    let shows = |state: &CanvasInput, model: &CanvasModel<'_>| {
        let mut recorder = Recorder::default();
        model.paint_tile_text_for_tests(state, &values, bounds, &mut recorder);
        let drawn = state.frame(model, bounds.size(), &crate::FrameCache::default());
        (
            recorder.texts().contains(&crate::face::NO_SIGNAL),
            !drawn.traces.as_ref().is_none_or(|t| t.segments.is_empty()),
        )
    };
    let model = CanvasModel::new(&scene, &none).values(&values);
    let state = CanvasInput::default();
    assert_eq!(shows(&state, &model.newest(&empty).traces(&empty)), (true, false));
    let model = CanvasModel::new(&scene, &none).values(&values);
    assert_eq!(
        shows(&state, &model.newest(&line).traces(&empty)),
        (false, true),
        "newest"
    );
    let model = CanvasModel::new(&scene, &none).values(&values);
    assert_eq!(
        shows(&state, &model.newest(&empty).traces(&line)),
        (false, true),
        "snapshot"
    );
    // The budget holds the line it drew, and the app has none newer.
    let mut state = CanvasInput::default();
    let model = CanvasModel::new(&scene, &none).values(&values).newest(&line);
    let moment = Moment {
        pointer: None,
        bounds,
        now: Instant::now(),
    };
    state.handle(&model, &Event::Redraw, moment);
    let model = CanvasModel::new(&scene, &none).values(&values);
    assert_eq!(
        shows(&state, &model.newest(&empty).traces(&empty)),
        (false, true),
        "held"
    );
}

/// Readouts too wide for their row become one line that ends with "…" and
/// stays in the row; nothing is painted over it (module-faces.md, G8).
#[test]
fn readouts_too_wide_for_their_row_are_cut_as_one_line() {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    /// Words twice as wide as the recorder's: every character is as wide as
    /// the text is high.
    const TWICE: f32 = 1.0;
    let mut module = face_module(vec![handle(1, Some(2))]);
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        for axis in &mut face.handles[0].axes {
            axis.widest = "20.0 kHz".into();
        }
    }
    let layout = match &module.panel.widgets[0].kind {
        WidgetViewKind::Face(face) => crate::face::FaceLayout::new(module.widget_bounds(0).unwrap(), face),
        _ => unreachable!("widget 0 is the face"),
    };
    let row = layout.readouts.expect("a row of readouts");
    let scene = Scene::new(vec![module], Vec::new());
    let selected = BTreeSet::from([1]);
    let mut values = values(&[MIDDLE]);
    values.set(
        1,
        0,
        WidgetValue {
            face: Some(FaceValue {
                handles: vec![MIDDLE],
                readouts: vec![
                    ("Cutoff".into(), "20.0 kHz".into()),
                    ("Resonance".into(), "0.40".into()),
                ],
                ..FaceValue::default()
            }),
            ..WidgetValue::default()
        },
    );
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut wide = Wide(Recorder::default(), TWICE);
    canvas.paint_tile_text_for_tests(
        &CanvasInput::default(),
        &values,
        Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
        &mut wide,
    );
    let lines: Vec<(&str, f32)> = wide
        .0
        .painted
        .iter()
        .filter_map(|p| match p {
            Painted::Text { text, run } if row.contains(run.anchor) => {
                Some((text.as_str(), text.chars().count() as f32 * run.style.size * TWICE))
            }
            _ => None,
        })
        .collect();
    let [(line, width)] = lines[..] else {
        panic!("one line, not {lines:?}");
    };
    assert!(line.starts_with("Cutoff") && line.ends_with('…'), "{line:?}");
    assert!(width <= row.width, "{line:?} is {width} in {}", row.width);
}

/// A [`Recorder`](kudelma_ui::paint::testing::Recorder) whose characters are
/// this many times as wide as the text is high.
struct Wide(kudelma_ui::paint::testing::Recorder, f32);

impl kudelma_ui::paint::Painter for Wide {
    fn text(&mut self, run: &kudelma_ui::paint::TextRun<'_>) {
        self.0.text(run);
    }

    fn quad(&mut self, quad: kudelma_ui::paint::Quad) {
        self.0.quad(quad);
    }

    fn segment(&mut self, segment: kudelma_ui::paint::Segment) {
        self.0.segment(segment);
    }

    fn shadow(&mut self, shadow: kudelma_ui::paint::Shadow) {
        self.0.shadow(shadow);
    }

    fn icon(&mut self, icon: &kudelma_ui::paint::IconRun) {
        self.0.icon(icon);
    }

    fn begin_layer(&mut self, clip: Rect) {
        self.0.begin_layer(clip);
    }

    fn end_layer(&mut self) {
        self.0.end_layer();
    }
}

impl kudelma_ui_core::TextMeasure for Wide {
    fn measure(&mut self, text: &str, style: kudelma_ui_core::TextStyle, _: Option<f32>) -> Size {
        let width = text.chars().count() as f32 * style.size * self.1;
        Size::new(width, style.size * style.line_height)
    }
}

/// A drag with the shortcut key (Cmd on macOS, Ctrl elsewhere) on a handle
/// exposes what the handle moves: both twins of a two-axis handle, or the
/// one twin of a one-axis handle. The handle never moves, and the tile
/// stays (panels.md, Expose by drag).
#[test]
fn a_drag_with_the_shortcut_key_on_a_handle_exposes_its_twins() {
    let cmd = Modifiers {
        meta: true,
        ..Modifiers::NONE
    };
    let ctrl = Modifiers {
        control: true,
        ..Modifiers::NONE
    };
    let shortcut = if cmd.shortcut() { cmd } else { ctrl };
    for (handle, twins) in [(handle(1, Some(2)), vec![1, 2]), (handle(3, None), vec![3])] {
        let scene = Scene::new(vec![face_module(vec![handle])], Vec::new());
        let none = BTreeSet::new();
        let values = values(&[MIDDLE]);
        let canvas = CanvasModel::new(&scene, &none).values(&values);
        let module = scene.module(1).unwrap();
        let layout = crate::face::FaceLayout::curve(module.widget_bounds(0).unwrap(), 1);
        let mut state = CanvasInput::default();
        let at = state.camera.to_screen(layout.handle_centre(MIDDLE));
        let away = Point::new(at.x + 60.0, at.y - 30.0);
        let now = Instant::now();
        let mut events = drive(
            &canvas,
            &mut state,
            &Event::Key(KeyEvent::ModifiersChanged(shortcut)),
            at,
            now,
        );
        events.extend(drive(
            &canvas,
            &mut state,
            &Event::Pointer(PointerEvent::Pressed(PointerButton::Left)),
            at,
            now,
        ));
        events.extend(drive(
            &canvas,
            &mut state,
            &Event::Pointer(PointerEvent::Moved),
            away,
            now,
        ));
        events.extend(drive(
            &canvas,
            &mut state,
            &Event::Pointer(PointerEvent::Released(PointerButton::Left)),
            away,
            now,
        ));
        assert!(set(&events).is_empty(), "the handle never moves: {events:?}");
        assert!(
            !events.iter().any(|e| matches!(e, CanvasEvent::Move { .. })),
            "the tile stays"
        );
        let dragged = events.iter().find_map(|e| match e {
            CanvasEvent::ExposeDrag { module: 1, widgets, .. } => Some(widgets.clone()),
            _ => None,
        });
        assert_eq!(dragged, Some(twins.clone()), "{events:?}");
        let dropped = events
            .iter()
            .any(|e| matches!(e, CanvasEvent::ExposeDrop { module: 1, widgets, .. } if *widgets == twins));
        assert!(dropped, "{events:?}");
    }
}

/// A face away from its handles takes no drag with the key, so its hover
/// text gets no expose tip. A handle, which a drag with the key exposes
/// through its twins, gets it (panels.md, Expose by drag, How a player
/// finds it).
#[test]
fn a_handle_gets_the_expose_tip_and_the_face_does_not() {
    const TIP: &str = "Cmd-drag to the panel to expose it.";
    let scene = Scene::new(vec![face_module(vec![handle(1, Some(2))])], Vec::new());
    let none = BTreeSet::new();
    let model = CanvasModel::new(&scene, &none).expose_tip(Some(TIP));
    assert_eq!(
        model.expose_tip_for(crate::HoverTarget::Control(1, 0)),
        None,
        "the face"
    );
    assert_eq!(
        model.expose_tip_for(crate::HoverTarget::Handle(1, 0, 0)),
        Some(TIP),
        "its handle"
    );
    assert_eq!(
        model.expose_tip_for(crate::HoverTarget::Control(1, 1)),
        Some(TIP),
        "a knob"
    );
}

/// A hovered handle's hover text names it by its parameter, "Feedback", as
/// its knob's does, and the
/// overlay draws it again on top of the others (module-faces.md, Handles
/// that overlap).
#[test]
fn a_hovered_handle_is_named_and_drawn_on_top() {
    let feedback = HandleView {
        upright: true,
        ..handle(2, None)
    };
    let mut module = face_module(vec![handle(1, None), feedback]);
    module.panel.widgets[2].label = "Feedback".into();
    let scene = Scene::new(vec![module], Vec::new());
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE, MIDDLE]);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = CanvasInput::default();
    let title_of = |handle| {
        let target = crate::HoverTarget::Handle(1, 0, handle);
        canvas
            .hover_content(&CanvasInput::default(), target)
            .expect("its hover text")
            .0
    };
    assert_eq!(title_of(0), "Cutoff");
    assert_eq!(title_of(1), "Feedback", "by its parameter, not \"Feedback handle\"");
    let value = kudelma_ui::paint::packed(DARK.roles.value);
    let drawn = |state: &CanvasInput| {
        canvas
            .overlay(state, &LinesCache::default())
            .shapes
            .iter()
            .filter(|s| s.fill() == value)
            .count()
    };
    assert_eq!(drawn(&state), 0, "nothing at rest");
    state.hover = Some(Hit::Handle {
        module: 1,
        widget: 0,
        handle: 1,
    });
    assert_eq!(drawn(&state), 1, "the hovered handle, once more, on top");
}

/// A handle a mode hides hands its focus, and its grab, to its alternate,
/// the handle that takes its place (module-faces.md, The taps face, The
/// handles).
#[test]
fn a_hidden_handle_hands_its_focus_and_grab_to_its_alternate() {
    let selected = BTreeSet::from([1]);
    let values = values(&[MIDDLE, MIDDLE]);
    let now = Instant::now();
    let pair = || {
        vec![
            HandleView {
                alternate: Some(1),
                ..handle(1, None)
            },
            HandleView {
                alternate: Some(0),
                ..handle(2, None)
            },
        ]
    };
    let mut first = face_module(pair());
    first.panel.widgets[2].hidden = true;
    let scene = Scene::new(vec![first], Vec::new());
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = CanvasInput {
        focus: FocusState::at(1, 0, true, FocusMode::Browse),
        ..CanvasInput::default()
    };
    let press = |canvas: &CanvasModel<'_>, state: &mut CanvasInput, k| {
        drive(canvas, state, &key(k, Modifiers::NONE, None, false), Point::ORIGIN, now)
    };
    use super::super::focus::FaceFocus;
    // A face with one shown handle has no inside; a press on the handle
    // gives it the keys.
    state.focus.set_face_handle(Some(FaceFocus { handle: 0, grab: true }));
    press(&canvas, &mut state, Key::Character('q'));
    assert_eq!(state.focus.face_handle(), Some(FaceFocus { handle: 0, grab: true }));
    // The mode swaps them: the first's twin hides, the second's shows.
    let mut second = face_module(pair());
    second.panel.widgets[1].hidden = true;
    let scene = Scene::new(vec![second], Vec::new());
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    press(&canvas, &mut state, Key::Character('q'));
    assert_eq!(
        state.focus.face_handle(),
        Some(FaceFocus { handle: 1, grab: true }),
        "the alternate, still grabbed"
    );
}

/// A readout row too narrow for "1/8 dotted, 375 ms" first drops what
/// follows the comma, "Note 1/8 dotted", and only a row too narrow for that
/// cuts with "…" (module-faces.md, The taps face, The readouts). The text's
/// width is swept, so some widths fit the whole, some the short form, and
/// some neither.
#[test]
fn a_narrow_readout_row_drops_what_follows_the_comma_first() {
    narrow_forms("1/8 dotted, 375 ms", "1/8 dotted");
}

/// A held note's readout keeps its warning when the row is narrow: "1 bar,
/// held at 8.0 s" gives "1 bar, held", never "1 bar" alone, which would say
/// nothing of where the stems are (module-faces.md, The taps face, The
/// readouts).
#[test]
fn a_narrow_readout_row_keeps_held() {
    narrow_forms("1 bar, held at 8.0 s", "1 bar, held");
}

/// Sweeps the text's width over a Note readout of `number`, and checks that
/// some widths show it whole, some as `short`, and some cut with "…".
fn narrow_forms(number: &str, short: &str) {
    use kudelma_ui::paint::testing::{Painted, Recorder};
    let mut module = face_module(vec![handle(1, None)]);
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.handles[0].axes[0].widest = "1 bar dotted".into();
    }
    let layout = match &module.panel.widgets[0].kind {
        WidgetViewKind::Face(face) => crate::face::FaceLayout::new(module.widget_bounds(0).unwrap(), face),
        _ => unreachable!("widget 0 is the face"),
    };
    let row = layout.readouts.expect("a row of readouts");
    let scene = Scene::new(vec![module], Vec::new());
    let selected = BTreeSet::from([1]);
    let mut values = values(&[MIDDLE]);
    values.set(
        1,
        0,
        WidgetValue {
            face: Some(FaceValue {
                handles: vec![MIDDLE],
                readouts: vec![("Note".into(), number.into())],
                ..FaceValue::default()
            }),
            ..WidgetValue::default()
        },
    );
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let joined = format!("Note {short}");
    let mut seen = [false; 3];
    for step in 1..=60 {
        let mut wide = Wide(Recorder::default(), step as f32 * 0.05);
        canvas.paint_tile_text_for_tests(
            &CanvasInput::default(),
            &values,
            Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
            &mut wide,
        );
        let texts: Vec<&str> = wide
            .0
            .painted
            .iter()
            .filter_map(|p| match p {
                Painted::Text { text, run } if row.contains(run.anchor) => Some(text.as_str()),
                _ => None,
            })
            .collect();
        match texts[..] {
            ["Note", whole] if whole == number => seen[0] = true,
            // The short form, in its boxes or, where its box is wider
            // than its words, as one line.
            ["Note", form] if form == short => seen[1] = true,
            [line] if line == joined => seen[1] = true,
            [line] if line.ends_with('…') => seen[2] = true,
            _ => panic!("at {}: {texts:?}", step as f32 * 0.05),
        }
    }
    assert_eq!(seen, [true; 3], "the whole, the short form, and the cut");
}

/// A taps face whose readouts do not fit side by side paints them on two
/// rows, each whole, at two heights, with no "…": the rows the layout
/// counts from the drawn width, not the face's own one row, so Feedback is
/// never cut after Time (module-faces.md, The taps face, Readouts).
#[test]
fn a_taps_face_paints_two_readout_rows_each_whole() {
    use kudelma_ui::paint::testing::Painted;
    let labelled = |along, label: &str| {
        let mut h = handle(along, None);
        h.axes[0].label = label.into();
        h
    };
    let mut module = face_module(vec![labelled(1, "Time"), labelled(3, "Feedback")]);
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.archetype = crate::face::Archetype::Taps { signed: false, band: 0 };
        (face.width, face.height) = (8, 6);
        for (handle, widest) in face.handles.iter_mut().zip(["8.00 s", "100%"]) {
            handle.axes[0].widest = widest.into();
        }
        // Their own row is one, as at a wide panel; side by side they need
        // more than the 108 px a 120 px face has, so the layout takes two.
        face.readout_rows = 1;
        face.readout_widths = vec![70.0, 70.0];
    }
    let layout = match &module.panel.widgets[0].kind {
        WidgetViewKind::Face(face) => crate::face::FaceLayout::new(module.widget_bounds(0).unwrap(), face),
        _ => unreachable!("widget 0 is the face"),
    };
    assert_eq!(layout.readout_rows, 2, "two rows at 120 × 90 px");
    let row = layout.readouts.expect("the readout rows");
    let scene = Scene::new(vec![module], Vec::new());
    let selected = BTreeSet::new();
    let mut values = values(&[MIDDLE, MIDDLE]);
    let mut face = values.get(1, 0).cloned().unwrap();
    if let Some(value) = face.face.as_mut() {
        value.readouts = vec![("Time".into(), "375 ms".into()), ("Feedback".into(), "40%".into())];
    }
    values.set(1, 0, face);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut wide = Wide(kudelma_ui::paint::testing::Recorder::default(), 0.5);
    canvas.paint_tile_text_for_tests(
        &CanvasInput::default(),
        &values,
        Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
        &mut wide,
    );
    let runs: Vec<(String, f32)> = wide
        .0
        .painted
        .iter()
        .filter_map(|p| match p {
            Painted::Text { text, run } if row.contains(run.anchor) => Some((text.clone(), run.anchor.y)),
            _ => None,
        })
        .collect();
    let texts: Vec<&str> = runs.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(texts, ["Time", "375 ms", "Feedback", "40%"], "each whole, none cut");
    assert!(texts.iter().all(|text| !text.contains('…')), "{texts:?}");
    let (time, feedback) = (runs[0].1, runs[2].1);
    assert_eq!(runs[1].1, time, "Time's label and value on one row");
    assert_eq!(runs[3].1, feedback, "Feedback's label and value on one row");
    assert!(feedback > time, "Feedback on the second row: {runs:?}");
}

/// A taps face readout wider than its own row wraps between its label and
/// its value: "Note length" on one row, "2 bars dotted, held" whole on the
/// next, and Feedback on the third, none cut (module-faces.md, The taps
/// face, Readouts).
#[test]
fn a_taps_readout_too_wide_for_its_row_wraps_after_its_label() {
    use kudelma_ui::paint::testing::Painted;
    let labelled = |along, label: &str| {
        let mut h = handle(along, None);
        h.axes[0].label = label.into();
        h
    };
    let mut module = face_module(vec![labelled(1, "Note length"), labelled(3, "Feedback")]);
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.archetype = crate::face::Archetype::Taps { signed: false, band: 0 };
        (face.width, face.height) = (8, 7);
        for (handle, widest) in face.handles.iter_mut().zip(["2 bars dotted, held", "100%"]) {
            handle.axes[0].widest = widest.into();
        }
        face.readout_rows = 1;
        // Note length is wider than the 108 px row a 120 px face has.
        face.readout_widths = vec![146.0, 70.0];
    }
    let layout = match &module.panel.widgets[0].kind {
        WidgetViewKind::Face(face) => crate::face::FaceLayout::new(module.widget_bounds(0).unwrap(), face),
        _ => unreachable!("widget 0 is the face"),
    };
    assert_eq!(layout.readout_rows, 3, "three rows at 120 × 105 px");
    let row = layout.readouts.expect("the readout rows");
    let scene = Scene::new(vec![module], Vec::new());
    let selected = BTreeSet::new();
    let mut values = values(&[MIDDLE, MIDDLE]);
    let mut face = values.get(1, 0).cloned().unwrap();
    if let Some(value) = face.face.as_mut() {
        value.readouts = vec![
            ("Note length".into(), "2 bars dotted, held".into()),
            ("Feedback".into(), "40%".into()),
        ];
    }
    values.set(1, 0, face);
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut wide = Wide(kudelma_ui::paint::testing::Recorder::default(), 0.5);
    canvas.paint_tile_text_for_tests(
        &CanvasInput::default(),
        &values,
        Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
        &mut wide,
    );
    let runs: Vec<(String, f32)> = wide
        .0
        .painted
        .iter()
        .filter_map(|p| match p {
            Painted::Text { text, run } if row.contains(run.anchor) => Some((text.clone(), run.anchor.y)),
            _ => None,
        })
        .collect();
    let texts: Vec<&str> = runs.iter().map(|(text, _)| text.as_str()).collect();
    assert_eq!(
        texts,
        ["Note length", "2 bars dotted, held", "Feedback", "40%"],
        "each whole, none cut"
    );
    let ys: Vec<f32> = runs.iter().map(|(_, y)| *y).collect();
    assert!(ys[0] < ys[1] && ys[1] < ys[2], "three rows: {runs:?}");
    assert_eq!(ys[2], ys[3], "Feedback's label and value on one row");
}

/// The Delay's face shows its readouts at rest, with nothing focused or
/// hovered: of its three handles only Time or Note shows, with Feedback,
/// so two show, and each says its own readout, which lists the shown
/// handles' only (module-faces.md, The taps face, Readouts).
#[test]
fn a_taps_face_with_two_shown_handles_shows_its_readouts_at_rest() {
    use kudelma_ui::paint::testing::Painted;
    let labelled = |along, label: &str| {
        let mut h = handle(along, None);
        h.axes[0].label = label.into();
        h
    };
    let mut module = face_module(vec![labelled(1, "Time"), labelled(2, "Note"), labelled(3, "Feedback")]);
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        for (handle, widest) in face.handles.iter_mut().zip(["8.00 s", "1/8 dotted", "100%"]) {
            handle.axes[0].widest = widest.into();
        }
    }
    module.panel.width = 24;
    if let WidgetViewKind::Face(face) = &mut module.panel.widgets[0].kind {
        face.archetype = crate::face::Archetype::Taps { signed: true, band: 0 };
        face.width = 24;
    }
    let layout = match &module.panel.widgets[0].kind {
        WidgetViewKind::Face(face) => crate::face::FaceLayout::new(module.widget_bounds(0).unwrap(), face),
        _ => unreachable!("widget 0 is the face"),
    };
    let row = layout.readouts.expect("a row of readouts");
    let scene = Scene::new(vec![module], Vec::new());
    let selected = BTreeSet::new();
    let hidden = HandlePlace { shown: false, ..MIDDLE };
    let painted = |shown: [HandlePlace; 3], readouts: Vec<(String, String)>| {
        let mut values = values(&shown);
        let mut face = values.get(1, 0).cloned().unwrap();
        if let Some(value) = face.face.as_mut() {
            value.readouts = readouts;
        }
        values.set(1, 0, face);
        let canvas = CanvasModel::new(&scene, &selected).values(&values);
        let mut wide = Wide(kudelma_ui::paint::testing::Recorder::default(), 0.5);
        canvas.paint_tile_text_for_tests(
            &CanvasInput::default(),
            &values,
            Rect::new(Point::ORIGIN, Size::new(800.0, 600.0)),
            &mut wide,
        );
        wide.0
            .painted
            .iter()
            .filter_map(|p| match p {
                Painted::Text { text, run } if row.contains(run.anchor) => Some(text.clone()),
                _ => None,
            })
            .collect::<Vec<String>>()
    };
    let seconds = painted(
        [MIDDLE, hidden, MIDDLE],
        vec![("Time".into(), "375 ms".into()), ("Feedback".into(), "50%".into())],
    );
    assert_eq!(seconds, ["Time", "375 ms", "Feedback", "50%"], "Seconds, at rest");
    let notes = painted(
        [hidden, MIDDLE, MIDDLE],
        vec![
            ("Note".into(), "1/8 dotted, 375 ms".into()),
            ("Feedback".into(), "50%".into()),
        ],
    );
    assert_eq!(
        notes,
        ["Note", "1/8 dotted, 375 ms", "Feedback", "50%"],
        "Notes, at rest"
    );
    // Each readout's box is as wide as its own axis's widest value, counted
    // over the shown handles as the readouts are: in Notes mode the first
    // is Note's, not the hidden Time's.
    let WidgetViewKind::Face(face) = &scene.module(1).unwrap().panel.widgets[0].kind else {
        unreachable!("widget 0 is the face")
    };
    let value = crate::face::FaceValue {
        handles: vec![hidden, MIDDLE, MIDDLE],
        ..crate::face::FaceValue::default()
    };
    let widest = |a| crate::face::axis(face, &value, a).map(|axis| axis.widest.as_str());
    assert_eq!(
        (widest(0), widest(1), widest(2)),
        (Some("1/8 dotted"), Some("100%"), None)
    );
}

/// A handle's hover text says what its readout says, so a held time says
/// where it is held; with no readout for it, its twin's own text
/// (module-faces.md, The taps face, The handles).
#[test]
fn a_handles_hover_text_says_its_readout() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None)])], Vec::new());
    let selected = BTreeSet::from([1]);
    let mut values = values(&[MIDDLE]);
    values.set(
        1,
        1,
        WidgetValue {
            position: 0.5,
            text: "10 ms".into(),
            ..WidgetValue::default()
        },
    );
    let target = crate::HoverTarget::Handle(1, 0, 0);
    let said = |values: &PanelValues| {
        let canvas = CanvasModel::new(&scene, &selected).values(values);
        let (_, _, value, _) = canvas
            .hover_content(&CanvasInput::default(), target)
            .expect("its hover text");
        value.map(|text| text.into_owned())
    };
    assert_eq!(said(&values).as_deref(), Some("10 ms"), "the twin's text");
    let mut held = values.clone();
    let mut face = held.get(1, 0).cloned().unwrap();
    if let Some(value) = face.face.as_mut() {
        value.readouts = vec![("Cutoff".into(), "10 ms, held at 65 ms".into())];
    }
    held.set(1, 0, face);
    assert_eq!(said(&held).as_deref(), Some("10 ms, held at 65 ms"));
    // Two readouts with its twin's label: neither is the handle's.
    let mut twice = held.clone();
    let mut face = twice.get(1, 0).cloned().unwrap();
    if let Some(value) = face.face.as_mut() {
        value.readouts.push(("Cutoff".into(), "20 ms".into()));
    }
    twice.set(1, 0, face);
    assert_eq!(said(&twice).as_deref(), Some("10 ms"), "the twin's text");
}

mod level_handles;

/// Of two handles in one place, the later takes a press, unless it gives
/// way, as an envelope's hold of no length does on the attack's peak. Where
/// both give way, the later still takes it, so no handle is dead
/// (module-faces.md, Handles that overlap).
#[test]
fn a_handle_that_gives_way_loses_a_tie() {
    let scene = Scene::new(vec![face_module(vec![handle(1, None), handle(2, None)])], Vec::new());
    let selected = BTreeSet::from([1]);
    let picked = |yields: &[usize]| {
        let mut values = PanelValues::new();
        values.set(
            1,
            0,
            WidgetValue {
                face: Some(FaceValue {
                    handles: vec![MIDDLE, MIDDLE],
                    yields: yields.to_vec(),
                    ..FaceValue::default()
                }),
                ..WidgetValue::default()
            },
        );
        let canvas = CanvasModel::new(&scene, &selected).values(&values);
        let (_, layout, value) = canvas.face_parts(1, 0).expect("the face");
        let at = layout.handle_centre(value.handles[0]);
        canvas.handle_at(1, at).map(|(_, handle)| handle)
    };
    assert_eq!(picked(&[]), Some(1), "a plain tie");
    assert_eq!(picked(&[1]), Some(0), "the later gives way");
    assert_eq!(picked(&[0]), Some(1), "the earlier gives way");
    assert_eq!(picked(&[0, 1]), Some(1), "both give way");
}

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
