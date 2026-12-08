//! The step grid on a panel: its binding to a pattern slot, and the
//! registry's checks of it (panel-widgets.md, Step grid).

use super::{Widget, WidgetKind};
use crate::descriptor::{DataKind, DisplayKind, LaneKind, ModuleDescriptor};

/// Most steps a step grid draws across before it scrolls sideways. At two
/// grid units a step, 16 steps are 480 px at 100% zoom.
pub const MAX_ACROSS: u8 = 16;

/// Grid units a step grid gives each step across and each lane down: 30 px
/// at 100% zoom.
pub const CELL_UNITS: u8 = 2;

/// Height in grid units of the row under a step grid that scrolls, which
/// holds its scrollbar: as tall as a lane, so the bar's step arrows are a
/// 24 px target at 100% zoom (panel-widgets.md, Step grid, Size).
pub const BAR_UNITS: u8 = 2;

/// Width in grid units of the column of lane names to the left of the
/// lanes, on a grid with more than one lane. A grid of one lane has none:
/// its lane's name is its caption, in a row under its cells.
pub const LABEL_UNITS: u8 = 3;

/// Which part of the current cell's chord a chord list edits
/// (p2-modules.md, The chord picker).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ChordField {
    /// The root: Continue, Rest, a note name, or a scale step.
    Root,
    /// The shape: major, minor, a seventh, and so on.
    Shape,
    /// The inversion, or the module's setting.
    Inversion,
}

impl ChordField {
    /// Every field, in the order the picker shows them.
    pub const ALL: [ChordField; 3] = [ChordField::Root, ChordField::Shape, ChordField::Inversion];

    /// The field's word in names: "root", "shape", or "inversion", as a UI
    /// ID and the control channel name its list.
    pub const fn word(self) -> &'static str {
        match self {
            ChordField::Root => "root",
            ChordField::Shape => "shape",
            ChordField::Inversion => "inversion",
        }
    }

    /// The field's caption: "Root", "Shape", or "Inversion".
    pub const fn label(self) -> &'static str {
        match self {
            ChordField::Root => "Root",
            ChordField::Shape => "Shape",
            ChordField::Inversion => "Inversion",
        }
    }
}

/// What a step grid shows of its pattern slot. The widget's `bind` names
/// the slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSpec {
    /// One entry for each lane of the slot, in the slot's order.
    pub lanes: &'static [GridLane],
    /// Steps drawn across, 1 to [`MAX_ACROSS`], and no more than the slot
    /// holds. A slot with more steps scrolls sideways.
    pub across: u8,
}

/// One lane of a step grid. Whether it holds gates, values, both, or
/// chords comes from the slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridLane {
    /// What the lane is, such as "Kick", for hover text and a screen reader.
    pub label: &'static str,
    /// The whole-number parameter that says how many of the lane's steps
    /// play, if one does. The grid draws that many, at the parameter's base
    /// value: a modulated length moves no cells.
    pub length: Option<&'static str>,
    /// The display value that says which step of the lane plays, counted
    /// from 0, if one does.
    pub playing: Option<&'static str>,
}

impl GridLane {
    /// A lane called `label`, with every step of the slot drawn and no
    /// playing step.
    pub const fn new(label: &'static str) -> Self {
        Self {
            label,
            length: None,
            playing: None,
        }
    }

    /// This lane, drawn as long as the parameter `param` says.
    pub const fn length(mut self, param: &'static str) -> Self {
        self.length = Some(param);
        self
    }

    /// This lane, with its playing step from the display value `display`.
    pub const fn playing(mut self, display: &'static str) -> Self {
        self.playing = Some(display);
        self
    }
}

impl GridSpec {
    /// Width in grid units of the column of lane names: [`LABEL_UNITS`]
    /// with more than one lane, else none.
    pub const fn label_units(&self) -> u8 {
        if self.lanes.len() > 1 { LABEL_UNITS } else { 0 }
    }

    /// Rows under the cells for the caption: one on a grid of one lane,
    /// whose lane's name is its caption, as a knob's sits under the knob.
    pub const fn caption_rows(&self) -> u8 {
        if self.lanes.len() == 1 { 1 } else { 0 }
    }

