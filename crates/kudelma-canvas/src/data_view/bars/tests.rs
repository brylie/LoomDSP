//! Tests for the bars layout: the scale in decibels, the words, the typed
//! field, where the bars are, and what they draw (panel-widgets.md, Step
//! grid, The bars layout).

use super::*;
use crate::data_view::{GridCell, GridLaneView, GridLayout, LaneForm};

/// The size of the well, in grid units, that every test here uses.
const SIZE: (u8, u8) = (22, 7);

/// A bars grid of `steps` places.
fn view(steps: u8, larger: bool) -> GridView {
    GridView {
        layout: GridLayout::Bars {
            width: SIZE.0,
            height: SIZE.1,
        },
        lanes: vec![GridLaneView {
            label: "Partial".into(),
            form: LaneForm::Values,
            kind: None,
        }],
        across: steps,
        steps,
        larger,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        scrolls: false,
        picker: false,
        under_face: false,
        adds: false,
    }
}

/// What a bars grid shows for the plain gains `gains`.
fn data(gains: &[f32]) -> GridData {
    GridData {
        lanes: vec![
            gains
                .iter()
                .map(|&gain| GridCell::new(false, bar_height(gain)))
                .collect(),
        ],
        chords: vec![Vec::new()],
        gains: gains.to_vec(),
        ..GridData::default()
    }
}

/// 1/32 stands at half the height, −30.1 dB; the floor is silence and the
/// top is exactly full, and both ways agree between them.
#[test]
fn the_scale_is_sixty_decibels() {
    assert!((bar_height(1.0 / 32.0) - 0.4983).abs() < 1e-3);
    assert_eq!((bar_height(0.0), bar_height(1.0), bar_height(2.0)), (0.0, 1.0, 1.0));
    assert_eq!((bar_gain(0.0), bar_gain(1.0)), (0.0, 1.0));
    assert_eq!(bar_height(f32::NAN), 0.0);
    assert_eq!(bar_gain(f32::NAN), 0.0);
    for tenths in 1..600 {
        let height = tenths as f32 / 600.0;
        let back = bar_height(bar_gain(height));
        assert!((back - height).abs() < 1e-5, "{height} came back as {back}");
    }
}

/// A level under the scale, from a file, still has a height, so it draws a
/// line and is not silent, and its words give its number.
#[test]
fn a_level_under_the_scale_is_not_silent() {
    let quiet = 1e-4;
    assert!(bar_height(quiet) > 0.0);
    assert_eq!(bar_words(quiet), "\u{2212}80.0 dB");
    let drawn = shapes(
        &view(32, false),
        &data(&[quiet]),
        GridPlace::new(Point::ORIGIN, 0),
        SIZE,
        &DARK,
    );
    let [_, _, _, height] = drawn[1].rect();
    assert_eq!(height, DARK.faces.levels.top, "one line high");
}

/// The words say decibels with a true minus sign, silence as a word, and a
/// plus over full.
#[test]
fn a_level_in_words() {
    assert_eq!(bar_words(1.0), "0.0 dB");
    assert_eq!(bar_words(0.0), "silent");
    assert_eq!(bar_words(0.2), "\u{2212}14.0 dB");
    assert_eq!(bar_words(1.0 / 32.0), "\u{2212}30.1 dB");
    assert_eq!(bar_words(0.99999), "0.0 dB", "never minus nought");
    assert_eq!(bar_words(2.0), "+6.0 dB");
    assert_eq!(bar_words(1.0001), "0.0 dB", "nor plus nought");
}

/// A bar's words add the level it sounds at only where that reads
/// differently.
#[test]
fn the_words_add_the_sounding_level() {
    let data = data(&[1.0, 0.2, 0.0]);
    assert_eq!(bar_says(&data, None, 1), "\u{2212}14.0 dB");
    let sounding = [1.0, 0.1, 0.0];
    assert_eq!(bar_says(&data, Some(&sounding), 0), "0.0 dB");
    assert_eq!(
        bar_says(&data, Some(&sounding), 1),
        "\u{2212}14.0 dB, sounds at \u{2212}20.0 dB"
    );
    assert_eq!(bar_says(&data, Some(&sounding), 2), "silent");
    assert_eq!(bar_says(&data, Some(&[0.0]), 0), "0.0 dB, sounds silent");
}

