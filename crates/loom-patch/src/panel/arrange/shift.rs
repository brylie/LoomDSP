//! Where a selection can be moved to.

use super::super::grid::{Rows, fill, starts};
use super::{Area, MAX_SIDE, Places, Refusal, around};
use crate::panel::order::Part;
use std::collections::BTreeSet;

/// A way on the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Way {
    /// To smaller columns.
    Left,
    /// To larger columns.
    Right,
    /// To smaller rows.
    Up,
    /// To larger rows.
    Down,
}

impl Way {
    /// `by` units that way, as columns and rows.
    pub(super) fn times(self, by: i64) -> (i64, i64) {
        match self {
            Self::Left => (-by, 0),
            Self::Right => (by, 0),
            Self::Up => (0, -by),
            Self::Down => (0, by),
        }
    }
}

/// The furthest a drag can ask for, so no sum of places overflows.
const FAR: i64 = 1 << 20;

/// The places the top-left corner of a selection can go to: one bit for each
/// column, set where the selection fits whole.
struct Corners {
    rows: [u64; MAX_SIDE as usize],
}

/// The selection that moves: its parts, and the rectangle around them.
struct Moving {
    parts: BTreeSet<Part>,
    around: Area,
}

impl Moving {
    /// The selection with what belongs to its frames.
    fn of(now: &Places<'_>, selected: &BTreeSet<Part>) -> Result<Self, Refusal> {
        let parts: BTreeSet<Part> = now.units(selected).into_iter().flat_map(|unit| unit.parts).collect();
        let around = around(parts.iter().map(|part| now.area(*part))).ok_or(Refusal::SelectItem)?;
        Ok(Self { parts, around })
    }

    /// `now` with the selection's corner at `to`.
    fn put<'a>(&self, now: &Places<'a>, to: (i64, i64)) -> Places<'a> {
        let mut places = now.clone();
        for part in &self.parts {
            places.shift(*part, (to.0 - self.around.x, to.1 - self.around.y));
        }
        places
    }

    /// Where the corner can go: where everything is on the largest panel an
    /// edit can make, no widget is on a widget, no frame is on a frame, and
    /// no frame takes in a widget it did not hold.
    fn corners(&self, now: &Places<'_>) -> Corners {
        self.corners_counted(now).0
    }

    /// [`Moving::corners`], with how many rows and widgets it looked at.
    fn corners_counted(&self, now: &Places<'_>) -> (Corners, u64) {
        let side = i64::from(MAX_SIDE);
        let mut rows = [0; MAX_SIDE as usize];
        if self.around.w > side || self.around.h > side {
            return (Corners { rows }, 0);
        }
        let columns = u64::MAX >> (self.around.w - 1).clamp(0, 63);
        for row in &mut rows[..=(side - self.around.h).clamp(0, side - 1) as usize] {
            *row = columns;
        }
        let stays = |part: Part| !self.parts.contains(&part);
        let mut widgets: Rows = [0; _];
        for index in (0..now.widgets.len()).filter(|index| stays(Part::Widget(*index))) {
            fill(&mut widgets, &now.widgets[index]);
        }
        let mut frames: Rows = [0; _];
        for index in (0..now.frames.len()).filter(|index| stays(Part::Frame(*index))) {
            fill(&mut frames, &now.frames[index]);
        }
        let mut takes_in: Rows = [0; _];
        let mut looked = 0;
        for part in &self.parts {
            let area = now.area(*part);
            // Where the part is, seen from the corner.
            let (right, down) = (area.x - self.around.x, area.y - self.around.y);
            let taken = match part {
                Part::Widget(_) => &widgets,
                Part::Frame(_) => &frames,
                Part::Label(_) => continue,
            };
            for (y, row) in rows.iter_mut().enumerate().filter(|(_, row)| **row != 0) {
                let top = y + down as usize;
                let on = &taken[top..top + area.h as usize];
                looked += on.len() as u64;
                let free = !on.iter().fold(0, |all, row| all | row);
                *row &= starts(free, area.w) >> right;
            }
            if let Part::Frame(_) = part {
                let outside = (0..now.widgets.len()).filter(|index| stays(Part::Widget(*index)));
                for widget in outside.map(|index| now.widgets[index]) {
                    looked += 1;
                    if area.holds(&widget) || area.w < widget.w || area.h < widget.h {
                        continue;
                    }
                    let first = (widget.right() - area.w - right, widget.bottom() - area.h - down);
                    let holds = (area.w - widget.w + 1, area.h - widget.h + 1);
                    fill(&mut takes_in, &Area::wide(first, holds));
                }
            }
        }
        for (row, takes_in) in rows.iter_mut().zip(takes_in) {
            *row &= !takes_in;
        }
        (Corners { rows }, looked)
    }
}

