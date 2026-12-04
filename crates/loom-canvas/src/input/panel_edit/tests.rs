//! Tests for a panel that is edited: what the pointer takes, what reaches
//! no control, where the grips are, and how many marks are drawn.

use super::*;
use crate::input::panel_host::tests::Pane;
use loom_ui_core::{Code, ScrollDelta};

/// A view that shows the whole panel and the room round it.
const VIEW: Rect = Rect {
    x: 40.0,
    y: 20.0,
    width: 700.0,
    height: 400.0,
};

/// The ID of the item called `name`.
fn id(name: &str) -> UiId {
    UiId::panel("items").with(name)
}

/// An item `bounds` of the grid, in units from the panel's corner.
fn item(pane: &Pane, name: &str, kind: EditKind, bounds: (f32, f32, f32, f32)) -> EditItem {
    let grid = pane.scene.panel_grid().expect("a panel");
    let (x, y, w, h) = bounds;
    EditItem {
        id: id(name),
        kind,
        bounds: Rect::new(
            Point::new(grid.x + x * GRID, grid.y + y * GRID),
            Size::new(w * GRID, h * GRID),
        ),
        texts: Vec::new(),
        selected: false,
        menu: false,
        focused: false,
        grows: false,
    }
}

/// A pane that edits a knob, a label on it, a widget one unit large, and a
/// frame.
fn pane() -> Pane {
    let mut pane = Pane::new(VIEW, 1.0);
    let items = vec![
        item(&pane, "knob", EditKind::Widget, (0.0, 0.0, 4.0, 4.0)),
        item(&pane, "label", EditKind::Label, (1.0, 1.0, 2.0, 1.0)),
        item(&pane, "small", EditKind::Widget, (8.0, 2.0, 1.0, 1.0)),
        item(&pane, "frame", EditKind::Frame, (12.0, 0.0, 10.0, 8.0)),
    ];
    pane.edit = Some(PanelEdit {
        editing: true,
        items,
        ..PanelEdit::default()
    });
    pane.send(&Event::Redraw, None);
    pane
}

/// Where the point (`x`, `y`) of the grid, in units, is in the window.
fn at(pane: &Pane, x: f32, y: f32) -> Point {
    let grid = pane.scene.panel_grid().expect("a panel");
    let screen = (pane.state.camera).to_screen(Point::new(grid.x + x * GRID, grid.y + y * GRID));
    Point::new(pane.view.x + screen.x, pane.view.y + screen.y)
}

/// The edit events of `reaction`. Any other event but the press itself
/// fails the test: nothing may reach a control.
fn edits(reaction: Reaction) -> Vec<EditEvent> {
    let mut found = Vec::new();
    for event in reaction.events {
        match event {
            CanvasEvent::Edit(event) => found.push(event),
            CanvasEvent::PointerDown | CanvasEvent::Camera(_) => {}
            other => panic!("{other:?} reached the host from a panel that is edited"),
        }
    }
    found
}

/// The edit events of a press, a move by way of each point, and a release.
fn drag(pane: &mut Pane, points: &[Point]) -> Vec<EditEvent> {
    let press = Event::Pointer(PointerEvent::Pressed(PointerButton::Left));
    let mut found = edits(pane.send(&press, Some(points[0])));
    for point in &points[1..] {
        found.extend(edits(pane.send(&Event::Pointer(PointerEvent::Moved), Some(*point))));
    }
    let release = Event::Pointer(PointerEvent::Released(PointerButton::Left));
    found.extend(edits(pane.send(&release, points.last().copied())));
    found
}

/// The edit events of a click.
fn click(pane: &mut Pane, at: Point) -> Vec<EditEvent> {
    pane.now += Duration::from_secs(1);
    drag(pane, &[at])
}

/// A click on `name`, with no Shift.
fn clicked(name: &str) -> Vec<EditEvent> {
    vec![EditEvent::Click {
        item: Some(id(name)),
        add: false,
    }]
}

/// A click on nothing.
fn nothing() -> Vec<EditEvent> {
    vec![EditEvent::Click { item: None, add: false }]
}

/// A key press.
fn key(key: Key) -> Event {
    Event::Key(KeyEvent::Pressed {
        key,
        code: Code::Other,
        modifiers: Modifiers::NONE,
        repeat: false,
        text: None,
    })
}

