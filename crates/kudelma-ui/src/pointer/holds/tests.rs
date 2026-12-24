//! One test per pair of hold and reason in section 5, rule 21 (#1096):
//! what ends each thing the pointer holds, and what keeps it. Each test is
//! named after its pair.
//!
//! The press, the scroll thumb, the slider, and the drag source use the
//! scroll container's test app (`window/scroll/tests.rs`), whose panel is
//! in the Panels layer; its `Raise` message is an update that raises the
//! input layer to the Overlays. The capture uses the custom element's test
//! app (`custom/pointer/tests.rs`), whose `Overlay` message opens one.

use super::Hold;
use crate::DragPhase::{self, Move, Start};
use crate::SlidePhase::End;
use crate::custom::pointer::tests as pad;
use crate::element::Element;
use crate::event::{DriverEvent, WindowEvent};
use crate::headless::Harness;
use crate::layout::tests::STYLE;
use crate::view::Layer;
use crate::window::scroll::tests::{
    Message, Shown, id, key, list, list_panel, offset, pointer, showing, step, stop, ten_rows, with_slider,
};
use kudelma_ui_core::{Event, Key, Point, PointerButton, PointerEvent, UiId};

/// The events that are the reason "the pointer is lost, the window loses
/// the keys, or it hides".
fn losses() -> [DriverEvent; 3] {
    [
        pointer(PointerEvent::Lost, Point::new(200.0, 40.0)),
        DriverEvent::Window(WindowEvent::Focused(false)),
        DriverEvent::Window(WindowEvent::Hidden(true)),
    ]
}

/// The pointer leaving the window: an event with no position.
fn left_window() -> DriverEvent {
    DriverEvent::Input {
        event: Event::Pointer(PointerEvent::LeftWindow),
        pointer: None,
    }
}

/// An update that raises the input layer to the Overlays, above the
/// panel's.
fn raise(harness: &mut Harness<Shown>) {
    harness.send(Message::Raise(Layer::Overlays));
    harness.lay_out(&mut crate::layout::tests::Mono::default());
}

/// A left press at `point`.
fn press(harness: &mut Harness<Shown>, point: Point) {
    step(harness, pointer(PointerEvent::Pressed(PointerButton::Left), point));
}

/// A left release at `point`.
fn release(harness: &mut Harness<Shown>, point: Point) {
    step(harness, pointer(PointerEvent::Released(PointerButton::Left), point));
}

/// A move to `point`.
fn move_to(harness: &mut Harness<Shown>, point: Point) {
    step(harness, pointer(PointerEvent::Moved, point));
}

// Press ------------------------------------------------------------------

/// One button, `a`, at the top left of the panel.
fn one_button(_: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    list_panel(Element::column([stop("a")]))
}

/// A point on the button.
const ON_A: Point = Point::new(4.0, 4.0);

/// A press on `a`, then `between`, then a release on `a`: the clicks heard.
fn press_then(between: impl FnOnce(&mut Harness<Shown>)) -> Vec<UiId> {
    let mut harness = showing(one_button);
    press(&mut harness, ON_A);
    between(&mut harness);
    release(&mut harness, ON_A);
    harness.app().clicks.clone()
}

/// (Press, the pointer left the window): the press ends, so a release back
/// on the button clicks nothing.
#[test]
fn press_ends_when_the_pointer_leaves_the_window() {
    assert!(press_then(|h| step(h, left_window())).is_empty());
}

/// (Press, the input layer rose): the press ends with no click.
#[test]
fn press_ends_when_the_input_layer_rises() {
    assert!(press_then(raise).is_empty());
}

/// (Press, lost): a lost pointer, lost keys, or a hidden window end the
/// press with no click.
#[test]
fn press_ends_when_the_pointer_is_lost() {
    for loss in losses() {
        assert!(press_then(|h| step(h, loss.clone())).is_empty(), "{loss:?}");
    }
}

/// (Press, Escape): the press stays, so the release still clicks.
#[test]
fn press_stays_through_escape() {
    assert_eq!(press_then(|h| step(h, key(Key::Escape))), [id("a")]);
}

// Scroll thumb -----------------------------------------------------------

/// A press on the list's thumb and a drag down, then `between`: whether a
/// move after it still scrolls.
fn thumb_still_drags_after(between: impl FnOnce(&mut Harness<Shown>)) -> bool {
    let mut harness = showing(ten_rows);
    press(&mut harness, Point::new(395.0, 10.0));
    move_to(&mut harness, Point::new(200.0, 40.0));
    between(&mut harness);
    let before = offset(&harness, &list());
    move_to(&mut harness, Point::new(395.0, 90.0));
    offset(&harness, &list()) != before
}

/// (Thumb, the pointer left the window): the thumb stops.
#[test]
fn thumb_stops_when_the_pointer_leaves_the_window() {
    assert!(!thumb_still_drags_after(|h| step(h, left_window())));
}

/// (Thumb, the input layer rose): the thumb stops, so a move under the
/// new layer scrolls nothing (#1096).
#[test]
fn thumb_stops_when_the_input_layer_rises() {
    assert!(!thumb_still_drags_after(raise));
}

