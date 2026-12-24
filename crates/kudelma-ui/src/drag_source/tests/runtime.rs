//! Tests for a drag source through the runtime and the headless harness
//! (ui-layer.md, section 5, rule 20): a click stays a click, a drag
//! reports Start, Move, and End with no click, and Escape, a lost window
//! focus, an overlay, and the source leaving cancel it.
//!
//! The geometry: one label, "Drag me", at the top left of a 400 by 200
//! window.

use crate::DragPhase::{self, End, Move, Start};
use crate::access::{Access, Action, Role, Value};
use crate::element::{Element, Length};
use crate::event::{DriverEvent, WindowEvent};
use crate::headless::Harness;
use crate::layout::tests::{Mono, STYLE};
use crate::view::Layer;
use crate::window::scroll::tests::{Message, Shown, container, id, key, list_panel, pointer, showing, step, stop};
use kudelma_ui_core::{Cursor, Event, Key, KeyEvent, Modifiers, Point, PointerButton, PointerEvent, UiId};

/// The label's UI ID.
fn label() -> UiId {
    id("label")
}

/// A label that drags, in version 0; nothing in version 1, as when the
/// source leaves the layout.
fn one(version: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    let rows = (version == 0).then(|| Element::text("Drag me", STYLE).key("label").drag_source());
    list_panel(Element::column(rows.into_iter().chain([stop("after")])))
}

/// A point on the label.
const ON: Point = Point::new(4.0, 4.0);

/// A left press at `point`.
fn press(harness: &mut Harness<Shown>, point: Point) {
    step(harness, pointer(PointerEvent::Pressed(PointerButton::Left), point));
}

/// A left release at `point`.
fn release(harness: &mut Harness<Shown>, point: Point) {
    step(harness, pointer(PointerEvent::Released(PointerButton::Left), point));
}

/// The pointer moved to `point`.
fn move_to(harness: &mut Harness<Shown>, point: Point) {
    step(harness, pointer(PointerEvent::Moved, point));
}

/// A cancel by Escape.
const ESCAPED: DragPhase = DragPhase::Cancel { escape: true };

/// A cancel by anything else.
const ENDED: DragPhase = DragPhase::Cancel { escape: false };

/// The phases the app heard, in order.
fn phases(harness: &Harness<Shown>) -> Vec<DragPhase> {
    harness.app().dragged.iter().map(|(_, phase, _)| *phase).collect()
}

/// A press, then a move past the slop: the drag has started.
fn start(harness: &mut Harness<Shown>) {
    press(harness, ON);
    move_to(harness, Point::new(30.0, 4.0));
    assert_eq!(phases(harness), [Start]);
}

/// A press and a release with a move short of the slop is a click, and no
/// drag. The click ends the press: a move after it, with no button down,
/// starts nothing.
#[test]
fn a_press_with_no_drag_is_a_click() {
    let mut harness = showing(one);
    press(&mut harness, ON);
    move_to(&mut harness, Point::new(6.0, 5.0));
    release(&mut harness, Point::new(6.0, 5.0));
    assert_eq!(harness.app().clicks, [label()]);
    move_to(&mut harness, Point::new(300.0, 150.0));
    assert!(harness.app().dragged.is_empty());
}

/// A drag reports Start past the slop, a Move for each move after it,
/// wherever the pointer goes, and End at the release, with the pointer in
/// window coordinates, and no click.
#[test]
fn a_drag_reports_its_phases_and_no_click() {
    let mut harness = showing(one);
    start(&mut harness);
    move_to(&mut harness, Point::new(300.0, 150.0));
    release(&mut harness, Point::new(300.0, 150.0));
    let heard = &harness.app().dragged;
    assert_eq!(
        heard,
        &[
            (label(), Start, Some(Point::new(30.0, 4.0))),
            (label(), Move, Some(Point::new(300.0, 150.0))),
            (label(), End, Some(Point::new(300.0, 150.0))),
        ]
    );
    assert!(harness.app().clicks.is_empty(), "a drag is no click");
    // The drag is over: a move reports nothing more.
    move_to(&mut harness, Point::new(310.0, 150.0));
    assert_eq!(phases(&harness).len(), 3);
}

