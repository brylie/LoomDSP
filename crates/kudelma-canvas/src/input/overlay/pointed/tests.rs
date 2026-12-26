use super::*;
use crate::input::LinesCache;
use crate::input::curve_input::tests::{drag, place, pointer, press, release, scene_played, state, views};
use kudelma_style::{DARK, SignalRole};
use kudelma_ui::paint::packed;
use kudelma_ui_core::PointerEvent;
use std::collections::BTreeSet;
use std::time::Instant;

/// The points the overlay draws, plain and orange: how many of each.
fn points(canvas: &CanvasModel<'_>, state: &CanvasInput) -> [usize; 2] {
    let shapes = canvas.overlay(state, &LinesCache::default()).shapes;
    let side = DARK.canvas.controls.curve_point;
    let sized = || shapes.iter().filter(|shape| shape.rect()[2..] == [side; 2]);
    [DARK.roles.modulation, DARK.roles.value].map(|fill| sized().filter(|shape| shape.fill() == packed(fill)).count())
}

/// A curve's line shows alone until the pointer is in its picture. Then each
/// point that can move shows in the line's colour, the one under the pointer
/// orange; they stay through a drag that leaves the picture.
#[test]
fn a_curves_points_show_while_the_pointer_is_in_it() {
    let (scene, views, selected) = (scene_played(Some(SignalRole::Modulation)), views(), BTreeSet::new());
    let canvas = CanvasModel::new(&scene, &selected).data(&views);
    let (mut state, now) = (state(), Instant::now());
    let (point, clear) = (place(&canvas, [0.5, 1.0]), place(&canvas, [0.5, 0.2]));
    assert_eq!(points(&canvas, &state), [0, 0], "none at rest");
    pointer(&canvas, &mut state, PointerEvent::Moved, clear, now);
    let [all, 0] = points(&canvas, &state) else {
        panic!("none is orange yet");
    };
    assert!(all >= 1, "every point that moves");
    pointer(&canvas, &mut state, PointerEvent::Moved, point, now);
    assert_eq!(points(&canvas, &state), [all - 1, 1], "the one under the pointer");
    press(&canvas, &mut state, point, now);
    let outside = place(&canvas, [0.5, -3.0]);
    drag(&canvas, &mut state, outside, now);
    assert_eq!(points(&canvas, &state), [all - 1, 1], "the held point, off the pointer");
    release(&canvas, &mut state, outside, now);
    pointer(&canvas, &mut state, PointerEvent::Moved, outside, now);
    assert_eq!(points(&canvas, &state), [0, 0], "none after the pointer leaves");
}
