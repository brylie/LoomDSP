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

/// Where something `size` large can go, by rows and then columns, on the
/// largest panel an edit can make and `width` columns wide.
fn places(size: (u8, u8), width: i64) -> impl Iterator<Item = Area> {
    let (w, h) = (i64::from(size.0), i64::from(size.1));
    let side = i64::from(MAX_SIDE);
    (0..=side - h).flat_map(move |y| (0..=width.min(side) - w).map(move |x| Area { x, y, w, h }))
}

/// True when `area` is clear of everything in `taken`.
fn free(area: &Area, taken: &[Area]) -> bool {
    !taken.iter().any(|t| t.overlaps(area))
}

/// The first free place for something `size` large in reading order, in the
/// first `width` columns and then in all of them. `None` when the panel is
/// full.
pub(super) fn first_free(size: (u8, u8), width: i64, taken: &[Area]) -> Option<Area> {
    places(size, width)
        .chain(places(size, i64::from(MAX_SIDE)))
        .find(|area| free(area, taken))
}

/// The free place nearest to `wanted`, the first in reading order among
/// equals. `None` when the panel is full.
pub(super) fn nearest_free(size: (u8, u8), wanted: (i64, i64), taken: &[Area]) -> Option<Area> {
    let side = i64::from(MAX_SIDE);
    // The distance to a place that is on the panel, however far off the
    // file's number is.
    let wanted = (wanted.0.clamp(0, side), wanted.1.clamp(0, side));
    places(size, side)
        .filter(|area| free(area, taken))
        .min_by_key(|area| (area.x - wanted.0).pow(2) + (area.y - wanted.1).pow(2))
}

/// The first free place below everything, for a panel that is full: it only
/// grows taller. `None` past the last row a panel can have.
pub(super) fn below(size: (u8, u8), taken: &[Area]) -> Option<Area> {
    let (w, h) = (i64::from(size.0), i64::from(size.1));
    let side = i64::from(MAX_SIDE);
    (0..=MOST_ROWS - h)
        .flat_map(|y| (0..=side - w).map(move |x| Area { x, y, w, h }))
        .find(|area| !area.fits() && free(area, taken))
}

#[cfg(test)]
mod tests;