/// (Thumb, lost): the thumb stops.
#[test]
fn thumb_stops_when_the_pointer_is_lost() {
    for loss in losses() {
        assert!(!thumb_still_drags_after(|h| step(h, loss.clone())), "{loss:?}");
    }
}

/// (Thumb, Escape): the thumb goes on dragging.
#[test]
fn thumb_keeps_dragging_through_escape() {
    assert!(thumb_still_drags_after(|h| step(h, key(Key::Escape))));
}

// Slider -----------------------------------------------------------------

/// A press on the slider and a drag to x 60, then `between`, a move to
/// x 150, and a release there: every report the app heard.
fn slide_then(between: impl FnOnce(&mut Harness<Shown>)) -> Vec<(UiId, f32, crate::SlidePhase)> {
    let mut harness = showing(with_slider);
    press(&mut harness, Point::new(10.0, 10.0));
    move_to(&mut harness, Point::new(60.0, 10.0));
    between(&mut harness);
    move_to(&mut harness, Point::new(150.0, 10.0));
    release(&mut harness, Point::new(150.0, 10.0));
    harness.app().slid.clone()
}

/// The number of Ends among `reports`.
fn ends(reports: &[(UiId, f32, crate::SlidePhase)]) -> usize {
    reports.iter().filter(|(_, _, phase)| *phase == End).count()
}

/// The position the drag had reached at x 60, with no reason between.
fn at_60() -> f32 {
    let mut harness = showing(with_slider);
    press(&mut harness, Point::new(10.0, 10.0));
    move_to(&mut harness, Point::new(60.0, 10.0));
    harness.app().slid.last().expect("the drag moved").1
}

/// (Slider, the pointer left the window): the drag goes on, wherever the
/// pointer goes, and the release ends it at x 150 with one End.
#[test]
fn slider_drag_goes_on_when_the_pointer_leaves_the_window() {
    let heard = slide_then(|h| step(h, left_window()));
    assert_eq!(ends(&heard), 1, "{heard:?}");
    let (_, last, phase) = heard.last().cloned().unwrap();
    assert_eq!(phase, End);
    assert!(last > at_60(), "the move outside moved it: {heard:?}");
}

/// (Slider, the pointer left the window), then a release outside, which
/// has no position: the release ends the drag with one End, and a move
/// after it, with no button down, changes nothing.
#[test]
fn slider_drag_ends_on_a_release_outside_the_window() {
    let mut harness = showing(with_slider);
    press(&mut harness, Point::new(10.0, 10.0));
    move_to(&mut harness, Point::new(60.0, 10.0));
    step(&mut harness, left_window());
    step(
        &mut harness,
        DriverEvent::Input {
            event: Event::Pointer(PointerEvent::Released(PointerButton::Left)),
            pointer: None,
        },
    );
    let ended = harness.app().slid.clone();
    assert_eq!(ends(&ended), 1, "{ended:?}");
    move_to(&mut harness, Point::new(150.0, 10.0));
    assert_eq!(harness.app().slid, ended, "no button is down, so nothing moves");
}

/// (Slider, the input layer rose): the drag ends where it was when the
/// layer rose, with one End, and the move and release under the new layer
/// change nothing (#1096).
#[test]
fn slider_drag_ends_when_the_input_layer_rises() {
    let heard = slide_then(raise);
    assert_eq!(ends(&heard), 1, "{heard:?}");
    let (_, last, phase) = heard.last().cloned().unwrap();
    assert_eq!(phase, End, "the End is the last report: {heard:?}");
    assert_eq!(last, at_60(), "it stopped at its value when the layer rose");
}

/// (Slider, lost): the drag ends where it is, with one End.
#[test]
fn slider_drag_ends_when_the_pointer_is_lost() {
    for loss in losses() {
        let heard = slide_then(|h| step(h, loss.clone()));
        assert_eq!(ends(&heard), 1, "{loss:?}: {heard:?}");
        assert_eq!(heard.last().unwrap().1, at_60(), "{loss:?}");
    }
}

/// (Slider, Escape): the drag goes on, and the release ends it.
#[test]
fn slider_drag_goes_on_through_escape() {
    let heard = slide_then(|h| step(h, key(Key::Escape)));
    assert_eq!(ends(&heard), 1, "{heard:?}");
    assert!(heard.last().unwrap().1 > at_60(), "{heard:?}");
}

// Drag source ------------------------------------------------------------

/// A label that drags, at the top left of the panel.
fn source(_: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    list_panel(Element::column([
        Element::text("Drag me", STYLE).key("label").drag_source(),
        stop("after"),
    ]))
}

/// A press on the label and a move past the slop, then `between`, a move,
/// and a release: the phases the app heard.
fn drag_then(between: impl FnOnce(&mut Harness<Shown>)) -> Vec<DragPhase> {
    let mut harness = showing(source);
    press(&mut harness, Point::new(4.0, 4.0));
    move_to(&mut harness, Point::new(30.0, 4.0));
    between(&mut harness);
    move_to(&mut harness, Point::new(60.0, 4.0));
    release(&mut harness, Point::new(60.0, 4.0));
    harness.app().dragged.iter().map(|(_, phase, _)| *phase).collect()
}

