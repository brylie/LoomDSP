use super::*;
use crate::input::LinesCache;
use crate::input::curve_input::tests::{drag, place, pointer, press, release, scene_played, state, views};
use kudelma_style::{DARK, SignalRole};
use kudelma_ui::paint::packed;
use kudelma_ui_core::PointerEvent;
use std::collections::BTreeSet;
use std::time::Instant;

/// Each glow the overlay draws, as its rectangle.
fn glows(canvas: &CanvasModel<'_>, state: &CanvasInput) -> Vec<[f32; 4]> {
    canvas
        .overlay(state, &LinesCache::default())
        .shapes
        .iter()
        .filter(|shape| shape.border() == packed(DARK.handle_glow()))
        .map(Shape::rect)
        .collect()
}

/// A curve's point glows under the pointer and through a drag, round its
/// square, and stops when the pointer leaves it.
#[test]
fn a_played_curves_point_glows_under_the_pointer() {
    let (scene, views, selected) = (scene_played(Some(SignalRole::Modulation)), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let (mut state, now) = (state(), Instant::now());
    let (point, clear) = (place(&canvas, [0.5, 1.0]), place(&canvas, [0.5, 0.2]));
    assert!(glows(&canvas, &state).is_empty(), "none at rest");
    pointer(&canvas, &mut state, PointerEvent::Moved, point, now);
    let [[x, y, wide, high]] = glows(&canvas, &state)[..] else {
        panic!("one glow");
    };
    let handle = &DARK.faces.handle;
    assert_eq!(
        wide,
        DARK.canvas.controls.curve_point + 2.0 * (handle.gap + handle.glow)
    );
    assert!((x + wide * 0.5 - point.x).abs() < 0.01 && (y + high * 0.5 - point.y).abs() < 0.01);
    press(&canvas, &mut state, point, now);
    drag(&canvas, &mut state, clear, now);
    assert_eq!(glows(&canvas, &state).len(), 1, "the held point, off the pointer");
    release(&canvas, &mut state, clear, now);
    pointer(&canvas, &mut state, PointerEvent::Moved, clear, now);
    assert!(glows(&canvas, &state).is_empty(), "none after it is let go");
}

/// A curve no output plays keeps its plain dots, with no glow.
#[test]
fn a_curve_with_no_signal_has_no_glow() {
    let (scene, views, selected) = (scene_played(None), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let mut state = state();
    let point = place(&canvas, [0.5, 1.0]);
    pointer(&canvas, &mut state, PointerEvent::Moved, point, Instant::now());
    assert!(glows(&canvas, &state).is_empty());
}
