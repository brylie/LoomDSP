//! Pictures of data widgets (panel-widgets.md, Shapes and data): a step
//! grid's cells, drawn from plain data the app gives.
//!
//! Each grid's picture is kept until its data, its place, or the style
//! changes, and then only that grid's is built again. The pictures have a
//! buffer of their own on the GPU, so turning a knob never rebuilds a grid,
//! and a grid that changes never rebuilds the controls.

use crate::GridAttribute;
use crate::curve_view::{CurveData, CurveLayout, CurvePicture, curve_picture};
use crate::gpu::BuildKey;
use crate::scene::{GRID, Scene, WidgetViewKind, next_generation};
use crate::stats::{Counter, count};
use crate::trace::Segment;
use loom_style::Style;
use loom_ui::paint::Shape;
use loom_ui_core::{Color, Point, Rect, Size};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

#[cfg(test)]
mod tests;

/// Grid units a step grid gives each step across and each lane down: 30 px
/// at 100% zoom, so a cell is a 24 px target with room around it.
pub const CELL_UNITS: u8 = 2;

/// Grid units of the column of lane names to the left of the lanes, on a
/// grid with more than one lane, as the panel description has it.
pub const LABEL_UNITS: u8 = 3;

/// Grid units of the row under a grid that scrolls, which holds its
/// scrollbar: as tall as a lane, as the panel description has it.
pub const BAR_UNITS: u8 = 2;

/// Width of each of a scrollbar's step arrows, in canvas units: the least
/// pointer target at 100% zoom, 24 px (WCAG 2.2, SC 2.5.8).
pub const BAR_ARROW: f32 = crate::scene::TARGET;

/// Where a step grid is and how far it is scrolled: its top left corner,
/// and the step its first column shows. Each lane's step `first` is drawn
/// in the first column, and steps before it or past the last column are
/// out of view (panel-widgets.md, Step grid, Scrolling).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridPlace {
    /// The grid's top left corner.
    pub origin: Point,
    /// The step drawn in the first column.
    pub first: usize,
}

impl GridPlace {
    /// A grid at `origin`, scrolled to show step `first` first.
    pub fn new(origin: Point, first: usize) -> Self {
        Self { origin, first }
    }
}

/// A part of a step grid's scrollbar (panel-widgets.md, Step grid,
/// Scrolling).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarPart {
    /// The arrow at the left: one step back.
    Back,
    /// The arrow at the right: one step on.
    Forward,
    /// The track before the thumb: a page back.
    PageBack,
    /// The track after the thumb: a page on.
    PageForward,
    /// The thumb, which drags.
    Thumb,
}

/// Where a scrollbar's parts are, in canvas units: its arrows, its track
/// between them, and its thumb on the track.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarParts {
    /// The whole row, which takes the pointer.
    pub row: Rect,
    /// The arrow at the left.
    pub back: Rect,
    /// The arrow at the right.
    pub forward: Rect,
    /// The room between the arrows that the thumb moves along.
    pub track: Rect,
    /// The thumb: as long as the share of the steps in view.
    pub thumb: Rect,
}

/// What one lane of a step grid holds, from its slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneForm {
    /// Steps that are on or off: a cell is filled when on.
    Gates,
    /// Values from 0 to 1: a cell holds a bar as high as its value.
    Values,
    /// Both: a bar for the value, filled when the gate is on and hollow
    /// when it is off.
    Both,
    /// Chords, read-only here: a cell is filled when it holds a chord.
    Chords,
}

/// One lane of a step grid, as the panel declares it.
#[derive(Debug, Clone, PartialEq)]
pub struct GridLaneView {
    /// What the lane is: its name in the column of lane names, and for
    /// hover text and a screen reader.
    pub label: String,
    /// What it holds.
    pub form: LaneForm,
}

/// A step grid on a panel: what stays the same while the panel does.
#[derive(Debug, Clone, PartialEq)]
pub struct GridView {
    /// Its lanes, top first.
    pub lanes: Vec<GridLaneView>,
    /// Steps drawn across.
    pub across: u8,
    /// True when its slot holds more steps than it draws across, so a row
    /// [`BAR_UNITS`] high under the lanes holds a scrollbar.
    pub scrolls: bool,
    /// True when chord lists below it edit its chord cells (p2-modules.md,
    /// The chord picker): Delete clears a chord cell, and the status line
    /// says the lists set the chord.
    pub picker: bool,
}

impl GridView {
    /// Grid units of the column of lane names: [`LABEL_UNITS`] with more
    /// than one lane. A grid of one lane has none: its lane's name is its
    /// caption, in a row under its cells.
    pub fn label_units(&self) -> u8 {
        if self.lanes.len() > 1 { LABEL_UNITS } else { 0 }
    }

    /// Width and height in grid units: the column of lane names, two a step
    /// and a lane, a row above for the playing step's marker, one below for
    /// a scrollbar, and the caption's row under a grid of one lane.
    pub fn size(&self) -> (u8, u8) {
        let lanes = u8::try_from(self.lanes.len()).unwrap_or(u8::MAX);
        let caption = u8::from(self.lanes.len() == 1);
        let bar = if self.scrolls { BAR_UNITS } else { 0 };
        let height = CELL_UNITS * lanes + 1 + bar + caption;
        (self.label_units() + CELL_UNITS * self.across, height)
    }