    /// Width and height in grid units, with no scrollbar: the column of
    /// lane names, two units a step across, two a lane, one row above for
    /// the playing step's marker, and the caption's row of a one-lane grid.
    pub const fn size(&self) -> (u8, u8) {
        // Saturates, so a grid too big for any panel is refused by the
        // panel's bounds check, never wrapped or overflowed.
        let lanes = if self.lanes.len() > u8::MAX as usize {
            u8::MAX
        } else {
            self.lanes.len() as u8
        };
        let height = CELL_UNITS
            .saturating_mul(lanes)
            .saturating_add(1)
            .saturating_add(self.caption_rows());
        let width = self
            .label_units()
            .saturating_add(CELL_UNITS.saturating_mul(self.across));
        (width, height)
    }
}

impl Widget {
    /// A step grid at `x`, `y` on the pattern slot `slot`.
    pub const fn grid(x: u8, y: u8, slot: &'static str, spec: &'static GridSpec) -> Self {
        Self {
            kind: WidgetKind::Grid { spec },
            x,
            y,
            bind: slot,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// The attribute picker at `x`, `y` of the step grid on the pattern
    /// slot `slot` (panel-widgets.md, Step grid, Step attributes). It is
    /// declared before its grid, so Tab reaches it first.
    pub const fn grid_show(x: u8, y: u8, slot: &'static str) -> Self {
        Self {
            kind: WidgetKind::GridShow,
            x,
            y,
            bind: slot,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// The chord list at `x`, `y` that edits `field` of the current cell
    /// of the step grid on the chord slot `slot` (p2-modules.md, The chord
    /// picker). It is declared after its grid, so Tab reaches the grid
    /// first and the lists below it after.
    pub const fn chord_field(x: u8, y: u8, slot: &'static str, field: ChordField) -> Self {
        Self {
            kind: WidgetKind::ChordField { field },
            x,
            y,
            bind: slot,
            caption: None,
            shown_when: None,
            width: None,
            beside_knobs: false,
        }
    }

    /// The data slot of the step grid a chord list edits, and the field it
    /// edits. `None` for every other widget.
    pub const fn picks_chord(&self) -> Option<(&'static str, ChordField)> {
        match self.kind {
            WidgetKind::ChordField { field } => Some((self.bind, field)),
            _ => None,
        }
    }

    /// The data slot of the step grid an app list serves: an attribute
    /// picker's or a chord list's. `None` for every other widget.
    pub const fn serves_grid(&self) -> Option<&'static str> {
        match self.kind {
            WidgetKind::GridShow | WidgetKind::ChordField { .. } => Some(self.bind),
            _ => None,
        }
    }

    /// The data slot of the step grid an attribute picker serves. `None`
    /// for every other widget.
    pub const fn shows_grid(&self) -> Option<&'static str> {
        match self.kind {
            WidgetKind::GridShow => Some(self.bind),
            _ => None,
        }
    }

    /// True for a widget that shows what the module reads out: a light, a
    /// readout, a meter, a scope, a face, or a shape. Every widget that is
    /// not a control reads one, except a step grid, a curve, and the app lists that
    /// serve it, whose names are a data slot's, which a display may share.
    pub const fn reads_display(&self) -> bool {
        !self.is_control() && self.data_slot().is_none() && self.serves_grid().is_none()
    }

    /// The data slot this widget edits: a step grid's or a curve's slot.
    /// `None` for every other widget. A data widget binds no parameter or
    /// display value, so a slot may share its name with either.
    pub const fn data_slot(&self) -> Option<&'static str> {
        match self.kind {
            WidgetKind::Grid { .. } | WidgetKind::Curve { .. } => Some(self.bind),
            _ => None,
        }
    }
}

impl ModuleDescriptor {
    /// The number of steps the slot behind a step grid holds, when the grid
    /// is bound to a pattern slot.
    fn grid_steps(&self, widget: &Widget) -> Option<usize> {
        let slot = &self.data[self.data_index(widget.data_slot()?)?];
        match slot.kind {
            DataKind::Pattern(pattern) => Some(pattern.steps),
            _ => None,
        }
    }

    /// True when the step grid `widget` needs a scrollbar row, [`BAR_UNITS`]
    /// high: its slot holds more steps than it draws across.
    pub fn grid_scrolls(&self, widget: &Widget) -> bool {
        match widget.kind {
            WidgetKind::Grid { spec } => self
                .grid_steps(widget)
                .is_some_and(|steps| steps > usize::from(spec.across)),
            _ => false,
        }
    }

