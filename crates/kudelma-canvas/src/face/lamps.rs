//! A lamp column: a cell beside each port of a routed group, lit for the
//! one in use now (module-faces.md, The lamp column). The face's area is
//! the column of those ports' rows, so each cell sits on its jack's row.
//! The unlit cells are the still picture; the fills are live, drawn by the
//! overlay, so a stepping column builds no tile again.

use super::{Archetype, FaceLayout};
use crate::controls::slot;
use crate::scene::{ModuleView, NameSide, ROW, WidgetViewKind};
use kudelma_style::Style;
use kudelma_ui::paint::Shape;
use kudelma_ui_core::{Color, Point, Rect, Size};

/// The most cells a column has: a key column's twelve keys, one for each
/// note name.
pub const MAX_LAMPS: usize = 12;

/// The note names of a key column's keys, from C at the top, spelled as
/// the app's other note names are.
pub const KEY_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

/// True for a sharp's key, a black key, by its place from C.
pub const fn is_sharp(index: usize) -> bool {
    matches!(index % 12, 1 | 3 | 6 | 8 | 10)
}

/// The still picture: how many rows the column spans, and how many of them
/// have a cell, since a port past the module's count has none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct LampPicture {
    /// The routed ports, one row each: the column's height.
    pub rows: usize,
    /// The ports in use, from the first: each has a cell.
    pub cells: usize,
    /// True for a key column: its cells are keys, white for a natural and
    /// black for a sharp, each with its note name inside
    /// (module-faces.md, The lamp column, Keys).
    pub keys: bool,
    /// Rows among the cells in use that have no slot, bit k for row k: an
    /// input with no cable, which the module ignores, so an empty slot
    /// would say "low" untruly. Logic (module-faces.md, The lamp column).
    pub bare: u16,
    /// True for a column whose lit cells carry a voice, and not a light:
    /// they take the voice cells' colours (module-faces.md, Voice numbers in
    /// the lamps).
    pub voices: bool,
}

/// How lit each cell is now, which the overlay draws. A copy, so the frame
/// budget keeps it as drawn.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LampsLive {
    /// Each cell's fill, from 0, unlit, to 1, fully lit: the one in use is
    /// 1, and a fade lights two in part.
    pub fills: [f32; MAX_LAMPS],
    /// The cell in use now, which a fade moves toward; `None` while none
    /// is.
    pub now: Option<usize>,
    /// The number of the voice in each cell, from 1, or 0 for none, in a
    /// column of voices.
    pub numbers: [u8; MAX_LAMPS],
    /// How many voices come in, in a column of voices.
    pub voices: u8,
}

impl LampsLive {
    /// The cells lit at all, from 0.
    pub fn lit(&self) -> impl Iterator<Item = usize> + '_ {
        self.fills.iter().enumerate().filter(|(_, f)| **f > 0.0).map(|(i, _)| i)
    }
}

/// Each cell's place in `layout`'s area, top to bottom: a square
/// `faces.lamp.cell` across, or for a key `faces.keys.width` wide and a
/// cell high, centred in its port's row, at most as large as the row.
pub fn cells(layout: &FaceLayout, picture: &LampPicture, style: &Style) -> Vec<Rect> {
    places(layout, picture, picture.cells, style)
}

/// The places of the first `count` cells of the column, in use or not.
fn places(layout: &FaceLayout, picture: &LampPicture, count: usize, style: &Style) -> Vec<Rect> {
    let area = layout.area;
    let rows = picture.rows.max(1);
    let row = area.height / rows as f32;
    let high = style.faces.lamp.cell.min(row).max(0.0);
    let wide = cell_width(picture.keys, style).min(area.width).max(0.0);
    (0..count.min(picture.rows))
        .map(|i| {
            let middle = Point::new(area.x + area.width * 0.5, area.y + row * (i as f32 + 0.5));
            Rect::new(
                Point::new(middle.x - wide * 0.5, middle.y - high * 0.5),
                Size::new(wide, high),
            )
        })
        .collect()
}