    /// The room for a lane's name in the column, in canvas units: none on a
    /// grid with no column.
    pub fn name_width(&self) -> f32 {
        (f32::from(self.label_units()) * GRID - crate::tile_text::GAP).max(0.0)
    }

    /// Lane `lane`'s name as the column shows it: whole when it fits, else
    /// cut with "…", as a safety net. The hover text gives it whole.
    pub fn lane_name(&self, lane: usize) -> std::borrow::Cow<'_, str> {
        crate::fit_label(&self.lanes[lane].label, self.name_width(), crate::tile_text::LABEL_SIZE)
    }

    /// The box of lane `lane`'s name in the column of lane names, on a grid
    /// whose top left corner is at `origin`.
    pub fn name_rect(&self, origin: Point, lane: usize) -> Rect {
        let side = f32::from(CELL_UNITS) * GRID;
        let top = self.lane_origin(origin, lane).y;
        Rect::new(
            Point::new(origin.x, top),
            Size::new(f32::from(self.label_units()) * GRID, side),
        )
    }

    /// The lane whose name is at `point`, on a grid whose top left corner is
    /// at `origin`. `None` off the column, and on a grid with no column.
    pub fn name_at(&self, origin: Point, point: Point) -> Option<usize> {
        (0..self.lanes.len()).find(|&lane| {
            let rect = self.name_rect(origin, lane);
            rect.contains(point)
        })
    }

    /// Where lane `lane`'s cells start, from the grid's top left corner at
    /// `origin`: right of the column of lane names, under the marker row.
    pub fn lane_origin(&self, origin: Point, lane: usize) -> Point {
        let side = f32::from(CELL_UNITS) * GRID;
        Point::new(
            origin.x + f32::from(self.label_units()) * GRID,
            origin.y + GRID + lane as f32 * side,
        )
    }

    /// The square of step `step` in lane `lane`, the cell and its inset, on a
    /// grid at `place`. A step out of view is placed where it would be, left
    /// of the first column or right of the last.
    pub fn cell_rect(&self, place: GridPlace, lane: usize, step: usize) -> Rect {
        let side = f32::from(CELL_UNITS) * GRID;
        let start = self.lane_origin(place.origin, lane);
        let column = step as f32 - place.first as f32;
        Rect::new(Point::new(start.x + column * side, start.y), Size::new(side, side))
    }

    /// The most steps any lane of `data` draws: how far the grid can scroll.
    pub fn extent(data: &GridData) -> usize {
        data.lanes.iter().map(Vec::len).max().unwrap_or(0)
    }

    /// The last step the first column can show for `data`: none when every
    /// lane's drawn steps fit across (panel-widgets.md, Step grid,
    /// Scrolling).
    pub fn last_first(&self, data: &GridData) -> usize {
        Self::extent(data).saturating_sub(usize::from(self.across))
    }

    /// True when the grid has a scrollbar and a lane draws more steps than
    /// fit across, so it has somewhere to scroll.
    pub fn can_scroll(&self, data: &GridData) -> bool {
        self.scrolls && self.last_first(data) > 0
    }

    /// The steps of lane `lane` in view, on a grid at `place` that shows
    /// `data`: from the first column to the last, and no farther than the
    /// lane draws.
    pub fn in_view(&self, place: GridPlace, data: &GridData, lane: usize) -> std::ops::Range<usize> {
        let drawn = data.lanes.get(lane).map_or(0, Vec::len);
        let end = drawn.min(place.first + usize::from(self.across));
        place.first.min(end)..end
    }

    /// The drawn cell in view whose square holds `point`, as (lane, step),
    /// on a grid at `place` that shows `data`. `None` on the column of lane
    /// names, the marker row, the rows under the lanes, and past a lane's
    /// drawn steps, where no cell is drawn.
    pub fn cell_at(&self, place: GridPlace, data: &GridData, point: Point) -> Option<(usize, usize)> {
        let side = f32::from(CELL_UNITS) * GRID;
        let start = self.lane_origin(place.origin, 0);
        let (x, y) = ((point.x - start.x) / side, (point.y - start.y) / side);
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let (lane, column) = (y as usize, x as usize);
        if lane >= self.lanes.len() || column >= usize::from(self.across) {
            return None;
        }
        let step = place.first + column;
        self.in_view(place, data, lane).contains(&step).then_some((lane, step))
    }

    /// The gap after lane `lane`'s last drawn cell, to the right edge of the
    /// cells, on a grid at `place` that shows `data`: where its length mark
    /// is drawn and hovers. `None` for a lane that draws every step of its
    /// slot, and while the gap is out of view (panel-widgets.md, Step grid,
    /// Length mark).
    pub fn mark_rect(&self, place: GridPlace, data: &GridData, lane: usize) -> Option<Rect> {
        let side = f32::from(CELL_UNITS) * GRID;
        let drawn = data.lanes.get(lane)?.len();
        let end = place.first + usize::from(self.across);
        if lane >= self.lanes.len() || drawn >= *data.steps.get(lane)? || drawn < place.first || drawn >= end {
            return None;
        }
        let gap = self.cell_rect(place, lane, drawn);
        Some(Rect::new(gap.position(), Size::new((end - drawn) as f32 * side, side)))
    }

    /// The lane whose length mark's gap holds `point`, on a grid at `place`
    /// that shows `data`.
    pub fn mark_at(&self, place: GridPlace, data: &GridData, point: Point) -> Option<usize> {
        (0..self.lanes.len()).find(|&lane| self.mark_rect(place, data, lane).is_some_and(|gap| gap.contains(point)))
    }

    /// The step of lane `lane` under `x`, clamped to its drawn steps in
    /// view, for a drag that runs along a lane: the pointer may be past
    /// either end, or on another lane, and the drag still stays in its lane.
    /// `None` when the lane draws no step in view.
    pub fn step_along(&self, place: GridPlace, data: &GridData, lane: usize, x: f32) -> Option<usize> {
        let side = f32::from(CELL_UNITS) * GRID;
        let view = self.in_view(place, data, lane);
        let last = view.end.checked_sub(1).filter(|&last| last >= view.start)?;
        let along = ((x - self.lane_origin(place.origin, lane).x) / side).floor();
        Some(if along < 0.0 {
            view.start
        } else {
            (place.first + along as usize).min(last)
        })
    }

    /// Where the pointer at `x` is beside a grid at `place`, during a paint
    /// or a draw: -1 left of the cells, 1 right of them, and 0 over them.
    /// Autoscroll steps that way while it is not 0 (panel-widgets.md, Step
    /// grid, Scrolling).
    pub fn beside(&self, place: GridPlace, x: f32) -> i8 {
        let start = self.lane_origin(place.origin, 0).x;
        let end = start + f32::from(self.across) * f32::from(CELL_UNITS) * GRID;
        if x < start {
            -1
        } else if x >= end {
            1
        } else {
            0
        }
    }

    /// The scrollbar's row under the lanes, on a grid at `origin`: the
    /// cells' width, [`BAR_UNITS`] high. `None` on a grid with no scrollbar.
    pub fn bar_row(&self, origin: Point) -> Option<Rect> {
        if !self.scrolls {
            return None;
        }
        let side = f32::from(CELL_UNITS) * GRID;
        let start = self.lane_origin(origin, self.lanes.len());
        Some(Rect::new(
            start,
            Size::new(f32::from(self.across) * side, f32::from(BAR_UNITS) * GRID),
        ))
    }

    /// Where the scrollbar's parts are, on a grid at `place` that shows
    /// `data`: `None` while it has nowhere to scroll, when its row stays
    /// empty, as a scroll container's gutter does. `thickness` is the
    /// track's and the thumb's height, and `least` the shortest thumb.
    pub fn bar_parts(&self, place: GridPlace, data: &GridData, thickness: f32, least: f32) -> Option<BarParts> {
        if !self.can_scroll(data) {
            return None;
        }
        let row = self.bar_row(place.origin)?;
        let arrow = BAR_ARROW.min(row.width / 3.0);
        let back = Rect::new(row.position(), Size::new(arrow, row.height));
        let forward = Rect::new(
            Point::new(row.x + row.width - arrow, row.y),
            Size::new(arrow, row.height),
        );
        let thickness = thickness.min(row.height);
        let track = Rect::new(
            Point::new(row.x + arrow, row.center_y() - thickness * 0.5),
            Size::new((row.width - 2.0 * arrow).max(0.0), thickness),
        );
        let (extent, across, last) = (Self::extent(data), usize::from(self.across), self.last_first(data));
        let long = (track.width * across as f32 / extent as f32).max(least.min(track.width));
        let at = track.x + (track.width - long) * place.first.min(last) as f32 / last as f32;
        let thumb = Rect::new(Point::new(at, track.y), Size::new(long, thickness));
        Some(BarParts {
            row,
            back,
            forward,
            track,
            thumb,
        })
    }

    /// The part of the scrollbar under `point`, on a grid at `place` that
    /// shows `data`, with `bar_parts`' sizes. The whole height of the row
    /// takes the pointer, so the thin track is easy to hit.
    pub fn bar_at(
        &self,
        place: GridPlace,
        data: &GridData,
        (thickness, least): (f32, f32),
        point: Point,
    ) -> Option<BarPart> {
        let parts = self.bar_parts(place, data, thickness, least)?;
        if !parts.row.contains(point) {
            return None;
        }
        Some(if parts.back.contains(point) {
            BarPart::Back
        } else if parts.forward.contains(point) {
            BarPart::Forward
        } else if point.x < parts.thumb.x {
            BarPart::PageBack
        } else if point.x >= parts.thumb.x + parts.thumb.width {
            BarPart::PageForward
        } else {
            BarPart::Thumb
        })
    }

    /// The value the height `y` stands for in lane `lane`: 1 at the top of a
    /// cell's inside and 0 at its bottom, `inset` in from its square, and
    /// clamped there, so drawing above or below the lane gives its ends.
    pub fn value_at(&self, place: GridPlace, lane: usize, y: f32, inset: f32) -> f32 {
        let side = f32::from(CELL_UNITS) * GRID;
        let top = self.lane_origin(place.origin, lane).y + inset;
        let height = (side - 2.0 * inset).max(f32::EPSILON);
        (1.0 - (y - top) / height).clamp(0.0, 1.0)
    }
}

