//! Tests that hold for every widget kind in the list (ADR-0073): each one
//! is in `Widget::samples`, because the `widgets!` macro builds that list
//! from the same lines as the enum, so these tests reach a new kind with
//! no change, except `of_kind_finds_each_sample`, whose `match` the
//! compiler makes name the new kind.

use super::*;
use crate::draw::tests::PANEL;
use crate::paint::testing::{Painted, Recorder};
use loom_ui_core::Size;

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

/// Every kind paints something, and only inside its bounds: a widget never
/// draws over its neighbours.
#[test]
fn every_kind_paints_inside_its_bounds() {
    for widget in Widget::samples() {
        let mut recorder = Recorder::default();
        widget.paint(bounds(), bounds(), &mut recorder, &PANEL);
        assert!(!recorder.painted.is_empty(), "{widget:?} painted nothing");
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

/// A kind that is not live, turned off or below the input layer, reports
/// nothing to the app, whatever key, step, or press reaches it.
#[test]
fn no_kind_reports_while_not_live() {
    let id = UiId::panel("widget");
    let now = Some(Instant::now());
    for widget in Widget::samples() {
        let mut slide = Sliding::default();
        let mut cx = Cx::new(&id, now, false, false, &mut slide);
        widget.key(&mut cx, Key::Right, Modifiers::default());
        widget.step(&mut cx, true);
        let taken = widget.press(&mut cx, bounds(), bounds().center());
        assert!(!taken, "{widget:?} took a press while turned off");
        assert!(cx.slid.is_empty(), "{widget:?} reported {:?}", cx.slid);
    }
}

/// A kind that takes a press as its own also takes it while live, and a
/// kind that does not grab a press leaves it for the click: the two parts
/// agree, so a drag source never starts a drag a widget then also takes.
#[test]
fn a_kind_that_grabs_takes_the_press() {
    let id = UiId::panel("widget");
    for widget in Widget::samples() {
        let mut slide = Sliding::default();
        let mut cx = Cx::new(&id, Some(Instant::now()), false, true, &mut slide);
        let taken = widget.press(&mut cx, bounds(), bounds().center());
        assert_eq!(taken, widget.grabs(), "{widget:?}");
    }
}

/// Each sample is its element kind's widget again: `Widget::of_kind` and the
/// list agree on which element kinds are widgets.
#[test]
fn of_kind_finds_each_sample() {
    use crate::element::Kind;
    for widget in Widget::samples() {
        let kind = match &widget {
            Widget::Slider(slider) => Kind::Slider(*slider),
            Widget::CheckMark(on) => Kind::CheckMark { on: *on },
            Widget::RadioMark(selected) => Kind::RadioMark { selected: *selected },
            Widget::Glyph(glyph) => Kind::Glyph(*glyph),
            Widget::Icon(look) => Kind::Icon(*look),
            Widget::Drawing(quads) => Kind::Drawing(quads.clone()),
        };
        assert_eq!(Widget::of_kind(&kind), Some(widget));
    }
}

/// A slider turned off still takes a screen reader's step, and does
/// nothing with it, so the step goes to no other handler.
#[test]
fn a_slider_turned_off_still_takes_a_step() {
    let id = UiId::panel("widget");
    let mut slide = Sliding::default();
    let mut cx = Cx::new(&id, Some(Instant::now()), false, false, &mut slide);
    assert!(Widget::Slider(crate::slider::sample()).step(&mut cx, true));
    assert!(cx.slid.is_empty());
}
