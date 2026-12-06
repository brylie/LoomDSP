//! A step grid's playing step, drawn over the scene every frame: an outline
//! on each lane's playing cell and a filled marker above it in the marker
//! row, or one outline on the whole column when one display serves every
//! lane. A playing step out of view marks the scrollbar's arrow at that end
//! instead, and never scrolls the grid (panel-widgets.md, Step grid,
//! Playing step).

use super::marks;
use crate::controls::GridPlaying;
use crate::data_view::{GridData, GridPlace, GridView};
use crate::input::{CanvasInput, CanvasModel, Detail, Overlay};
use crate::scene::GRID;
use loom_ui::paint::Shape;
use loom_ui_core::{Color, Point, Rect, Size};

#[cfg(test)]
mod tests;

/// Where a playing step falls on a grid scrolled to `first`, `across` steps
/// wide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    /// In view, at that step.
    Shown(usize),
    /// Left of the first column.
    Before,
    /// Right of the last column.
    After,
}

/// Where `step` of a lane that draws `drawn` steps falls on a grid
/// scrolled to `first`, `across` steps wide: `None` past the lane's
/// length, which draws no mark.
pub(crate) fn place_of(step: usize, drawn: usize, first: usize, across: usize) -> Option<Place> {
    if step >= drawn {
        return None;
    }
    Some(if step < first {
        Place::Before
    } else if step >= first + across {
        Place::After
    } else {
        Place::Shown(step)
    })
}

/// The shapes that mark `playing` on the grid `view` at `place` showing
/// `data`, with `px` one screen pixel in world units.
pub(crate) fn shapes(
    view: &GridView,
    data: &GridData,
    place: GridPlace,
    playing: &GridPlaying,
    px: f32,
    style: &loom_style::Style,
) -> Vec<Shape> {
    let colour = style.roles.light_on;
    let width = style.canvas.controls.body_edge * px;
    let radius = style.canvas.controls.cell_radius;
    let across = usize::from(view.across);
    let mut shapes = Vec::new();
    let mut ends = [false; 2];
    // Each step in view, with the lanes that draw it there.
    let mut columns: Vec<(usize, Vec<usize>)> = Vec::new();
    let lanes = playing.steps.iter().enumerate().take(view.lanes.len());
    for (lane, step) in lanes {
        let drawn = data.lanes.get(lane).map_or(0, Vec::len);
        match step.and_then(|step| place_of(step, drawn, place.first, across)) {
            Some(Place::Shown(step)) => {
                if !playing.column {
                    shapes.push(marks::ring(view.cell_rect(place, lane, step), radius, width, colour));
                }
                match columns.iter_mut().find(|(at, _)| *at == step) {
                    Some((_, lanes)) => lanes.push(lane),
                    None => columns.push((step, vec![lane])),
                }
            }
            Some(Place::Before) => ends[0] = true,
            Some(Place::After) => ends[1] = true,
            None => {}
        }
    }
    for (step, lanes) in &columns {
        let step = *step;
        let top = view.cell_rect(place, 0, step);
        if playing.column {
            // One outline for each run of lanes that draw the step, so a
            // shorter lane's empty place is never ringed.
            for run in runs(lanes) {
                let (first, last) = (view.cell_rect(place, run.0, step), view.cell_rect(place, run.1, step));
                let column = Rect::new(first.position(), Size::new(first.width, last.y + last.height - first.y));
                shapes.push(marks::ring(column, radius, width, colour));
            }
        }
        // The filled marker in the row above the lanes, half a cell wide
        // and half the row high, so the step shows by shape as well as by
        // colour (rule 8).
        let marker = Rect::new(
            Point::new(top.center_x() - top.width * 0.25, top.y - GRID * 0.75),
            Size::new(top.width * 0.5, GRID * 0.5),
        );
        shapes.push(Shape::new(marker, radius, colour, Color::TRANSPARENT, 0.0));
    }
    // Out of view: the scrollbar's arrow at that end is ringed.
    let scroll = &style.chrome.scroll;
    if let Some(parts) = view.bar_parts(place, data, scroll.width, scroll.min_thumb) {
        for (end, rect) in [(ends[0], parts.back), (ends[1], parts.forward)] {
            if end {
                shapes.push(marks::ring(rect, radius, width, colour));
            }
        }
    }
    shapes
}

/// The runs of next-door lanes in `lanes`, which rise, as their first
/// and last lane.
fn runs(lanes: &[usize]) -> Vec<(usize, usize)> {
    let mut runs: Vec<(usize, usize)> = Vec::new();
    for &lane in lanes {
        match runs.last_mut() {
            Some(run) if run.1 + 1 == lane => run.1 = lane,
            _ => runs.push((lane, lane)),
        }
    }
    runs
}

impl CanvasModel<'_> {
    /// Every step grid's playing step, at the Full and the Reduced step:
    /// a tile at header-and-jacks draws no grid (rule 9).
    pub(in crate::input) fn playing_marks(&self, state: &CanvasInput, px: f32, overlay: &mut Overlay) {
        let Some(values) = self.values else {
            return;
        };
        for module in self.scene.modules() {
            if self.steps(state).of(module.id) == Detail::HeaderAndJacks {
                continue;
            }
            for widget in 0..module.panel.widgets.len() {
                let Some(playing) = values.grid_playing(module.id, widget) else {
                    continue;
                };
                let Some((view, place, data)) = self.grid_parts(module.id, widget) else {
                    continue;
                };
                overlay
                    .shapes
                    .extend(shapes(view, data, place, playing, px, self.style));
            }
        }
    }
}