/// A cancel by anything but Escape.
const CANCELLED: DragPhase = DragPhase::Cancel { escape: false };

/// (Drag source, the pointer left the window): the drag goes on, with a
/// Move that has no point, and the release ends it.
#[test]
fn drag_source_goes_on_when_the_pointer_leaves_the_window() {
    let mut harness = showing(source);
    press(&mut harness, Point::new(4.0, 4.0));
    move_to(&mut harness, Point::new(30.0, 4.0));
    step(&mut harness, left_window());
    assert_eq!(harness.app().dragged.last(), Some(&(id("label"), Move, None)));
    let phases = drag_then(|h| step(h, left_window()));
    assert_eq!(phases, [Start, Move, Move, DragPhase::End]);
}

/// (Drag source, the input layer rose): the drag is cancelled, once.
#[test]
fn drag_source_is_cancelled_when_the_input_layer_rises() {
    assert_eq!(drag_then(raise), [Start, CANCELLED]);
}

/// (Drag source, lost): the drag is cancelled, once.
#[test]
fn drag_source_is_cancelled_when_the_pointer_is_lost() {
    for loss in losses() {
        assert_eq!(drag_then(|h| step(h, loss.clone())), [Start, CANCELLED], "{loss:?}");
    }
}

/// (Drag source, Escape): a started drag is cancelled as Escape, and the
/// key is taken.
#[test]
fn drag_source_is_cancelled_by_escape() {
    let mut harness = showing(source);
    press(&mut harness, Point::new(4.0, 4.0));
    move_to(&mut harness, Point::new(30.0, 4.0));
    step(&mut harness, key(Key::Escape));
    release(&mut harness, Point::new(30.0, 4.0));
    let phases: Vec<_> = harness.app().dragged.iter().map(|(_, phase, _)| *phase).collect();
    assert_eq!(phases, [Start, DragPhase::Cancel { escape: true }]);
    assert!(harness.app().unclaimed.borrow().is_empty(), "the key is taken");
}

// Capture ----------------------------------------------------------------

/// A press on the pad, then `between`, a move, and a release: what the app
/// heard.
fn capture_then(between: impl FnOnce(&mut Harness<pad::Drags>)) -> Vec<pad::Message> {
    let mut harness = pad::harness();
    pad::press_pad(&mut harness);
    between(&mut harness);
    pad::step(&mut harness, 60.0, 50.0, PointerEvent::Moved);
    pad::step(&mut harness, 60.0, 50.0, PointerEvent::Released(PointerButton::Left));
    pad::log(&harness)
}

/// (Capture, the pointer left the window): the capture goes on.
#[test]
fn capture_goes_on_when_the_pointer_leaves_the_window() {
    let heard = capture_then(|h| {
        h.step(left_window());
    });
    assert_eq!(
        heard,
        [pad::Message::Began, pad::Message::Dragged(60.0), pad::Message::Done]
    );
}

/// (Capture, the input layer rose): the capture is cancelled.
#[test]
fn capture_is_cancelled_when_the_input_layer_rises() {
    let heard = capture_then(|h| pad::send(h, pad::Message::Overlay(true)));
    assert_eq!(
        heard,
        [pad::Message::Began, pad::Message::Overlay(true), pad::Message::Undone]
    );
}

/// (Capture, lost): the capture is cancelled.
#[test]
fn capture_is_cancelled_when_the_pointer_is_lost() {
    for loss in [
        DriverEvent::Input {
            event: Event::Pointer(PointerEvent::Lost),
            pointer: None,
        },
        DriverEvent::Window(WindowEvent::Focused(false)),
        DriverEvent::Window(WindowEvent::Hidden(true)),
    ] {
        let heard = capture_then(|h| {
            h.step(loss.clone());
        });
        assert_eq!(heard, [pad::Message::Began, pad::Message::Undone], "{loss:?}");
    }
}

/// (Capture, Escape): the capture goes on; the element hears the key.
#[test]
fn capture_goes_on_through_escape() {
    let heard = capture_then(|h| {
        h.step(key(Key::Escape));
    });
    assert_eq!(
        heard,
        [pad::Message::Began, pad::Message::Dragged(60.0), pad::Message::Done]
    );
}

/// `Hold::ALL` lists every hold, once: a hold the match answers but the
/// list leaves out would never end. The match below has no wildcard, so a
/// new hold does not build until it has a place here.
#[test]
fn all_lists_every_hold() {
    let place = |hold: Hold| match hold {
        Hold::Press => 0,
        Hold::Thumb => 1,
        Hold::Slide => 2,
        Hold::DragSource => 3,
        Hold::Capture => 4,
    };
    let mut places: Vec<usize> = Hold::ALL.into_iter().map(place).collect();
    places.sort_unstable();
    assert_eq!(places, (0..Hold::ALL.len()).collect::<Vec<_>>());
}