    /// Checks the step grid at widget `index`: a pattern slot of this
    /// module, one grid on it, a lane entry for each of its lanes, and
    /// lengths and playing steps that this module has and that fit.
    pub(super) fn check_grid(&self, index: usize, spec: &GridSpec) -> Result<(), &'static str> {
        let widgets = self.panel.widgets;
        let slot_name = widgets[index].bind;
        let Some(slot) = self.data_index(slot_name).map(|i| &self.data[i]) else {
            return Err("no such data slot");
        };
        // Checked before the slot, since the panel sizes the grid by it
        // whatever the slot holds.
        if spec.across == 0 || spec.across > MAX_ACROSS {
            return Err("a step grid draws 1 to 16 steps across, and no more than its slot holds");
        }
        // A slot that makes no sense is the slot check's to report.
        if slot.problem().is_some() {
            return Ok(());
        }
        let DataKind::Pattern(pattern) = slot.kind else {
            return Err("a step grid needs a pattern slot");
        };
        // Its lane names say what it is; a one-lane grid's name is its
        // caption (panel-widgets.md, Step grid, Lane names).
        if widgets[index].caption.is_some() {
            return Err("a step grid has no caption of its own: its lane names name it");
        }
        if widgets[..index].iter().any(|w| w.data_slot() == Some(slot_name)) {
            return Err("a slot has one step grid on a panel");
        }
        if spec.lanes.len() != pattern.lanes.len() {
            return Err("a step grid names each lane of its slot, in order");
        }
        if usize::from(spec.across) > pattern.steps {
            return Err("a step grid draws 1 to 16 steps across, and no more than its slot holds");
        }
        for lane in spec.lanes {
            if lane.label.trim().is_empty() {
                return Err("each lane of a step grid needs a label");
            }
            if let Some(length) = lane.length {
                let fits = self
                    .param_index(length)
                    .map(|i| &self.params[i])
                    .is_some_and(|p| p.options.integer && p.min >= 1.0 && p.max <= pattern.steps as f32);
                if !fits {
                    return Err("a lane's length is a whole-number parameter from 1 up to the steps its slot holds");
                }
            }
            if let Some(playing) = lane.playing {
                let Some(display) = self.displays.iter().find(|d| d.name == playing) else {
                    return Err("a lane's playing step is a display value of this module");
                };
                // Reading a trigger takes it, so only the watcher may.
                if display.kind == DisplayKind::Trigger {
                    return Err("a lane's playing step cannot be a trigger, because reading one takes it");
                }
            }
        }
        Ok(())
    }

    /// Checks the attribute picker at widget `index`: a step grid on its
    /// slot, declared after it, whose slot gives each step attributes, and
    /// no other picker on that grid. Overlap is the panel's check.
    pub(super) fn check_grid_show(&self, index: usize) -> Result<(), &'static str> {
        let widgets = self.panel.widgets;
        let slot_name = widgets[index].bind;
        let Some(grid) = widgets.iter().position(|w| w.data_slot() == Some(slot_name)) else {
            return Err("an attribute picker needs a step grid on its slot");
        };
        if grid < index {
            return Err("an attribute picker comes before its step grid, so Tab reaches it first");
        }
        let has_attributes = self
            .data_index(slot_name)
            .map(|i| &self.data[i])
            .is_some_and(|slot| matches!(slot.kind, DataKind::Pattern(pattern) if pattern.attributes));
        if !has_attributes {
            return Err("an attribute picker needs a slot whose steps have attributes");
        }
        if widgets[..index].iter().any(|w| w.shows_grid() == Some(slot_name)) {
            return Err("a step grid has one attribute picker");
        }
        Ok(())
    }

    /// Checks the chord list at widget `index`, editing `field`: a step
    /// grid on its slot, declared before it, whose lanes are all chord
    /// lanes, and no other list for `field` on that grid. Overlap is the
    /// panel's check.
    pub(super) fn check_chord_field(&self, index: usize, field: ChordField) -> Result<(), &'static str> {
        let widgets = self.panel.widgets;
        let slot_name = widgets[index].bind;
        let Some(grid) = widgets.iter().position(|w| w.data_slot() == Some(slot_name)) else {
            return Err("a chord list needs a step grid on its slot");
        };
        if grid > index {
            return Err("a chord list comes after its step grid, so Tab reaches the grid first");
        }
        let chords = self.data_index(slot_name).map(|i| &self.data[i]).is_some_and(|slot| {
            matches!(slot.kind, DataKind::Pattern(pattern)
                    if !pattern.lanes.is_empty() && pattern.lanes.iter().all(|lane| *lane == LaneKind::Chords))
        });
        if !chords {
            return Err("a chord list needs a step grid whose lanes are chord lanes");
        }
        if widgets[..index]
            .iter()
            .any(|w| w.picks_chord() == Some((slot_name, field)))
        {
            return Err("a step grid has one chord list for each field");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