/// Escape cancels the drag, at the last point, and is taken; the release
/// after it reports nothing.
#[test]
fn escape_cancels_the_drag() {
    let mut harness = showing(one);
    start(&mut harness);
    step(&mut harness, key(Key::Escape));
    assert_eq!(phases(&harness), [Start, ESCAPED]);
    assert_eq!(harness.app().dragged[1].2, Some(Point::new(30.0, 4.0)));
    assert!(harness.app().unclaimed.borrow().is_empty(), "the key is taken");
    release(&mut harness, Point::new(30.0, 4.0));
    assert_eq!(phases(&harness), [Start, ESCAPED]);
    assert!(harness.app().clicks.is_empty());
}

/// Before the drag starts, Escape is not the drag's: it goes on.
#[test]
fn escape_before_the_drag_goes_on() {
    let mut harness = showing(one);
    press(&mut harness, ON);
    step(&mut harness, key(Key::Escape));
    assert!(harness.app().dragged.is_empty());
    assert_eq!(*harness.app().unclaimed.borrow(), [Key::Escape]);
}

/// The window losing the keys cancels the drag.
#[test]
fn a_lost_window_focus_cancels_the_drag() {
    let mut harness = showing(one);
    start(&mut harness);
    step(&mut harness, DriverEvent::Window(WindowEvent::Focused(false)));
    assert_eq!(phases(&harness), [Start, ENDED]);
}

/// A lost pointer cancels the drag.
#[test]
fn a_lost_pointer_cancels_the_drag() {
    let mut harness = showing(one);
    start(&mut harness);
    step(&mut harness, pointer(PointerEvent::Lost, Point::new(30.0, 4.0)));
    assert_eq!(phases(&harness), [Start, ENDED]);
}

/// The pointer events with no position, as a driver sends them once the
/// pointer has left the window.
fn outside(event: PointerEvent) -> DriverEvent {
    DriverEvent::Input {
        event: Event::Pointer(event),
        pointer: None,
    }
}

/// The pointer leaving the window moves the drag to no point, and a
/// release out there, which has no position, ends it with none. The press
/// is over: a later press elsewhere and a move start no drag of it.
#[test]
fn a_release_outside_the_window_ends_the_drag() {
    let mut harness = showing(one);
    start(&mut harness);
    step(&mut harness, outside(PointerEvent::LeftWindow));
    step(&mut harness, outside(PointerEvent::Released(PointerButton::Left)));
    let heard: Vec<_> = harness
        .app()
        .dragged
        .iter()
        .map(|(_, phase, at)| (*phase, *at))
        .collect();
    assert_eq!(heard, [(Start, Some(Point::new(30.0, 4.0))), (Move, None), (End, None)]);
    assert!(harness.app().clicks.is_empty(), "no click");
    press(&mut harness, Point::new(300.0, 150.0));
    move_to(&mut harness, Point::new(340.0, 150.0));
    release(&mut harness, Point::new(340.0, 150.0));
    assert_eq!(phases(&harness).len(), 3, "no drag after it");
}

/// A press on the source let go outside the window before the drag
/// starts reports nothing, and a later move far away starts no drag.
#[test]
fn a_press_let_go_outside_the_window_is_forgotten() {
    let mut harness = showing(one);
    press(&mut harness, ON);
    step(&mut harness, outside(PointerEvent::LeftWindow));
    step(&mut harness, outside(PointerEvent::Released(PointerButton::Left)));
    move_to(&mut harness, Point::new(300.0, 150.0));
    assert!(harness.app().dragged.is_empty());
}

/// A second left press with no release between, as when a release was
/// lost, forgets the first, on a stop or on empty space: a move from it
/// starts no drag of the label.
#[test]
fn a_new_press_forgets_one_that_never_dragged() {
    let mut harness = showing(one);
    harness.lay_out(&mut Mono::default());
    let after = harness.runtime().bounds(&id("after")).expect("the stop after").center();
    for elsewhere in [after, Point::new(300.0, 150.0)] {
        press(&mut harness, ON);
        press(&mut harness, elsewhere);
        move_to(&mut harness, Point::new(elsewhere.x + 40.0, elsewhere.y));
        release(&mut harness, Point::new(elsewhere.x + 40.0, elsewhere.y));
        assert!(harness.app().dragged.is_empty(), "a press at {elsewhere:?}");
    }
}

