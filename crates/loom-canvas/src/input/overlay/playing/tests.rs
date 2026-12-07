//! Tests for the playing step's marks: where a step falls, the outlines
//! and markers it draws, the column, and the scrollbar's arrows.

use super::*;
use crate::data_view::{GridCell, GridLaneView, LaneForm};

/// A grid of `lanes` gate lanes, `across` steps wide, each drawing
/// `drawn` steps of a slot of `steps`.
fn grid(lanes: usize, across: u8, drawn: usize, steps: usize) -> (GridView, GridData) {
    let view = GridView {
        lanes: (0..lanes)
            .map(|lane| GridLaneView {
                label: format!("Lane {lane}"),
                form: LaneForm::Gates,
            })
            .collect(),
        across,
        scrolls: steps > usize::from(across),
        picker: false,
    };
    let data = GridData {
        lanes: vec![vec![GridCell::new(false, 0.0); drawn]; lanes],
        steps: vec![steps; lanes],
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
            loom_style::DARK.surfaces.tile,
            1.0,
        )
        .border()
}

/// The lit marks of `playing` on `view` showing `data` at 100%, scrolled
/// to `first`: the outlines and markers, without their bands.
fn marks_of(view: &GridView, data: &GridData, first: usize, playing: GridPlaying) -> Vec<Shape> {
    let place = GridPlace::new(Point::new(0.0, 0.0), first);
    let mut shapes = shapes(view, data, place, &playing, 1.0, &loom_style::DARK);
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

/// Each lane marks its own cell: an outline on the cell and a filled
/// marker above its column, one marker for lanes on the same step.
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
    let markers: Vec<Rect> = shapes.iter().filter(|s| filled(s)).map(rect_of).collect();
    assert_eq!(markers.len(), 2);
    for (marker, step) in markers.iter().zip([0, 3]) {
        let cell = view.cell_rect(place, 0, step);
        assert_eq!(marker.center_x(), cell.center_x(), "over its column");
        assert!(marker.y + marker.height <= cell.y, "above the lanes");
        assert!(marker.y >= 0.0, "inside the marker row");
    }
    let same = marks_of(
        &view,
        &data,
        0,
        GridPlaying {
            steps: vec![Some(2), Some(2)],
            column: false,
        },
    );
    assert_eq!(same.iter().filter(|s| filled(s)).count(), 1, "one marker a column");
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
    let scroll = &loom_style::DARK.chrome.scroll;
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
    let controls = &loom_style::DARK.canvas.controls;
    for px in [1.0, 0.5] {
        let drawn = shapes(&view, &data, place, &playing, px, &loom_style::DARK);
        let (outline, inside) = (&drawn[0], &drawn[1]);
        assert_eq!(outline.border_width(), controls.playing_width * px);
        assert!(band(inside), "{px}");
        assert_eq!(inside.border_width(), controls.edge * px);
        assert_eq!(rect_of(inside), rect_of(outline).expand(-controls.playing_width * px));
    }
}
