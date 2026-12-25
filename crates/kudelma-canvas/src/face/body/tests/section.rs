//! A string section's six strings: the rows, the names' places, and the
//! chosen string drawn whole (bowed-string.md, Face).

use super::super::section::{ROWS, name_anchor, names};
use super::super::*;
use super::layout;
use kudelma_style::DARK;
use kudelma_ui::paint::packed;

/// Six names, as a section's rows give them.
static NAMES: [&str; 6] = ["Erhu", "Violin", "Viola", "Viola da gamba", "Cello", "Double bass"];

/// A bowed section with row `chosen` in use and four bows.
fn section(chosen: u8) -> BodyShape {
    BodyShape::Section {
        rows: &NAMES,
        chosen,
        bows: 4,
        weight: 60,
        turns: true,
    }
}

/// The picture at rest, with Position at `place`.
fn at_rest(chosen: u8, place: f32, full: bool) -> Vec<Shape> {
    let picture = BodyPicture {
        shape: section(chosen),
        place,
        ..BodyPicture::default()
    };
    let mut shapes = Vec::new();
    build(&layout(), &picture, full, &DARK, &mut shapes);
    shapes
}

/// The rows fill the plot from the top, the chosen one twice as high, and the
/// names stand at the plot's left in the middle of each.
#[test]
fn the_rows_fill_the_plot_with_the_chosen_one_twice_as_high() {
    let layout = layout();
    let plot = layout.plot;
    for chosen in 0..ROWS as u8 {
        let ys: Vec<f32> = (0..ROWS).map(|row| name_anchor(&layout, row, chosen).y).collect();
        assert!(ys.windows(2).all(|pair| pair[0] < pair[1]), "top to bottom: {ys:?}");
        let unit = plot.height / 7.0;
        let first = if chosen == 0 { unit } else { unit * 0.5 };
        assert!((ys[0] - plot.y - first).abs() < 1e-3, "{chosen}: {ys:?}");
        for row in 0..ROWS {
            assert!((name_anchor(&layout, row, chosen).x - plot.x).abs() < 1e-6);
        }
    }
}

/// Five dim lines, the chosen one in the text, and the bridge with `full`:
/// the strings grow longer and thicker down the rows.
#[test]
fn the_strings_grow_down_the_rows() {
    let shapes = at_rest(2, 0.2, true);
    assert_eq!(shapes.len(), ROWS + 1, "six strings and the bridge");
    assert_eq!(at_rest(2, 0.2, false).len(), ROWS, "no bridge at the reduced step");
    let strings = &shapes[1..];
    let dim = strings
        .iter()
        .filter(|shape| shape.fill() == packed(DARK.surfaces.text_dim))
        .count();
    assert_eq!(dim, ROWS - 1);
    assert_eq!(
        strings.last().unwrap().fill(),
        packed(DARK.surfaces.text),
        "the chosen one last, over the others"
    );
    // In row order, leaving out the chosen one: each longer and thicker.
    let mut rows: Vec<[f32; 4]> = strings[..ROWS - 1].iter().map(|shape| shape.rect()).collect();
    rows.sort_by(|a, b| a[1].total_cmp(&b[1]));
    assert!(
        rows.windows(2)
            .all(|pair| pair[1][2] > pair[0][2] && pair[1][3] > pair[0][3]),
        "{rows:?}"
    );
}

/// The handle stands at Position along the chosen string, in its row: farther
/// right on a longer string at the same Position.
#[test]
fn the_handle_is_at_position_on_the_chosen_string() {
    let layout = layout();
    let short = layout.handle_point(handle_place(section(0), 0.5, true));
    let long = layout.handle_point(handle_place(section(5), 0.5, true));
    assert!(long.x > short.x, "{short:?} {long:?}");
    assert!(long.y > short.y, "the lowest row is lower");
    let bridge = layout.handle_point(handle_place(section(3), 0.0, true));
    let middle = name_anchor(&layout, 3, 3);
    assert!((bridge.y - middle.y).abs() < 1e-3, "in its row's middle");
    assert!(bridge.x > layout.plot.x + layout.plot.width * 0.2, "right of the names");
}

/// While it sounds the chosen string has its band and its bows, inside its row;
/// at rest only the bows and the handle.
#[test]
fn the_chosen_string_swings_in_its_row() {
    let layout = layout();
    let value = |shape| FaceValue {
        picture: FacePicture::Body(BodyPicture {
            shape,
            place: 0.2,
            ..BodyPicture::default()
        }),
        ..FaceValue::default()
    };
    let drawn = |swing: f32| {
        let live = BodyLive {
            swing,
            moves: Some(0.5),
            ..BodyLive::default()
        };
        marks(&layout, &value(section(1)), &live, true, &DARK)
    };
    let still = drawn(0.0);
    assert_eq!(still.len(), 4, "four bows: {still:?}");
    let sounding = drawn(1.0);
    assert!(sounding.len() > still.len() + 10);
    let row = (
        layout.plot.y + layout.plot.height / 7.0,
        layout.plot.y + layout.plot.height * 3.0 / 7.0,
    );
    for shape in sounding {
        let [_, y, _, height] = shape.rect();
        assert!(
            y >= row.0 - 4.0 && y + height <= row.1 + 4.0,
            "{:?} in {row:?}",
            shape.rect()
        );
    }
}

/// The name in use is in the text, the others are dim, each at its row's
/// start, and a shape that is not a section names nothing.
#[test]
fn the_names_in_use_is_bright_and_the_others_dim() {
    let (layout, style) = (layout(), &DARK);
    let named: Vec<_> = names(&layout, section(2), style).collect();
    assert_eq!(named.len(), ROWS);
    for (row, (_, at, colour)) in named.iter().enumerate() {
        let want = if row == 2 {
            style.surfaces.text
        } else {
            style.surfaces.text_dim
        };
        assert_eq!(*colour, want, "row {row}");
        assert_eq!(*at, name_anchor(&layout, row, 2));
    }
    assert_eq!(names(&layout, BodyShape::String, style).count(), 0);
}