/// An overlay that opens mid-drag cancels it.
#[test]
fn an_overlay_cancels_the_drag() {
    let mut harness = showing(one);
    start(&mut harness);
    harness.send(Message::Raise(Layer::Overlays));
    assert_eq!(phases(&harness), [Start, ENDED]);
}

/// A source that leaves the layout mid-drag cancels it.
#[test]
fn a_source_that_leaves_cancels_the_drag() {
    let mut harness = showing(one);
    start(&mut harness);
    harness.send(Message::Show(1));
    // The next layout finds it gone; its cancel runs on the next turn.
    harness.lay_out(&mut Mono::default());
    step(&mut harness, pointer(PointerEvent::Moved, Point::new(40.0, 4.0)));
    assert_eq!(phases(&harness), [Start, ENDED]);
}

/// The same when the window lays out through its panels, as a driver
/// that draws does, not through the runtime.
#[test]
fn a_source_that_leaves_cancels_the_drag_in_a_drawn_layout() {
    let mut harness = showing(one);
    start(&mut harness);
    harness.send(Message::Show(1));
    {
        let (_, mut panels) = harness.parts();
        panels.lay_out(&mut Mono::default());
    }
    step(&mut harness, pointer(PointerEvent::Moved, Point::new(40.0, 4.0)));
    assert_eq!(phases(&harness), [Start, ENDED]);
}

/// The app's pointer shape shows over the source, and anywhere while it
/// drags; elsewhere the runtime asks for none.
#[test]
fn the_cursor_is_the_apps() {
    let mut harness = showing(one);
    move_to(&mut harness, ON);
    assert_eq!(harness.runtime().cursor(), Some(Cursor::Grab));
    move_to(&mut harness, Point::new(300.0, 150.0));
    assert_eq!(harness.runtime().cursor(), None);
    move_to(&mut harness, ON);
    start(&mut harness);
    move_to(&mut harness, Point::new(300.0, 150.0));
    assert_eq!(harness.runtime().cursor(), Some(Cursor::Grabbing));
}

/// A layout of the test window for a version.
type Rows = fn(u32, Option<&UiId>) -> Vec<(UiId, Layer, Element)>;

/// The label, a drag source when `drags`, in a scroll container that is a
/// focus stop, as a row's label is in the inspector, with a stop after it.
fn boxed(drags: bool) -> Vec<(UiId, Layer, Element)> {
    let label = Element::text("Drag me", STYLE).key("label");
    let label = if drags { label.drag_source() } else { label };
    let filler = (0..8u32).map(|n| Element::text("Row", STYLE).key(n));
    let rows = std::iter::once(label).chain(filler).collect();
    list_panel(Element::column([container("box", 40.0, rows), stop("after")]))
}

/// [`boxed`] with the drag source.
fn dragging_in_a_box(_: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    boxed(true)
}

/// [`boxed`] with a plain label, to compare with.
fn plain(_: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    boxed(false)
}

/// The focus after a press, and after its release.
type Focus = (Option<UiId>, Option<UiId>);

/// The focus a press on the label of `rows` and its release leave, after
/// the press and after the release, with the focus on the stop after the
/// box before them.
fn focus_after_a_click(rows: Rows) -> Focus {
    let mut harness = showing(rows);
    step(&mut harness, key(Key::Tab));
    step(&mut harness, key(Key::Tab));
    assert_eq!(harness.runtime().focused(), Some(&id("after")));
    press(&mut harness, ON);
    let pressed = harness.runtime().focused().cloned();
    release(&mut harness, ON);
    (pressed, harness.runtime().focused().cloned())
}

/// A press on a source leaves the focus where it was, since it cannot know
/// yet whether it becomes a drag. A release with no drag is a click's, and
/// the focus moves as a click on a plain element moves it; a drag moves
/// none.
#[test]
fn a_click_on_the_source_moves_the_focus_as_a_plain_click() {
    let (_, plain) = focus_after_a_click(plain);
    assert_eq!(plain, Some(id("box")), "a plain click moves the focus to the box");
    let (pressed, clicked) = focus_after_a_click(dragging_in_a_box);
    assert_eq!(pressed, Some(id("after")), "the press moves none");
    assert_eq!(clicked, plain, "after a click");
    let mut harness = showing(one);
    step(&mut harness, key(Key::Tab));
    start(&mut harness);
    release(&mut harness, Point::new(300.0, 150.0));
    assert_eq!(harness.runtime().focused(), Some(&id("after")), "after a drag");
}

