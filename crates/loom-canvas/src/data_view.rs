//! Pictures of data widgets (panel-widgets.md, Shapes and data): a step
//! grid's cells, drawn from plain data the app gives.
//!
//! Each grid's picture is kept until its data, its place, or the style
//! changes, and then only that grid's is built again. The pictures have a
//! buffer of their own on the GPU, so turning a knob never rebuilds a grid,
//! and a grid that changes never rebuilds the controls.

use crate::gpu::BuildKey;
use crate::scene::{GRID, Scene, WidgetViewKind, next_generation};
use crate::stats::{Counter, count};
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
    /// under the lanes holds a scrollbar.
    pub scrolls: bool,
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
        let height = CELL_UNITS * lanes + 1 + u8::from(self.scrolls) + caption;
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
    /// grid whose top left corner is at `origin`.
    pub fn cell_rect(&self, origin: Point, lane: usize, step: usize) -> Rect {
        let side = f32::from(CELL_UNITS) * GRID;
        let start = self.lane_origin(origin, lane);
        Rect::new(Point::new(start.x + step as f32 * side, start.y), Size::new(side, side))
    }

    /// The drawn cell whose square holds `point`, as (lane, step), on a grid
    /// whose top left corner is at `origin` and that shows `data`. `None` on
    /// the column of lane names, the marker row, the rows under the lanes,
    /// and past a lane's drawn steps, where no cell is drawn.
    pub fn cell_at(&self, origin: Point, data: &GridData, point: Point) -> Option<(usize, usize)> {
        let side = f32::from(CELL_UNITS) * GRID;
        let start = self.lane_origin(origin, 0);
        let (x, y) = ((point.x - start.x) / side, (point.y - start.y) / side);
        if x < 0.0 || y < 0.0 {
            return None;
        }
        let (lane, step) = (y as usize, x as usize);
        let drawn = data.lanes.get(lane)?.len().min(usize::from(self.across));
        (lane < self.lanes.len() && step < drawn).then_some((lane, step))
    }

    /// The gap after lane `lane`'s last drawn cell, to the right edge of the
    /// cells, on a grid whose top left corner is at `origin`: where its
    /// length mark is drawn and hovers. `None` for a lane that draws every
    /// step of its slot, or as many steps as fit across, as it has no mark
    /// (panel-widgets.md, Step grid, Length mark).
    pub fn mark_rect(&self, origin: Point, data: &GridData, lane: usize) -> Option<Rect> {
        let side = f32::from(CELL_UNITS) * GRID;
        let drawn = data.lanes.get(lane)?.len();
        let across = usize::from(self.across);
        if lane >= self.lanes.len() || drawn >= *data.steps.get(lane)? || drawn >= across {
            return None;
        }
        let start = self.lane_origin(origin, lane);
        let left = start.x + drawn as f32 * side;
        Some(Rect::new(
            Point::new(left, start.y),
            Size::new((across - drawn) as f32 * side, side),
        ))
    }

    /// The lane whose length mark's gap holds `point`, on a grid whose top
    /// left corner is at `origin` and that shows `data`.
    pub fn mark_at(&self, origin: Point, data: &GridData, point: Point) -> Option<usize> {
        (0..self.lanes.len()).find(|&lane| {
            self.mark_rect(origin, data, lane)
                .is_some_and(|gap| gap.contains(point))
        })
    }

    /// The step of lane `lane` under `x`, clamped to its drawn steps, for a
    /// drag that runs along a lane: the pointer may be past either end, or
    /// on another lane, and the drag still stays in its lane. `None` when the
    /// lane draws no step.
    pub fn step_along(&self, origin: Point, data: &GridData, lane: usize, x: f32) -> Option<usize> {
        let side = f32::from(CELL_UNITS) * GRID;
        let drawn = data.lanes.get(lane)?.len().min(usize::from(self.across));
        let last = drawn.checked_sub(1)?;
        let along = ((x - self.lane_origin(origin, lane).x) / side).floor();
        Some(if along < 0.0 { 0 } else { (along as usize).min(last) })
    }

    /// The value the height `y` stands for in lane `lane`: 1 at the top of a
    /// cell's inside and 0 at its bottom, `inset` in from its square, and
    /// clamped there, so drawing above or below the lane gives its ends.
    pub fn value_at(&self, origin: Point, lane: usize, y: f32, inset: f32) -> f32 {
        let side = f32::from(CELL_UNITS) * GRID;
        let top = self.lane_origin(origin, lane).y + inset;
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

/// One cell of a step grid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GridCell {
    /// The gate, or whether a chord lane's step holds a chord: a Rest is
    /// not one, and is not filled.
    pub on: bool,
    /// The value, from 0 to 1.
    pub value: f32,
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
    /// Each chord lane's chords in words, one for each drawn step, `None`
    /// where the step holds no chord; empty for a lane of another kind.
    /// The app writes them, so the hover text builds none.
    pub chords: Vec<Vec<Option<String>>>,
}

