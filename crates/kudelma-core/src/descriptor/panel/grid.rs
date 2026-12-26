//! The step grid on a panel: its binding to a pattern slot, and the
//! registry's checks of it (panel-widgets.md, Step grid).

#![expect(
    clippy::disallowed_methods,
    reason = "edge: checks and reads a descriptor's own panel and face data (ADR-0080)"
)]

use super::{Widget, WidgetKind};
use crate::descriptor::{DataKind, FaceDraw, LaneKind, ModuleDescriptor, PatternSpec};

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

/// Canvas units in a grid unit, for a ring's sizes, which no whole number
/// of grid units gives. At 100% zoom a canvas unit is a pixel.
const UNIT: u32 = 20;

/// How deep a ring's cells are, in canvas units: a control's grip,
/// 32 px, over the 24 px target of WCAG 2.2, SC 2.5.8.
const RING_CELL_DEPTH: u32 = 32;

/// Between one ring's cells and the next ring's, in canvas units: twice the
/// gap between steps, so the eye joins the cells of a ring.
const RING_GAP: u32 = 8;

/// The length a cell takes round the innermost ring's inner edge, in canvas
/// units: the 32 px cell and the gap beside it.
const RING_CELL_PITCH: u32 = 36;

/// The least radius of the hole in the middle of a ring grid, in canvas
/// units: it holds the names of [`MAX_RING_LANES`] lanes.
const RING_HOLE: u32 = 60;

/// From the first ring's cells to the grid's edge, in canvas units: the
/// playing step's strip.
const RING_MARGIN: u32 = 5;

/// Most steps a ring draws round its circle. A ring shows its whole slot,
/// so its `across` is its slot's steps, up to this. The circle grows with
/// its steps, so every cell stays a 24 px target.
pub const MAX_RING_STEPS: u8 = 32;

/// Cells in the keys layout with a tuning of 12 steps: the keys of one
/// octave.
pub const KEYS: u8 = 12;

/// Width and height in grid units of the keys layout, without its caption's
/// row: seven lower keys of two units, and from the top a row of marks, two
/// of upper keys, three of lower keys, and a row of marks.
pub const KEYS_UNITS: (u8, u8) = (14, 7);

/// Most bars the bars layout draws: every step a pattern slot can hold.
pub const MAX_BARS: u8 = crate::Pattern::MAX_STEPS as u8;

/// The least room one bar has across, in canvas units: a bar of 4 and a gap
/// of 2, so two bars never run together.
const BAR_ROOM: u32 = 6;

/// The room between a bars grid's well and its bars at both ends together,
/// in canvas units, as the canvas draws it (`faces.levels.pad` twice).
const BARS_PADDING: u32 = 24;

/// The least height of the bars layout's well in grid units. Inside its
/// padding each decibel of the 60 then has a pixel at 100% zoom.
const BARS_LEAST_HEIGHT: u8 = 5;

/// Most lanes a step grid in the ring layout draws: rings inside each
/// other, the first lane outermost (panel-widgets.md, Step grid, Layouts).
pub const MAX_RING_LANES: usize = 4;

/// Where a step grid draws its cells. Gestures, keys, screen reader text,
/// and data are the same in every layout (panel-widgets.md, Step grid,
/// Layouts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridLayout {
    /// Each lane a row of cells, left to right: the default.
    #[default]
    Rows,
    /// Each lane a ring of cells, clockwise from the top, the first lane
    /// outermost. It draws gate lanes only, up to [`MAX_RING_LANES`] of them,
    /// and every step its slot holds, so it never scrolls.
    Ring,
    /// One gate lane as a set of notes, one cell for each step of the
    /// patch's tuning. With 12 steps the cells are set out as the keys of one
    /// octave of a piano. With any other number they are one row, in the same
    /// size. The first cell is the tuning's reference pitch class, C.
    Keys,
    /// One value lane as a row of level bars on one well, every step its
    /// slot holds, so it never scrolls. The slot holds plain gain, and a
    /// bar's height is in decibels (panel-widgets.md, Step grid, The bars
    /// layout).
    Bars {
        /// The well's width in grid units.
        width: u8,
        /// The well's height in grid units.
        height: u8,
    },
}

