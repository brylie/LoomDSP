//! Places on a panel's grid: rectangles, and the search for a free one.

use super::MAX_SIDE;

/// How tall a panel can grow on load, in rows.
pub(super) const MOST_ROWS: i64 = u8::MAX as i64;

/// A rectangle on the panel grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Area {
    /// Its first column.
    pub x: i64,
    /// Its first row.
    pub y: i64,
    /// Its width.
    pub w: i64,
    /// Its height.
    pub h: i64,
}

impl Area {
    /// The rectangle of something `size` large with its corner at `at`.
    pub fn new(at: (i64, i64), size: (u8, u8)) -> Self {
        Self::wide(at, (i64::from(size.0), i64::from(size.1)))
    }

    /// [`Area::new`] for a size from a file.
    pub fn wide(at: (i64, i64), size: (i64, i64)) -> Self {
        Self {
            x: at.0,
            y: at.1,
            w: size.0,
            h: size.1,
        }
    }

    /// The column after its last one.
    pub fn right(&self) -> i64 {
        self.x.saturating_add(self.w)
    }

    /// The row after its last one.
    pub fn bottom(&self) -> i64 {
        self.y.saturating_add(self.h)
    }

    /// True when the two share a unit.
    pub fn overlaps(&self, other: &Self) -> bool {
        self.x < other.right() && other.x < self.right() && self.y < other.bottom() && other.y < self.bottom()
    }

    /// True when `other` lies wholly inside.
    pub fn holds(&self, other: &Self) -> bool {
        self.x <= other.x && self.y <= other.y && other.right() <= self.right() && other.bottom() <= self.bottom()
    }

    /// True when it lies on a panel of the largest size an edit can make.
    pub fn fits(&self) -> bool {
        let side = i64::from(MAX_SIDE);
        Self::wide((0, 0), (side, side)).holds(self)
    }
}

/// The rows of a panel, one bit for each column: set where something is.
pub(super) type Rows = [u64; MOST_ROWS as usize];

/// Marks `area` as taken.
pub(super) fn fill(rows: &mut Rows, area: &Area) {
    let side = i64::from(MAX_SIDE);
    let (left, right) = (area.x.clamp(0, side), area.right().clamp(0, side));
    if left >= right {
        return;
    }
    let bits = (u64::MAX >> (side - (right - left))) << left;
    let (top, bottom) = (area.y.clamp(0, MOST_ROWS), area.bottom().clamp(0, MOST_ROWS));
    for row in &mut rows[top as usize..bottom.max(top) as usize] {
        *row |= bits;
    }
}

/// The columns where `w` columns in a row start, of the columns `free`.
pub(super) fn starts(free: u64, w: i64) -> u64 {
    let (mut starts, mut have) = (free, 1);
    while have < w {
        let step = have.min(w - have);
        starts &= starts >> step;
        have += step;
    }
    starts
}

/// What a widget that looks for a place must stay clear of, beside other
/// widgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Clear {
    /// Nothing else.
    OfWidgets,
    /// The labels and frames that were marked.
    OfAll,
}

/// Which rows and columns a search looks in, with the corner in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Region {
    /// The largest panel an edit can make, this many columns wide.
    Panel(i64),
    /// Where a panel reaches below that.
    Below,
}

/// What is on a panel, to find free places on it.
///
/// A panel has no more than 64 columns and 255 rows, and one number holds a
/// row, so a search reads a few hundred numbers. A search that found nothing
/// is not made again for a widget as large, because a panel only fills up
/// here. So a file can list any number of items and the work stays small.
pub(super) struct Board {
    widgets: Rows,
    marks: Rows,
    /// The sizes with no place left, by what was searched.
    full: Vec<(Clear, Region, (u8, u8))>,
    /// How many rows were read, for the tests.
    pub rows_read: u64,
}

impl Board {
    /// An empty panel, with `marks` (labels and frames) on it.
    pub fn new(marks: impl IntoIterator<Item = Area>) -> Self {
        let mut board = Self {
            widgets: [0; MOST_ROWS as usize],
            marks: [0; MOST_ROWS as usize],
            full: Vec::new(),
            rows_read: 0,
        };
        for area in marks {
            fill(&mut board.marks, &area);
        }
        board
    }

    /// Marks `area` as a widget's.
    pub fn take(&mut self, area: &Area) {
        fill(&mut self.widgets, area);
    }

