//! Where a tile may stand: the one home of the rule that no edit leaves one
//! tile on another (free-places.md).
//!
//! Plain functions of rectangles, with no scene and no UI state, so an add,
//! a paste, a drag, and an arrow key all give the same answer. Each takes
//! the tiles that move and the others, and gives back the free place.
//!
//! A place is free when at least one grid step is left between every tile
//! that moves and every other tile, so the port jacks stay clear. A group is
//! tested tile by tile, not by the box around it, so a tile that stands
//! between two tiles of the group is in nobody's way.
//!
//! Old patches hold tiles that are nearer than that. An edit of a tile that
//! is already there ([`free_move`], [`next_free`], [`free_growth`]) keeps
//! such a pair at the gap it had, so the tile does not jump away from a
//! neighbour it always stood beside.

use crate::scene::GRID;
use kudelma_ui_core::{Point, Rect, Size, Vector};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Places a hair past a grid line count as on it, so a sum of floats never
/// costs a whole step.
const HAIR: f64 = 1e-3;

/// The room between two tiles: the wider of the gaps on the two axes. Below
/// zero when one covers a part of the other.
fn gap(a: Rect, b: Rect) -> f32 {
    let across = (b.x - (a.x + a.width)).max(a.x - (b.x + b.width));
    let down = (b.y - (a.y + a.height)).max(a.y - (b.y + b.height));
    across.max(down)
}

/// The room a tile must leave to another: one grid step, or the gap they
/// had `before` when that was smaller and neither covered the other.
fn needed(before: Option<Rect>, other: Rect) -> f32 {
    let had = before.map_or(GRID, |tile| gap(tile, other));
    if had < -(HAIR as f32) * GRID {
        GRID
    } else {
        had.clamp(0.0, GRID)
    }
}

/// The grid places of the group that one pair of tiles takes: a tile of the
/// group and another tile. Counted in grid steps, both ends included.
#[derive(Debug, Clone, Copy)]
struct Taken {
    left: i64,
    right: i64,
    top: i64,
    bottom: i64,
}

/// The first and last grid step where a tile `size` long at `offset` in its
/// group is nearer than `room` to another from `from`, `length` long.
fn steps(from: f32, length: f32, offset: f32, size: f32, room: f32) -> (i64, i64) {
    let grid = f64::from(GRID);
    let (from, offset, room) = (f64::from(from), f64::from(offset), f64::from(room));
    let low = (from - f64::from(size) - offset - room) / grid;
    let high = (from + f64::from(length) - offset + room) / grid;
    // Exactly the room needed is free, so the ends themselves are left out.
    let (first, last) = ((low + HAIR).floor(), (high - HAIR).ceil());
    ((first as i64).saturating_add(1), (last as i64).saturating_sub(1))
}

/// What the `others` take from a group whose place is counted from `origin`.
/// `before` is where the tiles of the group stood, in the same order, and is
/// empty for new tiles.
fn taken(group: &[Rect], before: &[Rect], others: &[Rect], origin: Point) -> Vec<Taken> {
    let mut taken = Vec::new();
    for (i, tile) in group.iter().enumerate() {
        for other in others {
            let room = needed(before.get(i).copied(), *other);
            let (left, right) = steps(other.x, other.width, tile.x - origin.x, tile.width, room);
            let (top, bottom) = steps(other.y, other.height, tile.y - origin.y, tile.height, room);
            if left <= right && top <= bottom {
                taken.push(Taken {
                    left,
                    right,
                    top,
                    bottom,
                });
            }
        }
    }
    taken
}

/// The box around the tiles of a group.
pub fn group_bounds(group: &[Rect]) -> Option<Rect> {
    group.iter().copied().reduce(Rect::union)
}

/// True when at least one grid step is left between every tile of `group`
/// and every one of the `others`.
pub fn is_free(group: &[Rect], others: &[Rect]) -> bool {
    is_free_from(group, &[], others)
}

/// [`is_free`] for tiles that stood at `before`.
fn is_free_from(group: &[Rect], before: &[Rect], others: &[Rect]) -> bool {
    let hair = HAIR as f32 * GRID;
    group.iter().enumerate().all(|(i, tile)| {
        let before = before.get(i).copied();
        others
            .iter()
            .all(|other| gap(*tile, *other) >= needed(before, *other) - hair)
    })
}

/// The nearest free grid point to `wished` for the top-left corner of the
/// box around `group`, by straight-line distance. Of two that are as near,
/// the higher one, then the one further left. The tiles of the group keep
/// their places relative to each other.
///
/// With a `view`, a place that shows the whole group inside it comes first,
/// and a place outside is taken only when it has none.
pub fn nearest_free(group: &[Rect], others: &[Rect], wished: Point, view: Option<Rect>) -> Point {
    nearest_free_from(group, &[], others, wished, view)
}

