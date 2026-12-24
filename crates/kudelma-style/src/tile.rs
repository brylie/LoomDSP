//! The size of a module's tile: plain arithmetic on its port counts, its
//! panel's grid size, and the tile tokens (visual-system.md, Module anatomy,
//! The layout).
//!
//! It draws nothing, so the canvas, the app's automatic placement, and the
//! command-line tool share it, and only the canvas brings in the GPU.

use crate::DARK;
use kudelma_ui_core::Size;

/// Size of the snap grid and the panel's unit, in world units. Tile
/// geometry is layout, not look, so it is read from the one definition when
/// this crate builds, never from a borrowed style: a style changes no
/// tile's size, and no saved patch moves (visual-system.md, How the
/// definition is built).
pub const GRID: f32 = DARK.canvas.tile.grid;
/// The fewest grid units a tile is wide.
pub const MIN_COLUMNS: u8 = 11;
/// Width of a module tile with a small or empty panel: [`MIN_COLUMNS`]
/// grid units.
pub const TILE_WIDTH: f32 = MIN_COLUMNS as f32 * GRID;
/// Width of each port label column, in grid units: a tile is at least two
/// of them wide.
pub const LABEL_COLUMNS: u8 = 4;
/// Width of the output column beside a panel, in grid units: one unit more
/// than a label column, so a short label of two words, such as
/// "Out left", is whole (panels.md, Beside the ports).
pub const BESIDE_COLUMNS: u8 = 5;
/// Space between the last port row and the panel.
pub const PANEL_TOP: f32 = DARK.canvas.tile.panel_top;
/// Height of the title row at the top of a tile.
pub const HEADER: f32 = DARK.canvas.tile.header;
/// Height of one port row: the port's pointer target.
pub const ROW: f32 = DARK.canvas.tile.row;
/// Space under the panel, or under the last port row.
pub const PADDING: f32 = DARK.canvas.tile.padding;

/// Size of a tile in world units, for layout code that places tiles before
/// building a scene (visual-system.md, Module anatomy, The layout): the
/// header, a row for each port of the side with more, the panel at the
/// tile's full width, and the padding, rounded up to whole grid units. The
/// width is the larger of the panel and the two label columns, and at least
/// [`MIN_COLUMNS`].
pub fn tile_size(inputs: usize, outputs: usize, panel_width: u8, panel_height: u8) -> Size {
    tile_size_of(inputs, outputs, (panel_width, panel_height), None)
}

/// The width of the output column beside a panel, in grid units, or `None`
/// for a panel under the ports. A lamp beside one of the column's jacks
/// widens it by the fewest whole units that hold the lamp's cell and the
/// word gap after it, so its labels keep their room (module-faces.md, A lamp
/// beside one jack).
pub fn beside_columns(beside_ports: bool, port_lamp: bool) -> Option<u8> {
    let lamp = DARK.port_lamp_room() / GRID;
    let lamp = if port_lamp { lamp.ceil() as u8 } else { 0 };
    beside_ports.then_some(BESIDE_COLUMNS + lamp)
}

/// [`tile_size`] for a panel that may stand beside the ports: such a panel
/// starts under the input rows, left of an output column `beside` grid
/// units wide (from [`beside_columns`]), and the tile is as tall as the
/// taller of the output column and the inputs with the panel under them
/// (panels.md, Beside the ports).
pub fn tile_size_of(inputs: usize, outputs: usize, (width, height): (u8, u8), beside: Option<u8>) -> Size {
    let beside_ports = beside.is_some();
    let units = match (width, beside) {
        (0, _) => 0,
        (width, Some(column)) => width.saturating_add(PANEL_MARGIN + column),
        (width, None) => width.saturating_add(PANEL_MARGIN),
    };
    let units = units.max(2 * LABEL_COLUMNS).max(MIN_COLUMNS);
    let height = (content_height(inputs, outputs, height, beside_ports) / GRID).ceil() * GRID;
    Size::new(f32::from(units) * GRID, height)
}

/// The room a tile keeps beside its panel, half of it on each side, so no
/// control touches the tile's side (visual-system.md, Shared measures).
pub const PANEL_MARGIN: u8 = 1;

/// The gap between two columns of placed tiles, for their cables
/// (`docs/design/auto-placement.md`).
pub const COLUMN_GAP: f32 = 4.0 * GRID;
/// The gap between two placed tiles in a column.
pub const ROW_GAP: f32 = 2.0 * GRID;

/// The most grid units a resized tile has each way.
const MOST_GROWN: f32 = 64.0;

/// Size of a tile the player resized to `saved` grid units, which is never
/// under its `least` size (`docs/design/panels.md`, Resizable tiles).
pub fn grown_size(least: Size, (width, height): (u8, u8)) -> Size {
    let side = |units: u8, least: f32| (f32::from(units) * GRID).clamp(least, least.max(MOST_GROWN * GRID));
    Size::new(side(width, least.width), side(height, least.height))
}

/// The height a tile's parts take, before it rounds up to the grid: the
/// header, the port rows, and the panel under them, or under the inputs
/// alone beside the ports.
pub fn content_height(inputs: usize, outputs: usize, panel_height: u8, beside_ports: bool) -> f32 {
    let panel = if panel_height > 0 {
        PANEL_TOP + f32::from(panel_height) * GRID
    } else {
        0.0
    };
    if beside_ports {
        let column = outputs as f32 * ROW;
        let left = inputs as f32 * ROW + panel;
        HEADER + column.max(left) + PADDING
    } else {
        HEADER + inputs.max(outputs) as f32 * ROW + panel + PADDING
    }
}

#[cfg(test)]
mod tests;
