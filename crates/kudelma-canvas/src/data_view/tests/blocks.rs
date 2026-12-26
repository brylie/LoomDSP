//! Tests for a step grid's larger view: its blocks of 16 steps, its step
//! numbers, and the expand mark on a tile
//! (panel-widgets.md, Step grid, In the larger view).

use super::*;

/// A tile's grid of `lanes` gate lanes whose slot holds `steps`.
fn on_a_tile(lanes: usize, steps: u8) -> GridView {
    GridView {
        layout: GridLayout::Rows,
        lanes: (0..lanes).map(|_| lane("Gate", LaneForm::Gates)).collect(),
        across: steps.min(16),
        steps,
        larger: false,
        notes: crate::NoteSet::No,
        names: crate::data_view::LABEL_UNITS,
        scrolls: steps > 16,
        picker: false,
        under_face: false,
        adds: false,
    }
}

/// `steps` empty cells in each of `lanes` lanes.
fn data(lanes: usize, steps: usize) -> GridData {
    GridData {
        lanes: vec![vec![GridCell::new(false, 0.0); steps]; lanes],
        ..GridData::default()
    }
}

/// Four lanes of 64 steps are four blocks. A slot of 20 ends in a short block.
#[test]
fn a_long_grid_wraps_into_blocks_of_16() {
    let long = on_a_tile(4, 64).enlarged();
    assert_eq!((long.columns(), long.blocks()), (16, 4));
    let short = on_a_tile(2, 20).enlarged();
    assert_eq!((short.columns(), short.blocks()), (16, 2));
    assert_eq!(on_a_tile(2, 16).enlarged().blocks(), 1);
    assert_eq!(on_a_tile(4, 64).blocks(), 1, "a tile never wraps");
    assert_eq!(on_a_tile(4, 64).larger_size(), None);
}

/// Each cell is found where it is drawn, in every block, and none is found
/// between blocks or past a short block's end.
#[test]
fn each_cell_is_found_in_its_block() {
    let view = on_a_tile(3, 40).enlarged();
    let cells = data(3, 40);
    let place = GridPlace::new(Point::new(30.0, 45.0), 0);
    for lane in 0..3 {
        for step in 0..40 {
            let at = view.cell_rect(place, lane, step).center();
            assert_eq!(view.cell_at(place, &cells, at), Some((lane, step)));
        }
    }
    let last = view.cell_rect(place, 2, 39);
    let beside = Point::new(last.center_x() + 30.0, last.center_y());
    assert_eq!(view.cell_at(place, &cells, beside), None);
    let first = view.cell_rect(place, 2, 0);
    let between = Point::new(first.center_x(), first.y + first.height + 4.0);
    assert_eq!(view.cell_at(place, &cells, between), None);
    let (origin, name) = (place.origin, view.name_rect(place.origin, 1, 2));
    assert_eq!(view.name_at(origin, name.center()), Some((1, 2)));
}

/// A drag along a lane stays in the block it began in, at both ends.
#[test]
fn a_drag_stays_in_its_block() {
    let view = on_a_tile(1, 40).enlarged();
    let cells = data(1, 40);
    let place = GridPlace::new(Point::ORIGIN, 0);
    let along = |from, x| view.step_along(place, &cells, (0, from), Point::new(x, 0.0));
    assert_eq!(along(20, -500.0), Some(16));
    assert_eq!(along(20, 5000.0), Some(31));
    assert_eq!(along(36, 5000.0), Some(39), "the short block ends at the slot");
    let inside = view.cell_rect(place, 0, 18).center();
    assert_eq!(along(20, inside.x), Some(18));
}

/// A value's height is read in the block its step is in.
#[test]
fn a_value_reads_its_own_block() {
    let view = on_a_tile(2, 64).enlarged();
    let place = GridPlace::new(Point::ORIGIN, 0);
    let cell = view.cell_rect(place, 1, 50);
    let inset = DARK.canvas.controls.cell_inset;
    assert_eq!(view.value_at(place, (1, 50), cell.y + inset, inset), 1.0);
    assert_eq!(view.value_at(place, (1, 50), cell.y + cell.height - inset, inset), 0.0);
}

