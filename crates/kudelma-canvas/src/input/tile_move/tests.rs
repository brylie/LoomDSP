//! Moving tiles over others: the outline of the landing, and what a drag
//! reports (free-places.md).

use super::super::tests::module;
use super::*;
use crate::free_place::is_free;
use crate::scene::ModuleView;
use kudelma_ui_core::{PointerButton, PointerEvent};
use std::collections::BTreeSet;

/// The canvas of these tests, in the window.
const VIEW: Rect = Rect {
    x: 0.0,
    y: 0.0,
    width: 800.0,
    height: 600.0,
};

/// Sends one pointer event at `at` in the world, and gives what the canvas reported.
fn send(canvas: &CanvasModel<'_>, state: &mut CanvasInput, event: PointerEvent, at: Point) -> Vec<CanvasEvent> {
    let mut out = Reaction::default();
    let event = Event::Pointer(event);
    let at = state.camera.to_screen(at);
    canvas.handle(state, Some(&event), Some(at), VIEW, Instant::now(), &mut out);
    out.events
}

/// A tile with room on screen on every side.
fn tile(id: u32, x: f32) -> ModuleView {
    ModuleView {
        position: Point::new(x, 15.0 * GRID),
        ..module(id, 0.0)
    }
}

/// A press on the middle of `tile`'s header.
fn press(canvas: &CanvasModel<'_>, state: &mut CanvasInput, tile: &ModuleView) -> Point {
    let at = Point::new(tile.bounds().center_x(), tile.bounds().y + GRID * 0.5);
    send(canvas, state, PointerEvent::Pressed(PointerButton::Left), at);
    at
}

/// What the overlay draws that the canvas at rest does not: the box round
/// the dashes of the landing.
fn outline(canvas: &CanvasModel<'_>, state: &CanvasInput) -> Option<Rect> {
    let mut overlay = Overlay::default();
    canvas.landing_outline(state, state.camera.visible(VIEW.size()), &mut overlay);
    let rects = overlay.shapes.iter().map(|shape| {
        let [x, y, width, height] = shape.rect();
        Rect { x, y, width, height }
    });
    rects.reduce(Rect::union)
}

/// The outline shows only while the dragged tile is over a place that is
/// not free, and the release moves the tile to it, before the gesture ends.
#[test]
fn the_outline_stands_where_the_tile_lands() {
    let scene = Scene::new(vec![tile(1, 0.0), tile(2, 20.0 * GRID)], Vec::new());
    let selected = BTreeSet::from([1]);
    let canvas = CanvasModel::new(&scene, &selected);
    let mut state = CanvasInput::default();
    let first = scene.module(1).unwrap();
    let from = press(&canvas, &mut state, first);
    assert_eq!(outline(&canvas, &state), None);
    // One step down is free.
    send(&canvas, &mut state, PointerEvent::Moved, from + Vector::new(0.0, GRID));
    assert_eq!(outline(&canvas, &state), None);
    // The other tile's place is not.
    let over = Vector::new(20.0 * GRID, 0.0);
    send(&canvas, &mut state, PointerEvent::Moved, from + over);
    let landing = outline(&canvas, &state).expect("an outline");
    let other = scene.module(2).unwrap().bounds();
    assert!(is_free(&[landing], &[other]), "{landing:?}");
    assert_eq!(landing.size(), first.bounds().size());
    let events = send(
        &canvas,
        &mut state,
        PointerEvent::Released(PointerButton::Left),
        from + over,
    );
    let delta = landing.position() - (first.bounds().position() + over);
    assert_eq!(
        events,
        [CanvasEvent::Move { ids: vec![1], delta }, CanvasEvent::GestureEnd]
    );
    assert_eq!(outline(&canvas, &state), None);
}

/// Back over the place it left, a tile that overlapped there has no
/// landing: nothing has moved.
#[test]
fn a_drag_back_to_an_old_overlap_moves_nothing() {
    let scene = Scene::new(vec![tile(1, 0.0), tile(2, 2.0 * GRID)], Vec::new());
    let selected = BTreeSet::from([2]);
    let canvas = CanvasModel::new(&scene, &selected);
    let mut state = CanvasInput::default();
    let from = press(&canvas, &mut state, scene.module(2).unwrap());
    send(&canvas, &mut state, PointerEvent::Moved, from + Vector::new(GRID, 0.0));
    assert!(outline(&canvas, &state).is_some());
    send(&canvas, &mut state, PointerEvent::Moved, from);
    assert_eq!(outline(&canvas, &state), None);
    let events = send(&canvas, &mut state, PointerEvent::Released(PointerButton::Left), from);
    assert_eq!(events, [CanvasEvent::GestureEnd]);
}
