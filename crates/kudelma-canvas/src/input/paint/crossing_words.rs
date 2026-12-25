//! A crossing grid's words (panel-widgets.md, Crossing grid): the outputs
//! over the columns, the inputs beside the rows, and each crossing's level
//! in whole dB, or "M" while it is muted.

use super::{CanvasModel, one_line};
use crate::controls::PanelValues;
use crate::crossings::{HEADING_COLUMNS, cell_rect, place_rect, strip};
use crate::scene::{GRID, ModuleView, WidgetViewKind};
use kudelma_ui::paint::{Align, TextPainter};
use kudelma_ui_core::{Point, Rect};

/// What a muted crossing's strip shows in place of its number.
const MUTED: &str = "M";

/// The mark of a turned grid: "↻ 1".
pub(crate) fn turned_mark(rotation: usize) -> String {
    format!("\u{21BB} {rotation}")
}

impl CanvasModel<'_> {
    /// Paints the words of each crossing grid on `module`: its headings
    /// and each cell's number, or "M" while muted, in the cell its rotation
    /// puts it in. A silent cell that is not muted has none: its dot says
    /// it.
    pub(super) fn paint_crossing_words(
        &self,
        (module, values): (&ModuleView, &PanelValues),
        (zoom, clip): (f32, Rect),
        to_screen: &dyn Fn(Point) -> Point,
        painter: &mut dyn TextPainter,
    ) {
        let style = self.style;
        let (small, body) = (style.type_scale.small * zoom, style.type_scale.body * zoom);
        for (index, widget) in module.panel.widgets.iter().enumerate() {
            let WidgetViewKind::Crossings(view) = &widget.kind else {
                continue;
            };
            let Some(rect) = module.widget_bounds(index) else {
                continue;
            };
            for (column, name) in view.columns.iter().enumerate() {
                let cell = place_rect(rect, view, view.cell(0, column), style);
                let anchor = Point::new(cell.center_x(), rect.y + GRID * 0.5);
                let width = cell.width + style.canvas.controls.crossing_gap;
                let run = one_line(
                    name,
                    small,
                    width * zoom,
                    Align::Center,
                    to_screen(anchor),
                    style.surfaces.text,
                    clip,
                );
                painter.text(&run);
            }
            for (row, name) in view.rows.iter().enumerate() {
                let cell = place_rect(rect, view, view.cell(row, 0), style);
                let inset = style.canvas.controls.crossing_heading_inset;
                let anchor = Point::new(rect.x + inset, cell.center_y());
                let width = f32::from(HEADING_COLUMNS) * GRID - inset;
                let run = one_line(
                    name,
                    body,
                    width * zoom,
                    Align::Left,
                    to_screen(anchor),
                    style.surfaces.text,
                    clip,
                );
                painter.text(&run);
            }
            let Some(value) = values.get(module.id, index).and_then(|v| v.crossings.as_ref()) else {
                continue;
            };
            // A turned grid says so at the tile's top right, where a POLY
            // badge would stand: "↻ 1" (panel-widgets.md, Crossing grid,
            // Rotation). On a surface, which has no module header over
            // the grid, it goes in the grid's empty top left corner,
            // right-aligned against the row headings, level with the column
            // headings (Exposed on a surface).
            if value.turn.rotation > 0 {
                let pad = style.canvas.header_pad;
                let (anchor, width) = if view.on_surface {
                    let corner = f32::from(HEADING_COLUMNS) * GRID;
                    (Point::new(rect.x + corner - pad, rect.y + GRID * 0.5), corner * 0.5)
                } else {
                    let tile = module.bounds();
                    let anchor = Point::new(tile.x + tile.width - pad, tile.y + crate::scene::HEADER * 0.5);
                    (anchor, tile.width * 0.5)
                };
                painter.text(&one_line(
                    &turned_mark(value.turn.rotation),
                    crate::tile_text::BADGE_SIZE * zoom,
                    width * zoom,
                    Align::Right,
                    to_screen(anchor),
                    style.surfaces.text_dim,
                    clip,
                ));
            }
            for (at, state) in value
                .cells
                .iter()
                .enumerate()
                .filter(|(_, state)| state.muted || !state.silent)
            {
                // The numbers are of the layout a fade reaches only.
                let room = strip(cell_rect(rect, view, at, value.turn.rotation, style), style);
                let (text, colour) = if state.muted {
                    (MUTED, style.surfaces.text_dim)
                } else {
                    (state.number.as_str(), style.surfaces.text)
                };
                let width = (room.width - 2.0 * crate::crossings::inset(style)) * zoom;
                painter.text(&one_line(
                    text,
                    small,
                    width,
                    Align::Center,
                    to_screen(room.center()),
                    colour,
                    clip,
                ));
            }
        }
    }
}