#[test]
/// What is drawn on top gets the click, a frame only by its border and its
/// title, and a small item by a target of 24 pixels.
fn a_click_takes_what_is_on_top() {
    let mut pane = pane();
    let spot = |x, y| at(&pane, x, y);
    let cases = [
        (spot(0.5, 3.0), clicked("knob")),
        (spot(1.5, 1.5), clicked("label")),
        // Half a unit (8 px) beside the small widget, in its 24 pixels.
        (spot(7.8, 2.5), clicked("small")),
        (spot(16.0, 0.9), clicked("frame")),
        (spot(12.5, 5.0), clicked("frame")),
        (spot(11.4, 5.0), clicked("frame")),
        (spot(17.0, 4.0), nothing()),
        (spot(6.0, 7.0), nothing()),
    ];
    for (at, wanted) in cases {
        assert_eq!(click(&mut pane, at), wanted, "at {at:?}");
    }
}

#[test]
/// Of two frames the nearer border wins, then the first in reading order.
fn the_nearer_border_wins() {
    let mut pane = pane();
    let frames = vec![
        item(&pane, "first", EditKind::Frame, (0.0, 0.0, 6.0, 6.0)),
        item(&pane, "second", EditKind::Frame, (7.0, 0.0, 6.0, 6.0)),
    ];
    pane.edit.as_mut().expect("edited").items = frames;
    for (x, name) in [(6.4, "first"), (6.6, "second"), (6.5, "first")] {
        let spot = at(&pane, x, 4.0);
        assert_eq!(click(&mut pane, spot), clicked(name), "at {x}");
    }
}

#[test]
/// Shift-click says that it adds.
fn shift_click_adds() {
    let mut pane = pane();
    let spot = at(&pane, 0.5, 3.0);
    let held = Modifiers {
        shift: true,
        ..Modifiers::NONE
    };
    pane.send(&Event::Key(KeyEvent::ModifiersChanged(held)), None);
    let found = click(&mut pane, spot);
    let wanted = EditEvent::Click {
        item: Some(id("knob")),
        add: true,
    };
    assert_eq!(found, [wanted]);
}

#[test]
/// A drag is told in whole units from its start, once for each, and a press
/// that hardly moves is a click.
fn a_drag_is_told_in_whole_units() {
    let mut pane = pane();
    let from = at(&pane, 0.5, 3.0);
    let by = |x: f32, y: f32| Point::new(from.x + x * GRID, from.y + y * GRID);
    let found = drag(
        &mut pane,
        &[from, by(0.4, 0.0), by(1.0, 0.0), by(1.2, 0.1), by(3.0, 2.0)],
    );
    assert_eq!(
        found,
        [
            EditEvent::DragStart(EditGrab::Item(id("knob"))),
            EditEvent::DragTo(1, 0),
            EditEvent::DragTo(3, 2),
            EditEvent::DragEnd,
        ]
    );
    pane.now += Duration::from_secs(1);
    let near = Point::new(from.x + 2.0, from.y);
    assert_eq!(drag(&mut pane, &[from, near]), clicked("knob"));
}

#[test]
/// Escape takes a drag back, and the rest of it says nothing.
fn escape_takes_a_drag_back() {
    let mut pane = pane();
    let from = at(&pane, 0.5, 3.0);
    let press = Event::Pointer(PointerEvent::Pressed(PointerButton::Left));
    pane.send(&press, Some(from));
    let to = Point::new(from.x + 3.0 * GRID, from.y);
    pane.send(&Event::Pointer(PointerEvent::Moved), Some(to));
    let out = pane.send(&key(Key::Escape), Some(to));
    assert!(out.taken, "Escape is the drag's");
    assert_eq!(edits(out), [EditEvent::DragCancel]);
    let release = Event::Pointer(PointerEvent::Released(PointerButton::Left));
    assert_eq!(edits(pane.send(&release, Some(to))), []);
    assert!(
        !pane.send(&key(Key::Escape), Some(to)).taken,
        "no drag, so it is the host's"
    );
}

