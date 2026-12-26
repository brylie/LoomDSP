//! Tests for the chord keyboard on the canvas: where its keys lie, which
//! are lit, and where R stands (module-faces.md, The chord keyboard).

use super::*;
use crate::face::{Archetype, FaceView};
use kudelma_style::DARK;
use kudelma_ui::paint::packed;

/// A keys area 336 px wide, as on Chord's 18-unit face.
fn area() -> Rect {
    Rect::new(Point::new(10.0, 20.0), Size::new(336.0, 60.0))
}

/// Chord's face view: 18 by 5 grid units, with no readout row.
fn layout() -> FaceLayout {
    let view = FaceView {
        bars_below: 0,
        archetype: Archetype::ChordKeys,
        width: 18,
        height: 5,
        handles: Vec::new(),
        readout_rows: 0,
        readout_widths: Vec::new(),
        legend: Vec::new(),
        measured: false,
        name: "Chord".to_string(),
    };
    FaceLayout::new(Rect::new(Point::new(0.0, 0.0), Size::new(360.0, 100.0)), &view)
}

/// The white keys share the width evenly, the closing C included: on two
/// octaves there are 15 white keys of 336 / 15 = 22.4 px, so the second C
/// starts 7 keys in, and the closing C ends at the keys' right end, each a
/// key gap's half inside its share.
#[test]
fn the_white_keys_share_the_width() {
    let gap = DARK.canvas.controls.key_gap;
    let second_c = key_rect(area(), 2, 12, &DARK);
    assert!(
        (second_c.x - (10.0 + 7.0 * 22.4 + gap * 0.5)).abs() < 1e-3,
        "{second_c:?}"
    );
    let closing_c = key_rect(area(), 2, 24, &DARK);
    assert!(
        (closing_c.x + closing_c.width - (10.0 + 336.0 - gap * 0.5)).abs() < 1e-3,
        "{closing_c:?}"
    );
    assert_eq!(key_count(2), 25);
}

/// A black key scales with the white keys: on six octaves a white key's
/// pitch is 336 / 43 px, so C# is 0.6 of that wide, centred on the join
/// between C and D.
#[test]
fn a_black_key_scales_with_the_octave() {
    let pitch = 336.0 / 43.0;
    let c_sharp = key_rect(area(), 6, 1, &DARK);
    let share = DARK.faces.keys.chord_black_width;
    assert!((c_sharp.width - pitch * share).abs() < 1e-4, "{c_sharp:?}");
    assert!(
        (c_sharp.x + c_sharp.width * 0.5 - (10.0 + pitch)).abs() < 1e-4,
        "{c_sharp:?}"
    );
    let tall = DARK.faces.keys.chord_black_height;
    assert!((c_sharp.height - 60.0 * tall).abs() < 1e-4);
}

/// A key past the closing C is drawn as the closing C, so it stays on the
/// face.
#[test]
fn a_key_past_the_end_stays_on_the_face() {
    assert_eq!(key_rect(area(), 2, 40, &DARK), key_rect(area(), 2, 24, &DARK));
}

/// The lit keys are pitch orange and the rest their key's colour, with the
/// black keys drawn after the 15 white keys, so they stand on top. A note
/// on the closing C lights it.
#[test]
fn lit_keys_are_pitch_orange() {
    let picture = ChordKeysPicture {
        octaves: 2,
        first: -12,
        lit: vec![0, 4, 7, 24],
        root: Some(RootMark::On(0)),
        c_names: Vec::new(),
    };
    let mut shapes = Vec::new();
    build(&layout(), &picture, &DARK, &mut shapes);
    assert_eq!(shapes.len(), 25);
    let orange = packed(DARK.signal(SignalRole::Pitch));
    let lit = shapes.iter().filter(|shape| shape.fill() == orange).count();
    assert_eq!(lit, 4);
    assert_eq!(shapes[14].fill(), orange, "the closing C is the last white key");
    let black = packed(DARK.surfaces.slot);
    let first_black = shapes.iter().position(|shape| shape.fill() == black).unwrap();
    assert_eq!(first_black, 15, "every white key comes first");
}