/// What a lane's length mark says, as plain values: the app gives these
/// on every light tick, and [`crate::PanelValues::set_grid_mark`] builds
/// the words only when they change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LengthMark {
    /// The length the grid draws: the length parameter's base value.
    pub length: usize,
    /// The value playing, while a modulation moves the length.
    pub now: Option<usize>,
    /// The most steps the slot holds.
    pub most: usize,
    /// The label of the knob that sets the length, if the panel has one.
    pub knob: Option<&'static str>,
}

impl LengthMark {
    /// The mark's words, as [`length_words`] gives them.
    pub fn words(&self) -> String {
        length_words(self.length, self.now, self.most, self.knob)
    }
}

/// The words of a lane's length mark (panel-widgets.md, Step grid, Length
/// mark): "Length: 12 steps, now 10. The most is 16. Set it with the Length
/// knob." `now` is the value playing, given only while it differs from the
/// length the grid draws, and `knob` the label of the knob that sets it.
pub fn length_words(length: usize, now: Option<usize>, most: usize, knob: Option<&str>) -> String {
    let steps = if length == 1 { "step" } else { "steps" };
    let mut words = format!("Length: {length} {steps}");
    if let Some(now) = now.filter(|&now| now != length) {
        words.push_str(&format!(", now {now}"));
    }
    words.push_str(&format!(". The most is {most}."));
    if let Some(knob) = knob {
        words.push_str(&format!(" Set it with the {knob} knob."));
    }
    words
}