/// The data of every step grid in a scene, by module and widget index, as
/// the app last gave it.
#[derive(Debug)]
pub struct DataViews {
    grids: HashMap<(u32, usize), Arc<GridData>>,
    /// Drawn from the scene's counter, so no two stores, and no two states
    /// of one store, share a generation: a store put in another's place is
    /// never taken for it.
    generation: u64,
}

impl Default for DataViews {
    fn default() -> Self {
        Self {
            grids: HashMap::new(),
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

    /// Forgets every grid for which `keep` is false: one whose module or
    /// widget is gone.
    pub fn retain(&mut self, mut keep: impl FnMut(u32, usize) -> bool) {
        let before = self.grids.len();
        self.grids.retain(|&(module, widget), _| keep(module, widget));
        if self.grids.len() != before {
            self.generation = next_generation();
        }
    }

    /// The data of the grid at widget `widget` of module `module`.
    pub fn grid(&self, module: u32, widget: usize) -> Option<&GridData> {
        self.grids.get(&(module, widget)).map(|data| &**data)
    }

    /// A number that moves whenever any grid's data does.
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

/// What one grid's picture was built from: its data, by its allocation, its
/// place, and the style.
#[derive(Debug, Clone)]
struct PictureKey {
    data: Arc<GridData>,
    rect: [f32; 4],
    style: u64,
}

impl PartialEq for PictureKey {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.data, &other.data) && self.rect == other.rect && self.style == other.style
    }
}

/// A grid's picture, and what it was built from.
type Kept = (PictureKey, Arc<[Shape]>);

/// Each grid's last picture, by module and widget index.
#[derive(Debug, Default)]
pub(crate) struct Pictures {
    kept: RefCell<HashMap<(u32, usize), Kept>>,
}

/// The pictures of every data widget the frame draws, in one buffer.
#[derive(Debug, Default)]
pub(crate) struct DataGeometry {
    /// The scene, the data, the steps, and the style this was built from.
    pub key: BuildKey,
    /// The cells of every grid.
    pub shapes: Vec<Shape>,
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
        let mut seen = HashSet::new();
        let mut shapes = Vec::new();
        let mut built = 0;
        // A tile at the header-and-jacks step draws no widget
        // (visual-system.md, Level of detail).
        let modules = scene
            .modules()
            .iter()
            .filter(|m| steps.of(m.id) != crate::Detail::HeaderAndJacks);
        for module in modules {
            for (index, widget) in module.panel.widgets.iter().enumerate() {
                let WidgetViewKind::Grid(view) = &widget.kind else {
                    continue;
                };
                let (Some(rect), Some(data)) = (module.widget_bounds(index), views.grids.get(&(module.id, index)))
                else {
                    continue;
                };
                let key = PictureKey {
                    data: data.clone(),
                    rect: [rect.x, rect.y, rect.width, rect.height],
                    style: style_key,
                };
                let picture = match kept.get(&(module.id, index)) {
                    Some((old, picture)) if *old == key => picture.clone(),
                    _ => {
                        let picture: Arc<[Shape]> = grid_picture(view, data, rect, style).into();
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
        Self {
            key: BuildKey::default(),
            shapes,
            built,
        }
    }
}

/// The cells of one grid at `rect`: the lanes under the marker row and right
/// of the column of lane names, each cell a rounded box inset from its
/// square, and nothing past a lane's drawn steps or past what fits across.
fn grid_picture(view: &GridView, data: &GridData, rect: Rect, style: &Style) -> Vec<Shape> {
    count(Counter::DataBuilds);
    let controls = &style.canvas.controls;
    let side = f32::from(CELL_UNITS) * GRID;
    let inset = controls.cell_inset;
    let mut shapes = Vec::new();
    for (lane, (form, cells)) in view.lanes.iter().map(|l| l.form).zip(&data.lanes).enumerate() {
        let start = view.lane_origin(Point::new(rect.x, rect.y), lane);
        let top = start.y;
        for (step, cell) in cells.iter().take(usize::from(view.across)).enumerate() {
            let left = start.x + step as f32 * side;
            let inner = Rect::new(
                Point::new(left + inset, top + inset),
                Size::new(side - 2.0 * inset, side - 2.0 * inset),
            );
            shapes.extend(cell_shapes(form, *cell, inner, style));
        }
        // The length mark: an upright line just past the last drawn cell,
        // as tall as a cell's inside, 3:1 on the tile (`Floor::Mark`).
        if let Some(gap) = view.mark_rect(Point::new(rect.x, rect.y), data, lane) {
            let line = Rect::new(
                Point::new(gap.x + inset, gap.y + inset),
                Size::new(controls.edge, side - 2.0 * inset),
            );
            let edge = style.surfaces.control_edge;
            shapes.push(Shape::new(line, 0.0, edge, edge, 0.0));
        }
    }
    shapes
}

/// The shapes of one cell inside `inner`: its frame, and what it holds.
fn cell_shapes(form: LaneForm, cell: GridCell, inner: Rect, style: &Style) -> Vec<Shape> {
    let controls = &style.canvas.controls;
    let (value, edge) = (style.roles.value, style.surfaces.control_edge);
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