/// How far the tiles that stand at `start` go when they are moved by `by`:
/// `by` itself when that place is free, or to the free place nearest to it.
pub fn free_move(start: &[Rect], others: &[Rect], by: Vector) -> Vector {
    let moved: Vec<Rect> = start
        .iter()
        .map(|tile| Rect::new(tile.position() + by, tile.size()))
        .collect();
    let (Some(from), Some(over)) = (group_bounds(start), group_bounds(&moved)) else {
        return by;
    };
    if is_free_from(&moved, start, others) {
        return by;
    }
    nearest_free_from(&moved, start, others, over.position(), None) - from.position()
}

/// How far a tile that grew from `before` to `after` on its own place goes:
/// nowhere when it still clears the `others`, or to the nearest free place.
pub fn free_growth(before: Rect, after: Rect, others: &[Rect]) -> Vector {
    if is_free_from(&[after], &[before], others) {
        return Vector::ZERO;
    }
    nearest_free_from(&[after], &[before], others, after.position(), None) - after.position()
}

/// [`nearest_free`] for tiles that stood at `before`.
fn nearest_free_from(group: &[Rect], before: &[Rect], others: &[Rect], wished: Point, view: Option<Rect>) -> Point {
    let Some(bounds) = group_bounds(group) else {
        return wished;
    };
    let grid = f64::from(GRID);
    let wish = (f64::from(wished.x) / grid, f64::from(wished.y) / grid);
    let taken = taken(group, before, others, bounds.position());
    let inside = view.map(|view| {
        let up = |v: f32| (f64::from(v) / grid).ceil() as i64;
        let down = |v: f32| (f64::from(v) / grid).floor() as i64;
        Taken {
            left: up(view.x),
            right: down(view.x + view.width - bounds.width),
            top: up(view.y),
            bottom: down(view.y + view.height - bounds.height),
        }
    });
    let everywhere = Taken {
        left: i64::MIN,
        right: i64::MAX,
        top: i64::MIN,
        bottom: i64::MAX,
    };
    let (x, y) = inside
        .and_then(|area| search(&taken, wish, area))
        .or_else(|| search(&taken, wish, everywhere))
        .unwrap_or((near(wish.0), near(wish.1)));
    Point::new((x as f64 * grid) as f32, (y as f64 * grid) as f32)
}

/// The grid step nearest `v`, and the earlier of two as near.
fn near(v: f64) -> i64 {
    (v - 0.5).ceil() as i64
}

/// The free step nearest `wish` inside `area`. Between two edges of what is
/// taken the same columns are free, so only the rows at an edge, and the one
/// nearest the wish, need a look: the nearest rows first, until a row is
/// further than the best place found.
fn search(taken: &[Taken], wish: (f64, f64), area: Taken) -> Option<(i64, i64)> {
    if area.left > area.right || area.top > area.bottom {
        return None;
    }
    let far = |y: i64| (y as f64 - wish.1).powi(2);
    let mut rows: BinaryHeap<Reverse<Row>> = taken
        .iter()
        .flat_map(|t| [t.top.saturating_sub(1), t.bottom.saturating_add(1)])
        .filter(|y| (area.top..=area.bottom).contains(y))
        .chain([near(wish.1).clamp(area.top, area.bottom)])
        .map(|y| Reverse(Row { far: far(y), y }))
        .collect();
    let mut best: Option<(f64, i64, i64)> = None;
    let mut last = None;
    while let Some(Reverse(Row { far, y })) = rows.pop() {
        if best.is_some_and(|(distance, ..)| far > distance) {
            break;
        }
        if last.replace(y) == Some(y) {
            continue;
        }
        let Some(x) = nearest_in_row(taken, wish.0, y, area) else {
            continue;
        };
        let distance = far + (x as f64 - wish.0).powi(2);
        if best.is_none_or(|(d, top, _)| distance < d || (distance == d && y < top)) {
            best = Some((distance, y, x));
        }
    }
    best.map(|(_, y, x)| (x, y))
}

/// A row to look at, the nearest one first and the higher of two as near.
#[derive(Debug, PartialEq)]
struct Row {
    far: f64,
    y: i64,
}

impl Eq for Row {}

impl PartialOrd for Row {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Row {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.far.total_cmp(&other.far).then(self.y.cmp(&other.y))
    }
}