/// The keys run from R's row to the names' row inside the well's padding,
/// with no room kept for handles, which the face has none of.
#[test]
fn the_keys_fill_the_well_between_the_rows() {
    let layout = layout();
    let area = keys_area(&layout, &DARK);
    let padding = DARK.faces.well.padding;
    let row = DARK.faces.readout_row;
    assert!((area.y - (layout.area.y + padding + row)).abs() < 1e-4, "{area:?}");
    let foot = layout.area.y + layout.area.height - padding - row;
    assert!((area.y + area.height - foot).abs() < 1e-4, "{area:?}");
    assert_eq!(area.x, layout.plot.x);
    assert_eq!(area.width, layout.plot.width);
}

/// R stands over the root's key, in the middle of the row above the keys,
/// and a face with no chord has no R.
#[test]
fn r_stands_over_the_root() {
    let layout = layout();
    let picture = ChordKeysPicture {
        octaves: 2,
        first: -12,
        lit: vec![14],
        root: Some(RootMark::On(14)),
        c_names: c_names(-12, 2),
    };
    let words = labels(&layout, &DARK, &picture);
    let area = keys_area(&layout, &DARK);
    let key = key_rect(area, 2, 14, &DARK);
    assert_eq!(words.len(), 4);
    assert_eq!(words[0].0, "R");
    assert!((words[0].1.x - (key.x + key.width * 0.5)).abs() < 1e-4);
    // Drawn centred on its point, R sits in the middle of its own row.
    let row = DARK.faces.readout_row;
    assert!((words[0].1.y - (area.y - row * 0.5)).abs() < 1e-4);
    let none = ChordKeysPicture { root: None, ..picture };
    assert_eq!(labels(&layout, &DARK, &none).len(), 3);
}

/// A root past an end puts R at that end, clear of an arrow that points
/// out from the keys' end; a root on the keys has no arrow.
#[test]
fn a_root_off_the_keys_points_out() {
    let layout = layout();
    let area = keys_area(&layout, &DARK);
    let clear = DARK.faces.line.arrow_head * 2.0;
    for (mark, x, side, direction) in [
        (RootMark::Below, area.x + clear, Side::Start, -1.0),
        (RootMark::Above, area.x + area.width - clear, Side::End, 1.0),
    ] {
        let picture = ChordKeysPicture {
            octaves: 2,
            first: -12,
            lit: Vec::new(),
            root: Some(mark),
            c_names: Vec::new(),
        };
        let words = labels(&layout, &DARK, &picture);
        assert_eq!(words[0].0, "R");
        assert!((words[0].1.x - x).abs() < 1e-4, "{mark:?}");
        assert_eq!(words[0].2, side);
        let (tip, pointing) = arrow(&layout, &DARK, mark).unwrap();
        assert_eq!(pointing, direction);
        assert!((tip.y - words[0].1.y).abs() < 1e-4, "the arrow is in R's row");
        let mut shapes = Vec::new();
        build(&layout, &picture, &DARK, &mut shapes);
        assert_eq!(shapes.len(), 25 + 2, "two strokes of the arrow, {mark:?}");
    }
    assert_eq!(arrow(&layout, &DARK, RootMark::On(3)), None);
}

/// Each C is named with its octave, "C3" for the C under middle C, the
/// closing C included, and the names stand in the middle of the row under
/// the keys: the first from the keys' left end, the last to their right
/// end, and those between centred under their keys.
#[test]
fn the_c_names_stand_under_the_keys() {
    assert_eq!(c_names(-12, 3), ["C3", "C4", "C5", "C6"]);
    assert_eq!(c_names(-24, 2), ["C2", "C3", "C4"]);
    // The octave under C0 takes a true minus, as every shown negative.
    assert_eq!(c_names(-60, 2), ["C\u{2212}1", "C0", "C1"]);
    let layout = layout();
    let picture = ChordKeysPicture {
        octaves: 2,
        first: -12,
        lit: Vec::new(),
        root: None,
        c_names: c_names(-12, 2),
    };
    let area = keys_area(&layout, &DARK);
    let words = labels(&layout, &DARK, &picture);
    // Drawn centred on its point, each name sits in the middle of the
    // row under the keys, clear of them.
    let middle = area.y + area.height + DARK.faces.readout_row * 0.5;
    assert_eq!(words[0], ("C3", Point::new(area.x, middle), Side::Start));
    let c4 = key_rect(area, 2, 12, &DARK);
    assert_eq!(words[1].0, "C4");
    assert!((words[1].1.x - (c4.x + c4.width * 0.5)).abs() < 1e-4);
    assert_eq!(words[1].2, Side::Centre);
    assert_eq!(words[2], ("C5", Point::new(area.x + area.width, middle), Side::End));
}
