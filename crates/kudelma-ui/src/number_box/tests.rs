//! Tests for `number_box.rs`: its keys without a runtime, then a drag, a
//! still click, a double-click, typing, and the field that takes its place,
//! through the runtime and the headless harness (panel-widgets.md, Number,
//! and Typing a value).
//!
//! The geometry: a 16 px stop, then the box, 400 px wide and 30 tall, at
//! y 16. Its whole travel takes a 200 px drag.

use super::*;
use crate::Length;
use crate::SlidePhase::{End, Move, Start};
use crate::access::{Access, Action, Role, Value};
use crate::element::Element;
use crate::event::{AccessEvent, DriverEvent};
use crate::headless::Harness;
use crate::layout::tests::{Mono, STYLE};
use crate::view::Layer;
use crate::window::scroll::tests::{
    Message, Shown, id, key, key_with, list_panel, pointer, shifted, showing, step, stop,
};
use kudelma_ui_core::{Code, Event, KeyEvent, PointerButton, PointerEvent, UiId};
use std::time::Duration;

/// No modifiers.
const NONE: Modifiers = Modifiers::NONE;

/// The shortcut key alone, as the tests' platform has it.
fn shortcut() -> Modifiers {
    Modifiers::platform_shortcut()
}

/// True when `a` and `b` are within a millionth of each other.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-6
}

/// A continuous box steps as a knob: 1% by arrow, 0.1% with Shift, 10%
/// by page, and the ends by Home and End; the shortcut key with Up and
/// Down takes the page step and with Left and Right goes to the ends, for
/// a keyboard with no Page or Home keys.
#[test]
fn a_continuous_box_steps_as_a_knob() {
    let number = NumberBox::new(0.5, 200.0);
    let to = |key, modifiers| {
        number
            .after_key(0.5, key, modifiers, shortcut())
            .expect("a key it takes")
    };
    assert!(near(to(Key::Up, NONE), 0.51));
    assert!(near(to(Key::Right, NONE), 0.51));
    assert!(near(to(Key::Down, NONE), 0.49));
    assert!(near(to(Key::Up, Modifiers::SHIFT), 0.501));
    assert!(near(to(Key::PageUp, NONE), 0.6));
    assert!(near(to(Key::PageDown, NONE), 0.4));
    assert!(near(to(Key::Up, shortcut()), 0.6));
    assert!(near(to(Key::Down, shortcut()), 0.4));
    assert_eq!(to(Key::Home, NONE), 0.0);
    assert_eq!(to(Key::End, NONE), 1.0);
    assert_eq!(to(Key::Left, shortcut()), 0.0);
    assert_eq!(to(Key::Right, shortcut()), 1.0);
    assert_eq!(number.after_key(0.5, Key::Up, Modifiers::ALT, shortcut()), None);
    assert_eq!(number.after_key(0.5, Key::Space, NONE, shortcut()), None);
}

/// A whole-number box, a spin button, steps one value by arrow with no
/// finer step, and 4 values by page (panel-widgets.md, Number, Whole
/// numbers).
#[test]
fn a_whole_box_steps_by_one_value_and_pages_by_four() {
    let number = NumberBox::new(0.5, 200.0).whole(0.05);
    let to = |key, modifiers| {
        number
            .after_key(0.5, key, modifiers, shortcut())
            .expect("a key it takes")
    };
    assert!(near(to(Key::Up, NONE), 0.55));
    assert!(near(to(Key::Up, Modifiers::SHIFT), 0.55), "no finer step");
    assert!(near(to(Key::PageUp, NONE), 0.7));
    assert!(near(to(Key::Down, shortcut()), 0.3));
}

/// A box given its own big step takes it by Page Up and Page Down and by
/// the shortcut key with Up and Down, and keeps its arrow step: a depth's
/// box, whose travel is -100 to 100, steps 1 and 10 points as its field
/// does.
#[test]
fn a_box_takes_the_big_step_it_is_given() {
    let number = NumberBox::new(0.5, 200.0).key_step(0.005).page_step(0.05);
    let to = |key, modifiers| {
        number
            .after_key(0.5, key, modifiers, shortcut())
            .expect("a key it takes")
    };
    assert!(near(to(Key::Up, NONE), 0.505), "the arrow step stays");
    assert!(near(to(Key::PageUp, NONE), 0.55));
    assert!(near(to(Key::PageDown, NONE), 0.45));
    assert!(near(to(Key::Up, shortcut()), 0.55));
    assert!(near(to(Key::Down, shortcut()), 0.45));
}

/// The box's UI ID.
fn tempo() -> UiId {
    id("tempo")
}

