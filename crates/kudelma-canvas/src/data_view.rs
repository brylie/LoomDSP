//! Pictures of data widgets (panel-widgets.md, Shapes and data): a step
//! grid's cells, drawn from plain data the app gives.
//!
//! Each grid's picture is kept until its data, its place, or the style
//! changes, and then only that grid's is built again. The pictures have a
//! buffer of their own on the GPU, so turning a knob never rebuilds a grid,
//! and a grid that changes never rebuilds the controls.

use crate::GridAttribute;
use crate::curve_view::{CurveData, CurveLayout, CurvePicture, curve_picture};
use crate::gpu::{Arc as ArcShape, BuildKey};
use crate::scene::{GRID, Scene, WidgetViewKind, next_generation};
use crate::stats::{Counter, count};
use crate::trace::Segment;
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub(crate) mod keys;
pub(crate) mod ring;
pub use keys::{GridNotes, NOTES_ACROSS, NoteSet, ROOT_WORD, step_number};
#[cfg(test)]
mod tests;

/// Grid units a step grid gives each step across and each lane down: 30 px
/// at 100% zoom, so a cell is a 24 px target with room around it.
pub const CELL_UNITS: u8 = 2;

/// How many steps a tile's rows keep together.
pub const GROUP_STEPS: usize = 4;

/// The room between two groups of steps, past the room between two steps,
/// in canvas units.
const GROUP_GAP: f32 = kudelma_style::DARK.canvas.controls.cell_group_gap;

/// From one cell to the next inside a group, in canvas units.
const GROUPED_PITCH: f32 = kudelma_style::DARK.canvas.controls.cell_grouped_pitch;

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

/// Where a step grid draws its cells: as kudelma-core's `GridLayout` says
/// (panel-widgets.md, Step grid, Layouts).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GridLayout {
    /// Each lane a row of cells, left to right.
    #[default]
    Rows,
    /// Each lane a ring of cells, clockwise from the top, the first lane
    /// outermost. Every step its slot holds is drawn, so it never scrolls.
    Ring,
    /// One lane of 12 cells as the keys of one octave of a piano, in pitch
    /// order from C.
    Keys,
    /// On a tile, one lane of any other number of notes: a row of up to
    /// [`NOTES_ACROSS`] cells with its scrollbar, in the keys' size. Its
    /// larger view is a ring or blocks.
    NoteRow,
}

/// Steps in one block of a rows grid's larger view, which wraps a longer
/// grid into blocks under each other (panel-widgets.md, Step grid, In the
/// larger view).
pub const BLOCK_STEPS: u8 = 16;

/// The gap between two blocks, in canvas units.
const BLOCK_GAP: f32 = kudelma_style::DARK.canvas.controls.block_gap;

/// The room left of the lane names in the larger view, in canvas units, so
/// they stand clear of the focus frame.
const NAMES_EDGE: f32 = kudelma_style::DARK.canvas.panel_edit.larger_margin;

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
    /// Where the cells go: rows, or rings.
    pub layout: GridLayout,
    /// Every step its slot holds, which its larger view draws: on a set of
    /// notes, the steps of the tuning.
    pub steps: u8,
    /// Grid units of the column of lane names, on a rows grid of more than
    /// one lane: [`LABEL_UNITS`] on a tile, and as wide as its names need in
    /// the larger view ([`Self::with_whole_names`]).
    pub names: u8,
    /// True in the larger view: every step is drawn, rows in blocks of
    /// [`BLOCK_STEPS`], with a number over each step. On a tile, false: the
    /// grid has the expand mark that opens the larger view.
    pub larger: bool,
    /// Whether its cells are the notes of a tuning, which count from 0, and
    /// whether one of them can be the root.
    pub notes: NoteSet,
}

impl GridView {
    /// This grid as its larger view draws it: every step of its slot, with
    /// nothing to scroll sideways. A row of notes becomes a ring of up to
    /// 32 notes, or blocks above that.
    pub fn enlarged(&self) -> Self {
        let layout = match self.layout {
            GridLayout::NoteRow if self.steps <= keys::RING_NOTES => GridLayout::Ring,
            GridLayout::NoteRow => GridLayout::Rows,
            layout => layout,
        };
        Self {
            across: self.steps,
            scrolls: false,
            larger: true,
            layout,
            ..self.clone()
        }
    }

    /// The number step `step` has on this grid, as [`step_number`] says.
    pub fn number(&self, step: usize) -> usize {
        step_number(step, self.notes != NoteSet::No)
    }

