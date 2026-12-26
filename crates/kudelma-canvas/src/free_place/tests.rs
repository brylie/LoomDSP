use super::*;

/// A rectangle in grid steps.
fn tile(x: f32, y: f32, width: f32, height: f32) -> Rect {
    Rect::new(Point::new(x * GRID, y * GRID), Size::new(width * GRID, height * GRID))
}

/// A place in grid steps.
fn at(x: f32, y: f32) -> Point {
    Point::new(x * GRID, y * GRID)
}

/// A free wish is kept, and a place exactly one step from a neighbour is
/// free, while one nearer is not.
#[test]
fn one_step_away_is_free_and_nearer_is_not() {
    let other = [tile(0.0, 0.0, 4.0, 4.0)];
    let moved = |x, y| [tile(x, y, 2.0, 2.0)];
    assert!(is_free(&moved(5.0, 0.0), &other));
    assert!(!is_free(&moved(4.0, 0.0), &other), "they touch");
    assert!(!is_free(&moved(3.0, 3.0), &other), "they overlap");
    assert_eq!(nearest_free(&moved(5.0, 0.0), &other, at(5.0, 0.0), None), at(5.0, 0.0));
    assert_eq!(nearest_free(&moved(4.0, 1.0), &other, at(4.0, 1.0), None), at(5.0, 1.0));
}

/// Of places that are as near, the higher one is taken, then the one
/// further left.
#[test]
fn a_tie_goes_up_then_left() {
    let other = [tile(0.0, 0.0, 2.0, 2.0)];
    let group = [tile(0.0, 0.0, 2.0, 2.0)];
    assert_eq!(nearest_free(&group, &other, at(0.0, 0.0), None), at(0.0, -3.0));
    // A wall over and under leaves left and right.
    let walls = [other[0], tile(-50.0, -9.0, 100.0, 8.0), tile(-50.0, 3.0, 100.0, 8.0)];
    assert_eq!(nearest_free(&group, &walls, at(0.0, 0.0), None), at(-3.0, 0.0));
}

/// A tile that stands between two tiles of a group is in nobody's way, and
/// the group keeps its arrangement.
#[test]
fn a_group_is_tested_tile_by_tile() {
    let group = [tile(0.0, 0.0, 2.0, 2.0), tile(10.0, 0.0, 2.0, 2.0)];
    let between = [tile(4.0, 0.0, 2.0, 2.0)];
    assert_eq!(nearest_free(&group, &between, at(1.0, 0.0), None), at(1.0, 0.0));
    // One step more and the left tile is too near.
    assert_eq!(nearest_free(&group, &between, at(2.0, 0.0), None), at(1.0, 0.0));
}

/// With a view, a place that shows the whole group comes before a nearer
/// one outside; with no such place, the nearest anywhere is taken.
#[test]
fn a_view_comes_first() {
    let view = tile(0.0, 0.0, 10.0, 4.0);
    let group = [tile(0.0, 0.0, 2.0, 2.0)];
    let other = [tile(0.0, 0.0, 6.0, 4.0)];
    let wished = at(3.0, 0.0);
    assert_eq!(nearest_free(&group, &other, wished, None), at(3.0, -3.0));
    assert_eq!(nearest_free(&group, &other, wished, Some(view)), at(7.0, 0.0));
    assert_eq!(nearest_free(&group, &[view], wished, Some(view)), at(3.0, -3.0));
}

/// The search gives the same place as trying every one, for many crowded
/// levels, with tiles on the grid and off it.
#[test]
fn the_nearest_place_is_the_nearest_of_all() {
    let mut seed = 7_u32;
    let mut next = |below: u32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((seed >> 8) % below) as f32
    };
    for round in 0..300 {
        let off = if round % 3 == 0 { 0.25 } else { 0.0 };
        let mut tiles = |count: usize, spread: u32, off: f32| -> Vec<Rect> {
            (0..count)
                .map(|_| tile(next(spread) + off, next(spread) - off, next(5) + 1.0, next(5) + 1.0))
                .collect()
        };
        let others = tiles(12, 18, off);
        let group = tiles(1 + round % 3, 8, 0.0);
        let corner = group_bounds(&group).unwrap().position();
        let wished = at(6.5, 7.0);
        let mut best: Option<(f32, i32, i32)> = None;
        for y in -40..60 {
            for x in -40..60 {
                let place = at(x as f32, y as f32);
                let by = place - corner;
                let moved: Vec<Rect> = group.iter().map(|r| Rect::new(r.position() + by, r.size())).collect();
                let far = (x as f32 - 6.5).powi(2) + (y as f32 - 7.0).powi(2);
                if best.is_none_or(|(b, ..)| far < b) && is_free(&moved, &others) {
                    best = Some((far, y, x));
                }
            }
        }
        let (_, y, x) = best.unwrap();
        assert_eq!(
            nearest_free(&group, &others, wished, None),
            at(x as f32, y as f32),
            "round {round}"
        );
    }
}

/// A step into a neighbour goes on past it, and past the next one when the
/// gap between them is too small. A step to a free place stays one step.
#[test]
fn a_step_goes_on_to_the_next_free_place() {
    let group = [tile(0.0, 0.0, 2.0, 2.0)];
    let others = [tile(3.0, 0.0, 2.0, 2.0), tile(7.0, 0.0, 2.0, 2.0)];
    let by = |x, y| Vector::new(x * GRID, y * GRID);
    assert_eq!(next_free(&group, &others, by(1.0, 0.0)), by(10.0, 0.0));
    assert_eq!(next_free(&group, &others, by(-1.0, 0.0)), by(-1.0, 0.0));
    assert_eq!(next_free(&group, &others, by(0.0, 10.0)), by(0.0, 10.0));
    let above = [tile(0.0, -3.0, 2.0, 2.0)];
    assert_eq!(next_free(&group, &above, by(0.0, -1.0)), by(0.0, -6.0));
    // A long step that lands on a tile goes on; one that clears it does not.
    assert_eq!(next_free(&group, &others[..1], by(4.0, 0.0)), by(6.0, 0.0));
    assert_eq!(next_free(&group, &others[..1], by(10.0, 0.0)), by(10.0, 0.0));
}