    /// True when no widget is on `area`, which is on the panel.
    pub fn is_free(&mut self, area: &Area) -> bool {
        let mut rows = [0; MOST_ROWS as usize];
        fill(&mut rows, area);
        self.rows_read += area.h.unsigned_abs();
        let top = area.y.clamp(0, MOST_ROWS) as usize;
        let bottom = area.bottom().clamp(0, MOST_ROWS) as usize;
        (top..bottom).all(|y| rows[y] & self.widgets[y] == 0)
    }

    /// The first free place for something `size` large in reading order, in
    /// the first `width` columns and then in all of them. `None` when the
    /// panel is full.
    pub fn first_free(&mut self, size: (u8, u8), width: i64, clear: Clear) -> Option<Area> {
        let side = i64::from(MAX_SIDE);
        self.first(size, clear, Region::Panel(width.min(side)))
            .or_else(|| self.first(size, clear, Region::Panel(side)))
    }

    /// The first free place below everything, for a panel that is full: it
    /// only grows taller. `None` past the last row a panel can have.
    pub fn below(&mut self, size: (u8, u8)) -> Option<Area> {
        self.first(size, Clear::OfWidgets, Region::Below)
    }

    /// The free place nearest to `wanted`, the first in reading order among
    /// equals. `None` when the panel is full.
    pub fn nearest_free(&mut self, size: (u8, u8), wanted: (i64, i64), clear: Clear) -> Option<Area> {
        let side = i64::from(MAX_SIDE);
        // The distance to a place that is on the panel, however far off the
        // file's number is.
        let (to_x, to_y) = (wanted.0.clamp(0, side), wanted.1.clamp(0, side));
        let region = Region::Panel(side);
        if self.is_full(size, clear, region) {
            return None;
        }
        let mut best: Option<(i64, (i64, i64))> = None;
        for y in rows_of(size, region) {
            let down = (y - to_y).pow(2);
            if best.is_some_and(|(least, _)| down >= least) {
                if y > to_y {
                    break;
                }
                continue;
            }
            let mut open = self.open(size, y, clear, region);
            while open != 0 {
                let x = i64::from(open.trailing_zeros());
                open &= open - 1;
                let far = down + (x - to_x).pow(2);
                if best.is_none_or(|(least, _)| far < least) {
                    best = Some((far, (x, y)));
                }
            }
        }
        if best.is_none() {
            self.full.push((clear, region, size));
        }
        best.map(|(_, at)| Area::new(at, size))
    }

    /// The first free place in a region, by rows and then columns.
    fn first(&mut self, size: (u8, u8), clear: Clear, region: Region) -> Option<Area> {
        if self.is_full(size, clear, region) {
            return None;
        }
        for y in rows_of(size, region) {
            let open = self.open(size, y, clear, region);
            if open != 0 {
                return Some(Area::new((i64::from(open.trailing_zeros()), y), size));
            }
        }
        self.full.push((clear, region, size));
        None
    }

    /// True when a search like this one found nothing before.
    fn is_full(&self, size: (u8, u8), clear: Clear, region: Region) -> bool {
        let smaller =
            |&(c, r, (w, h)): &(Clear, Region, (u8, u8))| c == clear && r == region && w <= size.0 && h <= size.1;
        self.full.iter().any(smaller)
    }

    /// The columns where something `size` large can have its corner in row
    /// `y`.
    fn open(&mut self, size: (u8, u8), y: i64, clear: Clear, region: Region) -> u64 {
        let (w, h) = (i64::from(size.0), i64::from(size.1));
        let columns = match region {
            Region::Panel(columns) => columns,
            Region::Below => i64::from(MAX_SIDE),
        };
        if w < 1 || columns < w {
            return 0;
        }
        self.rows_read += h.unsigned_abs();
        let span = y as usize..(y + h) as usize;
        let mut taken = self.widgets[span.clone()].iter().fold(0, |all, row| all | row);
        if clear == Clear::OfAll {
            taken = self.marks[span].iter().fold(taken, |all, row| all | row);
        }
        starts(!taken, w) & (u64::MAX >> (i64::from(MAX_SIDE) - 1 - (columns - w)))
    }
}

/// The rows something `size` large can have its corner in.
fn rows_of(size: (u8, u8), region: Region) -> std::ops::RangeInclusive<i64> {
    let (side, h) = (i64::from(MAX_SIDE), i64::from(size.1));
    match region {
        Region::Panel(_) => 0..=side - h,
        Region::Below => (side - h + 1).max(0)..=MOST_ROWS - h,
    }
}

#[cfg(test)]
mod tests;