/// The level bar `step` of a bars grid sounds at now, as a plain gain: a
/// pure function of the module's parameter values, the step from 0, and the
/// gain the slot holds for it.
pub type SoundingLevel = fn(&[f32], usize, f32) -> f32;

/// What one cell along a lane of a step grid is, which its texts say:
/// "Step 3 of 16" or "Partial 3 of 16" (panel-widgets.md, Step grid, What a
/// cell is called).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridUnit {
    /// A step in time: the default.
    #[default]
    Step,
    /// A partial of a tone, the first the lowest.
    Partial,
}

/// What a step grid shows of its pattern slot. The widget's `bind` names
/// the slot.
#[derive(Debug, Clone, Copy)]
pub struct GridSpec {
    /// One entry for each lane of the slot, in the slot's order.
    pub lanes: &'static [GridLane],
    /// Steps drawn across, 1 to [`MAX_ACROSS`], and no more than the slot
    /// holds. A slot with more steps scrolls sideways. On a ring, the
    /// steps of its slot, up to [`MAX_RING_STEPS`]: a ring never scrolls.
    /// Bars do the same, up to [`MAX_BARS`].
    pub across: u8,
    /// Where the cells go: rows, or rings.
    pub layout: GridLayout,
    /// What says which lane is drawn, on a grid that shows one lane of its
    /// slot at a time. `None` draws them all.
    pub one_of: Option<LaneChoice>,
    /// What the module does while a set of notes is empty, a whole sentence
    /// the status line adds when the last note goes off. Keys layout only.
    pub empty: &'static str,
    /// What one cell along a lane is. A keys grid's cells are notes, so it
    /// keeps the default.
    pub unit: GridUnit,
    /// The level each bar sounds at now, where the module's other parameters
    /// change it. Bars layout only.
    pub sounding: Option<SoundingLevel>,
    /// True when a "+" cell after the last step makes the lane one step
    /// longer. It has a place of its own right of the steps drawn across.
    /// Rows of one chord lane whose length is a parameter only.
    pub adds: bool,
}

/// Two grids are the same when every field is; the level functions by their
/// address, as a shape preview's.
impl PartialEq for GridSpec {
    fn eq(&self, other: &Self) -> bool {
        let level = |spec: &Self| spec.sounding.map(|level| level as usize);
        (self.lanes, self.across, self.layout, self.one_of, self.empty, self.unit)
            == (
                other.lanes,
                other.across,
                other.layout,
                other.one_of,
                other.empty,
                other.unit,
            )
            && level(self) == level(other)
            && self.adds == other.adds
    }
}

/// What says which one of its slot's lanes a step grid draws
/// (panel-widgets.md, Step grid, Layouts, Keys).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LaneChoice {
    /// The display value that says which lane is active, counted from 1.
    pub display: &'static str,
    /// The whole-number parameter that says how many lanes are in use, from
    /// the first.
    pub count: &'static str,
}

/// Grid units of a tile's column of lane names, where the lanes say what
/// they are for: a number and a short word, "2 Pitch".
pub const KIND_UNITS: u8 = 3;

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
    /// from 1, if one does. 0 says that none plays.
    pub playing: Option<&'static str>,
    /// In the keys layout, the whole-number parameter that says which cell
    /// is the root, counted from 0, if one does. The grid marks it at the
    /// parameter's base value.
    pub root: Option<&'static str>,
    /// The parameter whose choices name what the lane is for, such as
    /// "Pitch", if one does. The tile then has a column that says each
    /// lane's number and its choice.
    pub kind: Option<&'static str>,
}

