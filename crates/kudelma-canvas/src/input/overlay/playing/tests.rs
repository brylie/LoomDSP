//! Tests for the playing step's marks: where a step falls, the outlines
//! and markers it draws, the column, and the scrollbar's arrows.

use super::*;
use crate::data_view::{GridCell, GridLaneView, LaneForm};
use kudelma_style::DARK;

/// A grid of `lanes` gate lanes, `across` steps wide, each drawing
/// `drawn` steps of a slot of `steps`.
fn grid(lanes: usize, across: u8, drawn: usize, steps: usize) -> (GridView, GridData) {
    let view = GridView {
        layout: Default::default(),
        lanes: (0..lanes)
            .map(|lane| GridLaneView {
                label: format!("Lane {lane}"),
                form: LaneForm::Gates,
                kind: None,
            })
            .collect(),
        across,
        steps: steps as u8,
        larger: false,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        scrolls: steps > usize::from(across),
        picker: false,
        under_face: false,
        adds: false,
    };
    let data = GridData {
        lanes: vec![vec![GridCell::new(false, 0.0); drawn]; lanes],
        chords: vec![Vec::new(); lanes],
        ..GridData::default()
    };
    (view, data)
}

/// A shape's box, as uploaded.
fn rect_of(shape: &Shape) -> Rect {
    let [x, y, width, height] = shape.rect();
    Rect::new(Point::new(x, y), Size::new(width, height))
}

/// True for a filled shape: a marker, not an outline.
fn filled(shape: &Shape) -> bool {
    shape.fill()[3] > 0.0
}

/// True for the band of tile colour inside an outline.
fn band(shape: &Shape) -> bool {
    shape.border()
        == Shape::new(
            Rect::new(Point::ORIGIN, Size::new(1.0, 1.0)),
            0.0,
            Color::TRANSPARENT,
            kudelma_style::DARK.surfaces.tile,
            1.0,
        )
        .border()
}

/// The lit marks of `playing` on `view` showing `data` at 100%, scrolled
/// to `first`: the outlines and markers, without their bands.
fn marks_of(view: &GridView, data: &GridData, first: usize, playing: GridPlaying) -> Vec<Shape> {
    let place = GridPlace::new(Point::new(0.0, 0.0), first);
    let mut shapes = shapes(view, data, place, &playing, 1.0, &kudelma_style::DARK).shapes;
    shapes.retain(|shape| !band(shape));
    shapes
}

/// A step past the lane's length has no place; one before or after the
/// columns in view is at that end.
#[test]
fn a_step_falls_in_view_at_an_end_or_nowhere() {
    assert_eq!(place_of(3, 16, 0, 8), Some(Place::Shown(3)));
    assert_eq!(place_of(8, 16, 0, 8), Some(Place::After));
    assert_eq!(place_of(2, 16, 4, 8), Some(Place::Before));
    assert_eq!(place_of(12, 12, 0, 16), None, "past the length");
}

/// Each lane marks its own cell with an outline, and nothing over the
/// lanes: a marker there would not say whose step it marks.
#[test]
fn each_lane_marks_its_own_cell() {
    let (view, data) = grid(2, 8, 8, 8);
    let shapes = marks_of(
        &view,
        &data,
        0,
        GridPlaying {
            steps: vec![Some(0), Some(3)],
            column: false,
        },
    );
    let place = GridPlace::new(Point::new(0.0, 0.0), 0);
    let rings: Vec<Rect> = shapes.iter().filter(|s| !filled(s)).map(rect_of).collect();
    assert_eq!(rings, [view.cell_rect(place, 0, 0), view.cell_rect(place, 1, 3)]);
    assert!(
        !shapes.iter().any(filled),
        "the cell itself shows it, with no marker over the lanes"
    );
    let same = marks_of(
        &view,
        &data,
        0,
        GridPlaying {
            steps: vec![Some(2), Some(2)],
            column: false,
        },
    );
    assert_eq!(same.len(), 2, "an outline each, on the same step too");
}

/// One display for every lane marks the whole column with one outline.
#[test]
fn one_display_marks_the_whole_column() {
    let (view, data) = grid(3, 8, 8, 8);
    let shapes = marks_of(
        &view,
        &data,
        0,
        GridPlaying {
            steps: vec![Some(5); 3],
            column: true,
        },
    );
    let place = GridPlace::new(Point::new(0.0, 0.0), 0);
    let rings: Vec<Rect> = shapes.iter().filter(|s| !filled(s)).map(rect_of).collect();
    let (top, bottom) = (view.cell_rect(place, 0, 5), view.cell_rect(place, 2, 5));
    assert_eq!(rings.len(), 1);
    assert_eq!(rings[0].y, top.y);
    assert_eq!(rings[0].y + rings[0].height, bottom.y + bottom.height);
}

