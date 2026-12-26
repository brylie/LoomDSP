use super::*;
use crate::HandlePlace;
use crate::face::{Archetype, FacePicture, FaceView};
use kudelma_style::DARK;
use kudelma_ui::paint::packed;

/// Stutter's face, 17 by 5 units, with its row of readouts.
fn layout() -> FaceLayout {
    let grid = DARK.canvas.tile.grid;
    let view = FaceView {
        bars_below: 0,
        archetype: Archetype::Slice,
        width: 17,
        height: 5,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    FaceLayout::new(
        Rect::new(Point::new(0.0, 0.0), Size::new(17.0 * grid, 5.0 * grid)),
        &view,
    )
}

/// A value whose one handle ends a slice of `end` of the axis.
fn value(end: f32) -> FaceValue {
    FaceValue {
        handles: vec![HandlePlace {
            x: place(end),
            y: 0.0,
            shown: true,
            lifted: None,
        }],
        picture: FacePicture::Slice,
        ..FaceValue::default()
    }
}

/// Full-scale sound in every column, a slice of `end` of the axis.
fn live(stage: SliceStage, end: f32) -> SliceLive {
    SliceLive {
        stage,
        columns: vec![[-1.0, 1.0]; 120],
        before: 30,
        step: 1.0 / 90.0,
        end,
        head: Some(end * 0.5),
        backward: false,
        speed: 1.0,
    }
}

/// The shapes of `colour`.
fn coloured(shapes: &[Shape], colour: Color) -> usize {
    shapes.iter().filter(|shape| shape.fill() == packed(colour)).count()
}

/// Only a slice that goes round is bright, and only up to its end; the
/// sound before it and past its end is faint.
#[test]
fn only_the_repeating_slice_is_bright() {
    let layout = layout();
    let bright = DARK.signal(SignalRole::Audio);
    let faint = bright.faded(DARK.faces.trace.faint_audio);
    let count = |stage, end| {
        let shapes = columns(&layout, &live(stage, end), &DARK);
        (coloured(&shapes, bright), coloured(&shapes, faint))
    };
    assert_eq!(count(SliceStage::Repeating, 0.5), (45, 75));
    assert_eq!(count(SliceStage::Repeating, 1.0), (90, 30));
    assert_eq!(count(SliceStage::Catching, 0.5), (0, 120));
}

/// The loudest sound stays inside the bracket, clear of the handle on the
/// floor, and silence draws nothing.
#[test]
fn the_sound_stays_clear_of_the_handle() {
    let layout = layout();
    let mut state = live(SliceStage::Repeating, 0.5);
    let handle = layout.handle_rect(value(0.5).handles[0]);
    for shape in columns(&layout, &state, &DARK) {
        let [x, y, width, height] = shape.rect();
        assert!(y + height <= handle.y - DARK.faces.handle.gap, "{y} {height}");
        assert!(y >= layout.plot.y);
        assert!(x >= layout.plot.x - 0.5 && x + width <= layout.plot.x + layout.plot.width + 0.5);
    }
    state.columns.fill([0.0; 2]);
    assert!(columns(&layout, &state, &DARK).is_empty());
}

/// The bracket is white only while the slice goes round, and has both its
/// ends until it runs past the axis a drag holds.
#[test]
fn the_bracket_says_what_goes_round() {
    let layout = layout();
    let (white, grey) = (DARK.faces.now, DARK.surfaces.text_dim);
    let shapes = |stage, end| bracket(&layout, &live(stage, end), None, &DARK);
    assert_eq!(coloured(&shapes(SliceStage::Repeating, 0.5), white), 6);
    assert_eq!(coloured(&shapes(SliceStage::Listening, 0.5), grey), 6);
    assert_eq!(coloured(&shapes(SliceStage::Catching, 0.5), grey), 6);
    assert_eq!(shapes(SliceStage::Repeating, 1.3).len(), 4, "no arms past the end");
}

/// At the end of the axis the whole handle and its gap stand inside the
/// well.
#[test]
fn a_handle_at_the_end_has_room() {
    let layout = layout();
    let handle = layout.handle_rect(value(1.0).handles[0]);
    let well = layout.well();
    assert!(handle.x + handle.width + DARK.faces.handle.gap <= well.x + well.width);
}

/// Past the axis's end the bracket's floor line stops short of the arrow,
/// also while an old slice that ends at the axis's end still goes round.
#[test]
fn the_floor_line_stops_short_of_the_arrow() {
    let layout = layout();
    let tip = arrow_tip(&layout, value(1.4).handles[0], &DARK);
    let back = tip.x - DARK.faces.line.arrow_head;
    for end in [1.0, 1.4] {
        let shapes = bracket(&layout, &live(SliceStage::Repeating, end), Some(tip), &DARK);
        let floor = layout.at(0.0, 0.0).y;
        for shape in shapes.iter().filter(|shape| shape.rect()[1] + shape.rect()[3] >= floor) {
            let [x, _, width, _] = shape.rect();
            assert!(x + width <= back - DARK.faces.slice.past_gap, "{end}: {x} {width}");
        }
    }
}

/// The handle's glow stays over the letters of the readouts.
#[test]
fn the_glow_stays_clear_of_the_words() {
    let layout = layout();
    let handle = layout.handle_rect(value(1.0).handles[0]);
    let glow = DARK.faces.handle.gap + DARK.faces.handle.glow;
    let words = layout.readouts.unwrap();
    // The letters stand in the middle of the row, and a capital is about
    // 0.73 of the text's size.
    let letters = words.center_y() - crate::tile_text::LABEL_SIZE * 0.73 * 0.5;
    assert!(handle.y + handle.height + glow <= letters, "{handle:?} {words:?}");
}

/// The trail stands behind the playhead, on the side it came from, inside
/// the slice, and goes as the sound halts.
#[test]
fn the_trail_follows_the_playhead_and_fades() {
    let layout = layout();
    let x = layout.at(place(0.25), 0.0).x;
    let mut state = live(SliceStage::Repeating, 0.5);
    let marks = playhead(&layout, &state, 0.25, &DARK);
    assert_eq!(marks.len(), TRAIL_STEPS + 1);
    assert!(
        marks[..TRAIL_STEPS]
            .iter()
            .all(|m| m.rect()[0] + m.rect()[2] <= x + 0.01)
    );
    state.backward = true;
    let marks = playhead(&layout, &state, 0.25, &DARK);
    assert!(marks[..TRAIL_STEPS].iter().all(|m| m.rect()[0] >= x - 0.01));
    state.speed = 0.0;
    assert_eq!(playhead(&layout, &state, 0.25, &DARK).len(), 1, "the line alone");
    state.backward = false;
    state.speed = 1.0;
    assert_eq!(playhead(&layout, &state, 0.0, &DARK).len(), 1, "no room at the start");
}

/// The Reduced step draws no handle, and a slice past the held axis adds
/// the arrow beside the waiting handle.
#[test]
fn the_handle_is_on_top_at_the_full_step() {
    let layout = layout();
    let state = live(SliceStage::Repeating, 0.5);
    let count = |end: f32, full| marks(&layout, &value(end), &state, full, &DARK).len();
    let handle = super::super::handle::marks(&layout, &value(0.5), 0, &DARK).len();
    assert_eq!(count(0.5, true), count(0.5, false) + handle);
    assert!(count(1.4, true) > count(0.5, true), "the arrow");
}