    /// This larger grid with its column of lane names widened to its longest
    /// name, as far as the whole grid then fits in `room`, a width in canvas
    /// units. Never narrower than a tile's.
    pub fn with_whole_names(mut self, room: f32) -> Self {
        self.names = LABEL_UNITS;
        let fits = |view: &Self| view.larger_size().is_some_and(|size| size.width <= room);
        let cut = |view: &Self| (0..view.lanes.len()).any(|lane| view.lane_name(lane) != view.lanes[lane].label);
        while self.label_units() > 0 && self.names < u8::MAX && cut(&self) {
            self.names += 1;
            if !fits(&self) {
                self.names -= 1;
                break;
            }
        }
        self
    }

    /// True on a tile's rows of several lanes: their cells are square and
    /// stand in groups of [`GROUP_STEPS`], with a little more room between
    /// the groups, so a bar can be counted without a line or a number
    /// (panel-widgets.md, Step grid, Cells).
    fn grouped(&self) -> bool {
        !self.larger && self.layout == GridLayout::Rows && self.lanes.len() > 1
    }

    /// From one cell to the next along a lane, in canvas units.
    fn pitch(&self) -> f32 {
        if self.grouped() {
            GROUPED_PITCH
        } else {
            f32::from(CELL_UNITS) * GRID
        }
    }

    /// How far along a lane column `step` starts, from the first step shown,
    /// which is `first`.
    fn along(&self, first: usize, step: usize) -> f32 {
        let groups = |step: usize| {
            if self.grouped() {
                (step / GROUP_STEPS) as f32
            } else {
                0.0
            }
        };
        (step as f32 - first as f32) * self.pitch() + (groups(step) - groups(first)) * GROUP_GAP
    }

    /// The step whose cell holds `x`, from where a lane's cells start: the
    /// last cell that starts at or before it, on a grid that shows `first`
    /// first.
    fn step_at(&self, first: usize, x: f32) -> usize {
        let most = first + self.columns();
        (first + 1..most)
            .take_while(|&step| self.along(first, step) <= x)
            .last()
            .unwrap_or(first)
    }

    /// The width of the cells a tile shows, in canvas units.
    fn cells_width(&self) -> f32 {
        let last = usize::from(self.across).max(1) - 1;
        self.along(0, last) + self.pitch()
    }

    /// The steps in one row of cells: a block's in the larger view, else
    /// the steps drawn across.
    pub fn columns(&self) -> usize {
        let most = if self.larger && self.layout == GridLayout::Rows {
            BLOCK_STEPS
        } else {
            u8::MAX
        };
        usize::from(self.across.min(most)).max(1)
    }

    /// How many blocks the rows wrap into: 1 on a tile and on a ring.
    pub fn blocks(&self) -> usize {
        usize::from(self.across).div_ceil(self.columns()).max(1)
    }

    /// The rows over a block's lanes, in canvas units: the marker's, and in
    /// the larger view the step numbers' under it, right over the cells.
    fn head(&self) -> f32 {
        if self.larger { 2.0 * GRID } else { GRID }
    }

    /// From the top of one block to the top of the next, in canvas units.
    fn block_pitch(&self) -> f32 {
        let side = f32::from(CELL_UNITS) * GRID;
        self.head() + self.lanes.len() as f32 * side + BLOCK_GAP
    }

    /// The size of the larger view's grid, in canvas units: every block and
    /// the gaps between them, with room right of a full block for a length
    /// mark and its hover area, or the rings and the numbers round them.
    /// `None` on a tile, where [`Self::size`] gives it in grid units.
    pub fn larger_size(&self) -> Option<Size> {
        if !self.larger {
            return None;
        }
        if self.layout == GridLayout::Keys {
            let (width, height) = keys::KEYS_UNITS;
            return Some(Size::new(f32::from(width) * GRID, f32::from(height) * GRID));
        }
        if self.layout == GridLayout::Ring {
            let side = f32::from(self.ring_half_units()) * 2.0 * GRID;
            return Some(Size::new(side, side));
        }
        let side = f32::from(CELL_UNITS) * GRID;
        Some(Size::new(
            (f32::from(self.label_units()) + 1.0) * GRID + self.columns() as f32 * side,
            self.blocks() as f32 * self.block_pitch() - BLOCK_GAP + self.under_notes(),
        ))
    }

    /// The room under the last block for a note's marks, in canvas units.
    /// The blocks over it have the next one's marker row there.
    fn under_notes(&self) -> f32 {
        if self.notes == NoteSet::No { 0.0 } else { GRID }
    }

    /// The room between a block's first lane and its marker row, in canvas
    /// units: the step numbers' row in the larger view.
    pub(crate) fn under_marker(&self) -> f32 {
        self.head() - GRID
    }