#[test]
/// A drag ends where it is when the pointer is lost, the window loses the
/// keys, or Edit is turned off.
fn a_drag_ends_where_it_is() {
    let ends: [fn(&mut Pane) -> Reaction; 3] = [
        |pane| pane.send(&Event::Pointer(PointerEvent::Lost), None),
        |pane| pane.send(&Event::WindowUnfocused, None),
        |pane| {
            pane.edit = None;
            pane.send(&Event::Redraw, None)
        },
    ];
    for end in ends {
        let mut pane = pane();
        let from = at(&pane, 0.5, 3.0);
        pane.send(&Event::Pointer(PointerEvent::Pressed(PointerButton::Left)), Some(from));
        let to = Point::new(from.x + 3.0 * GRID, from.y);
        pane.send(&Event::Pointer(PointerEvent::Moved), Some(to));
        let found = end(&mut pane).events;
        assert!(found.contains(&CanvasEvent::Edit(EditEvent::DragEnd)), "{found:?}");
    }
}

#[test]
/// A rectangle takes what is wholly inside it, and a press inside a frame
/// begins one.
fn a_rectangle_takes_what_is_wholly_inside() {
    let mut pane = pane();
    let (from, to) = (at(&pane, 9.5, 7.0), at(&pane, 0.5, 0.5));
    let found = drag(&mut pane, &[from, to]);
    assert_eq!(found, [EditEvent::Around(vec![id("label"), id("small")])]);
    let (from, to) = (at(&pane, 17.0, 4.0), at(&pane, 19.0, 6.0));
    assert_eq!(drag(&mut pane, &[from, to]), [EditEvent::Around(Vec::new())]);
}

#[test]
/// A right press asks for the menu of what is there.
fn a_right_press_asks_for_a_menu() {
    let mut pane = pane();
    let spot = at(&pane, 0.5, 3.0);
    let press = Event::Pointer(PointerEvent::Pressed(PointerButton::Right));
    let wanted = EditEvent::Menu {
        item: Some(id("knob")),
        at: spot,
    };
    assert_eq!(edits(pane.send(&press, Some(spot))), [wanted]);
}

#[test]
/// A double-click on a widget says that it would change the value, and on
/// nothing else.
fn a_double_click_would_change_a_value() {
    let mut pane = pane();
    let spot = at(&pane, 0.5, 3.0);
    drag(&mut pane, &[spot]);
    let found = drag(&mut pane, &[spot]);
    assert!(found.contains(&EditEvent::WouldChange), "{found:?}");
    let border = at(&pane, 12.0, 5.0);
    drag(&mut pane, &[border]);
    assert_eq!(drag(&mut pane, &[border]), clicked("frame"));
}

#[test]
/// No key and no turn of the wheel reaches a control, for every widget of
/// the panel.
fn no_input_reaches_a_control() {
    let mut pane = pane();
    for widget in 0..pane.scene.modules()[0].panel.widgets.len() {
        let spot = pane.at(widget);
        drag(&mut pane, &[spot, Point::new(spot.x, spot.y - 30.0)]);
        let wheel = PointerEvent::Scrolled(ScrollDelta::Lines { x: 0.0, y: 1.0 });
        edits(pane.send(&Event::Pointer(wheel), Some(spot)));
        for pressed in [Key::Space, Key::Enter, Key::Up, Key::Tab, Key::Character('5')] {
            edits(pane.send(&key(pressed), Some(spot)));
        }
    }
    assert_eq!(pane.state.focused_control(), None);
}

#[test]
/// The grip of a selected item that grows is inside its corner when a part
/// 24 pixels wide stays clear, and outside it when none does. Only an item
/// selected alone has one.
fn a_grip_leaves_room_to_drag_the_item() {
    let mut pane = pane();
    let mut large = item(&pane, "large", EditKind::Widget, (0.0, 0.0, 10.0, 2.0));
    (large.selected, large.grows) = (true, true);
    let mut small = item(&pane, "small", EditKind::Widget, (0.0, 4.0, 2.0, 2.0));
    (small.selected, small.grows) = (true, true);
    pane.edit.as_mut().expect("edited").items = vec![large.clone()];
    let grip = vec![
        EditEvent::DragStart(EditGrab::Grip(id("large"))),
        EditEvent::DragTo(2, 0),
        EditEvent::DragEnd,
    ];
    let (from, to) = (at(&pane, 9.5, 1.5), at(&pane, 11.5, 1.5));
    assert_eq!(drag(&mut pane, &[from, to]), grip);
    pane.edit.as_mut().expect("edited").items = vec![small.clone()];
    let inside = at(&pane, 1.9, 5.9);
    assert_eq!(click(&mut pane, inside), clicked("small"));
    let (from, to) = (at(&pane, 2.5, 5.5), at(&pane, 4.5, 5.5));
    assert_eq!(
        drag(&mut pane, &[from, to])[0],
        EditEvent::DragStart(EditGrab::Grip(id("small")))
    );
    pane.edit.as_mut().expect("edited").items = vec![large, small];
    let (from, to) = (at(&pane, 9.5, 1.5), at(&pane, 11.5, 1.5));
    assert_eq!(
        drag(&mut pane, &[from, to])[0],
        EditEvent::DragStart(EditGrab::Item(id("large")))
    );
}