/// What a grid with chord lists shows while its lane has no entry, in the
/// empty row under its cells, with `step` the selected cell's, from 0: the
/// root comes first (p2-modules.md, The chord picker).
pub fn chord_prompt(step: usize) -> String {
    format!("Pick a root for step {}", step + 1)
}

/// What the description of a grid with chord lists adds while its lane has
/// no entry: where a chord is chosen.
pub const CHORD_LISTS_HINT: &str = "Tab to the lists below, choose a root.";

/// What a cell of a chord lane draws (panel-widgets.md, Step grid, Cells).
#[derive(Debug, Clone, PartialEq)]
pub enum ChordMark {
    /// A chord: filled, with its short symbol ("Am", "G7") where it fits
    /// the cell, else its root alone ("F", "Bb", "4").
    Chord {
        /// The chord's short symbol.
        symbol: String,
        /// Its root alone, which shows where the symbol does not fit.
        root: String,
    },
    /// A Rest: an outline with a short centred bar, so it never looks like
    /// an empty step.
    Rest,
    /// An empty cell that goes on with the chord before it: an outline with
    /// a thin line through its middle, the tie. A chord this build does not
    /// know plays as one, so it draws as one.
    Tie,
    /// An empty cell that plays nothing: the outline alone.
    Empty,
}

impl ChordMark {
    /// The text a chord's cell shows in a cell `room` world units wide at
    /// the cell text's size: the symbol where it fits, else the root alone
    /// where it fits, never cut with "…". `None` for a mark with no text,
    /// and where not even the root fits, as on the focused tile, which
    /// draws at Full below the Full step's zoom.
    pub fn text(&self, room: f32) -> Option<&str> {
        let fits = |text: &str| crate::scene::text_width(text, crate::tile_text::LABEL_SIZE) <= room;
        match self {
            Self::Chord { symbol, .. } if fits(symbol) => Some(symbol.as_str()),
            Self::Chord { root, .. } if fits(root) => Some(root.as_str()),
            _ => None,
        }
    }
}

/// The room a chord cell's text has, in world units, where one screen
/// pixel is `px` world units: the cell's inside, less the selected-cell mark
/// and its band on each side, which keep their width in screen pixels as
/// the mark does (the canvas input's `selected_marks`). So every cell shows
/// the same text whether or not the mark is on it, and the text never
/// touches the mark at any zoom.
pub fn chord_text_room(style: &Style, px: f32) -> f32 {
    let controls = &style.canvas.controls;
    let side = f32::from(CELL_UNITS) * GRID;
    side - 2.0 * (controls.cell_inset + (style.canvas.selection.edge + controls.edge) * px)
}

/// One cell of a step grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridCell {
    /// The gate, or whether a chord lane's step holds a chord: a Rest is
    /// not one, and is not filled.
    pub on: bool,
    /// The value, from 0 to 1.
    pub value: f32,
    /// How likely the step plays, from 0 to 1.
    pub chance: f32,
    /// How many equal parts the step has, from 1 to 4.
    pub repeat: u8,
    /// Whether the step is accented.
    pub accent: bool,
}

impl GridCell {
    /// A step with its gate off, no value, and every attribute at its
    /// default.
    pub const OFF: Self = Self {
        on: false,
        value: 0.0,
        chance: 1.0,
        repeat: 1,
        accent: false,
    };

    /// A step with gate `on` and `value`, and every attribute at its
    /// default.
    pub const fn new(on: bool, value: f32) -> Self {
        Self { on, value, ..Self::OFF }
    }

    /// True when the step holds a chance, a repeat, or an accent other than
    /// its default.
    pub fn has_attributes(&self) -> bool {
        self.chance != Self::OFF.chance || self.repeat != Self::OFF.repeat || self.accent
    }

