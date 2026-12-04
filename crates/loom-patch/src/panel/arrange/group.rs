//! Group: draws a frame around the selection.

use super::resize::LEAST_FRAME;
use super::{
    Area, Arranged, Arranging, ChangeNote, MAX_SIDE, MOST_MARKS, MarkKey, NEW_TITLE, PanelFrame, PanelPart, Places,
    Refusal, Way, around,
};
use crate::panel::order::Part;
use std::collections::BTreeSet;

/// The rectangle around what Group frames: a widget at least, and no frame.
pub(super) fn to_group(now: &Places<'_>, selected: &BTreeSet<Part>) -> Result<Area, Refusal> {
    if selected.iter().any(|part| matches!(part, Part::Frame(_))) {
        return Err(Refusal::FrameInFrame);
    }
    let widgets = selected.iter().filter(|part| matches!(part, Part::Widget(_))).count();
    let all = around(selected.iter().map(|part| now.area(*part))).filter(|_| widgets > 0);
    all.ok_or(Refusal::SelectControl)
}

impl Arranging {
    /// Draws a frame around the selection, with a row for its title above. A
    /// selection at the top moves down for that.
    pub(super) fn group(
        &self,
        now: &Places<'_>,
        selected: &BTreeSet<Part>,
        arranged: &mut Arranged,
    ) -> Result<(), Refusal> {
        let mut all = to_group(now, selected)?;
        if now.frames.len() >= MOST_MARKS {
            return Err(Refusal::MostFrames);
        }
        let side = i64::from(MAX_SIDE);
        let mut then = now.clone();
        let down = all.y == 0;
        if down {
            selected.iter().for_each(|part| then.shift(*part, (0, 1)));
            all.y = 1;
        }
        if all.bottom() > side {
            return Err(Refusal::NoRoom(Way::Down));
        }
        let size = (all.w.max(LEAST_FRAME.0), (all.h + 1).max(LEAST_FRAME.1));
        let frame = Area::wide((all.x.min(side - size.0), all.y - 1), size);
        if let Some(part) = in_the_way(&then, selected, &frame) {
            return Err(Refusal::InTheWay(now.panel.name_of(part)));
        }
        then.write(&mut arranged.panel);
        let key = MarkKey::next();
        arranged.panel.frames.push(PanelFrame {
            at: (frame.x, frame.y),
            size,
            title: Some(NEW_TITLE.to_string()),
            key,
        });
        arranged.added = Some(PanelPart::Frame(key));
        let widgets = selected.iter().filter(|part| matches!(part, Part::Widget(_))).count();
        arranged.note = down.then_some(ChangeNote::MovedDown(widgets));
        Ok(())
    }
}

/// What is in the way of `frame` around the selection: a widget that would be
/// inside, or on one that moved down, and a frame that would be met.
fn in_the_way(then: &Places<'_>, selected: &BTreeSet<Part>, frame: &Area) -> Option<Part> {
    let picked = || {
        let widgets = selected.iter().filter(|part| matches!(part, Part::Widget(_)));
        widgets.map(|part| then.area(*part))
    };
    let widgets = (0..then.widgets.len()).map(Part::Widget);
    let mut widgets = widgets.filter(|part| !selected.contains(part));
    let blocked = |area: &Area| frame.holds(area) || picked().any(|on| on.overlaps(area));
    widgets.find(|part| blocked(&then.area(*part))).or_else(|| {
        let mut frames = (0..then.frames.len()).map(Part::Frame);
        frames.find(|part| frame.overlaps(&then.area(*part)))
    })
}

#[cfg(test)]
mod tests;