#[test]
/// The panel's grip is outside its corner, shows whole when the view is
/// scrolled to its end, and a click on it asks for its menu.
fn the_panels_grip_is_outside_its_corner() {
    for zoom in [1.0, 2.0] {
        let mut pane = pane();
        pane.zoom = zoom;
        pane.send(&Event::Redraw, None);
        let room = {
            let model = CanvasModel::new(&pane.scene, &pane.selection)
                .panel_zoom(zoom)
                .panel_edit(pane.edit.as_ref());
            let grip = model.panel_grip(zoom).expect("a grip");
            assert_eq!((grip.width * zoom, grip.height * zoom), (TARGET, TARGET));
            let room = model.panel_room(zoom).expect("a panel");
            assert!(room.contains(grip.center()) && room.x + room.width > grip.x + grip.width);
            grip
        };
        let end = PointerEvent::Scrolled(ScrollDelta::Pixels { x: -900.0, y: -900.0 });
        pane.send(&Event::Pointer(end), Some(Point::new(60.0, 40.0)));
        let screen = pane.state.camera.to_screen(room.center());
        let spot = Point::new(VIEW.x + screen.x, VIEW.y + screen.y);
        assert!(VIEW.contains(spot), "the grip is in view at {zoom}");
        assert_eq!(click(&mut pane, spot), [EditEvent::PanelGrip(spot)]);
    }
}

#[test]
/// Outside Edit the marks show and the pointer works as in Play: the meter
/// that a highlighted menu item names.
fn marks_alone_take_no_input() {
    let mut pane = pane();
    let edit = pane.edit.as_mut().expect("edited");
    edit.editing = false;
    edit.items[0].selected = true;
    pane.send(&Event::Redraw, None);
    let spot = pane.at(0);
    let out = pane.send(&Event::Pointer(PointerEvent::Pressed(PointerButton::Left)), Some(spot));
    assert!(out.events.contains(&CanvasEvent::GestureStart), "{:?}", out.events);
    assert!(!out.events.iter().any(|event| matches!(event, CanvasEvent::Edit(_))));
}

#[test]
/// A panel of 256 frames and 256 labels keeps to its limit, also with the
/// labels so close that each cuts the dashes of the next: 48 pieces for each
/// label and the few marks of the frame that is selected and focused. What
/// is off the screen draws nothing.
fn the_marks_stay_under_their_limit() {
    let mut pane = pane();
    let mut items: Vec<EditItem> = (0..256)
        .map(|n| item(&pane, &format!("frame {n}"), EditKind::Frame, (0.0, 0.0, 40.0, 40.0)))
        .collect();
    items[0].selected = true;
    items[0].focused = true;
    items.extend((0..=255u8).map(|n| {
        let at = (f32::from(n % 16) * 3.5, f32::from(n / 16) * 1.5, 4.0, 1.0);
        let mut label = item(&pane, &format!("label {n}"), EditKind::Label, at);
        label.texts = vec![label.bounds.expand(-3.0)];
        label
    }));
    let edit = pane.edit.as_mut().expect("edited");
    edit.texts = items.iter().flat_map(|item| item.texts.clone()).collect();
    edit.items = items;
    let model = CanvasModel::new(&pane.scene, &pane.selection).panel_edit(pane.edit.as_ref());
    let drawn = |visible: Rect| {
        let mut overlay = Overlay::default();
        model.panel_edit_marks(&pane.state, visible, &mut overlay);
        overlay.shapes.len()
    };
    let all = drawn(Rect::new(Point::ORIGIN, Size::new(9000.0, 9000.0)));
    assert!(all <= 256 * 48 + 16 && all > 256 * 8, "{all} shapes");
    let away = drawn(Rect::new(Point::new(5000.0, 5000.0), Size::new(10.0, 10.0)));
    assert!(away < 8, "{away} shapes off the screen");
}