/// [`dragging_in_a_box`] in version 0; in version 1 a stop above the box
/// pushes it down, so the stop lies where the label was.
fn pushed(version: u32, focus: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    if version == 0 {
        return dragging_in_a_box(version, focus);
    }
    let label = Element::text("Drag me", STYLE).key("label").drag_source();
    let filler = (0..8u32).map(|n| Element::text("Row", STYLE).key(n));
    let rows = std::iter::once(label).chain(filler).collect();
    list_panel(Element::column([
        stop("above"),
        container("box", 40.0, rows),
        stop("after"),
    ]))
}

/// A click's focus is found when the press goes down: a layout that moves
/// under a still pointer before the release, as a scroll by the wheel
/// does, does not send the focus to what lies there now.
#[test]
fn a_click_moves_the_focus_to_what_the_press_found() {
    let (_, plain) = focus_after_a_click(plain);
    let mut harness = showing(pushed);
    harness.send(Message::Focus(id("after")));
    harness.lay_out(&mut Mono::default());
    press(&mut harness, ON);
    harness.send(Message::Show(1));
    harness.lay_out(&mut Mono::default());
    release(&mut harness, ON);
    assert!(harness.app().dragged.is_empty(), "no drag");
    assert_eq!(harness.runtime().focused().cloned(), plain, "not the stop above");
}

/// [`dragging_in_a_box`] in version 0; in version 1 the box is gone and
/// a label of the same key stands alone, outside it, so the source the
/// press found and the stop its click found have both left. A stop
/// before it takes a focus that falls back from the box (section 6,
/// rule 4), so a focus sent to the box shows.
fn unboxed(version: u32, focus: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    if version == 0 {
        return dragging_in_a_box(version, focus);
    }
    let label = Element::text("Drag me", STYLE).key("label").drag_source();
    list_panel(Element::column([stop("before"), label, stop("after")]))
}

/// A click whose stop has left the layout by its release moves no focus:
/// the stop holds the source, so the layout that removes it ends the
/// press, and the focus stays where it was.
#[test]
fn a_click_whose_stop_left_moves_no_focus() {
    let mut harness = showing(unboxed);
    harness.send(Message::Focus(id("after")));
    harness.lay_out(&mut Mono::default());
    press(&mut harness, ON);
    harness.send(Message::Show(1));
    harness.lay_out(&mut Mono::default());
    release(&mut harness, ON);
    assert!(harness.app().dragged.is_empty(), "no drag");
    assert_eq!(harness.runtime().focused(), Some(&id("after")));
}

/// An overlay beside the label, in the Overlays layer, while the input
/// layer stays the lowest, so the overlay takes input too.
fn overlay() -> (UiId, Layer, Element) {
    let over = Element::row([Element::space(Length::Fixed(6.0), Length::Fixed(1.0)), stop("over")]);
    (UiId::panel("over"), Layer::Overlays, over)
}

/// [`boxed`] with the drag source, and [`overlay`] beside the label.
fn boxed_with_an_overlay(_: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    let mut rows = boxed(true);
    rows.push(overlay());
    rows
}

/// A click whose release lands on an overlay, which takes it before the
/// panels hear it, still moves the focus as a plain click does, and ends
/// the press: a move after it, with no button down, starts no drag.
#[test]
fn a_click_let_go_on_an_overlay_ends_the_press() {
    let (_, plain) = focus_after_a_click(plain);
    let mut harness = showing(boxed_with_an_overlay);
    harness.send(Message::Focus(id("after")));
    harness.lay_out(&mut Mono::default());
    assert_eq!(harness.runtime().focused(), Some(&id("after")));
    press(&mut harness, ON);
    release(&mut harness, Point::new(7.0, 4.0));
    assert_eq!(harness.runtime().focused().cloned(), plain, "the click moved the focus");
    move_to(&mut harness, Point::new(300.0, 150.0));
    assert!(harness.app().dragged.is_empty());
    // The press itself was the source's: a press and a move there drags.
    start(&mut harness);
}

