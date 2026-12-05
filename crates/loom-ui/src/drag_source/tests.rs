mod runtime;

use super::*;

/// The UI ID of the source in these tests.
fn source() -> UiId {
    UiId::panel("row").with("label")
}

/// A move short of the slop reports nothing; past it, Start, then Move.
#[test]
fn a_drag_starts_past_the_slop() {
    let mut drags = DragSources::default();
    drags.press(source(), Layer::Panels, Point::new(10.0, 10.0), None);
    assert_eq!(drags.moved(Point::new(12.0, 11.0)), None, "a click's wobble");
    assert_eq!(drags.dragging(), None);
    let start = drags.moved(Point::new(15.0, 10.0));
    assert_eq!(start, Some((source(), DragPhase::Start, Some(Point::new(15.0, 10.0)))));
    assert_eq!(drags.dragging(), Some(&source()));
    let next = drags.moved(Point::new(16.0, 10.0));
    assert_eq!(next, Some((source(), DragPhase::Move, Some(Point::new(16.0, 10.0)))));
}

/// A release with no drag reports nothing, so it stays a click; after a
/// drag it reports End. Either way the press ends.
#[test]
fn a_release_ends_the_drag_or_leaves_a_click() {
    let mut drags = DragSources::default();
    drags.press(source(), Layer::Panels, Point::new(10.0, 10.0), None);
    assert_eq!(drags.released(Some(Point::new(11.0, 10.0))), None);
    assert!(!drags.holds());
    drags.press(source(), Layer::Panels, Point::new(10.0, 10.0), None);
    let _ = drags.moved(Point::new(30.0, 10.0));
    let end = drags.released(Some(Point::new(31.0, 10.0)));
    assert_eq!(end, Some((source(), DragPhase::End, Some(Point::new(31.0, 10.0)))));
    assert!(!drags.holds());
}

/// A cancel reports Cancel at the last point only once the drag started.
#[test]
fn a_cancel_reports_only_a_started_drag() {
    let mut drags = DragSources::default();
    drags.press(source(), Layer::Panels, Point::new(10.0, 10.0), None);
    assert_eq!(drags.cancel(false), None);
    assert!(!drags.holds());
    drags.press(source(), Layer::Panels, Point::new(10.0, 10.0), None);
    let _ = drags.moved(Point::new(30.0, 10.0));
    let cancel = drags.cancel(true);
    let escape = DragPhase::Cancel { escape: true };
    assert_eq!(cancel, Some((source(), escape, Some(Point::new(30.0, 10.0)))));
}

/// The input layer rising above the source's layer cancels; at or below it
/// nothing happens.
#[test]
fn an_overlay_cancels_the_drag() {
    let mut drags = DragSources::default();
    drags.press(source(), Layer::Panels, Point::new(10.0, 10.0), None);
    let _ = drags.moved(Point::new(30.0, 10.0));
    assert_eq!(drags.cancel_below(Layer::Panels), None);
    assert!(drags.holds());
    let cancel = drags.cancel_below(Layer::Overlays);
    assert_eq!(
        cancel.map(|(_, phase, _)| phase),
        Some(DragPhase::Cancel { escape: false })
    );
}

/// A source that leaves the layout cancels; one still laid out does not.
#[test]
fn a_source_that_leaves_cancels() {
    let mut drags = DragSources::default();
    drags.press(source(), Layer::Panels, Point::new(10.0, 10.0), None);
    let _ = drags.moved(Point::new(30.0, 10.0));
    assert_eq!(drags.cancel_gone(|_| true), None);
    let cancel = drags.cancel_gone(|_| false);
    assert_eq!(
        cancel.map(|(_, phase, _)| phase),
        Some(DragPhase::Cancel { escape: false })
    );
}

/// The pointer leaving the window moves a started drag to no point, and a
/// release there ends it with none. Before the drag starts, leaving
/// reports nothing.
#[test]
fn outside_the_window_the_drag_has_no_point() {
    let mut drags = DragSources::default();
    drags.press(source(), Layer::Panels, Point::new(10.0, 10.0), None);
    assert_eq!(drags.left(), None);
    let _ = drags.moved(Point::new(30.0, 10.0));
    assert_eq!(drags.left(), Some((source(), DragPhase::Move, None)));
    assert_eq!(drags.released(None), Some((source(), DragPhase::End, None)));
    assert!(!drags.holds());
}

/// A new press forgets a press whose drag never started, and keeps one
/// whose drag did.
#[test]
fn a_new_press_forgets_a_press_with_no_drag() {
    let mut drags = DragSources::default();
    drags.press(source(), Layer::Panels, Point::new(10.0, 10.0), None);
    drags.forget_press();
    assert!(!drags.holds());
    drags.press(source(), Layer::Panels, Point::new(10.0, 10.0), None);
    let _ = drags.moved(Point::new(30.0, 10.0));
    drags.forget_press();
    assert_eq!(drags.dragging(), Some(&source()));
}