/// The free step nearest `wish` in row `y`, and the left one of two as near.
fn nearest_in_row(taken: &[Taken], wish: f64, y: i64, area: Taken) -> Option<i64> {
    let mut in_row: Vec<(i64, i64)> = taken
        .iter()
        .filter(|t| t.top <= y && y <= t.bottom)
        .map(|t| (t.left, t.right))
        .collect();
    in_row.sort_unstable();
    let start = near(wish);
    let mut best: Option<i64> = None;
    let mut consider = |from: i64, to: i64| {
        if from <= to {
            let x = start.clamp(from, to);
            let far = |x: i64| (x as f64 - wish).abs();
            if best.is_none_or(|b| far(x) < far(b)) {
                best = Some(x);
            }
        }
    };
    let mut from = area.left;
    for (left, right) in in_row {
        consider(from, area.right.min(left.saturating_sub(1)));
        from = from.max(right.saturating_add(1));
        if from > area.right {
            break;
        }
    }
    consider(from, area.right);
    best
}

/// How far `group` goes for a step of `by` along one axis: `by` itself when
/// that place is free, or on in the same direction to the first free place.
pub fn next_free(group: &[Rect], others: &[Rect], by: Vector) -> Vector {
    let Some(bounds) = group_bounds(group) else {
        return by;
    };
    let along_x = by.y == 0.0;
    let length = if along_x { by.x } else { by.y };
    let wanted = (length / GRID).round() as i64;
    if wanted == 0 {
        return by;
    }
    // The places are counted from where the group stands, so a tile that is
    // off the grid still moves by whole steps.
    let here = bounds.position();
    let from_here = |tiles: &[Rect]| -> Vec<Rect> {
        tiles
            .iter()
            .map(|r| Rect::new(Point::new(r.x - here.x, r.y - here.y), r.size()))
            .collect()
    };
    let start = from_here(group);
    let mut ahead: Vec<(i64, i64)> = taken(&start, &start, &from_here(others), Point::ORIGIN)
        .into_iter()
        .filter_map(|t| {
            let (across, along) = if along_x {
                ((t.top, t.bottom), (t.left, t.right))
            } else {
                ((t.left, t.right), (t.top, t.bottom))
            };
            // Turned round for a step up or left, so one walk serves both.
            let along = if wanted > 0 { along } else { (-along.1, -along.0) };
            (across.0 <= 0 && 0 <= across.1).then_some(along)
        })
        .collect();
    ahead.sort_unstable();
    let mut step = wanted.abs();
    for (first, last) in ahead {
        if first <= step && step <= last {
            step = last + 1;
        }
    }
    let length = (step * wanted.signum()) as f32 * GRID;
    if along_x {
        Vector::new(length, 0.0)
    } else {
        Vector::new(0.0, length)
    }
}

/// The size nearest to `wished` that `tile` can take from its top-left
/// corner with one grid step left to each of the `others`. It only limits
/// growth: a side never gets smaller than it is, or than `wished`, because
/// of a neighbour. A tile that already covers another is not held back by
/// that one.
pub fn free_size(tile: Rect, wished: Size, others: &[Rect]) -> Size {
    // The furthest the tile may reach before `other`, on each axis. A gap
    // that is already smaller than a step stays as it is.
    let room = |at: f32, length: f32, other: f32| {
        let steps = ((other - GRID - at) / GRID + HAIR as f32).floor() * GRID;
        if other + HAIR as f32 >= at + length {
            steps.max(length)
        } else {
            steps
        }
    };
    let limits: Vec<(f32, f32)> = others
        .iter()
        .filter(|other| {
            let full = Rect::new(tile.position(), wished);
            full.expand(GRID - HAIR as f32).intersects(**other)
        })
        .map(|other| (room(tile.x, tile.width, other.x), room(tile.y, tile.height, other.y)))
        .filter(|(width, height)| *width >= tile.width || *height >= tile.height)
        .collect();
    // Growing on neither side always fits.
    let least = Size::new(wished.width.min(tile.width), wished.height.min(tile.height));
    let lost = |size: Size| (wished.width - size.width).powi(2) + (wished.height - size.height).powi(2);
    let mut best = least;
    let widths = limits.iter().map(|(width, _)| width.min(wished.width));
    for width in widths.chain([wished.width]).filter(|width| *width >= least.width) {
        let height = limits
            .iter()
            .filter(|(limit, _)| *limit < width)
            .map(|(_, height)| *height)
            .fold(wished.height, f32::min);
        let size = Size::new(width, height);
        let nearer = lost(size) < lost(best) || (lost(size) == lost(best) && width > best.width);
        if height >= least.height && nearer {
            best = size;
        }
    }
    best
}

#[cfg(test)]
mod tests;