/// The shapes of the marks on `items`, on a panel with their texts, at
/// `zoom`. The panel's grip, which is drawn each time, is left out.
fn marks(pane: &mut Pane, items: &[EditItem], zoom: f32) -> Vec<Rect> {
    pane.zoom = zoom;
    let edit = pane.edit.as_mut().expect("edited");
    edit.items = items.to_vec();
    edit.texts = items.iter().flat_map(|item| item.texts.clone()).collect();
    pane.send(&Event::Redraw, None);
    let model = CanvasModel::new(&pane.scene, &pane.selection)
        .panel_zoom(zoom)
        .panel_edit(pane.edit.as_ref());
    let mut overlay = Overlay::default();
    let all = Rect::new(Point::ORIGIN, Size::new(9000.0, 9000.0));
    model.panel_edit_marks(&pane.state, all, &mut overlay);
    let shapes = overlay.shapes.iter().map(|shape| {
        let [x, y, width, height] = shape.rect();
        Rect::new(Point::new(x, y), Size::new(width, height))
    });
    let grip = model.panel_grip(zoom).expect("a grip");
    shapes
        .filter(|shape| !grip.expand(1.0).contains(shape.center()))
        .collect()
}

/// A knob whose caption is longer than it, with `name` beside it at `x`.
fn captioned(pane: &Pane, name: &str, x: f32) -> EditItem {
    let mut knob = item(pane, name, EditKind::Widget, (x, 2.0, 3.0, 3.0));
    let b = knob.bounds;
    knob.texts = vec![Rect::new(
        Point::new(b.center_x() - 40.0, b.y + b.height - 14.0),
        Size::new(80.0, 13.0),
    )];
    knob
}

#[test]
/// A widget's outline goes round its caption too, 2 px or more clear of it,
/// and so does its edge, with the squares outside the edge. The edge is
/// whole at every zoom, wherever the knob is.
fn a_mark_goes_round_the_caption() {
    let zooms = [1.0, 1.1, 1.25, 1.5, 1.7, 2.0];
    let places = [4.0, 5.0, 7.0, 11.0, 13.0];
    for (zoom, place) in zooms.iter().flat_map(|zoom| places.map(|place| (*zoom, place))) {
        let mut pane = pane();
        let mut knob = captioned(&pane, "knob", place);
        let text = knob.texts[0];
        let shapes = marks(&mut pane, &[knob.clone()], zoom);
        let around = shapes.iter().copied().reduce(Rect::union).expect("an outline");
        assert!(
            (text.x - around.x - 4.0 / zoom).abs() < 0.01,
            "{around:?} round {text:?}"
        );
        assert!((around.width - text.width - 8.0 / zoom).abs() < 0.01);
        knob.selected = true;
        let shapes = marks(&mut pane, &[knob.clone()], zoom);
        assert_eq!(shapes.len(), 5, "an edge and four squares at {zoom}, {place}");
        assert!((shapes[0].x - around.x).abs() < 0.01 && (shapes[0].y - around.y).abs() < 0.01);
        let edge = shapes[0].expand(-0.01);
        assert!(shapes[1..].iter().all(|square| !square.intersects(edge)), "{shapes:?}");
    }
}

#[test]
/// The grip of an item with text in its corner, as a meter with its reading
/// has, is outside it at every zoom, so its strokes cross no text.
fn a_grip_crosses_no_text_of_its_item() {
    let grip_of = |pane: &mut Pane, item: &EditItem, zoom: f32| {
        marks(pane, std::slice::from_ref(item), zoom);
        let model = CanvasModel::new(&pane.scene, &pane.selection)
            .panel_zoom(zoom)
            .panel_edit(pane.edit.as_ref());
        model.item_grip(zoom).expect("a grip").1
    };
    for zoom in [1.0, 1.5, 2.0, 4.0] {
        let mut pane = pane();
        let mut meter = item(&pane, "meter", EditKind::Widget, (2.0, 1.0, 3.0, 8.0));
        (meter.selected, meter.grows) = (true, true);
        let b = meter.bounds;
        let plain = grip_of(&mut pane, &meter, zoom);
        assert_eq!(plain.x + plain.width, b.x + b.width, "inside at {zoom}");
        let reading = Rect::new(Point::new(b.x, b.y + b.height - GRID), Size::new(b.width, GRID));
        meter.texts = vec![reading];
        let grip = grip_of(&mut pane, &meter, zoom);
        assert!(!grip_strokes(grip).intersects(reading), "{grip:?} at {zoom}");
        assert!(grip.x >= b.x + b.width, "{grip:?} at {zoom}");
        assert_eq!(grip.width, TARGET / zoom);
    }
}

