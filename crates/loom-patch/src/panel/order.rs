//! The reading order of a designed panel (`docs/design/panels.md`, Focus
//! order): a panel is cut into blocks, read in turn, and a frame is read
//! with what is in it. A settled panel lists its widgets, labels, and
//! frames in this order, so a place in a list is a place in focus order.

mod cut;

use super::settle::by_name;
use super::{Area, DesignedPanel, PanelFrame, PanelItem, PanelWidget};
use crate::ItemFacts;
use cut::Block;
use std::collections::BTreeMap;
use std::ops::Range;

/// One thing on a panel, by its number in the panel's list. Where two start
/// at one place, a frame comes first, then a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Part {
    /// A frame.
    Frame(usize),
    /// A label.
    Label(usize),
    /// A widget.
    Widget(usize),
}

/// What decides between two parts where the panel's places do not: the row,
/// the column, the kind, the width, the height, and then what it says. No
/// list's order is in it, so the order of a file never matters.
type Key<'a> = (i64, i64, u8, i64, i64, &'a str);

/// The key of something at `area`, of a kind with this turn, that says
/// `text`.
fn key<'a>(area: &Area, turn: u8, text: &'a str) -> Key<'a> {
    (area.y, area.x, turn, area.w, area.h, text)
}

/// The key of a frame.
fn frame_key(frame: &PanelFrame) -> Key<'_> {
    key(&frame.area(), 0, frame.title.as_deref().unwrap_or_default())
}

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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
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

#[cfg(test)]
thread_local! {
    /// How often this thread placed a panel's widgets, for the tests that
    /// bound it.
    pub(super) static PLACED: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

impl DesignedPanel {
    /// The frame that `area` is inside: of those that hold it whole, the
    /// first by its place, not by the list's order.
    pub fn frame_of(&self, area: &Area) -> Option<usize> {
        let frames = self.frames.iter().enumerate();
        frames
            .filter(|(_, frame)| frame.area().holds(area))
            .min_by_key(|(_, frame)| frame_key(frame))
            .map(|(index, _)| index)
    }

    /// The rectangle of `part`, with its widgets at `widgets`.
    pub(super) fn part_area(&self, part: Part, widgets: &[Area]) -> Area {
        match part {
            Part::Frame(index) => self.frames[index].area(),
            Part::Label(index) => self.labels[index].area(),
            Part::Widget(index) => widgets[index],
        }
    }

    /// The key of `part`.
    fn part_key(&self, part: Part, widgets: &[Area]) -> Key<'_> {
        let area = self.part_area(part, widgets);
        match part {
            Part::Frame(index) => frame_key(&self.frames[index]),
            Part::Label(index) => key(&area, 1, &self.labels[index].text),
            Part::Widget(index) => key(&area, 2, &self.widgets[index].bind),
        }
    }

    /// Everything on the panel in reading order, each frame right before
    /// what it holds, with its widgets at `widgets`.
    pub(super) fn read_order(&self, widgets: &[Area]) -> Vec<Part> {
        let mut held: Vec<Vec<Part>> = vec![Vec::new(); self.frames.len()];
        let mut parts: Vec<Part> = (0..self.frames.len()).map(Part::Frame).collect();
        let labels = (0..self.labels.len()).map(Part::Label);
        for part in labels.chain((0..widgets.len()).map(Part::Widget)) {
            match self.frame_of(&self.part_area(part, widgets)) {
                Some(frame) => held[frame].push(part),
                None => parts.push(part),
            }
        }
        let by_key = |a: &Part, b: &Part| self.part_key(*a, widgets).cmp(&self.part_key(*b, widgets));
        parts.sort_by(by_key);
        let blocks: Vec<Block> = parts
            .iter()
            .map(|part| Block {
                area: self.part_area(*part, widgets),
                frame: matches!(part, Part::Frame(_)),
            })
            .collect();
        let mut order = Vec::with_capacity(self.frames.len() + self.labels.len() + widgets.len());
        for index in cut::read(&blocks).order {
            order.push(parts[index]);
            if let Part::Frame(frame) = parts[index] {
                let mut inside = std::mem::take(&mut held[frame]);
                inside.sort_by(by_key);
                order.append(&mut inside);
            }
        }
        order
    }

    /// The rectangle of every widget, one for each in turn. A widget with no
    /// item, which a settled panel never has, is one unit large.
    pub(super) fn placed(&self, facts: &BTreeMap<&str, &ItemFacts>) -> Vec<Area> {
        #[cfg(test)]
        PLACED.with(|placed| placed.set(placed.get() + 1));
        let size = |w: &PanelWidget| facts.get(w.bind.as_str()).map_or((1, 1), |f| w.size_of(f));
        self.widgets.iter().map(|w| Area::new(w.at, size(w))).collect()
    }

    /// Lists everything in reading order.
    pub(super) fn sort(&mut self, facts: &BTreeMap<&str, &ItemFacts>) {
        let widgets = self.placed(facts);
        let order = self.read_order(&widgets);
        let of = |turn: fn(&Part) -> Option<usize>| order.iter().filter_map(turn).collect::<Vec<usize>>();
        let frames = of(|part| {
            if let Part::Frame(index) = part {
                Some(*index)
            } else {
                None
            }
        });
        let labels = of(|part| {
            if let Part::Label(index) = part {
                Some(*index)
            } else {
                None
            }
        });
        let widgets = of(|part| {
            if let Part::Widget(index) = part {
                Some(*index)
            } else {
                None
            }
        });
        listed(&mut self.frames, &frames);
        listed(&mut self.labels, &labels);
        listed(&mut self.widgets, &widgets);
    }

    /// How the panel reads, on a surface with these items. The panel is
    /// settled.
    pub fn reading(&self, items: &[PanelItem]) -> Reading {
        let widgets = self.placed(&by_name(items));
        let mut frames = vec![0..0; self.frames.len()];
        let mut labels = vec![LabelPlace::default(); self.labels.len()];
        let (mut widgets_read, mut frames_read) = (0, 0);
        for part in self.read_order(&widgets) {
            match part {
                Part::Frame(index) => {
                    frames[index] = widgets_read..widgets_read;
                    frames_read += 1;
                }
                Part::Label(index) => {
                    let frame = self.frame_of(&self.labels[index].area());
                    labels[index] = LabelPlace {
                        before: widgets_read,
                        frames_before: frames_read - usize::from(frame.is_some()),
                        frame,
                    };
                }
                Part::Widget(index) => {
                    widgets_read += 1;
                    if let Some(frame) = self.frame_of(&widgets[index]) {
                        frames[frame].end = widgets_read;
                    }
                }
            }
        }
        Reading {
            widgets,
            frames,
            labels,
        }
    }
}

/// Puts `list` in the order of `numbers`, each the number an entry has now.
fn listed<T>(list: &mut Vec<T>, numbers: &[usize]) {
    let mut entries: Vec<Option<T>> = std::mem::take(list).into_iter().map(Some).collect();
    list.extend(numbers.iter().filter_map(|number| entries[*number].take()));
}

#[cfg(test)]
mod tests;
