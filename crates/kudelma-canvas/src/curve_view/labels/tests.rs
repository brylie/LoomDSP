//! Tests for where the words of a curve's markers stand.

use super::super::tests::{flag_layout, flagged};
use super::*;
use crate::curve_view::{CurveFlag, FlagShape, flag_places};
use crate::scene::GRID;
use kudelma_style::DARK;

/// The box of every word of `data` that shows, with each word's flag, after
/// checking each against the line, the points, the flags, and each other.
fn checked(data: &CurveData, layout: &CurveLayout) -> Vec<Option<Rect>> {
    let places = flag_places(data, layout, &DARK);
    let words = label_places(data, layout, &places, &DARK);
    assert_eq!(words.len(), places.len());
    let shown: Vec<Rect> = words.iter().flatten().copied().collect();
    for (index, word) in shown.iter().enumerate() {
        // A thousandth of a pixel is only rounding.
        let plot = layout.plot().expand(1e-3);
        let far = Point::new(word.x + word.width, word.y + word.height);
        assert!(plot.contains(word.position()) && plot.contains(far), "inside the box");
        for at in &data.points {
            assert!(!word.contains(layout.to_world(*at)), "clear of a point");
        }
        // A close walk along the line, apart from how the code tests it.
        for piece in data.line.windows(2) {
            let (from, to) = (layout.to_world(piece[0]), layout.to_world(piece[1]));
            for step in 0..=400 {
                let t = step as f32 / 400.0;
                let at = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
                assert!(!word.contains(at), "clear of the line at {at:?}");
            }
        }
        for place in &places {
            assert!(
                !word.intersects(place.flag) && !word.intersects(place.stem),
                "clear of a flag"
            );
        }
        for other in &shown[index + 1..] {
            assert!(!word.intersects(*other), "clear of another word");
        }
    }
    words
}

/// A curve through `points`, with a Hold and a loop on the points given.
fn envelope(points: &[[f32; 2]], [hold, start, end]: [usize; 3]) -> CurveData {
    let flag = |marker: usize, label: &str, point, shape| CurveFlag {
        marker,
        label: label.into(),
        point,
        shape,
    };
    CurveData {
        points: points.to_vec(),
        line: points.to_vec(),
        bends: vec![0.0; points.len()],
        flags: vec![
            flag(0, "Hold", hold, FlagShape::Point),
            flag(1, "Loop start", start, FlagShape::Starts),
            flag(2, "Loop end", end, FlagShape::Ends),
        ],
        ..CurveData::default()
    }
}

/// With room, a word stands beside its flag, on the flag's side.
#[test]
fn a_word_with_room_stands_beside_its_flag() {
    let layout = flag_layout();
    let low = [[0.0, 0.0], [0.3, 0.0], [1.0, 0.0]];
    let mut data = envelope(&low, [1, 1, 1]);
    data.flags.truncate(1);
    let place = flag_places(&data, &layout, &DARK)[0];
    let word = checked(&data, &layout)[0].expect("a word");
    assert!((word.x - (place.flag.x + place.flag.width + GAP)).abs() < 1e-3);
    assert!((word.center_y() - place.flag.center_y()).abs() < 1e-3);
}

/// Markers close together, on every three points of a hilly curve, on a tile
/// and at three times its size: no word that shows lies on the line, on a
/// point, on a flag, or on another word. A tile has room for some, and at the
/// larger size more show than hide.
#[test]
fn words_of_markers_close_together_never_overlap() {
    let hills = [[0.0, 0.2], [0.25, 1.0], [0.5, 0.45], [0.75, 0.6], [1.0, 0.3]];
    let close = [[0.0, 0.0], [0.05, 1.0], [0.1, 0.5], [0.15, 0.55], [1.0, 0.0]];
    let large = Rect::new(Point::new(0.0, 0.0), Size::new(27.0 * GRID, 18.0 * GRID));
    let count = |layout: &CurveLayout| {
        let (mut shown, mut hidden) = (0, 0);
        for points in [&hills, &close] {
            for hold in 0..5 {
                for start in 0..5 {
                    for end in start..5 {
                        for word in checked(&envelope(points, [hold, start, end]), layout) {
                            *(if word.is_some() { &mut shown } else { &mut hidden }) += 1;
                        }
                    }
                }
            }
        }
        (shown, hidden)
    };
    let (shown, hidden) = count(&flag_layout());
    assert!(shown * 3 > hidden, "on a tile {shown} words show, and {hidden} do not");
    let (shown, hidden) = count(&CurveLayout::new(large, &DARK));
    assert!(shown > hidden, "larger, {shown} words show, and {hidden} do not");
}

/// A word over or under its flag that would meet the line on the flag's
/// middle lines up with a side of the flag, and stays in the box: Hold on the
/// first point of a curve that starts with a steep rise.
#[test]
fn a_word_moves_to_a_side_of_its_flag_to_clear_the_line() {
    let hills = [[0.0, 0.2], [0.25, 1.0], [0.5, 0.45], [0.75, 0.6], [1.0, 0.3]];
    let (data, layout) = (envelope(&hills, [0, 1, 2]), flag_layout());
    let flag = flag_places(&data, &layout, &DARK)[0].flag;
    let word = checked(&data, &layout)[0].expect("a word");
    assert!(
        (word.center_y() - flag.center_y()).abs() > word.height * 0.5,
        "over or under"
    );
    assert!(
        (word.x - layout.plot().x).abs() < 1e-3,
        "as far left as the box goes: {word:?}"
    );
    assert!(
        word.center_x() < flag.center_x() - 1.0,
        "off the flag's middle: {flag:?}"
    );
}

/// A loop's end on the last point, with no room beside its flag: its word
/// ends at the stem, so the live position resting there does not cross it.
#[test]
fn a_word_over_the_last_point_ends_at_its_stem() {
    let falls = [[0.0, 0.3], [0.25, 1.0], [0.5, 0.55], [0.75, 0.7], [1.0, 0.4]];
    let (mut data, layout) = (envelope(&falls, [1, 2, 4]), flag_layout());
    data.flags = data.flags.split_off(2);
    let flag = flag_places(&data, &layout, &DARK)[0].flag;
    let word = checked(&data, &layout)[0].expect("a word");
    assert!(word.y + word.height < flag.center_y(), "over its flag");
    assert!(
        (word.x + word.width - flag.x - flag.width).abs() < 1e-3,
        "{word:?} at {flag:?}"
    );
}

/// A word with no clear place does not show, and its flag stays.
#[test]
fn a_word_with_no_clear_place_does_not_show() {
    let layout = flag_layout();
    let mut data = flagged(&[(1, FlagShape::Point)]);
    data.flags[0].label = "A word that is far wider than the whole box of the curve".into();
    assert_eq!(flag_places(&data, &layout, &DARK).len(), 1);
    assert_eq!(checked(&data, &layout), [None]);
}

/// A piece meets an area it passes through with both ends outside, and does
/// not meet one it only passes by.
#[test]
fn a_piece_that_passes_through_meets_an_area() {
    let area = Rect::new(Point::new(0.0, 0.0), Size::new(10.0, 10.0));
    let at = Point::new;
    assert!(crosses(at(-5.0, 5.0), at(15.0, 5.0), area));
    assert!(crosses(at(5.0, -5.0), at(5.0, 15.0), area), "upright");
    assert!(!crosses(at(-5.0, 8.0), at(5.0, 18.0), area), "past the corner");
    assert!(!crosses(at(-5.0, 5.0), at(-1.0, 5.0), area), "ends before it");
}