#[test]
/// No mark of an item crosses a text, its own or another's, at any zoom,
/// and each item keeps most of its mark.
fn no_mark_crosses_a_text() {
    for zoom in [1.0, 1.5, 2.0, 4.0] {
        let mut pane = pane();
        let mut label = item(&pane, "label", EditKind::Label, (4.0, 5.0, 4.0, 1.0));
        label.texts = vec![label.bounds];
        let frame = item(&pane, "frame", EditKind::Frame, (3.0, 1.0, 3.0, 6.0));
        let plain = [captioned(&pane, "one", 2.0), captioned(&pane, "two", 5.0), label, frame];
        for marked in 0..=plain.len() {
            let mut items = plain.to_vec();
            if let Some(item) = items.get_mut(marked) {
                (item.selected, item.focused) = (true, true);
            }
            let shapes = marks(&mut pane, &items, zoom);
            assert!(shapes.len() > 30, "{} shapes", shapes.len());
            let texts = items.iter().flat_map(|item| &item.texts);
            // A tenth of a pixel inside the room is not yet met.
            for text in texts.map(|text| text.expand(1.89 / zoom)) {
                // A whole ring is round a text or beside it.
                let crosses = |shape: &&Rect| {
                    let inner = shape.expand(-2.0 / zoom);
                    let holds = inner.union(text) == inner;
                    shape.intersects(text) && !holds
                };
                let found = shapes.iter().find(crosses);
                assert_eq!(found, None, "{marked} crosses {text:?} at {zoom}");
            }
        }
    }
}

#[test]
/// The grip of a frame that is selected crosses no text: a caption under
/// its corner cuts its two strokes, as a text cuts an outline. Where no
/// text is, the strokes are whole.
fn a_grip_crosses_no_text() {
    for zoom in [1.0, 2.0] {
        let mut pane = pane();
        let mut frame = item(&pane, "frame", EditKind::Frame, (0.0, 0.0, 10.0, 8.0));
        (frame.selected, frame.grows) = (true, true);
        let strokes = |pane: &mut Pane, items: &[EditItem]| {
            marks(pane, items, zoom);
            let model = CanvasModel::new(&pane.scene, &pane.selection)
                .panel_zoom(zoom)
                .panel_edit(pane.edit.as_ref());
            let mut overlay = Overlay::default();
            let all = Rect::new(Point::ORIGIN, Size::new(9000.0, 9000.0));
            model.panel_edit_marks(&pane.state, all, &mut overlay);
            let turned = overlay.shapes.into_iter().filter(|shape| shape.angle() != 0.0);
            let ends = turned.map(|shape| {
                let [x, y, width, height] = shape.rect();
                let (centre, half) = (Point::new(x + width / 2.0, y + height / 2.0), width / 2.0);
                let along = Vector::new(shape.angle().cos() * half, shape.angle().sin() * half);
                (centre - along, centre + along)
            });
            ends.collect::<Vec<_>>()
        };
        let whole = strokes(&mut pane, std::slice::from_ref(&frame));
        let b = frame.bounds;
        let caption = Rect::new(
            Point::new(b.x + b.width - 40.0, b.y + b.height - 14.0),
            Size::new(40.0, 13.0),
        );
        let mut knob = item(&pane, "knob", EditKind::Widget, (6.0, 4.0, 4.0, 4.0));
        knob.texts = vec![caption];
        let cut = strokes(&mut pane, &[knob, frame.clone()]);
        let length = |strokes: &[(Point, Point)]| {
            strokes
                .iter()
                .map(|(a, b)| {
                    let d = *b - *a;
                    d.x.hypot(d.y)
                })
                .sum::<f32>()
        };
        assert!(length(&cut) < length(&whole), "the caption cuts the grip at {zoom}");
        for (from, to) in cut {
            for step in 0..=20 {
                let t = step as f32 / 20.0;
                let point = from + (to - from) * t;
                assert!(!caption.contains(point), "{point:?} is on the caption at {zoom}");
            }
        }
    }
}