    /// Where step `step`'s number goes in the larger view: the middle of
    /// its row right over the step's column, or outside the outermost ring.
    pub fn number_at(&self, origin: Point, step: usize) -> Point {
        if self.layout == GridLayout::Ring {
            return self.ring_number(origin, step);
        }
        let cell = self.cell_rect(GridPlace::new(origin, 0), 0, step);
        Point::new(cell.center_x(), cell.y - 0.5 * GRID)
    }

    /// Cell `(lane, step)` in the larger view with the marks that belong to
    /// it: its number and its block's marker, or its number outside a ring,
    /// on the first lane, and the room for a root's bar. What a key scrolls
    /// into view.
    pub(crate) fn with_marks(&self, place: GridPlace, lane: usize, step: usize) -> Rect {
        let cell = self.cell_rect(place, lane, step);
        let (mut top, mut bottom) = (cell.y, cell.y + cell.height);
        match self.layout {
            GridLayout::Ring if lane == 0 => {
                let number = self.number_at(place.origin, step).y;
                top = top.min(number - 0.5 * GRID);
                bottom = bottom.max(number + 0.5 * GRID);
            }
            GridLayout::Rows => {
                if lane == 0 {
                    top -= 2.0 * GRID;
                }
                bottom += self.under_notes();
            }
            _ => {}
        }
        Rect::new(Point::new(cell.x, top), Size::new(cell.width, bottom - top))
    }

    /// The square of the expand mark, `mark` on a side, on a tile's grid at
    /// `rect`: the right end of the caption row under one lane, the right
    /// end of the row over several, or a ring's bottom right corner. `None` in the larger view, which opens nothing
    /// (panel-widgets.md, Larger view).
    pub fn expand(&self, rect: Rect, mark: f32) -> Option<Rect> {
        if self.larger {
            return None;
        }
        let inset = (GRID - mark) * 0.5;
        let at = if self.layout == GridLayout::Rows && self.lanes.len() > 1 {
            Point::new(rect.x + rect.width - mark, rect.y + inset)
        } else {
            Point::new(rect.x + rect.width - mark, rect.y + rect.height - inset - mark)
        };
        Some(Rect::new(at, Size::new(mark, mark)))
    }

    /// The square that takes a press of the expand mark, centred on it.
    pub fn expand_target(&self, rect: Rect, style: &Style) -> Option<Rect> {
        let controls = &style.canvas.controls;
        let beyond = (controls.curve_expand_target - controls.curve_expand) * 0.5;
        let target = self.expand(rect, controls.curve_expand)?.expand(beyond);
        if self.layout == GridLayout::Rows && self.lanes.len() > 1 {
            // The row over the cells is lower than the target, so the target
            // ends at the cells, and is still the least target high.
            let least = crate::scene::TARGET;
            return Some(Rect::new(
                Point::new(target.x, rect.y + GRID - least),
                Size::new(target.width, least),
            ));
        }
        Some(target)
    }

    /// The room left of the column of lane names: [`NAMES_EDGE`] in the larger
    /// view, taken from the room right of the cells, and none on a tile.
    fn names_edge(&self) -> f32 {
        if self.larger && self.label_units() > 0 {
            NAMES_EDGE
        } else {
            0.0
        }
    }

    /// Grid units of the column of lane names: [`Self::names`] in the larger
    /// view with more than one lane. A tile's rows have none: the threads to
    /// the outputs say which row is which, and a cell's hover text and its
    /// node name the row. A grid of one lane has none: its lane's name is its
    /// caption, in a row under its cells.
    pub fn label_units(&self) -> u8 {
        if self.larger && self.lanes.len() > 1 && self.layout == GridLayout::Rows {
            self.names
        } else {
            0
        }
    }

    /// Width and height in grid units: the column of lane names, two a step
    /// and a lane, a row above for the playing step's marker, one below for
    /// a scrollbar, and the caption's row under a grid of one lane.
    pub fn size(&self) -> (u8, u8) {
        if matches!(self.layout, GridLayout::Keys | GridLayout::NoteRow) {
            let (width, height) = keys::KEYS_UNITS;
            return (width, height + 1);
        }
        if self.layout == GridLayout::Ring {
            let side = self.ring_half_units().saturating_mul(2);
            return (side, side.saturating_add(u8::from(self.lanes.len() == 1)));
        }
        let lanes = u8::try_from(self.lanes.len()).unwrap_or(u8::MAX);
        let caption = u8::from(self.lanes.len() == 1);
        let bar = if self.scrolls { BAR_UNITS } else { 0 };
        let height = CELL_UNITS * lanes + 1 + bar + caption;
        ((self.cells_width() / GRID).ceil() as u8, height)
    }