    /// True when the attribute the view `shows` is at its default: a
    /// chance of 1, a repeat of 1, or no accent. The Value view shows no
    /// attribute, so it is always true there.
    pub fn shows_default(&self, shows: GridAttribute) -> bool {
        match shows {
            GridAttribute::Value => true,
            GridAttribute::Chance => self.chance == Self::OFF.chance,
            GridAttribute::Repeat => self.repeat == Self::OFF.repeat,
            GridAttribute::Accent => self.accent == Self::OFF.accent,
        }
    }

    /// True when the step holds an attribute other than its default that
    /// the view `shows` does not draw: what the tick marks.
    pub fn hides_attributes(&self, shows: GridAttribute) -> bool {
        GridAttribute::ALL
            .into_iter()
            .filter(|&attribute| attribute != shows)
            .any(|attribute| !self.shows_default(attribute))
    }
}

/// What a step grid shows now: for each lane, its drawn steps. A lane is as
/// long as its length parameter's base value, so steps past it are not
/// drawn and keep their data.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GridData {
    /// Each lane's drawn cells, from its first step.
    pub lanes: Vec<Vec<GridCell>>,
    /// Each lane's steps in its slot: the most its length can draw. A lane
    /// that draws fewer has a length mark after its last drawn cell.
    pub steps: Vec<usize>,
    /// Each chord lane's cells in words, one for each drawn step: its
    /// entry, or what an empty cell plays ("continues A minor"); empty for a
    /// lane of another kind. The app writes them, so the hover text builds
    /// none. A grid whose app gives no words has `None` for each step.
    pub chords: Vec<Vec<Option<String>>>,
    /// Each chord lane's cells as they draw, one for each drawn step; empty
    /// for a lane of another kind, and for a grid whose app gives none,
    /// which draws a chord cell filled when it holds a chord.
    pub chord_marks: Vec<Vec<ChordMark>>,
    /// What every cell shows and edits, as the grid's attribute picker
    /// says: Value on a grid with none.
    pub shows: crate::GridAttribute,
}

impl GridData {
    /// True when chord lane `lane` draws no entry and plays nothing: every
    /// cell it draws is [`ChordMark::Empty`]. False for a lane with no
    /// chord marks.
    pub fn chords_empty(&self, lane: usize) -> bool {
        self.chord_marks
            .get(lane)
            .is_some_and(|marks| !marks.is_empty() && marks.iter().all(|mark| *mark == ChordMark::Empty))
    }
}

/// The data of every step grid and curve in a scene, by module and widget
/// index, as the app last gave it.
#[derive(Debug)]
pub struct DataViews {
    grids: HashMap<(u32, usize), Arc<GridData>>,
    curves: HashMap<(u32, usize), Arc<CurveData>>,
    /// Each scrolled grid's first step in view; a grid with none here
    /// shows its first step first. It is view state, kept apart from the
    /// data, so a scroll builds only that grid's picture.
    firsts: HashMap<(u32, usize), usize>,
    /// Drawn from the scene's counter, so no two stores, and no two states
    /// of one store, share a generation: a store put in another's place is
    /// never taken for it.
    generation: u64,
}

impl Default for DataViews {
    fn default() -> Self {
        Self {
            grids: HashMap::new(),
            curves: HashMap::new(),
            firsts: HashMap::new(),
            generation: next_generation(),
        }
    }
}

impl DataViews {
    /// Gives the grid at widget `widget` of module `module` this data. True
    /// when it differs from what the grid had, and only then does its
    /// picture build again.
    pub fn set(&mut self, module: u32, widget: usize, data: GridData) -> bool {
        if self.grids.get(&(module, widget)).is_some_and(|old| **old == data) {
            return false;
        }
        self.grids.insert((module, widget), Arc::new(data));
        self.generation = next_generation();
        true
    }

    /// Gives the curve at widget `widget` of module `module` this data. True
    /// when it differs from what the curve had, and only then does its
    /// picture build again.
    pub fn set_curve(&mut self, module: u32, widget: usize, data: CurveData) -> bool {
        if self.curves.get(&(module, widget)).is_some_and(|old| **old == data) {
            return false;
        }
        self.curves.insert((module, widget), Arc::new(data));
        self.generation = next_generation();
        true
    }

    /// Scrolls the grid at widget `widget` of module `module` to show step
    /// `first` first. True when it moved, and only then does its picture
    /// build again.
    pub fn set_first(&mut self, module: u32, widget: usize, first: usize) -> bool {
        if self.first(module, widget) == first {
            return false;
        }
        if first == 0 {
            self.firsts.remove(&(module, widget));
        } else {
            self.firsts.insert((module, widget), first);
        }
        self.generation = next_generation();
        true
    }

    /// The first step in view of the grid at widget `widget` of module
    /// `module`: 0 for one that is not scrolled.
    pub fn first(&self, module: u32, widget: usize) -> usize {
        self.firsts.get(&(module, widget)).copied().unwrap_or(0)
    }

    /// Forgets every grid and curve for which `keep` is false: one whose
    /// module or widget is gone.
    pub fn retain(&mut self, mut keep: impl FnMut(u32, usize) -> bool) {
        let before = (self.grids.len(), self.curves.len(), self.firsts.len());
        self.grids.retain(|&(module, widget), _| keep(module, widget));
        self.curves.retain(|&(module, widget), _| keep(module, widget));
        self.firsts.retain(|&(module, widget), _| keep(module, widget));
        if (self.grids.len(), self.curves.len(), self.firsts.len()) != before {
            self.generation = next_generation();
        }
    }

