//! The tightened layout of icons view (zoom-to-icons.md, The layout): the
//! player's own places with the empty room taken out, one axis at a time.
//!
//! It knows no names and draws nothing. A tile is its index, in the order of
//! the modules' IDs, and every tie goes to the lower one.

use kudelma_ui_core::Rect;

/// What the tightened layout is worked out from.
#[derive(Debug, Clone, Copy)]
pub struct Room {
    /// The normal space between two columns of tiles on the canvas, in
    /// world units: twice it is the least space that stands apart.
    pub column_gap: f32,
    /// The same between two rows.
    pub row_gap: f32,
}

/// Each tile's column and row, and which columns and rows have a small gap
/// before them because their modules stand apart on the canvas.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tight {
    /// Each tile's column, from 0.
    pub columns: Vec<usize>,
    /// Each tile's row, from 0.
    pub rows: Vec<usize>,
    /// For each column, how many small gaps are left of it.
    pub apart_columns: Vec<usize>,
    /// For each row, how many small gaps are above it.
    pub apart_rows: Vec<usize>,
}

/// One axis of a rectangle: where it starts and ends, and the same across.
#[derive(Clone, Copy)]
struct Span {
    start: f32,
    end: f32,
    across: (f32, f32),
}

impl Span {
    /// `rect` along x, or along y when `rows` is true.
    fn of(rect: &Rect, rows: bool) -> Self {
        let (x, y) = ((rect.x, rect.x + rect.width), (rect.y, rect.y + rect.height));
        let (along, across) = if rows { (y, x) } else { (x, y) };
        Self {
            start: along.0,
            end: along.1,
            across,
        }
    }

    /// True when the two share some room across: side by side on this axis.
    fn beside(&self, other: &Self) -> bool {
        self.across.0 < other.across.1 && other.across.0 < self.across.1
    }
}

impl Tight {
    /// The tightened layout of tiles at `rects` on the canvas, joined in
    /// `pairs` by a cable or a modulation (zoom-to-icons.md, rules 1 to 3).
    pub fn new(rects: &[Rect], pairs: &[(usize, usize)], room: Room) -> Self {
        let mut linked = vec![Vec::new(); rects.len()];
        for &(a, b) in pairs
            .iter()
            .filter(|(a, b)| a != b && *a < rects.len() && *b < rects.len())
        {
            linked[a].push(b);
            linked[b].push(a);
        }
        let xs: Vec<Span> = rects.iter().map(|rect| Span::of(rect, false)).collect();
        let ys: Vec<Span> = rects.iter().map(|rect| Span::of(rect, true)).collect();
        // Columns: side by side on the canvas, or joined, means one column
        // further right.
        let columns = places(&xs, |a, b| linked[a].contains(&b), |a, b| xs[a].beside(&xs[b]));
        // Rows: in the same column, one row further down: every tile placed
        // before it in its column.
        let rows = places(&ys, |a, b| columns[a] == columns[b], |_, _| false);
        Self {
            apart_columns: apart(&xs, &columns, 2.0 * room.column_gap),
            apart_rows: apart(&ys, &rows, 2.0 * room.row_gap),
            columns,
            rows,
        }
    }

    /// How many columns there are.
    pub fn column_count(&self) -> usize {
        self.apart_columns.len()
    }

    /// How many rows there are.
    pub fn row_count(&self) -> usize {
        self.apart_rows.len()
    }
}

/// Each tile's place on one axis, taken by its start, then its ID. A tile is
/// never before one that starts before it (rule 1). It is one place after
/// each placed tile it is `joined` to, always, and one place after each
/// placed tile it is `beside`, when that one starts before it. So two tiles
/// that start together share a place unless they are joined (rule 3).
fn places(spans: &[Span], joined: impl Fn(usize, usize) -> bool, beside: impl Fn(usize, usize) -> bool) -> Vec<usize> {
    let mut order: Vec<usize> = (0..spans.len()).collect();
    order.sort_by(|&a, &b| spans[a].start.total_cmp(&spans[b].start).then(a.cmp(&b)));
    let mut place = vec![0usize; spans.len()];
    for (at, &tile) in order.iter().enumerate() {
        let mut least = 0;
        for &placed in &order[..at] {
            let before = spans[placed].start < spans[tile].start;
            if before {
                least = least.max(place[placed]);
            }
            if joined(placed, tile) || (before && beside(placed, tile)) {
                least = least.max(place[placed] + 1);
            }
        }
        place[tile] = least;
    }
    place
}

/// For each place on one axis, how many small gaps come before it: one
/// where the free space on the canvas between it and the places before it
/// is at least twice the level's usual free space, and at least `normal`.
fn apart(spans: &[Span], place: &[usize], normal: f32) -> Vec<usize> {
    let count = place.iter().max().map_or(0, |last| last + 1);
    let usual = usual_free(spans);
    let mut gaps = vec![0; count];
    let mut total = 0;
    for (next, gap) in gaps.iter_mut().enumerate().skip(1) {
        let end = (0..spans.len())
            .filter(|&tile| place[tile] < next)
            .map(|tile| spans[tile].end)
            .fold(f32::NEG_INFINITY, f32::max);
        let start = (0..spans.len())
            .filter(|&tile| place[tile] == next)
            .map(|tile| spans[tile].start)
            .fold(f32::INFINITY, f32::min);
        let free = start - end;
        if free >= 2.0 * usual && free >= normal {
            total += 1;
        }
        *gap = total;
    }
    gaps
}

/// The middle value, the lower of two, of the free space from each tile to the nearest one
/// after it that is beside it on this axis (Words, Free space).
fn usual_free(spans: &[Span]) -> f32 {
    let mut free: Vec<f32> = spans
        .iter()
        .filter_map(|a| {
            spans
                .iter()
                .filter(|b| b.start >= a.end && a.beside(b))
                .map(|b| b.start - a.end)
                .min_by(f32::total_cmp)
        })
        .collect();
    free.sort_by(f32::total_cmp);
    free.get(free.len().saturating_sub(1) / 2).copied().unwrap_or(0.0)
}

#[cfg(test)]
mod tests;