/// A stop, then the box at 0.5. With `default` it resets there on a
/// double-click. From version 1 on, the box's field is in its place, as an
/// app shows one once the box asks to be typed in.
fn build(version: u32, default: Option<f32>) -> Vec<(UiId, Layer, Element)> {
    let shown = if version == 0 {
        let mut number = NumberBox::new(0.5, 200.0);
        if let Some(default) = default {
            number = number.default(default);
        }
        Element::number_box(number, "120 BPM", STYLE).access(
            Access::new(Role::Slider, "Tempo")
                .value(Value::Number {
                    value: 120.0,
                    min: 20.0,
                    max: 300.0,
                    step: None,
                })
                .action(Action::Increment)
                .action(Action::Decrement),
        )
    } else {
        Element::field("120", STYLE, 0.0).access(Access::new(Role::TextInput, "Tempo"))
    };
    let shown = shown
        .width(Length::Fixed(400.0))
        .height(Length::Fixed(30.0))
        .key("tempo");
    list_panel(Element::column([stop("before"), shown]))
}

/// The box with no default.
fn plain(version: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    build(version, None)
}

/// The box with its default at 0.2.
fn with_default(version: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    build(version, Some(0.2))
}

/// A point inside the box, at its middle line.
const MIDDLE: Point = Point::new(200.0, 31.0);

/// `MIDDLE` moved `up` pixels up.
fn up(up: f32) -> Point {
    Point::new(MIDDLE.x, MIDDLE.y - up)
}

/// A left press at `point`.
fn press(point: Point) -> DriverEvent {
    pointer(PointerEvent::Pressed(PointerButton::Left), point)
}

/// A left release at `point`.
fn release(point: Point) -> DriverEvent {
    pointer(PointerEvent::Released(PointerButton::Left), point)
}

/// The pointer moved to `point`.
fn move_to(point: Point) -> DriverEvent {
    pointer(PointerEvent::Moved, point)
}

/// A key that types `text`.
fn typed(text: &str) -> DriverEvent {
    DriverEvent::Input {
        event: Event::Key(KeyEvent::Pressed {
            key: Key::Character(text.chars().next().expect("a character")),
            modifiers: Modifiers::NONE,
            repeat: false,
            text: Some(text.into()),
            code: Code::Other,
        }),
        pointer: None,
    }
}

/// Asserts the app heard `expected` from the box, positions to a
/// millionth.
#[track_caller]
fn assert_slid(harness: &Harness<Shown>, expected: &[(f32, crate::SlidePhase)]) {
    let got: Vec<(f32, crate::SlidePhase)> = harness.app().slid.iter().map(|(_, at, phase)| (*at, *phase)).collect();
    let same = got.len() == expected.len()
        && got
            .iter()
            .zip(expected)
            .all(|((at, phase), (want, want_phase))| near(*at, *want) && phase == want_phase);
    assert!(same, "{got:?} is not {expected:?}");
}

/// Tab to the box, past the stop before it.
fn tab_in(harness: &mut Harness<Shown>) {
    step(harness, key(Key::Tab));
    step(harness, key(Key::Tab));
    assert_eq!(harness.runtime().focused(), Some(&tempo()));
}

/// A drag up raises the value and a drag down lowers it, relative to the
/// press: the press moves nothing, nor does a move inside 4 px, and the
/// whole travel takes the box's 200 px throw. Shift is ten times finer.
#[test]
fn a_drag_up_raises_it_from_where_it_was() {
    let mut harness = showing(plain);
    step(&mut harness, press(MIDDLE));
    step(&mut harness, move_to(up(3.0)));
    assert!(harness.app().slid.is_empty(), "inside the slop, nothing moves");
    step(&mut harness, move_to(up(5.0)));
    step(&mut harness, move_to(up(45.0)));
    step(&mut harness, shift(Modifiers::SHIFT));
    step(&mut harness, move_to(up(85.0)));
    step(&mut harness, release(up(85.0)));
    assert_slid(&harness, &[(0.5, Start), (0.7, Move), (0.72, Move), (0.72, End)]);
    assert!(harness.app().typing.is_empty(), "a drag opens no field");
    assert_eq!(harness.runtime().focused(), Some(&tempo()), "the press focuses it");
}

/// The modifiers held changed to `modifiers`.
fn shift(modifiers: Modifiers) -> DriverEvent {
    DriverEvent::Input {
        event: Event::Key(KeyEvent::ModifiersChanged(modifiers)),
        pointer: None,
    }
}

/// A still click on a box with no default opens it for typing at once,
/// holding its value; the field in its place has the focus, with all its
/// text selected.
#[test]
fn a_still_click_opens_it_holding_its_value() {
    let mut harness = showing(plain);
    step(&mut harness, press(MIDDLE));
    step(&mut harness, move_to(up(2.0)));
    step(&mut harness, release(up(2.0)));
    assert_eq!(harness.app().typing, vec![(tempo(), None)]);
    harness.lay_out(&mut Mono::default());
    assert_eq!(harness.runtime().focused(), Some(&tempo()), "the focus stays");
    assert_eq!(harness.runtime().field_text(&tempo()), Some("120"));
    assert_eq!(
        harness.runtime().field_selection(&tempo()),
        Some((0, 3)),
        "all selected"
    );
    assert!(harness.app().slid.is_empty());
}