/// A cell's width: a key's for a key column, else a square's side.
pub fn cell_width(keys: bool, style: &Style) -> f32 {
    if keys {
        style.faces.keys.width
    } else {
        style.faces.lamp.cell
    }
}

/// The corner radius of a cell: a slot's.
fn radius(style: &Style) -> f32 {
    style.canvas.controls.track_radius
}

/// The still picture: every cell in use as a sunk, unlit slot, or in a key
/// column, a natural's key as a flat mid grey and a sharp's as the slot.
pub(crate) fn build(layout: &FaceLayout, picture: &LampPicture, style: &Style, shapes: &mut Vec<Shape>) {
    let r = radius(style);
    let cells = cells(layout, picture, style).into_iter().enumerate();
    shapes.extend(cells.filter(|(i, _)| picture.bare & (1 << i) == 0).map(|(i, cell)| {
        if picture.keys && !is_sharp(i) {
            Shape::new(cell, r, style.faces.keys.natural, Color::TRANSPARENT, 0.0)
        } else {
            slot(cell, r, style)
        }
    }));
}

/// A key column's names, each with its place and colour: the name centred
/// in its key, `surfaces.text` on an unlit key and `faces.keys.text` on a
/// lit one, so the lit state has a cue besides its colour
/// (module-faces.md, The lamp column, Keys). None for square cells.
pub fn key_names(
    layout: &FaceLayout,
    picture: &LampPicture,
    live: Option<&LampsLive>,
    style: &Style,
) -> Vec<(&'static str, Point, Color)> {
    if !picture.keys {
        return Vec::new();
    }
    cells(layout, picture, style)
        .into_iter()
        .zip(KEY_NAMES)
        .enumerate()
        .map(|(i, (cell, name))| {
            let lit = live.is_some_and(|live| live.fills[i] >= 0.5);
            let colour = if lit {
                style.faces.keys.text
            } else {
                style.surfaces.text
            };
            (name, cell.center(), colour)
        })
        .collect()
}

/// The number of the voice in each cell that carries one, centred in it, with
/// its colour, dark on the lit cell. None for a column of another kind.
pub fn voice_numbers(
    layout: &FaceLayout,
    picture: &LampPicture,
    live: Option<&LampsLive>,
    style: &Style,
) -> Vec<(String, Point, Color)> {
    let Some(live) = live.filter(|_| picture.voices) else {
        return Vec::new();
    };
    cells(layout, picture, style)
        .into_iter()
        .zip(live.numbers)
        .filter(|(_, number)| *number > 0)
        .map(|(cell, number)| (number.to_string(), cell.center(), style.faces.voices.text))
        .collect()
}

/// The live marks: each lit cell filled in the light colour by how lit it
/// is, over its slot. No white and no outline: a lamp takes the light
/// colours (module-faces.md, rule 4). A port past the count that is lit,
/// as when modulation raises the count, gets its lit cell in its row with
/// no slot under it, so the column never hides a port in use. A cell with a
/// voice takes a held voice's colour instead, since it says no gate is high.
pub(crate) fn marks(layout: &FaceLayout, picture: &LampPicture, live: &LampsLive, style: &Style) -> Vec<Shape> {
    let r = radius(style);
    places(layout, picture, picture.rows, style)
        .into_iter()
        .zip(live.fills)
        .filter(|(_, fill)| *fill > 0.0)
        .map(|(cell, fill)| {
            let colour = if picture.voices {
                style.roles.gate
            } else {
                style.lamp_fill(fill.min(1.0))
            };
            Shape::new(cell, r, colour, Color::TRANSPARENT, 0.0)
        })
        .collect()
}

/// A lamp beside one jack: its sunk slot, and over it its fill by
/// `brightness`, in the light colour (module-faces.md, The lamp column, A
/// lamp beside one jack). The slot is always drawn, so a dark lamp still
/// shows that it is there. `area` is its row's part beside the jack.
pub(crate) fn port_lamp(area: Rect, brightness: f32, style: &Style) -> Vec<Shape> {
    let side = style.faces.lamp.cell.min(area.height).min(area.width).max(0.0);
    let middle = area.center();
    let cell = Rect::new(
        Point::new(middle.x - side * 0.5, middle.y - side * 0.5),
        Size::new(side, side),
    );
    let r = radius(style);
    let mut shapes = vec![slot(cell, r, style)];
    let b = brightness.clamp(0.0, 1.0);
    if b > 0.0 {
        shapes.push(Shape::new(cell, r, style.lamp_fill(b), Color::TRANSPARENT, 0.0));
    }
    shapes
}

