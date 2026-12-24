//! Tests of the tightened layout (zoom-to-icons.md, rules 1 to 3).

use super::{Room, Tight};
use kudelma_ui_core::{Point, Rect, Size};

/// The canvas's normal gaps, as `kudelma-style`'s tile module has them.
const ROOM: Room = Room {
    column_gap: 60.0,
    row_gap: 30.0,
};

/// A tile of 200 by 100 at `x`, `y`.
fn tile(x: f32, y: f32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(200.0, 100.0))
}

/// A chain of three tiles far apart in a row closes up to three columns
/// next to each other in one row, keeping its order.
#[test]
fn a_row_closes_up_in_order() {
    let rects = [tile(0.0, 0.0), tile(400.0, 0.0), tile(800.0, 0.0)];
    let tight = Tight::new(&rects, &[(0, 1), (1, 2)], ROOM);
    assert_eq!(tight.columns, vec![0, 1, 2]);
    assert_eq!(tight.rows, vec![0, 0, 0]);
}

/// Two tiles one above the other with no cable share a column, and take
/// two rows in their order.
#[test]
fn a_stack_shares_a_column() {
    let rects = [tile(0.0, 300.0), tile(10.0, 0.0)];
    let tight = Tight::new(&rects, &[], ROOM);
    assert_eq!(tight.columns, vec![0, 0]);
    assert_eq!(tight.rows, vec![1, 0]);
}

/// A cable between two tiles of one stack puts them in two columns, so the
/// line is never hidden between two icons of one column (rule 2).
#[test]
fn a_cable_splits_a_stack() {
    let rects = [tile(0.0, 0.0), tile(20.0, 300.0)];
    let tight = Tight::new(&rects, &[(0, 1)], ROOM);
    assert_eq!(tight.columns, vec![0, 1]);
}

/// Two tiles at the same place take two rows, the lower ID first (rule 3).
#[test]
fn equal_places_go_by_id() {
    let rects = [tile(50.0, 50.0), tile(50.0, 50.0)];
    let tight = Tight::new(&rects, &[], ROOM);
    assert_eq!(tight.columns, vec![0, 0]);
    assert_eq!(tight.rows, vec![0, 1]);
}

/// Rule 1 holds for every pair: a tile left of another is never right of it,
/// and one above another is never below it.
#[test]
fn the_players_order_is_kept() {
    let rects = [
        tile(0.0, 0.0),
        tile(260.0, 40.0),
        tile(30.0, 200.0),
        tile(700.0, 500.0),
        tile(300.0, 180.0),
        tile(520.0, 0.0),
    ];
    let pairs = [(0, 1), (1, 5), (2, 4), (4, 3)];
    let tight = Tight::new(&rects, &pairs, ROOM);
    for a in 0..rects.len() {
        for b in 0..rects.len() {
            if rects[a].x < rects[b].x {
                assert!(tight.columns[a] <= tight.columns[b], "{a} left of {b}");
            }
            if rects[a].y < rects[b].y {
                assert!(tight.rows[a] <= tight.rows[b], "{a} above {b}");
            }
        }
    }
}

/// Two groups far apart keep one small gap between them, and only one,
/// however far apart they were.
#[test]
fn groups_that_stand_apart_keep_one_small_gap() {
    let near = [tile(0.0, 0.0), tile(260.0, 0.0), tile(520.0, 0.0)];
    let far = [tile(0.0, 0.0), tile(260.0, 0.0), tile(3000.0, 0.0)];
    let farther = [tile(0.0, 0.0), tile(260.0, 0.0), tile(9000.0, 0.0)];
    let pairs = [(0, 1), (1, 2)];
    assert_eq!(Tight::new(&near, &pairs, ROOM).apart_columns, vec![0, 0, 0]);
    assert_eq!(Tight::new(&far, &pairs, ROOM).apart_columns, vec![0, 0, 1]);
    assert_eq!(Tight::new(&farther, &pairs, ROOM).apart_columns, vec![0, 0, 1]);
}

/// The same tiles always give the same layout.
#[test]
fn the_layout_is_the_same_each_time() {
    let rects = [tile(10.0, 0.0), tile(10.0, 0.0), tile(300.0, 200.0), tile(-40.0, 90.0)];
    let pairs = [(3, 0), (0, 2), (1, 2)];
    assert_eq!(Tight::new(&rects, &pairs, ROOM), Tight::new(&rects, &pairs, ROOM));
}

/// Two tiles at the same place joined by a cable take two columns, so the
/// cable runs forward and is never drawn as a loop back (rule 2).
#[test]
fn joined_tiles_at_one_place_take_two_columns() {
    let rects = [tile(0.0, 0.0), tile(0.0, 0.0)];
    let tight = Tight::new(&rects, &[(0, 1)], ROOM);
    assert_eq!(tight.columns, vec![0, 1]);
}