impl Corners {
    /// True when the corner can be at `at`.
    fn has(&self, at: (i64, i64)) -> bool {
        let side = i64::from(MAX_SIDE);
        (0..side).contains(&at.0) && (0..side).contains(&at.1) && self.rows[at.1 as usize] & (1 << at.0) != 0
    }

    /// The place nearest to `wanted`, the first by row, then column, among
    /// equals.
    fn nearest(&self, wanted: (i64, i64)) -> Option<(i64, i64)> {
        let mut best: Option<(i64, (i64, i64))> = None;
        for (y, row) in (0..).zip(self.rows) {
            let mut open = row;
            while open != 0 {
                let x = i64::from(open.trailing_zeros());
                open &= open - 1;
                let far = (x - wanted.0).pow(2) + (y - wanted.1).pow(2);
                if best.is_none_or(|(least, _)| far < least) {
                    best = Some((far, (x, y)));
                }
            }
        }
        best.map(|(_, at)| at)
    }
}

/// The selection moved by `by`, to the nearest place where all of it fits.
/// Moved by nothing it stays.
pub(super) fn drag<'a>(now: &Places<'a>, selected: &BTreeSet<Part>, by: (i64, i64)) -> Result<Places<'a>, Refusal> {
    let moving = Moving::of(now, selected)?;
    if by == (0, 0) {
        return Ok(now.clone());
    }
    let from = (moving.around.x, moving.around.y);
    // A drag longer than FAR is shortened as a whole, so it keeps its
    // direction, and no sum of places overflows.
    let long = by.0.unsigned_abs().max(by.1.unsigned_abs());
    let shorten = |part: i64| (i128::from(part) * i128::from(FAR) / i128::from(long)) as i64;
    let by = if long > FAR as u64 {
        (shorten(by.0), shorten(by.1))
    } else {
        by
    };
    let wanted = (from.0 + by.0, from.1 + by.1);
    let to = moving.corners(now).nearest(wanted).ok_or(Refusal::NoRoomThere)?;
    Ok(moving.put(now, to))
}

/// The selection moved `way` by `by` units, at most to the edge, or on from
/// there to the first place where all of it fits. With no such place it goes
/// as far that way as it can.
pub(super) fn step<'a>(now: &Places<'a>, selected: &BTreeSet<Part>, way: Way, by: i64) -> Result<Places<'a>, Refusal> {
    let moving = Moving::of(now, selected)?;
    let corners = moving.corners(now);
    let side = i64::from(MAX_SIDE);
    let (x, y) = (moving.around.x, moving.around.y);
    let last = (side - moving.around.w, side - moving.around.h);
    // What is below the last row an edit can reach only goes up.
    let start = if way == Way::Up {
        (x, y.min(last.1.saturating_add(by)))
    } else {
        (x, y)
    };
    let (dx, dy) = way.times(1);
    let wanted = match way {
        Way::Left if x > 0 => (x.saturating_sub(by).max(0), y),
        Way::Right if x < last.0 => (x.saturating_add(by).min(last.0), y),
        Way::Up if y > 0 => (x, start.1.saturating_sub(by).max(0)),
        Way::Down if y < last.1 => (x, y.saturating_add(by).min(last.1)),
        _ => return Err(Refusal::NoRoom(way)),
    };
    let beyond = (0..side).map(|far| (wanted.0 + far * dx, wanted.1 + far * dy));
    let before = (1..by.min(side)).map(|near| (wanted.0 - near * dx, wanted.1 - near * dy));
    // No further back than the place next to where it is.
    let moves = |to: &(i64, i64)| (to.0 - x) * dx + (to.1 - y) * dy > 0;
    let place = beyond.chain(before.take_while(moves)).find(|to| corners.has(*to));
    place.map(|to| moving.put(now, to)).ok_or(Refusal::NoRoom(way))
}

#[cfg(test)]
mod tests;