/// On a box with a default, a still click opens it only once a second
/// press can no longer make a double-click; a double-click resets it and
/// opens nothing.
#[test]
fn a_double_click_resets_it_and_opens_nothing() {
    let mut harness = showing(with_default);
    step(&mut harness, press(MIDDLE));
    step(&mut harness, release(MIDDLE));
    assert!(harness.app().typing.is_empty(), "not yet: it may be a double-click");
    harness.advance(Duration::from_millis(100));
    step(&mut harness, press(MIDDLE));
    step(&mut harness, release(MIDDLE));
    assert_slid(&harness, &[(0.5, Start), (0.2, Move), (0.2, End)]);
    harness.advance(Duration::from_millis(1000));
    assert!(harness.app().typing.is_empty(), "a reset leaves no field open");

    let mut harness = showing(with_default);
    step(&mut harness, press(MIDDLE));
    step(&mut harness, release(MIDDLE));
    assert!(harness.next().deadline.is_some(), "the runtime wakes to open it");
    harness.advance(Duration::from_millis(400));
    assert_eq!(harness.app().typing, vec![(tempo(), None)]);
}

/// A still click waiting out the double-click time opens nothing once the
/// focus has left the box: a field opening then would take the focus back
/// from where the player moved it.
#[test]
fn a_still_click_opens_nothing_once_the_focus_left() {
    let mut harness = showing(with_default);
    step(&mut harness, press(MIDDLE));
    step(&mut harness, release(MIDDLE));
    assert_eq!(harness.runtime().focused(), Some(&tempo()));
    step(&mut harness, shifted(Key::Tab));
    assert_eq!(harness.runtime().focused(), Some(&id("before")), "Shift+Tab moved on");
    harness.advance(Duration::from_millis(1000));
    assert!(harness.app().typing.is_empty(), "no field opened");
    assert_eq!(harness.runtime().focused(), Some(&id("before")), "the focus stayed");
}

/// With the focus on the box, a digit, a minus sign, or a decimal point
/// opens it for typing with that character, and Enter opens it holding
/// its value; a letter does neither.
#[test]
fn a_digit_or_enter_opens_it_for_typing() {
    for (text, start) in [
        ("7", Some("7")),
        ("-", Some("-")),
        ("\u{2212}", Some("\u{2212}")),
        (".", Some(".")),
    ] {
        let mut harness = showing(plain);
        tab_in(&mut harness);
        step(&mut harness, typed(text));
        assert_eq!(
            harness.app().typing,
            vec![(tempo(), start.map(str::to_string))],
            "{text}"
        );
    }
    let mut harness = showing(plain);
    tab_in(&mut harness);
    step(&mut harness, typed("x"));
    assert!(harness.app().typing.is_empty(), "a letter opens nothing");
    step(&mut harness, key(Key::Enter));
    assert_eq!(harness.app().typing, vec![(tempo(), None)]);
}

/// The arrows step the focused box in one group of keys, as a slider's,
/// and a digit typed during the group ends it first, so its undo step
/// closes before typing starts.
#[test]
fn keys_step_it_and_typing_ends_their_group() {
    let mut harness = showing(plain);
    tab_in(&mut harness);
    step(&mut harness, key(Key::Up));
    step(&mut harness, shifted(Key::Up));
    step(&mut harness, key_with(Key::Down, shortcut()));
    step(&mut harness, typed("4"));
    assert_slid(
        &harness,
        &[(0.5, Start), (0.51, Move), (0.511, Move), (0.411, Move), (0.411, End)],
    );
    assert_eq!(harness.app().typing, vec![(tempo(), Some("4".into()))]);
}

/// A screen reader's Increment steps it by one key step.
#[test]
fn increment_steps_it() {
    let mut harness = showing(plain);
    harness.send(Message::Describe);
    let nodes = harness.app().nodes.clone().expect("the nodes");
    let (node, _) = nodes
        .nodes
        .iter()
        .find(|(_, node)| node.label() == Some("Tempo"))
        .cloned()
        .expect("the box's node");
    step(
        &mut harness,
        DriverEvent::Accessibility(AccessEvent::Action(accesskit::ActionRequest {
            action: accesskit::Action::Increment,
            target_tree: accesskit::TreeId::ROOT,
            target_node: node,
            data: None,
        })),
    );
    assert_slid(&harness, &[(0.5, Start), (0.51, Move)]);
}
