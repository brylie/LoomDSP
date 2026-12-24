//! Tests that hold for every widget kind in the list (ADR-0073): each one
//! is in `Widget::samples`, because the `kinds!` registry builds that list
//! from the same lines as the enum, so these tests reach a new kind with
//! no change.

use super::*;
use crate::draw::tests::PANEL;
use crate::paint::testing::{Painted, Recorder};
use crate::select::Typed;
use kudelma_ui_core::{Point, Rect, Size};

/// Where each sample is laid out for these tests.
fn bounds() -> Rect {
    Rect::new(Point::new(10.0, 20.0), Size::new(120.0, 24.0))
}

/// True when `inner` lies inside `outer`.
fn inside(inner: Rect, outer: Rect) -> bool {
    inner.x >= outer.x
        && inner.y >= outer.y
        && inner.x + inner.width <= outer.x + outer.width
        && inner.y + inner.height <= outer.y + outer.height
}

/// Runs `part` with a context for the widget "widget" behind `gate`, with
/// fresh lasting state and no open list, and returns what it gave and the
/// effects it asked for.
fn run<T>(gate: Gate, part: impl FnOnce(&mut Cx<'_>) -> T) -> (T, Vec<Effect>) {
    let id = UiId::panel("widget");
    let (mut slide, mut typed) = (Sliding::default(), Typed::default());
    let lasting = Lasting {
        slide: &mut slide,
        typed: &mut typed,
        open: None,
    };
    let mut cx = Cx::new(&id, Some(Instant::now()), false, gate, lasting);
    let given = part(&mut cx);
    (given, cx.effects)
}

/// A press of `key` alone, not repeated.
fn press(key: Key) -> KeyPress<'static> {
    KeyPress {
        key,
        modifiers: Modifiers::default(),
        text: None,
    }
}

/// On, and in the layer that takes input.
const LIVE: Gate = Gate {
    off: false,
    in_layer: true,
};

/// Turned off, and below the layer that takes input.
const DEAD: Gate = Gate {
    off: true,
    in_layer: false,
};

/// Every kind paints only inside its bounds, and every kind but the
/// select and the number box paints something: each is a row,
/// whose box is its look and whose mark, label, or text are elements
/// inside it.
#[test]
fn every_kind_paints_inside_its_bounds() {
    for widget in Widget::samples() {
        let mut recorder = Recorder::default();
        widget.paint(bounds(), bounds(), &mut recorder, &PANEL);
        let draws_itself = !matches!(widget, Widget::Select(_) | Widget::NumberBox(_));
        assert_eq!(
            !recorder.painted.is_empty(),
            draws_itself,
            "{widget:?}: {:?}",
            recorder.painted
        );
        for painted in &recorder.painted {
            match painted {
                Painted::Quad(quad) => assert!(inside(quad.rect, bounds()), "{widget:?}: {quad:?}"),
                Painted::Icon(run) => assert!(inside(run.rect, bounds()), "{widget:?}: {run:?}"),
                Painted::Segment(segment) => {
                    for point in [segment.from, segment.to] {
                        assert!(bounds().contains(point), "{widget:?}: {segment:?}");
                    }
                }
                other => panic!("{widget:?} painted {other:?}, which a widget kind does not"),
            }
        }
    }
}

/// A kind that is turned off and below the input layer does nothing with
/// a key at either step of the key route or a screen reader's step.
#[test]
fn no_kind_acts_on_a_key_or_a_step_while_not_live() {
    for widget in Widget::samples() {
        let (_, effects) = run(DEAD, |cx| {
            for key in [Key::Down, Key::Right, Key::Space] {
                let press = press(key);
                widget.key_first(cx, &press);
                widget.key(cx, &press);
            }
            widget.step(cx, true);
        });
        assert!(effects.is_empty(), "{widget:?} asked for {effects:?}");
    }
}

/// A kind that takes a press as its own also takes it while live, and a
/// kind that does not grab a press leaves it for the click: the two parts
/// agree, so a drag source never starts a drag a widget then also takes.
#[test]
fn a_kind_that_grabs_takes_the_press() {
    for widget in Widget::samples() {
        let (taken, _) = run(LIVE, |cx| widget.press(cx, bounds(), bounds().center()));
        assert_eq!(taken, widget.grabs(), "{widget:?}");
    }
}

/// A slider turned off still takes a screen reader's step, and does
/// nothing with it, so the step goes to no other handler.
#[test]
fn a_slider_turned_off_still_takes_a_step() {
    let slider = Widget::Slider(crate::slider::sample());
    let (taken, effects) = run(
        Gate {
            off: true,
            in_layer: true,
        },
        |cx| slider.step(cx, true),
    );
    assert!(taken);
    assert!(effects.is_empty());
}

/// A turned-off slider or select takes no press, and the press goes on.
/// A press asks only whether it is turned off, not its layer, as the
/// pointer's hit test already chose it: a select on, in any layer, opens.
#[test]
fn a_press_on_a_turned_off_widget() {
    let at = bounds().center();
    let slider = Widget::Slider(crate::slider::sample());
    assert_eq!(run(DEAD, |cx| slider.press(cx, bounds(), at)), (false, Vec::new()));
    let select = Widget::Select(crate::select::sample());
    let off = Gate {
        off: true,
        in_layer: true,
    };
    assert_eq!(run(off, |cx| select.press(cx, bounds(), at)), (false, Vec::new()));
    let on = Gate {
        off: false,
        in_layer: false,
    };
    let (taken, effects) = run(on, |cx| select.press(cx, bounds(), at));
    assert!(taken);
    assert!(
        matches!(effects.as_slice(), [Effect::Open { at: 1, .. }]),
        "{effects:?}"
    );
}
