//! Makes an item or the panel larger or smaller.

use super::super::kinds::grows;
use super::{Area, Arranged, Arranging, ChangeNote, DesignedPanel, MAX_SIDE, Places, Refusal, Way};
use crate::panel::LEAST_PANEL;
use crate::panel::order::Part;
use std::collections::BTreeSet;

/// The least a frame can be.
pub(super) const LEAST_FRAME: (i64, i64) = (2, 2);

/// What stops an item that is made larger.
enum Stop {
    /// The edge of the panel, that way.
    Edge(Way),
    /// Another item.
    By(Part),
}

impl Arranging {
    /// Makes the one item selected as large as its grip was drawn: the width
    /// as far as it can go, then the height.
    pub(super) fn resize(
        &self,
        now: &Places<'_>,
        selected: &BTreeSet<Part>,
        by: (i64, i64),
        arranged: &mut Arranged,
    ) -> Result<(), Refusal> {
        let (part, least) = self.growing(selected)?;
        let start = now.area(part);
        let side = i64::from(MAX_SIDE);
        // A size stays between the least and the panel's, so there are few
        // steps to take.
        let end = |size: i64, by: i64, least: i64| size.saturating_add(by).clamp(least.min(size), side.max(size));
        let wanted = (end(start.w, by.0, least.0), end(start.h, by.1, least.1));
        let mut area = start;
        while area.w != wanted.0 {
            let next = Area::wide((area.x, area.y), (area.w + (wanted.0 - area.w).signum(), area.h));
            if stop(now, part, &start, &next).is_some() {
                break;
            }
            area = next;
        }
        while area.h != wanted.1 {
            let next = Area::wide((area.x, area.y), (area.w, area.h + (wanted.1 - area.h).signum()));
            if stop(now, part, &start, &next).is_some() {
                break;
            }
            area = next;
        }
        self.give_size(now, part, area, arranged);
        Ok(())
    }

    /// Makes the one item selected one unit larger or smaller.
    pub(super) fn grow(
        &self,
        now: &Places<'_>,
        selected: &BTreeSet<Part>,
        way: Way,
        arranged: &mut Arranged,
    ) -> Result<(), Refusal> {
        let (part, least) = self.growing(selected)?;
        let start = now.area(part);
        let (w, h) = way.times(1);
        let next = Area::wide((start.x, start.y), (start.w + w, start.h + h));
        if (w < 0 && next.w < least.0) || (h < 0 && next.h < least.1) {
            return Err(Refusal::Smallest);
        }
        match stop(now, part, &start, &next) {
            Some(Stop::Edge(way)) => return Err(Refusal::NoRoom(way)),
            Some(Stop::By(other)) => return Err(Refusal::CannotResize(self.panel.name_of(other))),
            None => {}
        }
        self.give_size(now, part, next, arranged);
        Ok(())
    }

    /// The one item selected, which can grow, and the least it can be.
    pub(super) fn growing(&self, selected: &BTreeSet<Part>) -> Result<(Part, (i64, i64)), Refusal> {
        let mut selected = selected.iter();
        let (Some(part), None) = (selected.next(), selected.next()) else {
            return Err(Refusal::SelectOne);
        };
        let one_size = || Refusal::OneSize(self.panel.name_of(*part));
        match part {
            Part::Frame(_) => Ok((*part, LEAST_FRAME)),
            Part::Label(_) => Err(one_size()),
            Part::Widget(index) => {
                let widget = &self.panel.widgets[*index];
                let facts = self.facts();
                let facts = facts.get(widget.bind.as_str()).ok_or_else(one_size)?;
                let kind = widget.shown(facts);
                if !grows(&kind) {
                    return Err(one_size());
                }
                let (w, h) = facts.size(&kind);
                Ok((*part, (i64::from(w), i64::from(h))))
            }
        }
    }

    /// Writes the size of `part`, and notes the widgets that a frame takes
    /// in.
    fn give_size(&self, now: &Places<'_>, part: Part, area: Area, arranged: &mut Arranged) {
        match part {
            Part::Widget(index) => arranged.panel.widgets[index].size = Some((area.w, area.h)),
            Part::Frame(index) => {
                let held = |panel: &DesignedPanel, widget: &Area| panel.frame_of(widget) == Some(index);
                arranged.panel.frames[index].size = (area.w, area.h);
                let more = now
                    .widgets
                    .iter()
                    .filter(|widget| held(&arranged.panel, widget) && !held(&self.panel, widget));
                let more = more.count();
                if more > 0 {
                    arranged.note = Some(ChangeNote::TookIn(self.panel.frames[index].key, more));
                }
            }
            Part::Label(_) => {}
        }
    }

    /// The least the panel can be: what its items need, and what a panel is
    /// shown as at least.
    fn least_panel(&self) -> (i64, i64) {
        let (w, h) = self.panel.extent(&self.facts());
        (w.max(i64::from(LEAST_PANEL.0)), h.max(i64::from(LEAST_PANEL.1)))
    }

    /// Makes the panel as large as its grip was drawn.
    pub(super) fn resize_panel(&self, by: (i64, i64), panel: &mut DesignedPanel) {
        if by == (0, 0) {
            return;
        }
        let least = self.least_panel();
        let size = |size: i64, by: i64, least: i64| {
            let most = i64::from(MAX_SIDE).max(least);
            size.max(least).saturating_add(by).clamp(least, most)
        };
        let shown = (panel.size.0.max(least.0), panel.size.1.max(least.1));
        let drawn = (size(panel.size.0, by.0, least.0), size(panel.size.1, by.1, least.1));
        // A panel saved smaller than it is shown keeps its saved size while
        // what is shown does not change.
        if drawn != shown {
            panel.size = drawn;
        }
    }

    /// Makes the panel one unit larger or smaller.
    pub(super) fn grow_panel(&self, way: Way, panel: &mut DesignedPanel) -> Result<(), Refusal> {
        let least = self.least_panel();
        let size = (panel.size.0.max(least.0), panel.size.1.max(least.1));
        let (w, h) = way.times(1);
        let next = (size.0 + w, size.1 + h);
        let side = i64::from(MAX_SIDE);
        if (w < 0 && next.0 < least.0) || (h < 0 && next.1 < least.1) {
            return Err(Refusal::Smallest);
        }
        if (w > 0 && next.0 > side) || (h > 0 && next.1 > side) {
            return Err(Refusal::NoRoom(way));
        }
        panel.size = next;
        Ok(())
    }
}

/// What stops `part`, which was at `start`, from being at `next`. What it met
/// at the start stops nothing.
fn stop(now: &Places<'_>, part: Part, start: &Area, next: &Area) -> Option<Stop> {
    let side = i64::from(MAX_SIDE);
    if next.w > start.w && next.right() > side {
        return Some(Stop::Edge(Way::Right));
    }
    if next.h > start.h && next.bottom() > side {
        return Some(Stop::Edge(Way::Down));
    }
    let others: Vec<Part> = match part {
        Part::Widget(_) => (0..now.widgets.len()).map(Part::Widget).collect(),
        Part::Frame(_) => (0..now.frames.len()).map(Part::Frame).collect(),
        Part::Label(_) => Vec::new(),
    };
    let met = |other: &Area| {
        let overlaps = next.overlaps(other) && !start.overlaps(other);
        overlaps || next.holds(other) || (other.holds(next) && matches!(part, Part::Frame(_)))
    };
    let by = others
        .into_iter()
        .find(|other| *other != part && met(&now.area(*other)));
    by.map(Stop::By)
}

#[cfg(test)]
mod tests;