    /// The data of the grid at widget `widget` of module `module`.
    pub fn grid(&self, module: u32, widget: usize) -> Option<&GridData> {
        self.grids.get(&(module, widget)).map(|data| &**data)
    }

    /// The data of the curve at widget `widget` of module `module`.
    pub fn curve(&self, module: u32, widget: usize) -> Option<&CurveData> {
        self.curves.get(&(module, widget)).map(|data| &**data)
    }

    /// A number that moves whenever any grid's or curve's data does.
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

/// What one grid's picture was built from: its data, by its allocation, its
/// place, the step in its first column, and the style.
#[derive(Debug, Clone)]
struct PictureKey {
    data: Arc<GridData>,
    rect: [f32; 4],
    first: usize,
    style: u64,
}

impl PartialEq for PictureKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.data, &other.data)
            && self.rect == other.rect
            && self.first == other.first
            && self.style == other.style
    }
}

/// A grid's picture, and what it was built from.
type Kept = (PictureKey, Arc<[Shape]>);

/// What one curve's picture was built from: its data, by its allocation,
/// its place, and the style.
#[derive(Debug, Clone)]
struct CurveKey {
    data: Arc<CurveData>,
    rect: [f32; 4],
    style: u64,
}

impl PartialEq for CurveKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.data, &other.data) && self.rect == other.rect && self.style == other.style
    }
}

/// A curve's picture, and what it was built from.
type KeptCurve = (CurveKey, Arc<CurvePicture>);

/// Each grid's and curve's last picture, by module and widget index.
#[derive(Debug, Default)]
pub(crate) struct Pictures {
    kept: RefCell<HashMap<(u32, usize), Kept>>,
    curves: RefCell<HashMap<(u32, usize), KeptCurve>>,
}

/// The pictures of every data widget the frame draws, in one buffer.
#[derive(Debug, Default)]
pub(crate) struct DataGeometry {
    /// The scene, the data, the steps, and the style this was built from.
    pub key: BuildKey,
    /// The cells of every grid, and each curve's box and points.
    pub shapes: Vec<Shape>,
    /// Each curve's line, drawn over the shapes.
    pub lines: Vec<Segment>,
    /// The shapes of the pictures this build made new, not those it kept:
    /// what the frame budget counts.
    pub built: usize,
}

impl DataGeometry {
    /// The pictures of every grid in `scene` that draws at its tile's step,
    /// each built again only when it changed since `pictures` kept it.
    pub fn build<'s>(
        scene: &Scene,
        views: &DataViews,
        steps: crate::Steps,
        style: impl Into<crate::gpu::Styled<'s>>,
        pictures: &Pictures,
    ) -> Self {
        let styled = style.into();
        let (style, style_key) = (styled.style(), styled.key());
        let mut kept = pictures.kept.borrow_mut();
        let mut kept_curves = pictures.curves.borrow_mut();
        let mut seen = HashSet::new();
        let mut shapes = Vec::new();
        let mut lines = Vec::new();
        let mut built = 0;
        // A tile at the header-and-jacks step draws no widget
        // (visual-system.md, Level of detail).
        let modules = scene
            .modules()
            .iter()
            .filter(|m| steps.of(m.id) != crate::Detail::HeaderAndJacks);
        for module in modules {
            for (index, widget) in module.panel.widgets.iter().enumerate() {
                if let WidgetViewKind::Curve(_) = &widget.kind {
                    let (Some(rect), Some(data)) = (module.widget_bounds(index), views.curves.get(&(module.id, index)))
                    else {
                        continue;
                    };
                    let key = CurveKey {
                        data: data.clone(),
                        rect: [rect.x, rect.y, rect.width, rect.height],
                        style: style_key,
                    };
                    let picture = match kept_curves.get(&(module.id, index)) {
                        Some((old, picture)) if *old == key => picture.clone(),
                        _ => {
                            let picture = Arc::new(curve_picture(data, &CurveLayout::new(rect, style), style));
                            built += picture.len();
                            kept_curves.insert((module.id, index), (key, picture.clone()));
                            picture
                        }
                    };
                    shapes.extend_from_slice(&picture.shapes);
                    lines.extend_from_slice(&picture.lines);
                    seen.insert((module.id, index));
                    continue;
                }
                let WidgetViewKind::Grid(view) = &widget.kind else {
                    continue;
                };
                let (Some(rect), Some(data)) = (module.widget_bounds(index), views.grids.get(&(module.id, index)))
                else {
                    continue;
                };
                let first = views.first(module.id, index);
                let key = PictureKey {
                    data: data.clone(),
                    rect: [rect.x, rect.y, rect.width, rect.height],
                    first,
                    style: style_key,
                };
                let picture = match kept.get(&(module.id, index)) {
                    Some((old, picture)) if *old == key => picture.clone(),
                    _ => {
                        let place = GridPlace::new(rect.position(), first);
                        let picture: Arc<[Shape]> = grid_picture(view, data, place, style).into();
                        built += picture.len();
                        kept.insert((module.id, index), (key, picture.clone()));
                        picture
                    }
                };
                shapes.extend_from_slice(&picture);
                seen.insert((module.id, index));
            }
        }
        kept.retain(|id, _| seen.contains(id));
        kept_curves.retain(|id, _| seen.contains(id));
        Self {
            key: BuildKey::default(),
            shapes,
            lines,
            built,
        }
    }
}