    /// The room for a lane's name, in canvas units, in the column or in the
    /// middle of the rings: none on a grid of one lane.
    pub fn name_width(&self) -> f32 {
        if self.layout == GridLayout::Ring && self.lanes.len() > 1 {
            return f32::from(LABEL_UNITS) * GRID;
        }
        (f32::from(self.label_units()) * GRID - crate::tile_text::GAP).max(0.0)
    }

    /// Lane `lane`'s name as the column shows it: whole when it fits, else
    /// cut with "…", as a safety net. The hover text gives it whole.
    pub fn lane_name(&self, lane: usize) -> std::borrow::Cow<'_, str> {
        crate::fit_label(&self.lanes[lane].label, self.name_width(), crate::tile_text::LABEL_SIZE)
    }

    /// The box of lane `lane`'s name in block `block`, on a grid whose top
    /// left corner is at `origin`: in the column of lane names, which every
    /// block repeats, or on a ring, in the stack in the middle, the
    /// outermost ring's name first, a grid unit each.
    pub fn name_rect(&self, origin: Point, lane: usize, block: usize) -> Rect {
        if self.layout == GridLayout::Ring {
            let (centre, width) = (self.ring_centre(origin), self.name_width());
            let top = centre.y + (lane as f32 - self.lanes.len() as f32 * 0.5) * GRID;
            return Rect::new(Point::new(centre.x - width * 0.5, top), Size::new(width, GRID));
        }
        let side = f32::from(CELL_UNITS) * GRID;
        let top = self.lane_origin(origin, lane, block).y;
        Rect::new(
            Point::new(origin.x + self.names_edge(), top),
            Size::new(f32::from(self.label_units()) * GRID, side),
        )
    }

    /// The lane whose name is at `point`, and the block it is in, on a grid
    /// whose top left corner is at `origin`. `None` off the names, and on a
    /// grid of one lane.
    pub fn name_at(&self, origin: Point, point: Point) -> Option<(usize, usize)> {
        (0..self.blocks())
            .flat_map(|block| (0..self.lanes.len()).map(move |lane| (lane, block)))
            .find(|&(lane, block)| self.name_rect(origin, lane, block).contains(point))
    }

    /// Where lane `lane`'s cells start in block `block`, from the grid's top
    /// left corner at `origin`: right of the column of lane names, under the
    /// block's marker row.
    pub fn lane_origin(&self, origin: Point, lane: usize, block: usize) -> Point {
        if self.layout == GridLayout::NoteRow {
            return keys::row_origin(origin, self.across);
        }
        let side = f32::from(CELL_UNITS) * GRID;
        Point::new(
            origin.x + self.names_edge() + f32::from(self.label_units()) * GRID,
            origin.y + block as f32 * self.block_pitch() + self.head() + lane as f32 * side,
        )
    }

    /// The square of step `step` in lane `lane`, the cell and its inset, on a
    /// grid at `place`. A step out of view is placed where it would be, left
    /// of the first column or right of the last. On a ring, the upright box
    /// round the cell's sector: what a screen reader is told, and where a
    /// hover text or a field goes.
    pub fn cell_rect(&self, place: GridPlace, lane: usize, step: usize) -> Rect {
        if self.layout == GridLayout::Ring {
            return self.sector(place.origin, lane, step, 0.0).bounds();
        }
        if self.layout == GridLayout::Keys {
            return keys::key_rect(place.origin, step);
        }
        let row = f32::from(CELL_UNITS) * GRID;
        let (block, step) = self.in_block(step);
        let start = self.lane_origin(place.origin, lane, block);
        let side = self.pitch();
        Rect::new(
            Point::new(start.x + self.along(place.first, step), start.y + (row - side) * 0.5),
            Size::new(side, side),
        )
    }

    /// The block step `step` is in and its column there. On a tile there is
    /// one block, and the step keeps its number, scrolled or not.
    fn in_block(&self, step: usize) -> (usize, usize) {
        if self.larger {
            (step / self.columns(), step % self.columns())
        } else {
            (0, step)
        }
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
        let end = data.drawn(lane).min(place.first + usize::from(self.across));
        place.first.min(end)..end
    }

    /// The drawn cell in view whose square holds `point`, as (lane, step),
    /// on a grid at `place` that shows `data`. `None` on the column of lane
    /// names, the marker row, the rows under the lanes, and past a lane's
    /// drawn steps, where no cell is drawn.
    pub fn cell_at(&self, place: GridPlace, data: &GridData, point: Point) -> Option<(usize, usize)> {
        if self.layout == GridLayout::Ring {
            // A press anywhere in a step's share of its ring takes it.
            let lane = self.ring_lane(place.origin, point)?;
            let step = self.ring_step(place.origin, point);
            return self.in_view(place, data, lane).contains(&step).then_some((lane, step));
        }
        if self.layout == GridLayout::Keys {
            let key = keys::key_at(place.origin, point)?;
            return self.in_view(place, data, 0).contains(&key).then_some((0, key));
        }
        let side = f32::from(CELL_UNITS) * GRID;
        let block = ((point.y - place.origin.y) / self.block_pitch()).max(0.0) as usize;
        let block = block.min(self.blocks() - 1);
        let start = self.lane_origin(place.origin, 0, block);
        let (x, y) = (point.x - start.x, (point.y - start.y) / side);
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let lane = y as usize;
        let step = self.step_at(place.first, x);
        if lane >= self.lanes.len() || x >= self.along(place.first, step) + self.pitch() {
            return None;
        }
        let step = block * self.columns() + step;
        self.in_view(place, data, lane).contains(&step).then_some((lane, step))
    }

    /// The step of lane `lane` under `x`, clamped to its drawn steps in
    /// view, for a drag that runs along a lane from step `from`: the pointer
    /// may be past either end, or on another lane, and the drag still stays
    /// in its lane, and in the larger view in its block. `None` when the
    /// lane draws no step there.
    pub fn step_along(
        &self,
        place: GridPlace,
        data: &GridData,
        (lane, from): (usize, usize),
        point: Point,
    ) -> Option<usize> {
        let mut view = self.in_view(place, data, lane);
        let (block, _) = self.in_block(from);
        if self.larger && self.layout == GridLayout::Rows {
            let start = block * self.columns();
            view = start.min(view.end)..view.end.min(start + self.columns());
        }
        let last = view.end.checked_sub(1).filter(|&last| last >= view.start)?;
        if self.layout == GridLayout::Ring {
            // The nearest step by its angle, wherever the pointer is.
            return Some(self.ring_step(place.origin, point).min(last));
        }
        if self.layout == GridLayout::Keys {
            // Keys next to each other in pitch are in different rows, so a
            // drag off the keys has no nearest one: it stays where it was.
            return Some(keys::key_at(place.origin, point).unwrap_or(from).min(last));
        }
        let along = point.x - self.lane_origin(place.origin, lane, block).x;
        Some(if along < 0.0 {
            view.start
        } else {
            (view.start + self.step_at(place.first, along) - place.first).min(last)
        })
    }

    /// Where the pointer at `x` is beside a grid at `place`, during a paint
    /// or a draw: -1 left of the cells, 1 right of them, and 0 over them.
    /// Autoscroll steps that way while it is not 0 (panel-widgets.md, Step
    /// grid, Scrolling).
    pub fn beside(&self, place: GridPlace, x: f32) -> i8 {
        // A ring and keys show every step, so they never scroll.
        if matches!(self.layout, GridLayout::Ring | GridLayout::Keys) {
            return 0;
        }
        let start = self.lane_origin(place.origin, 0, 0).x;
        let end = start + self.cells_width();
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
        let start = if self.layout == GridLayout::NoteRow {
            keys::row_bar(origin)
        } else {
            self.lane_origin(origin, self.lanes.len(), 0)
        };
        Some(Rect::new(
            start,
            Size::new(self.cells_width(), f32::from(BAR_UNITS) * GRID),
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

    /// The value the height `y` stands for in lane `lane` at step `step`,
    /// whose block gives the lane's place: 1 at the top of a
    /// cell's inside and 0 at its bottom, `inset` in from its square, and
    /// clamped there, so drawing above or below the lane gives its ends.
    pub fn value_at(&self, place: GridPlace, (lane, step): (usize, usize), y: f32, inset: f32) -> f32 {
        let cell = self.cell_rect(place, lane, step);
        let top = cell.y + inset;
        let height = (cell.height - 2.0 * inset).max(f32::EPSILON);
        (1.0 - (y - top) / height).clamp(0.0, 1.0)
    }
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

    /// True when a cell of a lane of `form` draws nothing but its frame and
    /// perhaps its tick in the view `shows`.
    pub(crate) fn is_empty(&self, form: LaneForm, shows: GridAttribute) -> bool {
        let gate = matches!(form, LaneForm::Gates | LaneForm::Both) && self.on;
        match (form, shows) {
            (LaneForm::Chords, _) => false,
            (LaneForm::Gates, GridAttribute::Value) => !gate,
            (_, GridAttribute::Value) => !gate && self.value <= 0.0,
            (LaneForm::Values, _) => false,
            _ => !gate && self.shows_default(shows),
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

/// What a step grid shows now: for each lane, the steps it plays. A lane
/// with a length parameter draws as many steps as the parameter's base
/// value, and nothing past them; the steps past it keep their data in the
/// pattern (panel-widgets.md, Step grid, Cells).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct GridData {
    /// Each lane's drawn cells, from its first step. Read the count with
    /// [`GridData::drawn`].
    pub lanes: Vec<Vec<GridCell>>,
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
    /// The names and the root of a keys grid's notes; `None` in any other
    /// layout, whose cells are steps.
    pub notes: Option<GridNotes>,
}

impl GridData {
    /// The number step `step` has on this grid, as [`step_number`] says.
    pub fn number(&self, step: usize) -> usize {
        step_number(step, self.notes.is_some())
    }

    /// What lane `label` is called: which of several sets of notes the grid
    /// shows, "Scale 2", or its own label.
    pub fn lane_name<'a>(&'a self, label: &'a str) -> &'a str {
        match &self.notes {
            Some(notes) if !notes.name.is_empty() => &notes.name,
            _ => label,
        }
    }

    /// True for a set of notes with none in it.
    pub fn no_notes(&self) -> bool {
        self.notes.is_some() && self.lanes.iter().flatten().all(|cell| !cell.on)
    }

    /// The caption of a keys grid whose lane is `label`: the set it shows,
    /// and that it holds no notes, "Scale 2: no notes". `None` in any other
    /// layout, whose caption never changes.
    pub fn notes_caption(&self, label: &str) -> Option<String> {
        self.notes.as_ref()?;
        let name = self.lane_name(label);
        Some(if self.no_notes() {
            format!("{name}: no notes")
        } else {
            name.to_owned()
        })
    }

    /// How many cells lane `lane` draws: the steps it plays, so its row
    /// ends at its length. Keys, scrolling, presses, the screen reader's
    /// cells, "Step 3 of 12", and the playing step count these.
    pub fn drawn(&self, lane: usize) -> usize {
        self.lanes.get(lane).map_or(0, Vec::len)
    }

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

/// One grid's picture.
#[derive(Debug, Default)]
struct GridPicture {
    shapes: Vec<Shape>,
    /// A ring's cells, drawn over the shapes.
    arcs: Vec<ArcShape>,
    /// The expand mark, on a tile.
    lines: Vec<Segment>,
}

/// A grid's picture, and what it was built from.
type Kept = (PictureKey, Arc<GridPicture>);

/// What one curve's picture was built from: its data, by its allocation,
/// its place, and the style.
#[derive(Debug, Clone)]
struct CurveKey {
    data: Arc<CurveData>,
    signal: Option<kudelma_style::SignalRole>,
    expands: bool,
    quarters: bool,
    rect: [f32; 4],
    style: u64,
}

impl PartialEq for CurveKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.data, &other.data)
            && self.signal == other.signal
            && self.expands == other.expands
            && self.quarters == other.quarters
            && self.rect == other.rect
            && self.style == other.style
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
    /// The cells of every grid, and each curve's box.
    pub shapes: Vec<Shape>,
    /// The cells of every ring grid, drawn over the shapes.
    pub arcs: Vec<ArcShape>,
    /// Each curve's line and each expand mark, drawn over the shapes.
    pub lines: Vec<Segment>,
    /// Each curve's points and flags, drawn over the lines.
    pub over: Vec<Shape>,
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
        let mut arcs = Vec::new();
        let mut lines = Vec::new();
        let mut over = Vec::new();
        let mut built = 0;
        // A tile at the header-and-jacks step draws no widget
        // (visual-system.md, Level of detail).
        let modules = scene
            .modules()
            .iter()
            .filter(|m| steps.of(m.id) != crate::Detail::HeaderAndJacks);
        for module in modules {
            for (index, widget) in module.panel.widgets.iter().enumerate() {
                if let WidgetViewKind::Curve(view) = &widget.kind {
                    let (Some(rect), Some(data)) = (module.widget_bounds(index), views.curves.get(&(module.id, index)))
                    else {
                        continue;
                    };
                    let key = CurveKey {
                        data: data.clone(),
                        signal: view.signal,
                        expands: view.expands,
                        quarters: view.quarters,
                        rect: [rect.x, rect.y, rect.width, rect.height],
                        style: style_key,
                    };
                    let picture = match kept_curves.get(&(module.id, index)) {
                        Some((old, picture)) if *old == key => picture.clone(),
                        _ => {
                            let picture = Arc::new(curve_picture(data, view, &CurveLayout::new(rect, style), style));
                            built += picture.len();
                            kept_curves.insert((module.id, index), (key, picture.clone()));
                            picture
                        }
                    };
                    shapes.extend_from_slice(&picture.shapes);
                    lines.extend_from_slice(&picture.lines);
                    over.extend_from_slice(&picture.over);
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
                        let mut picture = grid_picture(view, data, place, style);
                        if let Some(mark) = view.expand(rect, style.canvas.controls.curve_expand) {
                            picture.lines = crate::curve_view::expand_mark(mark, style);
                        }
                        let picture = Arc::new(picture);
                        built += picture.shapes.len() + picture.arcs.len() + picture.lines.len();
                        kept.insert((module.id, index), (key, picture.clone()));
                        picture
                    }
                };
                shapes.extend_from_slice(&picture.shapes);
                arcs.extend_from_slice(&picture.arcs);
                lines.extend_from_slice(&picture.lines);
                seen.insert((module.id, index));
            }
        }
        kept.retain(|id, _| seen.contains(id));
        kept_curves.retain(|id, _| seen.contains(id));
        Self {
            key: BuildKey::default(),
            shapes,
            arcs,
            lines,
            over,
            built,
        }
    }
}

/// The cells of one grid at `place`: the lanes under the marker row and
/// right of the column of lane names, each cell a rounded box inset from
/// its square, and nothing past a lane's drawn steps or out of view, so a
/// lane's row ends at its length (panel-widgets.md, Step grid, Cells). Then
/// its scrollbar, while it has somewhere to scroll.
fn grid_picture(view: &GridView, data: &GridData, place: GridPlace, style: &Style) -> GridPicture {
    count(Counter::DataBuilds);
    let root = data.notes.as_ref().and_then(|notes| notes.root);
    let root = root.filter(|root| view.in_view(place, data, 0).contains(root));
    if view.layout == GridLayout::Ring {
        let mut arcs = ring::cells(view, data, place, style);
        arcs.extend(root.map(|root| ring::root_bar(view, place.origin, root, style)));
        return GridPicture {
            shapes: ring::first_step(view, place.origin, style),
            arcs,
            lines: Vec::new(),
        };
    }
    let controls = &style.canvas.controls;
    let inset = controls.cell_inset;
    let mut shapes = Vec::new();
    for (lane, (form, cells)) in view.lanes.iter().map(|l| l.form).zip(&data.lanes).enumerate() {
        let marks = data.chord_marks.get(lane).filter(|_| form == LaneForm::Chords);
        for step in view.in_view(place, data, lane) {
            let inner = view.cell_rect(place, lane, step).expand(-inset);
            let mark = marks.and_then(|marks| marks.get(step));
            match mark {
                Some(mark) => shapes.extend(chord_shapes(mark, inner, style)),
                None => shapes.extend(cell_shapes(form, data.shows, cells[step], inner, style)),
            }
            let empty = match mark {
                Some(mark) => matches!(mark, ChordMark::Empty),
                None => is_empty(form, data.shows, cells[step]),
            };
            if empty {
                shapes.push(empty_dot(inner.center(), style));
            }
        }
    }
    shapes.extend(bar_shapes(view, data, place, style));
    shapes.extend(root.map(|root| keys::root_bar(view, place, root, style)));
    GridPicture {
        shapes,
        arcs: Vec::new(),
        lines: Vec::new(),
    }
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
/// is a bar of its height, a repeat that many segments side by side, which
/// on an off gate share the lines between them, and
/// an accent the whole cell, all on one baseline and one scale.
fn attribute_shapes(shows: GridAttribute, cell: GridCell, off: bool, inner: Rect, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let (value, radius, width) = (style.roles.value, controls.cell_radius, controls.body_edge);
    let mut shapes = vec![empty_cell(inner, style)];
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
                .max(least_bar(off, style))
                .min(inner.height);
            let top = inner.y + inner.height - height;
            shapes.push(mark(Rect::new(
                Point::new(inner.x, top),
                Size::new(inner.width, height),
            )));
        }
        GridAttribute::Repeat => {
            let parts = cell.repeat.clamp(1, crate::MOST_REPEAT);
            if off {
                // One frame with a line between two parts, not a frame each:
                // the parts stay wide enough to count.
                shapes.push(mark(inner));
                let step = (inner.width - width) / f32::from(parts);
                for part in 1..parts {
                    let x = inner.x + f32::from(part) * step;
                    let line = Rect::new(Point::new(x, inner.y), Size::new(width, inner.height));
                    shapes.push(Shape::new(line, 0.0, value, value, 0.0));
                }
                return shapes;
            }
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

/// The least height of a chance's bar. An off gate's is hollow, and two
/// strips high, so its inside shows and it never reads as an on gate's.
pub(crate) fn least_bar(off: bool, style: &Style) -> f32 {
    let controls = &style.canvas.controls;
    if off {
        2.0 * controls.cell_strip
    } else {
        controls.body_edge
    }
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
            inner.x + inner.width - controls.body_edge - band_side,
            inner.y + controls.body_edge,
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
    let frame = |fill: Color, border: Color| Shape::new(inner, controls.cell_radius, fill, border, controls.body_edge);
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
        ChordMark::Rest => vec![empty_cell(inner, style), line(inner.width / 2.0, controls.cell_strip)],
        ChordMark::Tie => vec![empty_cell(inner, style), line(inner.width, controls.edge)],
        ChordMark::Empty => vec![empty_cell(inner, style)],
    }
}

/// True when `cell` of a lane of `form` draws as a bare slot in the view
/// `shows`: an off gate with its attribute at the default, or a value at 0
/// (panel-widgets.md, Step grid, Cells). A tick in its corner may still
/// mark an attribute this view does not show.
fn is_empty(form: LaneForm, shows: GridAttribute, cell: GridCell) -> bool {
    match (shows, form) {
        (GridAttribute::Value, _) | (_, LaneForm::Chords) => match form {
            LaneForm::Gates | LaneForm::Chords => !cell.on,
            LaneForm::Values => cell.value <= 0.0,
            LaneForm::Both => !cell.on && cell.value <= 0.0,
        },
        (_, LaneForm::Gates | LaneForm::Both) => !cell.on && cell.shows_default(shows),
        (_, LaneForm::Values) => false,
    }
}

/// The round dot at `centre` that marks an empty step, `cell_dot` across in
/// `surfaces.control_edge`, 3:1 or more on the slot, with no outline
/// (panel-widgets.md, Step grid, Cells; ADR-0096).
pub(crate) fn empty_dot(centre: Point, style: &Style) -> Shape {
    let side = style.canvas.controls.cell_dot;
    let rect = Rect::new(
        Point::new(centre.x - side / 2.0, centre.y - side / 2.0),
        Size::new(side, side),
    );
    let colour = style.surfaces.control_edge;
    Shape::new(rect, side / 2.0, colour, colour, 0.0)
}

/// An empty cell: a sunk slot to fill, the same as a fader's track.
fn empty_cell(inner: Rect, style: &Style) -> Shape {
    crate::controls::slot(inner, style.canvas.controls.cell_radius, style)
}

/// The frame of one cell of a lane of `form` inside `inner`, and what it
/// holds, its fills and bars in `value`.
fn held_shapes(form: LaneForm, cell: GridCell, inner: Rect, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let value = style.roles.value;
    let frame = |fill: Color, border: Color| Shape::new(inner, controls.cell_radius, fill, border, controls.body_edge);
    // A bar is never taller than its cell, whatever the style asks.
    let bar = |fill: Color, border: Color, least: f32| {
        let height = (inner.height * cell.value.clamp(0.0, 1.0)).max(least).min(inner.height);
        let top = inner.y + inner.height - height;
        let rect = Rect::new(Point::new(inner.x, top), Size::new(inner.width, height));
        Shape::new(rect, controls.cell_radius, fill, border, controls.body_edge)
    };
    let empty = Color::TRANSPARENT;
    match form {
        LaneForm::Gates | LaneForm::Chords if cell.on => vec![frame(value, value)],
        LaneForm::Gates | LaneForm::Chords => vec![empty_cell(inner, style)],
        // A value that is set shows: its bar is at least a frame's line high.
        LaneForm::Values if cell.value > 0.0 => vec![empty_cell(inner, style), bar(value, value, controls.body_edge)],
        LaneForm::Values => vec![empty_cell(inner, style)],
        // An on gate is a filled bar, at least a strip high, so a gate on at
        // value 0 still shows filled. An off gate keeps its value as a
        // hollow bar at least two strips high, so its inside shows: an off
        // gate at a low value never reads as the filled strip of an on gate
        // at 0. The gate differs by shape, not by colour alone.
        LaneForm::Both if cell.on => vec![empty_cell(inner, style), bar(value, value, controls.cell_strip)],
        LaneForm::Both if cell.value > 0.0 => {
            vec![empty_cell(inner, style), bar(empty, value, 2.0 * controls.cell_strip)]
        }
        LaneForm::Both => vec![empty_cell(inner, style)],
    }
}