/// A lane too short to draw the step leaves a gap in the column: the
/// outline rings only the lanes that draw it, a run at a time.
#[test]
fn a_short_lane_breaks_the_column() {
    let (view, mut data) = grid(3, 8, 8, 8);
    data.lanes[1].truncate(4);
    let shapes = marks_of(
        &view,
        &data,
        0,
        GridPlaying {
            steps: vec![Some(5); 3],
            column: true,
        },
    );
    let place = GridPlace::new(Point::new(0.0, 0.0), 0);
    let rings: Vec<Rect> = shapes.iter().filter(|s| !filled(s)).map(rect_of).collect();
    assert_eq!(rings, [view.cell_rect(place, 0, 5), view.cell_rect(place, 2, 5)]);
    assert_eq!(runs(&[0, 1, 3]), [(0, 1), (3, 3)]);
}

/// Nothing playing, or a step past the length, draws nothing; a step out
/// of view rings the scrollbar's arrow at that end and nothing in the
/// lanes.
#[test]
fn a_step_out_of_view_rings_the_arrow_at_its_end() {
    let (view, data) = grid(1, 8, 12, 16);
    let none = GridPlaying {
        steps: vec![None],
        column: false,
    };
    assert!(marks_of(&view, &data, 0, none).is_empty());
    let past = GridPlaying {
        steps: vec![Some(13)],
        column: false,
    };
    assert!(marks_of(&view, &data, 0, past).is_empty(), "past the length");
    let scroll = &kudelma_style::DARK.chrome.scroll;
    let ahead = GridPlaying {
        steps: vec![Some(10)],
        column: false,
    };
    let place = GridPlace::new(Point::new(0.0, 0.0), 0);
    let parts = view.bar_parts(place, &data, scroll.width, scroll.min_thumb).unwrap();
    let shapes = marks_of(&view, &data, 0, ahead.clone());
    assert_eq!(shapes.iter().map(rect_of).collect::<Vec<_>>(), [parts.forward]);
    let place = GridPlace::new(Point::new(0.0, 0.0), 4);
    let parts = view.bar_parts(place, &data, scroll.width, scroll.min_thumb).unwrap();
    let behind = GridPlaying {
        steps: vec![Some(1)],
        column: false,
    };
    let shapes = marks_of(&view, &data, 4, behind);
    assert_eq!(shapes.iter().map(rect_of).collect::<Vec<_>>(), [parts.back]);
}

/// The outline keeps its width on screen at any zoom, and a band of tile
/// colour an edge wide lies just inside it, so it touches the tile alone
/// on a filled cell too.
#[test]
fn the_outline_keeps_its_width_on_screen() {
    let (view, data) = grid(1, 8, 8, 8);
    let playing = GridPlaying {
        steps: vec![Some(0)],
        column: false,
    };
    let place = GridPlace::new(Point::new(0.0, 0.0), 0);
    let controls = &kudelma_style::DARK.canvas.controls;
    for px in [1.0, 0.5] {
        let drawn = shapes(&view, &data, place, &playing, px, &kudelma_style::DARK).shapes;
        let (outline, inside) = (&drawn[0], &drawn[1]);
        assert_eq!(outline.border_width(), controls.playing_width * px);
        assert!(band(inside), "{px}");
        assert_eq!(inside.border_width(), controls.edge * px);
        assert_eq!(rect_of(inside), rect_of(outline).expand(-controls.playing_width * px));
    }
}

/// On a ring each lane marks its own step: the outline inside the cell's
/// edge and a strip outside it, so two lanes on different steps each show
/// theirs. One display for every lane marks each ring's cell, not a column.
#[test]
fn each_ring_marks_its_step_with_a_strip_outside_it() {
    let (rows, data) = grid(2, 8, 8, 8);
    let view = GridView {
        layout: crate::GridLayout::Ring,
        ..rows
    };
    let place = GridPlace::new(Point::ORIGIN, 0);
    for (steps, column) in [([2, 5], false), ([3, 3], true)] {
        let playing = GridPlaying {
            steps: steps.map(Some).to_vec(),
            column,
        };
        let marks = shapes(&view, &data, place, &playing, 1.0, &DARK);
        assert!(marks.shapes.is_empty());
        let mut expected = Vec::new();
        // Marks come by step, then by lane.
        for (lane, step) in steps.into_iter().enumerate() {
            let cell = view.sector(Point::ORIGIN, lane, step, DARK.canvas.controls.cell_inset);
            let arcs = ring::playing(cell, 1.0, &DARK);
            let colour = cell.fill(DARK.roles.light_on).colour();
            assert_eq!(arcs.last().unwrap().colour(), colour, "the strip");
            expected.extend(arcs);
        }
        let bytes = |arcs: &[ArcShape]| bytemuck::cast_slice::<_, u8>(arcs).to_vec();
        assert_eq!(bytes(&marks.arcs), bytes(&expected), "{steps:?}");
    }
}