/// A slider marked as a drag source, at the top left of the window.
fn sliding(_: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    let look = crate::SliderLook {
        thumb: 14.0,
        target: 24.0,
        track: 4.0,
        ghost: 10.0,
        ghost_border: 1.5,
    };
    let slider = Element::slider(crate::Slider::new(0.5, look))
        .key("label")
        .width(Length::Fixed(200.0))
        .focusable()
        .access(
            Access::new(Role::Slider, "Level")
                .value(Value::Number {
                    value: 0.5,
                    min: 0.0,
                    max: 1.0,
                    step: None,
                })
                .action(Action::Increment),
        )
        .drag_source();
    list_panel(Element::column([slider, stop("after")]))
}

/// A slider takes the press itself, so marking it a drag source does
/// nothing: the press focuses it and drags its thumb, as on any slider,
/// and no drag of a source starts.
#[test]
fn a_slider_is_no_drag_source() {
    let mut harness = showing(sliding);
    step(&mut harness, key(Key::Tab));
    step(&mut harness, key(Key::Tab));
    assert_eq!(harness.runtime().focused(), Some(&id("after")));
    press(&mut harness, Point::new(100.0, 8.0));
    assert_eq!(harness.runtime().focused(), Some(&label()), "the press focuses it");
    move_to(&mut harness, Point::new(150.0, 8.0));
    release(&mut harness, Point::new(150.0, 8.0));
    assert!(!harness.app().slid.is_empty(), "the thumb moved");
    assert!(harness.app().dragged.is_empty(), "no drag of a source");
}

/// A select marked as a drag source, at the top left of the window.
fn choosing(_: u32, _: Option<&UiId>) -> Vec<(UiId, Layer, Element)> {
    let options = vec!["One".to_string(), "Two".to_string()];
    let select = crate::select::Select::new("Choice", options, Some(0), crate::select::tests::SELECT);
    let select = Element::select(select).key("label").drag_source();
    list_panel(Element::column([select, stop("after")]))
}

/// A select takes the press itself, so marking it a drag source does
/// nothing: the press opens its list, as on any select, and a move after
/// it starts no drag of a source.
#[test]
fn a_select_is_no_drag_source() {
    let mut harness = showing(choosing);
    press(&mut harness, ON);
    assert!(
        harness.runtime().select_highlight().is_some(),
        "the press opened the list"
    );
    move_to(&mut harness, Point::new(60.0, 4.0));
    assert!(harness.app().dragged.is_empty(), "no drag of a source");
}

/// A slider or a select marked as a drag source shows no drag pointer
/// when hovered, since its press is its own and starts no drag.
#[test]
fn a_part_that_takes_its_press_shows_no_drag_pointer() {
    for (rows, at) in [(sliding as Rows, Point::new(100.0, 8.0)), (choosing, ON)] {
        let mut harness = showing(rows);
        move_to(&mut harness, at);
        assert_eq!(harness.runtime().cursor(), None);
    }
}

/// The slop is in logical pixels: at a scale of 2, a move of 3 logical
/// pixels is still a click's, and one of 5 starts the drag.
#[test]
fn the_slop_is_in_logical_pixels() {
    let mut harness = showing(one);
    step(&mut harness, DriverEvent::Window(WindowEvent::ScaleChanged(2.0)));
    press(&mut harness, ON);
    move_to(&mut harness, Point::new(7.0, 4.0));
    assert!(harness.app().dragged.is_empty(), "3 logical pixels");
    move_to(&mut harness, Point::new(9.0, 4.0));
    assert_eq!(phases(&harness), [Start], "5 logical pixels");
}

/// A press with a modifier held, or with the right button, is no drag.
#[test]
fn a_modifier_or_another_button_is_no_drag() {
    let mut harness = showing(one);
    step(&mut harness, modifiers(Modifiers::SHIFT));
    press(&mut harness, ON);
    move_to(&mut harness, Point::new(60.0, 4.0));
    release(&mut harness, Point::new(60.0, 4.0));
    step(&mut harness, modifiers(Modifiers::NONE));
    step(&mut harness, pointer(PointerEvent::Pressed(PointerButton::Right), ON));
    move_to(&mut harness, Point::new(60.0, 4.0));
    step(
        &mut harness,
        pointer(PointerEvent::Released(PointerButton::Right), Point::new(60.0, 4.0)),
    );
    assert!(harness.app().dragged.is_empty());
}

/// The modifiers held changed to `held`.
fn modifiers(held: Modifiers) -> DriverEvent {
    DriverEvent::Input {
        event: Event::Key(KeyEvent::ModifiersChanged(held)),
        pointer: None,
    }
}
