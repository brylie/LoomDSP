//! Tests for the voice fan's drawing (module-faces.md, The voice fan).

use super::*;
use crate::face::{Archetype, FaceView, HandlePlace, Lift};

/// Voice Spread's face: 12 by 5 grid units.
fn layout() -> FaceLayout {
    let view = FaceView {
        archetype: Archetype::Fan,
        width: 12,
        height: 5,
        bars_below: 0,
        handles: Vec::new(),
        readout_rows: 1,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: String::new(),
    };
    FaceLayout::new(Rect::new(Point::new(10.0, 40.0), Size::new(240.0, 100.0)), &view)
}

/// A fan with a dot at each of `dots`.
fn fan(dots: &[f32]) -> FanPicture {
    FanPicture {
        zero: 0.5,
        reach: [0.0, 1.0],
        amount: 1.0,
        dots: dots.to_vec(),
        readout: "16 voices, +0.0003".to_string(),
        span: "±0.0005".to_string(),
        ..FanPicture::default()
    }
}

/// The handle, the dots, the numbers, and the readout each have a row, and
/// none meets the next.
#[test]
fn each_row_has_its_room() {
    let layout = layout();
    assert!(layout.fits);
    let axis = layout.at(0.5, LEVEL).y;
    let half = DARK.faces.fan.dot * 0.5;
    let handle = layout.handle_centre(HandlePlace {
        x: 0.5,
        y: LEVEL,
        shown: true,
        lifted: Some(Lift::Above),
    });
    assert!(handle.y + HANDLE_SIZE * 0.5 <= axis - half, "the handle hides no dot");
    assert!(handle.y - HANDLE_SIZE * 0.5 >= layout.area.y);
    let words = labels(&layout, &fan(&[0.5]));
    let size = crate::tile_text::LABEL_SIZE;
    let [(_, number, _), (_, readout, _), (_, span, _)] = &words[..] else {
        panic!("a number, the readout, and the axis's end: {words:?}");
    };
    assert_eq!(readout.y, span.y);
    assert!(number.y - size * 0.5 >= axis + half);
    assert!(number.y + size * 0.5 <= readout.y - size * 0.5);
}

/// No two numbers overlap, however close 16 dots stand, and of two that would
/// the lower voice keeps its number.
#[test]
fn numbers_never_overlap() {
    let layout = layout();
    let size = crate::tile_text::LABEL_SIZE;
    for gap in [0.0, 0.001, 0.02, 0.05, 1.0 / 15.0] {
        // From right to left, so a later voice never has the first place.
        let dots: Vec<f32> = (0..16).map(|voice| 1.0 - voice as f32 * gap).collect();
        let shown = numbers(&layout, &fan(&dots));
        assert_eq!(shown[0].0, 0, "voice 1 keeps its number");
        for (i, &(a, at)) in shown.iter().enumerate() {
            for &(b, other) in &shown[..i] {
                let width = |voice: usize| crate::text_width(&(voice + 1).to_string(), size);
                let apart = (at - other).abs();
                assert!(apart >= DARK.faces.fan.apart, "{gap}: {a} and {b}");
                assert!(apart >= (width(a) + width(b)) * 0.5, "{gap}: {a} and {b}");
            }
        }
    }
}

/// The longest amount and the axis's end share their row, whole and apart.
#[test]
fn the_readout_and_the_axis_end_stand_apart() {
    let layout = layout();
    let size = crate::tile_text::LABEL_SIZE;
    let picture = FanPicture {
        readout: "16 voices, \u{2212}10.0000".to_string(),
        span: "±10.0000".to_string(),
        ..fan(&[])
    };
    let [(left, from, Side::Start), (right, to, Side::End)] = &labels(&layout, &picture)[..] else {
        panic!("the two texts of the row");
    };
    let clear = (to.x - crate::text_width(right, size)) - (from.x + crate::text_width(left, size));
    assert!(clear >= DARK.chrome.space.gap, "{clear}");
}

/// Bands that meet are one, whatever order the voices stand in, so no place is
/// painted twice and gets brighter; bands apart stay apart.
#[test]
fn bands_that_meet_join() {
    assert_eq!(joined(&[[0.5, 0.7], [0.1, 0.3], [0.6, 0.9]]), [[0.1, 0.3], [0.5, 0.9]]);
    assert_eq!(joined(&[[0.1, 0.9], [0.2, 0.3]]), [[0.1, 0.9]]);
    assert!(joined(&[]).is_empty());
}
