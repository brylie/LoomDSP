//! The reading order of a designed panel (`docs/design/panels.md`, Focus
//! order): top to bottom, then left to right, with a frame's widgets
//! together. A settled panel lists its widgets in this order, so a widget's
//! place in the list is its place in focus order.

use super::settle::by_name;
use super::{Area, DesignedPanel, PanelItem};
use crate::ItemFacts;
use std::collections::BTreeMap;
use std::ops::Range;

/// Where something comes in the reading order: the place of its frame, or
/// of the block it is in where no frame holds it, and then its own place. A
/// frame comes before what is in it.
type Place = (BlockPlace, (i64, i64));

/// A block's row and column, and then the number of its frame. A block is a
/// frame with its widgets, or widgets in no frame.
type BlockPlace = (i64, i64, usize);

/// How a settled panel reads.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Reading {
    /// The rectangle of each widget.
    pub widgets: Vec<Area>,
    /// The widgets each frame holds.
    pub frames: Vec<Range<usize>>,
    /// Where each label is read.
    pub labels: Vec<LabelPlace>,
}

/// Where a label is read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LabelPlace {
    /// The widget it is read before.
    pub before: usize,
    /// How many frames are read before it, without the one it is inside: a
    /// frame with no widgets is before it or after it, beside the same
    /// widget.
    pub frames_before: usize,
    /// The frame it is inside.
    pub frame: Option<usize>,
}

impl DesignedPanel {
    /// The frame that `area` is inside: the first that holds it whole.
    pub fn frame_of(&self, area: &Area) -> Option<usize> {
        self.frames.iter().position(|frame| frame.area().holds(area))
    }

    /// The place of `area` in the reading order.
    fn place(&self, area: &Area) -> Place {
        let own = (area.y, area.x);
        match self.frame_of(area) {
            Some(frame) => (self.frame_place(frame), own),
            None => (self.beside_place(area), own),
        }
    }

    /// The place of `area`, which no frame holds. Beside a frame, so in a
    /// row it covers, it reads with that frame's row: after the frame to its
    /// left, and before all of them where none is. So a row of knobs reads
    /// along the row, though a frame's title puts its top above them.
    fn beside_place(&self, area: &Area) -> BlockPlace {
        let frames = self.frames.iter().map(|frame| frame.area());
        let beside: Vec<Area> = frames
            .filter(|frame| (frame.y..frame.y + frame.h).contains(&area.y))
            .collect();
        match beside.iter().map(|frame| frame.y).min() {
            None => (area.y, area.x, usize::MAX),
            Some(row) => {
                let left = beside.iter().map(|frame| frame.x).filter(|x| *x <= area.x).max();
                (row, left.unwrap_or(i64::MIN), usize::MAX)
            }
        }
    }

    /// The place of frame `index`. Two frames at one corner keep their
    /// order.
    fn frame_place(&self, index: usize) -> (i64, i64, usize) {
        let area = self.frames[index].area();
        (area.y, area.x, index)
    }

    /// Lists everything in reading order.
    pub(super) fn sort(&mut self, facts: &BTreeMap<&str, &ItemFacts>) {
        self.frames.sort_by_key(|frame| (frame.at.1, frame.at.0));
        self.labels.sort_by_key(|label| (label.at.1, label.at.0));
        let mut widgets = std::mem::take(&mut self.widgets);
        widgets.sort_by_cached_key(|w| {
            let size = facts.get(w.bind.as_str()).map_or((1, 1), |f| w.size_of(f));
            self.place(&Area::new(w.at, size))
        });
        self.widgets = widgets;
    }

    /// How the panel reads, on a surface with these items. The panel is
    /// settled.
    pub fn reading(&self, items: &[PanelItem]) -> Reading {
        let widgets = self.areas(&by_name(items));
        let held_by: Vec<Option<usize>> = widgets.iter().map(|area| self.frame_of(area)).collect();
        let mut places: Vec<Place> = widgets.iter().map(|area| self.place(area)).collect();
        places.sort_unstable();
        let before = |place: Place| places.partition_point(|p| *p < place);
        let mut holds = vec![0; self.frames.len()];
        for frame in held_by.into_iter().flatten() {
            holds[frame] += 1;
        }
        let frames = holds
            .into_iter()
            .enumerate()
            .map(|(frame, held)| {
                let start = before((self.frame_place(frame), (i64::MIN, i64::MIN)));
                start..start + held
            })
            .collect();
        let labels = self
            .labels
            .iter()
            .map(|label| {
                let area = label.area();
                let place = self.place(&area);
                let frames: Vec<usize> = (0..self.frames.len()).collect();
                LabelPlace {
                    before: before(place),
                    frames_before: frames.partition_point(|frame| self.frame_place(*frame) < place.0),
                    frame: self.frame_of(&area),
                }
            })
            .collect();
        Reading {
            widgets,
            frames,
            labels,
        }
    }
}

#[cfg(test)]
mod tests;
