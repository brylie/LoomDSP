//! Where a panel's parts stand on its tile: a widget's column, half a grid
//! unit right on a row the panel moves so it can centre, and the rectangles
//! of frames and labels (panels.md, Half a unit).

use super::{GRID, ModuleView, ROW, Scene, WidgetView};
use kudelma_ui_core::{Point, Rect, Size, Vector};

impl Scene {
    /// The size nearest to `wished` that tile `id` can take where it stands,
    /// with one grid step left to its neighbours (free-places.md).
    pub fn free_tile_size(&self, id: u32, wished: Size) -> Size {
        let Some(tile) = self.module(id) else {
            return wished;
        };
        let others: Vec<Rect> = self
            .modules()
            .iter()
            .filter(|other| other.id != id)
            .map(ModuleView::bounds)
            .collect();
        crate::free_place::free_size(tile.bounds(), wished, &others)
    }
}

impl ModuleView {
    /// The room of a number in port row `index`: the outputs' half of the
    /// row, up to where the outputs' labels end, so its box ends level with
    /// them (panels.md, Beside an input).
    pub(crate) fn row_room(&self, index: usize) -> Rect {
        let half = self.width() * 0.5;
        Rect::new(
            Point::new(self.position.x + half, self.port_y(true, index) - ROW * 0.5),
            Size::new((half - self.label_start(true, 0)).max(0.0), ROW),
        )
    }

    /// How far `widget` stands right of its column: half a grid unit on a
    /// row the panel moves, and nothing elsewhere.
    pub(super) fn half_shift(&self, widget: &WidgetView) -> Vector {
        let half = if self.panel.half_right.contains(&widget.y) {
            GRID * 0.5
        } else {
            0.0
        };
        Vector::new(half, 0.0)
    }

    /// The first and past-the-last columns `widget` covers, in half grid
    /// units, its half-unit shift counted, so widgets on rows the panel moves
    /// compare with widgets on rows it does not.
    pub(super) fn half_columns(&self, widget: &WidgetView) -> (u16, u16) {
        let shift = u16::from(self.panel.half_right.contains(&widget.y));
        let start = 2 * u16::from(widget.x) + shift;
        (start, start + 2 * u16::from(widget.size().0))
    }

    /// The world bounds of the rectangle at (`x`, `y`) of the panel, in grid
    /// units.
    pub(super) fn panel_rect(&self, x: u8, y: u8, width: u8, height: u8) -> Rect {
        let origin = self.panel_origin();
        Rect::new(
            Point::new(origin.x + f32::from(x) * GRID, origin.y + f32::from(y) * GRID),
            Size::new(f32::from(width) * GRID, f32::from(height) * GRID),
        )
    }

    /// The world bounds of the panel's frame `index`: the border of a group.
    pub fn frame_bounds(&self, index: usize) -> Option<Rect> {
        let frame = self.panel.frames.get(index)?;
        Some(self.panel_rect(frame.x, frame.y, frame.width, frame.height))
    }

    /// The world bounds of the panel's label `index`: the room of its text.
    pub fn label_bounds(&self, index: usize) -> Option<Rect> {
        let label = self.panel.labels.get(index)?;
        Some(self.panel_rect(label.x, label.y, label.width, 1))
    }
}
