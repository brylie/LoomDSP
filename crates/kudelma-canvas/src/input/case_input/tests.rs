//! Tests for the pointer and the keys on rule squares (panel-widgets.md,
//! Rule squares).

use super::*;
use crate::input::crossing_input::tests::{edits, scene as crossing_scene, state};
use crate::input::curve_input::tests::{drag, press, release};
use crate::scene::ModuleView;
use std::collections::BTreeSet;

/// The tile's ID, and the squares' place in its panel.
const AT: (u32, usize) = (1, 0);

/// A tile with rule squares alone.
fn scene() -> Scene {
    let mut tile: ModuleView = crossing_scene().modules()[0].clone();
    tile.panel.width = 16;
    tile.panel.height = 3;
    tile.panel.widgets[0].kind = WidgetViewKind::Cases;
    Scene::new(vec![tile], Vec::new())
}

/// The squares set to `rule`.
fn values(rule: u8) -> PanelValues {
    let mut values = PanelValues::default();
    let value = crate::WidgetValue {
        position: f32::from(rule),
        ..crate::WidgetValue::default()
    };
    values.set(AT.0, AT.1, value);
    values
}

/// The centre of the square at `place`.
fn centre(canvas: &CanvasModel<'_>, place: usize) -> Point {
    let rect = canvas.scene.module(AT.0).and_then(|m| m.widget_bounds(AT.1));
    cases::case_square(rect.expect("the squares"), place, canvas.style).center()
}

/// The rules the events set, in order. Any other edit fails the test.
fn rules(events: Vec<CanvasEvent>) -> Vec<u8> {
    let edits = edits(events).into_iter();
    edits
        .map(|event| match event {
            CanvasEvent::SetControl {
                position,
                part: ControlPart::Main,
                ..
            } => cases::rule_at(position),
            other => panic!("{other:?}"),
        })
        .collect()
}

/// One key on the squares, with their tile selected, and the rules it set.
fn key(canvas: &CanvasModel<'_>, state: &mut CanvasInput, key: Key, modifiers: Modifiers) -> Vec<u8> {
    let press = Event::Key(KeyEvent::Pressed {
        key,
        code: kudelma_ui_core::Code::Other,
        modifiers,
        repeat: false,
        text: None,
    });
    let mut out = Reaction::default();
    let bounds = Rect::new(Point::ORIGIN, Size::new(800.0, 600.0));
    canvas.handle(state, Some(&press), None, bounds, Instant::now(), &mut out);
    rules(out.events)
}

/// A click flips its square at the release, and the keyboard is then on it.
/// Two fast clicks are two flips: neither is a reset.
#[test]
fn a_click_flips_a_square_at_the_release() {
    let (scene, values, selected) = (scene(), values(30), BTreeSet::from([AT.0]));
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    let now = Instant::now();
    let at = centre(&canvas, 7);
    for _ in 0..2 {
        assert!(rules(press(&canvas, &mut state, at, now)).is_empty());
        assert_eq!(rules(release(&canvas, &mut state, at, now)), [31]);
        assert_eq!(state.focus.piano_key(), Some(7));
    }
}

/// A drag from a square moves nothing and flips nothing.
#[test]
fn a_drag_from_a_square_does_nothing() {
    let (scene, values, selected) = (scene(), values(30), BTreeSet::from([AT.0]));
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    let now = Instant::now();
    let at = centre(&canvas, 2);
    press(&canvas, &mut state, at, now);
    let far = at + Vector::new(90.0, 40.0);
    let mut events = drag(&canvas, &mut state, far, now);
    events.extend(release(&canvas, &mut state, far, now));
    // A move of no tile only ends the click, as on every pressed control.
    let moves = |event: &CanvasEvent| matches!(event, CanvasEvent::Move { ids, .. } if !ids.is_empty());
    assert!(!events.iter().any(moves));
    assert!(rules(events).is_empty());
}

/// The arrows move from square to square and stop at the ends, Home and End
/// and their compact keys go to them, and Space and Enter flip.
#[test]
fn the_keys_move_and_flip() {
    let (scene, values, selected) = (scene(), values(30), BTreeSet::from([AT.0]));
    let canvas = CanvasModel::new(&scene, &selected).values(&values);
    let mut state = state();
    state.focus.set(AT.0, AT.1, true);
    let command = Modifiers {
        control: !cfg!(target_os = "macos"),
        meta: cfg!(target_os = "macos"),
        ..Modifiers::NONE
    };
    for (press, modifiers, place) in [
        (Key::Left, Modifiers::NONE, 0),
        (Key::Right, Modifiers::NONE, 1),
        (Key::End, Modifiers::NONE, 7),
        (Key::Right, Modifiers::NONE, 7),
        (Key::Home, Modifiers::NONE, 0),
        (Key::Right, command, 7),
        (Key::Left, command, 0),
    ] {
        assert!(key(&canvas, &mut state, press, modifiers).is_empty());
        assert_eq!(state.focus.piano_key(), Some(place), "after {press:?}");
    }
    // Case 7 is the highest bit.
    assert_eq!(key(&canvas, &mut state, Key::Space, Modifiers::NONE), [30 + 128]);
    assert_eq!(key(&canvas, &mut state, Key::Enter, Modifiers::NONE), [30 + 128]);
}