impl ModuleView {
    /// The width of the output column beside the panel, in grid units, or
    /// `None` for a panel under the ports; a lamp beside a jack widens it.
    pub(crate) fn beside_columns(&self) -> Option<u8> {
        crate::scene::beside_columns(self.panel.beside_ports, self.first_lamp().is_some())
    }

    /// The outputs with a lamp beside their jack.
    fn port_lamps(&self) -> impl Iterator<Item = usize> + '_ {
        self.panel.widgets.iter().filter_map(|widget| match widget.kind {
            WidgetViewKind::Light { beside, .. } if !widget.hidden => beside,
            _ => None,
        })
    }

    /// The first output with a lamp between its jack and its name: a lamp
    /// beside one jack, or a cell of a lamp column whose ports keep their
    /// names.
    fn first_lamp(&self) -> Option<usize> {
        let named = || match self.lamp_archetype() {
            Some((true, first, _, _, true)) => Some(first),
            _ => None,
        };
        self.port_lamps().next().or_else(named)
    }

    /// Where a lamp beside an output's jack starts, from the jack's centre:
    /// where that port's label would start without it. `None` when no output
    /// has one before its name. A lamp column on the outputs stands on the
    /// same line.
    pub(crate) fn lamp_line(&self) -> Option<f32> {
        let port = self.outputs.get(self.first_lamp()?)?;
        Some(kudelma_style::DARK.label_start(port.shape))
    }

    /// Where every output label starts when an output has a lamp before its
    /// name: past the lamp's cell and the gap after it, the same for every
    /// output, so the labels keep one edge and read as a list
    /// (module-faces.md, A lamp beside one jack).
    pub(crate) fn lamp_label_start(&self) -> Option<f32> {
        let style = &kudelma_style::DARK;
        let room = match self.parts_first() {
            Some(_) => style.faces.parts.width + style.chrome.space.gap,
            None => style.port_lamp_room(),
        };
        Some(self.lamp_line()? + room)
    }

    /// The top part's pitch output, on a tile with part cells: they stand
    /// where a lamp column on the outputs would, two rows a part
    /// (module-faces.md, The part cells).
    pub(crate) fn parts_first(&self) -> Option<usize> {
        self.panel.widgets.iter().find_map(|widget| match &widget.kind {
            WidgetViewKind::Face(face) => match face.archetype {
                Archetype::Parts { first } => Some(usize::from(first)),
                _ => None,
            },
            _ => None,
        })
    }

    /// The place of the lamp beside output `index`'s jack, where the label
    /// would start without the lamp: its row high, and a cell wide, or the
    /// least pointer target if that is wider, centred on the cell (WCAG
    /// 2.2, SC 2.5.8).
    pub(crate) fn port_lamp_bounds(&self, index: usize) -> Rect {
        let row = self.port_row(true, index);
        let side = kudelma_style::DARK.faces.lamp.cell;
        let start = self.lamp_line().unwrap_or_else(|| self.label_start(true, index));
        let centre = self.output_position(index).x - start - side * 0.5;
        let wide = side.max(crate::scene::TARGET);
        Rect::new(Point::new(centre - wide * 0.5, row.y), Size::new(wide, ROW))
    }

    /// True when `point` is on a lamp beside a jack. It belongs to the tile,
    /// as a light does, so its port's row does not take the press there.
    pub(crate) fn on_port_lamp(&self, point: Point) -> bool {
        self.port_lamps()
            .any(|index| self.port_lamp_bounds(index).contains(point))
    }

    /// The tile's lamp column, if its face is one: which side it stands on,
    /// its first port, and how many ports it routes.
    pub fn lamp_column(&self) -> Option<(bool, usize, usize)> {
        self.lamp_archetype()
            .map(|(outputs, first, rows, ..)| (outputs, first, rows))
    }

    /// Where port `index`'s label would start with no lamp beside it.
    pub(crate) fn plain_label_start(&self, output: bool, index: usize) -> f32 {
        let ports = if output { &self.outputs } else { &self.inputs };
        let Some(port) = ports.get(index) else {
            return 0.0;
        };
        let mark = if !output && port.follows_transport.is_some() {
            kudelma_style::DARK.canvas.clock_mark.space
        } else {
            0.0
        };
        kudelma_style::DARK.label_start(port.shape) + mark
    }

    /// True when the tile has a lamp column on side `output` whose ports
    /// draw their names beside the cells (module-faces.md, The lamp column,
    /// Names).
    pub(crate) fn named_lamps(&self, output: bool) -> bool {
        self.lamp_archetype()
            .is_some_and(|(side, .., names)| side == output && names)
    }

    /// The tile's lamp column, with whether its cells are keys and whether
    /// its ports draw their names.
    fn lamp_archetype(&self) -> Option<(bool, usize, usize, bool, bool)> {
        if let Some(first) = self.parts_first() {
            // Part cells stand as a named column on the outputs does.
            return Some((true, first, crate::MAX_PART_CELLS * crate::PART_ROWS, false, true));
        }
        self.panel.widgets.iter().find_map(|widget| match &widget.kind {
            WidgetViewKind::Face(face) => match face.archetype {
                Archetype::Lamps {
                    outputs,
                    first,
                    rows,
                    keys,
                    names,
                } => Some((outputs, usize::from(first), usize::from(rows), keys, names)),
                _ => None,
            },
            _ => None,
        })
    }

    /// True when port `index` on side `output` has a lamp cell in place of
    /// its label: it draws no name (module-faces.md, The lamp column). False
    /// for a column whose ports keep their names beside the cells.
    pub fn lamp_hides_label(&self, output: bool, index: usize) -> bool {
        self.lamp_archetype().is_some_and(|(side, first, rows, _, names)| {
            !names && side == output && (first..first + rows).contains(&index)
        })
    }

    /// The bounds of a widget that stands on port rows rather than on the
    /// panel grid: a lamp column, a lamp beside one jack, or a number in a
    /// port row. `None` for any other widget, which the panel grid places.
    pub(crate) fn port_widget_bounds(&self, kind: &WidgetViewKind) -> Option<Option<Rect>> {
        match kind {
            WidgetViewKind::Face(face)
                if matches!(face.archetype, Archetype::Lamps { .. } | Archetype::Parts { .. }) =>
            {
                Some(self.lamp_bounds())
            }
            WidgetViewKind::Face(face) if matches!(face.archetype, Archetype::Fork { .. }) => Some(self.fork_bounds()),
            WidgetViewKind::Light { beside: Some(port), .. } => Some(Some(self.port_lamp_bounds(*port))),
            _ => match kind.name_side() {
                NameSide::InPortRow(row) => Some(Some(self.row_room(row))),
                _ => None,
            },
        }
    }

    /// The lamp column's area: a cell wide, or a key wide, from the top of
    /// its first port's row down through its last, standing where those
    /// ports' labels start, so each cell is beside its jack. A lamp beside
    /// one jack on the same side stands in the same line, so the column
    /// does not move in with the labels.
    pub(crate) fn lamp_bounds(&self) -> Option<Rect> {
        let (output, first, rows, keys, _) = self.lamp_archetype()?;
        let top = self.port_row(output, first);
        let side = match self.parts_first() {
            Some(_) => kudelma_style::DARK.faces.parts.width,
            None => cell_width(keys, &kudelma_style::DARK),
        };
        let start = self
            .lamp_line()
            .filter(|_| output)
            .unwrap_or_else(|| self.plain_label_start(output, first));
        let x = if output {
            self.output_position(first).x - start - side
        } else {
            self.input_position(first).x + start
        };
        Some(Rect::new(Point::new(x, top.y), Size::new(side, ROW * rows as f32)))
    }
}

#[cfg(test)]
mod tests;
