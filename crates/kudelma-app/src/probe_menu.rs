//! The probe menu: right-click an output or a cable, then Add scope or Add
//! meter places that module next to it, already connected. Spec:
//! `docs/design/panels.md`, Add scope and Add meter.

use kudelma_canvas::{GRID, PortRef};
use kudelma_core::ModuleDescriptor;
use kudelma_modules::display;
use kudelma_ui_core::{Point, Rect, Size};

/// Width of the menu.
pub(crate) const WIDTH: f32 = crate::style::PANELS.probe_menu_width;
/// Height of one item.
const ITEM_HEIGHT: f32 = crate::style::PANELS.menu_item;
/// The room inside the menu, around its items.
const PADDING: f32 = crate::style::SPACE_SMALL;
/// Height of the whole menu, for keeping it inside the canvas: its two
/// items and the padding above and below.
const HEIGHT: f32 = PADDING + ITEM_HEIGHT + ITEM_HEIGHT + PADDING;

/// How far right of the output the new module's corner goes.
const GAP: f32 = crate::style::PANELS.probe_gap_cells * GRID;
/// How far down the new module moves while it overlaps a tile.
const STEP: f32 = crate::style::PANELS.probe_step_cells * GRID;

/// What the menu adds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// A scope (`core.display.scope`).
    Scope,
    /// A level meter (`core.display.meter`).
    Meter,
}

impl Probe {
    /// The module kind it adds.
    pub fn id(self) -> &'static str {
        match self {
            Self::Scope => display::SCOPE.id,
            Self::Meter => display::METER.id,
        }
    }

    /// The menu item and undo step name, such as "add scope".
    pub fn verb(self) -> &'static str {
        match self {
            Self::Scope => "add scope",
            Self::Meter => "add meter",
        }
    }
}

/// What the menu asks of the app.
#[derive(Debug, Clone)]
pub enum Message {
    /// An item was chosen.
    Pick(Probe),
    /// Escape, or a click outside the menu.
    Close,
}

/// An open menu.
pub struct ProbeMenu {
    /// The output to probe.
    pub output: PortRef,
    /// Where it was opened, in world units: the output port, or the point
    /// clicked on a cable.
    pub world: Point,
    /// The menu's top-left corner, in window coordinates.
    at: Point,
}

impl ProbeMenu {
    /// Opens the menu at a window point, moved so it stays inside `area`.
    pub fn open(output: PortRef, world: Point, at: Point, area: Rect) -> Self {
        let x = at.x.min(area.x + area.width - WIDTH).max(area.x);
        let y = at.y.min(area.y + area.height - HEIGHT).max(area.y);
        Self {
            output,
            world,
            at: Point::new(x, y),
        }
    }

    /// The menu's top-left corner, in window coordinates, moved inside the
    /// canvas when it opened.
    pub fn at(&self) -> Point {
        self.at
    }
}

/// Where a new probe module goes: its top-left corner 3 grid units right of
/// `anchor`, with its first input as close to the anchor's height as the
/// grid allows, moved down in steps of 2 grid units until it overlaps none
/// of `tiles`.
pub fn place(descriptor: &ModuleDescriptor, anchor: Point, tiles: &[Rect]) -> Point {
    let (width, height) = crate::scene::default_panel_size(descriptor);
    let size: Size = kudelma_canvas::tile_size_of(
        descriptor.inputs.len(),
        descriptor.outputs.len(),
        (width, height),
        kudelma_canvas::beside_columns(descriptor.panel.beside_ports, descriptor.has_port_lamp(&[])),
    );
    // The first input's centre, measured from the tile's top, as
    // `ModuleView::input_position` places it.
    let input = kudelma_canvas::HEADER + kudelma_canvas::ROW * 0.5;
    let start = kudelma_canvas::snap(Point::new(anchor.x + GAP, anchor.y - input));
    let mut corner = start;
    // Jump straight to the first step below a blocking tile: the same place
    // stepping would reach. Each jump passes one tile, so this ends after at
    // most one jump per tile. Far from the origin, f32 can no longer add a
    // step, so stop if a jump does not move.
    while let Some(tile) = tiles.iter().find(|tile| tile.intersects(Rect::new(corner, size))) {
        let steps = ((tile.y + tile.height - start.y) / STEP).ceil();
        let next = start.y + steps * STEP;
        if next <= corner.y {
            break;
        }
        corner.y = next;
    }
    corner
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod app_tests;