#[test]
/// A label's mark has 4 px on each side of its box, and its target is at
/// least 24 px high.
fn a_label_has_room_on_each_side() {
    let mut pane = pane();
    let mut label = item(&pane, "label", EditKind::Label, (4.0, 5.0, 4.0, 1.0));
    label.selected = true;
    let edge = marks(&mut pane, &[label.clone()], 1.0)[0];
    assert_eq!(edge, label.bounds.expand(4.0));
    let grid = pane.scene.panel_grid().expect("a panel");
    let (x, y) = (edge.center_x() - grid.x, edge.center_y() - grid.y);
    let spot = at(&pane, x / GRID, (y + TARGET * 0.5 - 0.5) / GRID);
    assert_eq!(click(&mut pane, spot), clicked("label"));
}

#[test]
/// A press in an item's mark takes it. Where two marks overlap, the widget
/// whose own cell is there wins, then the one whose text is there.
fn a_press_in_a_mark_takes_its_item() {
    let mut pane = pane();
    let items = [captioned(&pane, "one", 4.0), captioned(&pane, "two", 8.0)];
    marks(&mut pane, &items, 1.0);
    // Each caption is longer than its knob, and runs past the gap into the
    // other's cell.
    for (x, y, name) in [
        (3.2, 4.4, "one"),
        (8.2, 4.4, "two"),
        (7.4, 4.4, "one"),
        (7.4, 2.2, "one"),
    ] {
        let spot = at(&pane, x, y);
        assert_eq!(click(&mut pane, spot), clicked(name), "at {x}, {y}");
    }
}

#[test]
/// A widget under a label can be pressed in the middle 24 px of its cell
/// when it is no larger than the label, and the label beside that, at every
/// zoom. A label on a larger widget is pressed where it is.
fn a_widget_under_a_label_can_be_pressed() {
    for zoom in [0.5, 1.0, 2.0] {
        let mut pane = pane();
        pane.zoom = zoom;
        let items = [
            item(&pane, "knob", EditKind::Widget, (4.0, 2.0, 3.0, 3.0)),
            item(&pane, "wide", EditKind::Label, (3.0, 3.0, 12.0, 1.0)),
            item(&pane, "light", EditKind::Widget, (10.0, 6.0, 1.0, 1.0)),
            item(&pane, "same", EditKind::Label, (10.0, 6.0, 1.0, 1.0)),
            item(&pane, "scope", EditKind::Widget, (0.0, 8.0, 8.0, 6.0)),
            item(&pane, "on it", EditKind::Label, (3.0, 10.5, 2.0, 1.0)),
        ];
        pane.edit.as_mut().expect("edited").items = items.to_vec();
        pane.send(&Event::Redraw, None);
        for (x, y, name) in [
            (5.5, 3.5, "knob"),
            (13.0, 3.5, "wide"),
            (10.5, 6.5, "light"),
            (10.5, 7.0 + 3.0 / GRID / zoom, "same"),
            (4.0, 11.0, "on it"),
            (1.0, 11.0, "scope"),
        ] {
            let spot = at(&pane, x, y);
            assert_eq!(click(&mut pane, spot), clicked(name), "{name} at {zoom}");
        }
    }
}

#[test]
/// The room round the panel holds the marks of what is at its edge, also
/// outside Edit, where the meter that a menu names has them.
fn the_room_holds_the_marks_at_the_edge() {
    for (zoom, kind) in [(1.0, EditKind::Label), (2.0, EditKind::Frame), (1.0, EditKind::Widget)] {
        let mut pane = pane();
        let grid = pane.scene.panel_grid().expect("a panel");
        let (right, bottom) = (grid.width / GRID - 4.0, grid.height / GRID - 4.0);
        let edges = [("first", 0.0, 0.0), ("last", right, bottom)].map(|(name, x, y)| {
            let mut edge = item(&pane, name, kind, (x, y, 4.0, 4.0));
            (edge.selected, edge.focused) = (true, true);
            edge
        });
        let shapes = marks(&mut pane, &edges, zoom);
        let around = shapes.into_iter().reduce(Rect::union).expect("marks");
        for editing in [false, true] {
            let room = panel_room(&pane.scene, &loom_style::DARK, editing, zoom).expect("a panel");
            assert_eq!(room.intersection(around), Some(around), "{room:?} holds {around:?}");
        }
    }
}