/// Each step's number is over its column, in its block's own row, and
/// round the outermost ring of a ring grid, inside its square.
#[test]
fn each_step_has_its_number_outside_the_cells() {
    let view = on_a_tile(2, 40).enlarged();
    let cells = data(2, 40);
    let place = GridPlace::new(Point::ORIGIN, 0);
    for step in 0..40 {
        let at = view.number_at(place.origin, step);
        let cell = view.cell_rect(place, 0, step);
        assert_eq!((at.x, at.y), (cell.center_x(), cell.y - 0.5 * GRID));
        assert_eq!(view.cell_at(place, &cells, at), None);
    }
    let ring = GridView {
        layout: GridLayout::Ring,
        ..on_a_tile(3, 16)
    }
    .enlarged();
    let size = ring.larger_size().unwrap();
    let numbers: Vec<Point> = (0..16).map(|step| ring.number_at(place.origin, step)).collect();
    for (step, at) in numbers.iter().enumerate() {
        let half = GRID * 0.5;
        let square = Rect::new(Point::ORIGIN, size);
        assert!(square.contains(Point::new(at.x - half, at.y - half)), "{step}");
        assert!(square.contains(Point::new(at.x + half, at.y + half)), "{step}");
        assert_eq!(ring.cell_at(place, &data(3, 16), *at), None);
        let next = numbers[(step + 1) % 16];
        assert!((next.x - at.x).hypot(next.y - at.y) >= GRID);
    }
}

/// The expand mark is at the right end of the caption row of one lane and of
/// the row over several, and in a ring's corner; its press area reaches no
/// cell, and the larger view has none.
#[test]
fn the_expand_mark_stands_clear_of_the_cells() {
    let ring = GridView {
        layout: GridLayout::Ring,
        ..on_a_tile(3, 16)
    };
    for view in [on_a_tile(1, 16), on_a_tile(4, 64), ring] {
        let lanes = view.lanes.len();
        let (width, height) = view.size();
        let rect = Rect::new(
            Point::new(15.0, 30.0),
            Size::new(f32::from(width) * GRID, f32::from(height) * GRID),
        );
        let cells = data(lanes, 16);
        let place = GridPlace::new(rect.position(), 0);
        let mark = view.expand(rect, 12.0).expect("a tile's grid has a mark");
        assert!(mark.x >= rect.x && mark.x + mark.width <= rect.x + rect.width);
        assert!(mark.y >= rect.y && mark.y + mark.height <= rect.y + rect.height);
        assert_eq!(mark.x + mark.width, rect.x + rect.width, "at the right end");
        let target = view.expand_target(rect, &DARK).unwrap();
        let high = if lanes == 4 { 24.0 } else { 32.0 };
        assert_eq!((target.width, target.height), (32.0, high));
        for x in 0..16 {
            for y in 0..(high as usize / 2) {
                let at = Point::new(target.x + 2.0 * x as f32, target.y + 2.0 * y as f32);
                let hit = view.cell_at(place, &cells, at);
                assert!(hit.is_none() || lanes == 1, "{lanes} lanes, {hit:?}");
            }
        }
        assert_eq!(view.enlarged().expand(rect, 12.0), None);
    }
}

/// The names column widens to the longest name and no farther. A name too
/// long for the room is cut with "…", and the grid keeps inside the room.
#[test]
fn a_name_too_long_for_the_larger_view_is_cut() {
    let named = |label: &str, room: f32| {
        let mut view = on_a_tile(2, 64).enlarged();
        view.lanes[1].label = label.into();
        let view = view.with_whole_names(room);
        let width = view.larger_size().expect("a larger grid").width;
        assert!(width <= room, "{width} in {room}");
        (view.names, view.lane_name(1).into_owned())
    };
    let (units, shown) = named("Closed hat", 1000.0);
    assert!(units > LABEL_UNITS && units < 8, "{units}");
    assert_eq!(shown, "Closed hat");
    let (_, shown) = named("The second closed hat, played with the other hand", 800.0);
    assert!(shown.ends_with('…') && shown.len() > 10, "{shown}");
}