/// A tile that is off the grid still moves by whole steps.
#[test]
fn a_tile_off_the_grid_moves_by_whole_steps() {
    let group = [tile(0.3, 0.0, 2.0, 2.0)];
    let others = [tile(3.0, 0.0, 2.0, 2.0)];
    let to = next_free(&group, &others, Vector::new(GRID, 0.0));
    assert_eq!(to, Vector::new(6.0 * GRID, 0.0));
}

/// Growth stops one step before a neighbour, on the side that loses least.
/// Getting smaller is never held back.
#[test]
fn growth_stops_one_step_before_a_neighbour() {
    let own = tile(0.0, 0.0, 4.0, 4.0);
    let size = |w: f32, h: f32| Size::new(w * GRID, h * GRID);
    let right = tile(8.0, 0.0, 4.0, 4.0);
    assert_eq!(free_size(own, size(10.0, 4.0), &[right]), size(7.0, 4.0));
    let below = tile(0.0, 6.0, 4.0, 4.0);
    assert_eq!(free_size(own, size(10.0, 10.0), &[right, below]), size(7.0, 5.0));
    // A tile at the corner stops one side only.
    let corner = tile(6.0, 9.0, 4.0, 4.0);
    assert_eq!(free_size(own, size(9.0, 9.0), &[corner]), size(9.0, 8.0));
    assert_eq!(free_size(own, size(2.0, 2.0), &[right, below]), size(2.0, 2.0));
    assert_eq!(free_size(own, size(2.0, 9.0), &[below]), size(2.0, 5.0));
}

/// A gap that is already too small stays as it is, and a neighbour that the
/// tile covers already does not hold it back.
#[test]
fn growth_beside_a_tile_that_is_already_too_near() {
    let own = tile(0.0, 0.0, 4.0, 4.0);
    let size = |w: f32, h: f32| Size::new(w * GRID, h * GRID);
    let touches = tile(4.0, 0.0, 4.0, 4.0);
    assert_eq!(free_size(own, size(6.0, 6.0), &[touches]), size(4.0, 6.0));
    let covered = tile(2.0, 2.0, 4.0, 4.0);
    assert_eq!(free_size(own, size(6.0, 6.0), &[covered]), size(6.0, 6.0));
}

/// Far from the origin, and at places no file should hold, the search ends.
#[test]
fn far_and_broken_places_still_end() {
    let group = [tile(0.0, 0.0, 2.0, 2.0)];
    for far in [1.0e9, 1.0e30, f32::INFINITY, f32::NAN] {
        let other = [Rect::new(Point::new(far, far), Size::new(100.0, 100.0))];
        let _ = nearest_free(&group, &other, Point::new(far, far), None);
        let _ = next_free(&group, &other, Vector::new(GRID, 0.0));
        let _ = free_size(group[0], Size::new(400.0, 400.0), &other);
    }
}

/// A pair that was nearer than one step keeps the gap it had: a tile slides
/// along a neighbour it touches, and away from it, and only a place nearer
/// than before is not free. Every other tile still needs a whole step.
#[test]
fn a_near_pair_keeps_its_gap() {
    let by = |x, y| Vector::new(x * GRID, y * GRID);
    let group = [tile(0.0, 0.0, 4.0, 4.0)];
    let touching = tile(4.0, 0.0, 4.0, 12.0);
    for step in [by(0.0, 1.0), by(0.0, -1.0), by(-1.0, 0.0)] {
        assert_eq!(next_free(&group, &[touching], step), step);
        assert_eq!(free_move(&group, &[touching], step), step);
    }
    assert_eq!(next_free(&group, &[touching], by(1.0, 0.0)), by(8.0, 0.0));
    let half = tile(4.5, 0.0, 4.0, 4.0);
    assert_eq!(next_free(&group, &[half], by(0.0, 1.0)), by(0.0, 1.0));
    assert_eq!(next_free(&group, &[half], by(1.0, 0.0)), by(9.0, 0.0));
    let below = tile(0.0, 6.0, 3.0, 3.0);
    assert_eq!(
        next_free(&group, &[touching, below], by(0.0, 2.0)),
        by(0.0, 10.0),
        "the other tile needs its step"
    );
    // A pair that overlaps is no near pair: it needs the whole step.
    let covered = tile(3.0, 0.0, 4.0, 4.0);
    assert_eq!(free_move(&group, &[covered], by(-1.0, 0.0)), by(-2.0, 0.0));
}

/// A tile that grew stays where it clears its neighbours, keeps an old small
/// gap, and else goes to the nearest free place.
#[test]
fn growth_moves_only_a_tile_that_is_in_the_way() {
    let before = tile(0.0, 0.0, 4.0, 4.0);
    let below = tile(0.0, 8.0, 4.0, 4.0);
    let after = |height| tile(0.0, 0.0, 4.0, height);
    assert_eq!(free_growth(before, after(7.0), &[below]), Vector::ZERO);
    assert_eq!(
        free_growth(before, after(8.0), &[below]),
        Vector::new(0.0, -GRID),
        "the nearest place is one step up"
    );
    let beside = tile(4.0, 0.0, 4.0, 4.0);
    assert_eq!(free_growth(before, after(7.0), &[beside]), Vector::ZERO);
}