#[test]
/// The marks differ in shape: dashes, an edge with a square on each corner,
/// the edge alone for an item whose menu is open, and a ring outside the
/// squares. A frame has no dashes, as its own border is drawn, and the other
/// marks. An item that is selected as well keeps its squares.
fn the_three_marks_differ_in_shape() {
    let mut pane = pane();
    let plain = item(&pane, "plain", EditKind::Widget, (0.0, 0.0, 4.0, 4.0));
    let mut selected = plain.clone();
    selected.selected = true;
    let mut menu = plain.clone();
    menu.menu = true;
    let mut selected_menu = selected.clone();
    selected_menu.menu = true;
    let mut both = selected.clone();
    both.focused = true;
    let mut draw = |item: EditItem| {
        pane.edit.as_mut().expect("edited").items = vec![item];
        let model = CanvasModel::new(&pane.scene, &pane.selection).panel_edit(pane.edit.as_ref());
        let mut overlay = Overlay::default();
        let all = Rect::new(Point::ORIGIN, Size::new(9000.0, 9000.0));
        model.panel_edit_marks(&pane.state, all, &mut overlay);
        // The panel's grip is drawn each time.
        overlay.shapes.len() - 2
    };
    assert!(draw(plain.clone()) > 16, "a dashed outline");
    assert_eq!(draw(selected.clone()), 5, "an edge and four squares");
    assert_eq!(draw(menu.clone()), 1, "an edge alone");
    assert_eq!(draw(selected_menu), 5, "a selected item keeps its squares");
    assert_eq!(draw(both.clone()), 6, "and a ring");
    let frame = |item: &EditItem| EditItem {
        kind: EditKind::Frame,
        ..item.clone()
    };
    assert_eq!(draw(frame(&plain)), 0, "its own border");
    assert_eq!(draw(frame(&selected)), 5, "an edge and four squares");
    assert_eq!(draw(frame(&menu)), 1, "an edge alone");
    assert_eq!(draw(frame(&both)), 6, "and a ring");
}

#[test]
/// Nothing in Edit moves by itself, so reduced motion has nothing to change:
/// the same marks are drawn later, and no frame is asked for.
fn the_marks_stand_still() {
    let mut pane = pane();
    let mut knob = captioned(&pane, "knob", 4.0);
    (knob.selected, knob.focused) = (true, true);
    let other = item(&pane, "other", EditKind::Frame, (12.0, 0.0, 10.0, 8.0));
    let items = [knob, other];
    let before = marks(&mut pane, &items, 1.0);
    pane.now += Duration::from_secs(10);
    let out = pane.send(&Event::Redraw, None);
    assert!(!out.redraw, "no other frame is asked for");
    assert_eq!(marks(&mut pane, &items, 1.0), before);
    let model = CanvasModel::new(&pane.scene, &pane.selection).panel_edit(pane.edit.as_ref());
    assert_eq!(pane.state.next_deadline(&model), None);
}

#[test]
/// A new place to show scrolls to it once, with the room for its ring.
fn the_focused_item_scrolls_into_view() {
    let mut pane = pane();
    pane.view = Rect::new(VIEW.position(), Size::new(160.0, 120.0));
    pane.send(&Event::Redraw, None);
    let frame = pane.edit.as_ref().expect("edited").items[2].bounds;
    pane.edit.as_mut().expect("edited").reveal = (1, Some(frame));
    pane.send(&Event::Redraw, None);
    let seen = pane.seen();
    assert!(
        seen.x <= frame.x && seen.x + seen.width >= frame.x + frame.width,
        "{seen:?} shows {frame:?}"
    );
    let home = PointerEvent::Scrolled(ScrollDelta::Pixels { x: 900.0, y: 900.0 });
    pane.send(&Event::Pointer(home), Some(Point::new(60.0, 40.0)));
    let before = pane.state.camera;
    pane.send(&Event::Redraw, None);
    assert_eq!(pane.state.camera, before, "once for each number");
}
