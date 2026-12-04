//! Align and Distribute.

use super::{MAX_SIDE, Places, Refusal, Way, around};
use crate::panel::order::Part;
use std::collections::BTreeSet;

/// What Align lines items up by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Edge {
    /// Their left edges.
    Left,
    /// Their right edges.
    Right,
    /// Their top edges.
    Top,
    /// Their bottom edges.
    Bottom,
    /// Their centres, in one column.
    Centre,
    /// Their middles, in one row.
    Middle,
}

/// Which way Distribute spreads items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Line {
    /// From left to right.
    Horizontal,
    /// From top to bottom.
    Vertical,
}

/// What Align puts on one line: two items at least.
pub(super) fn to_align(now: &Places<'_>, selected: &BTreeSet<Part>) -> Result<Vec<super::Unit>, Refusal> {
    let units = now.units(selected);
    (units.len() >= 2).then_some(units).ok_or(Refusal::SelectTwo)
}

/// What Distribute spreads: three items at least.
pub(super) fn to_distribute(now: &Places<'_>, selected: &BTreeSet<Part>) -> Result<Vec<super::Unit>, Refusal> {
    let units = now.units(selected);
    (units.len() >= 3).then_some(units).ok_or(Refusal::SelectThree)
}

/// The selected items with `edge` in common, the edge of them all.
pub(super) fn align<'a>(now: &Places<'a>, selected: &BTreeSet<Part>, edge: Edge) -> Result<Places<'a>, Refusal> {
    let units = to_align(now, selected)?;
    let Some(all) = around(units.iter().map(|unit| unit.area)) else {
        return Err(Refusal::SelectTwo);
    };
    let mut then = now.clone();
    for unit in &units {
        let area = unit.area;
        // A centre between two units takes the one to the left, or above.
        let by = match edge {
            Edge::Left => (all.x - area.x, 0),
            Edge::Right => (all.right() - area.right(), 0),
            Edge::Centre => (all.x + (all.w - area.w) / 2 - area.x, 0),
            Edge::Top => (0, all.y - area.y),
            Edge::Bottom => (0, all.bottom() - area.bottom()),
            Edge::Middle => (0, all.y + (all.h - area.h) / 2 - area.y),
        };
        unit.parts.iter().for_each(|part| then.shift(*part, by));
    }
    match then.settled_from(now)? {
        None => Ok(then),
        Some(_) => Err(match edge {
            Edge::Left | Edge::Right | Edge::Centre => Refusal::OverlapInRows,
            Edge::Top | Edge::Bottom | Edge::Middle => Refusal::OverlapInColumns,
        }),
    }
}

/// The selected items with equal gaps between them, to one unit. The first
/// and the last stay, and the larger gaps come first.
pub(super) fn distribute<'a>(now: &Places<'a>, selected: &BTreeSet<Part>, line: Line) -> Result<Places<'a>, Refusal> {
    let mut units = to_distribute(now, selected)?;
    // Where a unit starts along the line, and how long it is.
    let along = |area: &super::Area| match line {
        Line::Horizontal => (area.x, area.w),
        Line::Vertical => (area.y, area.h),
    };
    // The units are in reading order, which equals keep.
    units.sort_by_key(|unit| along(&unit.area).0);
    let gaps = units.len() as i64 - 1;
    let (first, last) = (along(&units[0].area).0, along(&units[units.len() - 1].area));
    let long: i64 = units.iter().map(|unit| along(&unit.area).1).sum();
    let room = last.0 + last.1 - first - long;
    if room < 0 {
        return Err(Refusal::NotEnoughRoom);
    }
    let mut then = now.clone();
    let mut at = first;
    for (gap, unit) in (0..).zip(&units) {
        let (start, length) = along(&unit.area);
        let by = match line {
            Line::Horizontal => (at - start, 0),
            Line::Vertical => (0, at - start),
        };
        unit.parts.iter().for_each(|part| then.shift(*part, by));
        at += length + room / gaps + i64::from(gap < room % gaps);
    }
    match then.settled_from(now)? {
        None => Ok(then),
        Some((part, other)) => {
            // The one that was not selected, for the player to move.
            let name = if selected.contains(&other) { part } else { other };
            Err(Refusal::InTheWay(now.panel.name_of(name)))
        }
    }
}

impl Places<'_> {
    /// What is in the way of these places, after what moved from `before`.
    /// Refuses a place below the last row an edit can reach.
    fn settled_from(&self, before: &Self) -> Result<Option<(Part, Part)>, Refusal> {
        let moved = self.moved_from(before);
        let low = |part: &Part| self.area(*part).bottom() > i64::from(MAX_SIDE);
        if moved.iter().any(low) {
            return Err(Refusal::NoRoom(Way::Down));
        }
        Ok(self.conflict(before, &moved))
    }

    /// What is not where it was.
    fn moved_from(&self, before: &Self) -> BTreeSet<Part> {
        let widgets = (0..self.widgets.len()).map(Part::Widget);
        let labels = (0..self.labels.len()).map(Part::Label);
        let frames = (0..self.frames.len()).map(Part::Frame);
        let parts = widgets.chain(labels).chain(frames);
        parts.filter(|part| self.area(*part) != before.area(*part)).collect()
    }
}

#[cfg(test)]
mod tests;