impl GridLane {
    /// A lane called `label`, with every step of the slot drawn and no
    /// playing step.
    pub const fn new(label: &'static str) -> Self {
        Self {
            label,
            length: None,
            playing: None,
            root: None,
            kind: None,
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

    /// This lane, with its root from the parameter `param`.
    pub const fn root(mut self, param: &'static str) -> Self {
        self.root = Some(param);
        self
    }

    /// This lane, named on the tile by the choice the parameter `param` has.
    pub const fn kind(mut self, param: &'static str) -> Self {
        self.kind = Some(param);
        self
    }
}

impl GridSpec {
    /// A grid of `lanes`, `across` steps wide, in rows.
    pub const fn new(lanes: &'static [GridLane], across: u8) -> Self {
        Self {
            lanes,
            across,
            layout: GridLayout::Rows,
            one_of: None,
            empty: "",
            unit: GridUnit::Step,
            sounding: None,
            adds: false,
        }
    }

    /// This grid, with a "+" cell that adds a step.
    pub const fn adding(mut self) -> Self {
        self.adds = true;
        self
    }

    /// This grid, drawn as rings.
    pub const fn ring(mut self) -> Self {
        self.layout = GridLayout::Ring;
        self
    }

    /// This grid, whose cells are the partials of a tone.
    pub const fn partials(mut self) -> Self {
        self.unit = GridUnit::Partial;
        self
    }

    /// A grid in the keys layout: one lane as a set of notes.
    pub const fn keys(lanes: &'static [GridLane]) -> Self {
        Self {
            lanes,
            across: KEYS,
            layout: GridLayout::Keys,
            one_of: None,
            empty: "",
            unit: GridUnit::Step,
            sounding: None,
            adds: false,
        }
    }

    /// A grid in the bars layout: one value lane of `steps` levels, all its
    /// slot holds, on a well `width` by `height` grid units.
    pub const fn bars(lanes: &'static [GridLane], steps: u8, (width, height): (u8, u8)) -> Self {
        Self {
            layout: GridLayout::Bars { width, height },
            ..Self::new(lanes, steps)
        }
    }

    /// This bars grid, whose bars also show the level `level` says each
    /// sounds at now.
    pub const fn sounding(mut self, level: SoundingLevel) -> Self {
        self.sounding = Some(level);
        self
    }

    /// This keys grid, drawing one lane of its slot at a time: the one the
    /// display value `display` says, of as many as the parameter `count` says.
    pub const fn one_of(mut self, display: &'static str, count: &'static str) -> Self {
        self.one_of = Some(LaneChoice { display, count });
        self
    }

    /// This keys grid, whose module does what the sentence `says` while the
    /// set has no notes.
    pub const fn empty(mut self, says: &'static str) -> Self {
        self.empty = says;
        self
    }

    /// The lanes the grid draws at once: one of them on a grid that shows
    /// one at a time, else all.
    pub const fn drawn_lanes(&self) -> usize {
        if self.one_of.is_some() { 1 } else { self.lanes.len() }
    }

    /// From a ring grid's centre to the inner edge of lane `lane`'s cells,
    /// in canvas units: the first lane outermost, the rings
    /// `RING_GAP` apart. The innermost ring is long enough at its inner
    /// edge for `across` cells of `RING_CELL_PITCH`, and leaves a hole of
    /// at least `RING_HOLE` for the lanes' names.
    pub const fn ring_inner(&self, lane: usize) -> u32 {
        // The circle's length, 2πr, holds the cells: r ≥ across × pitch
        // ÷ 2π, in thousandths so the sum stays whole.
        let need = (self.across as u32 * RING_CELL_PITCH * 1000).div_ceil(6283);
        let innermost = if need < RING_HOLE { RING_HOLE } else { need };
        let outside = self.lanes.len().saturating_sub(1).saturating_sub(lane) as u32;
        innermost.saturating_add(outside.saturating_mul(RING_CELL_DEPTH + RING_GAP))
    }

    /// Half the side of a ring grid's square, in grid units: the first
    /// ring's cells, and the playing step's strip past them.
    pub const fn ring_half_units(&self) -> u8 {
        let reach = self
            .ring_inner(0)
            .saturating_add(RING_CELL_DEPTH + RING_MARGIN)
            .div_ceil(UNIT);
        if reach > u8::MAX as u32 { u8::MAX } else { reach as u8 }
    }

    /// Grid units of a tile's column of lane names: `KIND_UNITS` where the
    /// lanes say what they are for, else none (panel-widgets.md, Step grid,
    /// Lane names).
    pub const fn kind_units(&self) -> u8 {
        if self.lanes.len() > 1 && self.lanes[0].kind.is_some() {
            KIND_UNITS
        } else {
            0
        }
    }

    /// Rows under the cells for the caption: one on a grid of one lane,
    /// whose lane's name is its caption, as a knob's sits under the knob.
    pub const fn caption_rows(&self) -> u8 {
        if self.drawn_lanes() == 1 { 1 } else { 0 }
    }

    /// Width and height in grid units, with no scrollbar: two units a step
    /// across, or groups of square cells with more than one lane, two a lane, one row above for
    /// the playing step's marker, and the caption's row of a one-lane grid.
    pub const fn size(&self) -> (u8, u8) {
        if matches!(self.layout, GridLayout::Ring) {
            let side = self.ring_half_units().saturating_mul(2);
            return (side, side.saturating_add(self.caption_rows()));
        }
        if matches!(self.layout, GridLayout::Keys) {
            return (KEYS_UNITS.0, KEYS_UNITS.1.saturating_add(self.caption_rows()));
        }
        if let GridLayout::Bars { width, height } = self.layout {
            // The row under the well holds the expand mark.
            return (width, height.saturating_add(self.caption_rows()));
        }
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
        let width = if lanes > 1 {
            // Square cells, 36 units apart, with 8 units more after each
            // fourth (panel-widgets.md, Step grid, Cells).
            let across = self.across as u32;
            let units = (across * 36 + across.saturating_sub(1) / 4 * 8).div_ceil(UNIT);
            let units = units + self.kind_units() as u32;
            if units > u8::MAX as u32 { u8::MAX } else { units as u8 }
        } else {
            // The "+" cell's place is one step more.
            CELL_UNITS.saturating_mul(self.across.saturating_add(self.adds as u8))
        };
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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
            height: None,
            letter: None,
            level: false,
            joined: None,
            beside: None,
            driven: None,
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

/// Why a bars grid's steps are refused.
const BARS_STEPS: &str = "a bars grid draws 1 to 64 bars, and every step its slot holds";

/// Checks what only the bars layout asks of its grid `spec`, on a well of
/// `width` by `height` grid units, and of its slot `pattern`.
fn check_bars(spec: &GridSpec, pattern: &PatternSpec, (width, height): (u8, u8)) -> Result<(), &'static str> {
    if !matches!(pattern.lanes, [LaneKind::Values]) {
        return Err("a bars grid shows one value lane: each bar is one level");
    }
    if usize::from(spec.across) != pattern.steps {
        return Err(BARS_STEPS);
    }
    if pattern.attributes {
        return Err("a bars grid has no step attributes: a level has no chance, repeat, or accent");
    }
    if spec.lanes.iter().any(|lane| lane.playing.is_some()) {
        return Err("a bars grid has no playing step: its levels all sound at once");
    }
    if u32::from(width) * UNIT < u32::from(spec.across) * BAR_ROOM + BARS_PADDING || height < BARS_LEAST_HEIGHT {
        return Err("a bars grid needs 6 units across for each bar beside its padding, and 5 grid units of height");
    }
    Ok(())
}

impl ModuleDescriptor {
    /// The bars right under waveform face `widget`, on the same edges, and
    /// how many grid units high they are: the two share one well
    /// (module-faces.md, The Waveform face).
    pub fn bars_below(&self, widget: &Widget) -> Option<(&Widget, u8)> {
        let face = widget.face_spec()?;
        if !matches!(face.draws, FaceDraw::Waveform(_)) {
            return None;
        }
        let (wide, high) = self.widget_size(widget);
        self.panel.widgets.iter().find_map(|w| match w.kind {
            WidgetKind::Grid { spec } => match spec.layout {
                GridLayout::Bars { width, height } if width == wide && w.x == widget.x && w.y == widget.y + high => {
                    Some((w, height))
                }
                _ => None,
            },
            _ => None,
        })
    }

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
            // Its size holds a row's scrollbar already, and the tuning says
            // whether there is one.
            WidgetKind::Grid { spec } if spec.layout == GridLayout::Keys => false,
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
        let most = match spec.layout {
            GridLayout::Ring => MAX_RING_STEPS,
            GridLayout::Bars { .. } => MAX_BARS,
            _ => MAX_ACROSS,
        };
        if spec.across == 0 || spec.across > most {
            if spec.layout == GridLayout::Ring {
                return Err("a ring draws 1 to 32 steps, and every step its slot holds");
            }
            if matches!(spec.layout, GridLayout::Bars { .. }) {
                return Err(BARS_STEPS);
            }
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
        if spec.layout == GridLayout::Ring && usize::from(spec.across) != pattern.steps {
            return Err("a ring draws 1 to 32 steps, and every step its slot holds");
        }
        if usize::from(spec.across) > pattern.steps {
            return Err("a step grid draws 1 to 16 steps across, and no more than its slot holds");
        }
        if spec.layout == GridLayout::Ring {
            if pattern.lanes.iter().any(|lane| *lane != LaneKind::Gates) {
                return Err(
                    "a ring draws gate lanes only: a value is set by height, and a ring has no single up and down",
                );
            }
            if spec.lanes.len() > MAX_RING_LANES {
                return Err("a ring grid draws 1 to 4 lanes");
            }
        }
        if spec.layout == GridLayout::Keys {
            if pattern.lanes.iter().any(|lane| *lane != LaneKind::Gates) || spec.drawn_lanes() != 1 {
                return Err("a keys grid shows one gate lane: each key is in the set or out of it");
            }
            if pattern.steps != kudelma_theory::MAX_CLASSES {
                return Err("a keys grid's slot holds 64 steps, one for each step the longest tuning can have");
            }
            if pattern.attributes {
                return Err("a keys grid has no step attributes: a note in a set has no chance, repeat, or accent");
            }
            if spec.lanes.iter().any(|lane| lane.length.is_some()) {
                return Err("a keys grid has no length: every key can be in the set");
            }
        }
        if let GridLayout::Bars { width, height } = spec.layout {
            check_bars(spec, &pattern, (width, height))?;
        } else if spec.sounding.is_some() {
            return Err("only a bars grid shows the levels as they sound");
        }
        if spec.layout != GridLayout::Keys && (spec.one_of.is_some() || !spec.empty.is_empty()) {
            return Err("only a keys grid draws one lane at a time, or says what an empty set does");
        }
        if spec.layout == GridLayout::Keys && spec.unit != GridUnit::Step {
            return Err("a keys grid's cells are notes, so they have no other name");
        }
        if let Some(choice) = spec.one_of {
            if !(self.displays.iter()).any(|d| d.name == choice.display && d.kind.is_latest()) {
                return Err("the lane a grid draws is a display value of this module, and not a trigger or gate");
            }
            let fits = self
                .param_index(choice.count)
                .map(|i| &self.params[i])
                .is_some_and(|p| p.options.integer && p.min >= 1.0 && p.max <= spec.lanes.len() as f32);
            if !fits {
                return Err("how many lanes are in use is a whole-number parameter from 1 up to the slot's lanes");
            }
            // Its light reads which lane is active, not a playing step.
            if spec.lanes.iter().any(|lane| lane.playing.is_some()) {
                return Err("a grid that draws one lane at a time has no playing step");
            }
        }
        if spec.adds {
            let one_chord_lane = matches!(pattern.lanes, [LaneKind::Chords]) && spec.layout == GridLayout::Rows;
            if !one_chord_lane || spec.lanes[0].length.is_none() {
                return Err("only rows of one chord lane, whose length is a parameter, have a cell that adds a step");
            }
        }
        for lane in spec.lanes {
            if let Some(root) = lane.root {
                if spec.layout != GridLayout::Keys {
                    return Err("only a keys grid marks a root");
                }
                let fits = self
                    .param_index(root)
                    .map(|i| &self.params[i])
                    .is_some_and(|p| p.options.integer && p.min >= 0.0 && p.max < pattern.steps as f32);
                if !fits {
                    return Err("a keys grid's root is a whole-number parameter from 0 up to its last key");
                }
            }
            if lane.label.trim().is_empty() {
                return Err("each lane of a step grid needs a label");
            }
            if let Some(kind) = lane.kind {
                let named = (self.param_index(kind)).is_some_and(|i| !self.params[i].options.choices.is_empty());
                if !named || spec.layout != GridLayout::Rows || spec.lanes.len() < 2 {
                    return Err("a lane's kind is a parameter with named choices, on rows of several lanes");
                }
            }
            if lane.kind.is_some() != spec.lanes[0].kind.is_some() {
                return Err("every lane of a step grid says its kind, or none does");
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
                // Reading a trigger or gate takes its latch, so only the watcher may.
                if display.kind.latches() {
                    return Err("a lane's playing step cannot be a trigger or gate, because reading one takes it");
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