/// In the larger view the marker stands over the step numbers' row, in the
/// block that holds the playing step, and never on a number.
#[test]
fn the_marker_stands_over_the_numbers_in_its_block() {
    let (view, data) = grid(2, 16, 40, 40);
    let view = view.enlarged();
    let place = GridPlace::new(Point::ORIGIN, 0);
    let playing = GridPlaying {
        steps: vec![Some(20), Some(20)],
        column: true,
    };
    let marks = shapes(&view, &data, place, &playing, 1.0, &DARK);
    let [x, y, width, height] = marks.shapes.last().expect("a marker").rect();
    let marker = Rect::new(Point::new(x, y), Size::new(width, height));
    let cell = view.cell_rect(place, 0, 20);
    let number = view.number_at(place.origin, 20);
    assert_eq!(marker.center_x(), cell.center_x());
    assert!(
        marker.y + marker.height <= number.y - 0.5 * crate::GRID,
        "{marker:?} over {number:?}"
    );
    assert!(
        marker.y >= view.cell_rect(place, 1, 4).y + 2.0 * crate::GRID,
        "under the block above"
    );
}

/// A playing key has the outline on its own edge and a strip joined to it on
/// its outer side: over an upper key, and under a lower one.
#[test]
fn a_playing_key_has_a_strip_on_its_outer_side() {
    let (mut view, data) = grid(1, 12, 12, 12);
    view.layout = crate::GridLayout::Keys;
    view.notes = crate::NoteSet::Rooted;
    let place = GridPlace::new(Point::ORIGIN, 0);
    let controls = &DARK.canvas.controls;
    for (key, upper) in [(0, false), (1, true), (4, false), (10, true)] {
        let playing = GridPlaying {
            steps: vec![Some(key)],
            column: false,
        };
        let marks = shapes(&view, &data, place, &playing, 1.0, &DARK);
        let [line, _, strip] = &marks.shapes[..] else {
            panic!("an outline, its band, and a strip: {}", marks.shapes.len());
        };
        let drawn = view.cell_rect(place, 0, key).expand(-controls.cell_inset);
        assert_eq!(rect_of(line), drawn);
        let strip = rect_of(strip);
        let (top, bottom) = (strip.y, strip.y + strip.height);
        if upper {
            assert_eq!(top, drawn.y - controls.cell_strip);
            assert!(bottom > drawn.y, "joined to the outline");
        } else {
            assert_eq!(bottom, drawn.y + drawn.height + controls.cell_strip);
            assert!(top < drawn.y + drawn.height, "joined to the outline");
        }
    }
}

/// In blocks a playing note has the outline and the strip under its cell as
/// on the tile, and no marker in the gap over it, where the root's bar of
/// the note above stands.
#[test]
fn a_playing_note_in_blocks_has_a_strip_under_it() {
    let (mut view, data) = grid(1, 53, 53, 53);
    view.notes = crate::NoteSet::Rooted;
    let view = view.enlarged();
    assert_eq!(view.layout, crate::GridLayout::Rows);
    let place = GridPlace::new(Point::ORIGIN, 0);
    let controls = &DARK.canvas.controls;
    for note in [4, 20, 52] {
        let playing = GridPlaying {
            steps: vec![Some(note)],
            column: false,
        };
        let marks = shapes(&view, &data, place, &playing, 1.0, &DARK);
        let [line, _, strip] = &marks.shapes[..] else {
            panic!("an outline, its band, and a strip: {}", marks.shapes.len());
        };
        let drawn = view.cell_rect(place, 0, note).expand(-controls.cell_inset);
        assert_eq!(rect_of(line), drawn);
        let strip = rect_of(strip);
        assert_eq!(strip.y + strip.height, drawn.y + drawn.height + controls.cell_strip);
        assert!(controls.cell_strip < controls.root_bar_gap, "clear of the root's bar");
        let room = view.larger_size().expect("larger");
        assert!(strip.y + strip.height <= room.height, "inside the grid");
    }
}