/// The cells of one grid at `place`: the lanes under the marker row and
/// right of the column of lane names, each cell a rounded box inset from
/// its square, and nothing past a lane's drawn steps or out of view; then
/// its scrollbar, while it has somewhere to scroll.
fn grid_picture(view: &GridView, data: &GridData, place: GridPlace, style: &Style) -> Vec<Shape> {
    count(Counter::DataBuilds);
    let controls = &style.canvas.controls;
    let inset = controls.cell_inset;
    let mut shapes = Vec::new();
    for (lane, (form, cells)) in view.lanes.iter().map(|l| l.form).zip(&data.lanes).enumerate() {
        let marks = data.chord_marks.get(lane).filter(|_| form == LaneForm::Chords);
        for step in view.in_view(place, data, lane) {
            let inner = view.cell_rect(place, lane, step).expand(-inset);
            match marks.and_then(|marks| marks.get(step)) {
                Some(mark) => shapes.extend(chord_shapes(mark, inner, style)),
                None => shapes.extend(cell_shapes(form, data.shows, cells[step], inner, style)),
            }
        }
        // The length mark: an upright line just past the last drawn cell,
        // as tall as a cell's inside, 3:1 on the tile (`Floor::Mark`).
        if let Some(gap) = view.mark_rect(place, data, lane) {
            let line = Rect::new(
                Point::new(gap.x + inset, gap.y + inset),
                Size::new(controls.edge, gap.height - 2.0 * inset),
            );
            let edge = style.surfaces.control_edge;
            shapes.push(Shape::new(line, 0.0, edge, edge, 0.0));
        }
    }
    shapes.extend(bar_shapes(view, data, place, style));
    shapes
}

/// A step grid's scrollbar, while it has somewhere to scroll: the track's
/// outline in `control_edge`, 3:1 on the tile (`Floor::Mark`), the thumb
/// filled as a scroll container's is, and a plain triangle at each end. With
/// nowhere to scroll its row stays empty, as a scroll container's gutter
/// does (panel-widgets.md, Step grid, Scrolling).
fn bar_shapes(view: &GridView, data: &GridData, place: GridPlace, style: &Style) -> Vec<Shape> {
    let scroll = &style.chrome.scroll;
    let Some(parts) = view.bar_parts(place, data, scroll.width, scroll.min_thumb) else {
        return Vec::new();
    };
    let controls = &style.canvas.controls;
    let (edge, thumb) = (style.surfaces.control_edge, style.chrome.quiet);
    let mut shapes = vec![
        Shape::new(parts.track, scroll.radius, Color::TRANSPARENT, edge, controls.edge),
        Shape::new(parts.thumb, scroll.radius, thumb, thumb, 0.0),
    ];
    let base = controls.arrow[0];
    shapes.extend(crate::controls::triangle(
        parts.back.center(),
        crate::controls::Pointing::Left,
        base,
        style,
    ));
    shapes.extend(crate::controls::triangle(
        parts.forward.center(),
        crate::controls::Pointing::Right,
        base,
        style,
    ));
    shapes
}

/// The shapes of one cell of a lane of `form` inside `inner`, in the view
/// `shows`: its frame, what it holds, and its tick (panel-widgets.md, Step
/// grid, Step attributes). In an attribute view a step that plays draws its
/// attribute filled, and an off gate draws it outlined when it is not the
/// default, so an off gate with every attribute at its default is the plain
/// empty cell. The tick marks an off gate that holds an attribute other
/// than its default that this view does not show.
fn cell_shapes(form: LaneForm, shows: GridAttribute, cell: GridCell, inner: Rect, style: &Style) -> Vec<Shape> {
    let off = matches!(form, LaneForm::Gates | LaneForm::Both) && !cell.on;
    let mut shapes = match (shows, form) {
        (GridAttribute::Value, _) | (_, LaneForm::Chords) => held_shapes(form, cell, inner, style),
        (attribute, _) => attribute_shapes(attribute, cell, off, inner, style),
    };
    if off && cell.hides_attributes(shows) {
        shapes.extend(tick_shapes(inner, style));
    }
    shapes
}