/// The field takes decibels: the floor and under it are silence, over 0 is
/// full, and other text gets the reason.
#[test]
fn the_field_takes_decibels() {
    let gain = |text| bar_field_value(text).map(bar_gain);
    for text in ["-20", "\u{2212}20", " -20.0 dB ", "-20,0"] {
        let typed = gain(text).unwrap();
        assert!((typed - 0.1).abs() < 1e-6, "{text}: {typed}");
    }
    assert_eq!(gain("-60"), Ok(0.0));
    assert_eq!(gain("-200"), Ok(0.0));
    assert_eq!(gain("0"), Ok(1.0));
    assert_eq!(gain("6"), Ok(1.0));
    for text in ["", "loud", "inf", "NaN", "5%"] {
        assert_eq!(bar_field_value(text), Err(BAR_NOT_A_NUMBER), "{text}");
    }
    assert_eq!(bar_field_text(0.0), "-60.0");
    assert_eq!(bar_field_text(0.2), "-14.0");
}

/// A bar's place comes from the slot's steps, not from the length, so it
/// never moves, and the places fill the well between its margins.
#[test]
fn a_place_does_not_move_with_the_length() {
    let view = view(32, false);
    let first = place(&view, Point::ORIGIN, SIZE, 0);
    let last = place(&view, Point::ORIGIN, SIZE, 31);
    let well = well(&view, Point::ORIGIN, SIZE, 0);
    assert_eq!(first.x, well.x + PAD);
    assert!((last.x + last.width - (well.x + well.width - PAD)).abs() < 1e-3);
    // Two lengths give the same shapes for the bars both have.
    let at = GridPlace::new(Point::ORIGIN, 0);
    let short = shapes(&view, &data(&[0.5; 4]), at, SIZE, &DARK);
    let long = shapes(&view, &data(&[0.5; 9]), at, SIZE, &DARK);
    assert_eq!(short.len(), 1 + 4 * 2, "a well, and a body and a top each");
    for (short, long) in short.iter().zip(&long) {
        assert_eq!((short.rect(), short.fill()), (long.rect(), long.fill()));
    }
}

/// The top of a bar is at its height, and a pointer there gives it back.
#[test]
fn the_pointer_reads_the_height_it_is_drawn_at() {
    let place = place(&view(32, false), Point::ORIGIN, SIZE, 3);
    for height in [0.0, 0.25, 0.5, 1.0] {
        assert!((height_at(place, top_of(place, height)) - height).abs() < 1e-5);
    }
    assert_eq!(height_at(place, place.y - 50.0), 1.0, "above the well is full");
    assert_eq!(height_at(place, place.y + place.height + 50.0), 0.0);
}

/// In the larger view every bar is a target of 24 px or more at the view's
/// least zoom, 0.7, with 32 bars and with the 64 a slot can hold, and all of
/// them are inside its size.
#[test]
fn a_larger_bar_is_a_whole_target() {
    for steps in [32, 64] {
        let view = view(steps, true);
        let size = larger_size(&view, SIZE.1);
        for step in 0..usize::from(steps) {
            let place = place(&view, Point::ORIGIN, SIZE, step);
            assert!(place.width * 0.7 >= 24.0 && place.height * 0.7 >= 24.0);
            assert!(place.x + place.width <= size.width && place.y + place.height <= size.height);
            assert_eq!(bar_at(&view, Point::ORIGIN, SIZE, place.center()), Some(step));
        }
    }
}

/// The focused bar's ring is as high as the whole target and stays inside
/// the bar's own place, 2 units or more clear of the bar on each side, and
/// outside its own bar.
#[test]
fn the_focus_ring_is_round_one_bar() {
    let view = view(32, false);
    let bar = |step| room(place(&view, Point::ORIGIN, SIZE, step), &DARK);
    let own = place(&view, Point::ORIGIN, SIZE, 5);
    let ring = focus_ring(own, &DARK);
    assert_eq!((ring.y, ring.height), (own.y, own.height));
    let before = bar(4);
    assert!(ring.x - (before.x + before.width) >= 2.0 - 1e-3);
    assert!(bar(6).x - (ring.x + ring.width) >= 2.0 - 1e-3);
    let line = DARK.canvas.part_focus_ring_width;
    assert!(ring.x + line <= bar(5).x, "the line covers none of its bar");
}

/// A silent bar is the step grid's faint dot, with no body and no top.
#[test]
fn a_silent_bar_is_a_dot() {
    let at = GridPlace::new(Point::ORIGIN, 0);
    let drawn = shapes(&view(32, false), &data(&[0.0]), at, SIZE, &DARK);
    assert_eq!(drawn.len(), 2);
    let [_, _, width, height] = drawn[1].rect();
    assert_eq!(
        (width, height),
        (DARK.canvas.controls.cell_dot, DARK.canvas.controls.cell_dot)
    );
}