/// The shapes of `cell` in the attribute view `shows`, inside `inner`: its
/// frame, then its attribute, filled when the step plays and outlined when
/// it is an off gate (`off`) whose attribute is not the default. A chance
/// is a bar of its height, a repeat that many segments side by side, and
/// an accent the whole cell, all on one baseline and one scale.
fn attribute_shapes(shows: GridAttribute, cell: GridCell, off: bool, inner: Rect, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let (value, edge, radius, width) = (
        style.roles.value,
        style.surfaces.control_edge,
        controls.cell_radius,
        controls.edge,
    );
    let mut shapes = vec![Shape::new(inner, radius, Color::TRANSPARENT, edge, width)];
    if off && cell.shows_default(shows) {
        return shapes;
    }
    // Filled when the step plays, outlined when it is an off gate: on and
    // off differ by shape, not by colour alone (rule 8).
    let mark = |rect: Rect| {
        let fill = if off { Color::TRANSPARENT } else { value };
        Shape::new(rect, radius, fill, value, width)
    };
    match shows {
        GridAttribute::Chance => {
            let height = (inner.height * cell.chance.clamp(0.0, 1.0))
                .max(width)
                .min(inner.height);
            let top = inner.y + inner.height - height;
            shapes.push(mark(Rect::new(
                Point::new(inner.x, top),
                Size::new(inner.width, height),
            )));
        }
        GridAttribute::Repeat => {
            let parts = cell.repeat.clamp(1, crate::MOST_REPEAT);
            let gap = controls.cell_segment_gap;
            let wide = (inner.width - gap * f32::from(parts - 1)) / f32::from(parts);
            for part in 0..parts {
                let x = inner.x + f32::from(part) * (wide + gap);
                shapes.push(mark(Rect::new(Point::new(x, inner.y), Size::new(wide, inner.height))));
            }
        }
        GridAttribute::Accent if cell.accent => shapes.push(mark(inner)),
        _ => {}
    }
    shapes
}

/// The tick in the top right corner inside `inner`: a square in
/// `cell_tick` inside a band of tile colour an edge wide, so it touches the
/// tile alone, whatever the cell holds under it.
fn tick_shapes(inner: Rect, style: &Style) -> [Shape; 2] {
    let controls = &style.canvas.controls;
    let side = controls.cell_tick_side.min(inner.width * 0.5).min(inner.height * 0.5);
    let band_side = side + 2.0 * controls.edge;
    let band = Rect::new(
        Point::new(
            inner.x + inner.width - controls.edge - band_side,
            inner.y + controls.edge,
        ),
        Size::new(band_side, band_side),
    );
    let tile = style.surfaces.tile;
    let tick = band.expand(-controls.edge);
    [
        Shape::new(band, 0.0, tile, tile, 0.0),
        Shape::new(tick, 0.0, controls.cell_tick, controls.cell_tick, 0.0),
    ]
}

/// The shapes of one chord cell inside `inner` (panel-widgets.md, Step
/// grid, Cells): a chord filled in `value`; a Rest, a tie, and an empty
/// cell outlined in `control_edge`, the Rest with a short centred bar and
/// the tie with a thin line through its middle, so the three differ by
/// shape. The marks are in `control_edge`, 3:1 on the tile (`Floor::Mark`).
fn chord_shapes(mark: &ChordMark, inner: Rect, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let (value, edge) = (style.roles.value, style.surfaces.control_edge);
    let frame = |fill: Color, border: Color| Shape::new(inner, controls.cell_radius, fill, border, controls.edge);
    let centre = inner.center();
    let line = |width: f32, height: f32| {
        let rect = Rect::new(
            Point::new(centre.x - width / 2.0, centre.y - height / 2.0),
            Size::new(width, height),
        );
        Shape::new(rect, 0.0, edge, edge, 0.0)
    };
    match mark {
        ChordMark::Chord { .. } => vec![frame(value, value)],
        ChordMark::Rest => vec![
            frame(Color::TRANSPARENT, edge),
            line(inner.width / 2.0, controls.cell_strip),
        ],
        ChordMark::Tie => vec![frame(Color::TRANSPARENT, edge), line(inner.width, controls.edge)],
        ChordMark::Empty => vec![frame(Color::TRANSPARENT, edge)],
    }
}

/// The frame of one cell of a lane of `form` inside `inner`, and what it
/// holds, its fills and bars in `value`.
fn held_shapes(form: LaneForm, cell: GridCell, inner: Rect, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let value = style.roles.value;
    let edge = style.surfaces.control_edge;
    let frame = |fill: Color, border: Color| Shape::new(inner, controls.cell_radius, fill, border, controls.edge);
    // A bar is never taller than its cell, whatever the style asks.
    let bar = |fill: Color, border: Color, least: f32| {
        let height = (inner.height * cell.value.clamp(0.0, 1.0)).max(least).min(inner.height);
        let top = inner.y + inner.height - height;
        let rect = Rect::new(Point::new(inner.x, top), Size::new(inner.width, height));
        Shape::new(rect, controls.cell_radius, fill, border, controls.edge)
    };
    let empty = Color::TRANSPARENT;
    match form {
        LaneForm::Gates | LaneForm::Chords if cell.on => vec![frame(value, value)],
        LaneForm::Gates | LaneForm::Chords => vec![frame(empty, edge)],
        // A value that is set shows: its bar is at least an edge line high.
        LaneForm::Values if cell.value > 0.0 => vec![frame(empty, edge), bar(value, value, controls.edge)],
        LaneForm::Values => vec![frame(empty, edge)],
        // An on gate is a filled bar, at least a strip high, so a gate on at
        // value 0 still shows filled. An off gate keeps its value as a
        // hollow bar at least two strips high, so its inside shows: an off
        // gate at a low value never reads as the filled strip of an on gate
        // at 0. The gate differs by shape, not by colour alone.
        LaneForm::Both if cell.on => vec![frame(empty, edge), bar(value, value, controls.cell_strip)],
        LaneForm::Both if cell.value > 0.0 => {
            vec![frame(empty, edge), bar(empty, value, 2.0 * controls.cell_strip)]
        }
        LaneForm::Both => vec![frame(empty, edge)],
    }
}
